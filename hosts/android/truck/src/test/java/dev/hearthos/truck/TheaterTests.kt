package dev.hearthos.truck

import dev.hearthos.theater.Item
import dev.hearthos.truck.data.DriveGate
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.SafeFile
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.data.TheaterData
import dev.hearthos.truck.data.TheaterStore
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.ui.theater.DrivingSwitch
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** Theater on the truck (docs/mockups/hearth-truck-theater): Pause video while driving, the setting, the sites and titles. */
class TheaterTests {
    private val t0 = 1_000_000_000L
    private fun inp(truck: Double? = null, truckAt: Long = t0, gps: Double? = null, gpsAt: Long = t0, gear: String? = null, gearAt: Long = t0) =
        DriveGate.Input(truck, truckAt, "CAN box", gps, gpsAt, gear, gearAt)
    private fun state(i: DriveGate.Input, now: Long = t0, on: Boolean = true, still: Long? = null) = DriveGate.decide(on, i, now, still).first

    // ---------------------------------------------------------------------------- Pause video while driving

    @Test fun parkedInParkShowsVideo() {
        val s = state(inp(truck = 0.0, gear = "P"))
        assertTrue(s.video); assertEquals(DriveGate.Why.Parked, s.why)
        assertTrue(state(inp(truck = 0.0, gear = "Park")).video)
    }

    @Test fun movingHidesThePicture() {
        val s = state(inp(truck = 38.0, gear = "D"))
        assertFalse(s.video); assertEquals(DriveGate.Why.Moving, s.why)
        assertEquals("Moving · 38 mph · D · from the CAN box", DriveGate.line(s))
        // moving even if the gear says P (a wrong reading never shows video while moving)
        assertFalse(state(inp(truck = 20.0, gear = "P")).video)
    }

    @Test fun stoppedInDriveIsntParked() {
        val s = state(inp(truck = 0.0, gear = "D"))
        assertFalse(s.video); assertEquals(DriveGate.Why.InGear, s.why)
    }

    @Test fun anUnknownSpeedCountsAsMoving() {
        val s = state(inp())
        assertFalse(s.video); assertEquals(DriveGate.Why.NoSpeed, s.why)
        // a gear of P isn't enough without a speed
        assertFalse(state(inp(gear = "P")).video)
    }

    @Test fun anOldSpeedCountsAsUnknown() {
        val old = t0 - DriveGate.FRESH_MS - 1
        assertEquals(DriveGate.Why.NoSpeed, state(inp(truck = 0.0, truckAt = old, gear = "P")).why)
        // a fresh GPS speed is used when the truck's is old
        assertEquals(DriveGate.Why.Parked, state(inp(truck = 50.0, truckAt = old, gps = 0.4, gear = "P")).why)
        // the truck's own speed wins over the GPS when both are fresh
        assertEquals(DriveGate.Why.Moving, state(inp(truck = 12.0, gps = 0.0, gear = "P")).why)
    }

    @Test fun withoutTheGearItWaitsThreeSecondsStill() {
        val i = inp(truck = 0.0, gear = null)
        val (a, since) = DriveGate.decide(true, i, t0, null)
        assertFalse(a.video); assertEquals(DriveGate.Why.Settling, a.why); assertEquals(t0, since)
        val (b, _) = DriveGate.decide(true, i.copy(truckAt = t0 + 2000), t0 + 2000, since)
        assertFalse(b.video)
        val (c, _) = DriveGate.decide(true, i.copy(truckAt = t0 + 3000), t0 + 3000, since)
        assertTrue(c.video)
        // moving again starts the wait over
        val (_, reset) = DriveGate.decide(true, i.copy(truckMph = 5.0, truckAt = t0 + 4000), t0 + 4000, since)
        assertNull(reset)
        // an old gear is a gear not read
        assertEquals(DriveGate.Why.Settling, state(inp(truck = 0.0, gear = "P", gearAt = t0 - DriveGate.GEAR_FRESH_MS - 1)).why)
    }

