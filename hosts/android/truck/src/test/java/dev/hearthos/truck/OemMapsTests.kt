package dev.hearthos.truck

import dev.hearthos.truck.data.FACTORY_SCREEN
import dev.hearthos.truck.data.ShizukuBoot
import dev.hearthos.truck.data.pickFactoryScreen
import dev.hearthos.truck.ui.boards.MAP_PAGE
import dev.hearthos.truck.ui.boards.TOP_CARDS
import dev.hearthos.truck.ui.boards.mapsFallback
import dev.hearthos.truck.ui.boards.startPage
import dev.hearthos.truck.ui.pages.SettingsSpot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The owner's Dec 12 asks: the stock Chevy screen before Maps, Maps without Shizuku, Shizuku at power-on, Settings links. */
class OemMapsTests {
    private val main = File("src/main/java/dev/hearthos/truck")
    private fun src(path: String) = File(main, path).readText()
    private fun sources() = main.walkTopDown().filter { it.extension == "kt" }.toList()

    // ---- 1. the Stock stereo card opens the truck's factory screen, right before Maps

    @Test fun stockStereoOpensTheConsoleApp() {
        // the app in front while the owner had his truck's factory Chevy screen open (bridge job oem-front2)
        assertEquals("com.android.atslcarconsole/com.android.atslcarconsole.MainActivity", FACTORY_SCREEN.first())
        assertEquals(FACTORY_SCREEN.first(), pickFactoryScreen { it.startsWith("com.android.atslcarconsole/") })
        assertNull(pickFactoryScreen { false })
        // the card uses it (and falls back to the launcher only without it)
        val stereo = src("data/Stereo.kt")
        assertTrue(stereo.contains("pickFactoryScreen"))
        assertTrue(src("ui/boards/StockStereo.kt").contains("StereoNav.openStock("))
    }

    @Test fun theSliderHasStockStereoRightBeforeMapsAndOpensOnMaps() {
        assertEquals(TOP_CARDS.indexOf("maps") - 1, TOP_CARDS.indexOf("stock"))
        assertEquals(MAP_PAGE, startPage(music = false, stock = false))
        assertEquals(TOP_CARDS.indexOf("stock"), startPage(music = false, stock = true))
        assertEquals(TOP_CARDS.indexOf("music"), startPage(music = true, stock = false))
        // the sliders (Hearth, Drive, Rugged) use the one order
        assertTrue(src("ui/boards/HearthBoard.kt").contains("TOP_CARDS[p]"))
        assertTrue(src("ui/boards/Drive.kt").contains("TOP_CARDS[p]"))
        assertTrue(src("ui/boards/StyleBoards.kt").contains("TOP_CARDS[p]"))
    }

    @Test fun everyLayoutsMapHasStockStereoBeforeIt() {
        // a map without the strip is only in a slider (with its own Stock stereo card first) or Map first (button first)
        val boards = File(main, "ui/boards").listFiles()!!.filter { it.extension == "kt" && it.name != "Parts.kt" }
        val without = boards.sumOf { f -> Regex("MapsCard\\([^\\n]*stock = false").findAll(f.readText()).count() }
        assertEquals("only the sliders (Hearth's, Drive's, Rugged's) and Map first draw the map without the strip", 4, without)
        val mapFirst = src("ui/boards/MoreBoards.kt").let { it.substring(it.indexOf("fun MapFirstBoard"), it.indexOf("fun CockpitBoard")) }
        assertTrue("Map first: Stock stereo is first in its buttons, before Maps ▾", mapFirst.indexOf("StockStereoButton()") in 0 until mapFirst.indexOf("MapButton(\"Maps ▾\")"))
        val parts = src("ui/boards/Parts.kt")
        assertTrue("the strip sits before (left of) the map", parts.indexOf("StockStereoStrip(") < parts.indexOf("MapsCard(app, Modifier.weight(1f)"))
    }

    @Test fun cockpitsMapWordsHaveNothingOverThem() {
        // the Stock stereo button used to sit on the "can't show yet" words (CI pictures, Dec 12)
        val parts = src("ui/boards/Parts.kt")
        assertFalse(parts.contains("if (stock) StockStereoButton("))
        assertTrue("a layout's own buttons go over a live map only", parts.contains("if (fallback == null) extra()"))
        assertTrue("small cards get the short words", parts.contains("val small = maxHeight < 380.dp"))
    }

    // ---- 2. Maps without Shizuku, and Shizuku noticed the moment it starts

