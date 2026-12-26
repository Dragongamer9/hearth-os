package dev.hearthos.tv

import android.content.Context
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

/** One of your own PCs on Hearth Link (not a friend's or family's, not a phone, a truck or another TV). */
data class LinkPc(val id: String, val name: String, val online: Boolean) {
    companion object {
        private val NOT_PCS = setOf("phone", "tablet", "tv", "truck", "watch")

        /** From Hearth Link's `status` answer ({ok, data: {peers}}), the ones that are on first. */
        fun list(status: JSONObject): List<LinkPc> {
            val a = status.optJSONObject("data")?.optJSONArray("peers") ?: return emptyList()
            return (0 until a.length()).mapNotNull { a.optJSONObject(it) }.filter { p ->
                val mine = p.optString("relation").let { it == "mine" || (it.isEmpty() && !p.optBoolean("friend")) }
                mine && p.optString("id").isNotBlank() && p.optString("kind") !in NOT_PCS
            }.map { LinkPc(it.optString("id"), it.optString("name").ifBlank { "Your PC" }, it.optBoolean("online")) }.sortedBy { !it.online }
        }

        /** The PC to follow: the one picked, or the first that's on; null when it's off. */
        fun pick(pcs: List<LinkPc>, id: String): LinkPc? = if (id.isNotBlank()) pcs.firstOrNull { it.id == id && it.online } else pcs.firstOrNull { it.online }
    }
}

/** What a PC looks like now, read from its own settings (desktop.json) over Hearth Link: the truck's PcLook, on the TV. */
data class PcLook(
    val pc: String,
    /** The TV's look for it: arcade, glass or solid; "" when the PC wears another one (its colors still come). */
    val look: String,
    val dark: Boolean,
    /** The accent picked there, "#rrggbb"; "" when it's the look's own. */
    val accent: String,
    /** The PC's wallpaper: a picture file, or one of Hearth's own by name (the TV has those too); "" for the look's own. */
    val wallpaper: String,
) {
    /** A picture file on the PC that has to be sent here; Hearth's own wallpapers are in the app already. */
    val pictureFile: String get() = wallpaper.takeIf { it.startsWith("/") && !it.startsWith(OWN) }.orEmpty()

    fun toJson(): JSONObject = JSONObject().put("pc", pc).put("look", look).put("dark", dark).put("accent", accent).put("wallpaper", wallpaper)

    companion object {
        private const val OWN = "/usr/share/backgrounds/hearth/"
        private val COLOR = Regex("^#[0-9a-fA-F]{6}$")

        fun from(j: JSONObject): PcLook? = j.optString("pc").takeIf { it.isNotBlank() }?.let {
            PcLook(it, j.optString("look"), j.optBoolean("dark", true), j.optString("accent"), j.optString("wallpaper"))
        }

        /** From the PC's desktop.json (hosts/linux/desktop/shell/Settings.qml writes it; only these few keys are used). */
        fun parse(pc: String, j: JSONObject): PcLook {
            val look = when (j.optString("look")) { "arcade" -> "arcade"; "glass", "hearthglass" -> "glass"; "solid" -> "solid"; else -> "" }
            val wall = j.optString("wallpaper")
            val still = !wall.endsWith(".mp4") && !wall.endsWith(".webm") && (wall.startsWith("/") || wall.startsWith("builtin:") || wall.startsWith("anim:"))
            return PcLook(pc, look, j.optString("mode") != "light", j.optString("accent").takeIf { COLOR.matches(it) }?.lowercase().orEmpty(), if (still) wall else "")
        }
    }
}

/** A 3D printer on your PC's network, as the PC sees it (the truck's PcPrinter). */
data class PcPrinter(val id: String, val name: String, val state: String, val file: String, val percent: Int?, val minutesLeft: Int?, val picture: String) {
    val printing: Boolean get() = state in setOf("printing", "paused", "heating", "busy")
    val title: String get() = file.substringBeforeLast('.').ifBlank { "Your print" } + (percent?.let { ", $it % printed" } ?: ", printing")
    val about: String get() = when { state == "paused" -> "Paused on the $name"; minutesLeft != null -> "$minutesLeft min left on the $name"; else -> "On the $name" }

