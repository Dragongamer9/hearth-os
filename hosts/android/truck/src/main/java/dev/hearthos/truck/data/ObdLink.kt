package dev.hearthos.truck.data

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.util.UUID

/** Where Wi-Fi OBD-II adapters listen (most: 192.168.0.10, port 35000). */
val WIFI_ADDRESSES = listOf("192.168.0.10:35000", "192.168.1.10:35000", "192.168.0.123:35000", "192.168.4.1:35000")

/** How the OBD-II adapter link is doing, in words the screens show. */
sealed class LinkState(val words: String) {
    data object Off : LinkState("None paired")
    data class Connecting(val name: String) : LinkState("Connecting to $name…")
    data class Reading(val name: String) : LinkState("Reading through $name")
    data class Failed(val why: String) : LinkState(why)
}

/**
 * The OBD-II adapter (ELM327 and the like, over Bluetooth serial or the adapter's own Wi-Fi): connects to it,
 * sets it up, then asks for each reading in turn and puts the answers in [TruckData]. Trouble codes on request.
 */
class ObdLink(private val scope: CoroutineScope) {
    private val spp: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
    /** The open link: what comes in, what goes out, and what closes it. */
    @Volatile private var link: Triple<InputStream, OutputStream, java.io.Closeable>? = null
    private var job: Job? = null
    private val _state = MutableStateFlow<LinkState>(LinkState.Off)
    val state: StateFlow<LinkState> = _state

    /** Paired devices that look like OBD adapters first (names with OBD, ELM, Vgate, OBDLink, Veepeak). */
    @SuppressLint("MissingPermission")
    fun paired(): List<BluetoothDevice> {
        val bt = BluetoothAdapter.getDefaultAdapter() ?: return emptyList()
        val all = runCatching { bt.bondedDevices.toList() }.getOrDefault(emptyList())
        val looks = listOf("obd", "elm", "vgate", "obdlink", "veepeak", "carista", "konnwei")
        return all.sortedBy { d -> val n = runCatching { d.name ?: "" }.getOrDefault("").lowercase(); if (looks.any { n.contains(it) }) 0 else 1 }
    }

    @SuppressLint("MissingPermission")
    fun connect(device: BluetoothDevice) {
        val name = runCatching { device.name }.getOrNull() ?: device.address
        start(name) {
            val s = device.createRfcommSocketToServiceRecord(spp)
            BluetoothAdapter.getDefaultAdapter()?.cancelDiscovery()
            s.connect()
            Triple(s.inputStream, s.outputStream, s)
        }
    }

    /**
     * A Wi-Fi adapter (ELM327 Wi-Fi): the head unit joins the adapter's own Wi-Fi first; this tries the addresses
     * those adapters use (192.168.0.10:35000 on most) through that Wi-Fi network, even though it has no internet.
     */
    fun connectWifi(context: Context, hostPort: String = "", ssid: String = "", pass: String = "") {
        appContext = context.applicationContext
        start(if (ssid.isNotEmpty()) "the Wi-Fi adapter ($ssid, privately)" else "the Wi-Fi adapter") {
            // privately: Hearth Truck joins the adapter's Wi-Fi for itself, so the stereo isn't "on Wi-Fi" and the
            // cloud SIM keeps running (it stops whenever the stereo is on Wi-Fi; the owner, Dec 8)
            val net: Network? = if (ssid.isNotEmpty()) privateWifi(context, ssid, pass) else wifiNetwork(context)
            val tries = if (hostPort.isNotEmpty()) listOf(hostPort) + WIFI_ADDRESSES.filter { it != hostPort } else WIFI_ADDRESSES
            var last: Exception? = null
            for (hp in tries) {
                val host = hp.substringBefore(':')
                val port = hp.substringAfter(':', "35000").toIntOrNull() ?: 35000
                try {
                    val s = net?.socketFactory?.createSocket() ?: Socket()
                    s.connect(InetSocketAddress(host, port), 4000)
                    wifiAt = "$host:$port"
                    return@start Triple(s.getInputStream(), s.getOutputStream(), s)
                } catch (e: Exception) {
                    last = e
                }
            }
            throw Exception(
                if (net == null) "the head unit isn't on the adapter's Wi-Fi. Join it in Wi-Fi settings (it's often called WiFi_OBDII or V-LINK), then try again"
                else "the adapter didn't answer at ${tries.joinToString()} (${last?.message ?: "no answer"})"
            )
        }
    }

