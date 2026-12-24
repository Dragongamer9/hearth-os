package dev.hearthos.truck

import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.HearthLook
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.LOOK_LAYOUTS
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.backToBefore
import dev.hearthos.truck.data.followed
import dev.hearthos.truck.data.movedToHearth
import dev.hearthos.truck.ui.HEARTH_ICONS
import dev.hearthos.truck.ui.ICONS
import dev.hearthos.truck.ui.LOOKS
import dev.hearthos.truck.ui.bar.HearthPlace
import dev.hearthos.truck.ui.boards.HearthGauge
import dev.hearthos.truck.ui.boards.recordingsWords
import dev.hearthos.truck.ui.boards.storeWords
import dev.hearthos.truck.ui.styleLook
import dev.hearthos.truck.update.UpdateState
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Hearth Truck in Hearth's own look (docs/mockups/hearth-match; the owner, Dec 24: "Build both, start on Arcade", "Keep them, restyled to match"). */
class HearthLookTests {
    private val main = File("src/main/java/dev/hearthos/truck")
    private fun src(p: String) = File(main, p).readText()

    @Test fun everyLayoutIsDrawnInTheLookPicked() {
        for (lay in Layout.entries) {
            assertEquals(lay.name, "arcade", styleLook("", lay, "arcade").id)
            assertEquals(lay.name, "hearthglass", styleLook("", lay, "glass").id)
            assertEquals(lay.name, "hearthsolid", styleLook("", lay, "solid").id)
            assertEquals("${lay.name}: its own colors are still there", lay.palette, styleLook("", lay, "own").id)
        }
        // his own colors and presets still win over the look
        assertEquals("rail", styleLook("preset:rail", Layout.Drive, "arcade").id)
        assertEquals(LOOKS.size, LOOKS.map { it.id }.toSet().size)
        assertEquals(HearthLook.Arcade, HearthLook.of("nonsense"))
        assertEquals("arcade", TruckSettings().hearthLook)
        assertEquals("Hearth's own home is first in the picker", Layout.Hearth, LOOK_LAYOUTS.first())
    }

    /** Red flag 9: what he had is kept, it happens once, and one tap brings it all back. */
    @Test fun theNewLookComesUpOnceAndTheOldOneComesBack() {
        val had = TruckSettings.from(JSONObject("""{"setupDone":true,"layout":"rugged","bar":"pill","colors":"preset:rail","speakWarnings":false}"""))
        val now = had.movedToHearth()!!
        assertEquals(listOf("hearth", "auto", "", "arcade"), listOf(now.layout, now.bar, now.colors, now.hearthLook))
        assertFalse("nothing else changed", now.speakWarnings)
        assertNull("only once", now.movedToHearth())
        val back = now.backToBefore()
        assertEquals(listOf("rugged", "pill", "preset:rail", "own"), listOf(back.layout, back.bar, back.colors, back.hearthLook))
        assertNull("and never again by itself", back.movedToHearth())
        assertEquals("a second tap changes nothing", back, back.backToBefore())
        // he never picked a layout: Drive was his, not the new default
        val plain = TruckSettings.from(JSONObject("""{"setupDone":true}"""))
        assertEquals("drive", plain.layout)
        assertEquals("drive", plain.movedToHearth()!!.backToBefore().layout)
        // kept through a restart
        val d = File.createTempFile("truck", "").let { it.delete(); it.mkdirs(); it }
        assertTrue(SettingsStore(d).change { now })
        assertEquals(now, SettingsStore(d).value.value)
        val app = src("TruckApp.kt")
        assertTrue("a settings file that couldn't be read is left alone", app.contains("justMoved = settings.problem == null && settings.change { moved } && had"))
        assertTrue("the way back is offered right there", src("MainActivity.kt").contains("\"Go back to how it was\", stay = true"))
    }

