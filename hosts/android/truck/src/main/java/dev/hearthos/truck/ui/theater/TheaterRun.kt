package dev.hearthos.truck.ui.theater

import android.graphics.BitmapFactory
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import dev.hearthos.theater.CatalogReader
import dev.hearthos.theater.CatalogRules
import dev.hearthos.theater.Item
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TheaterSite
import dev.hearthos.truck.data.TruckLog
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/** Where Theater is: the title page's title, what the viewer shows, its full screen, the shelf. */
object TheaterNav {
    data class Open(val site: String, val item: Item)
    val title = MutableStateFlow<Open?>(null)
    val viewing = MutableStateFlow<Open?>(null)
    /** The viewer without the strip and the bar (⤢). */
    val fullScreen = MutableStateFlow(false)
    val shelf = MutableStateFlow("All")
    /** Settings › Theater's note about turning Pause video while driving off is open (CI's pictures open it too). */
    val note = MutableStateFlow(false)
}

/**
 * Reading sites' catalogs (one at a time, CatalogReader, shared with the PC Theater's reader) and searching them. Each
 * site's state: [reading] while it's read, [failed] with why it couldn't be (shown with Try again).
 */
object TheaterReads {
    val reading = MutableStateFlow<Set<String>>(emptySet())
    val failed = MutableStateFlow<Map<String, String>>(emptyMap())
    private val queue = ArrayDeque<String>()
    private var reader: CatalogReader? = null
    private var searcher: CatalogReader? = null
    /** When each site last couldn't be read (it waits CatalogRules.RETRY_MS before Theater tries it by itself). */
    private val failedAt = HashMap<String, Long>()
    /** The viewer is open: no hidden reading runs beside the page being watched (it shared its renderer and slowed it). */
    private var held = false

    private fun reader(app: TruckApp) = reader ?: CatalogReader(app, blockAds = { app.settings.value.value.theaterAdBlock }).also { reader = it }

    /** Reads a site again (Refresh now, a new site, a link changed). */
    fun refresh(app: TruckApp, id: String) {
        if (app.theater.demo) return
        if (id in reading.value || id in queue) return
        queue.addLast(id)
        reading.value = reading.value + id
        failed.value = failed.value - id
        if (queue.size == 1 && !held) next(app)
    }