    @Test fun offPlaysVideoWhileMoving() {
        val s = state(inp(truck = 65.0, gear = "D"), on = false)
        assertTrue(s.video); assertEquals(DriveGate.Why.Off, s.why)
        assertTrue(state(inp(), on = false).video)
    }

    @Test fun readsTheTrucksReadingsAndWhenTheyCame() {
        val r = Readings(speedMph = 0.0, gpsMph = 1.0, gear = "P", from = mapOf("speed" to Source.CanBox), seenAt = mapOf("speed" to t0, "gpsspeed" to t0, "gear" to t0))
        val i = DriveGate.input(r)
        assertEquals(0.0, i.truckMph!!, 0.0); assertEquals(t0, i.truckAt); assertEquals("CAN box", i.truckFrom)
        assertTrue(DriveGate.Gate().now(true, r, t0).video)
        assertFalse(DriveGate.Gate().now(true, r, t0 + 60_000).video)
        // the GPS written as the truck's speed isn't counted twice as the truck's
        assertNull(DriveGate.input(r.copy(from = mapOf("speed" to Source.Gps))).truckMph)
    }

    // ---------------------------------------------------------------------------- the setting

    @Test fun theSettingIsOnWhenItComesAndNeverWrittenByItself() {
        val dir = Files.createTempDirectory("theater").toFile()
        val st = SettingsStore(dir)
        assertTrue(st.value.value.theaterPauseWhileDriving)
        assertFalse(st.value.value.theaterDrivingNoteShown)
        assertFalse(File(dir, "settings.json").exists())
        // a file from before Theater: still on
        assertTrue(TruckSettings.from(JSONObject().put("truck", "x")).theaterPauseWhileDriving)
        // his choice is kept
        assertTrue(st.change { copy(theaterPauseWhileDriving = false, theaterDrivingNoteShown = true) })
        assertFalse(SettingsStore(dir).value.value.theaterPauseWhileDriving)
        // a broken file is never written over, and video stays paused while driving
        File(dir, "settings.json").writeText("{broken"); File(dir, "settings.json.bak").writeText("{broken")
        val b = SettingsStore(dir)
        assertTrue(b.value.value.theaterPauseWhileDriving)
        assertFalse(b.change { copy(theaterAdBlock = false) })
        assertEquals("{broken", File(dir, "settings.json").readText())
    }

    @Test fun turningItOffAsksOnceThenRespectsTheChoice() {
        assertEquals(DrivingSwitch.Step.AskFirst, DrivingSwitch.tap(nowOn = true, noteShown = false))
        assertEquals(DrivingSwitch.Step.TurnOff, DrivingSwitch.tap(nowOn = true, noteShown = true))
        assertEquals(DrivingSwitch.Step.TurnOn, DrivingSwitch.tap(nowOn = false, noteShown = true))
    }

    // ---------------------------------------------------------------------------- sites and titles

    private val sky = Item("Skyward Lanterns", "https://kumo.watch/sky")

    @Test fun addingSitesChecksTheLink() {
        val (d, s) = TheaterData().addSite("kumo.watch", "Anime", 5)
        assertEquals("https://kumo.watch/", s.url); assertEquals("kumo-watch", s.id); assertEquals("Anime", s.shelf); assertEquals("kumo.watch", s.name)
        // the same site again: one site, its shelf changed
        val (d2, _) = d.addSite("https://www.kumo.watch/home", "TV", 6)
        assertEquals(1, d2.sites.size); assertEquals("TV", d2.sites[0].shelf)
        for (bad in listOf("", "not a link", "javascript:alert(1)", "localhost")) {
            try { TheaterData().addSite(bad, "TV", 1); throw AssertionError("$bad was taken") } catch (e: IllegalArgumentException) { assertTrue(e.message!!.contains("web address")) }
        }
        assertEquals("Other", TheaterData().addSite("a.tv", "Cartoons", 1).second.shelf)
    }

