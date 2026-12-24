package dev.hearthos.truck

import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.QApp
import dev.hearthos.truck.data.QRoute
import dev.hearthos.truck.data.QuickMemory
import dev.hearthos.truck.data.QuickOpts
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.flipTarget
import dev.hearthos.truck.data.neighbors
import dev.hearthos.truck.data.opensFullOnly
import dev.hearthos.truck.data.quickRoute
import dev.hearthos.truck.data.wedgeAt
import dev.hearthos.truck.data.frontOf
import dev.hearthos.truck.ui.boards.TOP_CARDS
import dev.hearthos.truck.ui.boards.cardStart
import dev.hearthos.truck.ui.pages.QUICK_CHOICES
import dev.hearthos.truck.ui.pages.quickChange
import dev.hearthos.truck.ui.pages.quickOn
import dev.hearthos.truck.ui.pages.quickWords
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * Switching between Stereo, Maps and Music (docs/mockups/checklists/hearth-truck-quick-switch.md; the owner, Dec 12:
 * "A, B, and C i like make a switch for them in setting"): the three switches are remembered and never change by
 * themselves, each way goes where the boards say, Swap flips back to the last one (also after a restart), and without
 * Shizuku Stereo and Maps open full screen while Music stays in the card.
 */
class QuickSwitchTests {
    private val main = File("src/main/java/dev/hearthos/truck")
    private fun src(p: String) = File(main, p).readText()
    private fun body(s: String, f: String): String { val i = s.indexOf("fun $f("); return s.substring(i, s.indexOf("\n}\n", i)) }

    // ---- the settings

    @Test fun theThreeSwitchesComeAsTheBoardSaysAndAreRemembered() {
        val d = TruckSettings()
        assertTrue("A on when it comes", d.quickBar)
        assertFalse("B off", d.quickPages)
        assertFalse("C off", d.quickSwap)
        val dir = Files.createTempDirectory("quick").toFile()
        val a = SettingsStore(dir)
        assertTrue(a.change { copy(quickBar = false, quickPages = true, quickSwap = true) })
        val b = SettingsStore(dir).value.value // a restart
        assertEquals(QuickOpts(bar = false, pages = true, swap = true), QuickOpts.of(b))
        // they can all be on together
        assertTrue(a.change { copy(quickBar = true) })
        assertEquals(QuickOpts(true, true, true), QuickOpts.of(SettingsStore(dir).value.value))
    }

    @Test fun theSwitchesNeverChangeByThemselves() {
        // an older settings file (no quick keys) gets the defaults; a file that says off stays off
        val old = org.json.JSONObject().put("layout", "drive")
        assertEquals(QuickOpts(), QuickOpts.of(TruckSettings.from(old)))
        val off = org.json.JSONObject().put("quickBar", false)
        assertFalse(TruckSettings.from(off).quickBar)
        // only Settings › Look changes them: nothing else in the app writes them
        val writers = main.walkTopDown().filter { it.isFile && it.extension == "kt" }
            .filter { f -> Regex("""copy\([^)]*quick(Bar|Pages|Swap)\s*=""").containsMatchIn(f.readText()) }.map { it.name }.toSet()
        assertEquals(setOf("QuickSwitchSettings.kt"), writers)
        // a broken settings file isn't saved over (SettingsStore's own rule), so the switches can't be reset by it
        val dir = Files.createTempDirectory("quickbroken").toFile()
        File(dir, "settings.json").writeText("{ not json")
        val st = SettingsStore(dir)
        assertFalse(st.change { copy(quickSwap = true) })
        assertEquals("{ not json", File(dir, "settings.json").readText())
    }

    @Test fun settingsLookHasTheSectionWithThreeSwitchesAndPictures() {
        assertEquals(listOf("A", "B", "C"), QUICK_CHOICES.map { it.letter })
        val sec = src("ui/pages/QuickSwitchSettings.kt")
        assertTrue(sec.contains("Switch between Stereo, Maps and Music"))
        assertTrue("each has its picture", sec.contains("QuickPreview(c.letter, l)"))
        for (k in listOf("quickBar = v", "quickPages = v", "quickSwap = v")) assertTrue(k, sec.contains(k))
        assertTrue(src("ui/pages/StylePage.kt").contains("QuickSwitchSection(s)"))
        assertTrue("Settings names them too", src("ui/pages/Settings.kt").contains("Switch between Stereo, Maps and Music"))
        assertEquals("A on · B off · C on", quickWords(TruckSettings(quickSwap = true)))
        // CI's pictures can show them without saving anything
        assertEquals(QuickOpts(true, false, true), QuickOpts.parse("a,c"))
        assertEquals(QuickOpts(true, true, true), QuickOpts.parse("a,b,c"))
    }

