package dev.hearthos.truck

import dev.hearthos.truck.ui.pages.openAppsFix
import dev.hearthos.truck.data.StereoDoorPopup.Plan
import dev.hearthos.truck.data.lit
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
        assertEquals(true, dev.hearthos.truck.data.ClimateKey.WindshieldFeet.lit(cl(6)))
        assertEquals(false, dev.hearthos.truck.data.ClimateKey.FrontDefrost.lit(cl(6)))
        assertEquals(true, dev.hearthos.truck.data.ClimateKey.FrontDefrost.lit(cl(7)))
        assertEquals(true, dev.hearthos.truck.data.ClimateKey.Feet.lit(cl(8)))
    }
}

/** The stereo's door pop-up switch (the owner, Dec 11): its own setting off, and back as it was. */
class DoorPopupTest {
    private val P = dev.hearthos.truck.data.StereoDoorPopup

    @Test fun readsTheStereosSetting() {
        assertEquals("1", P.parse("Row: 0 keyname=Sys_set_show_door_state, keyvalue=1"))
        assertEquals("0", P.parse("Row: 0 _id=7, keyname=Sys_set_show_door_state, keyvalue=0\n"))
        assertNull(P.parse("No result found."))
    }

    @Test fun offRemembersAndOnPutsBack() {
        // on: 1 → 0, remembering 1
        assertEquals(Plan("0", "1"), P.plan(true, "1", null))
        // on again (already 0): nothing written, what it was is kept
        assertEquals(Plan(null, "1"), P.plan(true, "0", "1"))
        // off: back to 1, then forgotten
        assertEquals(Plan("1", null), P.plan(false, "0", "1"))
        // off when he never had it on: nothing touched
        assertEquals(Plan(null, null), P.plan(false, "1", null))
        // the stereo had no such setting: write 0, and nothing to put back later
        assertEquals(Plan("0", P.MISSING), P.plan(true, null, null))
        assertEquals(Plan(null, null), P.plan(false, "0", P.MISSING))
    }

    @Test fun onlyThatOneSettingIsTouched() {
        val src = File("src/main/java/dev/hearthos/truck/data/StereoDoorPopup.kt").readText()
        assertTrue(Regex("""content (update|insert)""").findAll(src).count() == 2)
        assertFalse(src.contains("settings put"))
        assertFalse(src.contains("setprop"))
        assertTrue(src.contains("--where \\\"keyname='\$KEY'\\\"") || src.contains("keyname:s:\$KEY"))
    }

    @Test fun newSwitchesStartOnAndAreRemembered() {
        val d = dev.hearthos.truck.data.TruckSettings()
        assertTrue(d.hideStereoDoorPopup); assertTrue(d.overlayBar)
        val off = d.copy(hideStereoDoorPopup = false, overlayBar = false)
        assertEquals(off, dev.hearthos.truck.data.TruckSettings.from(off.toJson()))
        // a settings file from before keeps everything it had and gets the new switches on
        val old = org.json.JSONObject().put("layout", "rail").put("overlayBar", false)
        val s = dev.hearthos.truck.data.TruckSettings.from(old)
        assertEquals("rail", s.layout); assertFalse(s.overlayBar); assertTrue(s.hideStereoDoorPopup)
    }
}

/** The stereo's own 3D Silverado (the owner, Dec 11: "are we not using their truck model?"). */
class StereoModelTest {
    @Test fun yourTruckSaysWhichModel() {
        assertEquals("The stereo's own model", dev.hearthos.truck.data.StereoModel.words(true, null))
        assertEquals("Your truck model (the stereo's wasn't found: the launcher has no Chevrolet.glb)", dev.hearthos.truck.data.StereoModel.words(false, "the launcher has no Chevrolet.glb"))
        assertTrue(dev.hearthos.truck.data.StereoModel.words(false, null).startsWith("Your truck model (the stereo's wasn't found: "))
    }

    @Test fun thePageKeepsTheBodyAndTellsTheApp() {
        val html = File("src/main/assets/truck/truck.html").readText()
        // the body hangs under a Sphere node: hiding the Sphere node hid the whole truck
        assertFalse(html.contains("Sphere/.test(n)) o.visible = false"))
        assertTrue(html.contains("HearthTruck3D.model("))
        assertTrue(html.contains("CarPaint_M.001"))
        for (c in listOf("DoorLFCtrl", "DoorRFCtrl", "DoorLBCtrl", "DoorRBCtrl", "HoodCtrl")) assertTrue(c, html.contains(c))
        // the maker's model is never in the app or the repo
        assertFalse(File("src/main/assets/truck/Chevrolet.glb").exists())
        assertFalse(File("src/main/assets").walkTopDown().any { it.name.equals("Chevrolet.glb", true) })
    }
}

