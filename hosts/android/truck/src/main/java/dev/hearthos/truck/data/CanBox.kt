package dev.hearthos.truck.data

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * The CAN box's own stream, with no OBD-II port (the owner, Dec 11: "i want to be able not to use the obd 2 port").
 *
 * The box behind the stereo talks to the stereo's MCU over a serial line; the stereo's event center (which owns that
 * line) hands every message on to the CAN app as a broadcast: `MCU_MSG_CAN_ALL_INFO` with the message's bytes in
 * `EventUtils.CAR_AIR_DATA` (read from the CAN app's code: CanbusRecDataService, then GMOld/BuickCanService, the GM
 * handler that makes the DashboardInfo packet). Hearth Truck listens to the same broadcast: it never opens the serial
 * line (the event center has it) and never sends anything to the box, so the stereo's climate and doors keep working.
 *
 * The messages are Raise framing: 2E, kind, length, data…, checksum. What the GM handler reads (Dec 11, from its code):
 *  - 0x0B speed: (d0·256 + d1) / 16 km/h    - 0x14 engine rpm: d0·256 + d1
 *  - 0x15 turn signals: d0 bit 6 right, 7 left, 5 hazards
 *  - 0x24 doors: d0 bit 6 front left, 7 front right, 4 rear left, 5 rear right, 3 tailgate; d1 bit 7 hood
 *  - 0x26 steering: signed little-endian d0 d1 (the stereo divides by 195 for its backing-up lines)
 *  - 0x31 vehicle info: d2 outside °C (bit 7 = minus)
 *  - 0x36 dashboard: oil pressure d0·256 + d1 (the stereo shows it ÷10 as PSI), oil temp d2 − 40 °C, transmission
 *    d3 − 40 °C, coolant d4 − 40 °C (255 = none)
 *  - 0x03 climate (d5 outside temp − 40), 0x13 seat cooling, 0x22 / 0x23 rear / front parking sensors (0–7 each),
 *    0x28 rear climate, 0x29 climate 2, 0x01 / 0x62 buttons, 0x30 the box's version, 0x5E volume and camera, 0x60 car type
 * Every other kind the box sends is kept too (shown raw on Truck data), so nothing it carries is missed.
 */
object CanBox {
    const val ALL_INFO = "com.choiceway.eventcenter.EventUtils.MCU_MSG_CAN_ALL_INFO"
    const val ATA_DATA = "com.choiceway.eventcenter.EventUtils.onCmdMcuATAData"
    const val DATA = "EventUtils.CAR_AIR_DATA"

    /** One kind of message from the box, as last heard. */
    data class Kind(val kind: Int, val words: String, val last: ByteArray, val count: Int, val changes: Int, val lastAt: Long) {
        val hex: String get() = last.joinToString(" ") { "%02X".format(it.toInt() and 0xFF) }
    }

    private val _kinds = MutableStateFlow<Map<Int, Kind>>(emptyMap())
    val kinds: StateFlow<Map<Int, Kind>> = _kinds.asStateFlow()
    /** The box's version text (kind 0x30), "" until it says. */
    val version = MutableStateFlow("")
    /** Whether the raw stream reaches Hearth Truck at all (false: only the stereo's decoded broadcasts do). */
    val heard = MutableStateFlow(false)

    val NAMES = mapOf(
        0x01 to "Steering wheel buttons", 0x03 to "Climate", 0x0B to "Speed", 0x13 to "Seat cooling", 0x14 to "Engine rpm",
        0x15 to "Turn signals", 0x22 to "Rear parking sensors", 0x23 to "Front parking sensors", 0x24 to "Doors",
        0x26 to "Steering angle", 0x28 to "Rear climate", 0x29 to "Climate (2)", 0x30 to "Box version",
        0x31 to "Vehicle info", 0x36 to "Dashboard (oil, temperatures)", 0x5E to "Volume and camera", 0x60 to "Car type",
        0x62 to "Rear buttons", 0x32 to "Engine speed and fuel use", 0x33 to "Tire pressures (raw)", 0x43 to "Vehicle settings",
        0x61 to "Seatbelts (raw)", 0x65 to "Tire pressures (raw, 2)", 0x04 to "Asked at start (0x04)",
    )

