package dev.hearthos.truck

import dev.hearthos.truck.data.FillUp
import dev.hearthos.truck.data.FillUpDetector
import dev.hearthos.truck.data.FuelLevel
import dev.hearthos.truck.data.FuelMemory
import dev.hearthos.truck.data.Fueling
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.Logbook
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.fuelButtonWords
import dev.hearthos.truck.data.fuelGallons
import dev.hearthos.truck.data.tankSet
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** The main screen's Fueling up button (the owner, Dec 11: "a button on main screen that I can click that tells it I'm fueling up"). */
class FuelingTest {
    private fun dir(): File = Files.createTempDirectory("fueling").toFile()
    private val t0 = 1_765_000_000_000L

    // Tapped at 23 % (live), filled to 82 % and left to settle at the pump: the gallons from the tank, ended by itself.
    @Test
    fun sessionStartAndFinishMath() {
        val f = Fueling(dir())
        val s = f.start(t0, FuelLevel(23.0, t0), null, 48_210.0, 35.2 to -101.8)
        assertEquals(23.0, s.beforePct!!, 0.0)
        assertTrue(s.beforeLive)
        var t = t0
        var done: dev.hearthos.truck.data.FuelDone? = null
        // pumping: the level climbs (never "settled" while it's still rising)
        for (p in listOf(25.0, 35.0, 45.0, 55.0, 65.0, 75.0, 82.0)) { t += 10_000; assertNull(f.step(t, p, t, 0.0, 36.0)) }
        // the pump stopped: the level stays at 82 % for two minutes
        while (done == null && t < t0 + 10 * 60_000) { t += 10_000; done = f.step(t, 82.0 + (t / 10_000 % 2) * 0.4, t, 0.0, 36.0) }
        assertNotNull(done)
        assertEquals("settled", done!!.how)
        assertEquals((82.0 - 23.0) / 100 * 36, done.gallons!!, 0.3)
        assertEquals(48_210.0, done.session.odometerMi!!, 0.0)
        assertNull(f.active.value)
    }

    // The fueling is kept on disk (the stereo powering off at the pump), and cleared once it's finished.
    @Test
    fun sessionSurvivesARestart() {
        val d = dir()
        Fueling(d).start(t0, null, FuelLevel(31.0, t0 - 3_600_000), 1000.0, null)
        val again = Fueling(d)
        val s = again.active.value!!
        assertEquals(31.0, s.beforePct!!, 0.0)
        assertFalse(s.beforeLive)
        assertEquals(t0 - 3_600_000, s.beforeAt)
        assertEquals(1000.0, s.odometerMi!!, 0.0)
        again.done(t0 + 60_000, FuelLevel(90.0, t0 + 59_000), 36.0)
        assertNull(Fueling(d).active.value)
    }

    // The last fuel level is written cheaply (every 30 s, or 5 s apart after a point's change) and read back after a restart.
    @Test
    fun fuelMemoryRoundTrip() {
        val d = dir()
        val m = FuelMemory(d)
        assertNull(m.last)
        assertTrue(m.note(40.0, t0))
        assertFalse(m.note(40.2, t0 + 1_000))        // too soon, hardly moved
        assertFalse(m.note(41.5, t0 + 2_000))        // moved, but under 5 s
        assertTrue(m.note(41.5, t0 + 6_000))         // moved a point, 5 s on
        assertFalse(m.note(41.6, t0 + 20_000))
        assertTrue(m.note(41.6, t0 + 37_000))        // 30 s on
        assertEquals(FuelLevel(41.6, t0 + 37_000), FuelMemory(d).last)
        // a fill-up from the button keeps its mark through the logbook file
        val book = Logbook(d)
        assertTrue(book.addFillUp(FillUp(t0, 20.0, 0.0, 1.0, place = 1.0 to 2.0, button = true)).isSuccess)
        val back = Logbook(d).fillUps.value.single()
        assertTrue(back.button)
        assertFalse(back.auto)
    }

