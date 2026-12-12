package dev.hearthos.truck.data

/**
 * OBD-II over an ELM327-style adapter (Bluetooth): what to ask, and what the answers mean, in US units. The truck
 * answers standard readings (mode 01) and GM's own (mode 22) for the transmission's temperature; trouble codes come
 * from mode 03 and are cleared with mode 04.
 */
object Obd {
    /**
     * Sent once after connecting: the adapter's settings to defaults (ATD; never ATZ, which restarts it), no echo, no
     * line feeds, no spaces, no headers, and the truck's own protocol, CAN 11-bit 500k (ATSP6), never a search that
     * tries other speeds on the truck's bus (the owner's traction and StabiliTrak lights, Dec 12).
     */
    fun init(protocol: String = "6"): List<String> = listOf("ATD", "ATE0", "ATL0", "ATS0", "ATH0", "ATSP$protocol")

    /** Whether the truck answered the first reading on the set protocol (else: one auto search, once). */
    fun answered(reply: String): Boolean {
        val u = reply.uppercase()
        return !(u.contains("NO DATA") || u.contains("UNABLE TO CONNECT") || u.contains("CAN ERROR") || u.contains("BUS INIT") || u.contains("ERROR") || u.isBlank())
    }

    /** The standard readings asked in turn: (command, name). */
    val POLL = listOf(
        "010D" to "speed", "010C" to "rpm", "0105" to "coolant", "012F" to "fuel", "0142" to "battery",
        "0146" to "outside", "015E" to "fuelrate", "01A6" to "odometer",
        "0104" to "load", "0111" to "throttle", "010F" to "intake", "015C" to "oiltemp",
        "011F" to "runtime", "0131" to "sincecleared", "0121" to "withlight",
    )

    /** Asked with the codes: readiness (and the light), the code that saved the freeze frame and its readings, the VIN. */
    const val READINESS = "0101"
    val FREEZE = listOf("020200" to "code", "020D00" to "speed", "020C00" to "rpm", "020500" to "coolant", "020400" to "load", "021100" to "throttle")
    const val VIN = "0902"

    /** Emissions readiness: whether the check engine light is on, how many codes, and which tests are done or not. */
    data class Readiness(val lightOn: Boolean, val codes: Int, val done: List<String>, val notDone: List<String>)

    private val GAS_TESTS = listOf("Catalyst", "Heated catalyst", "Fuel vapor (EVAP)", "Secondary air", "A/C refrigerant", "Oxygen sensors", "Oxygen sensor heaters", "EGR / VVT")
    private val DIESEL_TESTS = listOf("NMHC catalyst", "NOx / SCR", "", "Boost pressure", "", "Exhaust gas sensor", "Particulate filter", "EGR / VVT")

    /** Mode 01 PID 01 (41 01 A B C D). */
    fun readiness(answer: List<Int>?): Readiness? {
        if (answer == null || answer.size < 6 || answer[0] != 0x41 || answer[1] != 0x01) return null
        val (a, b, c, d) = listOf(answer[2], answer[3], answer[4], answer[5])
        val names = if (b and 0x08 != 0) DIESEL_TESTS else GAS_TESTS
        val done = ArrayList<String>(); val notDone = ArrayList<String>()
        // misfire, fuel system, components: supported in B bits 0–2, not done in bits 4–6
        listOf("Misfire", "Fuel system", "Components").forEachIndexed { k, n -> if (b shr k and 1 == 1) (if (b shr (k + 4) and 1 == 1) notDone else done).add(n) }
        names.forEachIndexed { k, n -> if (n.isNotEmpty() && c shr k and 1 == 1) (if (d shr k and 1 == 1) notDone else done).add(n) }
        return Readiness(a and 0x80 != 0, a and 0x7F, done, notDone)
    }

    /** Mode 09 PID 02's answer (one or several lines, with or without "0:" frame numbers) as the 17-letter VIN. */
    fun vin(answer: String): String? {
        val hex = answer.uppercase().lines().map { it.trim().replace(" ", "") }
            .filter { it.isNotEmpty() && !it.startsWith("SEARCHING") }
            .map { it.substringAfter(':') }
            .filter { it.all { c -> c.isDigit() || c in 'A'..'F' } }
            .joinToString("")
        val at = hex.indexOf("4902")
        if (at < 0) return null
        val bytes = hex.substring(at + 4).chunked(2).filter { it.length == 2 }.map { it.toInt(16) }
        val text = bytes.filter { it in 0x30..0x5A }.map { it.toChar() }.joinToString("")
        return text.takeLast(17).takeIf { it.length == 17 }
    }