    @Volatile private var appContext: Context? = null
    @Volatile private var privateCallback: ConnectivityManager.NetworkCallback? = null
    @Volatile private var privateNet: Network? = null

    /**
     * Joins the adapter's Wi-Fi just for Hearth Truck (Android 10 and newer; Android asks once to allow it). A network
     * joined this way has no internet and isn't the stereo's Wi-Fi, so other apps (the cloud SIM's service) don't see
     * the stereo as on Wi-Fi. Waits up to a minute; says why when it can't.
     */
    private fun privateWifi(context: Context, ssid: String, pass: String): Network {
        if (android.os.Build.VERSION.SDK_INT < 29) throw Exception("joining privately needs Android 10 or newer; join the adapter in Wi-Fi settings instead")
        privateNet?.let { return it }
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        val spec = android.net.wifi.WifiNetworkSpecifier.Builder().setSsid(ssid).apply { if (pass.isNotEmpty()) setWpa2Passphrase(pass) }.build()
        val req = android.net.NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .setNetworkSpecifier(spec)
            .build()
        val got = java.util.concurrent.CountDownLatch(1)
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) { privateNet = network; got.countDown() }
            override fun onUnavailable() { got.countDown() }
            override fun onLost(network: Network) { if (privateNet == network) privateNet = null }
        }
        leavePrivate()
        privateCallback = cb
        cm.requestNetwork(req, cb, 60_000)
        got.await(65, java.util.concurrent.TimeUnit.SECONDS)
        return privateNet ?: run {
            leavePrivate()
            throw Exception("couldn't join $ssid privately (Android's Allow wasn't pressed, or the adapter is off or out of range)")
        }
    }

    /** Lets go of the private Wi-Fi (Disconnect, or another adapter chosen). */
    private fun leavePrivate() {
        val cb = privateCallback ?: return
        privateCallback = null
        privateNet = null
        runCatching { (appContext?.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager)?.unregisterNetworkCallback(cb) }
    }

    /** Where the Wi-Fi adapter answered ("192.168.0.10:35000"), for remembering it. */
    @Volatile var wifiAt: String = ""

    private fun wifiNetwork(context: Context): Network? {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return null
        @Suppress("DEPRECATION")
        return cm.allNetworks.firstOrNull { n -> cm.getNetworkCapabilities(n)?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true }
    }

    private fun start(name: String, open: () -> Triple<InputStream, OutputStream, java.io.Closeable>) {
        stop()
        wifiAt = ""
        _state.value = LinkState.Connecting(name)
        job = scope.launch(Dispatchers.IO) {
            try {
                val (input, output, c) = open()
                link = Triple(input, output, c)
                for (cmd in Obd.INIT) ask(input, output, cmd)
                _state.value = LinkState.Reading(name)
                var gmTransWorks = true
                while (isActive) {
                    for ((cmd, what) in Obd.POLL) {
                        val v = Obd.bytes(ask(input, output, cmd))?.let { Obd.value(cmd, it) } ?: continue
                        put(what, v)
                    }
                    if (gmTransWorks) {
                        val v = Obd.bytes(ask(input, output, Obd.GM_TRANS))?.let { Obd.value(Obd.GM_TRANS, it) }
                        if (v == null) gmTransWorks = false else put("trans", v)
                    }
                    delay(250)
                }
            } catch (e: Exception) {
                _state.value = LinkState.Failed("Couldn't talk to $name: ${e.message ?: "the adapter stopped answering"}")
                close()
            }
        }
    }

    private fun put(what: String, v: Double) {
        when (what) {
            "speed" -> TruckData.put(Source.Obd, { copy(speedMph = v) }, listOf("speed"))
            "rpm" -> TruckData.put(Source.Obd, { copy(rpm = v) }, listOf("rpm"))
            "coolant" -> TruckData.put(Source.Obd, { copy(coolantF = v) }, listOf("coolant"))
            "fuel" -> TruckData.put(Source.Obd, { copy(fuelPct = v) }, listOf("fuel"))
            "battery" -> TruckData.put(Source.Obd, { copy(batteryV = v) }, listOf("battery"))
            "outside" -> TruckData.put(Source.Obd, { copy(outsideF = v) }, listOf("outside"))
            "fuelrate" -> TruckData.put(Source.Obd, { copy(fuelGph = v) }, listOf("fuelrate"))
            "odometer" -> TruckData.put(Source.Obd, { copy(odometerMi = v) }, listOf("odometer"))
            "trans" -> TruckData.put(Source.Obd, { copy(transF = v) }, listOf("trans"))
            "load" -> TruckData.put(Source.Obd, { copy(loadPct = v) }, listOf("load"))
            "throttle" -> TruckData.put(Source.Obd, { copy(throttlePct = v) }, listOf("throttle"))
            "intake" -> TruckData.put(Source.Obd, { copy(intakeF = v) }, listOf("intake"))
            "oiltemp" -> TruckData.put(Source.Obd, { copy(oilTempF = v) }, listOf("oiltemp"))
            "runtime" -> TruckData.put(Source.Obd, { copy(runMinutes = v) }, listOf("runtime"))
            "sincecleared" -> TruckData.put(Source.Obd, { copy(milesSinceCleared = v) }, listOf("sincecleared"))
            "withlight" -> TruckData.put(Source.Obd, { copy(milesWithLight = v) }, listOf("withlight"))
        }
    }

    /** Reads the trouble codes (mode 03, and the pending ones, mode 07); null when there's no link. */
    suspend fun readCodes(): List<String>? = withContext(Dispatchers.IO) {
        val (i, o, _) = link ?: return@withContext null
        val stored = Obd.bytes(ask(i, o, "03"))?.let { Obd.codes(it) } ?: emptyList()
        val pending = Obd.bytes(ask(i, o, "07"))?.let { b -> Obd.codes(listOf(0x43) + b.drop(1)) } ?: emptyList()
        (stored + pending).distinct()
    }

    /** What was saved when the light came on: the code and the readings then (name to value). */
    data class Freeze(val code: String?, val values: Map<String, Double>)

    /** Readiness, the freeze frame and the VIN, asked with the codes; null when there's no link. */
    suspend fun readExtras(): Triple<Obd.Readiness?, Freeze?, String?>? = withContext(Dispatchers.IO) {
        val (i, o, _) = link ?: return@withContext null
        val ready = Obd.readiness(Obd.bytes(ask(i, o, Obd.READINESS)))
        ready?.let { r -> TruckData.put(Source.Obd, { copy(checkEngine = r.lightOn) }, listOf("light")) }
        var code: String? = null
        val values = LinkedHashMap<String, Double>()
        for ((cmd, what) in Obd.FREEZE) {
            val b = Obd.bytes(ask(i, o, cmd)) ?: continue
            if (what == "code") {
                if (b.size >= 5 && b[0] == 0x42) code = Obd.codes(listOf(0x43, b[3], b[4])).firstOrNull()
            } else Obd.freezeAsLive(b)?.let { live -> Obd.value("01" + cmd.substring(2, 4), live)?.let { values[what] = it } }
        }
        val vin = Obd.vin(ask(i, o, Obd.VIN))
        Triple(ready, if (code != null || values.isNotEmpty()) Freeze(code, values) else null, vin)
    }

    /** Clears the codes and turns the check engine light off (mode 04); false when there's no link. */
    fun clearCodes(): Boolean {
        val (i, o, _) = link ?: return false
        return ask(i, o, "04").contains("44")
    }

    private fun ask(input: InputStream, output: OutputStream, command: String): String {
        synchronized(this) {
            output.write("$command\r".toByteArray())
            output.flush()
            val sb = StringBuilder()
            val started = System.currentTimeMillis()
            while (System.currentTimeMillis() - started < 3000) {
                if (input.available() > 0) {
                    val c = input.read()
                    if (c < 0 || c == '>'.code) break
                    sb.append(c.toChar())
                } else Thread.sleep(5)
            }
            return sb.toString()
        }
    }

    fun stop() {
        job?.cancel()
        close()
        leavePrivate()
        _state.value = LinkState.Off
    }

    private fun close() {
        runCatching { link?.third?.close() }
        link = null
    }
}