/** The stereo's own bars hidden in every app (root stereo), and always brought back. */
class StockBarsTest {
    private val B = dev.hearthos.truck.data.StockBars

    @Test fun onlyWhileOurBarIsReallyThere() {
        assertTrue(B.allowed(switchOn = true, permission = true, barShowing = true, truckInFront = false))
        assertTrue(B.allowed(switchOn = true, permission = true, barShowing = false, truckInFront = true))
        assertFalse(B.allowed(switchOn = false, permission = true, barShowing = true, truckInFront = true))
        assertFalse(B.allowed(switchOn = true, permission = false, barShowing = true, truckInFront = true))
        assertFalse(B.allowed(switchOn = true, permission = true, barShowing = false, truckInFront = false))
    }

    @Test fun backWhenTheyMayNotStayHidden() {
        val hidden = dev.hearthos.truck.data.StockBars.State("1", "restart")
        assertEquals(dev.hearthos.truck.data.StockBars.Action.Restore, B.decide(hidden, ok = false, learnedLive = false))
        assertEquals(dev.hearthos.truck.data.StockBars.Action.None, B.decide(hidden, ok = true, learnedLive = false))
        // never hidden by itself the first time (that's his tap, the screen flashes); again without a flash only when live
        assertEquals(dev.hearthos.truck.data.StockBars.Action.None, B.decide(dev.hearthos.truck.data.StockBars.State(), ok = true, learnedLive = false))
        assertEquals(dev.hearthos.truck.data.StockBars.Action.HideLive, B.decide(dev.hearthos.truck.data.StockBars.State(), ok = true, learnedLive = true))
        assertEquals(dev.hearthos.truck.data.StockBars.Action.None, B.decide(dev.hearthos.truck.data.StockBars.State(), ok = false, learnedLive = true))
    }

    @Test fun putBackIsNeverOff() {
        assertEquals("1", B.putBack("1")); assertEquals("1", B.putBack(null)); assertEquals("1", B.putBack("0")); assertEquals("1", B.putBack(" "))
        assertEquals("setprop persist.sys.show_navigationbar 1; pkill -f com.android.systemui", B.restoreCommand("0"))
        assertEquals(B.restoreCommand("1"), B.BY_HAND)
    }

    @Test fun theWatchdogRestoresAfter2MinutesWithoutOurBarWhileTheScreenIsOn() {
        val w = B.watchdogScript("1")
        assertTrue(w.contains("sleep 5")); assertTrue(w.contains("-ge 120")); assertFalse(w.contains("-ge 20;"))
        // Dec 15: the truck being turned off (screen off) or an update never counts toward bringing the stock bars back
        assertTrue(w.contains("dumpsys power | grep -q 'mWakefulness=Awake'"))
        assertTrue(w.indexOf("pidof") < w.indexOf("mWakefulness"))
        assertTrue(B.OFF_WORDS.contains("2 minutes")); assertFalse(B.OFF_WORDS.contains("20 s"))
        assertTrue(w.contains(B.WINDOW)); assertTrue(w.contains("pidof dev.hearthos.truck"))
        // Dec 12: the focus alone never restores (a dark screen or a live map's focus put the bars back for nothing)
        assertFalse(w.contains("mCurrentFocus"))
        assertTrue(w.contains(B.restoreCommand("1")))
        assertTrue(w.contains(B.STOP_FILE))
        assertTrue(B.barWindowShown("  Window #3 Window{d128626 u0 NavigationBar0}:"))
        assertFalse(B.barWindowShown("Window{1 u0 StatusBar}"))
        // our bar's window carries the name the watchdog looks for
        assertTrue(File("src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt").readText().contains("title = dev.hearthos.truck.data.StockBars.WINDOW"))
    }

    @Test fun offByDefaultAndRemembered() {
        assertFalse(dev.hearthos.truck.data.TruckSettings().hideStockBarsEverywhere)
        val on = dev.hearthos.truck.data.TruckSettings(hideStockBarsEverywhere = true)
        assertTrue(dev.hearthos.truck.data.TruckSettings.from(on.toJson()).hideStockBarsEverywhere)
    }
}

