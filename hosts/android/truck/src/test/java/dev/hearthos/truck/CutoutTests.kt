package dev.hearthos.truck

import dev.hearthos.truck.data.BarCutout
import dev.hearthos.truck.data.BarCutout.Edge
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.StockBars
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** "Apps stop above our bar" (the owner, Dec 12): the cutout where our bar is, on the edge he sees. */
class CutoutTests {
    @Test fun theEdgeHeSeesIsTurnedIntoThePanelsEdge() {
        // natural way up: the same edge
        assertEquals(Edge.Bottom, BarCutout.naturalEdge(Edge.Bottom, 0))
        // turned a quarter (ROTATION_90): the panel's left edge is at the bottom; ROTATION_270: its right edge
        assertEquals(Edge.Left, BarCutout.naturalEdge(Edge.Bottom, 1))
        assertEquals(Edge.Top, BarCutout.naturalEdge(Edge.Bottom, 2))
        assertEquals(Edge.Right, BarCutout.naturalEdge(Edge.Bottom, 3))
        assertEquals(Edge.Bottom, BarCutout.naturalEdge(Edge.Right, 1))
        assertEquals(Edge.Bottom, BarCutout.naturalEdge(Edge.Left, 3))
        // the first try (10:06) drew the panel's bottom: on a turned panel that's a side, as he saw
        for (r in listOf(1, 3)) assertTrue(Edge.entries.first { BarCutout.naturalEdge(it, r) == Edge.Bottom } in listOf(Edge.Left, Edge.Right))
    }

    @Test fun eachEdgesPathOnThisPanel() {
        // the stereo's panel: 1920 x 1200 natural (landscape), shown as 1200 x 1920
        assertEquals("@bottom M -1,0 L 1,0 L 1,-182 L -1,-182 Z", BarCutout.spec(Edge.Bottom, 182, 1920, 1200))
        assertEquals("M -1,0 L 1,0 L 1,182 L -1,182 Z", BarCutout.spec(Edge.Top, 182, 1920, 1200))
        assertEquals("@bind_left_cutout M -960,599 L -778,599 L -778,601 L -960,601 Z", BarCutout.spec(Edge.Left, 182, 1920, 1200))
        assertEquals("@bind_right_cutout M 778,599 L 960,599 L 960,601 L 778,601 Z", BarCutout.spec(Edge.Right, 182, 1920, 1200))
        // never deeper than half the panel
        assertTrue(BarCutout.spec(Edge.Bottom, 5000, 1920, 1200).contains("-600"))
        assertTrue(BarCutout.applyCommand("X").contains("--target android --name HearthBarCutout android:string/config_mainBuiltInDisplayCutout 0x03 'X'"))
        assertTrue(BarCutout.isOn("android\n[x] com.android.shell:HearthBarCutout\n"))
        assertFalse(BarCutout.isOn("[ ] com.android.shell:HearthBarCutout"))
    }

    @Test fun eachBarsArea() {
        for (b in BarStyle.entries) {
            val a = BarCutout.area(b, sideLeft = false)
            if (b == BarStyle.Side) assertEquals(BarCutout.Area(Edge.Right, 140), a)
            else { assertEquals("${b.name} is along the bottom", Edge.Bottom, a.edge); assertTrue("${b.name} has a height", a.thickness in 150..320) }
        }
        assertEquals(BarCutout.Area(Edge.Left, 140), BarCutout.area(BarStyle.Side, sideLeft = true))
        assertEquals(182, BarCutout.area(BarStyle.One, false).thickness)
        // the bar's real size on screen wins
        assertEquals(BarCutout.Area(Edge.Bottom, 210), BarCutout.area(BarStyle.Pill, false, 1200 to 210))
        assertEquals(BarCutout.Area(Edge.Left, 150), BarCutout.area(BarStyle.Side, true, 150 to 1920))
        // both sides of the side bar on the stereo (ROTATION_90 and 270), and where it is on the panel
        assertEquals(Edge.Bottom, BarCutout.naturalEdge(Edge.Right, 1)); assertEquals(Edge.Top, BarCutout.naturalEdge(Edge.Left, 1))
        assertEquals(Edge.Top, BarCutout.naturalEdge(Edge.Right, 3)); assertEquals(Edge.Bottom, BarCutout.naturalEdge(Edge.Left, 3))
    }

