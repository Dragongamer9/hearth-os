package dev.hearthos.truck.ui.theater

import dev.hearthos.theater.Catalog
import dev.hearthos.theater.Item
import dev.hearthos.theater.Row
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.KeptTitle
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.data.TheaterData
import dev.hearthos.truck.data.TheaterSite
import dev.hearthos.truck.data.TruckData
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * CI's pictures of Theater only (debug builds, --ez theaterdemo true): the mockups' made-up sites and titles in memory
 * (never saved), and the truck parked, moving or with no speed (--es drive parked|moving|unknown), kept fresh every
 * second like a real CAN box. Never in a build the truck runs: MainActivity checks BuildConfig.DEBUG.
 */
object TheaterDemo {
    private fun i(t: String, site: String, kind: String = "series", eps: Int = 0, year: String = "", desc: String = "") =
        Item(t, "https://$site/title/" + t.lowercase().replace(Regex("[^a-z0-9]+"), "-"), "", kind, eps, year, desc)

    fun fill(app: TruckApp, drive: String, note: Boolean, scope: CoroutineScope) {
        val now = System.currentTimeMillis()
        val k = "kumo.watch"; val r = "reeltown.tv"; val c = "cinevault.net"
        val sky = i("Skyward Lanterns", k, eps = 24, year = "2024", desc = "A lighthouse keeper's daughter follows the floating lanterns to a city in the clouds.")
        val pop = listOf(i("Paper Comets", k, eps = 12), i("Moonlit Garage", k, eps = 24), i("Ember Knights", k, eps = 13), i("Tidewalker", k, eps = 26), i("Glass Orchard", k, eps = 12), i("Static Bloom", k, eps = 10), sky)
        val harbor = i("Harbor Nights", r, eps = 20); val haul = i("The Long Haul", c, "movie", year = "2023")
        val sites = listOf(
            TheaterSite("kumo-watch", "kumo.watch", "https://$k/", "Anime", now - 9 * 86400000L, now - 3600000L),
            TheaterSite("reeltown-tv", "reeltown.tv", "https://$r/", "TV", now - 8 * 86400000L),
            TheaterSite("cinevault-net", "cinevault.net", "https://$c/", "Movies", now - 7 * 86400000L),
        )
        val titles = listOf(
            KeptTitle("kumo-watch", sky, now - 12 * 3600000L, fav = true, favAt = now - 5, inContinue = true, pos = 1080.0, dur = 1440.0),
            KeptTitle("reeltown-tv", harbor, now - 20 * 3600000L, fav = true, favAt = now - 6, inContinue = true, pos = 900.0, dur = 2700.0),
            KeptTitle("cinevault-net", haul, now - 30 * 3600000L, inContinue = true, pos = 3000.0, dur = 5880.0),
            KeptTitle("cinevault-net", i("Iron Prairie", c, "movie", year = "2022"), fav = true, favAt = now - 7),
            KeptTitle("kumo-watch", pop[1], fav = true, favAt = now - 8),
            KeptTitle("reeltown-tv", i("Blue Ridge Rally", r, eps = 8), fav = true, favAt = now - 9),
            KeptTitle("kumo-watch", pop[0], fav = true, favAt = now - 10),
        )
        val cats = mapOf(
            "kumo-watch" to Catalog(now, listOf(Row("Popular", pop), Row("New episodes", pop.reversed())), "https://$k/search?q={searchTerms}"),
            "reeltown-tv" to Catalog(now, listOf(Row("New episodes", listOf(harbor, i("Skyward Lanterns", r, eps = 24), i("Blue Ridge Rally", r, eps = 8))))),
            "cinevault-net" to Catalog(now, listOf(Row("Movies", listOf(haul, i("Iron Prairie", c, "movie", year = "2022"), i("Skyward Lanterns: Film", c, "movie", year = "2025"))))),
        )
        app.theater.demo(TheaterData(sites, titles), cats)
        TheaterNav.title.value = TheaterNav.Open("kumo-watch", sky)
        // the viewer loads nothing in CI (no real site is opened); its picture is the card over it
        TheaterNav.viewing.value = TheaterNav.Open("kumo-watch", sky.copy(url = "about:blank"))
        TheaterNav.note.value = note
        scope.launch {
            while (true) {
                when (drive) {
                    "parked" -> TruckData.put(Source.CanBox, { copy(speedMph = 0.0, gear = "P") }, listOf("speed", "gear"))
                    "moving" -> TruckData.put(Source.CanBox, { copy(speedMph = 38.0, gear = "D") }, listOf("speed", "gear"))
                    else -> {}
                }
                delay(1000)
            }
        }
    }
}
