package dev.hearthos.truck.bridge

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.util.Base64
import dev.hearthos.truck.data.TruckLog
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URI
import java.util.concurrent.TimeUnit

/**
 * The bridge (the owner, Dec 5: "I want you on the stereo"): while Bridge is switched on, Hearth Truck checks a jobs
 * file Claude leaves on the `truck-bridge` branch of the owner's hearth-os repo (only his account can change it),
 * does each job once, and sends the results back as a Hearth log (hearth-logs). Three layers:
 *   1. "app": commands with the app's own rights, and system services an app may call;
 *   2. "screen": what's on screen, a picture of it, taps, swipes, typing, Back and Home (Android's accessibility
 *      permission for Hearth Truck);
 *   3. "adb": commands with a developer cable's rights, through Shizuku (started once from Wireless debugging).
 * Each job shows on screen as it runs, and nothing runs while Bridge is off.
 */
object Bridge {
    /** A plain file (GitHub's API allows only 60 asks an hour; the owner's Dec 5 "GitHub said 403"). */
    const val JOBS = "https://raw.githubusercontent.com/Dragongamer9/hearth-os/truck-bridge/jobs.json"

    /** The chat with Claude: (from Claude?, words), oldest first; kept in the app's folder. */
    val chat = MutableStateFlow<List<Pair<Boolean, String>>>(emptyList())

    private fun chatFile(context: Context) = File(context.filesDir, "bridge-chat.json")

    fun loadChat(context: Context) {
        chat.value = runCatching {
            val a = JSONArray(chatFile(context).readText())
            (0 until a.length()).map { a.getJSONObject(it).let { m -> m.optBoolean("claude") to m.optString("text") } }
        }.getOrDefault(emptyList())
    }

    private fun saveChat(context: Context) {
        val a = JSONArray()
        chat.value.takeLast(200).forEach { (claude, text) -> a.put(JSONObject().put("claude", claude).put("text", text)) }
        runCatching {
            val f = chatFile(context)
            val tmp = File(f.path + ".tmp")
            tmp.writeText(a.toString())
            tmp.renameTo(f)
        }
    }

    fun addChat(context: Context, claude: Boolean, text: String) {
        chat.value = (chat.value + (claude to text)).takeLast(200)
        saveChat(context)
    }

    /** Sends the owner's words to Claude (through the log service, which files them in hearth-logs). */
    /** When the owner last wrote (the chat's answers are looked for for half an hour after, Bridge on or off). */
    @Volatile var lastSaid = 0L

    fun say(context: Context, text: String, version: String): Result<String> {
        lastSaid = System.currentTimeMillis()
        addChat(context, false, text)
        val body = "Hearth logs · chat · Hearth Truck $version (truck)\n\n===== chat =====\n$text\n"
        return runCatching { TruckLog.send(body, version, "chat: " + text.take(400)) }.onFailure {
            addChat(context, true, "(That didn't reach Claude: ${it.message})")
        }
    }

    /** What the settings card shows: off, waiting, or what it's doing. */
    val status = MutableStateFlow("Off")
    val recent = MutableStateFlow<List<String>>(emptyList())

    /**
     * Whether a job runs now: not done before, and the Bridge on (Claude's chat answers come through either way).
     * Seeing the same job list twice never stops an undone job (the owner's stereo saw new jobs and skipped them, Dec 6).
     */
    fun shouldRun(id: String, kind: String, done: Set<String>, on: Boolean, key: String = id): Boolean =
        id.isNotEmpty() && !isDone(id, key, done) && (on || kind == "say")

    /** A job's done-list entry: its name plus what it does, so a reused name with a new command still runs (Dec 6). */
    fun jobKey(id: String, body: String): String = id + "#" + Integer.toHexString(body.hashCode())

    /** Done: this exact job ran, or (lists from before Dec 7) its bare name is there with no newer entry for it. */
    fun isDone(id: String, key: String, done: Set<String>): Boolean =
        key in done || (id in done && done.none { it.startsWith("$id#") })
    private var lastSeen = ""
    /** Jobs already said to be waiting (said once in the log). */
    private val skipped = mutableSetOf<String>()