    @Test fun slimBarKeepsSwapWhileDriving() {
        // CI's picture (Dec 17): the Slim bar folds to a strip while moving and Swap was only on the unfolded bar
        val slim = body(src("ui/bar/Bars.kt"), "SlimBar")
        val strip = slim.substring(slim.indexOf("if (!big) Row("), slim.indexOf("} else Column("))
        assertTrue(strip.contains("if (ctl.quick.swap) SwapKey(ctl,"))
    }

    @Test fun otherAppsAndOurBarHasItsOwnSwitchForEach() {
        // the owner: a switch for each in Settings › Look and in Other apps and our bar; both write the same saved setting
        val set = src("ui/pages/Settings.kt")
        assertTrue(set.contains("QUICK_CHOICES.forEach { c ->") && set.contains("Toggle(quickOn(s, c.letter)) { v -> set(quickChange(c.letter, v)) }"))
        assertTrue("Settings can open right at them", "quick-switch" in dev.hearthos.truck.ui.pages.SettingsSpot.KEYS)
        assertTrue("each row can be found and linked to", set.contains("spot = \"quick-switch-${'$'}{c.letter.lowercase()}\""))
        val base = TruckSettings()
        for (l in listOf("A", "B", "C")) {
            val on = quickChange(l, true)(base); val off = quickChange(l, false)(on)
            assertTrue(l, quickOn(on, l)); assertFalse(l, quickOn(off, l))
            // flipping one never touches the others
            for (o in listOf("A", "B", "C").filter { it != l }) assertEquals("$l moved $o", quickOn(base, o), quickOn(on, o))
        }
        // saved the safe way and read back after a restart
        val dir = Files.createTempDirectory("quickrow").toFile()
        assertTrue(SettingsStore(dir).change(quickChange("B", true)))
        val back = SettingsStore(dir).value.value
        assertTrue(back.quickPages); assertTrue(back.quickBar); assertFalse(back.quickSwap)
    }

    // ---- where a pick goes

    @Test fun aPickGoesIntoTheCardOnHomeAndFullScreenOverAnApp() {
        // in Hearth Truck with the card (Drive, Rugged), Shizuku running: all three in the card
        for (a in QApp.entries) assertEquals(QRoute.Card, quickRoute(a, inHearthTruck = true, hasCard = true, shizuku = true))
        // over another app: always full screen
        for (a in QApp.entries) assertEquals(QRoute.FullScreen, quickRoute(a, inHearthTruck = false, hasCard = true, shizuku = true))
        // a layout with no card: full screen
        for (a in QApp.entries) assertEquals(QRoute.FullScreen, quickRoute(a, inHearthTruck = true, hasCard = false, shizuku = true))
        // the card's pages are the switch's three, in order (Stock stereo right before Maps)
        assertEquals(TOP_CARDS, QApp.entries.map { it.card })
    }

    @Test fun withoutShizukuStereoAndMapsOpenFullScreenAndMusicStaysInTheCard() {
        assertEquals(QRoute.FullScreen, quickRoute(QApp.Stereo, true, true, shizuku = false))
        assertEquals(QRoute.FullScreen, quickRoute(QApp.Maps, true, true, shizuku = false))
        assertEquals(QRoute.Card, quickRoute(QApp.Music, true, true, shizuku = false))
        // the small "opens full screen" mark on exactly those two
        assertTrue(opensFullOnly(QApp.Stereo, false)); assertTrue(opensFullOnly(QApp.Maps, false)); assertFalse(opensFullOnly(QApp.Music, false))
        assertFalse(QApp.entries.any { opensFullOnly(it, true) })
        // and plain words with a Start Shizuku button in Settings › Look, the cards' own Start Shizuku too
        val sec = src("ui/pages/QuickSwitchSettings.kt")
        assertTrue(sec.contains("Shizuku isn't running") && sec.contains("ChipButton(\"Start Shizuku\""))
        assertTrue(src("ui/boards/Parts.kt").contains("\"Start Shizuku\""))
        // a pick that goes full screen still turns the card, so coming back shows the same one
        val go = src("ui/bar/QuickGo.kt")
        assertTrue(go.substring(go.indexOf("QRoute.FullScreen ->")).contains("if (hasCard) QuickSwitch.askCard(a)"))
    }

    // ---- C: Swap