    /** The data of every whole Raise message in `b` (2E kind len data… checksum), as (kind, data). */
    fun messages(b: ByteArray): List<Pair<Int, ByteArray>> {
        val out = ArrayList<Pair<Int, ByteArray>>()
        var i = 0
        while (i < b.size) {
            val end = CanListen.raiseAt(b, i)
            if (end != null) {
                val len = b[i + 2].toInt() and 0xFF
                out.add((b[i + 1].toInt() and 0xFF) to b.copyOfRange(i + 3, i + 3 + len))
                i = end
            } else i++
        }
        // the event center may hand on a message without its checksum (the CAN app checks only kind and data)
        if (out.isEmpty() && b.size >= 3 && (b[0].toInt() and 0xFF) == 0x2E) {
            val len = b[2].toInt() and 0xFF
            if (b.size >= 3 + len) out.add((b[1].toInt() and 0xFF) to b.copyOfRange(3, 3 + len))
        }
        return out
    }

    private fun u(d: ByteArray, k: Int) = if (k < d.size) d[k].toInt() and 0xFF else -1
    private fun bit(d: ByteArray, k: Int, b: Int) = u(d, k) >= 0 && (u(d, k) shr b) and 1 == 1
    private fun cToF(c: Double) = c * 9.0 / 5.0 + 32.0

    /** What a message tells the screens, as a change to the readings and the names it filled (null: nothing). */
    fun toReadings(kind: Int, d: ByteArray): Pair<Readings.() -> Readings, List<String>>? = when (kind) {
        0x0B -> if (d.size >= 2) change({ copy(speedMph = (u(d, 0) * 256 + u(d, 1)) / 16.0 * 0.621371) }, listOf("speed")) else null
        0x14 -> if (d.size >= 2) change({ copy(rpm = (u(d, 0) * 256 + u(d, 1)).toDouble()) }, listOf("rpm")) else null
        0x15 -> if (d.isNotEmpty()) {
            val s = when { bit(d, 0, 5) || (bit(d, 0, 6) && bit(d, 0, 7)) -> "hazards"; bit(d, 0, 6) -> "right"; bit(d, 0, 7) -> "left"; else -> "" }
            change({ copy(turnSignal = s) }, listOf("signal"))
        } else null
        0x24 -> if (d.size >= 2) {
            val doors = mapOf(Door.FrontLeft to bit(d, 0, 6), Door.FrontRight to bit(d, 0, 7), Door.RearLeft to bit(d, 0, 4), Door.RearRight to bit(d, 0, 5))
            val tail = bit(d, 0, 3); val hood = bit(d, 1, 7)
            change({ copy(doors = doors, tailgateOpen = tail, hoodOpen = hood) }, listOf("doors"))
        } else null
        0x31 -> if (d.size >= 3) {
            val raw = u(d, 2); val c = (raw and 0x7F).toDouble() * if (raw and 0x80 != 0) -1 else 1
            change({ copy(outsideF = cToF(c)) }, listOf("outside"))
        } else null
        0x36 -> if (d.size >= 5) {
            val oil = (u(d, 0) * 256 + u(d, 1)).takeIf { it != 0xFFFF }?.let { it / 10.0 }
            fun t(k: Int) = u(d, k).takeIf { it != 255 && it > 0 }?.let { cToF(it - 40.0) }
            val oilT = t(2); val trans = t(3); val cool = t(4)
            val names = listOfNotNull(oil?.let { "oil" }, oilT?.let { "oiltemp" }, trans?.let { "trans" }, cool?.let { "coolant" })
            if (names.isEmpty()) null else change({ copy(oilPsi = oil ?: oilPsi, oilTempF = oilT ?: oilTempF, transF = trans ?: transF, coolantF = cool ?: coolantF) }, names)
        } else null
        // GMCanService's layout: rpm d0 d1, then instant fuel use d2 d3 (its unit isn't known yet: kept raw)
        0x32 -> if (d.size >= 2) change({ copy(rpm = (u(d, 0) * 256 + u(d, 1)).toDouble()) }, listOf("rpm")) else null
        0x22 -> if (d.size >= 4) change({ copy(parkRear = (0..3).map { u(d, it).coerceIn(0, 7) }) }, listOf("park")) else null
        else -> null
    }

