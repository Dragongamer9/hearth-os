package dev.hearthos.tv.stream

/**
 * Reed-Solomon erasure coding over GF(2^8), written to match the Rust crate Hearth Stream's host uses
 * (reed-solomon-erasure's galois_8, itself a port of Backblaze's JavaReedSolomon): the field's polynomial is 29
 * (x^8 + x^4 + x^3 + x^2 + 1) with generator 2, and the coding matrix is the (k + m) × k Vandermonde matrix
 * (row r, column c: r^c) times the inverse of its top k rows, so the first k shards are the data itself.
 * Only that matrix has to match the host: any k shards that arrived rebuild the data the same way.
 * Written from scratch (no GPL code); ReedSolomonTest checks it against the Rust crate's own output.
 */
object Gf {
    val EXP = IntArray(512)
    val LOG = IntArray(256)
    /** a × b for every pair: 64 KB, so a shard is rebuilt with one table read per byte. */
    val MUL: Array<ByteArray>

    init {
        var x = 1
        for (i in 0 until 255) {
            EXP[i] = x
            LOG[x] = i
            x = x shl 1
            if (x and 0x100 != 0) x = x xor 0x11D
        }
        for (i in 255 until 512) EXP[i] = EXP[i - 255]
        MUL = Array(256) { a -> ByteArray(256) { b -> mulSlow(a, b).toByte() } }
    }

    private fun mulSlow(a: Int, b: Int): Int = if (a == 0 || b == 0) 0 else EXP[LOG[a] + LOG[b]]
    fun mul(a: Int, b: Int): Int = MUL[a][b].toInt() and 0xff
    fun div(a: Int, b: Int): Int {
        require(b != 0) { "divide by zero" }
        if (a == 0) return 0
        return EXP[(LOG[a] - LOG[b] + 255) % 255]
    }
    /** a to the power n (0^0 is 1, as in the Rust crate). */
    fun exp(a: Int, n: Int): Int = when {
        n == 0 -> 1
        a == 0 -> 0
        else -> EXP[(LOG[a] * n) % 255]
    }
}

/** A matrix over GF(2^8), rows of Ints 0..255. */
class GfMatrix(val rows: Int, val cols: Int, val v: Array<IntArray> = Array(rows) { IntArray(cols) }) {
    operator fun get(r: Int, c: Int) = v[r][c]

    fun times(o: GfMatrix): GfMatrix {
        require(cols == o.rows)
        val out = GfMatrix(rows, o.cols)
        for (r in 0 until rows) for (c in 0 until o.cols) {
            var s = 0
            for (i in 0 until cols) s = s xor Gf.mul(v[r][i], o.v[i][c])
            out.v[r][c] = s
        }
        return out
    }

    fun rowsOf(which: IntArray): GfMatrix = GfMatrix(which.size, cols, Array(which.size) { v[which[it]].copyOf() })

    /** The inverse (Gauss-Jordan); null when it has none. */
    fun inverse(): GfMatrix? {
        require(rows == cols)
        val n = rows
        val a = Array(n) { r -> IntArray(2 * n) { c -> if (c < n) v[r][c] else if (c - n == r) 1 else 0 } }
        for (c in 0 until n) {
            val p = (c until n).firstOrNull { a[it][c] != 0 } ?: return null
            if (p != c) { val t = a[p]; a[p] = a[c]; a[c] = t }
            val inv = Gf.div(1, a[c][c])
            for (j in 0 until 2 * n) a[c][j] = Gf.mul(a[c][j], inv)
            for (r in 0 until n) {
                if (r == c || a[r][c] == 0) continue
                val f = a[r][c]
                for (j in 0 until 2 * n) a[r][j] = a[r][j] xor Gf.mul(f, a[c][j])
            }
        }
        return GfMatrix(n, n, Array(n) { r -> a[r].copyOfRange(n, 2 * n) })
    }

    companion object {
        fun vandermonde(rows: Int, cols: Int) = GfMatrix(rows, cols, Array(rows) { r -> IntArray(cols) { c -> Gf.exp(r, c) } })
    }
}

/** k data shards and m parity shards (k + m at most 256). */
class ReedSolomon(val k: Int, val m: Int) {
    init {
        require(k > 0 && m >= 0 && k + m <= 256) { "bad shard counts $k + $m" }
    }

    val matrix: GfMatrix = GfMatrix.vandermonde(k + m, k).let { vm ->
        vm.times(vm.rowsOf(IntArray(k) { it }).inverse() ?: error("Vandermonde top isn't invertible"))
    }

    /** Fills shards k..k+m-1 from shards 0..k-1 (all the same size). */
    fun encode(shards: Array<ByteArray>) {
        require(shards.size == k + m)
        val n = shards[0].size
        for (p in 0 until m) {
            val out = shards[k + p]
            java.util.Arrays.fill(out, 0)
            val row = matrix.v[k + p]
            for (c in 0 until k) mulAdd(row[c], shards[c], out, n)
        }
    }

    /**
     * Rebuilds the missing data shards (null) from any k shards that arrived. False when fewer than k arrived or their
     * sizes differ. Parity shards that are missing stay missing (only the data is needed).
     */
    fun reconstructData(shards: Array<ByteArray?>): Boolean {
        if (shards.size != k + m) return false
        val have = shards.indices.filter { shards[it] != null }
        if (have.size < k) return false
        val n = shards[have[0]]!!.size
        if (have.any { shards[it]!!.size != n }) return false
        if ((0 until k).all { shards[it] != null }) return true
        val use = have.take(k).toIntArray()
        val dec = matrix.rowsOf(use).inverse() ?: return false
        for (d in 0 until k) {
            if (shards[d] != null) continue
            val out = ByteArray(n)
            for (j in 0 until k) mulAdd(dec.v[d][j], shards[use[j]]!!, out, n)
            shards[d] = out
        }
        return true
    }

    private fun mulAdd(c: Int, src: ByteArray, dst: ByteArray, n: Int) {
        if (c == 0) return
        val t = Gf.MUL[c]
        for (i in 0 until n) dst[i] = (dst[i].toInt() xor t[src[i].toInt() and 0xff].toInt()).toByte()
    }
}