/** The owner's test 126: SystemUI restarted, the bars came back; the switch must say so (red flag 23). */
class StockBarsMessageTest {
    @Test fun saysTheStereoOnlyReadsItAtStart() {
        val src = File("src/main/java/dev/hearthos/truck/data/StockBars.kt").readText()
        // when the bars are still there after the SystemUI restart: the property goes back, then this message
        val i = src.indexOf("still there after a SystemUI restart; put back")
        assertTrue(i > 0)
        val after = src.substring(i, i + 200)
        assertTrue(after.contains("return STARTS_ONLY"))
        assertTrue(src.substring(src.indexOf("if (barThere()) {"), i).contains("setprop \$PROP \${putBack(was)}"))
        assertTrue(dev.hearthos.truck.data.StockBars.STARTS_ONLY.contains("only reads this setting when it starts"))
        assertTrue(dev.hearthos.truck.data.StockBars.STARTS_ONLY.contains("back as it was"))
        // and Settings shows what the last try said under the switch, before anything else
        val settings = File("src/main/java/dev/hearthos/truck/ui/pages/Settings.kt").readText()
        assertTrue(settings.contains("Row2(\"Hide the stereo's bars in every app\", spot = \"stock-bars\", about = barsWords ?:"))
    }
}

/** "Turn off the stereo's bars" from the next restart (the owner, Dec 11, 15:39). */
class StockBarsAtRestartTest {
    private val B = dev.hearthos.truck.data.StockBars

    @Test fun startUpKeepsPutsBackOrSays() {
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.None, B.startup(false, "0", true))
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.Keep, B.startup(true, "0", true))
        // our bar can't come up (no Display over other apps): the stereo's bars go back on
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.PutBack, B.startup(true, "0", false))
        // something put them back on with the switch on (Dec 12, 8:23–8:36): off again, and his switch stays on
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.Reapply, B.startup(true, "1", true))
        // couldn't read it: nothing is touched
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.None, B.startup(true, null, true))
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.None, B.startup(true, "1", false))
        // the switch off: Hearth Truck never touches the setting
        assertEquals(dev.hearthos.truck.data.StockBars.Startup.None, B.startup(false, "1", true))
        assertFalse(File("src/main/java/dev/hearthos/truck/TruckApp.kt").readText().contains("Startup.Noted) settings.change"))
    }

    @Test fun theWordsSayRestartAndTheUndo() {
        assertTrue(B.OFF_WORDS.contains("restart the stereo"))
        assertTrue(B.OFF_WORDS.contains("never restarts it"))
        // no step needs a terminal (the owner, Dec 12: the command was shown under the switch): a button instead
        assertFalse(B.OFF_WORDS.contains("setprop") || B.OFF_WORDS.contains("pkill"))
        assertTrue(B.OFF_WORDS.contains("Bring the stock bars back"))
        val settings = File("src/main/java/dev/hearthos/truck/ui/pages/Settings.kt").readText()
        assertFalse(settings.contains("StockBars.BY_HAND"))
        // Dec 19: one choice (Showing / Off while our bar is up / Off for good) with Bring the stock bars back beside it
        assertTrue(settings.contains("Pill(\"Bring the stock bars back\", ember = true)"))
        assertTrue(B.ON_WORDS.contains("restart the stereo"))
        // never restarts the stereo itself
        val src = File("src/main/java/dev/hearthos/truck/data/StockBars.kt").readText()
        assertFalse(src.contains("svc power reboot")); assertFalse(Regex("""\breboot\b""").containsMatchIn(src.replace("never restarts", "")))
    }

    @Test fun rememberedAndOffByDefault() {
        assertFalse(dev.hearthos.truck.data.TruckSettings().stockBarsOffAtRestart)
        val on = dev.hearthos.truck.data.TruckSettings(stockBarsOffAtRestart = true)
        assertTrue(dev.hearthos.truck.data.TruckSettings.from(on.toJson()).stockBarsOffAtRestart)
    }

    @Test fun afterAnUpdateOurBarComesBackButHearthTruckDoesntOpen() {
        val m = File("src/main/AndroidManifest.xml").readText()
        assertTrue(m.contains("android.intent.action.MY_PACKAGE_REPLACED"))
        assertTrue(dev.hearthos.truck.opensOnStart(android.content.Intent.ACTION_BOOT_COMPLETED, true))
        assertFalse(dev.hearthos.truck.opensOnStart(android.content.Intent.ACTION_MY_PACKAGE_REPLACED, true))
        assertFalse(dev.hearthos.truck.opensOnStart(android.content.Intent.ACTION_BOOT_COMPLETED, false))
    }

    @Test fun theOwnLinkRetryIsLoggedOncePerReason() {
        val src = File("src/main/java/dev/hearthos/truck/data/OwnWifiLink.kt").readText()
        assertTrue(src.contains("if (why != retryLogged)"))
    }
}