    /** The steering angle in the box's own units (signed, little-endian); not degrees until checked on the truck. */
    fun steeringRaw(d: ByteArray): Int? = if (d.size >= 2) ((u(d, 1) shl 8) or u(d, 0)).toShort().toInt() else null

    private fun change(f: Readings.() -> Readings, names: List<String>): Pair<Readings.() -> Readings, List<String>> = Pair(f, names)

    /** A broadcast's bytes: every message in it into the list and the readings. */
    fun took(bytes: ByteArray, now: Long = System.currentTimeMillis()) {
        val msgs = messages(bytes)
        if (msgs.isEmpty()) return
        heard.value = true
        _kinds.update { old ->
            val next = HashMap(old)
            for ((kind, d) in msgs) {
                val prev = old[kind]
                val changed = prev != null && !prev.last.contentEquals(d)
                next[kind] = Kind(kind, NAMES[kind] ?: "Not known yet", d, (prev?.count ?: 0) + 1, (prev?.changes ?: 0) + if (changed) 1 else 0, now)
                if (prev == null) TruckLog.log("can box 0x%02X %s: %s".format(kind, NAMES[kind] ?: "?", d.joinToString(" ") { "%02X".format(it.toInt() and 0xFF) }))
            }
            next
        }
        for ((kind, d) in msgs) {
            if (kind == 0x30 && d.size > 1) version.value = String(d, Charsets.ISO_8859_1).filter { it in ' '..'~' }.trim()
            val asked = BoxAsk.isAnswer(kind, now)
            toReadings(kind, d)?.let { (c, names) -> TruckData.put(if (asked) Source.CanBoxAsked else Source.CanBox, c, names) }
        }
    }

    private var receiver: BroadcastReceiver? = null

    /** Starts listening (once). Nothing is sent to the stereo or the box. */
    fun start(context: Context) {
        if (receiver != null) return
        val r = object : BroadcastReceiver() {
            override fun onReceive(c: Context?, i: Intent?) {
                runCatching { i?.getByteArrayExtra(DATA)?.let { took(it) } }
            }
        }
        val f = IntentFilter().apply { addAction(ALL_INFO); addAction(ATA_DATA) }
        runCatching {
            if (android.os.Build.VERSION.SDK_INT >= 33) context.registerReceiver(r, f, Context.RECEIVER_EXPORTED) else context.registerReceiver(r, f)
            receiver = r
            TruckLog.log("can box: listening for the box's own messages (MCU_MSG_CAN_ALL_INFO)")
        }.onFailure { TruckLog.log("can box: couldn't listen: ${it.message}") }
    }

    /**
     * The bridge's "boxprobe" job: asks for each kind in turn (the data request only), waits, and says what came back.
     */
    fun probe(kinds: List<Int>, waitMs: Long = 1500): String = buildString {
        appendLine("Hearth Truck · asking the CAN box for each kind (data request 2E 90 01 kind only)")
        for (k in kinds) {
            val t0 = System.currentTimeMillis()
            val sent = BoxAsk.send(k)
            Thread.sleep(waitMs)
            val back = _kinds.value.values.filter { it.lastAt >= t0 }.sortedBy { it.kind }
            appendLine("asked 0x%02X: %s".format(k, if (!sent) "not sent (event service not reachable, or refused)" else if (back.isEmpty()) "nothing came back" else back.joinToString(" | ") { "0x%02X %s".format(it.kind, it.hex) }))
        }
        appendLine()
        append(report())
    }

    /** The box's messages as text (for Copy, the log and the bridge). */
    fun report(list: Collection<Kind> = _kinds.value.values): String = buildString {
        appendLine("Hearth Truck · the CAN box's own messages${if (version.value.isNotEmpty()) " · box ${version.value}" else ""}")
        if (list.isEmpty()) appendLine("Nothing heard from the box's stream yet (the stereo may keep it to its CAN app; its decoded broadcasts still work).")
        list.sortedBy { it.kind }.forEach { k -> appendLine("0x%02X %s · %d heard · %d changes · %s".format(k.kind, k.words, k.count, k.changes, k.hex)) }
    }
}
