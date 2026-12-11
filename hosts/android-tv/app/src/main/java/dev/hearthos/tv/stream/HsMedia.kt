package dev.hearthos.tv.stream

import java.util.TreeMap

/**
 * Hearth Stream's picture and sound as datagrams (docs/HEARTH-STREAM.md), the same as hosts/hearth-stream/src/media.rs:
 * each encoded frame is cut into equal shards, every block of up to [MAX_K] shards gets Reed-Solomon parity shards, and
 * each datagram has a 26-byte header:
 *
 *   0..2 "HS" · 2 kind (1 picture, 2 sound, 3 hello) · 3 flags (1 a whole picture) · 4..8 frame number ·
 *   8 block · 9 blocks · 10 shard in the block · 11 data shards · 12 parity shards · 13 zero ·
 *   14..18 the frame's length · 18..26 its time in microseconds (all big-endian).
 */
object HsMedia {
    const val HEADER = 26
    const val SHARD = 1024
    const val MAX_K = 200
    const val KIND_VIDEO = 1
    const val KIND_AUDIO = 2
    const val KIND_HELLO = 3
    const val FLAG_KEY = 1

    /** The session's ports from its base (Hearth Link's tunnel opens the same: TCP base, UDP base + 9 and + 11). */
    const val VIDEO_OFF = 9
    const val AUDIO_OFF = 11

    /** The player's hello datagram (to the picture's and the sound's ports, every half second: it keeps the way open). */
    fun hello(): ByteArray = ByteArray(HEADER).also { it[0] = 'H'.code.toByte(); it[1] = 'S'.code.toByte(); it[2] = KIND_HELLO.toByte() }

    /** The data shards in each block, for [n] shards in [blocks] blocks (the same on both sides). */
    fun blockKs(n: Int, blocks: Int): List<Int> {
        val b = blocks.coerceAtLeast(1)
        val base = n / b
        val extra = n % b
        return (0 until b).map { base + if (it < extra) 1 else 0 }
    }

    /** Parity shards for [k] data shards at [pct] percent (at least one when pct > 0, never past 255 in all). */
    fun parityFor(k: Int, pct: Int): Int {
        if (pct == 0 || k == 0) return 0
        val m = ((k * pct + 99) / 100).coerceAtLeast(1)
        return m.coerceAtMost(255 - k)
    }

    /** One frame as datagrams (the host's side; here for the tests, which check both directions). */
    fun packetize(data: ByteArray, kind: Int, flags: Int, frame: Long, ptsUs: Long, fecPct: Int): List<ByteArray> {
        val len = data.size
        val s = minOf(SHARD, maxOf(len, 1))
        val n = maxOf((len + s - 1) / s, 1)
        val blocks = maxOf((n + MAX_K - 1) / MAX_K, 1)
        val ks = blockKs(n, blocks)
        val out = ArrayList<ByteArray>()
        var at = 0
        for ((b, k) in ks.withIndex()) {
            val m = parityFor(k, fecPct)
            val shards = Array(k + m) { i ->
                val sh = ByteArray(s)
                if (i < k) {
                    val from = minOf((at + i) * s, len)
                    val to = minOf((at + i + 1) * s, len)
                    System.arraycopy(data, from, sh, 0, to - from)
                }
                sh
            }
            if (m > 0) ReedSolomon(k, m).encode(shards)
            val mSent = shards.size - k
            for ((i, sh) in shards.withIndex()) {
                val d = ByteArray(HEADER + s)
                d[0] = 'H'.code.toByte(); d[1] = 'S'.code.toByte()
                d[2] = kind.toByte(); d[3] = flags.toByte()
                putU32(d, 4, frame)
                d[8] = b.toByte(); d[9] = blocks.toByte()
                d[10] = i.toByte(); d[11] = k.toByte(); d[12] = mSent.toByte(); d[13] = 0
                putU32(d, 14, len.toLong())
                for (j in 0 until 8) d[18 + j] = (ptsUs ushr (56 - 8 * j)).toByte()
                System.arraycopy(sh, 0, d, HEADER, s)
                out.add(d)
            }
            at += k
        }
        return out
    }

    private fun putU32(d: ByteArray, at: Int, v: Long) {
        for (j in 0 until 4) d[at + j] = (v ushr (24 - 8 * j)).toByte()
    }

    private fun u8(d: ByteArray, i: Int) = d[i].toInt() and 0xff
    private fun u32(d: ByteArray, i: Int): Long = (0 until 4).fold(0L) { a, j -> (a shl 8) or u8(d, i + j).toLong() }

