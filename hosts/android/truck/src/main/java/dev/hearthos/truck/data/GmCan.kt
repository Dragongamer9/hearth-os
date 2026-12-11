package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * The truck's high-speed CAN bus as heard at the OBD port (pins 6 and 14, 500k, 11-bit ids: GM Global A's powertrain
 * bus, which the 2020 Silverado HD carries there). Frames are decoded with opendbc's GM file ([Dbc.gm]); the ones
 * Hearth Truck's screens use go into [TruckData] in US units, and every frame heard is kept for Find truck data.
 */
object GmCan {
    private const val MPH_PER_KMH = 0.621371
    private fun cToF(c: Double) = c * 9.0 / 5.0 + 32.0

    /** One decoded value: what it is, in US units, as the page shows it. */
    data class Value(val key: String, val words: String, val number: Double?, val text: String, val unit: String)

    /**
     * A frame's values in US units, by opendbc signal name ("ECMEngineStatus.EngineRPM"). Every signal of a known
     * message is listed (the page shows them all); unknown messages give nothing (they're shown raw).
     */
    fun decodeAll(id: Int, data: ByteArray, db: Map<Int, Dbc.Message> = Dbc.gm): List<Value> {
        val m = db[id] ?: return emptyList()
        return m.signals.mapNotNull { s ->
            val v = s.value(data) ?: return@mapNotNull null
            val (n, unit) = us(v, s.unit)
            val word = s.word(data)
            Value("${m.name}.${s.name}", s.name, n, word ?: fmt(n), if (word != null) "" else unit)
        }
    }

    /** A value in the file's unit as US units: km/h → mph, °C → °F, m/s² → g; the rest as they are. */
    fun us(v: Double, unit: String): Pair<Double, String> = when (unit.lowercase()) {
        "km/h" -> v * MPH_PER_KMH to "mph"
        "c" -> cToF(v) to "°F"
        "m/s2" -> v / 9.80665 to "g"
        "rpm" -> v to "rpm"
        else -> v to unit
    }

    private fun fmt(n: Double): String = if (n == Math.floor(n) && Math.abs(n) < 1e12) n.toLong().toString() else "%.2f".format(n)

    private fun change(f: Readings.() -> Readings, names: List<String>): Pair<Readings.() -> Readings, List<String>> = Pair(f, names)