    @Test fun swapFlipsBackToTheLastOne() {
        // like a channel flip: Maps and Stereo back and forth
        assertEquals(QApp.Stereo, flipTarget(QApp.Maps, QApp.Stereo))
        assertEquals(QApp.Maps, flipTarget(QApp.Stereo, QApp.Maps))
        // nothing before yet: Maps, or Stereo when Maps is showing
        assertEquals(QApp.Maps, flipTarget(null, null))
        assertEquals(QApp.Stereo, flipTarget(QApp.Maps, null))
        assertEquals(QApp.Maps, flipTarget(QApp.Music, null))
    }

    @Test fun theLastOneIsRememberedAcrossARestart() {
        val dir = Files.createTempDirectory("quickmem").toFile()
        val m = QuickMemory(dir)
        m.shown(QApp.Maps); m.shown(QApp.Stereo)
        assertEquals(QApp.Maps, m.flip())
        m.shown(QApp.Maps)
        assertEquals(QApp.Stereo, m.flip())
        m.shown(QApp.Maps) // the same one again changes nothing
        assertEquals(QApp.Stereo, m.last.value)
        val again = QuickMemory(dir) // a restart
        assertEquals(QApp.Maps, again.current.value)
        assertEquals(QApp.Stereo, again.last.value)
        assertEquals(QApp.Stereo, again.flip())
        // kept the safe way, beside settings and never in them
        assertTrue(File(dir, "quick-switch.json").exists())
        assertFalse(File(dir, "settings.json").exists())
    }

    @Test fun holdingSwapBringsUpThreeWedges() {
        val inner = 120f; val outer = 420f
        assertEquals(QApp.Stereo, wedgeAt(-200f, -120f, inner, outer)) // up and left
        assertEquals(QApp.Maps, wedgeAt(0f, -250f, inner, outer)) // straight up
        assertEquals(QApp.Music, wedgeAt(200f, -120f, inner, outer)) // up and right
        assertNull("on the hub", wedgeAt(10f, -10f, inner, outer))
        assertNull("far off", wedgeAt(0f, -900f, inner, outer))
        assertNull("below the hub", wedgeAt(0f, 250f, inner, outer))
        // the key says where a tap goes, and holding it opens the wedges in Hearth Truck and over other apps
        val parts = src("ui/bar/QuickParts.kt")
        assertTrue(parts.contains("Text(\"Swap to\"") && parts.contains("ctl.swapHold()") && parts.contains("ctl.swap()"))
        assertTrue(src("ui/bar/OverlayBar.kt").contains("swapHold = { QuickOverlay.showWedges(app) }"))
        assertTrue(src("ui/bar/Bar.kt").contains("WedgesLayer(ctl)"))
        // without Shizuku the wedges say so
        assertTrue(parts.contains("\"opens full screen\""))
    }

    // ---- A and C on every bar

    @Test fun everyBarHasTheSwitchAndTheSwapKey() {
        val bar = src("ui/bar/Bar.kt"); val bars = src("ui/bar/Bars.kt"); val nb = src("ui/bar/NewBars.kt")
        val hb = src("ui/bar/HearthBar.kt")
        val funs = mapOf(
            BarStyle.Hearth to hb,
            BarStyle.One to body(bar, "OneBar"), BarStyle.Curved to body(bars, "CurvedBar"), BarStyle.Side to body(bars, "SideBar"),
            BarStyle.Knobs to body(bars, "KnobsBar"), BarStyle.Pill to body(bars, "PillBar"), BarStyle.Slim to body(bars, "SlimBar"),
            BarStyle.Keys to body(nb, "KeysBar") + body(nb, "QuickHardKeys"), BarStyle.Tabs to body(nb, "TabsBar"), BarStyle.Corners to body(nb, "CornersBar"),
            BarStyle.Dock to body(nb, "DockBar"), BarStyle.Glass to body(nb, "GlassBar"), BarStyle.Hvac to body(nb, "HvacBar"),
        )
        assertEquals(BarStyle.entries.toSet(), funs.keys)
        for ((b, f) in funs) {
            assertTrue("${b.name} has C's Swap key", f.contains("SwapKey(ctl") || f.contains("swapGesture(ctl"))
            val a = f.contains("ctl.pick(") || f.contains("quickTap(ctl") || f.contains("RaisedSwitch(ctl")
            val raised = b in listOf(BarStyle.One, BarStyle.Knobs, BarStyle.Slim, BarStyle.Hearth)
            assertTrue("${b.name} has A's switch", a || raised)
        }
        // the One bar, Knobs and Slim carry the raised tab, on pages and over other apps
        for (b in listOf("OneBar(ctl)", "KnobsBar(ctl)", "SlimBar(ctl)", "HearthBar(ctl)")) {
            assertTrue(b, Regex("WithRaisedSwitch\\(ctl[^)]*\\) \\{ [^\\n]*" + Regex.escape(b)).containsMatchIn(bar.substring(bar.indexOf("fun BarFrame("))))
        }
        // Stock moves into the switch (the boards): the One bar's Stock key only without A
        assertTrue(body(bar, "OneBar").contains("else if (!ctl.quick.bar) BarKey(\"radio\", \"Stock\""))
        // the side bar's three tall keys at the top of the rail, Swap the top key
        val side = body(bars, "SideBar")
        assertTrue(side.indexOf("SwapKey(ctl") < side.indexOf("QApp.entries.forEach") && side.indexOf("QApp.entries.forEach") < side.indexOf("b(\"home\""))
        // Hard keys: the first three keys with a light under the one showing
        assertTrue("as before while A and C are off", body(nb, "KeysBar").contains("if (!ctl.quick.bar && !ctl.quick.swap) {"))
        val keys = body(nb, "QuickHardKeys")
        assertTrue(keys.contains("val navSide = if (sw) 1 else 0") && keys.contains(".offset((x(appSide, i) + w(appSide) / 2 - 22).dp, 118.dp)"))
        // the Glass bar: the switch beside what's playing
        val glass = body(nb, "GlassBar")
        assertTrue(glass.indexOf("ctl.pick(a)") < glass.indexOf("// what's playing, in the bar"))
    }