    @Test fun theSideIsRememberedAndOnlyHeChangesIt() {
        assertFalse(dev.hearthos.truck.data.TruckSettings().sideBarLeft)
        assertTrue(dev.hearthos.truck.data.TruckSettings.from(dev.hearthos.truck.data.TruckSettings(sideBarLeft = true).toJson()).sideBarLeft)
        val bar = File("src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt").readText()
        assertTrue(bar.contains("if (s.sideBarLeft) Gravity.START else Gravity.END"))
        assertTrue(bar.contains("LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS"))
        assertTrue("Hearth Truck's own page goes over the cutout", File("src/main/java/dev/hearthos/truck/MainActivity.kt").readText().contains("LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS"))
        // the cutout is only made or removed by Settings' buttons and the picked bar changing (never by itself)
        val callers = File("src/main/java/dev/hearthos/truck").walkTopDown().filter { it.extension == "kt" && it.readText().contains("BarCutout.apply(") }.map { it.name }.toSet()
        assertEquals(setOf("TruckApp.kt"), callers)
        // the stereo drops the cutout at every restart: made again at start only when he picked Above our bar
        val app = File("src/main/java/dev/hearthos/truck/TruckApp.kt").readText()
        assertTrue(app.contains("if (settings.value.value.appsUnderBar == \"above\" && dev.hearthos.truck.data.BarCutout.state() == false)"))
    }

    @Test fun afterEveryRestartTheStereosBarsStayOff() {
        // the owner, 10:13: "stock stereo 2 bars are back on" after restarts. At start-up with his switch on and the
        // setting found back on, it's set off again and his switch stays on; and our bar coming up (the bar service
        // starts it at power-on) checks again
        assertEquals(StockBars.Startup.Reapply, StockBars.startup(true, "1", true))
        val app = File("src/main/java/dev/hearthos/truck/TruckApp.kt").readText()
        assertTrue(app.substring(app.indexOf("class BootReceiver")).contains("BarService.start("))
        assertTrue(File("src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt").readText().contains("StockBars.reapply(app.filesDir, \"when our bar came up\")"))
    }
}

/** The owner's 10:29 photo: the Console sat letterboxed in its card, and fuel and battery were still blank. */
class ConsoleAndObdTests {
    @Test fun theCardsDisplayLetsAppsFillIt() {
        assertEquals(listOf("cmd", "window", "set-ignore-orientation-request", "true", "-d", "7"), dev.hearthos.truck.maps.LiveMapsService.fillCommand(7))
        val svc = File("src/main/java/dev/hearthos/truck/maps/LiveMapsService.kt").readText()
        assertTrue("made right after the display, before the app starts on it", svc.indexOf("fillCommand(id)") in 0 until svc.indexOf("if (component.isNotBlank()) launch(component)"))
    }

    @Test fun theOwnObdLinkStartsOnceShizukuIsUp() {
        // after a restart Shizuku isn't running yet: our own OBD link failed and never tried again (fuel and battery blank)
        assertTrue(dev.hearthos.truck.data.ownLinkWaitsForShizuku("Needs the stereo's root shell through Shizuku: Shizuku isn't running"))
        assertFalse(dev.hearthos.truck.data.ownLinkWaitsForShizuku("Android's Wi-Fi was turned on, so Hearth Truck let go of its own OBD link (the cloud SIM stops while the stereo is on Wi-Fi)"))
        assertTrue(dev.hearthos.truck.data.ownLinkRetryDue(failedAt = 0, now = 1_000, shizukuJustUp = true))
        assertFalse(dev.hearthos.truck.data.ownLinkRetryDue(failedAt = 0, now = 10_000, shizukuJustUp = false))
        assertTrue(dev.hearthos.truck.data.ownLinkRetryDue(failedAt = 0, now = 30_000, shizukuJustUp = false))
    }
}

/** The 11:37 photos: Above our bar squeezed everything into the left 45 %. Read back on the stereo (cutout-try2/3). */
class CutoutOnThisStereoTests {
    // this stereo: panel 1920 x 1200, turned to ROTATION_270 (3), seen as 1200 x 1920
    private val rot = 3; private val w = 1920; private val h = 1200

    @Test fun theBottomBarsStripIsOnTheBottomAndOnlyAsDeepAsTheBar() {
        val bottom = BarCutout.Area(Edge.Bottom, 182)
        val spec = BarCutout.spec(BarCutout.naturalEdge(bottom.edge, rot), bottom.thickness, w, h)
        assertEquals("@bind_right_cutout M 778,599 L 960,599 L 960,601 L 778,601 Z", spec)
        // what the stereo reported for the same shape 418 px in (bindR): bottom 542 = 960 - 418, so 778 gives 182
        assertEquals(542, 960 - 418)
        // the read-back check: the 11:35 shape (no bind marker) came back as 601 on the right: refused and taken off
        assertTrue(BarCutout.checkInsets(bottom, listOf(0, 0, 601, 0))!!.contains("taken off again"))
        assertEquals(null, BarCutout.checkInsets(bottom, listOf(0, 0, 0, 182)))
        assertEquals(null, BarCutout.checkInsets(bottom, listOf(0, 0, 0, 183)))
        // the side bar's strips: left 140 is the panel's bottom ("@bottom" read back as left 182), right is its top
        assertEquals(Edge.Bottom, BarCutout.naturalEdge(Edge.Left, rot)); assertEquals(Edge.Top, BarCutout.naturalEdge(Edge.Right, rot))
    }

