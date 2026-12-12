package dev.hearthos.truck.data

import dev.hearthos.theater.Catalog
import dev.hearthos.theater.CatalogRules
import dev.hearthos.theater.Item
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Hearth Truck's Theater (docs/THEATER.md, "The truck"; mockups hearth-truck-theater): the sites you added, each site's
 * catalog, and the titles you opened or made favorites. Kept on this screen with the safe file (SafeFile: atomic, a
 * .bak, never written over a file that couldn't be read); sites added here aren't shared with your other devices yet.
 */
data class TheaterSite(
    val id: String, val name: String, val url: String, val shelf: String, val added: Long,
    val opened: Long = 0, val hidden: Boolean = false,
) {
    fun toJson(): JSONObject = JSONObject().put("id", id).put("name", name).put("url", url).put("shelf", shelf).put("added", added).put("opened", opened).put("hidden", hidden)
    companion object {
        fun from(j: JSONObject): TheaterSite? {
            val id = j.optString("id"); val url = j.optString("url")
            if (id.isBlank() || url.isBlank()) return null
            return TheaterSite(id, j.optString("name").ifBlank { CatalogRules.hostName(url) }, url, j.optString("shelf").takeIf { it in SHELVES } ?: "Other", j.optLong("added"), j.optLong("opened"), j.optBoolean("hidden"))
        }
    }
}

/** A title you opened (Continue) or made a favorite. [pos] and [dur] in seconds, from the site's own player. */
data class KeptTitle(
    val site: String, val item: Item, val opened: Long = 0, val fav: Boolean = false, val favAt: Long = 0,
    val inContinue: Boolean = false, val pos: Double = 0.0, val dur: Double = 0.0,
) {
    /** How far you got (0..1), when the site's player said. */
    val progress: Double get() = if (dur > 0) (pos / dur).coerceIn(0.0, 1.0) else 0.0
    fun toJson(): JSONObject = JSONObject().put("site", site).put("item", item.toJson()).put("opened", opened).put("fav", fav).put("favAt", favAt)
        .put("continue", inContinue).put("pos", pos).put("dur", dur)
    companion object {
        fun from(j: JSONObject): KeptTitle? {
            val item = j.optJSONObject("item")?.let { Item.from(it) } ?: return null
            return KeptTitle(j.optString("site"), item, j.optLong("opened"), j.optBoolean("fav"), j.optLong("favAt"), j.optBoolean("continue"), j.optDouble("pos", 0.0).takeIf { it.isFinite() } ?: 0.0, j.optDouble("dur", 0.0).takeIf { it.isFinite() } ?: 0.0)
        }
    }
}

val SHELVES = listOf("Anime", "TV", "Movies", "Other")

/** Theater's own state: the sites and the kept titles. Plain Kotlin (the unit tests check every change). */
data class TheaterData(val sites: List<TheaterSite> = emptyList(), val titles: List<KeptTitle> = emptyList()) {
    fun toJson(): JSONObject = JSONObject().put("sites", JSONArray(sites.map { it.toJson() })).put("titles", JSONArray(titles.map { it.toJson() }))

    /** Continue: the titles you opened, newest first. */
    fun continueList(): List<KeptTitle> = titles.filter { it.inContinue && it.opened > 0 }.sortedByDescending { it.opened }
    fun favorites(): List<KeptTitle> = titles.filter { it.fav }.sortedByDescending { it.favAt }
    fun kept(site: String, url: String): KeptTitle? = titles.firstOrNull { it.site == site && it.item.url == url }
    fun site(id: String): TheaterSite? = sites.firstOrNull { it.id == id }

    /** A site added (or, already there, its shelf changed); its link checked first. */
    fun addSite(link: String, shelf: String, now: Long, name: String = ""): Pair<TheaterData, TheaterSite> {
        val url = siteLink(link) ?: throw IllegalArgumentException("That isn't a web address. Type it like kumo.watch or https://kumo.watch")
        val id = siteId(url)
        val old = site(id)
        val s = (old ?: TheaterSite(id, name.ifBlank { CatalogRules.hostName(url) }, url, shelf, now)).copy(shelf = shelf.takeIf { it in SHELVES } ?: "Other")
        return copy(sites = if (old != null) sites.map { if (it.id == id) s else it } else sites + s) to s
    }

    fun editSite(id: String, name: String, link: String, shelf: String): TheaterData {
        val url = siteLink(link) ?: throw IllegalArgumentException("That isn't a web address. Type it like kumo.watch or https://kumo.watch")
        return copy(sites = sites.map { if (it.id == id) it.copy(name = name.trim().ifBlank { CatalogRules.hostName(url) }.take(60), url = url, shelf = shelf.takeIf { s -> s in SHELVES } ?: it.shelf) else it })
    }

    /** A site taken out, with its kept titles (its catalog file goes too: [TheaterStore.removeSite]). */
    fun removeSite(id: String): TheaterData = copy(sites = sites.filter { it.id != id }, titles = titles.filter { it.site != id })
    fun showRows(id: String, shown: Boolean): TheaterData = copy(sites = sites.map { if (it.id == id) it.copy(hidden = !shown) else it })
    fun siteOpened(id: String, now: Long): TheaterData = copy(sites = sites.map { if (it.id == id) it.copy(opened = now) else it })

    private fun upsert(site: String, item: Item, f: (KeptTitle) -> KeptTitle): TheaterData {
        val i = titles.indexOfFirst { it.site == site && it.item.url == item.url }
        return if (i >= 0) copy(titles = titles.toMutableList().also { it[i] = f(it[i].copy(item = item)) }) else copy(titles = titles + f(KeptTitle(site, item)))
    }

    /** You opened a title: it goes to the front of Continue. */
    fun opened(site: String, item: Item, now: Long): TheaterData = upsert(site, item) { it.copy(opened = now, inContinue = true) }.trimmed()
    fun favorite(site: String, item: Item, on: Boolean, now: Long): TheaterData = upsert(site, item) { it.copy(fav = on, favAt = if (on) now else 0) }.trimmed()
    fun outOfContinue(site: String, url: String): TheaterData = copy(titles = titles.map { if (it.site == site && it.item.url == url) it.copy(inContinue = false) else it }).trimmed()
    fun clearContinue(): TheaterData = copy(titles = titles.map { it.copy(inContinue = false) }).trimmed()

    /** Where the site's player is ([pos] of [dur] seconds); nothing changes when it didn't say. */
    fun progress(site: String, url: String, pos: Double, dur: Double): TheaterData {
        if (!pos.isFinite() || !dur.isFinite() || dur <= 0 || pos < 0) return this
        return copy(titles = titles.map { if (it.site == site && it.item.url == url) it.copy(pos = pos, dur = dur) else it })
    }

    /** Titles neither in Continue nor favorites are let go; Continue keeps its newest [MAX_CONTINUE]. */
    private fun trimmed(): TheaterData {
        val keepContinue = continueList().take(MAX_CONTINUE).map { it.site to it.item.url }.toSet()
        return copy(titles = titles.mapNotNull { t ->
            val inC = t.inContinue && (t.site to t.item.url) in keepContinue
            if (!inC && !t.fav) null else t.copy(inContinue = inC)
        })
    }

    companion object {
        const val MAX_CONTINUE = 40

        fun from(j: JSONObject): TheaterData {
            val sa = j.optJSONArray("sites") ?: JSONArray(); val ta = j.optJSONArray("titles") ?: JSONArray()
            return TheaterData((0 until sa.length()).mapNotNull { sa.optJSONObject(it)?.let { o -> TheaterSite.from(o) } }.distinctBy { it.id },
                (0 until ta.length()).mapNotNull { ta.optJSONObject(it)?.let { o -> KeptTitle.from(o) } })
        }

        /** "kumo.watch" or "https://kumo.watch/home" → its https address; null when it isn't a web address. */
        fun siteLink(link: String): String? {
            var t = link.trim()
            if (t.isEmpty() || t.contains(' ')) return null
            if (!Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://").containsMatchIn(t)) t = "https://$t"
            val u = CatalogRules.absHttp(t, null)
            val host = CatalogRules.hostName(u)
            return if (u.isEmpty() || !host.contains('.')) null else u
        }

        /** A site's id: its host as a file name ("www.kumo.watch" → "kumo-watch"). */
        fun siteId(url: String): String = CatalogRules.hostName(url).lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-').ifEmpty { "site" }.take(60)
    }
}

/**
 * Theater's files: theater.json (the sites and kept titles) and catalog/<site>.json (a site's catalog), each with the
 * safe file. [problem] says why the file couldn't be read; nothing is saved over it then. CI's pictures fill it with
 * example sites ([demo]) that are never saved.
 */
class TheaterStore(private val dir: File) {
    private val safe = SafeFile(File(dir, "theater.json"))
    private val _data = MutableStateFlow(TheaterData())
    val data: StateFlow<TheaterData> = _data
    private val _catalogs = MutableStateFlow<Map<String, Catalog>>(emptyMap())
    val catalogs: StateFlow<Map<String, Catalog>> = _catalogs
    val problem = MutableStateFlow<String?>(null)
    @Volatile var demo = false
        private set

    init {
        when (val l = safe.load()) {
            SafeFile.Loaded.Missing -> {}
            is SafeFile.Loaded.Good -> { _data.value = TheaterData.from(l.json); if (l.fromBackup) problem.value = "Theater's file was damaged; its backup was used." }
            is SafeFile.Loaded.Broken -> problem.value = "${l.why}. Your sites are left alone; nothing new is saved until it's fixed."
        }
        _catalogs.value = _data.value.sites.mapNotNull { s -> loadCatalog(s.id)?.let { s.id to it } }.toMap()
    }

    private fun catalogFile(id: String) = SafeFile(File(File(dir, "catalog"), "$id.json"))
    private fun loadCatalog(id: String): Catalog? = (catalogFile(id).load() as? SafeFile.Loaded.Good)?.json?.optJSONObject("catalog")?.let { Catalog.from(it) }

    /** Changes Theater's state and saves it. False (and [problem] says why) when it couldn't be saved: nothing changes then. */
    @Synchronized fun change(f: TheaterData.() -> TheaterData): Boolean {
        val after = _data.value.f()
        if (after == _data.value) return true
        if (demo) { _data.value = after; return true }
        val j = after.toJson()
        val r = safe.save(JSONObject().put("sites", j.get("sites")).put("titles", j.get("titles")))
        return if (r.isSuccess) { _data.value = after; problem.value = null; true } else { problem.value = "Not saved: ${r.exceptionOrNull()?.message}"; false }
    }

    @Synchronized fun saveCatalog(id: String, c: Catalog): Boolean {
        _catalogs.value = _catalogs.value + (id to c)
        if (demo) return true
        return catalogFile(id).save(JSONObject().put("catalog", c.toJson())).isSuccess
    }

    @Synchronized fun removeSite(id: String): Boolean {
        val ok = change { removeSite(id) }
        if (ok) {
            _catalogs.value = _catalogs.value - id
            if (!demo) File(File(dir, "catalog"), "$id.json").let { f -> f.delete(); File(f.path + ".bak").delete() }
        }
        return ok
    }

    /** CI's pictures: example sites and titles in memory only (debug builds; never saved). */
    fun demo(d: TheaterData, catalogs: Map<String, Catalog>) { demo = true; _data.value = d; _catalogs.value = catalogs }
}
