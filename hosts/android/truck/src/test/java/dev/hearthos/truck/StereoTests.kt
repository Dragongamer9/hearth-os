package dev.hearthos.truck

import dev.hearthos.truck.ui.pages.openAppsFix
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The bar's Recents (the owner, Dec 11: Android's Recents brought the stereo's old two bars back). */
class RecentsTest {
    private val main = File("src/main/java")

    private fun sources() = main.walkTopDown().filter { it.extension == "kt" }.toList()

    @Test fun nothingOpensAndroidsRecents() {
        for (f in sources()) {
            val t = f.readText()
            for (bad in listOf("GLOBAL_ACTION_RECENTS", "KEYCODE_APP_SWITCH", "keyevent 187", "StereoKeys.recents(")) {
                assertFalse("${f.path} opens Android's own Recents ($bad): the stereo shows its stock bars with it", t.contains(bad))
            }
        }
    }

    @Test fun everyRecentsButtonOpensTheOpenAppsPage() {
        // every real bar control set (the app's own bar and the bar over other apps) sends Recents to Page.OpenApps
        val act = File(main, "dev/hearthos/truck/MainActivity.kt").readText()
        assertTrue(Regex("""recents = \{ page = Page\.OpenApps \}""").containsMatchIn(act))
        val over = File(main, "dev/hearthos/truck/ui/bar/OverlayBar.kt").readText()
        assertTrue(Regex("""recents = \{ open\(app, "OpenApps"\) \}""").containsMatchIn(over))
        assertEquals("OpenApps", dev.hearthos.truck.ui.Page.OpenApps.name)
    }

    @Test fun openAppsSaysWhyWithAButton() {
        assertNull(openAppsFix("Ready"))
        assertEquals("allow", openAppsFix("Shizuku is running; Hearth Truck isn't allowed yet")!!.action)
        assertEquals("open", openAppsFix("Shizuku isn't running")!!.action)
        assertEquals("get", openAppsFix("Shizuku isn't installed")!!.action)
        for (s in listOf("Shizuku isn't running", "Shizuku isn't installed", "something new")) assertTrue(openAppsFix(s)!!.button.isNotBlank())
    }
}

/** Feet and Feet + windshield (the owner, Dec 11: "still don't work right"). */
class AirDirectionTest {
    private fun cl(mode: Int, fan: Int = 3) = dev.hearthos.truck.data.Climate(
        on = true, ac = true, auto = false, fan = fan, left = "72°F", right = "72°F", recirculate = false, defrost = false, blowing = "", airMode = mode,
    )

    @Test fun theStereosOwnCodes() {
        // both of the stereo's GM climate pages (GMOld/GMCanService and carair/CarAirService BuickClickEvent) send these
        assertEquals(8, dev.hearthos.truck.data.ClimateKey.Feet.code)
        assertEquals(32, dev.hearthos.truck.data.ClimateKey.WindshieldFeet.code)
        assertEquals(7, dev.hearthos.truck.data.ClimateKey.Face.code)
        assertEquals(37, dev.hearthos.truck.data.ClimateKey.ModeUp.code)
    }

