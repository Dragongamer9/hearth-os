package dev.hearthos.truck.bridge

import java.io.File

/**
 * Bridge results waiting to be sent (the owner, Dec 6: the CloudSIM jobs ran while the stereo was offline and their
 * results were lost). Each is a file, sent oldest first and removed only once the log service took it; at most 400 are
 * kept (the oldest go first): a big file arrives as up to about 350 pieces.
 */
class Outbox(private val dir: File) {
    private var seq = (dir.listFiles()?.size ?: 0)

    fun add(text: String) {
        dir.mkdirs()
        // the time and a running number, so pieces added in the same millisecond keep their order
        File(dir, "%013d-%06d.txt".format(System.currentTimeMillis(), seq++ % 1_000_000)).writeText(text)
        dir.listFiles()?.sortedBy { it.name }?.dropLast(MAX)?.forEach { it.delete() }
    }

    fun next(): Pair<File, String>? = dir.listFiles()?.filter { it.name.endsWith(".txt") }?.minByOrNull { it.name }?.let { it to it.readText() }

    fun sent(f: File) { f.delete() }

    /** A report that wouldn't send goes to the back of the line, so it never holds up the ones after it (Dec 8). */
    fun later(f: File) {
        f.renameTo(File(dir, "%013d-%06d.txt".format(System.currentTimeMillis(), seq++ % 1_000_000)))
    }

    companion object { const val MAX = 400 }

    val size: Int get() = dir.listFiles()?.count { it.name.endsWith(".txt") } ?: 0
}