    @Test fun mapsWithoutShizukuSaysWhyAndHasButtons() {
        val f = mapsFallback("Google Maps", true, "Live Maps needs Shizuku running on the stereo.", "Shizuku isn't running")!!
        assertTrue(f.title.contains("needs Shizuku to sit inside Hearth Truck"))
        assertTrue(f.body.contains("by itself as soon as Shizuku starts"))
        assertEquals("Start Shizuku", f.shizukuButton)
        assertEquals("Allow Shizuku", mapsFallback("Waze", true, "Shizuku is running but hasn't allowed Hearth Truck yet.", "Shizuku is running; Hearth Truck isn't allowed yet")!!.shizukuButton)
        assertNull(mapsFallback("Google Maps", true, null, "Ready"))
        assertNotNull(mapsFallback("Waze", false, null, "Ready"))
        assertTrue("Open full screen is on the card", src("ui/boards/Parts.kt").contains("\"Open \$mapsName full screen\""))
    }

    @Test fun shizukuStartingLaterFillsThingsInWithoutARestart() {
        val app = src("TruckApp.kt")
        assertTrue(app.contains("ShizukuWatch.start()"))
        assertFalse("nothing gives up waiting for Shizuku after a few minutes", Regex("repeat\\(20\\) \\{\\s*if \\(dev.hearthos.truck.data.StereoKeys.shizuku\\(\\)\\)").containsMatchIn(app))
        assertTrue(app.contains("ShizukuWatch.whenReady()"))
        val watch = src("bridge/ShizukuWatch.kt")
        assertTrue(watch.contains("addBinderReceivedListenerSticky") && watch.contains("addBinderDeadListener"))
        assertTrue("the map tries again once Shizuku is up", src("ui/boards/Parts.kt").contains("LaunchedEffect(shizuku)"))
    }

    // ---- 3. Shizuku at power-on, only with his tap

    @Test fun shizukuAtStartOnlyWithHisTap() {
        val none = ShizukuBoot.Now(installed = false, mayWriteSecure = false, wirelessOn = false)
        assertTrue(ShizukuBoot.plan(none, "Shizuku isn't installed", false) is ShizukuBoot.Plan.GetShizuku)
        val notYet = ShizukuBoot.Now(true, false, false)
        assertTrue(ShizukuBoot.plan(notYet, "Ready", false) is ShizukuBoot.Plan.Allow)
        val start = ShizukuBoot.plan(notYet, "Shizuku isn't running", false)
        assertTrue(start is ShizukuBoot.Plan.StartFirst && !start.enabled && start.words.isNotBlank())
        val allowed = ShizukuBoot.plan(ShizukuBoot.Now(true, true, false), "Shizuku isn't running", true)
        assertTrue(allowed is ShizukuBoot.Plan.Allowed && allowed.button == null && allowed.words.startsWith("On:"))
        assertTrue(ShizukuBoot.plan(ShizukuBoot.Now(true, true, true), "Ready", false).words.startsWith("Off:"))
        // the grant is only ever in ShizukuBoot.allow, and only Settings' button calls that; the switch starts off
        val callers = sources().filter { it.readText().contains("ShizukuBoot.allow(") }.map { it.name }.toSet()
        assertEquals(setOf("Settings.kt"), callers)
        assertFalse(dev.hearthos.truck.data.TruckSettings().wirelessDebugAtStart)
        // Dec 19: started from ShizukuStart's tries at start (the Wi-Fi fallback), which TruckApp runs
        assertTrue(src("data/ShizukuStart.kt").contains("ShizukuBoot.atStart(") && src("TruckApp.kt").contains("ShizukuStart.atBoot("))
    }

    // ---- 4. links open Settings at their row (the owner, Dec 12, 5:39 am)

    @Test fun everySettingsLinkHasItsRow() {
        val settings = src("ui/pages/Settings.kt") + src("ui/pages/HearthSettings.kt")
        val used = mutableSetOf<String>()
        for (f in sources()) {
            val t = f.readText()
            Regex("openSettings\\([^,]+,\\s*\"([a-z-]+)\"\\)").findAll(t).forEach { used += it.groupValues[1] }
        }
        assertTrue("links found", used.size >= 8)
        for (k in used) assertTrue("$k is a known row", k in SettingsSpot.KEYS)
        for (k in SettingsSpot.KEYS) assertTrue("$k is on a row of Settings", settings.contains("spot = \"$k\"") || settings.contains(".spot(\"$k\")"))
        assertTrue("Set the tank size opens at the tank", src("MainActivity.kt").contains("openSettings({ p -> page = p }, \"tank\")"))
    }

    @Test fun nothingOpensSettingsAtTheTopForOneThing() {
        // plain go(Page.Settings) only where Settings itself is meant (All settings ›, Settings, Back to Settings)
        for (f in sources().filter { it.name != "SettingsLink.kt" }) { // the helper itself
            f.readLines().forEachIndexed { i, line ->
                if (line.contains("go(Page.Settings)") || line.contains("page = Page.Settings")) {
                    assertTrue("${f.name}:${i + 1} opens Settings at the top: use openSettings(go, key)\n$line",
                        line.contains("\"All settings") || line.contains("Pill(\"Settings\")") || line.contains("\"Back to Settings\""))
                }
            }
        }
    }
}
