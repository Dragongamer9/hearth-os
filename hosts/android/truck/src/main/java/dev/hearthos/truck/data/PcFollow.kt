package dev.hearthos.truck.data

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Base64
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkPc
import dev.hearthos.truck.link.LinkState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** What a PC looks like now, read from its own settings (desktop.json) over Hearth Link. */
data class PcLook(
    val pc: String,
    /** The truck's own look for it (HearthLook ids); null when the PC wears one the truck doesn't have (its colors still come). */
    val look: String?,
    val dark: Boolean,
    /** The accent picked there (ARGB); null: the look's own. */
    val accent: Int?,
    /** The PC's wallpaper when it's a picture file; "" when it's the look's own. */
    val wallpaper: String,
) {
    fun toJson(): JSONObject = JSONObject().put("pc", pc).put("look", look ?: "").put("dark", dark).put("accent", accent ?: 0).put("wallpaper", wallpaper)

    companion object {
        fun from(j: JSONObject): PcLook? = j.optString("pc").takeIf { it.isNotBlank() }?.let {
            PcLook(it, j.optString("look").ifBlank { null }, j.optBoolean("dark", true), j.optInt("accent").takeIf { a -> a != 0 }, j.optString("wallpaper"))
        }

        /** From the PC's desktop.json (hosts/linux/desktop/shell/Settings.qml writes it; only these few keys are used). */
        fun parse(pc: String, j: JSONObject): PcLook {
            val look = when (j.optString("look")) { "arcade" -> "arcade"; "glass", "hearthglass" -> "glass"; "solid" -> "solid"; else -> null }
            val wall = j.optString("wallpaper")
            return PcLook(pc, look, j.optString("mode") != "light", parseHex(j.optString("accent")), wall.takeIf { it.startsWith("/") && !it.endsWith(".mp4") && !it.endsWith(".webm") }.orEmpty())
        }
    }
}

/** The settings as the truck shows them: the PC's look, colors and light or dark while Follow my PC is on and it's been read. */
fun TruckSettings.followed(pc: PcLook?): TruckSettings =
    if (!followPc || pc == null) this
    else copy(hearthLook = pc.look ?: hearthLook, colors = pc.accent?.let { ColorChoice.Accent(it).encode() } ?: "", background = if (pc.dark) "dark" else "light")

/**
 * Follow my PC (Settings › Personalization; the owner, Dec 24: "My theme follows from my PC"): the look, accent, light or
 * dark and wallpaper of one of your own PCs, asked for over Hearth Link every few minutes while the PC is on. The last
 * answer is kept, so the truck looks the same with the PC off; his own choices in the truck's settings are never touched.
 * Only reads on the PC, and only on a PC that's his own.
 */
object PcFollow {
    val now = MutableStateFlow<PcLook?>(null)
    /** Why the last try didn't work, in plain words; null when it did (or hasn't been tried). */
    val problem = MutableStateFlow<String?>(null)
    val wallpaper = MutableStateFlow<Bitmap?>(null)
    private const val EVERY_MS = 5 * 60_000L
    private var file: SafeFile? = null
    private var wallFile: File? = null

    fun start(app: TruckApp, scope: CoroutineScope) {
        val f = SafeFile(File(app.filesDir, "pc-look.json")); file = f
        val w = File(app.filesDir, "pc-wallpaper.jpg"); wallFile = w
        now.value = when (val l = f.load()) { is SafeFile.Loaded.Good -> PcLook.from(l.json); else -> null }
        if (now.value?.wallpaper?.isNotBlank() == true && w.exists()) wallpaper.value = runCatching { BitmapFactory.decodeFile(w.path) }.getOrNull()
        scope.launch(Dispatchers.IO) {
            var last = 0L
            // asked once Hearth Link knows a PC that's on, then every few minutes
            HearthLink.state.collect { st ->
                val pc = pick((st as? LinkState.Running)?.pcs.orEmpty(), app.settings.value.value.followPcId)
                if (app.settings.value.value.followPc && pc != null && System.currentTimeMillis() - last > EVERY_MS) { last = System.currentTimeMillis(); read(app, pc) }
            }
        }
        scope.launch(Dispatchers.IO) { while (true) { delay(EVERY_MS); if (app.settings.value.value.followPc) runCatching { HearthLink.refresh(app); again(app) } } }
    }

    /** The PC to follow: the one picked, or the first that's on (a PC, not a phone or a TV); null when it's off. */
    fun pick(pcs: List<LinkPc>, id: String): LinkPc? = if (id.isNotBlank()) pcs.firstOrNull { it.id == id && it.online } else pcs.firstOrNull { it.online }

    /** Reads it again now (Personalization's Try again, and turning Follow on). Blocking. */
    fun again(app: TruckApp) {
        val pcs = (HearthLink.state.value as? LinkState.Running)?.pcs.orEmpty()
        val pc = pick(pcs, app.settings.value.value.followPcId)
        if (pc == null) problem.value = if (pcs.isEmpty()) "No PC is paired with this truck yet" else "Your PC is off or asleep"
        else read(app, pc)
    }

    private fun run(ctx: Context, pc: String, vararg cmd: String): Result<String> {
        val a = JSONObject().put("peer", pc).put("cmd", JSONArray(cmd.toList())).put("input", "").put("what", "").put("secs", 20)
        val r = HearthLink.call(ctx, "settings.remote", a, 60_000)
        if (!r.optBoolean("ok")) return Result.failure(Exception(r.optString("error").ifBlank { "Your PC didn't answer" }))
        return outOf(r.optJSONObject("data") ?: JSONObject())
    }