    @Test fun continueAndFavorites() {
        var d = TheaterData().addSite("kumo.watch", "Anime", 1).first
        d = d.opened("kumo-watch", sky, 10).opened("kumo-watch", Item("B", "https://kumo.watch/b"), 20)
        assertEquals(listOf("B", "Skyward Lanterns"), d.continueList().map { it.item.title })
        d = d.favorite("kumo-watch", sky, true, 30).outOfContinue("kumo-watch", sky.url)
        assertEquals(listOf("B"), d.continueList().map { it.item.title })
        assertEquals(listOf("Skyward Lanterns"), d.favorites().map { it.item.title })
        // out of both: let go
        d = d.favorite("kumo-watch", sky, false, 40)
        assertNull(d.kept("kumo-watch", sky.url))
        d = d.progress("kumo-watch", "https://kumo.watch/b", 600.0, 1200.0)
        assertEquals(0.5, d.kept("kumo-watch", "https://kumo.watch/b")!!.progress, 0.001)
        // a player that says nothing changes nothing
        assertEquals(d, d.progress("kumo-watch", "https://kumo.watch/b", Double.NaN, 0.0))
        assertTrue(d.clearContinue().continueList().isEmpty())
        // removing a site takes its titles too
        assertTrue(d.removeSite("kumo-watch").titles.isEmpty())
    }

    @Test fun continueKeepsItsNewest() {
        var d = TheaterData()
        for (n in 1..(TheaterData.MAX_CONTINUE + 5)) d = d.opened("s", Item("T$n", "https://s.tv/$n"), n.toLong())
        assertEquals(TheaterData.MAX_CONTINUE, d.continueList().size)
        assertEquals("T${TheaterData.MAX_CONTINUE + 5}", d.continueList().first().item.title)
    }

    @Test fun keptSafelyAndReadBack() {
        val dir = Files.createTempDirectory("theater").toFile()
        val st = TheaterStore(dir)
        assertTrue(st.change { addSite("kumo.watch", "Anime", 1).first.opened("kumo-watch", sky, 2).favorite("kumo-watch", sky, true, 3) })
        val again = TheaterStore(dir)
        assertEquals(st.data.value, again.data.value)
        assertEquals(TheaterData.from(JSONObject(again.data.value.toJson().toString())), again.data.value)
        // a broken file: its sites are left alone and nothing is saved over it
        File(dir, "theater.json").writeText("{nope"); File(dir, "theater.json.bak").writeText("{nope")
        val broken = TheaterStore(dir)
        assertTrue(broken.problem.value != null)
        assertFalse(broken.change { addSite("b.tv", "TV", 1).first })
        assertEquals("{nope", File(dir, "theater.json").readText())
        assertTrue(SafeFile(File(dir, "theater.json")).load() is SafeFile.Loaded.Broken)
    }

    @Test fun ciExamplesAreNeverSaved() {
        val dir = Files.createTempDirectory("theater").toFile()
        val st = TheaterStore(dir)
        st.demo(TheaterData().addSite("kumo.watch", "Anime", 1).first, emptyMap())
        assertTrue(st.change { opened("kumo-watch", sky, 2) })
        assertFalse(File(dir, "theater.json").exists())
    }

