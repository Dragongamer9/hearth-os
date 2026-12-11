package dev.hearthos.truck.data

/**
 * Readings asked by number: every standard OBD-II reading (mode 01, SAE J1979) the truck says it has, and GM's own
 * (mode 22) for what isn't sent on the bus or asked by the standard ones. All in US units. The truck says which
 * standard ones it has (01 00, 01 20, 01 40 …); GM's are each tried and dropped when the truck doesn't answer.
 */
object Pids {
    data class Pid(val command: String, val key: String, val words: String, val unit: String, val bytes: Int, val decode: (IntArray) -> Double)

    private fun cToF(c: Double) = c * 9.0 / 5.0 + 32.0
    private const val PSI_PER_KPA = 0.145038
    private const val MI_PER_KM = 0.621371
    private fun ab(x: IntArray) = x[0] * 256.0 + x[1]

    /** The standard ones (mode 01), by PID number. */
    val STANDARD: List<Pid> = listOf(
        Pid("0104", "load", "Engine load", "%", 1) { it[0] * 100.0 / 255 },
        Pid("0105", "coolant", "Coolant", "°F", 1) { cToF(it[0] - 40.0) },
        Pid("0106", "stft1", "Short fuel trim, bank 1", "%", 1) { (it[0] - 128) * 100.0 / 128 },
        Pid("0107", "ltft1", "Long fuel trim, bank 1", "%", 1) { (it[0] - 128) * 100.0 / 128 },
        Pid("0108", "stft2", "Short fuel trim, bank 2", "%", 1) { (it[0] - 128) * 100.0 / 128 },
        Pid("0109", "ltft2", "Long fuel trim, bank 2", "%", 1) { (it[0] - 128) * 100.0 / 128 },
        Pid("010A", "fuelpress", "Fuel pressure", "psi", 1) { it[0] * 3 * PSI_PER_KPA },
        Pid("010B", "map", "Intake manifold pressure", "psi", 1) { it[0] * PSI_PER_KPA },
        Pid("010C", "rpm", "Engine rpm", "rpm", 2) { ab(it) / 4 },
        Pid("010D", "speed", "Speed", "mph", 1) { it[0] * MI_PER_KM },
        Pid("010E", "timing", "Timing advance", "°", 1) { it[0] / 2.0 - 64 },
        Pid("010F", "intake", "Intake air", "°F", 1) { cToF(it[0] - 40.0) },
        Pid("0110", "maf", "Air flow (MAF)", "lb/min", 2) { ab(it) / 100 * 0.132277 },
        Pid("0111", "throttle", "Throttle", "%", 1) { it[0] * 100.0 / 255 },
        Pid("011F", "runtime", "Running for", "min", 2) { ab(it) / 60 },
        Pid("0121", "withlight", "Miles with the light on", "mi", 2) { ab(it) * MI_PER_KM },
        Pid("0122", "railrel", "Fuel rail pressure (to manifold)", "psi", 2) { ab(it) * 0.079 * PSI_PER_KPA },
        Pid("0123", "railgauge", "Fuel rail pressure", "psi", 2) { ab(it) * 10 * PSI_PER_KPA },
        Pid("012C", "egrcmd", "EGR commanded", "%", 1) { it[0] * 100.0 / 255 },
        Pid("012E", "purge", "Fuel vapor purge commanded", "%", 1) { it[0] * 100.0 / 255 },
        Pid("012F", "fuel", "Fuel", "%", 1) { it[0] * 100.0 / 255 },
        Pid("0130", "warmups", "Warm-ups since codes cleared", "", 1) { it[0].toDouble() },
        Pid("0131", "sincecleared", "Miles since codes cleared", "mi", 2) { ab(it) * MI_PER_KM },
        Pid("0133", "baro", "Air pressure (barometer)", "inHg", 1) { it[0] * 0.2953 },
        Pid("013C", "catb1", "Catalyst temp, bank 1", "°F", 2) { cToF(ab(it) / 10 - 40) },
        Pid("013D", "catb2", "Catalyst temp, bank 2", "°F", 2) { cToF(ab(it) / 10 - 40) },
        Pid("0142", "battery", "Battery", "V", 2) { ab(it) / 1000 },
        Pid("0143", "absload", "Absolute load", "%", 2) { ab(it) * 100 / 255 },
        Pid("0144", "lambda", "Commanded air-fuel (lambda)", "λ", 2) { ab(it) * 2 / 65536 },
        Pid("0145", "relthrottle", "Relative throttle", "%", 1) { it[0] * 100.0 / 255 },
        Pid("0146", "outside", "Outside", "°F", 1) { cToF(it[0] - 40.0) },
        Pid("0147", "throttleb", "Throttle B", "%", 1) { it[0] * 100.0 / 255 },
        Pid("0149", "pedald", "Accelerator pedal D", "%", 1) { it[0] * 100.0 / 255 },
        Pid("014A", "pedale", "Accelerator pedal E", "%", 1) { it[0] * 100.0 / 255 },
        Pid("014C", "throttlecmd", "Throttle commanded", "%", 1) { it[0] * 100.0 / 255 },
        Pid("014D", "minwithlight", "Minutes with the light on", "min", 2) { ab(it) },
        Pid("014E", "minsincecleared", "Minutes since codes cleared", "min", 2) { ab(it) },
        Pid("015C", "oiltemp", "Oil temp", "°F", 1) { cToF(it[0] - 40.0) },
        Pid("015E", "fuelrate", "Fuel burn", "gal/h", 2) { ab(it) / 20 / 3.78541 },
        Pid("01A6", "odometer", "Odometer", "mi", 4) { ((it[0].toLong() shl 24) + (it[1].toLong() shl 16) + (it[2].toLong() shl 8) + it[3]).toDouble() / 10 * MI_PER_KM },
    )

