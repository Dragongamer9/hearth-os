package dev.hearthos.truck.data

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothSocket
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
import java.util.UUID

/** How the OBD-II adapter link is doing, in words the screens show. */
sealed class LinkState(val words: String) {
    data object Off : LinkState("None paired")
    data class Connecting(val name: String) : LinkState("Connecting to $name…")
    data class Reading(val name: String) : LinkState("Reading through $name")
    data class Failed(val why: String) : LinkState(why)
}

/**
 * The Bluetooth OBD-II adapter (ELM327 and the like, over the serial profile): connects to the paired adapter,
 * sets it up, then asks for each reading in turn and puts the answers in [TruckData]. Trouble codes on request.
 */
class ObdLink(private val scope: CoroutineScope) {
    private val spp: UUID = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB")
    private var socket: BluetoothSocket? = null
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
        stop()
        val name = runCatching { device.name }.getOrNull() ?: device.address
        _state.value = LinkState.Connecting(name)
        job = scope.launch(Dispatchers.IO) {
            try {
                val s = device.createRfcommSocketToServiceRecord(spp)
                BluetoothAdapter.getDefaultAdapter()?.cancelDiscovery()
                s.connect()
                socket = s
                val (input, output) = s.inputStream to s.outputStream
                for (c in Obd.INIT) ask(input, output, c)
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
        }
    }

    /** Reads the trouble codes (mode 03, and the pending ones, mode 07); null when there's no link. */
    suspend fun readCodes(): List<String>? = withContext(Dispatchers.IO) {
        val s = socket ?: return@withContext null
        val stored = Obd.bytes(ask(s.inputStream, s.outputStream, "03"))?.let { Obd.codes(it) } ?: emptyList()
        val pending = Obd.bytes(ask(s.inputStream, s.outputStream, "07"))?.let { b -> Obd.codes(listOf(0x43) + b.drop(1)) } ?: emptyList()
        (stored + pending).distinct()
    }

    /** Clears the codes and turns the check engine light off (mode 04); false when there's no link. */
    fun clearCodes(): Boolean {
        val s = socket ?: return false
        return ask(s.inputStream, s.outputStream, "04").contains("44")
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
        _state.value = LinkState.Off
    }

    private fun close() {
        runCatching { socket?.close() }
        socket = null
    }
}
