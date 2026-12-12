package dev.hearthos.theater

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A site's catalog checked the way the PC Theater checks it (hosts/hearth-theater/src/lib.rs, sanitize). */
class CatalogTest {
    private fun raw(vararg rows: Pair<String, List<JSONObject>>) = JSONObject().put("rows", JSONArray().apply {
        rows.forEach { (n, items) -> put(JSONObject().put("name", n).put("items", JSONArray(items))) }
    })
    private fun t(title: String, url: String, extra: JSONObject.() -> Unit = {}) = JSONObject().put("title", title).put("url", url).apply(extra)

    @Test fun rowsNamedAfterTheSiteOrFromIt() {
        val c = CatalogRules.sanitize(raw("Popular" to listOf(t("A", "/a")), "" to listOf(t("B", "https://kumo.watch/b"))), "https://kumo.watch/", "", 5)
        assertEquals(listOf("Popular", "From kumo.watch"), c.rows.map { r -> r.name })
        assertEquals("https://kumo.watch/a", c.rows[0].items[0].url)
        assertEquals(5L, c.updated)
    }

    @Test fun sameNameRowsJoinAndEachTitleOnce() {
        val c = CatalogRules.sanitize(raw("New" to listOf(t("A", "/a"), t("A again", "/a")), "new" to listOf(t("C", "/c"))), "https://s.tv/", "S", 0)
        assertEquals(1, c.rows.size)
        assertEquals(listOf("https://s.tv/a", "https://s.tv/c"), c.rows[0].items.map { x -> x.url })
    }

    @Test fun onlyWebAddressesAndNamesAndNotTheHomePage() {
        val c = CatalogRules.sanitize(raw("R" to listOf(t("", "/x"), t("J", "javascript:alert(1)"), t("Home", "https://s.tv/"), t("Mail", "mailto:a@b.c"), t("Ok", "https://s.tv/ok#frag"))), "https://s.tv", "S", 0)
        assertEquals(listOf("https://s.tv/ok"), c.rows.single().items.map { x -> x.url })
    }

    @Test fun tidiesNamesYearsKindsAndEpisodes() {
        val i = CatalogRules.item(t("  Tom &amp; Jerry\n  Show ", "/t") { put("year", "aired 2024!"); put("kind", "series"); put("episodes", "24"); put("image", "/p.jpg") }, "https://s.tv/")!!
        assertEquals("Tom & Jerry Show", i.title)
        assertEquals("2024", i.year)
        assertEquals("series", i.kind)
        assertEquals(24, i.episodes)
        assertEquals("https://s.tv/p.jpg", i.image)
        assertEquals("", CatalogRules.item(t("X", "/x") { put("kind", "podcast") }, "https://s.tv/")!!.kind)
        assertEquals("24 episodes · 2024", i.line())
    }

    @Test fun capsRowsTitlesAndSite() {
        val many = (1..100).map { n -> t("T$n", "/t$n") }
        val c = CatalogRules.sanitize(raw("R" to many), "https://s.tv/", "S", 0)
        assertEquals(CatalogRules.MAX_ROW_ITEMS, c.rows.single().items.size)
        val rows = (1..30).map { r -> "Row $r" to (1..20).map { n -> t("T$r-$n", "/t$r-$n") } }.toTypedArray()
        val d = CatalogRules.sanitize(raw(*rows), "https://s.tv/", "S", 0)
        assertTrue(d.count <= CatalogRules.MAX_ITEMS)
        assertTrue(d.rows.size <= CatalogRules.MAX_ROWS)
        val long = CatalogRules.cleanTitle("x".repeat(200))
        assertEquals(CatalogRules.MAX_NAME, long.length)
        assertTrue(long.endsWith("…"))
    }

    @Test fun searchTemplatesAndAddresses() {
        assertEquals("https://s.tv/search?q={searchTerms}", CatalogRules.searchTemplate("/search?q={searchTerms}", "https://s.tv/"))
        assertEquals("", CatalogRules.searchTemplate("/search", "https://s.tv/"))
        assertEquals("https://s.tv/search?q=sky+lanterns&p=1", CatalogRules.searchUrl("https://s.tv/search?q={searchTerms}&p={startPage?}", "sky lanterns"))
    }

    @Test fun keptAndReadBack() {
        val c = CatalogRules.sanitize(raw("Popular" to listOf(t("A", "/a") { put("episodes", 3) })), "https://s.tv/", "S", 9)
        assertEquals(c, Catalog.from(JSONObject(c.toJson().toString())))
    }

    @Test fun searchesYourSitesAndFindsTheSameTitleElsewhere() {
        val a = CatalogRules.sanitize(raw("R" to listOf(t("Skyward Lanterns", "/sky"), t("Paper Comets", "/pc"))), "https://a.tv/", "A", 0)
        val b = CatalogRules.sanitize(raw("R" to listOf(t("Skyward Lanterns: Film", "/skyf"))), "https://b.tv/", "B", 0)
        val all = mapOf("a" to a, "b" to b)
        assertEquals(listOf("https://a.tv/sky", "https://b.tv/skyf"), CatalogRules.searchLocal(all, "sky lan").map { x -> x.second.url })
        assertEquals(listOf("b"), CatalogRules.sameName(all, "a", "Skyward Lanterns").map { x -> x.first })
    }

    @Test fun staleCatalogsMostRecentlyOpenedFirst() {
        val now = 100L * 3600 * 1000
        val upd = mapOf("a" to now - 7 * 3600 * 1000, "b" to now - 3600 * 1000, "c" to 0L)
        val opened = mapOf("a" to 1L, "c" to 5L)
        assertEquals(listOf("c", "a"), CatalogRules.stale(listOf("a", "b", "c"), { upd[it] ?: 0 }, { opened[it] ?: 0 }, now))
    }

    // Dec 12: a site that never listed was read again (90 s in a hidden page) each time Theater's home came back,
    // slowing the page being watched; after a failed read it waits an hour before Theater tries it by itself
    @Test fun aSiteThatFailedWaitsBeforeItsReadAgainByItself() {
        val now = 100L * 3600 * 1000
        val failed = mapOf("a" to now - 60_000L, "c" to now - CatalogRules.RETRY_MS - 1)
        assertEquals(listOf("c", "b"), CatalogRules.stale(listOf("a", "b", "c"), { 0L }, { if (it == "c") 2L else 1L }, now) { failed[it] ?: 0L })
    }
}
