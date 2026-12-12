package dev.hearthos.truck

import dev.hearthos.truck.data.Obd
import dev.hearthos.truck.data.obdRetryDue
import dev.hearthos.truck.data.ourBarOffNeedsStockBack
import dev.hearthos.truck.data.stockShellFallback
import dev.hearthos.truck.ui.bar.BarHide
import dev.hearthos.truck.ui.bar.BarService
import dev.hearthos.truck.ui.boards.liveStockWhy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The owner's 8:19–8:34 asks (Dec 12): our bar as the stereo's bar, hiding for full-screen apps, the Chevy screen everywhere and live, fuel and battery. */
class BarDefaultTests {
    private val main = File("src/main/java/dev/hearthos/truck")
    private fun src(p: String) = File(main, p).readText()

    @Test fun ourBarComesUpAtPowerOnAndStaysUp() {
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains(".ui.bar.BarService") && manifest.contains("foregroundServiceType=\"specialUse\""))
        assertTrue(manifest.contains("FOREGROUND_SERVICE_SPECIAL_USE"))
        val app = src("TruckApp.kt")
        val boot = app.substring(app.indexOf("class BootReceiver"))
        assertTrue("power-on starts our bar before Open when the truck starts is even looked at", boot.indexOf("BarService.start(") in 0 until boot.indexOf("openOnStart"))
        assertTrue(BarService.wanted(overlayBar = true, allowed = true))
        assertFalse(BarService.wanted(overlayBar = true, allowed = false))
        assertFalse(BarService.wanted(overlayBar = false, allowed = true))
        // on by default for new installs; his saved choice is read as saved
        assertTrue(dev.hearthos.truck.data.TruckSettings().overlayBar)
        assertFalse(dev.hearthos.truck.data.TruckSettings.from(dev.hearthos.truck.data.TruckSettings(overlayBar = false).toJson()).overlayBar)
        // the service has no timers or polling of its own (CPU at rest)
        val svc = src("ui/bar/BarService.kt")
        assertFalse(svc.contains("delay(") || svc.contains("Timer") || svc.contains("while (true)"))
    }

    @Test fun neverNoBarAtAll() {
        assertTrue(ourBarOffNeedsStockBack(offAtRestart = true, hiddenEverywhere = false))
        assertTrue(ourBarOffNeedsStockBack(offAtRestart = false, hiddenEverywhere = true))
        assertFalse(ourBarOffNeedsStockBack(offAtRestart = false, hiddenEverywhere = false))
        val settings = src("ui/pages/Settings.kt")
        assertTrue(settings.contains("ourBarOffNeedsStockBack(s.stockBarsOffAtRestart, s.hideStockBarsEverywhere)) confirmBarOff = true"))
        assertTrue(settings.contains("StockBars.allBack(app.filesDir)"))
    }

    @Test fun theStereosBarSettingIsPutOffAgainWhenSomethingTurnsItOn() {
        // with the switch on, our bar coming up checks it (and logs who/when); with it off, nothing touches it
        val bar = src("ui/bar/OverlayBar.kt")
        assertTrue(bar.contains("if (s.stockBarsOffAtRestart) app.scope.launch(Dispatchers.IO) { dev.hearthos.truck.data.StockBars.reapply("))
    }

    @Test fun ourBarHidesForFullScreenAppsAndComesBackWithASwipe() {
        // only in "Apps go full screen"
        assertFalse(BarHide.hidden(hideable = false, byHand = true, immersive = true, peekUntil = 0, now = 10))
        assertTrue(BarHide.hidden(true, byHand = true, immersive = false, peekUntil = 0, now = 10))
        assertTrue(BarHide.hidden(true, byHand = false, immersive = true, peekUntil = 0, now = 10))
        assertFalse(BarHide.hidden(true, byHand = false, immersive = false, peekUntil = 0, now = 10))
        // a swipe up shows it for a few seconds
        assertFalse(BarHide.hidden(true, byHand = true, immersive = false, peekUntil = 100, now = 50))
        assertTrue(BarHide.hidden(true, byHand = true, immersive = false, peekUntil = 100, now = 100))
        assertEquals("", dev.hearthos.truck.data.TruckSettings().appsUnderBar)
        assertEquals("full", dev.hearthos.truck.data.TruckSettings.from(dev.hearthos.truck.data.TruckSettings(appsUnderBar = "full").toJson()).appsUnderBar)
        val bar = src("ui/bar/OverlayBar.kt")
        assertTrue("hidden, the bar leaves an edge strip (never a dead end)", bar.contains("EdgeStrip(side) { BarHide.peek() }"))
    }

    @Test fun everyBarHasTheChevyScreenAndHomeHeldOpensIt() {
        val bars = src("ui/bar/Bars.kt")
        for (f in listOf("fun CurvedBar", "fun SideBar", "fun KnobsBar", "fun PillBar", "fun SlimBar")) {
            val i = bars.indexOf(f); val body = bars.substring(i, bars.indexOf("\n}\n", i))
            assertTrue("$f has Stock", body.contains("click = ctl.stock") || body.contains("clickable(onClick = ctl.stock)") || body.contains(", ctl.stock, ctl.home)"))
            assertTrue("$f: holding Home opens the Chevy screen", body.contains("onLongClick = ctl.stock") || body.contains("hold = ctl.stock") || body.contains("ctl.stock, ctl.home"))
        }
        val one = src("ui/bar/Bar.kt")
        assertTrue(one.contains("BarKey(\"home\", \"Home\", false, width = 68.dp, onLong = ctl.stock, onClick = ctl.home)"))
        assertTrue(one.contains("BarKey(\"radio\", \"Stock\""))
        val nb = src("ui/bar/NewBars.kt")
        assertTrue(nb.contains("hold = ctl.stock, onClick = ctl.home") && nb.contains("tab(ctl.here == \"home\", \"Home\", ctl.home, ctl.stock)"))
    }

    @Test fun theChevyScreenOpensThroughTheShellWhenAndroidRefuses() {
        assertNull(stockShellFallback(true, { "exit 0\nStarting: Intent { cmp=com.android.atslcarconsole/.MainActivity }" }, "a/b", "Console", "denied"))
        assertTrue(stockShellFallback(true, { "exit 0\nError: Activity not started" }, "a/b", "Console", "denied")!!.contains("Couldn't open Console"))
        assertTrue(stockShellFallback(false, { "" }, "a/b", "Console", "not exported")!!.contains("Start Shizuku"))
    }

    @Test fun theChevyScreenLivesInItsCard() {
        assertNull(liveStockWhy(isConsole = true, why = null))
        assertTrue(liveStockWhy(true, "Live Maps needs Shizuku running.")!!.contains("needs Shizuku to show here"))
        assertNull(liveStockWhy(isConsole = false, why = "x"))
        assertTrue(src("ui/boards/Drive.kt").contains("\"stock\" -> LiveStockCard("))
        assertTrue(src("ui/boards/StyleBoards.kt").contains("\"stock\" -> LiveStockCard("))
        val live = src("maps/LiveMaps.kt")
        assertTrue(live.contains("object LiveConsole : LiveWindow(\"console\")") && live.contains(".processNameSuffix(tag).tag(tag)"))
    }

    @Test fun batteryFromTheAdapterAndTheLinkComesBack() {
        assertEquals(12.6, Obd.atrv("12.6V")!!, 0.001)
        assertEquals(14.1, Obd.atrv("ATRV\r14.1V\r>")!!, 0.001)
        assertNull(Obd.atrv("?"))
        assertNull(dev.hearthos.truck.data.Elm.refuse("ATRV"))
        // the dropped link (8:21:50 "Software caused connection abort") connects again: 5 s after, then every 15 s
        assertFalse(obdRetryDue(failedAt = 0, lastTry = 0, now = 4_000))
        assertTrue(obdRetryDue(failedAt = 0, lastTry = 0, now = 20_000))
        assertFalse(obdRetryDue(failedAt = 0, lastTry = 20_000, now = 30_000))
        assertTrue(File(main, "data/OwnWifiLink.kt").readText().contains("the OBD link dropped"))
    }
}
