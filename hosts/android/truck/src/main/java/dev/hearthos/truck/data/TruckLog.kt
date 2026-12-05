package dev.hearthos.truck.data

import android.util.Log
import java.io.File
import java.net.HttpURLConnection
import java.net.URI
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Hearth Truck's log and "Send logs to the developer", as Hearth OS and Hearth for Android do (the owner, Dec 5:
 * "did you build in the ability to report logs like on hearth os"): one file keeping the newest lines (about
 * 512 KB, plus the one before), crashes written to it, and the report sent to Hearth OS's bug-report service, which
 * files it in hearth-logs and gives back a code. Nothing personal goes in: no places, no trips, no accounts.
 */
object TruckLog {
    const val SERVICE = "https://hearth-counter.game305-cl.workers.dev"
    private const val MAX_FILE = 512 * 1024L
    const val MAX_SEND = 600_000

    private var dir: File? = null
    private val stamp = SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS", Locale.US)

    fun init(folder: File) {
        folder.mkdirs()
        dir = folder
    }

    private val current get() = dir?.let { File(it, "truck.log") }
    private val previous get() = dir?.let { File(it, "truck.log.1") }

    @Synchronized
    fun log(line: String) {
        Log.i("HearthTruck", line)
        val f = current ?: return
        runCatching {
            if (f.length() > MAX_FILE) {
                previous?.delete()
                f.renameTo(previous!!)
            }
            f.appendText("${stamp.format(Date())} $line\n")
        }
    }

    /** Crashes go in the log before the app closes (then Android's own handler runs as usual). */
    fun catchCrashes() {
        val before = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            log("CRASH on ${t.name}: ${e.stackTraceToString().take(6000)}")
            before?.uncaughtException(t, e)
        }
    }

    /** The report: the header the service checks ("Hearth logs"), the head unit, extra parts, then the log. */
    @Synchronized
    fun report(version: String, device: String, extra: List<Pair<String, String>> = emptyList()): String = buildString {
        append("Hearth logs · ").append(SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US).format(Date())).append(" · Hearth Truck ").append(version).append(" (truck)\n\n")
        append("\n===== About this head unit =====\n").append(device).append('\n')
        for ((title, text) in extra) append("\n===== ").append(title).append(" =====\n").append(text).append('\n')
        append("\n===== Hearth Truck log =====\n")
        for (f in listOfNotNull(previous, current)) if (f.exists()) append(runCatching { f.readText() }.getOrDefault(""))
    }

    /** Too long: the header and parts kept, then the log's newest lines. */
    fun trimForSending(text: String, max: Int = MAX_SEND): String {
        if (text.length <= max) return text
        val headEnd = text.indexOf("\n===== Hearth Truck log").let { if (it < 0) 0 else it }.coerceAtMost(max / 2)
        val mark = "\n===== Hearth Truck log =====\n[… older lines left out …]\n"
        val tail = text.substring(text.length - (max - headEnd - mark.length).coerceAtLeast(1000))
        return text.substring(0, headEnd) + mark + tail.substringAfter('\n')
    }

    /** The note ("What happened?") for an HTTP header: printable ASCII kept, the rest %-encoded (UTF-8). */
    fun headerNote(note: String): String {
        var bytes = note.trim().toByteArray(Charsets.UTF_8)
        if (bytes.size > 1000) {
            var cut = 1000
            while (cut > 0 && (bytes[cut].toInt() and 0xC0) == 0x80) cut--
            bytes = bytes.copyOf(cut)
        }
        val sb = StringBuilder()
        for (b in bytes) {
            val c = b.toInt() and 0xff
            if ((c in 'a'.code..'z'.code) || (c in 'A'.code..'Z'.code) || (c in '0'.code..'9'.code) || " -_.~!*'()".indexOf(c.toChar()) >= 0) sb.append(c.toChar())
            else sb.append('%').append(String.format(Locale.US, "%02X", c))
        }
        return sb.toString()
    }

    /** Sends the report; gives the service's code. Throws with a sentence to show when it can't. */
    fun send(text: String, version: String, note: String): String {
        val c = URI("$SERVICE/v1/logs").toURL().openConnection() as HttpURLConnection
        try {
            c.requestMethod = "POST"
            c.connectTimeout = 20_000
            c.readTimeout = 60_000
            c.doOutput = true
            c.setRequestProperty("Content-Type", "text/plain; charset=utf-8")
            c.setRequestProperty("X-Hearth-Version", "truck-$version")
            c.setRequestProperty("X-Hearth-Kind", "android")
            c.setRequestProperty("X-Hearth-Note", headerNote(("Hearth Truck. " + note).trim()))
            val body = trimForSending(text).toByteArray(Charsets.UTF_8)
            c.setFixedLengthStreamingMode(body.size)
            c.outputStream.use { it.write(body) }
            val ok = c.responseCode in 200..299
            val reply = (if (ok) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
            val j = runCatching { org.json.JSONObject(reply) }.getOrNull()
            val code = j?.optString("code", "")?.takeIf { it.isNotEmpty() && ok }
            return code ?: throw Exception("Sending didn't work${j?.optString("error", "")?.takeIf { it.isNotEmpty() }?.let { " ($it)" } ?: ""}. Check the internet connection and try again.")
        } catch (e: java.io.IOException) {
            throw Exception("Couldn't reach the log service (no internet?). Check the connection and try again.")
        } finally {
            c.disconnect()
        }
    }
}
