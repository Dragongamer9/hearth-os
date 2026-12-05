package dev.hearthos.truck.data

/**
 * OBD-II over an ELM327-style adapter (Bluetooth): what to ask, and what the answers mean, in US units. The truck
 * answers standard readings (mode 01) and GM's own (mode 22) for the transmission's temperature; trouble codes come
 * from mode 03 and are cleared with mode 04.
 */
object Obd {
    /** Sent once after connecting: reset, no echo, no line feeds, no spaces, no headers, find the protocol. */
    val INIT = listOf("ATZ", "ATE0", "ATL0", "ATS0", "ATH0", "ATSP0")

    /** The standard readings asked in turn: (command, name). */
    val POLL = listOf(
        "010D" to "speed", "010C" to "rpm", "0105" to "coolant", "012F" to "fuel", "0142" to "battery",
        "0146" to "outside", "015E" to "fuelrate", "01A6" to "odometer",
    )

    /** GM's transmission fluid temperature (mode 22, PID 1940). */
    const val GM_TRANS = "221940"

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