    fun toJson(): JSONObject = JSONObject().put("id", id).put("name", name).put("state", state).put("file", file).put("percent", percent ?: JSONObject.NULL)
        .put("minutesLeft", minutesLeft ?: JSONObject.NULL).put("printing", printing).put("title", title).put("about", about)

    companion object {
        /** From hearth_printers.py's `state` (progress in percent, time left in seconds, cameraFile a picture on the PC). */
        fun parse(id: String, name: String, j: JSONObject): PcPrinter? {
            if (!j.optBoolean("ok")) return null
            fun num(k: String): Double? = if (j.isNull(k)) null else j.optDouble(k).takeIf { !it.isNaN() }
            return PcPrinter(id, name, j.optString("state"), if (j.isNull("file")) "" else j.optString("file"), num("progress")?.toInt(), num("left")?.let { (it / 60).toInt() }, j.optString("cameraFile"))
        }
    }
}

/** The Couch room on your PC (docs/ROOMS.md): is there one, and is it the room you're in. */
data class CouchRoom(val id: String, val name: String, val here: Boolean, val back: String) {
    companion object {
        /** From the PC's activities.json; null when it has no Couch room. */
        fun parse(o: JSONObject): CouchRoom? {
            val ids = o.keys().asSequence().filter { it.startsWith("act:") && it.length > 4 }.map { it.substring(4) }.toList()
            fun room(id: String) = o.optJSONObject("act:$id") ?: JSONObject()
            val id = ids.firstOrNull { room(it).optString("icon") == "couch" } ?: ids.firstOrNull { room(it).optString("name").contains("couch", ignoreCase = true) } ?: return null
            // "default" (Desk) is the first room and always there, written or not
            return CouchRoom(id, room(id).optString("name").ifBlank { "Couch" }, o.optString("current") == id, "default")
        }
    }
}

/**
 * Follow my PC (Settings › Personalization): the look, accent, light or dark and wallpaper of one of your own PCs, asked for
 * over Hearth Link every few minutes while the PC is on, the same way Hearth Truck does it. The last answer is kept, so the
 * TV looks the same with the PC off; the choices made on the TV are never touched (the page lays the PC's over them while
 * Follow is on). Only reads on the PC, except the Couch room tile, which walks into the room when you press it.
 */
object PcFollow {
    private const val EVERY_MS = 5 * 60_000L
    @Volatile private var started = false
    @Volatile private var now: PcLook? = null
    @Volatile private var pcs: List<LinkPc> = emptyList()
    /** Why the last try didn't work, in plain words; "" when it did (or hasn't been tried). */
    @Volatile private var problem = ""
    @Volatile private var asked = 0L
    private lateinit var store: SettingsStore
    private lateinit var wall: File

    private fun settings() = TvApp.app.settings.read()
    private fun follows() = settings().optBoolean("followPc", true)

    @Synchronized private fun load(ctx: Context) {
        if (::store.isInitialized) return
        wall = File(ctx.filesDir, "pc-wallpaper.jpg")
        store = SettingsStore(File(ctx.filesDir, "pc-look.json"))
        now = PcLook.from(store.read())
    }

    fun start(ctx: Context) {
        val app = ctx.applicationContext
        load(app)
        if (started || !Link.available(app)) return
        started = true
        thread(name = "hearth-tv-follow", isDaemon = true) {
            while (true) {
                try {
                    if (follows()) {
                        pcs = LinkPc.list(Link.call(app, "status", JSONObject(), 10_000))
                        val pc = LinkPc.pick(pcs, settings().optString("followPcId"))
                        if (pc != null && System.currentTimeMillis() - asked > EVERY_MS) read(app, pc)
                    }
                } catch (e: Exception) { Logs.add("follow my PC: $e") }
                // soon after a PC comes on, then every few minutes (a look at Hearth Link on this TV costs nothing)
                try { Thread.sleep(30_000) } catch (_: InterruptedException) {}
            }
        }
    }

    /** What the page shows: the PC's look now or as it was last seen, why it couldn't be read, and your PCs. */
    fun state(ctx: Context): JSONObject {
        load(ctx.applicationContext)
        val out = JSONObject().put("problem", problem).put("look", now?.toJson() ?: JSONObject.NULL)
            .put("picture", if (now?.pictureFile?.isNotBlank() == true && wall.exists()) "/pc/wallpaper.jpg?v=" + wall.lastModified() else "")
        val a = JSONArray(); pcs.forEach { a.put(JSONObject().put("id", it.id).put("name", it.name).put("online", it.online)) }
        return out.put("pcs", a)
    }