    // Drives off after filling: finished with the level at the pump; not when it was tapped while still rolling in.
    @Test
    fun finishesOnDriveOff() {
        val f = Fueling(dir())
        f.start(t0, FuelLevel(30.0, t0), null, null, null)
        var t = t0
        // tapped while still rolling to the pump: moving doesn't end it before it has stopped
        t += 5_000; assertNull(f.step(t, 30.0, t, 6.0, 36.0))
        t += 5_000; assertNull(f.step(t, 30.0, t, 0.0, 36.0))
        for (p in listOf(50.0, 70.0, 88.0, 88.0)) { t += 10_000; assertNull(f.step(t, p, t, 0.0, 36.0)) }
        t += 5_000
        val done = f.step(t, 88.0, t - 5_000, 12.0, 36.0)!!
        assertEquals("drove off", done.how)
        assertEquals(88.0, done.afterPct!!, 0.0)
        assertEquals((88.0 - 30.0) / 100 * 36, done.gallons!!, 0.01)
    }

    // The stereo was off at the pump and drives off before the adapter answers: it waits for the first reading.
    @Test
    fun driveOffWaitsForAReading() {
        val d = dir()
        Fueling(d).start(t0, FuelLevel(20.0, t0), null, null, null)
        val f = Fueling(d)   // the stereo started again
        assertNull(f.step(t0 + 600_000, null, 0, 0.0, 36.0))
        assertNull(f.step(t0 + 610_000, null, 0, 25.0, 36.0))
        val done = f.step(t0 + 640_000, 85.0, t0 + 640_000, 30.0, 36.0)!!
        assertEquals("drove off", done.how)
        assertEquals((85.0 - 20.0) / 100 * 36, done.gallons!!, 0.01)
    }

    // The button and the detector never both save the same fill-up: after the button's, the detector stays quiet.
    @Test
    fun noDoubleSaveWithTheDetector() {
        val det = FillUpDetector()
        var t = t0
        for (k in 0 until 6) { assertNull(det.step(t, 25.0, 0.0)); t += 30_000 }
        // the button's fueling finished and saved here
        det.saved(t)
        for (k in 0 until 10) { assertNull(det.step(t, 85.0, 0.0)); t += 30_000 }
        // and nothing later from the same fill-up
        t += 31 * 60_000
        for (k in 0 until 6) { assertNull(det.step(t, 84.0, 0.0)); t += 30_000 }
    }

    // The detector works from the level saved before the stereo restarted (and across a long stop with nothing read).
    @Test
    fun detectorUsesThePersistedLevel() {
        val d = dir()
        FuelMemory(d).note(22.0, t0)
        val det = FillUpDetector()
        det.remember(FuelMemory(d).last)
        var t = t0 + 45 * 60_000
        var got: Double? = null
        // already driving off when the adapter answers: still a fill-up, once the gauge settles
        for (k in 0 until 6) { got = got ?: det.step(t, 90.0 + (k % 2), 35.0); t += 5_000 }
        assertNotNull(got)
        assertEquals(68.5, got!!, 1.0)
        // a long stop with the app running but nothing read
        val det2 = FillUpDetector()
        t = t0
        for (k in 0 until 6) { assertNull(det2.step(t, 18.0, 0.0)); t += 30_000 }
        t += 40 * 60_000
        got = null
        for (k in 0 until 6) { got = got ?: det2.step(t, 80.0, 0.0); t += 5_000 }
        assertEquals(62.0, got!!, 0.5)
        // a restart with no fill-up says nothing
        val det3 = FillUpDetector()
        det3.remember(FuelLevel(50.0, t0))
        for (k in 0 until 8) assertNull(det3.step(t0 + 60_000 + k * 5_000L, 49.0, 0.0))
    }

    // No fuel reading at all (the adapter not connected): no dead end, it asks for the gallons and says why.
    @Test
    fun noReadingFallsBackToTypedGallons() {
        val f = Fueling(dir())
        val s = f.start(t0, null, null, null, null)
        assertNull(s.beforePct)
        val done = f.done(t0 + 300_000, null, 36.0)!!
        assertNull(done.gallons)
        assertTrue(done.whyNoGallons!!.contains("no fuel reading"))
        assertTrue(done.whyNoGallons!!.contains("type the gallons"))
        // the level didn't go up (tapped by mistake): asks too, with the numbers
        val (g, why) = fuelGallons(40.0, 40.5, 36.0)
        assertNull(g)
        assertTrue(why!!.contains("didn't go up"))
        // the button says what it's doing
        assertEquals("Fueling up", fuelButtonWords(null, false) { "" }.first)
        assertEquals("Fueling… started at 23%" to "live · tap when done", fuelButtonWords(s.copy(beforePct = 23.0, beforeLive = true), false) { "" })
        assertEquals("last reading 2:14 PM · tap when done", fuelButtonWords(s.copy(beforePct = 23.0, beforeAt = 1L), false) { "2:14 PM" }.second)
        assertEquals("Fueling…", fuelButtonWords(s, true) { "" }.first)
    }