    @Test fun theTrucksRealMessageReadsByCode() {
        // the truck's own climate message, logged Dec 11 (bridge job can-all1): A5 2E 03 07 | C3 06 3C 3C 00 00 04
        val data = byteArrayOf(0xC3.toByte(), 0x06, 0x3C, 0x3C, 0x00, 0x00, 0x04)
        val code = dev.hearthos.truck.data.GmAir.ofData(data)
        assertEquals(6, code)
        val (head, level, foot) = dev.hearthos.truck.data.GmAir.lights.getValue(code)
        // the stereo lights windshield and face for 6; worked back it's code 6 again, which is the truck's defog
        assertEquals(6, dev.hearthos.truck.data.GmAir.fromFlags(head, level, foot))
        assertEquals(dev.hearthos.truck.data.AirMode.FeetWindshield, dev.hearthos.truck.data.AirMode.ofCode(code))
        // every code the box can send for a direction is one of the five toggles, and 3 and 8 are both feet
        assertEquals(dev.hearthos.truck.data.AirMode.Feet, dev.hearthos.truck.data.AirMode.ofCode(3))
        assertEquals(dev.hearthos.truck.data.AirMode.Feet, dev.hearthos.truck.data.AirMode.ofCode(8))
        assertEquals(dev.hearthos.truck.data.AirMode.Windshield, dev.hearthos.truck.data.AirMode.ofCode(7))
        assertEquals(dev.hearthos.truck.data.AirMode.FeetWindshield, dev.hearthos.truck.data.AirMode.ofCode(9))
        for (c in 3..9) assertTrue("code $c", dev.hearthos.truck.data.AirMode.ofCode(c) != null)
        // the feed's words now follow the code (6 used to read "Windshield", so Feet + windshield never matched)
        val fed = dev.hearthos.truck.data.StereoFeed.climate(mapOf("bAirOn" to true, "bFunDirectHead" to true, "bFunDirectLevel" to true), emptyMap(), emptyMap())
        assertEquals(6, fed.airMode)
        assertEquals("Windshield and feet", fed.blowing)
        assertEquals(dev.hearthos.truck.data.AirMode.FeetWindshield, dev.hearthos.truck.data.AirMode.of(fed))
        val feet = dev.hearthos.truck.data.StereoFeed.climate(mapOf("bAirOn" to true, "bFunDirectFoot" to true), emptyMap(), emptyMap())
        assertEquals(dev.hearthos.truck.data.AirMode.Feet, dev.hearthos.truck.data.AirMode.of(feet))
    }

    /** A pretend truck: MODE steps vent → bi-level → floor → defog → defrost; its own codes do nothing. */
    private class Truck(var mode: Int, val cycle: List<Int> = listOf(5, 4, 8, 6, 7), val fanBlip: Boolean = false, val stuck: Boolean = false) {
        var fan = 3
        fun press(code: Int) {
            if (fanBlip) fan++
            if (code == 37 && !stuck) mode = cycle[(cycle.indexOf(mode) + 1) % cycle.size]
        }
    }

    @Test fun modeStepsToFeetAndFeetWindshield() {
        for ((target, want) in listOf(dev.hearthos.truck.data.AirMode.Feet to 8, dev.hearthos.truck.data.AirMode.FeetWindshield to 6)) {
            val t = Truck(5)
            val o = dev.hearthos.truck.data.driveAirMode(target, { cl(t.mode, t.fan) }, t::press)
            assertTrue(o.words, o.ok); assertEquals(want, t.mode)
        }
    }

    @Test fun aFanChangeIsntAModeChange() {
        val t = Truck(5, fanBlip = true, stuck = true)
        val o = dev.hearthos.truck.data.driveAirMode(dev.hearthos.truck.data.AirMode.Feet, { cl(t.mode, t.fan) }, t::press)
        assertFalse(o.ok)
        assertEquals(listOf(8, 37), o.presses) // its own code, one MODE, then it stopped
    }

    @Test fun stopsAfterGoingAllTheWayRound() {
        val t = Truck(5, cycle = listOf(5, 4, 7))
        val o = dev.hearthos.truck.data.driveAirMode(dev.hearthos.truck.data.AirMode.Feet, { cl(t.mode, t.fan) }, t::press)
        assertFalse(o.ok)
        assertTrue(o.words, o.words.contains("all the way round"))
        assertTrue(o.presses.count { it == 37 } <= 3)
    }

    @Test fun theLightsFollowTheCode() {
        assertEquals(true, dev.hearthos.truck.data.ClimateKey.WindshieldFeet.run { lit(cl(6)) })
        assertEquals(false, dev.hearthos.truck.data.ClimateKey.FrontDefrost.run { lit(cl(6)) })
        assertEquals(true, dev.hearthos.truck.data.ClimateKey.FrontDefrost.run { lit(cl(7)) })
        assertEquals(true, dev.hearthos.truck.data.ClimateKey.Feet.run { lit(cl(8)) })
    }
}
