package dev.hearthos.truck.data

import java.io.File

/**
 * Listen to the CAN box while driving (the owner, Dec 5: "Ok let's do it"). The box behind the radio sends what it
 * hears on the truck's bus to the radio over a serial line, in its maker's own framing. Nobody has published the
 * framing for GM boxes, so this records a minute of it, cuts it into messages (Raise: 2E, kind, length, data,
 * checksum; Hiworld: 5A A5, length, kind, data, checksum), says which maker it looks like, and lists each different
 * message once with how often it came and when it changed, so the readings can be decoded from the report.
 */
object CanListen {
    /** The serial speeds these boxes use (Raise and most others 38400; some Hiworld 115200). */
    val SPEEDS = listOf(38400, 19200, 115200)

    data class Heard(val atMs: Long, val bytes: ByteArray)

    /** One kind of message: its first bytes, how many came, and the different payloads seen (in order). */
    data class Kind(val key: String, val count: Int, val payloads: List<String>)

    data class Guess(val maker: String, val messages: Int, val kinds: List<Kind>, val leftover: Int) {
        val words: String get() = when {
            messages == 0 && leftover == 0 -> "Nothing came in: drive or open a door while it listens"
            messages == 0 -> "Bytes came in but no messages were found (${leftover} bytes)"
            else -> "Looks like a $maker box: $messages messages, ${kinds.size} kinds"
        }
    }

    /** Asks the system to set the line's speed (the radio's own app usually has; this may not be allowed). */
    fun setSpeed(path: String, baud: Int): Boolean = runCatching {
        Runtime.getRuntime().exec(arrayOf("stty", "-F", path, baud.toString(), "raw", "-echo")).waitFor() == 0
    }.getOrDefault(false)

    /** Records `seconds` from a line, telling `progress` (0..1) as it goes. */
    fun record(path: String, seconds: Int, progress: (Float) -> Unit = {}): List<Heard> {
        val out = ArrayList<Heard>()
        runCatching {
            File(path).inputStream().use { input ->
                val t0 = System.currentTimeMillis()
                val until = t0 + seconds * 1000L
                val buf = ByteArray(512)
                var total = 0
                var shown = 0f
                while (System.currentTimeMillis() < until && total < 2_000_000) {
                    if (input.available() > 0) {
                        val n = input.read(buf)
                        if (n > 0) {
                            out.add(Heard(System.currentTimeMillis() - t0, buf.copyOf(n)))
                            total += n
                        }
                    } else Thread.sleep(15)
                    val now = ((System.currentTimeMillis() - t0) / (seconds * 1000f)).coerceIn(0f, 1f)
                    if (now - shown >= 0.01f) {
                        shown = now
                        progress(now)
                    }
                }
            }
        }
        progress(1f)
        return out
    }

    /** Everything heard as one run of bytes (or its first `max`). */
    fun joined(heard: List<Heard>, max: Int = Int.MAX_VALUE): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        for (h in heard) {
            if (out.size() >= max) break
            out.write(h.bytes)
        }
        return out.toByteArray()
    }

    private fun hex(b: ByteArray, from: Int, to: Int) = (from until to).joinToString(" ") { "%02X".format(b[it].toInt() and 0xFF) }

    /** Raise framing: 2E kind len data… checksum, where checksum = 0xFF - (kind + len + data) & 0xFF. */
    fun raiseAt(b: ByteArray, i: Int): Int? {
        if (i + 3 >= b.size || (b[i].toInt() and 0xFF) != 0x2E) return null
        val len = b[i + 2].toInt() and 0xFF
        val end = i + 3 + len
        if (end >= b.size) return null
        var sum = (b[i + 1].toInt() and 0xFF) + len
        for (k in i + 3 until end) sum += b[k].toInt() and 0xFF
        return if ((0xFF - (sum and 0xFF)) == (b[end].toInt() and 0xFF)) end + 1 else null
    }

    /** Hiworld framing: 5A A5 len kind data… checksum, where checksum = (len + kind + data - 1) & 0xFF. */
    fun hiworldAt(b: ByteArray, i: Int): Int? {
        if (i + 4 >= b.size || (b[i].toInt() and 0xFF) != 0x5A || (b[i + 1].toInt() and 0xFF) != 0xA5) return null
        val len = b[i + 2].toInt() and 0xFF
        val end = i + 4 + len
        if (end >= b.size) return null
        var sum = 0
        for (k in i + 2 until end) sum += b[k].toInt() and 0xFF
        return if (((sum - 1) and 0xFF) == (b[end].toInt() and 0xFF)) end + 1 else null
    }

    /** Cuts what was heard into messages and says which maker's framing fits. */
    fun guess(heard: List<Heard>): Guess {
        val all = joined(heard)
        fun cut(frame: (ByteArray, Int) -> Int?, keyLen: Int): Pair<List<Pair<String, String>>, Int> {
            val msgs = ArrayList<Pair<String, String>>()
            var i = 0
            var skipped = 0
            while (i < all.size) {
                val end = frame(all, i)
                if (end != null) {
                    msgs.add(hex(all, i, i + keyLen) to hex(all, i + keyLen, end - 1))
                    i = end
                } else {
                    i++
                    skipped++
                }
            }
            return msgs to skipped
        }
        val (raise, rLeft) = cut(::raiseAt, 2)
        val (hiworld, hLeft) = cut(::hiworldAt, 4)
        val (maker, msgs, left) = if (raise.size >= hiworld.size) Triple("Raise", raise, rLeft) else Triple("Hiworld", hiworld, hLeft)
        if (msgs.isEmpty()) return Guess("unknown", 0, emptyList(), all.size)
        val kinds = msgs.groupBy { it.first }.map { (key, list) ->
            val changes = ArrayList<String>()
            for ((_, payload) in list) if (changes.lastOrNull() != payload) changes.add(payload)
            Kind(key, list.size, changes.take(40))
        }.sortedByDescending { it.count }
        return Guess(maker, msgs.size, kinds, left)
    }

    /** The listening report: the maker, every kind of message once with its changes, and the first raw bytes. */
    fun report(path: String, speed: Int, speedSet: Boolean, heard: List<Heard>, g: Guess, model: String): String = buildString {
        appendLine("Hearth Truck · Listen to the CAN box")
        appendLine("Head unit: $model · line $path · ${speed} baud${if (speedSet) "" else " (speed not set: left as the radio had it)"}")
        appendLine("Heard ${heard.sumOf { it.bytes.size }} bytes in ${heard.lastOrNull()?.atMs?.div(1000) ?: 0} s")
        appendLine(g.words)
        appendLine()
        g.kinds.forEach { k ->
            appendLine("${k.key} ×${k.count}")
            k.payloads.forEach { appendLine("    $it") }
        }
        appendLine()
        appendLine("First bytes:")
        val first = joined(heard, 600)
        appendLine(hex(first, 0, minOf(first.size, 600)))
    }
}
