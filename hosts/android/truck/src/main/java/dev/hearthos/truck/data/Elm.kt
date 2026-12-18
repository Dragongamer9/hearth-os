package dev.hearthos.truck.data

/**
 * The ELM327 (and STN, OBDLink's chip) side of listening to the CAN bus: what the adapter's monitor lines mean, which
 * ids to listen to in turn when it can't keep up, and the rule that Hearth Truck only ever reads.
 */
object Elm {
    /** One line the adapter sent while monitoring. */
    sealed class Line {
        data class Frame(val id: Int, val data: ByteArray, val extended: Boolean) : Line()
        /** The adapter's buffer overflowed: the bus is faster than its link to the phone (it stops listening). */
        data object BufferFull : Line()
        data object Stopped : Line()
        data object CanError : Line()
        data object NoData : Line()
        /** "?": the adapter doesn't know the command (a clone without AT MA). */
        data object Unknown : Line()
        data object Other : Line()
    }

    private fun isHex(s: String) = s.isNotEmpty() && s.all { it.isDigit() || it in 'A'..'F' }

    /**
     * A monitor line with headers on: "0C9 00 09 DC 00 21 01 00 00" (spaces on), "0C90009DC0021010000" (spaces off),
     * "18 DA F1 10 …" / "18DAF110…" (29-bit), with or without the length digit (AT D1) and "<RX ERROR" / "<DATA ERROR"
     * marks (the frame still counts when its bytes are whole).
     */
    fun line(raw: String): Line {
        val t = raw.trim().uppercase().removePrefix(">").trim()
        if (t.isEmpty()) return Line.Other
        when {
            t.contains("BUFFER FULL") -> return Line.BufferFull
            t == "STOPPED" || t.startsWith("STOPPED") -> return Line.Stopped
            t.contains("CAN ERROR") || t.contains("BUS ERROR") || t.contains("BUS BUSY") || t.startsWith("LV RESET") -> return Line.CanError
            t.contains("NO DATA") -> return Line.NoData
            t == "?" -> return Line.Unknown
        }
        val body = t.substringBefore('<').trim()
        val parts = body.split(' ').filter { it.isNotEmpty() }
        if (parts.isEmpty() || !parts.all(::isHex)) return Line.Other
        if (parts.size > 1) {
            // spaces on: 11-bit "0C9 …" or 29-bit "18 DA F1 10 …"
            return if (parts[0].length == 3) {
                Line.Frame(parts[0].toInt(16), bytes(parts.drop(1).let(::dropLength)) ?: return Line.Other, false)
            } else if (parts[0].length == 2 && parts.size >= 4 && parts.take(4).all { it.length == 2 }) {
                Line.Frame(parts.take(4).joinToString("").toLong(16).toInt(), bytes(parts.drop(4).let(::dropLength)) ?: return Line.Other, true)
            } else Line.Other
        }
        val s = parts[0]
        // spaces off: 3 id digits then whole bytes (11-bit); 8 then whole bytes (29-bit)
        return when {
            s.length >= 3 && (s.length - 3) % 2 == 0 && s.length <= 3 + 16 -> Line.Frame(s.substring(0, 3).toInt(16), hexBytes(s.substring(3)), false)
            s.length >= 8 && (s.length - 8) % 2 == 0 && s.length <= 8 + 16 -> Line.Frame(s.substring(0, 8).toLong(16).toInt(), hexBytes(s.substring(8)), true)
            else -> Line.Other
        }
    }

    /** With AT D1 the first item after the id is the length (one digit): drop it when it says how many follow. */
    private fun dropLength(p: List<String>): List<String> =
        if (p.isNotEmpty() && p[0].length == 1 && p[0].toInt(16) == p.size - 1) p.drop(1) else p

    private fun bytes(p: List<String>): ByteArray? = if (p.size <= 8 && p.all { it.length == 2 }) ByteArray(p.size) { p[it].toInt(16).toByte() } else null