    /** What a program printed on the PC (remote_settings.rs answers {code, out, err}). */
    fun outOf(res: JSONObject): Result<String> {
        val code = res.optInt("code", 0)
        return if (code == 0) Result.success(res.optString("out")) else Result.failure(Exception(res.optString("err").trim().lines().lastOrNull()?.ifBlank { null } ?: "Your PC couldn't read its look"))
    }

    private fun read(app: TruckApp, pc: LinkPc) {
        val text = run(app, pc.id, "sh", "-c", "cat \"\${XDG_CONFIG_HOME:-\$HOME/.config}/nimbus/desktop.json\"").getOrElse { problem.value = it.message; TruckLog.log("follow my PC: ${it.message}"); return }
        val look = runCatching { PcLook.parse(pc.name, JSONObject(text)) }.getOrElse { problem.value = "Your PC's look couldn't be read"; return }
        problem.value = null
        val before = now.value
        now.value = look
        if (look != before) file?.save(look.toJson())
        if (look.wallpaper.isBlank()) { wallpaper.value = null; return }
        if (look.wallpaper == before?.wallpaper && wallpaper.value != null) return
        // the picture, made small enough on the PC (at most 1200 × 1920, a JPEG) and sent as text
        val py = "import sys,base64,io\nfrom PIL import Image,ImageOps\ni=ImageOps.fit(Image.open(sys.argv[1]).convert('RGB'),(1200,1920));b=io.BytesIO();i.save(b,'JPEG',quality=85);print(base64.b64encode(b.getvalue()).decode())"
        run(app, pc.id, "python3", "-c", py, look.wallpaper).onSuccess { b64 ->
            runCatching {
                val bytes = Base64.decode(b64.trim(), Base64.DEFAULT)
                val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: error("not a picture")
                wallFile?.let { f -> val t = File(f.path + ".new"); t.writeBytes(bytes); t.renameTo(f) }
                wallpaper.value = bmp
            }.onFailure { TruckLog.log("follow my PC: the wallpaper: ${it.message}") }
        }.onFailure { wallpaper.value = null; TruckLog.log("follow my PC: the wallpaper: ${it.message}") }
    }

    /** A picture file on the PC (the printer's camera), small enough to send. */
    fun picture(app: TruckApp, path: String): Bitmap? {
        val pc = pick((HearthLink.state.value as? LinkState.Running)?.pcs.orEmpty(), app.settings.value.value.followPcId) ?: return null
        return run(app, pc.id, "base64", "-w0", path).getOrNull()?.let { runCatching { val b = Base64.decode(it.trim(), Base64.DEFAULT); BitmapFactory.decodeByteArray(b, 0, b.size) }.getOrNull() }
    }

    /** The 3D printers your PC knows and what they're doing (hearth_printers on the PC); empty when it's off or has none. */
    fun printers(app: TruckApp, picture: Boolean = false): List<PcPrinter> {
        val pc = pick((HearthLink.state.value as? LinkState.Running)?.pcs.orEmpty(), app.settings.value.value.followPcId) ?: return emptyList()
        val tool = "/usr/share/nimbus/desktop/shell/hearth_printers.py"
        val list = run(app, pc.id, "python3", tool, "list").getOrNull()?.let { runCatching { JSONObject(it.trim().lines().last()) }.getOrNull() } ?: return emptyList()
        val a = list.optJSONArray("printers") ?: return emptyList()
        return (0 until a.length()).mapNotNull { a.optJSONObject(it) }.filter { it.optString("kind") != "chiron" }.mapNotNull { p ->
            val id = p.optString("id").ifBlank { return@mapNotNull null }
            val cmd = listOf("python3", tool, "state", id) + if (picture) listOf("--camera") else emptyList()
            run(app, pc.id, *cmd.toTypedArray()).getOrNull()?.let { runCatching { PcPrinter.parse(p.optString("name").ifBlank { "your printer" }, JSONObject(it.trim().lines().last())) }.getOrNull() }
        }
    }
}

/** A 3D printer on your PC's network, as the PC sees it. */
data class PcPrinter(val name: String, val state: String, val file: String, val percent: Int?, val minutesLeft: Int?, val picture: String) {
    val printing: Boolean get() = state in setOf("printing", "paused", "heating", "busy")
    val title: String get() = file.substringBeforeLast('.').ifBlank { "Your print" } + (percent?.let { ", $it % printed" } ?: ", printing")
    val about: String get() = when { state == "paused" -> "Paused on the $name"; minutesLeft != null -> "$minutesLeft min left on the $name"; else -> "On the $name" }

    companion object {
        /** From hearth_printers.py's `state` (progress in percent, time left in seconds, cameraFile a picture on the PC). */
        fun parse(name: String, j: JSONObject): PcPrinter? {
            if (!j.optBoolean("ok")) return null
            fun num(k: String): Double? = if (j.isNull(k)) null else j.optDouble(k).takeIf { !it.isNaN() }
            return PcPrinter(name, j.optString("state"), if (j.isNull("file")) "" else j.optString("file"), num("progress")?.toInt(), num("left")?.let { (it / 60).toInt() }, j.optString("cameraFile"))
        }
    }
}
