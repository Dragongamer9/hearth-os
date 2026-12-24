package dev.hearthos.truck

import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.HearthLook
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.LOOK_LAYOUTS
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.backToBefore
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
}
