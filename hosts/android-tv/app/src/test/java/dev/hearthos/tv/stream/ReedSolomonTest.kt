package dev.hearthos.tv.stream

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The TV's Reed-Solomon against the host's: the parity below is what reed-solomon-erasure (galois_8) makes for these
 * three shards (hosts/hearth-stream/src/media.rs `parity_is_what_the_tv_player_expects` checks the same numbers on the
 * Rust side), so a picture the PC protects is rebuilt the same way here.
 */
class ReedSolomonTest {
    private fun b(vararg v: Int) = ByteArray(v.size) { v[it].toByte() }

    @Test fun parityMatchesTheHosts() {
        val s = arrayOf(b(7, 38, 69, 100), b(131, 162, 193, 224), b(255, 30, 61, 92), ByteArray(4), ByteArray(4))
        ReedSolomon(3, 2).encode(s)
        assertArrayEquals(b(123, 154, 185, 216), s[3])
        assertArrayEquals(b(121, 226, 28, 160), s[4])
    }

    @Test fun theMatrixIsVandermondeMadeSystematic() {
        val m = ReedSolomon(3, 2).matrix
        assertEquals(listOf(1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1, 1, 15, 8, 6), (0 until 5).flatMap { r -> (0 until 3).map { c -> m[r, c] } })
    }

    @Test fun theFieldIsTheHosts() {
        // Polynomial 29 (0x11D), generator 2.
        assertEquals(29, Gf.EXP[8])
        assertEquals(1, Gf.mul(Gf.div(1, 0x53), 0x53))
        for (a in 1..255) for (x in listOf(1, 2, 0x53, 0xff)) assertEquals(a, Gf.div(Gf.mul(a, x), x))
    }

    @Test fun anyKShardsRebuildTheData() {
        val k = 10; val m = 4
        val data = Array(k) { i -> ByteArray(64) { (i * 64 + it).toByte() } }
        val all = Array(k + m) { if (it < k) data[it].copyOf() else ByteArray(64) }
        ReedSolomon(k, m).encode(all)
        for (lost in listOf(listOf(0, 1, 2, 3), listOf(9, 10, 11, 12), listOf(3, 7), listOf(13))) {
            val got: Array<ByteArray?> = Array(k + m) { if (it in lost) null else all[it].copyOf() }
            assertTrue(ReedSolomon(k, m).reconstructData(got))
            for (i in 0 until k) assertArrayEquals("lost $lost, shard $i", data[i], got[i])
        }
        // More lost than the parity: can't.
        assertFalse(ReedSolomon(k, m).reconstructData(Array(k + m) { if (it < 5) null else all[it] }))
    }
}