    @Test fun theBarHasEveryPlaceAndTheClimate() {
        assertEquals(listOf("Home", "Back", "Apps", "Search", "Quick"), HearthPlace.entries.map { it.label })
        val f = src("ui/bar/HearthBar.kt")
        for (k in listOf("ctl.home", "ctl.back", "ctl.apps", "ctl.search", "ctl.openQuick", "ctl.stock", "ctl.recents", "ctl.defrost()", "ctl.nextAir()", "ClimateKey.FanDown", "ClimateKey.FanUp", "ClimateKey.Ac", "ClimateKey.DriverDown", "ClimateKey.DriverUp", "ClimateKey.PassengerDown", "ClimateKey.PassengerUp", "ctl.openClimate", "clock(nowMillis())"))
            assertTrue(k, f.contains(k))
        // over other apps they open Hearth Truck's pages, never nothing
        val over = src("ui/bar/OverlayBar.kt")
        assertTrue(over.contains("openQuick = { open(app, \"Quick\") }") && over.contains("QuickSearch.ask.value = true; open(app, \"Quick\")"))
        assertEquals(286, BarStyle.Hearth.height)
    }

    @Test fun theHomeShowsWhatsReal() {
        assertNull("not read: no bar, never a guess", HearthGauge.hot(null))
        assertEquals(0.62f, HearthGauge.fuel(62.0)!!, 0.001f)
        assertEquals(1f, HearthGauge.oil(200.0)!!, 0f)
        val now = 1_000_000_000_000L; val day = 86_400_000L
        assertEquals("None yet", recordingsWords(emptyList(), now))
        assertEquals("2 this week", recordingsWords(listOf(now - day, now - 2 * day, now - 30 * day), now))
        assertEquals("1 kept", recordingsWords(listOf(now - 30 * day), now))
        assertEquals("Check for updates", storeWords(UpdateState.Idle))
        assertEquals("Up to date", storeWords(UpdateState.UpToDate("1.18.3")))
    }

    @Test fun everyIconUsedIsDrawn() {
        val used = Regex("\"(h-[a-z0-9]+)\"")
        for (f in main.walkTopDown().filter { it.extension == "kt" && it.name != "HearthIcons.kt" })
            for (m in used.findAll(f.readText())) assertNotNull("${f.name}: ${m.groupValues[1]}", ICONS[m.groupValues[1]])
        for ((n, p) in HEARTH_ICONS) assertTrue(n, p.isNotEmpty() && p.all { it.removePrefix("!").startsWith("M") })
    }

    // ---- search, quick settings and Settings

    @Test fun everySettingIsFoundByItsNameAndInASection() {
        val keys = dev.hearthos.truck.ui.pages.SettingsSpot.KEYS
        val listed = dev.hearthos.truck.ui.pages.SETTINGS.map { it.key }
        assertEquals("each once", listed.size, listed.toSet().size)
        assertEquals("every row a link opens is in search, and the other way round", keys, listed.toSet())
        // the row really is in that section's code
        val old = src("ui/pages/Settings.kt"); val new = src("ui/pages/HearthSettings.kt")
        for (f in dev.hearthos.truck.ui.pages.SETTINGS) {
            val at = listOf("spot = \"${f.key}\"", ".spot(\"${f.key}\")").map { old.indexOf(it) }.filter { it >= 0 }.minOrNull()
            if (at != null && !new.contains("spot = \"${f.key}\"")) {
                val sec = Regex("if \\(sec == Sec\\.(\\w+)\\)").findAll(old.substring(0, at)).last().groupValues[1]
                assertEquals(f.key, f.sec.name, sec)
            }
        }
        // the PC's names, in the PC's order (red flag 24: Hearth's own come under Hearth)
        assertEquals(listOf("System", "Bluetooth & devices", "Network & internet", "Personalization", "Apps", "Accounts", "Time & language", "Accessibility", "Privacy & security", "Updates"),
            dev.hearthos.truck.ui.pages.Sec.entries.filter { !it.hearth }.map { it.label })
        assertEquals("Personalization", dev.hearthos.truck.ui.pages.sectionOf("look")!!.label)
    }

    @Test fun searchPutsTheBestFirst() {
        val names = listOf("Google Maps", "Maps", "Spotify", "My maps")
        assertEquals(listOf("Maps", "Google Maps", "My maps"), dev.hearthos.truck.ui.pages.rank(names, "ma", { it }))
        assertEquals(emptyList<String>(), dev.hearthos.truck.ui.pages.rank(names, "  ", { it }))
        assertTrue(dev.hearthos.truck.ui.pages.rank(dev.hearthos.truck.ui.pages.SETTINGS, "arcade", { it.name }, { it.words }).first().key == "look")
    }

