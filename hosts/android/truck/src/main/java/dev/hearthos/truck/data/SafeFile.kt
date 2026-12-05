package dev.hearthos.truck.data

import org.json.JSONObject
import java.io.File

/**
 * Settings and the person's data are never lost or changed by themselves (the owner's rule): written atomically
 * (a new file, then renamed over), the one before kept as `.bak`, and never written over a file that couldn't be
 * read. Only the keys that changed are written (merged into what's there), so nothing else is lost.
 */
class SafeFile(val file: File) {
    sealed class Loaded {
        data object Missing : Loaded()
        data class Good(val json: JSONObject, val fromBackup: Boolean) : Loaded()
        data class Broken(val why: String) : Loaded()
    }

    private val backup = File(file.path + ".bak")

    private fun read(f: File): JSONObject? = runCatching { f.readText().takeIf { it.isNotBlank() }?.let { JSONObject(it) } }.getOrNull()

    fun load(): Loaded {
        if (!file.exists() && !backup.exists()) return Loaded.Missing
        read(file)?.let { return Loaded.Good(it, false) }
        read(backup)?.let { return Loaded.Good(it, true) }
        return Loaded.Broken(if (file.exists()) "${file.name} can't be read" else "${file.name} is missing and its backup can't be read")
    }

    /**
     * Merges `changes` into what's in the file (a null value takes a key out) and writes it. Refused, with the
     * reason, when the file there can't be read: nothing is ever saved over it.
     */
    fun save(changes: JSONObject): Result<Unit> {
        val base = when (val l = load()) {
            Loaded.Missing -> JSONObject()
            is Loaded.Good -> {
                // The main file couldn't be read and the backup was used: keep the broken one aside, never write over it.
                if (l.fromBackup && file.exists()) runCatching { file.copyTo(File(file.path + ".broken"), overwrite = false) }
                l.json
            }
            is Loaded.Broken -> return Result.failure(IllegalStateException("${l.why}; nothing was saved over it"))
        }
        val keys = changes.keys().asSequence().toList()
        for (k in keys) {
            if (changes.isNull(k)) base.remove(k) else base.put(k, changes.get(k))
        }
        return runCatching {
            file.parentFile?.mkdirs()
            val tmp = File(file.path + ".tmp")
            tmp.outputStream().use { out ->
                out.write(base.toString(2).toByteArray())
                out.fd.sync()
            }
            if (read(file) != null) file.copyTo(backup, overwrite = true)
            if (!tmp.renameTo(file)) {
                file.delete()
                check(tmp.renameTo(file)) { "couldn't put ${file.name} in place" }
            }
        }
    }
}