    /** A freeze frame answer (42 PID 00 …) turned into a mode 01 answer, so value() reads it. */
    fun freezeAsLive(answer: List<Int>?): List<Int>? {
        if (answer == null || answer.size < 4 || answer[0] != 0x42) return null
        return listOf(0x41, answer[1]) + answer.drop(3)
    }

    /** GM's transmission fluid temperature (mode 22, PID 1940). */
    const val GM_TRANS = "221940"

    /**
     * The adapter's own reading of the battery at the OBD port (ELM "ATRV": "12.6V"), for trucks whose engine module
     * doesn't answer 0142 (the owner's Battery showed "--", Dec 12). Null when it isn't a voltage.
     */
    fun atrv(answer: String): Double? =
        Regex("(\\d{1,2}\\.\\d)\\s*V", RegexOption.IGNORE_CASE).find(answer)?.groupValues?.get(1)?.toDoubleOrNull()?.takeIf { it in 5.0..20.0 }

    /** An adapter's answer as bytes: spaces, prompts and "SEARCHING..." taken out; null when it said no. */
    fun bytes(answer: String): List<Int>? {
        val clean = answer.uppercase().replace("SEARCHING...", "").replace(">", "").replace("\r", "\n")
        val line = clean.lines().map { it.replace(" ", "").trim() }.firstOrNull { it.isNotEmpty() && it.all { c -> c.isDigit() || c in 'A'..'F' } }
            ?: return null
        if (line.length % 2 != 0) return null
        return line.chunked(2).map { it.toInt(16) }
    }

    private fun cToF(c: Double) = c * 9.0 / 5.0 + 32.0

    /**
     * A mode 01 answer's value in US units, or null when it isn't that reading's answer.
     * Speed mph, rpm, °F, fuel %, volts, gallons an hour, miles.
     */
    fun value(command: String, answer: List<Int>): Double? {
        if (command.length < 4) return null
        val mode = command.substring(0, 2).toInt(16)
        if (answer.size < 3 || answer[0] != mode + 0x40) return null
        if (mode == 0x22) {
            // 62 19 40 XX
            if (answer.size < 4 || command.length < 6 || answer[1] != command.substring(2, 4).toInt(16) || answer[2] != command.substring(4, 6).toInt(16)) return null
            return when (command) {
                GM_TRANS -> cToF(answer[3] - 40.0)
                else -> null
            }
        }
        val pid = command.substring(2, 4).toInt(16)
        if (answer[1] != pid) return null
        val a = answer[2].toDouble()
        val b = answer.getOrNull(3)?.toDouble()
        return when (pid) {
            0x0D -> a * 0.621371
            0x0C -> b?.let { (a * 256 + it) / 4.0 }
            0x05 -> cToF(a - 40)
            0x2F -> a * 100.0 / 255.0
            0x42 -> b?.let { (a * 256 + it) / 1000.0 }
            0x46 -> cToF(a - 40)
            0x5E -> b?.let { (a * 256 + it) / 20.0 / 3.78541 }
            0x04 -> a * 100.0 / 255.0
            0x11 -> a * 100.0 / 255.0
            0x0F -> cToF(a - 40)
            0x5C -> cToF(a - 40)
            0x1F -> b?.let { (a * 256 + it) / 60.0 }
            0x31 -> b?.let { (a * 256 + it) * 0.621371 }
            0x21 -> b?.let { (a * 256 + it) * 0.621371 }
            0xA6 -> if (answer.size >= 6) ((answer[2].toLong() shl 24) + (answer[3].toLong() shl 16) + (answer[4].toLong() shl 8) + answer[5]).toDouble() / 10.0 * 0.621371 else null
            else -> null
        }
    }

    /** Mode 03's answer as trouble codes ("P0128"); empty for none. */
    fun codes(answer: List<Int>): List<String> {
        if (answer.isEmpty() || answer[0] != 0x43) return emptyList()
        // Some adapters put a count first (CAN): 43 01 01 28; others don't (43 01 28 00 00 00 00).
        var data = answer.drop(1)
        if (data.size % 2 == 1) data = data.drop(1)
        return data.chunked(2).filter { it.size == 2 && (it[0] != 0 || it[1] != 0) }.map { (hi, lo) ->
            val letter = "PCBU"[hi shr 6]
            val d1 = (hi shr 4) and 0x3
            val d2 = hi and 0xF
            "%c%d%X%02X".format(letter, d1, d2, lo)
        }
    }

