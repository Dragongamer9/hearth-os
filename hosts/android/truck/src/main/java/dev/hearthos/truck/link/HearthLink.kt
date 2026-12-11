package dev.hearthos.truck.link

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.LocalSocket
import android.net.LocalSocketAddress
import dev.hearthos.stream.HsLink
import dev.hearthos.truck.data.TruckLog
import dev.hearthos.truck.stream.HearthStreamActivity
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

/** One of your PCs as this truck's Hearth Link knows it (checked live: `status`). */
data class LinkPc(val id: String, val name: String, val online: Boolean, val kind: String)

/** What this truck's Hearth Link says now (never a saved guess: read from `status` each time). */
sealed class LinkState {
    /** Not in this build (an APK made without it) or Android older than 9. */
    data object NotHere : LinkState()
    data object Starting : LinkState()
    data class Running(val name: String, val pcs: List<LinkPc>) : LinkState()
    data class Broken(val why: String) : LinkState()
}

/**
 * Hearth Link in Hearth Truck (docs/HEARTH-STREAM.md, "The truck"): the same service as on every Hearth device
 * (hosts/hearth-link, built for Android by hearth-truck.yml and shipped as lib/<abi>/libhearthlink.so), run as its own
 * program with its folders in the app's storage, as kind "truck". It lets the truck play your PCs with Hearth Stream,
 * and PC Remote Play send a PC to it (My PCs › Your truck): what's sent waits in Hearth Link's inbox (tv.inbox), read
 * here every 2 seconds while the app runs.
 */
object HearthLink {
    @Volatile private var proc: Process? = null
    @Volatile private var keepRunning = false
    @Volatile private var inboxRunning = false
    private val _state = MutableStateFlow<LinkState>(LinkState.Starting)
    val state: StateFlow<LinkState> = _state

    private fun bin(ctx: Context) = File(ctx.applicationInfo.nativeLibraryDir, "libhearthlink.so")
    private fun home(ctx: Context) = File(ctx.filesDir, "link").apply { mkdirs() }
    private fun runDir(ctx: Context) = File(ctx.filesDir, "run").apply { mkdirs() }
    private fun socket(ctx: Context) = File(runDir(ctx), "hearth-link/link.sock")

    /** Built for Android 9 (API 28) and up (it uses syncfs). */
    fun available(ctx: Context) = android.os.Build.VERSION.SDK_INT >= 28 && bin(ctx).exists()

    /** What the program is told about this device (Hearth Link's own names for them). */
    fun env(ctx: Context): Map<String, String> = mapOf(
        "HOME" to ctx.filesDir.path,
        "HEARTH_LINK_HOME" to home(ctx).path,
        "XDG_RUNTIME_DIR" to runDir(ctx).path,
        "XDG_DATA_HOME" to File(ctx.filesDir, "data").path,
        "XDG_CONFIG_HOME" to File(ctx.filesDir, "config").path,
        "TMPDIR" to ctx.cacheDir.path,
    ) + ENV

    fun start(ctx: Context) {
        val app = ctx.applicationContext
        if (!available(app)) { _state.value = LinkState.NotHere; TruckLog.log("hearth link: not in this build"); return }
        if (keepRunning) return
        keepRunning = true
        thread(name = "hearth-link", isDaemon = true) {
            var fails = 0
            while (keepRunning) {
                val started = System.currentTimeMillis()
                try {
                    val pb = ProcessBuilder(bin(app).path, "serve").redirectErrorStream(true)
                    pb.environment().putAll(env(app))
                    val p = pb.start()
                    proc = p
                    p.inputStream.bufferedReader().forEachLine { TruckLog.log(it) }
                    TruckLog.log("hearth link: stopped (${p.waitFor()})")
                } catch (e: Exception) { TruckLog.log("hearth link: couldn't start: ${e.message}") }
                // A quick crash backs off; a restart it asked for (a new relay setting) comes right back.
                fails = if (System.currentTimeMillis() - started < 10_000) fails + 1 else 0
                if (fails > 5) {
                    _state.value = LinkState.Broken("Hearth Link keeps stopping on this screen. Send logs from Settings, then open Hearth Truck again.")
                    keepRunning = false; break
                }
                Thread.sleep(1000L * fails)
            }
        }
        startInbox(app)
    }

