package dev.hearthos.truck.data

/**
 * A small reader for DBC files (the CAN database format): messages (BO_), their signals (SG_) and the words for
 * their values (VAL_). Hearth Truck carries opendbc's GM Global A powertrain file (commaai/opendbc, MIT; see
 * src/main/resources/opendbc) and decodes the frames it hears at the OBD port with it.
 */
object Dbc {
    data class Signal(
        val name: String,
        val start: Int,
        val length: Int,
        /** true: Intel (@1, little-endian); false: Motorola (@0, big-endian). */
        val intel: Boolean,
        val signed: Boolean,
        val factor: Double,
        val offset: Double,
        val unit: String,
        val values: Map<Long, String> = emptyMap(),
    ) {
        /** The raw number in a frame, or null when the frame is too short for it. */
        fun raw(data: ByteArray): Long? {
            var v = 0L
            if (intel) {
                if ((start + length - 1) / 8 >= data.size) return null
                for (i in 0 until length) {
                    val pos = start + i
                    val bit = (data[pos / 8].toInt() shr (pos % 8)) and 1
                    v = v or (bit.toLong() shl i)
                }
            } else {
                var pos = start
                for (i in 0 until length) {
                    if (pos / 8 >= data.size || pos < 0) return null
                    val bit = (data[pos / 8].toInt() shr (pos % 8)) and 1
                    v = (v shl 1) or bit.toLong()
                    pos = if (pos % 8 == 0) pos + 15 else pos - 1
                }
            }
            if (signed && length in 1..63 && (v shr (length - 1)) and 1L == 1L) v -= (1L shl length)
            return v
        }

        /** The value with its factor and offset, in the file's own unit. */
        fun value(data: ByteArray): Double? = raw(data)?.let { it * factor + offset }

        /** The value's word ("Drive", "Opened") when the file names it. */
        fun word(data: ByteArray): String? = raw(data)?.let { values[it] }
    }

    data class Message(val id: Int, val name: String, val size: Int, val signals: List<Signal>)

    private val BO = Regex("""^BO_\s+(\d+)\s+(\w+)\s*:\s*(\d+)""")
    private val SG = Regex("""^\s*SG_\s+(\w+)\s*(?:\w+\s*)?:\s*(\d+)\|(\d+)@([01])([+-])\s*\(\s*([-+0-9.eE]+)\s*,\s*([-+0-9.eE]+)\s*\)\s*\[[^\]]*]\s*"([^"]*)"""")
    private val VAL = Regex("""^VAL_\s+(\d+)\s+(\w+)\s+(.*)$""")
    private val PAIR = Regex("""(-?\d+)\s+"([^"]*)"""")

    /** Reads a DBC file's text: its messages by id (standard 11-bit ids as they are). */
    fun parse(text: String): Map<Int, Message> {
        val msgs = LinkedHashMap<Int, Triple<String, Int, MutableList<Signal>>>()
        val vals = HashMap<Pair<Int, String>, Map<Long, String>>()
        var current: Int? = null
        for (line in text.lines()) {
            BO.find(line)?.let { m ->
                val id = m.groupValues[1].toLong().let { if (it and 0x80000000L != 0L) (it and 0x1FFFFFFFL) else it }.toInt()
                current = id
                msgs[id] = Triple(m.groupValues[2], m.groupValues[3].toInt(), ArrayList())
                return@let
            } ?: SG.find(line)?.let { m ->
                val id = current ?: return@let
                msgs[id]?.third?.add(
                    Signal(
                        m.groupValues[1], m.groupValues[2].toInt(), m.groupValues[3].toInt(), m.groupValues[4] == "1",
                        m.groupValues[5] == "-", m.groupValues[6].toDouble(), m.groupValues[7].toDouble(), m.groupValues[8],
                    )
                )
            } ?: VAL.find(line)?.let { m ->
                val id = m.groupValues[1].toLong().toInt()
                vals[id to m.groupValues[2]] = PAIR.findAll(m.groupValues[3]).associate { it.groupValues[1].toLong() to it.groupValues[2] }
            }
            if (line.isBlank()) current = null
        }
        return msgs.mapValues { (id, t) ->
            Message(id, t.first, t.second, t.third.map { s -> vals[id to s.name]?.let { s.copy(values = it) } ?: s })
        }
    }

    /** The GM Global A powertrain database Hearth Truck carries (read once). */
    val gm: Map<Int, Message> by lazy {
        val text = Dbc::class.java.classLoader?.getResourceAsStream("opendbc/gm_global_a_powertrain.dbc")?.bufferedReader()?.use { it.readText() }
        if (text == null) emptyMap() else parse(text)
    }
}