    /** The jobs file, when it changed (GitHub doesn't count unchanged answers against its limit). */
    fun fetchJobs(): JSONArray? {
        // a new address each time, so the file's cache never hands back an old copy
        val c = URI("$JOBS?n=${System.currentTimeMillis()}").toURL().openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 15_000
            c.readTimeout = 20_000
            c.setRequestProperty("User-Agent", "Hearth-Truck")
            // never an old copy from a cache along the way
            c.useCaches = false
            c.setRequestProperty("Cache-Control", "no-cache")
            c.setRequestProperty("Pragma", "no-cache")
            val code = c.responseCode
            val text = if (code == 200) c.inputStream.bufferedReader().use { it.readText() } else ""
            // what it got, in the log whenever that changes (the owner's stereo stopped seeing new jobs, Dec 6)
            val ids = runCatching { JSONObject(text).optJSONArray("jobs")?.let { a -> (0 until a.length()).joinToString(",") { a.optJSONObject(it)?.optString("id").orEmpty() } } }.getOrNull()
            val seen = "HTTP $code, ${text.length} bytes, jobs ${ids ?: "(unreadable)"}, age ${c.getHeaderField("Age") ?: "?"}, cache ${c.getHeaderField("X-Cache") ?: "?"}"
            if (seen.substringBefore(", age") != lastSeen.substringBefore(", age")) { lastSeen = seen; TruckLog.log("bridge fetch: $seen") }
            return when (code) {
                403, 429 -> throw IllegalStateException("GitHub says to slow down")
                // every check looks at every job; the done list (not "same file as last time") decides what runs
                200 -> JSONObject(text).optJSONArray("jobs")
                else -> null
            }
        } finally {
            c.disconnect()
        }
    }

    private fun run(cmd: Array<String>, timeoutS: Long = 30): String = runCatching {
        val p = ProcessBuilder(*cmd).redirectErrorStream(true).start()
        val out = StringBuilder()
        val reader = Thread { runCatching { p.inputStream.bufferedReader().forEachLine { if (out.length < 150_000) out.appendLine(it) } } }.apply { start() }
        if (!p.waitFor(timeoutS, TimeUnit.SECONDS)) { p.destroy(); out.appendLine("(stopped after $timeoutS s)") }
        reader.join(2000)
        "exit ${runCatching { p.exitValue() }.getOrDefault(-1)}\n$out"
    }.getOrElse { "couldn't run: ${it.message}" }

    /** Whether Shizuku is running and lets Hearth Truck use it (checked live). */
    fun shizuku(): String = runCatching {
        if (!rikka.shizuku.Shizuku.pingBinder()) return "Shizuku isn't running"
        if (rikka.shizuku.Shizuku.checkSelfPermission() != PackageManager.PERMISSION_GRANTED) "Shizuku is running; Hearth Truck isn't allowed yet" else "Ready"
    }.getOrElse { "Shizuku isn't installed" }

    fun askShizuku() = runCatching { rikka.shizuku.Shizuku.requestPermission(41) }

    /** A command with ADB's rights, through Shizuku. */
    internal fun adb(cmd: String, timeoutS: Long = 30, cap: Int = 150_000): String {
        val ready = shizuku()
        if (ready != "Ready") return "can't: $ready"
        return runCatching {
            val m = rikka.shizuku.Shizuku::class.java.getDeclaredMethod("newProcess", Array<String>::class.java, Array<String>::class.java, String::class.java)
            m.isAccessible = true
            val p = m.invoke(null, arrayOf("sh", "-c", cmd), null, null) as Process
            val out = StringBuilder()
            val reader = Thread { runCatching { p.inputStream.bufferedReader().forEachLine { synchronized(out) { if (out.length < cap) out.appendLine(it) } } } }.apply { start() }
            val err = Thread { runCatching { p.errorStream.bufferedReader().forEachLine { synchronized(out) { if (out.length < cap) out.appendLine(it) } } } }.apply { start() }
            // Shizuku's process only answers a plain waitFor (its timed one asks too early and throws)
            var code = -1
            val waiter = Thread { code = runCatching { p.waitFor() }.getOrDefault(-1) }.apply { start() }
            waiter.join(timeoutS * 1000)
            if (waiter.isAlive) { p.destroy(); synchronized(out) { out.appendLine("(stopped after $timeoutS s)") } }
            reader.join(3000); err.join(3000)
            "exit $code\n$out"
        }.getOrElse { "couldn't run through Shizuku: ${it.message}" }
    }

    /** One job: { "id", "do": app|adb|can|screen|picture|tap|hold|swipe|press|type|key|open|wait, … }. */
    fun job(context: Context, j: JSONObject): String {
        val screen = ScreenService.running
        fun needScreen(): String? = if (screen == null) "can't: screen control is off (Settings › Bridge › Turn on screen control)" else null
        return when (j.optString("do")) {
            "app" -> run(arrayOf("sh", "-c", j.optString("cmd")), j.optLong("timeout", 30))
            "adb" -> adb(j.optString("cmd"), j.optLong("timeout", 30))
            // what Hearth Truck has heard on the CAN bus at the OBD port (read only: it waits and reports, sends nothing)
            // ask the CAN box for each kind (its data request only, one at a time) and report what came back
            "boxprobe" -> dev.hearthos.truck.data.CanBox.probe(j.optJSONArray("kinds")?.let { a -> (0 until a.length()).map { a.optInt(it) } } ?: dev.hearthos.truck.data.BoxAsk.ASKABLE.sorted(), j.optLong("wait", 1500))
            "can" -> dev.hearthos.truck.data.CanBus.bridgeReport((context.applicationContext as? dev.hearthos.truck.TruckApp)?.obd?.linked == true, j.optLong("seconds", 20))
            // a whole file (any size, up to 30 MB packed) sent to Claude: packed with gzip and written as base64; the
            // loop sends it in pieces that each arrive on their own ("path", "gzip": false to send it as it is)
            "file" -> {
                val path = j.optString("path").replace("'", "")
                val pack = if (j.optBoolean("gzip", true)) "gzip -9 -c '$path'" else "cat '$path'"
                adb("ls -l '$path' || exit 1; echo sha256=$(sha256sum '$path' | cut -d' ' -f1); echo packed=${if (j.optBoolean("gzip", true)) "gzip" else "none"}; echo @@base64; $pack | base64 -w 0; echo", j.optLong("timeout", 300), 42_000_000)
            }
            "screen" -> needScreen() ?: screen!!.tree()
            "picture" -> needScreen() ?: screen!!.picture()?.let { "jpeg base64:\n" + Base64.encodeToString(it, Base64.NO_WRAP) } ?: "couldn't take a picture"
            "tap" -> needScreen() ?: "tapped: ${screen!!.tap(j.optDouble("x").toFloat(), j.optDouble("y").toFloat())}"
            "hold" -> needScreen() ?: "held: ${screen!!.hold(j.optDouble("x").toFloat(), j.optDouble("y").toFloat(), j.optLong("ms", 800))}"
            "swipe" -> needScreen() ?: "swiped: ${screen!!.swipe(j.optDouble("x1").toFloat(), j.optDouble("y1").toFloat(), j.optDouble("x2").toFloat(), j.optDouble("y2").toFloat(), j.optLong("ms", 300))}"
            "press" -> needScreen() ?: "pressed ${j.optString("label")}: ${screen!!.press(j.optString("label"))}"
            "type" -> needScreen() ?: "typed: ${screen!!.type(j.optString("text"))}"
            "key" -> needScreen() ?: "key ${j.optString("key")}: ${screen!!.key(j.optString("key"))}"
            "open" -> runCatching {
                val i = context.packageManager.getLaunchIntentForPackage(j.optString("package")) ?: Intent(j.optString("action")).also { a -> j.optString("package").takeIf { it.isNotEmpty() }?.let { a.setPackage(it) } }
                context.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); "opened"
            }.getOrElse { "couldn't open: ${it.message}" }
            // talk to the stereo's cloud SIM service: "keep": true/false, "query": true, or raw "send": ["hex", …]
            "cloudsim" -> {
                val C = dev.hearthos.truck.data.CloudSim
                val msgs = mutableListOf<ByteArray>()
                if (j.has("keep")) msgs.add(C.keepOnWithWifi(j.optBoolean("keep")))
                if (j.optBoolean("query")) { msgs.add(C.message(C.REQ_UI_CONFIG)); msgs.add(C.message(C.REQ_CLOUD_CARD_STATE)) }
                j.optJSONArray("send")?.let { a -> for (k in 0 until a.length()) runCatching { msgs.add(C.unhex(a.getString(k))) } }
                C.talk(context, msgs, j.optLong("wait", 6))
            }
            "service" -> dev.hearthos.truck.data.HeadUnit.report(context)
            // the internet now (Settings › Internet), and the private Wi-Fi test (the guard brings the SIM back)
            "internet" -> (context.applicationContext as? dev.hearthos.truck.TruckApp)?.let { dev.hearthos.truck.data.InternetTest.report(context, it.obd) } ?: "no app"
            "simstart" -> dev.hearthos.truck.data.Internet.startSim(context, "bridge") ?: "asked"
            "nettest" -> (context.applicationContext as? dev.hearthos.truck.TruckApp)?.let { app ->
                val st = app.settings.value.value
                val ssid = j.optString("ssid").ifEmpty { st.obdSsid }
                dev.hearthos.truck.data.InternetTest.privateJoin(context, app.obd, ssid, if (ssid == st.obdSsid) st.obdPass else "", j.optLong("seconds", 40), j.optBoolean("stay"), { c -> adb(c, 30) })
            } ?: "no app"
            "say" -> { addChat(context, true, j.optString("text")); "said" }
            "listen" -> listen(context, j.optJSONArray("actions"), j.optLong("seconds", 10))
            "broadcast" -> runCatching {
                val i = Intent(j.optString("action"))
                j.optString("package").takeIf { it.isNotEmpty() }?.let { i.setPackage(it) }
                j.optJSONObject("extras")?.let { e -> e.keys().forEach { k -> when (val v = e.get(k)) { is Int -> i.putExtra(k, v); is Boolean -> i.putExtra(k, v); is Double -> i.putExtra(k, v); else -> i.putExtra(k, v.toString()) } } }
                context.sendBroadcast(i); "sent ${i.action}"
            }.getOrElse { "couldn't send: ${it.message}" }
            "query" -> runCatching {
                context.contentResolver.query(android.net.Uri.parse(j.optString("uri")), null, j.optString("where").ifEmpty { null }, null, null)?.use { c ->
                    buildString {
                        appendLine(c.columnNames.joinToString(" | "))
                        var n = 0
                        while (c.moveToNext() && n < 400) {
                            appendLine((0 until c.columnCount).joinToString(" | ") { k -> runCatching { c.getString(k) }.getOrDefault("?") ?: "null" })
                            n++
                        }
                    }
                } ?: "no answer"
            }.getOrElse { "couldn't ask: ${it.message}" }
            "wait" -> { Thread.sleep(j.optLong("ms", 1000).coerceAtMost(20_000)); "waited" }
            else -> "unknown job \"${j.optString("do")}\""
        }
    }

    /** Listens for these broadcasts for a while and writes down every one that comes, with all it carries. */
    private fun listen(context: Context, actions: JSONArray?, seconds: Long): String {
        if (actions == null || actions.length() == 0) return "no actions given"
        val heard = StringBuilder()
        val t0 = System.currentTimeMillis()
        val r = object : android.content.BroadcastReceiver() {
            override fun onReceive(c: Context?, i: Intent?) {
                i ?: return
                // the stereo's own packets (DashboardInfo) open with Hearth Truck's class of the same name
                runCatching { i.setExtrasClassLoader(Bridge::class.java.classLoader) }
                synchronized(heard) {
                    if (heard.length > 140_000) return
                    heard.append("+${System.currentTimeMillis() - t0} ms ").append(i.action)
                    i.extras?.let { b -> b.keySet().sorted().forEach { k -> heard.append("\n    ").append(k).append(" = ").append(show(runCatching { @Suppress("DEPRECATION") b.get(k) }.getOrNull())) } }
                    heard.append('\n')
                }
            }
        }
        val f = android.content.IntentFilter()
        for (k in 0 until actions.length()) f.addAction(actions.optString(k))
        return try {
            if (android.os.Build.VERSION.SDK_INT >= 33) context.registerReceiver(r, f, Context.RECEIVER_EXPORTED) else context.registerReceiver(r, f)
            Thread.sleep(seconds.coerceIn(1, 120) * 1000)
            synchronized(heard) { heard.toString().ifEmpty { "nothing came in ${seconds} s" } }
        } catch (e: Exception) {
            "couldn't listen: ${e.message}"
        } finally {
            runCatching { context.unregisterReceiver(r) }
        }
    }

    /** A value as text: arrays and bytes written out, bundles opened up. */
    private fun show(v: Any?): String = when (v) {
        null -> "null"
        is ByteArray -> v.joinToString(" ") { "%02X".format(it.toInt() and 0xFF) }
        is IntArray -> v.joinToString(",")
        is FloatArray -> v.joinToString(",")
        is DoubleArray -> v.joinToString(",")
        is LongArray -> v.joinToString(",")
        is BooleanArray -> v.joinToString(",")
        is Array<*> -> v.joinToString(",") { show(it) }
        is android.os.Bundle -> v.keySet().sorted().joinToString(", ", "{", "}") { k -> "$k=${show(runCatching { @Suppress("DEPRECATION") v.get(k) }.getOrNull())}" }
        else -> v.toString().take(2000)
    }

    private fun outbox(context: Context) = Outbox(File(context.filesDir, "bridge-outbox"))

    /** Time between reports, so the log service files each one in GitHub before the next comes. */
    const val SPACING_MS = 8_000L

    /** How many times each waiting report failed to send. */
    private val failures = mutableMapOf<String, Int>()

    /** The most of one report: well under the log service's and GitHub's limits, so every piece arrives whole. */
    const val PIECE = 120_000

    /** A job's results as reports: one when short, else numbered pieces ("part 2 of 9") Claude joins back together. */
    fun pieces(id: String, what: String, out: String): List<String> {
        val parts = out.chunked(PIECE)
        if (parts.size <= 1) return listOf("\n===== job $id: $what =====\n$out\n")
        return parts.mapIndexed { k, p -> "\n===== job $id: $what (part ${k + 1} of ${parts.size}) =====\n$p\n===== end of part ${k + 1} =====\n" }
    }

    /** The jobs done before (so each runs once, even after the app restarts). */
    private fun doneFile(context: Context) = File(context.filesDir, "bridge-done.txt")

    /** Runs while Bridge is on: checks for jobs every few seconds, does new ones, sends their results. */
    suspend fun loop(context: Context, on: () -> Boolean, version: String) {
        val done = runCatching { doneFile(context).readLines().toMutableSet() }.getOrDefault(mutableSetOf())
        while (true) {
            val chatting = System.currentTimeMillis() - lastSaid < 30 * 60_000
            if (!on() && !chatting) {
                status.value = "Off"
                delay(2000)
                continue
            }
            // results that couldn't be sent before (offline), oldest first
            val box = outbox(context)
            for (n in 0 until 10) {
                val (file, text) = box.next() ?: break
                status.value = "Sending the results (${box.size} waiting)"
                val code = runCatching { TruckLog.send(text, version, "bridge results") }
                TruckLog.log("bridge results: ${code.getOrElse { "not sent yet (${it.message}); trying again" }}")
                // one at a time, 8 s apart: the log service files each report in GitHub after answering, and two filed at
                // once collide, so every other piece of a big file was lost (Dec 8)
                if (code.isSuccess) { box.sent(file); delay(SPACING_MS); continue }
                // three tries and it goes to the back of the line (one stuck report held up all the rest, Dec 8)
                val n2 = (failures[file.name] ?: 0) + 1
                failures[file.name] = n2
                if (n2 >= 3) { failures.remove(file.name); box.later(file) }
                break
            }
            status.value = "Waiting for Claude's next job"
            val got = runCatching { fetchJobs() }
            if (got.isFailure) {
                val slow = got.exceptionOrNull() is IllegalStateException
                status.value = if (slow) "GitHub asked it to slow down; checking again in a minute" else "Can't reach GitHub (no internet?). Trying again."
                delay(if (slow) 60_000 else 10_000)
                continue
            }
            val jobs = got.getOrNull()
            if (jobs == null && skipped.add("none:$lastSeen")) TruckLog.log("bridge: no job list to run (${lastSeen.ifEmpty { "nothing fetched" }})")
            if (jobs != null) {
                for (k in 0 until jobs.length()) {
                    val j = jobs.optJSONObject(k) ?: continue
                    val id = j.optString("id")
                    val key = jobKey(id, j.toString())
                    if (id.isEmpty() || isDone(id, key, done)) {
                        if (id.isNotEmpty() && skipped.add("done:$id")) TruckLog.log("bridge job $id: done before, not run again")
                        continue
                    }
                    // with Bridge off, only Claude's answers in the chat come through
                    if (!shouldRun(id, j.optString("do"), done, on(), key)) {
                        if (skipped.add(id)) TruckLog.log("bridge job $id waits: the Bridge is off")
                        continue
                    }
                    val what = "${j.optString("do")} ${j.optString("cmd", j.optString("label", j.optString("key", "")))}".trim()
                    status.value = "Claude is doing: $what"
                    recent.value = (listOf(what) + recent.value).take(8)
                    TruckLog.log("bridge job $id: $what")
                    val out = runCatching { job(context, j) }.getOrElse { "failed: ${it.message}" }
                    done.add(key)
                    if (j.optString("do") == "say") continue
                    // each job's results go on their own, in pieces small enough to always arrive (the owner, Dec 8:
                    // four parts sent together were cut short and never reached Claude); kept until they're sent
                    val ob = outbox(context)
                    for (piece in pieces(id, what, out)) ob.add("Hearth logs · bridge · Hearth Truck $version (truck)\n" + piece)
                    runCatching { doneFile(context).writeText(done.joinToString("\n")) }
                }
                runCatching { doneFile(context).writeText(done.joinToString("\n")) }
            }
            // on screen: which jobs the last check saw, so a stale copy shows
            if (lastSeen.isNotEmpty() && status.value.startsWith("Waiting")) status.value = "Waiting for Claude's next job · last check saw: " + lastSeen.substringAfter("jobs ").substringBefore(", age")
            delay(5000)
        }
    }
}