    /**
     * While Theater's viewer is on the screen ([on]), a reading stops and waits; it starts again from the top when the
     * viewer goes.
     */
    fun hold(app: TruckApp, on: Boolean) {
        if (held == on) return
        held = on
        if (on) { reader?.stop(); running.clear(); if (queue.isNotEmpty()) TruckLog.log("theater: reading ${queue.first()} waits while a page is watched") }
        // a moment later, so going straight from one page to another never starts a reading in between
        else android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ if (!held && queue.isNotEmpty() && queue.first() !in running) next(app) }, 1_000)
    }

    /** The site being read now (so a resume never starts the same reading twice). */
    private val running = HashSet<String>()

    /** The catalogs older than six hours, read in the background when Theater opens (as on the PC). */
    fun refreshStale(app: TruckApp) {
        val d = app.theater.data.value
        val c = app.theater.catalogs.value
        CatalogRules.stale(d.sites.map { it.id }, { c[it]?.updated ?: 0L }, { d.site(it)?.opened ?: 0L }, System.currentTimeMillis()) { failedAt[it] ?: 0L }.forEach { refresh(app, it) }
    }

    private fun next(app: TruckApp) {
        val id = queue.firstOrNull() ?: return
        val site = app.theater.data.value.site(id)
        if (site == null) { done(app, id); return }
        running.clear(); running.add(id)
        reader(app).read(site.url) { r ->
            running.remove(id)
            when (r) {
                is CatalogReader.Result.Read -> {
                    val c = CatalogRules.sanitize(r.raw, site.url, site.name, System.currentTimeMillis())
                    // a site added without a name takes the page's own title
                    val title = r.raw.optString("title").trim()
                    if (site.name == CatalogRules.hostName(site.url) && title.isNotEmpty() && title.length <= 40) app.theater.change { editSite(id, title, site.url, site.shelf) }
                    if (c.rows.isEmpty()) failedAt[id] = System.currentTimeMillis() else failedAt.remove(id)
                    if (c.rows.isEmpty()) failed.value = failed.value + (id to if (c.signin) "${site.name} wants you signed in first. Open the site, sign in, then Refresh now." else "${site.name} didn't list any titles Theater could read. Open the site to watch, or Refresh now later.")
                    if (!app.theater.saveCatalog(id, c)) failed.value = failed.value + (id to "${site.name}'s list was read but couldn't be saved on this screen.")
                    TruckLog.log("theater: read ${site.id}: ${c.count} titles in ${c.rows.size} rows")
                }
                is CatalogReader.Result.Failed -> { failedAt[id] = System.currentTimeMillis(); failed.value = failed.value + (id to r.why); TruckLog.log("theater: couldn't read ${site.id}: ${r.why}") }
            }
            done(app, id)
        }
    }

    private fun done(app: TruckApp, id: String) {
        queue.remove(id)
        reading.value = reading.value - id
        if (queue.isNotEmpty() && !held) next(app)
    }

    /** A search on each site that has its own search page, one after another: [found] gets each site's results. */
    fun search(app: TruckApp, words: String, found: (TheaterSite, List<Item>?, String?) -> Unit) {
        val sites = app.theater.data.value.sites.filter { app.theater.catalogs.value[it.id]?.search?.isNotEmpty() == true }
        val s = searcher ?: CatalogReader(app, blockAds = { app.settings.value.value.theaterAdBlock }).also { searcher = it }
        s.stop()
        fun go(k: Int) {
            val site = sites.getOrNull(k) ?: return
            val url = CatalogRules.searchUrl(app.theater.catalogs.value[site.id]!!.search, words)
            s.read(url, mode = "search", timeoutMs = 45_000) { r ->
                when (r) {
                    is CatalogReader.Result.Read -> found(site, CatalogRules.items(r.raw, url, site.url), null)
                    is CatalogReader.Result.Failed -> found(site, null, r.why)
                }
                go(k + 1)
            }
        }
        go(0)
    }

    fun stopSearch() { searcher?.stop() }
}

/** Posters: from the site, kept small in memory and on disk (cache/posters), loaded off the screen's thread. */
object Posters {
    private val mem = object : android.util.LruCache<String, ImageBitmap>(80) {}

    private fun file(app: TruckApp, url: String) = File(File(app.cacheDir, "posters"), Integer.toHexString(url.hashCode()) + "-" + url.length)

    suspend fun get(app: TruckApp, url: String): ImageBitmap? {
        if (url.isBlank()) return null
        mem.get(url)?.let { return it }
        return withContext(Dispatchers.IO) {
            runCatching {
                val f = file(app, url)
                if (!f.exists() || f.length() == 0L) {
                    f.parentFile?.mkdirs()
                    val c = URL(url).openConnection() as HttpURLConnection
                    c.connectTimeout = 8000; c.readTimeout = 12000
                    c.setRequestProperty("User-Agent", dev.hearthos.theater.WebNav.FALLBACK_UA)
                    c.inputStream.use { inp -> val tmp = File(f.path + ".tmp"); tmp.outputStream().use { o -> inp.copyTo(o, 64 * 1024) }; if (tmp.length() > 6_000_000) { tmp.delete(); error("too big") }; tmp.renameTo(f) }
                }
                val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(f.path, o)
                var sample = 1
                while (o.outWidth / (sample * 2) >= 360 && o.outHeight / (sample * 2) >= 360) sample *= 2
                BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = sample })?.asImageBitmap()
            }.getOrNull()?.also { mem.put(url, it) }
        }
    }
}

/** A poster, once it has come (null meanwhile, or when the site has none: the card draws its name instead). */
@Composable
fun rememberPoster(app: TruckApp, url: String): ImageBitmap? {
    var img by remember(url) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(url) { img = Posters.get(app, url) }
    return img
}
