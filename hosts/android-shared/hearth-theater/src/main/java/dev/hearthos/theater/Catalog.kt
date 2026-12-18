package dev.hearthos.theater

import org.json.JSONArray
import org.json.JSONObject
import java.net.URI
import java.net.URLEncoder

/**
 * A site's catalog: the titles it lists, in rows named after the site's own sections. What the catalog reader
 * (reader.js, the PC Theater's own, hosts/hearth-theater/src/reader.js) hands back is checked here the same way the PC
 * Theater checks it (hosts/hearth-theater/src/lib.rs, `sanitize`): web addresses only, names tidied, rows of the same
 * name joined, each title once per row, the site's own home page left out, at most [MAX_ROWS] rows, [MAX_ROW_ITEMS]
 * titles a row and [MAX_ITEMS] a site. Plain Kotlin and org.json, so the unit tests check it.
 */
data class Item(
    val title: String, val url: String, val image: String = "", val kind: String = "", val episodes: Int = 0,
    val year: String = "", val desc: String = "",
) {
    fun toJson(): JSONObject = JSONObject().put("title", title).put("url", url).put("image", image).put("kind", kind)
        .put("episodes", episodes).put("year", year).put("desc", desc)

    /** "24 episodes", "2024", "Movie" … the line under a card. */
    fun line(): String = listOfNotNull(
        if (episodes > 0) "$episodes episode${if (episodes == 1) "" else "s"}" else null,
        year.ifEmpty { null },
        if (episodes == 0 && year.isEmpty()) KIND_WORDS[kind] else null,
    ).joinToString(" · ")

    companion object {
        fun from(j: JSONObject): Item? {
            val t = j.optString("title"); val u = j.optString("url")
            if (t.isBlank() || u.isBlank()) return null
            return Item(t, u, j.optString("image"), j.optString("kind"), j.optInt("episodes"), j.optString("year"), j.optString("desc"))
        }
    }
}

data class Row(val name: String, val items: List<Item>)

data class Catalog(
    val updated: Long, val rows: List<Row>, val search: String = "", val signin: Boolean = false,
    val sources: List<String> = emptyList(), val error: String = "",
) {
    val count: Int get() = rows.sumOf { it.items.size }

    fun toJson(): JSONObject = JSONObject().put("updated", updated).put("search", search).put("signin", signin).put("error", error)
        .put("sources", JSONArray(sources))
        .put("rows", JSONArray().apply { rows.forEach { r -> put(JSONObject().put("name", r.name).put("items", JSONArray().apply { r.items.forEach { put(it.toJson()) } })) } })

    companion object {
        fun from(j: JSONObject): Catalog {
            val rows = mutableListOf<Row>()
            val ra = j.optJSONArray("rows") ?: JSONArray()
            for (i in 0 until ra.length()) {
                val r = ra.optJSONObject(i) ?: continue
                val ia = r.optJSONArray("items") ?: JSONArray()
                rows += Row(r.optString("name"), (0 until ia.length()).mapNotNull { k -> ia.optJSONObject(k)?.let { Item.from(it) } })
            }
            val sa = j.optJSONArray("sources") ?: JSONArray()
            return Catalog(j.optLong("updated"), rows, j.optString("search"), j.optBoolean("signin"), (0 until sa.length()).map { sa.optString(it) }, j.optString("error"))
        }
    }
}

val KIND_WORDS = mapOf("movie" to "Movie", "series" to "Series", "episode" to "Episode", "video" to "Video")

object CatalogRules {
    val KINDS = listOf("movie", "series", "episode", "video")
    const val MAX_ROWS = 24
    const val MAX_ROW_ITEMS = 60
    const val MAX_ITEMS = 400
    const val MAX_NAME = 80
    /** How old a catalog may get before Theater reads the site again by itself (6 hours, as on the PC). */
    const val STALE_MS = 6L * 3600 * 1000
    /**
     * After a site couldn't be read, how long before Theater tries it again by itself (Refresh now still reads it at
     * once). Without it, a site that never lists (a bot check, a slow site) was read again, 90 seconds in a hidden
     * page, every time Theater's home came back, and that hidden page slowed the page being watched (the owner, Dec 12).
     */
    const val RETRY_MS = 60L * 60 * 1000