    /** What a frame tells the app's screens: a change to the readings and the names it filled (null for none). */
    fun toReadings(id: Int, data: ByteArray, db: Map<Int, Dbc.Message> = Dbc.gm): Pair<Readings.() -> Readings, List<String>>? {
        val m = db[id] ?: return null
        fun v(name: String) = m.signals.firstOrNull { it.name == name }?.value(data)
        fun on(name: String) = v(name)?.let { it != 0.0 }
        return when (m.name) {
            "ECMEngineStatus" -> {
                val rpm = v("EngineRPM"); val tps = v("EngineTPS"); val brake = on("BrakePressed")
                change({ copy(rpm = rpm ?: this.rpm, throttlePct = tps ?: throttlePct, brakePressed = brake ?: brakePressed) }, listOf("rpm", "throttle", "brake"))
            }
            "ECMVehicleSpeed" -> v("VehicleSpeed")?.let { mph -> change({ copy(speedMph = mph) }, listOf("speed")) }
            "EBCMWheelSpdFront", "EBCMWheelSpdRear" -> {
                val front = m.name.endsWith("Front")
                val l = v(if (front) "FLWheelSpd" else "RLWheelSpd")?.times(MPH_PER_KMH)
                val r = v(if (front) "FRWheelSpd" else "RRWheelSpd")?.times(MPH_PER_KMH)
                val add = buildMap {
                    l?.let { put(if (front) Wheel.FrontLeft else Wheel.RearLeft, it) }
                    r?.let { put(if (front) Wheel.FrontRight else Wheel.RearRight, it) }
                }
                change({ copy(wheelMph = wheelMph + add) }, listOf("wheels"))
            }
            "PSCMSteeringAngle" -> v("SteeringWheelAngle")?.let { a -> change({ copy(steeringDeg = a) }, listOf("steering")) }
            "EBCMBrakePedalPosition" -> on("BrakePressed")?.let { b -> change({ copy(brakePressed = b) }, listOf("brake")) }
            "AcceleratorPedal" -> v("AcceleratorPedal")?.let { p -> change({ copy(pedalPct = (p / 254.0 * 100).coerceIn(0.0, 100.0)) }, listOf("pedal")) }
            "AcceleratorPedal2" -> v("AcceleratorPedal2")?.let { p -> change({ copy(pedalPct = (p / 254.0 * 100).coerceIn(0.0, 100.0)) }, listOf("pedal")) }
            "ECMPRDNL" -> m.signals.firstOrNull { it.name == "PRNDL" }?.word(data)?.let { g -> change({ copy(gear = g) }, listOf("gear")) }
            "ECMPRDNL2" -> m.signals.firstOrNull { it.name == "PRNDL2" }?.word(data)?.takeIf { it != "Shifting" }?.let { g -> change({ copy(gear = g) }, listOf("gear")) }
            "ECMEngineCoolantTemp" -> v("EngineCoolantTemp")?.let { c -> change({ copy(coolantF = cToF(c)) }, listOf("coolant")) }
            "BCMDoorBeltStatus" -> {
                val d = mapOf(
                    Door.FrontLeft to on("FrontLeftDoor"), Door.FrontRight to on("FrontRightDoor"),
                    Door.RearLeft to on("RearLeftDoor"), Door.RearRight to on("RearRightDoor"),
                ).mapNotNull { (k, x) -> x?.let { k to it } }.toMap()
                val lb = on("LeftSeatBelt"); val rb = on("RightSeatBelt")
                change({ copy(doors = doors + d, driverBelt = lb ?: driverBelt, passengerBelt = rb ?: passengerBelt) }, listOf("doors", "belts"))
            }
            "BCMTurnSignals" -> {
                val t = v("TurnSignals")?.toInt()
                val hi = on("HighBeamsActive")
                val sig = when (t) { 1 -> "left"; 2 -> "right"; 3 -> "hazards"; 0 -> ""; else -> null }
                change({ copy(turnSignal = sig ?: turnSignal, highBeams = hi ?: highBeams) }, listOf("signal", "highbeams"))
            }
            "BCMGeneralPlatformStatus" -> {
                val mode = m.signals.firstOrNull { it.name == "SystemPowerMode" }?.word(data)
                val park = on("ParkBrakeSwActive")
                change({ copy(powerMode = mode ?: powerMode, parkingBrake = park ?: parkingBrake) }, listOf("power", "parkbrake"))
            }
            "ECMCruiseControl" -> {
                val active = on("CruiseActive"); val set = v("CruiseSetSpeed")?.times(MPH_PER_KMH)
                change({ copy(cruiseOn = active ?: cruiseOn, cruiseSetMph = set ?: cruiseSetMph) }, listOf("cruise"))
            }
            "EBCMVehicleDynamic" -> v("LateralAcceleration")?.let { a -> change({ copy(lateralG = a / 9.80665) }, listOf("lateral")) }
            else -> null
        }
    }
}

/** One CAN id as heard: its last frame, how many came, how fast (frames a second while it was listened to). */
data class FrameStat(
    val id: Int,
    val last: ByteArray,
    val count: Int,
    val perSecond: Double,
    val changes: Int,
    val lastAt: Long,
    /** opendbc's name for it, or "" when it isn't in the file. */
    val name: String,
) {
    val idText: String get() = "%03X".format(id)
    val hex: String get() = last.joinToString(" ") { "%02X".format(it.toInt() and 0xFF) }
}

/** What the listener is doing, for the page (and its log). */
data class SniffStatus(
    val state: String = "Off",
    /** "ELM327 v1.5", "STN2120 …", what the adapter said it is. */
    val adapter: String = "",
    /** The protocol the adapter found ("ISO 15765-4 (CAN 11/500)"). */
    val protocol: String = "",
    /** What's being listened to now, in words ("0C9, 3E9 (2 of 31 ids)"). */
    val sampling: String = "",
    val bufferFulls: Int = 0,
    val canErrors: Int = 0,
    val windows: Int = 0,
    val frames: Long = 0,
    /** false when the adapter can't listen (it answered "?" to AT MA). */
    val canListen: Boolean = true,
)

