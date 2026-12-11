package dev.hearthos.tv.stream

import dev.hearthos.tv.stream.HsMedia.Assembler
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The same cases as hosts/hearth-stream/src/media.rs's tests, on the TV's port of it. */
class HsMediaTest {
    private fun bytes(n: Int) = ByteArray(n) { (it * 31 + 7).toByte() }

    @Test fun aFrameComesBackWhole() {
        for (n in listOf(1, 100, HsMedia.SHARD, HsMedia.SHARD + 1, 50_000, 400_000)) {
            val data = bytes(n)
            val a = Assembler()
            var got: HsMedia.Frame? = null
            for (d in HsMedia.packetize(data, HsMedia.KIND_VIDEO, HsMedia.FLAG_KEY, 7, 1234, 20)) a.push(d)?.let { got = it }
            val f = got ?: throw AssertionError("not finished: $n bytes")
            assertEquals(7L, f.frame); assertTrue(f.key); assertEquals(1234L, f.ptsUs); assertEquals(n, f.data.size)
            assertArrayEquals("$n bytes", data, f.data)
        }
    }

    @Test fun lostDatagramsAreRebuiltFromParity() {
        val data = bytes(300_000)
        val ds = HsMedia.packetize(data, HsMedia.KIND_VIDEO, 0, 1, 0, 20)
        // Drop every 7th datagram: fewer per block than its parity shards.
        val a = Assembler()
        var got: HsMedia.Frame? = null
        for ((i, d) in ds.withIndex()) { if (i % 7 == 3) continue; a.push(d)?.let { got = it } }
        assertArrayEquals(data, got!!.data)
        assertTrue(a.rebuilt > 0)
    }

    @Test fun lostDataShardsAnywhereInABlockAreRebuilt() {
        // Every data shard of a block lost up to its parity count, in different places.
        val data = bytes(20 * 1024)
        val ds = HsMedia.packetize(data, HsMedia.KIND_VIDEO, 0, 5, 0, 20) // k = 20, m = 4
        assertEquals(24, ds.size)
        for (drop in listOf(setOf(0, 1, 2, 3), setOf(5, 11, 17, 19), setOf(0, 19, 20, 23))) {
            val a = Assembler()
            var got: HsMedia.Frame? = null
            for ((i, d) in ds.withIndex()) if (i !in drop) a.push(d)?.let { got = it }
            assertArrayEquals("dropped $drop", data, got!!.data)
        }
    }

    @Test fun tooManyLostAndTheFrameIsCountedLostWhenANewerOneArrives() {
        val a = Assembler()
        for (d in HsMedia.packetize(bytes(5000), HsMedia.KIND_VIDEO, 0, 1, 0, 20)) a.push(d)
        // Frame 2 loses half its datagrams (more than its parity can cover).
        for ((i, d) in HsMedia.packetize(bytes(20_000), HsMedia.KIND_VIDEO, 0, 2, 0, 20).withIndex()) if (i % 2 == 0) a.push(d)
        var f3: HsMedia.Frame? = null
        for (d in HsMedia.packetize(bytes(5000), HsMedia.KIND_VIDEO, 0, 3, 0, 20)) a.push(d)?.let { f3 = it }
        assertEquals(3L, f3?.frame)
        assertEquals(2L, a.done); assertEquals(1L, a.lost)
        // Frame 2's late datagrams are ignored now.
        for (d in HsMedia.packetize(bytes(20_000), HsMedia.KIND_VIDEO, 0, 2, 0, 20)) assertNull(a.push(d))
    }

    @Test fun soundIsSmallAndNeedsNoParity() {
        val ds = HsMedia.packetize(bytes(160), HsMedia.KIND_AUDIO, 0, 9, 20_000, 0)
        assertEquals(1, ds.size)
        assertEquals(HsMedia.HEADER + 160, ds[0].size)
        assertEquals(160, Assembler().push(ds[0])?.data?.size)
    }

    @Test fun blocksAreSplitEvenlyAndParityStaysInBounds() {
        assertEquals(listOf(134, 134, 133), HsMedia.blockKs(401, 3))
        assertEquals(40, HsMedia.parityFor(200, 20))
        assertEquals(5, HsMedia.parityFor(250, 20))
        assertEquals(1, HsMedia.parityFor(3, 20))
        assertEquals(0, HsMedia.parityFor(3, 0))
    }

    @Test fun junkIsIgnored() {
        val a = Assembler()
        assertNull(a.push("nonsense".toByteArray()))
        assertNull(a.push(HsMedia.hello()))
        val d = HsMedia.packetize(bytes(10), HsMedia.KIND_VIDEO, 0, 1, 0, 0)[0]
        d[10] = 9 // a shard past the end
        assertNull(a.push(d))
    }

    @Test fun theHeaderIsTheHostsByteForByte() {
        // frame 0x01020304, length 2500 (3 shards of 1024, one parity), time 0x0102030405060708 µs, a whole picture.
        val d = HsMedia.packetize(bytes(2500), HsMedia.KIND_VIDEO, HsMedia.FLAG_KEY, 0x01020304L, 0x0102030405060708L, 20)
        assertEquals(4, d.size)
        val h = d[3].copyOfRange(0, HsMedia.HEADER).map { it.toInt() and 0xff }
        assertEquals(listOf('H'.code, 'S'.code, 1, 1, 1, 2, 3, 4, 0, 1, 3, 3, 1, 0, 0, 0, 0x09, 0xC4, 1, 2, 3, 4, 5, 6, 7, 8), h)
        val head = HsMedia.head(d[3])!!
        assertEquals(0x01020304L, head.frame); assertEquals(2500L, head.len); assertEquals(0x0102030405060708L, head.ptsUs)
        // The hello datagram: "HS", kind 3, the rest zero.
        assertArrayEquals(ByteArray(26).also { it[0] = 'H'.code.toByte(); it[1] = 'S'.code.toByte(); it[2] = 3 }, HsMedia.hello())
    }

    @Test fun aDatagramInABiggerBufferIsReadToItsLength() {
        // The socket reads into a 4096-byte buffer; only the datagram's own bytes count.
        val d = HsMedia.packetize(bytes(700), HsMedia.KIND_AUDIO, 0, 1, 0, 0)[0]
        val buf = ByteArray(4096).also { System.arraycopy(d, 0, it, 0, d.size) }
        assertArrayEquals(bytes(700), Assembler().push(buf, d.size)!!.data)
    }
}