    /**
     * GM's own (mode 22), as GM scan tools and the Torque community lists give them; none is proven on the owner's
     * truck until it answers, so each is tried and dropped when it doesn't (the page says which answered). Gas only:
     * the owner's truck is the 6.6 gas (no diesel particulate filter or DEF readings to ask).
     */
    val GM: List<Pid> = listOf(
        Pid("221940", "trans", "Transmission fluid temp", "°F", 1) { cToF(it[0] - 40.0) },
        Pid("22199A", "gearnum", "Transmission gear", "", 1) { it[0].toDouble() },
        Pid("221154", "oiltemp", "Oil temp", "°F", 1) { cToF(it[0] - 40.0) },
    )

    /** The plausible range for each (anything outside is a misread, never shown). */
    fun plausible(key: String, v: Double): Boolean = when (key) {
        "trans", "oiltemp", "coolant", "intake", "outside" -> v in -40.0..350.0
        "gearnum" -> v in 0.0..10.0
        "rpm" -> v in 0.0..8000.0
        "speed" -> v in 0.0..160.0
        "battery" -> v in 5.0..20.0
        else -> v.isFinite()
    }

    /** The PIDs a "supported" answer (41 00 A B C D, 41 20 …) says the truck has. */
    fun supported(answer: List<Int>?): Set<Int> {
        if (answer == null || answer.size < 6 || answer[0] != 0x41 || answer[1] % 0x20 != 0) return emptySet()
        val base = answer[1]
        val out = HashSet<Int>()
        for (k in 0 until 32) {
            val byte = answer[2 + k / 8]
            if ((byte shr (7 - k % 8)) and 1 == 1) out.add(base + k + 1)
        }
        return out
    }

    /** An answer to one of these (41 PID … or 62 hi lo …) decoded; null when it isn't that reading's answer. */
    fun decode(p: Pid, answer: List<Int>?): Double? {
        if (answer == null) return null
        val mode = p.command.substring(0, 2).toInt(16)
        val idBytes = (p.command.length - 2) / 2
        if (answer.size < 1 + idBytes + p.bytes || answer[0] != mode + 0x40) return null
        for (k in 0 until idBytes) if (answer[1 + k] != p.command.substring(2 + k * 2, 4 + k * 2).toInt(16)) return null
        val data = IntArray(p.bytes) { answer[1 + idBytes + it] }
        return p.decode(data).takeIf { plausible(p.key, it) }
    }
}
