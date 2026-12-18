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

    /** Hearth Truck's own (private) Wi-Fi to the adapter while it's joined; the Internet card tells it from the stereo's. */
    val privateNetwork: Network? get() = privateNet
    /** The adapter's Wi-Fi name while it's joined privately. */
    @Volatile var privateName: String? = null
        private set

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
            override fun onAvailable(network: Network) { privateNet = network; privateName = ssid; got.countDown() }
            override fun onUnavailable() { got.countDown() }
            override fun onLost(network: Network) { if (privateNet == network) { privateNet = null; privateName = null } }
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
        privateName = null
        runCatching { (appContext?.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager)?.unregisterNetworkCallback(cb) }
    }

    /** Where the Wi-Fi adapter answered ("192.168.0.10:35000"), for remembering it. */
    @Volatile var wifiAt: String = ""

    private fun wifiNetwork(context: Context): Network? {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return null
        @Suppress("DEPRECATION")
        return cm.allNetworks.firstOrNull { n -> cm.getNetworkCapabilities(n)?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true }
    }

    /** Pause OBD (Settings): while it's on, nothing at all goes to the adapter, not even a connect. */
    @Volatile var paused: () -> Boolean = { false }

    /** Where the protocol that worked is remembered (only ever 6, or what one auto search found). */
    @Volatile var protocolFile: java.io.File? = null
    private fun protocol(): String = runCatching { protocolFile?.readText()?.trim() }.getOrNull()?.takeIf { it.matches(Regex("[1-9A-C]")) } ?: "6"

    /** When the link was started, for the hard cap (a few a minute, never more). */
    private val starts = ArrayDeque<Long>()

    private fun start(name: String, open: () -> Triple<InputStream, OutputStream, java.io.Closeable>) {
        if (paused()) { stop(); _state.value = LinkState.Failed(PAUSED_WORDS); return }
        val now = System.currentTimeMillis()
        synchronized(starts) {
            while (starts.isNotEmpty() && now - starts.first() > 60_000) starts.removeFirst()
            if (!ObdBackoff.mayStart(starts.size)) { _state.value = LinkState.Failed("Waiting a minute before connecting again (it tried ${starts.size} times this minute)."); TruckLog.log("obd: start refused: ${starts.size} this minute"); return }
            starts.addLast(now)
        }
        stop()
        wifiAt = ""
        _state.value = LinkState.Connecting(name)
        job = scope.launch(Dispatchers.IO) {
            try {
                val (input, output, c) = open()
                link = Triple(input, output, c)
                promptPending = false
                for (cmd in Obd.init(protocol())) ask(input, output, cmd)
                // the truck's own protocol first; only when the truck says nothing at all, one auto search (remembered)
                if (!Obd.answered(ask(input, output, "0100"))) {
                    TruckLog.log("obd: no answer on protocol ${protocol()}; one auto search")
                    ask(input, output, "ATSP0")
                    if (Obd.answered(ask(input, output, "0100"))) {
                        val dpn = ask(input, output, "ATDPN").uppercase().lines().map { it.trim().removePrefix("A") }.firstOrNull { it.matches(Regex("[1-9A-C]")) }
                        if (dpn != null) { runCatching { protocolFile?.writeText(dpn) }; ask(input, output, "ATSP$dpn"); TruckLog.log("obd: the truck answered on protocol $dpn (remembered)") }
                    } else throw Exception("the truck didn't answer (is the engine or the key on?)")
                }
                _state.value = LinkState.Reading(name)
                identify(input, output)
                var round = 0
                while (isActive && !paused()) {
                    for ((cmd, what) in Obd.POLL) {
                        val v = Obd.bytes(ask(input, output, cmd))?.let { Obd.value(cmd, it) } ?: continue
                        put(what, v)
                    }
                    // the battery from the adapter itself when the engine module doesn't give it (0142)
                    if (System.currentTimeMillis() - batteryAt > 10_000 && round % 8 == 0) Obd.atrv(ask(input, output, "ATRV"))?.let { put("battery", it) }
                    if (round == 0) protocolCheck(input, output)
                    gmRound(input, output)
                    extrasRound(input, output, round)
                    if (round % 10 == 1) tireRound(input, output)
                    if (canListen()) sniffRound(input, output, round)
                    round++
                    delay(250)
                }
            } catch (e: Exception) {
                _state.value = LinkState.Failed("Couldn't talk to $name: ${e.message ?: "the adapter stopped answering"}")
                close()
            }
        }
    }

    @Volatile private var batteryAt = 0L

    private fun put(what: String, v: Double) {
        if (what == "battery") batteryAt = System.currentTimeMillis()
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
            "gearnum" -> TruckData.put(Source.Obd, { copy(gearNumber = v.toInt()) }, listOf("gearnum"))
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
        return ask(i, o, "04", ownerClear = true).contains("44")
    }

    /** The adapter hasn't sent its ">" for the last command yet: nothing more may be sent until it does. */
    @Volatile private var promptPending = false

    private fun ask(input: InputStream, output: OutputStream, command: String, ownerClear: Boolean = false): String {
        // RED FLAG: only reads ever reach the truck (Elm.refuse lists what may be sent), and nothing while paused.
        if (paused()) return ""
        Elm.refuse(command, ownerClear)?.let { why -> TruckLog.log("obd: refused to send $command: $why"); return "" }
        synchronized(this) {
            // never type over a command the adapter is still working on: a cut-off command can reach the truck as a
            // different one ("0104" as "10 04", a diagnostic session; the owner's lights, Dec 12)
            if (promptPending) {
                if (!waitPrompt(input, StringBuilder(), 10_000)) throw java.io.IOException("the adapter didn't finish its last answer")
                promptPending = false
            }
            output.write("$command\r".toByteArray())
            output.flush()
            val sb = StringBuilder()
            if (!waitPrompt(input, sb, Elm.answerMs(command))) promptPending = true
            return sb.toString()
        }
    }

    /** Reads until the adapter's ">" (true) or the time is up (false). */
    private fun waitPrompt(input: InputStream, sb: StringBuilder, ms: Long): Boolean {
        val started = System.currentTimeMillis()
        while (System.currentTimeMillis() - started < ms) {
            if (input.available() > 0) {
                val c = input.read()
                if (c < 0) return false
                if (c == '>'.code) return true
                sb.append(c.toChar())
            } else Thread.sleep(5)
        }
        return false
    }

    // ---- Reading everything: the truck's own list of readings, GM's, and the CAN bus itself ----

    /** Standard readings the truck says it has (from 01 00, 01 20 …), beyond the ones asked every round. */
    @Volatile private var supported: Set<Int> = emptySet()
    /** GM readings that didn't answer (tried twice), so they aren't asked again on this link. */
    private val gmDead = HashMap<String, Int>()
    @Volatile private var onCan11 = false
    @Volatile private var stn = false

    private fun identify(input: InputStream, output: OutputStream) {
        val ati = ask(input, output, "ATI").lines().map { it.trim() }.firstOrNull { it.isNotEmpty() && it != "?" }.orEmpty()
        val sti = ask(input, output, "STI").lines().map { it.trim() }.firstOrNull { it.isNotEmpty() }.orEmpty()
        stn = Elm.isStn(sti)
        val adapter = if (stn) sti else ati
        val got = HashSet<Int>()
        var base = 0
        while (base <= 0xA0) {
            val s = Pids.supported(Obd.bytes(ask(input, output, "01%02X".format(base))))
            if (s.isEmpty()) break
            got += s
            if ((base + 0x20) !in s) break
            base += 0x20
        }
        supported = got
        CanBus.status.value = CanBus.status.value.copy(adapter = adapter, state = "Asking the truck what it has")
        TruckLog.log("obd: adapter $adapter; the truck has ${got.size} standard readings (${got.sorted().joinToString(",") { "%02X".format(it) }})")
    }

    private fun protocolCheck(input: InputStream, output: OutputStream) {
        val dpn = ask(input, output, "ATDPN").uppercase().lines().map { it.trim() }.firstOrNull { it.isNotEmpty() }.orEmpty()
        onCan11 = dpn.endsWith("6")
        val words = when (dpn.removePrefix("A")) {
            "6" -> "ISO 15765-4 CAN (11-bit, 500k)"; "7" -> "ISO 15765-4 CAN (29-bit, 500k)"
            "8" -> "ISO 15765-4 CAN (11-bit, 250k)"; "9" -> "ISO 15765-4 CAN (29-bit, 250k)"
            "" -> "not known"; else -> "protocol $dpn (not CAN)"
        }
        CanBus.status.value = CanBus.status.value.copy(protocol = words, state = if (onCan11) "Listening" else "Can't listen: the truck answered on $words")
        TruckLog.log("obd: protocol $words${if (onCan11) "; listening to the CAN bus between readings" else ""}")
    }

    /** How many times the BCM gave no tire pressures; after 3 it isn't asked again on this link. */
    @Volatile private var tireMisses = 0

    /** Tire pressures from the body control module (GM service 22 reads to 0x241), every 10th round. */
    private fun tireRound(input: InputStream, output: OutputStream) {
        if (tireMisses >= 3) return
        val got = HashMap<Wheel, Double>()
        synchronized(this) {
            GmTires.TO_BCM.forEach { ask(input, output, it) }
            try {
                for (d in GmTires.CANDIDATES) GmTires.psi(GmTires.data(d.id, Obd.bytes(ask(input, output, GmTires.command(d.id)))))?.let { got[d.wheel] = it }
            } finally { GmTires.BACK.forEach { ask(input, output, it) } }
        }
        if (got.isEmpty()) {
            tireMisses++
            CanBus.tires.value = if (tireMisses >= 3) "No module answered with tire pressures (the body module didn't answer GM's tire reads 0x248E–0x2491). Try Look for tire pressures." else "Asking the body module…"
            if (tireMisses == 3) TruckLog.log("obd: the body module (0x241) didn't answer the tire pressure reads 248E-2491")
            return
        }
        tireMisses = 0
        CanBus.tires.value = "From the body module (GM read 0x248E–0x2491, one byte = psi; check against the dash)"
        TruckData.put(Source.ObdGm, { copy(tires = tires + got.mapValues { (w, p) -> Tire(p, tires[w]?.tempF) }) }, listOf("tires"))
    }

    /** Reads every identifier 0x2480–0x24FF from the body module once and lists what answers (reads only). */
    suspend fun lookForTires(): String = withContext(Dispatchers.IO) {
        val (i, o, _) = link ?: return@withContext "The OBD-II adapter isn't linked."
        val found = LinkedHashMap<Int, String>()
        synchronized(this@ObdLink) {
            GmTires.TO_BCM.forEach { ask(i, o, it) }
            try {
                for (did in GmTires.SCAN) GmTires.data(did, Obd.bytes(ask(i, o, GmTires.command(did))))?.let { d -> found[did] = d.joinToString(" ") { "%02X".format(it) } }
            } finally { GmTires.BACK.forEach { ask(i, o, it) } }
        }
        CanBus.tireScan.value = found
        val text = if (found.isEmpty()) "No module answered any of 2480–24FF." else found.entries.joinToString("\n") { "%04X: %s".format(it.key, it.value) }
        TruckLog.log("obd: body module look-up 2480-24FF: " + text.replace("\n", "; "))
        text
    }

    private fun canListen() = onCan11 && CanBus.status.value.canListen

    private fun gmRound(input: InputStream, output: OutputStream) {
        for (p in Pids.GM) {
            if ((gmDead[p.command] ?: 0) >= 2) continue
            val v = Pids.decode(p, Obd.bytes(ask(input, output, p.command)))
            if (v == null) {
                val n = (gmDead[p.command] ?: 0) + 1
                gmDead[p.command] = n
                if (n == 2) TruckLog.log("obd: GM reading ${p.command} (${p.words}) didn't answer; not asking again")
                continue
            }
            gmDead[p.command] = 0
            put(p.key, v)
            CanBus.pids.value = CanBus.pids.value + (p.command to GmCan.Value(p.command, p.words, v, fmt(v), p.unit))
        }
    }

    /** Three more of the truck's own standard readings each round, in turn (the page lists them all). */
    private fun extrasRound(input: InputStream, output: OutputStream, round: Int) {
        val asked = Obd.POLL.map { it.first }.toSet()
        val list = Pids.STANDARD.filter { it.command !in asked && it.command.substring(2).toInt(16) in supported }
        if (list.isEmpty()) return
        for (k in 0 until minOf(3, list.size)) {
            val p = list[(round * 3 + k) % list.size]
            val v = Pids.decode(p, Obd.bytes(ask(input, output, p.command))) ?: continue
            CanBus.pids.value = CanBus.pids.value + (p.command to GmCan.Value(p.command, p.words, v, fmt(v), p.unit))
        }
    }

    private fun fmt(v: Double) = if (v == Math.floor(v) && Math.abs(v) < 1e9) v.toLong().toString() else "%.1f".format(v)

    /**
     * Listens to the CAN bus for a moment (the adapter's monitor: AT MA / STMA, silent, nothing sent on the bus).
     * The whole bus is far faster than a Wi-Fi ELM can pass on, so it listens to a few ids at a time in turn
     * (Elm.plan), and every 20th round to everything for a moment to find ids it hasn't heard yet.
     */
    private fun sniffRound(input: InputStream, output: OutputStream, round: Int) {
        synchronized(this) {
            for (c in listOf("ATH1", "ATS1", "ATCAF0")) ask(input, output, c)
            // only ever listen silently: an adapter that doesn't know silent mode (ATCSM1 answers "?") would answer the
            // truck's modules while listening, so listening stops for good on this link (Dec 12)
            if (!Elm.silentOk(ask(input, output, "ATCSM1"))) {
                for (c in listOf("ATCAF1", "ATS0", "ATH0")) ask(input, output, c)
                CanBus.status.value = CanBus.status.value.copy(canListen = false, state = "Not listening: this adapter can't listen silently")
                TruckLog.log("obd: the adapter doesn't do silent monitoring (ATCSM1); not listening to the CAN bus")
                return
            }
            val known = CanBus.frames.value.keys.toList()
            var st = CanBus.status.value
            val census = known.isEmpty() || round % 20 == 0
            val windows: List<Pair<List<Int>, Long>> = when {
                census -> listOf(emptyList<Int>() to 700L)
                stn -> listOf(Elm.plan(known, round, 8) to 900L)
                else -> Elm.plan(known, round).map { listOf(it) to 250L }
            }
            for ((ids, ms) in windows) {
                if (stn) {
                    ask(input, output, "STFAC")
                    ids.forEach { ask(input, output, "STFAP%03X,7FF".format(it)) }
                } else {
                    if (ids.isEmpty()) { ask(input, output, "ATCRA"); ask(input, output, "ATAR") } else ask(input, output, "ATCRA%03X".format(ids[0]))
                }
                st = st.copy(sampling = if (ids.isEmpty()) "everything (finding ids)" else ids.joinToString(", ") { "%03X".format(it) } + " (${ids.size} of ${known.size} ids)")
                CanBus.status.value = st
                val w = Elm.window(monitor(input, output, if (stn) "STMA" else "ATMA", ms))
                if (w.unknown && w.frames.isEmpty()) {
                    st = st.copy(canListen = false, state = "This adapter can't listen to the bus (it doesn't know AT MA)")
                    TruckLog.log("obd: the adapter doesn't know AT MA: can't listen to the CAN bus with it")
                    break
                }
                CanBus.heard(w.frames, ms)
                st = st.copy(windows = st.windows + 1, frames = st.frames + w.frames.size, bufferFulls = st.bufferFulls + w.bufferFull, canErrors = st.canErrors + w.canErrors, state = "Listening")
                CanBus.status.value = st
            }
            if (stn) ask(input, output, "STFAC")
            for (c in listOf("ATCRA", "ATAR", "ATCAF1", "ATS0", "ATH0")) ask(input, output, c)
            if (census) TruckLog.log("can bus: ${CanBus.frames.value.size} ids heard (${CanBus.frames.value.keys.sorted().joinToString(" ") { "%03X".format(it) }}); buffer full ${st.bufferFulls}×")
        }
    }

    /** Monitor for `ms`, then stop it (any character stops an ELM) and wait for its prompt; all it said. */
    private fun monitor(input: InputStream, output: OutputStream, command: String, ms: Long): String {
        if (paused()) return ""
        Elm.refuse(command)?.let { return "" }
        if (promptPending) { if (!waitPrompt(input, StringBuilder(), 10_000)) throw java.io.IOException("the adapter didn't finish its last answer"); promptPending = false }
        var stopped = false
        val sb = StringBuilder()
        output.write("$command\r".toByteArray()); output.flush()
        val until = System.currentTimeMillis() + ms
        val buf = ByteArray(1024)
        while (System.currentTimeMillis() < until && sb.length < 200_000) {
            if (input.available() > 0) { val n = input.read(buf); if (n > 0) sb.append(String(buf, 0, n, Charsets.ISO_8859_1)) } else Thread.sleep(5)
        }
        // stop it with one character that isn't a return: a lone return makes an ELM repeat its last command
        output.write(Elm.STOP_MONITOR.toByteArray()); output.flush()
        val stopBy = System.currentTimeMillis() + 1500
        while (System.currentTimeMillis() < stopBy) {
            if (input.available() > 0) {
                val n = input.read(buf)
                if (n > 0) { val t = String(buf, 0, n, Charsets.ISO_8859_1); sb.append(t); if (t.contains('>')) { stopped = true; break } }
            } else Thread.sleep(5)
        }
        if (!stopped) promptPending = true
        return sb.toString().replace(">", "")
    }

    /** Whether the adapter is linked (the bridge's "can" job). */
    val linked: Boolean get() = link != null

    fun stop() {
        job?.cancel()
        close()
        leavePrivate()
        _state.value = LinkState.Off
    }

    private fun close() {
        runCatching { link?.third?.close() }
        link = null
        onCan11 = false
        gmDead.clear()
        tireMisses = 0
    }
}

/** "Pause OBD" in words (the link's state while it's on). */
const val PAUSED_WORDS = "Paused: Hearth Truck sends nothing to the OBD adapter (Settings › Truck data › Pause OBD)."

/**
 * Connecting the OBD link again after it drops (the owner's lights, Dec 12: no more every 15 s): 15 s, 1 min, 5 min,
 * then not again until the app starts again or he taps Connect; and never more than [MAX_PER_MINUTE] starts a minute.
 */
object ObdBackoff {
    val WAITS = listOf(15_000L, 60_000L, 300_000L)
    const val MAX_PER_MINUTE = 3

    /** How long to wait before try number `failures + 1`, or null: stop trying. */
    fun next(failures: Int): Long? = WAITS.getOrNull(failures)

    fun mayStart(startsThisMinute: Int): Boolean = startsThisMinute < MAX_PER_MINUTE
}