    private fun hexBytes(s: String) = ByteArray(s.length / 2) { s.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

    /** Everything one listening window gave: the frames, and how many times the buffer overflowed or the bus errored. */
    data class Window(val frames: List<Pair<Int, ByteArray>>, val bufferFull: Int, val canErrors: Int, val unknown: Boolean, val noData: Boolean)

    fun window(text: String): Window {
        val frames = ArrayList<Pair<Int, ByteArray>>()
        var full = 0; var err = 0; var unk = false; var none = false
        for (l in text.split('\r', '\n')) when (val x = line(l)) {
            is Line.Frame -> if (!x.extended) frames.add(x.id to x.data)
            Line.BufferFull -> full++
            Line.CanError -> err++
            Line.Unknown -> unk = true
            Line.NoData -> none = true
            else -> {}
        }
        return Window(frames, full, err, unk, none)
    }

    /** What the adapter said it is (ATI: "ELM327 v1.5"; STI: "STN2120 v5.6.19", or "?" on an ELM). */
    fun isStn(sti: String): Boolean = sti.uppercase().contains("STN")

    /**
     * Which ids to listen to in this round when the adapter can't take the whole bus: the ones the screens use
     * every round (speed, rpm, steering, brake, gear), then the rest in turn, `perRound` at a time. An STN chip takes
     * several ids in one window (its pass filters); an ELM one id per window.
     */
    fun plan(known: List<Int>, round: Int, perRound: Int = 4): List<Int> {
        val always = ALWAYS.filter { it in known }
        val rest = known.filter { it !in always }.sorted()
        if (rest.isEmpty()) return always
        val start = (round * perRound) % rest.size
        val turn = (0 until minOf(perRound, rest.size)).map { rest[(start + it) % rest.size] }
        return always + turn
    }

    /** Heard every round: engine status (rpm), speed, steering, brake pedal, gear. */
    val ALWAYS = listOf(0x0C9, 0x3E9, 0x1E5, 0x0F1, 0x1F5)

    /**
     * RED FLAG (the owner): Hearth Truck never writes to the truck. Only these may be sent to the adapter: its own
     * setup and listening commands, OBD-II readings (mode 01, 02, 03, 07, 09, 0A) and GM's read-by-number (mode 22).
     * Never: clearing codes (mode 04) unless the owner pressed Clear, writes (2E, 3B), actuators (2F, AE), security
     * (27), routines (31), sessions or resets (10, 11, 28, 85), clearing (14), programming (34–37), raw frames, or
     * any adapter command that would send on the bus. Returns why it's refused, or null when it may be sent.
     */
    /** What stops monitoring: one character that isn't a return (a lone return repeats the last command). */
    const val STOP_MONITOR = "X"

    /** Whether the adapter took silent monitoring (anything but "?"). */
    fun silentOk(reply: String): Boolean = !reply.contains("?") && reply.uppercase().contains("OK")

    /** How long a command may take before the adapter's ">": a broadcast read can take a few seconds. */
    fun answerMs(command: String): Long = when {
        command.startsWith("AT") || command.startsWith("ST") -> 3_000
        else -> 6_000
    }

    fun refuse(command: String, ownerClear: Boolean = false): String? {
        val c = command.replace(" ", "").uppercase()
        // never a lone return: an ELM repeats its last command on one (Dec 12); monitoring is stopped with one other character
        if (c.isEmpty()) return "an empty line makes the adapter repeat its last command"
        if (c.any { it == '\r' || it == '\n' }) return "more than one command"
        if (c.startsWith("AT")) {
            val a = c.substring(2)
            if (AT_OK.any { Regex(it).matches(a) }) return null
            if (a.startsWith("SH")) {
                val h = a.substring(2)
                return if (h in HEADERS_OK) null else "header $h isn't a diagnostic request id"
            }
            return "adapter command AT$a isn't on the read-only list"
        }
        if (c.startsWith("ST")) {
            if (ST_OK.any { Regex(it).matches(c) }) return null
            return "STN command $c isn't on the read-only list"
        }
        if (!c.all { it.isDigit() || it in 'A'..'F' }) return "not a command Hearth Truck sends"
        if (c.length < 2) return "too short"
        val mode = c.substring(0, 2)
        return when (mode) {
            "01", "02", "09" -> if (c.length in 4..7) null else "mode $mode with the wrong length"
            "03", "07", "0A" -> if (c.length == 2) null else "mode $mode takes nothing after it"
            "22" -> if (c.length in 6..7) null else "mode 22 needs one 4-digit number"
            "04" -> if (ownerClear && c == "04") null else "clearing codes (mode 04) needs the owner to press Clear"
            else -> "mode $mode can change the truck; Hearth Truck only reads"
        }
    }

    private val AT_OK = listOf(
        "Z", "WS", "D", "I", "@1", "RV", "DP", "DPN", "MA",
        "E[01]", "L[01]", "S[01]", "H[01]", "D[01]", "M0", "CAF[01]", "CSM[01]", "AT[012]", "AR",
        "SP[0-9A-C]", "SPA[0-9A-C]", "TP[0-9A-C]", "ST[0-9A-F]{2}",
        "CRA", "CRA[0-9A-FX]{3}", "CRA[0-9A-FX]{8}", "CF[0-9A-F]{3}", "CF[0-9A-F]{8}", "CM[0-9A-F]{3}", "CM[0-9A-F]{8}",
    )
    private val ST_OK = listOf("STI", "STDI", "STMA", "STM", "STFAC", "STFCP", "STFAP[0-9A-F]{3},[0-9A-F]{3}")
    /**
     * The functional request id, the engine/transmission modules' request ids, and GM's body-module request ids
     * (0x240–0x25F; the body control module, which keeps the tire pressures, is 0x241, answering on 0x641). A header
     * only says who's asked; the service byte (22 = read) is what refuse() checks.
     */
    private val HEADERS_OK = setOf("7DF", "7E0", "7E1", "7E2", "7E3", "7E4", "7E5", "7E6", "7E7") + (0x240..0x25F).map { "%03X".format(it) }
}