/** The live CAN bus picture (from the OBD sniff or a USB CAN adapter): every id heard, every decoded value, and the listener's status. */
object CanBus {
    private val _frames = MutableStateFlow<Map<Int, FrameStat>>(emptyMap())
    val frames: StateFlow<Map<Int, FrameStat>> = _frames.asStateFlow()
    private val _values = MutableStateFlow<Map<String, GmCan.Value>>(emptyMap())
    /** Every decoded opendbc signal, by "Message.Signal". */
    val values: StateFlow<Map<String, GmCan.Value>> = _values.asStateFlow()
    val status = MutableStateFlow(SniffStatus())
    /** Standard and GM readings asked by number (mode 01 / 22) beyond the ones the screens use: key → value. */
    val pids = MutableStateFlow<Map<String, GmCan.Value>>(emptyMap())
    /** Tire pressures from the body control module: what happened ("not asked yet", "no module answered", …). */
    val tires = MutableStateFlow("Not asked yet (needs the OBD-II adapter)")
    /** What the tire look-up found: identifier → raw answer bytes. */
    val tireScan = MutableStateFlow<Map<Int, String>>(emptyMap())

    /** Frames heard in one listening window on the given ids, `ms` long. */
    fun heard(frames: List<Pair<Int, ByteArray>>, ms: Long, now: Long = System.currentTimeMillis(), source: Source = Source.CanSniff) {
        if (frames.isEmpty()) return
        val byId = frames.groupBy { it.first }
        _frames.update { old ->
            val next = HashMap(old)
            for ((id, list) in byId) {
                val prev = old[id]
                var changes = prev?.changes ?: 0
                var last = prev?.last
                for ((_, d) in list) { if (last != null && !last.contentEquals(d)) changes++; last = d }
                val name = Dbc.gm[id]?.name ?: ""
                next[id] = FrameStat(id, last!!, (prev?.count ?: 0) + list.size, if (ms > 0) list.size * 1000.0 / ms else 0.0, changes, now, name)
            }
            next
        }
        val decoded = HashMap<String, GmCan.Value>()
        for ((id, list) in byId) {
            val d = list.last().second
            GmCan.decodeAll(id, d).forEach { decoded[it.key] = it }
            GmCan.toReadings(id, d)?.let { (change, names) -> TruckData.put(source, change, names) }
        }
        if (decoded.isNotEmpty()) _values.update { it + decoded }
    }

    /** The bridge's "can" job: waits `seconds` while the link listens, then reports (nothing is sent to the truck). */
    fun bridgeReport(linked: Boolean, seconds: Long): String {
        if (!linked) return "no OBD-II adapter linked (Find truck data › connect the Wi-Fi adapter first)\n" + report()
        Thread.sleep(seconds.coerceIn(1, 120) * 1000)
        val pidLines = pids.value.values.sortedBy { it.key }.joinToString("\n") { "${it.key} ${it.words}: ${it.text} ${it.unit}" }
        val decoded = values.value.values.sortedBy { it.key }.joinToString("\n") { "${it.key} = ${it.text} ${it.unit}".trim() }
        return report() + "\nDecoded (opendbc):\n" + decoded + "\n\nAsked by number:\n" + pidLines
    }

    fun clear() {
        _frames.value = emptyMap(); _values.value = emptyMap(); pids.value = emptyMap(); status.value = SniffStatus()
    }

    /** The raw frame list as text (for Copy and the log): id, name, rate, count, last bytes. */
    fun report(frames: Collection<FrameStat> = _frames.value.values, st: SniffStatus = status.value): String = buildString {
        appendLine("Hearth Truck · CAN bus at the OBD port")
        appendLine("Adapter: ${st.adapter.ifEmpty { "?" }} · ${st.protocol.ifEmpty { "protocol not known yet" }}")
        appendLine("${frames.size} ids heard · ${st.frames} frames · ${st.windows} listening windows · buffer full ${st.bufferFulls}× · CAN errors ${st.canErrors}")
        frames.sortedBy { it.id }.forEach { f ->
            appendLine("${f.idText} ${f.name.ifEmpty { "(not in opendbc)" }} · ${"%.1f".format(f.perSecond)}/s · ${f.count} heard · ${f.changes} changes · ${f.hex}")
        }
    }
}