    @Test fun clearedNotificationsComeBackOnlyWhenTheyChange() {
        fun n(stamp: String) = dev.hearthos.truck.data.Notice("tire", "h-tire", "Tire", "", "Show", {}, stamp = stamp)
        assertEquals(1, dev.hearthos.truck.data.HiddenNotices.showing(listOf(n("58")), emptyMap()).size)
        assertEquals(0, dev.hearthos.truck.data.HiddenNotices.showing(listOf(n("58")), mapOf("tire" to "58")).size)
        assertEquals(1, dev.hearthos.truck.data.HiddenNotices.showing(listOf(n("50")), mapOf("tire" to "58")).size)
        val a = dev.hearthos.truck.data.AppNotices
        assertTrue(a.worthShowing(false, "Mom", 0, null, false))
        assertFalse("ours", a.worthShowing(true, "Hearth", 0, null, false))
        assertFalse("a service", a.worthShowing(false, "Running", 0, "service", false))
        assertFalse("no words", a.worthShowing(false, "", 0, null, false))
    }

    // ---- Follow my PC

    @Test fun thePcsLookComesOverWithoutTouchingHisOwn() {
        val pc = dev.hearthos.truck.data.PcLook.parse("chris-hearth", JSONObject("""{"look":"arcade","mode":"dark","accent":"#23d3ee","wallpaper":"/home/chris/a.jpg"}"""))
        assertEquals("arcade", pc.look); assertEquals(0xFF23D3EE.toInt(), pc.accent); assertEquals("/home/chris/a.jpg", pc.wallpaper)
        val mine = TruckSettings(hearthLook = "glass", colors = "preset:rail")
        assertEquals("not read yet: his own", mine, mine.followed(null))
        assertEquals("Follow off: his own", mine.copy(followPc = false), mine.copy(followPc = false).followed(pc))
        val f = mine.followed(pc)
        assertEquals(listOf("arcade", "accent:#23d3ee", "dark"), listOf(f.hearthLook, f.colors.lowercase(), f.background))
        // a look the truck doesn't have: his own stays, the colors still come; an animated wallpaper isn't a picture
        val other = dev.hearthos.truck.data.PcLook.parse("p", JSONObject("""{"look":"steam","mode":"light","wallpaper":"anim:lava"}"""))
        assertNull(other.look); assertFalse(other.dark); assertEquals("", other.wallpaper); assertNull(other.accent)
        assertEquals(pc, dev.hearthos.truck.data.PcLook.from(pc.toJson()))
    }

    @Test fun thePcsPrinterIsReadAsItSaysIt() {
        val p = dev.hearthos.truck.data.PcPrinter.parse("Adventurer 5M", JSONObject("""{"ok":true,"state":"printing","progress":62.0,"left":2280,"file":"Lantern.gcode"}"""))!!
        assertEquals("Lantern, 62 % printed", p.title); assertEquals("38 min left on the Adventurer 5M", p.about); assertTrue(p.printing)
        assertFalse(dev.hearthos.truck.data.PcPrinter.parse("x", JSONObject("""{"ok":true,"state":"idle","progress":null,"left":null}"""))!!.printing)
        assertNull(dev.hearthos.truck.data.PcPrinter.parse("x", JSONObject("""{"ok":false}""")))
        // hearth_printers' percent is already a percent: 1 % is 1, not 100
        assertEquals(1, dev.hearthos.truck.data.PcPrinter.parse("x", JSONObject("""{"ok":true,"state":"printing","progress":1.0}"""))!!.percent)
    }

    @Test fun quietStillSaysTheSeriousOnes() {
        assertTrue(src("TruckApp.kt").contains("it.key !in spoken && (!s.quiet || it.serious)"))
        assertFalse(TruckSettings().quiet)
        assertEquals(16, dev.hearthos.truck.data.Brightness.clamp(16)); assertEquals(8, dev.hearthos.truck.data.Brightness.clamp(0))
    }

    /** The picker draws 30 whole screens in small: all at once held the app up until Android closed it (Dec 24). */
    @Test fun pickerPicturesComeOneByOne() {
        val page = java.io.File("src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt").readText().substringAfter("fun StylePage(").substringBefore("fun ColorsEditor(")
        val grid = page.substringBefore("big?.let")
        val lines = grid.lines().filter { Regex("\\bMini(Bar)?\\(").containsMatchIn(it) }
        assertEquals(3, lines.size)
        lines.forEach { assertTrue("drawn in its turn: $it", it.contains("later(")) }
        assertTrue("rests between two of them", grid.contains("delay(MINI_REST_MS)"))
    }
}