    private fun pc(ctx: Context): LinkPc? {
        pcs = LinkPc.list(Link.call(ctx, "status", JSONObject(), 10_000))
        return LinkPc.pick(pcs, settings().optString("followPcId"))
    }

    private fun whyNone() = if (pcs.isEmpty()) "No PC is paired with this TV yet" else "Your PC is off or asleep"

    /** Reads it again now (turning Follow on, picking another PC). Blocking. */
    fun again(ctx: Context): JSONObject {
        load(ctx.applicationContext)
        val p = pc(ctx)
        if (p == null) problem = whyNone() else read(ctx, p)
        return state(ctx)
    }

    private fun run(ctx: Context, pc: String, cmd: List<String>, what: String = ""): Result<String> {
        val a = JSONObject().put("peer", pc).put("cmd", JSONArray(cmd)).put("input", "").put("what", what).put("secs", 20)
        val r = Link.call(ctx, "settings.remote", a, 60_000)
        if (!r.optBoolean("ok")) return Result.failure(Exception(r.optString("error").ifBlank { "Your PC didn't answer" }))
        return outOf(r.optJSONObject("data") ?: JSONObject())
    }

    /** What a program printed on the PC (remote_settings.rs answers {code, out, err}). */
    fun outOf(res: JSONObject): Result<String> {
        val code = res.optInt("code", 0)
        return if (code == 0) Result.success(res.optString("out"))
        else Result.failure(Exception(res.optString("err").trim().lines().lastOrNull()?.ifBlank { null } ?: "Your PC couldn't do that"))
    }

    @Synchronized private fun read(ctx: Context, pc: LinkPc) {
        asked = System.currentTimeMillis()
        val text = run(ctx, pc.id, listOf("sh", "-c", "cat \"\${XDG_CONFIG_HOME:-\$HOME/.config}/nimbus/desktop.json\"")).getOrElse { problem = it.message ?: "Your PC didn't answer"; Logs.add("follow my PC: $problem"); return }
        val look = try { PcLook.parse(pc.name, JSONObject(text)) } catch (_: Exception) { problem = "Your PC's look couldn't be read"; return }
        problem = ""
        val before = now
        val pic = look.pictureFile
        if (pic.isNotBlank() && (pic != before?.pictureFile || !wall.exists())) {
            // the picture, made small enough on the PC (1920 × 1080, a JPEG) and sent as text
            val py = "import sys,base64,io\nfrom PIL import Image,ImageOps\ni=ImageOps.fit(Image.open(sys.argv[1]).convert('RGB'),(1920,1080));b=io.BytesIO();i.save(b,'JPEG',quality=85);print(base64.b64encode(b.getvalue()).decode())"
            run(ctx, pc.id, listOf("python3", "-c", py, pic)).mapCatching { keepPicture(Base64.decode(it.trim(), Base64.DEFAULT)) }
                .onFailure { wall.delete(); Logs.add("follow my PC: the wallpaper: ${it.message}") }
        }
        now = look
        if (look != before) store.merge(look.toJson())
        if (look != before) MainActivity.emit(JSONObject().put("type", "pcLook"))
    }

    private fun keepPicture(bytes: ByteArray) {
        require(bytes.size > 3 && bytes[0] == 0xFF.toByte() && bytes[1] == 0xD8.toByte()) { "not a picture" }
        val t = File(wall.path + ".new")
        t.writeBytes(bytes)
        check(t.renameTo(wall)) { "couldn't be kept" }
    }

    /** The files the page shows from here (/pc/…): the PC's wallpaper and the printer camera's last picture. */
    fun file(ctx: Context, name: String): File? = when (name) {
        "wallpaper.jpg" -> File(ctx.filesDir, "pc-wallpaper.jpg")
        "printer.jpg" -> File(ctx.cacheDir, "pc-printer.jpg")
        else -> null
    }?.takeIf { it.exists() }

    private const val PRINTERS = "/usr/share/nimbus/desktop/shell/hearth_printers.py"

