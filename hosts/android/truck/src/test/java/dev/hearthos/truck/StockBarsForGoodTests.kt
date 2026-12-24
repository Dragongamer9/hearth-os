package dev.hearthos.truck

import dev.hearthos.truck.data.StockBars
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.ourBarOffNeedsStockBack
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The owner, Dec 19: "we need to disable the stock bottom bars completely because they just keep coming back". */
class StockBarsForGoodTests {
    private val main = File("src/main/java/dev/hearthos/truck")
    private fun src(p: String) = File(main, p).readText()

    @Test fun offForGoodNeverRestoresByItself() {
        // no watchdog, no automatic restore
        assertFalse(StockBars.watchdogWanted(forGood = true))
        assertTrue(StockBars.watchdogWanted(forGood = false))
        assertFalse(StockBars.mayRestoreByItself(forGood = true))
        // at start, whatever our bar is doing, it's kept off (never PutBack, never Noted)
        for (ourBarCan in listOf(true, false)) for (prop in listOf("0", "1", "")) {
            val d = StockBars.startup(switchOn = true, prop = prop, ourBarCan = ourBarCan, forGood = true)
            assertTrue("prop=$prop ourBarCan=$ourBarCan gave $d", d == StockBars.Startup.Keep || d == StockBars.Startup.Reapply || d == StockBars.Startup.None)
        }
        assertEquals(StockBars.Startup.Reapply, StockBars.startup(true, "1", ourBarCan = false, forGood = true))
        // the older choice still brings them back when our bar can't come up
        assertEquals(StockBars.Startup.PutBack, StockBars.startup(true, "0", ourBarCan = false, forGood = false))
        // found on: set off; never the other way
        assertEquals(StockBars.Keep.SetOff, StockBars.keepOff(true, "1"))
        assertEquals(StockBars.Keep.Nothing, StockBars.keepOff(true, "0"))
        assertEquals(StockBars.Keep.Nothing, StockBars.keepOff(true, null))
        assertEquals(StockBars.Keep.Nothing, StockBars.keepOff(false, "1"))
        // the code: the watchdog and every automatic restore look at the switch; the live-hide loop skips
        val bars = src("data/StockBars.kt")
        val dog = bars.substring(bars.indexOf("fun startWatchdog("))
        assertTrue(dog.substring(0, dog.indexOf("\n    }")).contains("watchdogWanted(forGood)"))
        val restore = bars.substring(bars.indexOf("fun restore(dir: File"))
        assertTrue(restore.substring(0, 300).contains("mayRestoreByItself(forGood)"))
        val app = src("TruckApp.kt")
        assertTrue(app.contains("if (dev.hearthos.truck.data.StockBars.forGood) { dog = false; continue }"))
        assertTrue(app.contains("s.stockBarsForGood)"))
    }

    @Test fun offForGoodSurvivesAnUpdateAndRestarts() {
        // the setting is remembered (and a file without it keeps the default off)
        val s = TruckSettings(stockBarsOffAtRestart = true, stockBarsForGood = true)
        val back = TruckSettings.from(s.toJson())
        assertTrue(back.stockBarsForGood && back.stockBarsOffAtRestart)
        assertFalse(TruckSettings.from(org.json.JSONObject()).stockBarsForGood)
        assertEquals(StockBars.Mode.ForGood, StockBars.mode(back.stockBarsOffAtRestart, back.stockBarsForGood))
        // after an update (MY_PACKAGE_REPLACED) our bar comes back and the start-up check keeps them off
        assertFalse(opensOnStart(android.content.Intent.ACTION_MY_PACKAGE_REPLACED, true))
        val app = src("TruckApp.kt")
        val boot = app.substring(app.indexOf("class BootReceiver"))
        assertTrue(boot.contains("BarService.start("))
        assertTrue(app.contains("StockBars.forGood = settings.value.value.stockBarsForGood"))
        // and when the screen goes off or the stereo shuts down (the stereo turns it back on while it starts)
        assertTrue(app.contains("ACTION_SCREEN_OFF") && app.contains("ACTION_SHUTDOWN") && app.contains("keepOffNow("))
    }

    @Test fun thereIsAlwaysAWayBack() {
        // only offered once Hearth Truck is home and its bar is over every app
        assertNull(StockBars.forGoodWhyNot(isHome = true, overlayOn = true, overlayAllowed = true))
        assertNotNull(StockBars.forGoodWhyNot(isHome = false, overlayOn = true, overlayAllowed = true))
        assertNotNull(StockBars.forGoodWhyNot(isHome = true, overlayOn = false, overlayAllowed = true))
        assertNotNull(StockBars.forGoodWhyNot(isHome = true, overlayOn = true, overlayAllowed = false))
        // ways back with no terminal, and turning our bar off brings the stereo's back first
        val ways = StockBars.waysBack(StockBars.Mode.ForGood)
        assertTrue(ways.any { it.contains("Bring the stock bars back") } && ways.any { it.contains("Home") } && ways.any { it.contains("bar") })
        assertTrue(StockBars.waysBack(StockBars.Mode.Showing).isEmpty())
        assertTrue(ourBarOffNeedsStockBack(offAtRestart = true, hiddenEverywhere = false))
        // the by-hand help line names the command, so it's never a dead end
        assertTrue(StockBars.WONT_OPEN_HELP.contains(StockBars.BY_HAND))
        val settings = src("ui/pages/Settings.kt")
        assertTrue(settings.contains("Bring the stock bars back") && settings.contains("StockBars.WONT_OPEN_HELP") && settings.contains("StockBars.bringBack("))
        assertTrue(src("ui/pages/HearthQuick.kt").contains("\"Stereo's bars\", if (s.stockBarsForGood) \"Off for good\""))
        // his tap is a person's restore (it works with off for good on)
        val bars = src("data/StockBars.kt")
        assertTrue(bars.substring(bars.indexOf("fun bringBack(")).substring(0, 500).contains("forGood = false"))
        assertTrue(bars.substring(bars.indexOf("fun allBack(")).substring(0, 600).contains("byPerson = true"))
    }

    @Test fun theKeeperOutsideHearthTruckHoldsThemOffAndHisTapEndsIt() {
        // the stereo closes Hearth Truck again and again while the truck turns off, so the setting is held by a loop of its own
        val k = StockBars.keeperScript()
        assertTrue(k.contains("setprop ${StockBars.PROP} 0") && k.contains("sleep 5") && !k.contains("setprop ${StockBars.PROP} 1"))
        assertTrue("it ends when Hearth Truck is removed", k.contains("pm path ${StockBars.APP_PKG}"))
        val bars = src("data/StockBars.kt")
        val dog = bars.substring(bars.indexOf("fun startWatchdog("))
        assertTrue(dog.substring(0, dog.indexOf("\n    }")).contains("stopWatchdog(); startKeeper(); return"))
        // turning them back on ends the keeper first, or it would undo his tap
        val on = bars.substring(bars.indexOf("fun onAtRestart("))
        assertTrue(on.indexOf("sh(KEEPER_STOP") in 0 until on.indexOf("sh(\"setprop"))
    }
}