    // The tank size not set: no gallons from the level, and it says so (the sheet links to Settings › Your truck).
    @Test
    fun tankSizeMissing() {
        assertFalse(tankSet(0.0))
        assertFalse(tankSet(Double.NaN))
        assertTrue(tankSet(36.0))
        val (g, why) = fuelGallons(20.0, 80.0, 0.0)
        assertNull(g)
        assertTrue(why!!.contains("tank size isn't set"))
        val f = Fueling(dir())
        f.start(t0, FuelLevel(20.0, t0), null, null, null)
        assertNull(f.done(t0 + 60_000, FuelLevel(80.0, t0 + 60_000), 0.0)!!.gallons)
    }

    // A fuel reading stamps its own time, so the button can tell a live level from an old one.
    @Test
    fun fuelReadingsCarryTheirTime() {
        TruckData.clear()
        TruckData.put(Source.Obd, { copy(fuelPct = 44.0) }, listOf("fuel"))
        val at = TruckData.readings.value.fuelAt
        assertTrue(at > 0)
        Thread.sleep(5)
        TruckData.put(Source.Obd, { copy(rpm = 700.0) }, listOf("rpm"))
        assertEquals(at, TruckData.readings.value.fuelAt)
        TruckData.clear()
    }

    // Every main screen style has the Fueling up button, one tap away.
    @Test
    fun everyHomeStyleHasTheButton() {
        val src = listOf("Drive.kt", "MoreBoards.kt", "StyleBoards.kt", "NewPages.kt", "NewLayouts.kt", "HearthBoard.kt").associateWith { File("src/main/java/dev/hearthos/truck/ui/boards/$it").readText() }
        val boards = mapOf(
            Layout.Hearth to ("HearthBoard.kt" to "fun HearthBoard"),
            Layout.Drive to ("Drive.kt" to "fun DriveBoard"), Layout.MapFirst to ("MoreBoards.kt" to "fun MapFirstBoard"),
            Layout.Cockpit to ("MoreBoards.kt" to "fun CockpitBoard"), Layout.Night to ("MoreBoards.kt" to "fun NightBoard"),
            Layout.Cards to ("NewPages.kt" to "fun CardsBoard"), Layout.Orbit to ("StyleBoards.kt" to "fun OrbitBoard"),
            Layout.Rail to ("StyleBoards.kt" to "fun RailBoard"), Layout.Lanes to ("StyleBoards.kt" to "fun LanesBoard"),
            Layout.Outrun to ("StyleBoards.kt" to "fun OutrunBoard"), Layout.Rugged to ("StyleBoards.kt" to "fun RuggedBoard"),
            Layout.TowHaul to ("NewLayouts.kt" to "fun TowHaulBoard"), Layout.Calm to ("NewLayouts.kt" to "fun CalmBoard"),
            Layout.CoPilot to ("NewLayouts.kt" to "fun CoPilotBoard"), Layout.Tiles to ("NewLayouts.kt" to "fun TilesBoard"),
            Layout.Glass to ("NewLayouts.kt" to "fun GlassBoard"), Layout.Trail to ("NewLayouts.kt" to "fun TrailBoard"),
        )
        assertEquals(Layout.entries.toSet(), boards.keys)
        for ((lay, where) in boards) {
            val text = src.getValue(where.first)
            val from = text.indexOf(where.second)
            assertTrue("$lay's board not found", from >= 0)
            val next = text.indexOf("\nfun ", from + 10).let { if (it < 0) text.length else it }
            val body = text.substring(from, next)
            assertTrue("$lay has no Fueling up button", body.contains("FuelUpButton(") || body.contains("fuelTap()"))
        }
        // and the Cards layout's fuel card carries it too
        assertTrue(src.getValue("NewPages.kt").substringAfter("\"fuel\" -> Column").substringBefore("\"warnings\"").contains("FuelUpButton("))
    }
}