    /** "www.example.com" → "example.com" (a site's name when it has none). */
    fun hostName(url: String): String = try { URI(url.trim()).host?.removePrefix("www.") ?: "" } catch (_: Exception) { "" }

    private val NAMED = mapOf("amp" to "&", "lt" to "<", "gt" to ">", "quot" to "\"", "apos" to "'", "nbsp" to " ", "#39" to "'")

    fun decodeEntities(s: String): String {
        if (!s.contains('&')) return s
        return Regex("&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+|#39);").replace(s) { m ->
            val k = m.groupValues[1]
            NAMED[k] ?: when {
                k.startsWith("#x") || k.startsWith("#X") -> k.substring(2).toIntOrNull(16)?.let { String(Character.toChars(it)) }
                k.startsWith("#") -> k.substring(1).toIntOrNull()?.takeIf { it in 1..0x10FFFF }?.let { String(Character.toChars(it)) }
                else -> null
            } ?: m.value
        }
    }

    /** Entities decoded, spaces squeezed, cut to [n] characters (with …). */
    fun short(s: String, n: Int): String {
        val t = decodeEntities(s).split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
        return if (t.codePointCount(0, t.length) > n) t.substring(0, t.offsetByCodePoints(0, n - 1)) + "…" else t
    }

    fun cleanTitle(t: String): String = short(t, MAX_NAME)

    /** [s] as an absolute http(s) address (against [base]), without its #fragment; "" when it isn't one. */
    fun absHttp(s: String, base: String?): String {
        val t = s.trim()
        if (t.isEmpty() || t.length > 2048) return ""
        return try {
            val u = if (base != null) {
                var b = URI(base.trim().replace(" ", "%20"))
                if (b.rawPath.isNullOrEmpty()) b = URI(b.scheme, b.rawAuthority, "/", null, null)
                b.resolve(URI(t.replace(" ", "%20")))
            } else URI(t.replace(" ", "%20"))
            val scheme = u.scheme?.lowercase()
            if ((scheme == "http" || scheme == "https") && !u.host.isNullOrEmpty())
                scheme + "://" + u.rawAuthority + (u.rawPath?.ifEmpty { "/" } ?: "/") + (u.rawQuery?.let { "?$it" } ?: "")
            else ""
        } catch (_: Exception) { "" }
    }

    /** The same page (the site's home page among its titles). */
    fun sameSite(a: String, b: String): Boolean {
        fun k(s: String) = s.trimEnd('/').removePrefix("https://").removePrefix("http://").lowercase()
        return k(a) == k(b)
    }

    /** One title as reader.js found it, checked: a web address and a name are needed; the rest is tidied or dropped. */
    fun item(v: JSONObject, base: String?): Item? {
        val url = absHttp(v.optString("url"), base)
        val title = cleanTitle(v.optString("title"))
        if (url.isEmpty() || title.isEmpty()) return null
        val kind = v.optString("kind").takeIf { it in KINDS } ?: ""
        val episodes = (v.opt("episodes")?.let { (it as? Number)?.toLong() ?: it.toString().toLongOrNull() } ?: 0L).coerceIn(0, 100_000).toInt()
        val year = v.optString("year").filter { it.isDigit() }.take(4)
        return Item(title, url, absHttp(v.optString("image"), base), kind, episodes, if (year.length == 4) year else "", short(v.optString("desc"), 300))
    }

    /** What reader.js handed back for a site, made into its catalog (see the top of this file). */
    fun sanitize(raw: JSONObject, siteUrl: String, siteName: String, now: Long): Catalog {
        val name = siteName.trim().ifEmpty { hostName(siteUrl) }
        val fallback = "From $name"
        val rows = mutableListOf<Pair<String, MutableList<Item>>>()
        var total = 0
        val ra = raw.optJSONArray("rows") ?: JSONArray()
        for (i in 0 until ra.length()) {
            val r = ra.optJSONObject(i) ?: continue
            val rn = short(r.optString("name"), 60).ifEmpty { fallback }
            val idx = rows.indexOfFirst { it.first.equals(rn, ignoreCase = true) }.takeIf { it >= 0 } ?: run { rows += rn to mutableListOf(); rows.size - 1 }
            val ia = r.optJSONArray("items") ?: JSONArray()
            for (k in 0 until ia.length()) {
                if (total >= MAX_ITEMS || rows[idx].second.size >= MAX_ROW_ITEMS) break
                val it = item(ia.optJSONObject(k) ?: continue, siteUrl) ?: continue
                if (sameSite(it.url, siteUrl) || rows[idx].second.any { x -> x.url == it.url }) continue
                rows[idx].second += it
                total++
            }
        }
        val out = rows.filter { it.second.isNotEmpty() }.take(MAX_ROWS).map { Row(it.first, it.second) }
        val sa = raw.optJSONArray("sources") ?: JSONArray()
        val sources = (0 until minOf(sa.length(), 10)).map { short(sa.optString(it), 20) }
        return Catalog(now, out, searchTemplate(raw.optString("search"), siteUrl), raw.optBoolean("signin"), sources, raw.optString("error").take(200))
    }