    @Test fun androidsReportIsRead() {
        assertEquals(listOf(0, 0, 0, 542), BarCutout.insets("    mDisplayCutout=DisplayCutout{insets=Rect(0, 0 - 0, 542) waterfall=..."))
        assertEquals(listOf(182, 0, 0, 0), BarCutout.insets("mDisplayCutout=DisplayCutout{insets=Rect(182, 0 - 0, 0)"))
        assertEquals(null, BarCutout.insets("nothing"))
    }

    @Test fun theSafetyNetKeeps70PercentForApps() {
        // seen 1200 x 1920: a bottom strip may be up to 576 px, a side strip up to 360 px
        assertEquals(null, BarCutout.tooBig(BarCutout.Area(Edge.Bottom, 364), 1200, 1920))
        assertTrue(BarCutout.tooBig(BarCutout.Area(Edge.Bottom, 600), 1200, 1920) != null)
        assertEquals(null, BarCutout.tooBig(BarCutout.Area(Edge.Right, 280), 1200, 1920))
        assertTrue(BarCutout.tooBig(BarCutout.Area(Edge.Right, 601), 1200, 1920) != null)
        val src = File("src/main/java/dev/hearthos/truck/data/BarCutout.kt").readText()
        assertTrue("anything but the asked-for strip is taken off at once", src.contains("checkInsets(area, ins)?.let { why -> remove(); return why }"))
    }

    @Test fun bottomAndSideSpaceAreHisAndRemembered() {
        val d = dev.hearthos.truck.data.TruckSettings()
        assertEquals(-1, d.bottomSpacePx); assertEquals(-1, d.sideSpacePx)
        val mine = dev.hearthos.truck.data.TruckSettings.from(dev.hearthos.truck.data.TruckSettings(bottomSpacePx = 200, sideSpacePx = 120).toJson())
        assertEquals(200, mine.bottomSpacePx); assertEquals(120, mine.sideSpacePx)
        // his space wins over the bar's size; -1 is the bar's size
        assertEquals(BarCutout.Area(Edge.Bottom, 200), BarCutout.area(BarStyle.One, false, 1200 to 182, bottomSpace = 200))
        assertEquals(BarCutout.Area(Edge.Bottom, 182), BarCutout.area(BarStyle.One, false, 1200 to 182, bottomSpace = -1))
        assertEquals(BarCutout.Area(Edge.Left, 120), BarCutout.area(BarStyle.Side, true, 140 to 1920, sideSpace = 120))
        assertTrue(dev.hearthos.truck.ui.pages.spaceWords(182, 182, true, "bottom").contains("our bar's own size"))
        // Hearth Truck's own page never pads for the cutout
        assertTrue(File("src/main/java/dev/hearthos/truck/MainActivity.kt").readText().contains("WindowCompat.setDecorFitsSystemWindows(window, false)"))
    }

    @Test fun theaterTakesLaptopAndXboxsPlace() {
        assertEquals("Shows & sites", dev.hearthos.truck.ui.boards.theaterLine(null))
        assertEquals("Continue: Bluey", dev.hearthos.truck.ui.boards.theaterLine("Bluey"))
        val board = File("src/main/java/dev/hearthos/truck/ui/boards/BoardData.kt").readText()
        assertTrue(board.contains("TileItem(\"theater\", \"Theater\"") && !board.contains("TileItem(\"laptop\""))
        assertTrue("Laptop & Xbox stays in Apps", File("src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt").readText().contains("ChipButton(\"Laptop & Xbox\") { go(Page.Laptop) }"))
    }
}

/** The 11:50 photo: the Console's own "Console" title took the top 30 % of the card. */
class ConsoleCropTests {
    @Test fun theTitleSitsAboveTheCard() {
        // read on the stereo: the title TextView 0,70-1160,230 and the Chevy picture (camera_preview) from 230 down
        assertEquals(230, dev.hearthos.truck.ui.boards.consoleTopCrop(320))
        assertEquals(172, dev.hearthos.truck.ui.boards.consoleTopCrop(240))
        val card = File("src/main/java/dev/hearthos/truck/ui/boards/StockStereo.kt").readText()
        // taller by the crop and moved up by it: the picture's bottom stays on the card's bottom
        assertTrue(card.contains("Modifier.requiredSize(maxWidth, maxHeight + cropDp).offset(y = -cropDp / 2)"))
        assertTrue(card.contains("clipToBounds()"))
        assertTrue("touch goes straight to the screen", card.contains("setOnTouchListener { _, ev -> live.touch(ev); true }"))
    }
}