    /** One request to the service: {ok, data} or {ok:false, error}. Blocking (call it off the main thread). */
    fun call(ctx: Context, cmd: String, args: JSONObject = JSONObject(), timeoutMs: Int = 30_000): JSONObject {
        if (!available(ctx)) return JSONObject().put("ok", false).put("error", "Hearth Link isn't in this build of Hearth Truck")
        return try {
            LocalSocket().use { s ->
                s.connect(LocalSocketAddress(socket(ctx).path, LocalSocketAddress.Namespace.FILESYSTEM))
                s.soTimeout = timeoutMs
                s.outputStream.write((JSONObject().put("id", 1).put("cmd", cmd).put("args", args).toString() + "\n").toByteArray())
                s.outputStream.flush()
                val line = s.inputStream.bufferedReader().readLine() ?: return JSONObject().put("ok", false).put("error", "Hearth Link closed the connection")
                JSONObject(line)
            }
        } catch (e: Exception) {
            JSONObject().put("ok", false).put("error", if (socket(ctx).exists()) (e.message ?: "Hearth Link didn't answer") else "Hearth Link is starting")
        }
    }

    /** Reads `status` now and updates [state]. Blocking. */
    fun refresh(ctx: Context): LinkState {
        val s = when {
            !available(ctx) -> LinkState.NotHere
            else -> {
                val r = call(ctx, "status", JSONObject(), 5_000)
                if (r.optBoolean("ok")) parseStatus(r.optJSONObject("data") ?: JSONObject())
                else if (_state.value is LinkState.Broken) _state.value
                else if (r.optString("error") == "Hearth Link is starting") LinkState.Starting
                else LinkState.Broken(r.optString("error").ifBlank { "Hearth Link didn't answer" })
            }
        }
        _state.value = s
        return s
    }

    /** The player's way to this truck's Hearth Link. */
    fun hsLink(ctx: Context): HsLink = object : HsLink {
        override fun available() = HearthLink.available(ctx)
        override fun call(cmd: String, args: JSONObject, timeoutMs: Int) = HearthLink.call(ctx, cmd, args, timeoutMs)
        override fun log(line: String) = TruckLog.log(line)
    }

    /** Opens the player for one of your PCs. */
    fun play(ctx: Context, pc: String, name: String) {
        val i = Intent(ctx, HearthStreamActivity::class.java).putExtra("pc", pc).putExtra("name", name)
        if (ctx !is Activity) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        ctx.startActivity(i)
    }

    /** PC Remote Play's "Play on Truck": Hearth Link keeps it in tv.inbox until this takes it. */
    private fun startInbox(app: Context) {
        if (inboxRunning) return
        inboxRunning = true
        thread(name = "hearth-link-inbox", isDaemon = true) {
            while (keepRunning) {
                Thread.sleep(2000)
                if (!socket(app).exists()) continue
                val r = call(app, "tv.inbox", JSONObject(), 10_000)
                val items = r.optJSONObject("data")?.optJSONArray("items") ?: r.optJSONArray("data") ?: continue
                for ((pc, name) in streamsIn(items)) {
                    TruckLog.log("hearth link: asked to play $name")
                    try { play(app, pc, name) } catch (e: Exception) { TruckLog.log("hearth link: couldn't open the player: ${e.message}") }
                }
            }
            inboxRunning = false
        }
    }

    /** Hearth Link's own settings for this device: it's Hearth Truck, a truck. */
    val ENV = mapOf("HEARTH_LINK_KIND" to "truck", "HEARTH_LINK_EDITION" to "Hearth Truck")

    private val ID = Regex("^[0-9a-fA-F]{64}$")

    /** Kinds that aren't PCs to play (phones, tablets, TVs, this truck, watches). */
    private val NOT_PCS = setOf("phone", "tablet", "tv", "truck", "watch")

    /** `status`'s answer: this truck's name and your own PCs (not a friend's or family's, not TVs or phones), on first. */
    fun parseStatus(d: JSONObject): LinkState.Running {
        val peers = d.optJSONArray("peers") ?: JSONArray()
        val pcs = (0 until peers.length()).mapNotNull { peers.optJSONObject(it) }.filter { p ->
            val mine = p.optString("relation").let { it == "mine" || (it.isEmpty() && p.optBoolean("mine", !p.optBoolean("friend"))) }
            mine && ID.matches(p.optString("id")) && p.optString("kind") !in NOT_PCS
        }.map { LinkPc(it.optString("id").lowercase(), it.optString("name").ifBlank { "Your PC" }, it.optBoolean("online"), it.optString("kind")) }
            .sortedWith(compareBy({ !it.online }, { it.name.lowercase() }))
        return LinkState.Running(d.optJSONObject("me")?.optString("name").orEmpty(), pcs)
    }

    /** The PCs to play in what tv.inbox gave (anything else sent to a truck is left alone). */
    fun streamsIn(items: JSONArray): List<Pair<String, String>> = (0 until items.length()).mapNotNull { items.optJSONObject(it) }
        .filter { it.optString("kind") == "stream" }
        .mapNotNull { o ->
            val pc = o.optJSONObject("stream")?.optString("pc").orEmpty()
            if (ID.matches(pc)) pc.lowercase() to o.optString("title").ifBlank { "your PC" } else null
        }
}