    /** A search's results from a site's search page, checked the same way (each title once, at most MAX_ROW_ITEMS). */
    fun items(raw: JSONObject, page: String, siteUrl: String): List<Item> {
        val out = mutableListOf<Item>()
        val ia = raw.optJSONArray("items") ?: JSONArray()
        for (k in 0 until ia.length()) {
            if (out.size >= MAX_ROW_ITEMS) break
            val it = item(ia.optJSONObject(k) ?: continue, page) ?: continue
            if (sameSite(it.url, siteUrl) || sameSite(it.url, page) || out.any { x -> x.url == it.url }) continue
            out += it
        }
        return out
    }

    private const val QMARK = "hearthsearchterms"

    /** A search page's address with {searchTerms} where the words go, made absolute; "" when it isn't one. */
    fun searchTemplate(t: String, base: String?): String {
        if (!t.contains("{searchTerms}")) return ""
        val u = absHttp(t.replace("{searchTerms}", QMARK), base)
        if (u.isEmpty() || !u.contains(QMARK)) return ""
        return u.replace(QMARK, "{searchTerms}")
    }

    /** A search page's address for these words: {searchTerms} filled in, OpenSearch's other parts emptied
     *  ({startPage} and {startIndex} become 1). */
    fun searchUrl(template: String, words: String): String {
        val q = URLEncoder.encode(words.trim(), "UTF-8")
        return Regex("\\{([^}]*)\\}").replace(template) { m ->
            when (m.groupValues[1].trimEnd('?').substringAfterLast(':')) { "searchTerms" -> q; "startPage", "startIndex" -> "1"; else -> "" }
        }
    }

    /** What your sites list, searched at once ("In your sites"): titles whose name has every word, best first. */
    fun searchLocal(catalogs: Map<String, Catalog>, words: String, max: Int = 60): List<Pair<String, Item>> {
        val ws = words.lowercase().split(Regex("\\s+")).filter { it.isNotBlank() }
        if (ws.isEmpty()) return emptyList()
        val seen = HashSet<String>()
        val hits = mutableListOf<Triple<Int, String, Item>>()
        for ((site, c) in catalogs) for (r in c.rows) for (i in r.items) {
            val t = i.title.lowercase()
            if (ws.all { t.contains(it) } && seen.add(i.url)) hits += Triple(if (t.startsWith(ws[0])) 0 else 1, site, i)
        }
        return hits.sortedBy { it.first }.take(max).map { it.second to it.third }
    }

    /** The same title on your other sites ("Also on your other sites"): the same name, any site but [site]. */
    fun sameName(catalogs: Map<String, Catalog>, site: String, title: String): List<Pair<String, Item>> {
        fun norm(s: String) = s.lowercase().replace(Regex("[^a-z0-9]+"), " ").trim()
        val n = norm(title)
        if (n.isEmpty()) return emptyList()
        val seen = HashSet<String>()
        return catalogs.filterKeys { it != site }.flatMap { (s, c) -> c.rows.flatMap { r -> r.items.filter { norm(it.title).startsWith(n) && seen.add(it.url) }.map { s to it } } }.take(12)
    }

    /** The catalogs older than STALE_MS (or never read), most recently opened first; one that failed less than
     *  RETRY_MS ago ([failedAt], 0 never) waits. */
    fun stale(ids: List<String>, updated: (String) -> Long, opened: (String) -> Long, now: Long, failedAt: (String) -> Long = { 0L }): List<String> =
        ids.filter { now - updated(it) > STALE_MS && now - failedAt(it) > RETRY_MS }.sortedByDescending { opened(it) }
}