    /** The 3D printers your PC knows and what they're doing (hearth_printers on the PC); empty when it's off or has none. */
    fun printers(ctx: Context): JSONArray {
        val out = JSONArray()
        val p = pc(ctx) ?: return out
        val list = run(ctx, p.id, listOf("python3", PRINTERS, "list")).getOrNull()?.let(::lastJson)?.optJSONArray("printers") ?: return out
        for (i in 0 until list.length()) {
            val x = list.optJSONObject(i) ?: continue
            val id = x.optString("id")
            if (id.isBlank() || x.optString("kind") == "chiron") continue
            run(ctx, p.id, listOf("python3", PRINTERS, "state", id)).getOrNull()?.let(::lastJson)?.let { PcPrinter.parse(id, x.optString("name").ifBlank { "your printer" }, it) }?.let { out.put(it.toJson()) }
        }
        return out
    }

    /** Watch: one printer now, with a new picture from its camera when it has one ({printer, picture}). */
    fun watch(ctx: Context, id: String, name: String): JSONObject {
        val p = pc(ctx) ?: return JSONObject().put("error", whyNone())
        val st = run(ctx, p.id, listOf("python3", PRINTERS, "state", id, "--camera")).getOrElse { return JSONObject().put("error", it.message) }
        val pr = lastJson(st)?.let { PcPrinter.parse(id, name, it) } ?: return JSONObject().put("error", "The printer didn't answer your PC")
        val out = JSONObject().put("printer", pr.toJson()).put("picture", "")
        if (pr.picture.isNotBlank()) run(ctx, p.id, listOf("base64", "-w0", pr.picture)).onSuccess { b ->
            val f = File(ctx.cacheDir, "pc-printer.jpg")
            f.writeBytes(Base64.decode(b.trim(), Base64.DEFAULT))
            out.put("picture", "/pc/printer.jpg?v=" + System.currentTimeMillis())
        }
        return out
    }

    fun lastJson(text: String): JSONObject? = try { JSONObject(text.trim().lines().last()) } catch (_: Exception) { null }

    /** The Couch room on your PC: {pc, room: {name, here} or null} or {error}. */
    fun room(ctx: Context): JSONObject {
        val p = pc(ctx) ?: return JSONObject().put("error", whyNone())
        val (_, r) = couch(ctx, p).getOrElse { return JSONObject().put("error", it.message).put("pc", p.name) }
        return JSONObject().put("pc", p.name).put("room", r?.let { JSONObject().put("name", it.name).put("here", it.here) } ?: JSONObject.NULL)
    }

    private fun couch(ctx: Context, p: LinkPc): Result<Pair<LinkPc, CouchRoom?>> =
        run(ctx, p.id, listOf("sh", "-c", "cat \"\${XDG_CONFIG_HOME:-\$HOME/.config}/nimbus/activities.json\" 2>/dev/null || echo '{}'")).mapCatching { p to CouchRoom.parse(JSONObject(it)) }

    /** Walks into the Couch room on your PC, or back to its Desk; says what the PC says afterwards. */
    fun walk(ctx: Context): JSONObject {
        val p = pc(ctx) ?: return JSONObject().put("error", whyNone())
        val r = couch(ctx, p).getOrElse { return JSONObject().put("error", it.message) }.second ?: return room(ctx)
        val to = if (r.here) r.back else r.id
        run(ctx, p.id, listOf("hearth-mantel-ipc", "call", "activities", "switchTo", to), "walk into a room").onFailure { return JSONObject().put("error", "${p.name} isn't on its desktop, so it can't change rooms now") }
        // Mantel saves the room a moment after walking in
        repeat(5) { Thread.sleep(400); val n = couch(ctx, p).getOrNull()?.second; if (n != null && n.here != r.here) return JSONObject().put("pc", p.name).put("room", JSONObject().put("name", n.name).put("here", n.here)) }
        return room(ctx)
    }

    /** The games your PC has installed (Hearth Link's list), for search: [{id, title, store, pc, pcName}]. */
    fun games(ctx: Context): JSONArray {
        val out = JSONArray()
        val p = pc(ctx) ?: return out
        val a = Link.call(ctx, "games", JSONObject().put("peer", p.id), 45_000).optJSONObject("data")?.optJSONArray("games") ?: return out
        for (i in 0 until a.length()) a.optJSONObject(i)?.let { out.put(JSONObject().put("id", it.optString("id")).put("title", it.optString("title")).put("store", it.optString("store")).put("pc", p.id).put("pcName", p.name)) }
        return out
    }
}