    @Test fun theSwitchLightsTheOneShowing() {
        val act = src("MainActivity.kt")
        assertTrue("on the main screen the card's page is lit", act.contains("val qShowing = if (page == Page.Main && qHasCard) qCard else null"))
        assertTrue(act.contains("Layout.Drive || layout == dev.hearthos.truck.data.Layout.Rugged"))
        val ov = src("ui/bar/OverlayBar.kt")
        assertTrue("over another app the one in front is lit", ov.contains("showing = qFront"))
        // which one is in front, by its package
        assertEquals(QApp.Maps, frontOf("com.google.android.apps.maps", "com.google.android.apps.maps", null))
        assertEquals(QApp.Stereo, frontOf("com.android.atslcarconsole", "com.google.android.apps.maps", null))
        assertEquals(QApp.Music, frontOf("com.spotify.music", "com.google.android.apps.maps", "com.spotify.music"))
        assertNull(frontOf("com.android.settings", "com.google.android.apps.maps", "com.spotify.music"))
    }

    // ---- B

    @Test fun bigPagesPeekTabAndExpand() {
        assertEquals(null to QApp.Maps, neighbors(QApp.Stereo))
        assertEquals(QApp.Stereo to QApp.Music, neighbors(QApp.Maps))
        assertEquals(QApp.Maps to null, neighbors(QApp.Music))
        assertEquals(null to null, neighbors(null))
        val drive = src("ui/boards/Drive.kt")
        assertTrue("peeks inside the card", drive.contains("if (pages) CardPeeks(pager)"))
        assertTrue("named tabs in place of the dots", drive.contains("if (pages) NamedTabs(pager, emptySet(), dots)\n    else Dots("))
        assertTrue("the map's middle still pans: the pager only swipes on Music", drive.contains("userScrollEnabled = TOP_CARDS[pager.currentPage] == \"music\""))
        assertTrue("Expand: full pages with the gauge strip", drive.contains("if (qb && expanded) Box(") && drive.contains("GaugeStrip(b,"))
        // Expand and back keep the page; a pick waiting for the card is where it opens
        assertEquals(2, cardStart(QApp.Music, QApp.Maps, 1))
        assertEquals(0, cardStart(null, QApp.Stereo, 1))
        assertEquals(1, cardStart(null, null, 1))
        // over a full-screen app: pull tabs on the edges naming the one before and after
        val ov = src("ui/bar/OverlayBar.kt")
        assertTrue(ov.contains("if (opts.pages && to != null)") && ov.contains("PullTab(to, right)"))
    }

    @Test fun noDeadControlsAndPreviewsDontMoveTheRealCard() {
        // the small pictures in Settings › Look draw the card too: they never tell or take picks
        assertTrue(src("ui/boards/Drive.kt").contains("if (!dev.hearthos.truck.ui.bar.LocalPreview.current) QuickCardSync(app, pager)"))
        assertTrue(src("ui/bar/Bar.kt").contains("if (ctl.quick.swap && !LocalPreview.current) WedgesLayer(ctl)"))
        // the steering wheel stays an idea (nothing listens to the wheel yet; the stereo isn't touched)
        assertFalse(src("data/QuickSwitch.kt").contains("CanBox"))
    }
}
