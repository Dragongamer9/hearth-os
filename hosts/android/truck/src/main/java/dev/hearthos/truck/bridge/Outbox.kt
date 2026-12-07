package dev.hearthos.truck.bridge

import java.io.File

/**
 * Bridge results waiting to be sent (the owner, Dec 6: the CloudSIM jobs ran while the stereo was offline and their
 * results were lost). Each is a file, sent oldest first and removed only once the log service took it; at most 20 are
 * kept (the oldest go first).
 */
class Outbox(private val dir: File) {
    fun add(text: String) {
        dir.mkdirs()
        File(dir, "%013d-%04d.txt".format(System.currentTimeMillis(), (0..9999).random())).writeText(text)
        dir.listFiles()?.sortedBy { it.name }?.dropLast(20)?.forEach { it.delete() }
    }

    fun next(): Pair<File, String>? = dir.listFiles()?.filter { it.name.endsWith(".txt") }?.minByOrNull { it.name }?.let { it to it.readText() }

    fun sent(f: File) { f.delete() }

    val size: Int get() = dir.listFiles()?.count { it.name.endsWith(".txt") } ?: 0
}