    data class Head(val kind: Int, val flags: Int, val frame: Long, val block: Int, val blocks: Int, val idx: Int, val k: Int, val m: Int, val len: Long, val ptsUs: Long)

    fun head(d: ByteArray, n: Int = d.size): Head? {
        if (n < HEADER || d[0] != 'H'.code.toByte() || d[1] != 'S'.code.toByte()) return null
        val pts = (0 until 8).fold(0L) { a, j -> (a shl 8) or u8(d, 18 + j).toLong() }
        return Head(u8(d, 2), u8(d, 3), u32(d, 4), u8(d, 8), u8(d, 9), u8(d, 10), u8(d, 11), u8(d, 12), u32(d, 14), pts)
    }

    /** A whole frame, back together. */
    class Frame(val frame: Long, val key: Boolean, val ptsUs: Long, val data: ByteArray)

    private class Part(val len: Int, val flags: Int, val ptsUs: Long, val s: Int, blocks: Int) {
        val pending = arrayOfNulls<Array<ByteArray?>>(blocks)
        val done = arrayOfNulls<ByteArray>(blocks)
    }

    /**
     * Puts one kind's frames back together (media.rs's Assembler). Frames come in order; one that can't be finished by
     * the time a newer one is finished is counted as lost (the player then asks for a whole picture).
     */
    class Assembler {
        private val parts = TreeMap<Long, Part>()
        private var last: Long? = null
        /** Frames given up on so far. */
        var lost = 0L
            private set
        /** Frames finished so far. */
        var done = 0L
            private set
        /** Blocks that were rebuilt from parity. */
        var rebuilt = 0L
            private set

        /** Takes a datagram ([n] bytes of [d]); gives the frame it finished, if any. */
        fun push(d: ByteArray, n: Int = d.size): Frame? {
            val h = head(d, n) ?: return null
            if (h.kind == KIND_HELLO || h.k == 0 || h.blocks == 0 || h.block >= h.blocks || h.idx >= h.k + h.m) return null
            val l = last
            // Older than the last finished one (or a frame number that wrapped far back): too late.
            if (l != null && h.frame <= l && l - h.frame < 0x7fffffffL) return null
            val s = n - HEADER
            if (s <= 0) return null
            val p = parts.getOrPut(h.frame) { Part(h.len.toInt(), h.flags, h.ptsUs, s, h.blocks) }
            if (p.s != s || p.done.size != h.blocks || p.len.toLong() != h.len) return null
            val b = h.block
            if (p.done[b] != null) return null
            val k = h.k
            val m = h.m
            val shards = p.pending[b] ?: arrayOfNulls<ByteArray>(k + m).also { p.pending[b] = it }
            if (shards.size != k + m) return null
            shards[h.idx] = d.copyOfRange(HEADER, n)
            if (shards.count { it != null } < k) return null
            // The block: straight from its data shards, else rebuilt from parity.
            if ((0 until k).any { shards[it] == null }) {
                if (m == 0 || !ReedSolomon(k, m).reconstructData(shards)) return null
                rebuilt++
            }
            val blockData = ByteArray(k * s)
            for (i in 0 until k) System.arraycopy(shards[i]!!, 0, blockData, i * s, s)
            p.done[b] = blockData
            p.pending[b] = null
            if (p.done.any { it == null }) return null
            parts.remove(h.frame)
            val all = ByteArray(p.len)
            var at = 0
            for (blk in p.done) {
                val c = minOf(blk!!.size, p.len - at)
                if (c <= 0) break
                System.arraycopy(blk, 0, all, at, c)
                at += c
            }
            // Everything older than this one is now lost.
            parts.headMap(h.frame, false).clear()
            if (l != null && h.frame > l) lost += h.frame - l - 1
            last = h.frame
            done++
            // A runaway backlog of unfinished frames (a stream from a confused sender) is let go.
            while (parts.size > 64) parts.pollFirstEntry()
            return Frame(h.frame, p.flags and FLAG_KEY != 0, p.ptsUs, all)
        }
    }

    /** The controller's buttons as a Pad message carries them (media.rs `pad`). */
    object Pad {
        const val UP = 0x0001
        const val DOWN = 0x0002
        const val LEFT = 0x0004
        const val RIGHT = 0x0008
        const val START = 0x0010
        const val BACK = 0x0020
        const val LS = 0x0040
        const val RS = 0x0080
        const val LB = 0x0100
        const val RB = 0x0200
        const val GUIDE = 0x0400
        const val A = 0x1000
        const val B = 0x2000
        const val X = 0x4000
        const val Y = 0x8000
    }
}