    // Dec 12 (test 183, OBD paused): with no speed yet the viewer listens to the CAN box, OBD and GPS first and says so,
    // then says the speed isn't read; a speed that comes in wins at once
    @Test fun noSpeedYetSaysItsCheckingThenWhy() {
        val opened = t0 - 2_000
        val checking = DriveGate.decide(true, inp(), t0 + DriveGate.FRESH_MS + 1, null, openedAt = t0 + DriveGate.FRESH_MS - 1_000).first
        assertFalse(checking.video); assertEquals(DriveGate.Why.Checking, checking.why)
        assertTrue(DriveGate.line(checking).contains("GPS"))
        val late = DriveGate.decide(true, inp(), t0 + DriveGate.FRESH_MS + 1, null, openedAt = opened - DriveGate.CHECK_MS).first
        assertEquals(DriveGate.Why.NoSpeed, late.why)
        val gps = DriveGate.decide(true, inp(gps = 0.0, gear = "P"), t0, null, openedAt = opened).first
        assertTrue(gps.video); assertEquals(DriveGate.Why.Parked, gps.why)
    }

    // Dec 12: Theater's pages loaded super slowly: a hidden catalog read ran beside the watched page; and nothing of the
    // OBD link may steer the app's (so Theater's) network
    @Test fun theaterPagesAreNeverSlowedOrSteered() {
        val main = File("src/main/java")
        val shared = File("../../android-shared/hearth-theater/src/main/java")
        val all = (main.walk() + shared.walk()).filter { it.isFile && it.name.endsWith(".kt") }.toList()
        assertTrue(all.size > 20)
        all.forEach { f ->
            val t = f.readText()
            assertFalse("${f.name} binds the whole app to one network", t.contains("bindProcessToNetwork") || t.contains("setProcessDefaultNetwork"))
        }
        val obd = File(main, "dev/hearthos/truck/data/ObdLink.kt").readText()
        assertTrue("the adapter's private Wi-Fi is used only for the adapter's own socket", obd.contains("net?.socketFactory?.createSocket()"))
        val viewer = File(main, "dev/hearthos/truck/ui/theater/TheaterViewer.kt").readText()
        assertTrue(viewer.contains("TheaterReads.hold(app, true)") && viewer.contains("TheaterReads.hold(it, false)"))
        assertTrue(viewer.contains("TheaterWeb.foreground(w)") && viewer.contains("Opening "))
        val reader = File(shared, "dev/hearthos/theater/CatalogReader.kt").readText()
        assertTrue(reader.contains("TheaterWeb.background(w)"))
        assertTrue("a stopped read's timeout is called off, and one asked for just before never starts", reader.contains("gen++\n        finished = true\n        ui.removeCallbacksAndMessages(TOKEN)") && reader.contains("if (g != gen) return"))
        val run = File(main, "dev/hearthos/truck/ui/theater/TheaterRun.kt").readText()
        assertTrue(run.contains("failedAt[it] ?: 0L") && run.contains("!held"))
    }

    // Dec 12, 3:55 pm (test 184 still slow): the stereo showed the app's one web page process busy for minutes and a
    // Maps window drawing 60 times a second into a gone card; Theater's pages share that process and the screen
    @Test fun nothingElseKeepsDrawingBesideTheater() {
        val html = File("src/main/assets/truck/truck.html").readText()
        // the 3D truck asks for frames only while it owes a draw or a signal blinks; no endless frame loop at rest
        assertFalse(html.contains("if (dirty && paintMat) { dirty = false; draw(); }\n    requestAnimationFrame(tick);"))
        assertTrue(html.contains("else ticking = false;") && html.contains("kick = () => { if (!ticking)"))
        val page = File("src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt").readText()
        assertTrue("the 3D truck's page is let go when its card goes", page.contains("DisposableEffect(view) { onDispose {") && page.contains("view.destroy()"))
        val maps = File("src/main/java/dev/hearthos/truck/maps/LiveMaps.kt").readText()
        assertTrue(maps.contains("if (!gone && System.currentTimeMillis() - lastShow < 1500) return"))
        for (f in listOf("ui/boards/Parts.kt", "ui/boards/StockStereo.kt")) {
            val t = File("src/main/java/dev/hearthos/truck/" + f).readText()
            assertTrue("$f: a gone card surface always takes its window off", t.contains(".hide(gone = true); surface?.release()"))
        }
    }
}