    /** What a code means, in plain words: (what, how serious, safe to drive, usual fix). */
    data class Meaning(val what: String, val about: String, val serious: String, val safe: String, val fix: String)

    private val KNOWN = mapOf(
        "P059F" to Meaning("Grille shutters not working right", "The motor behind the grille that opens and closes the slats isn't moving them as told. Usually the shutter motor, broken or jammed slats, or ice.", "Not urgent", "Yes; watch coolant when towing in heat", "Shutter motor, or clear debris/ice"),
        "P0507" to Meaning("Idle speed too high", "The engine idles faster than it should. Often a vacuum leak or a dirty throttle body.", "Not urgent", "Yes", "Clean the throttle body, check for leaks"),
        "P0172" to Meaning("Running rich (bank 1)", "Too much fuel. Often a dirty air flow sensor or a leaking injector.", "Fix soon", "Yes", "MAF cleaning, injectors"),
        "P0101" to Meaning("Air flow sensor reading off", "The air flow sensor's reading doesn't match what the engine expects. Often dirty, or an air leak after it.", "Fix soon", "Yes", "Clean or replace the MAF, check the intake"),
        "P0521" to Meaning("Oil pressure sensor reading off", "The oil pressure reading doesn't make sense. Usually the sensor, but check the oil level first.", "Check the oil now", "Only if the oil level is right", "Oil pressure sensor"),
        "P0016" to Meaning("Cam and crank timing don't agree", "The camshaft and crankshaft positions don't line up as they should. Low oil, a sensor, or the timing chain.", "Fix soon", "Gently", "Check oil, then sensors or the chain"),
        "P0449" to Meaning("Fuel vapor vent valve", "The valve that vents the fuel vapor system isn't working right.", "Not urgent", "Yes", "EVAP vent valve"),
        "P0496" to Meaning("Fuel vapor purge flow when it shouldn't", "The purge valve lets vapor through when it should be shut. Can make it hard to start after filling up.", "Not urgent", "Yes", "Purge valve"),
        "P0457" to Meaning("Fuel vapor leak: gas cap loose", "The gas cap is loose or off.", "Not urgent", "Yes", "Tighten the gas cap until it clicks"),
        "P0128" to Meaning("Engine stays too cool", "The engine takes too long to warm up. Usually the thermostat is stuck a little open.", "Not urgent · fix soon", "Yes; heat and mileage suffer", "Thermostat, about \$40–120"),
        "P0420" to Meaning("Catalytic converter not cleaning well", "The converter isn't cleaning the exhaust as well as it should. Sometimes an oxygen sensor, sometimes the converter.", "Not urgent", "Yes", "Oxygen sensor \$50–150, converter \$500+"),
        "P0300" to Meaning("Engine misfiring", "One or more cylinders aren't firing right. A flashing check engine light means stop soon.", "Serious if flashing", "Carefully; avoid towing", "Plugs, coils or injectors"),
        "P0171" to Meaning("Running lean (bank 1)", "Too much air or too little fuel. Often a vacuum leak or a dirty air flow sensor.", "Fix soon", "Yes", "Vacuum leak, MAF cleaning"),
        "P0174" to Meaning("Running lean (bank 2)", "Too much air or too little fuel on the other side. Often a vacuum leak.", "Fix soon", "Yes", "Vacuum leak, MAF cleaning"),
        "P0442" to Meaning("Small fuel vapor leak", "A small leak in the fuel vapor system. Often the gas cap isn't tight.", "Not urgent", "Yes", "Tighten or replace the gas cap"),
        "P0455" to Meaning("Large fuel vapor leak", "A big leak in the fuel vapor system, often a loose gas cap or a cracked hose.", "Not urgent", "Yes", "Gas cap, purge valve, hoses"),
        "P0700" to Meaning("Transmission asked for a check", "The transmission's computer found a problem; it has its own code too.", "Fix soon", "Gently; avoid towing", "Read the transmission's code"),
        "P0218" to Meaning("Transmission too hot", "The transmission fluid got too hot, usually towing in heat or up long grades.", "Serious", "Pull over and let it cool", "Check fluid; use Tow/Haul"),
        "P0562" to Meaning("Battery voltage low", "The electrical system's voltage is low. Battery, alternator or a bad connection.", "Fix soon", "Yes, but it may not restart", "Battery or alternator test"),
    )

    fun meaning(code: String): Meaning = KNOWN[code] ?: Meaning(
        "Trouble code $code",
        "This code isn't in Hearth Truck's list yet. A shop or the service manual will know it.",
        "Unknown", "Check the dashboard warnings", "Ask a shop (Copy for the shop)",
    )
}
