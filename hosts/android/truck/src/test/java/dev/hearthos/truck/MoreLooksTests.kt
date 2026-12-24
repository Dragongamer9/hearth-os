package dev.hearthos.truck

import dev.hearthos.truck.data.ACCENTS
import dev.hearthos.truck.data.BAR_KEYS
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.BgMode
import dev.hearthos.truck.data.Calm
import dev.hearthos.truck.data.CalmIn
import dev.hearthos.truck.data.ColorChoice
import dev.hearthos.truck.data.DEFAULT_TILES
import dev.hearthos.truck.data.GradeMeter
import dev.hearthos.truck.data.LOOK_LAYOUTS
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.LayoutFilter
import dev.hearthos.truck.data.NO_TRAILER_SENSORS
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.TextSize
import dev.hearthos.truck.data.TileEdit
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.Trip
import dev.hearthos.truck.data.compassPoint
import dev.hearthos.truck.data.drawDark
import dev.hearthos.truck.data.encodeTiles
import dev.hearthos.truck.data.filterLayouts
import dev.hearthos.truck.data.gradeWords
import dev.hearthos.truck.data.mapsSearchUri
import dev.hearthos.truck.data.needsObd
import dev.hearthos.truck.data.parseTiles
import dev.hearthos.truck.data.sevenPinWords
import dev.hearthos.truck.data.tileRows
import dev.hearthos.truck.data.towingMpg
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * The six more layouts, six more bars and Settings › Look (docs/mockups/checklists/hearth-truck-more-layouts.md; the
 * owner, Dec 12: "that's fine, add them all"): every one registered, Stock stereo right before Maps, every one-tap item,
 * honest empty states, the picker lists them all, and the choices are remembered.
 */
class MoreLooksTests {
    private val main = File("src/main/java/dev/hearthos/truck")
    private fun src(p: String) = File(main, p).readText()
    private val newLayouts = listOf(Layout.TowHaul, Layout.Calm, Layout.CoPilot, Layout.Tiles, Layout.Glass, Layout.Trail)
    private val newBars = listOf(BarStyle.Keys, BarStyle.Tabs, BarStyle.Corners, BarStyle.Dock, BarStyle.Glass, BarStyle.Hvac)
    private val boardFun = mapOf(Layout.TowHaul to "TowHaulBoard", Layout.Calm to "CalmBoard", Layout.CoPilot to "CoPilotBoard", Layout.Tiles to "TilesBoard", Layout.Glass to "GlassBoard", Layout.Trail to "TrailBoard")
    private val barFun = mapOf(BarStyle.Keys to "KeysBar", BarStyle.Tabs to "TabsBar", BarStyle.Corners to "CornersBar", BarStyle.Dock to "DockBar", BarStyle.Glass to "GlassBar", BarStyle.Hvac to "HvacBar")

    /** A function's body in a file: from "fun name(" to the next top-level fun (private ones included). */
    private fun body(text: String, name: String): String {
        val from = text.indexOf("fun $name(")
        assertTrue("$name not found", from >= 0)
        val next = Regex("\n(private |internal )?fun ").find(text, from + 10)?.range?.first ?: text.length
        return text.substring(from, next)
    }

    // ---- registered

    @Test fun everyLayoutIsRegisteredOnceAndDrawn() {
        assertEquals(17, Layout.entries.size)
        assertEquals(Layout.entries.size, Layout.entries.map { it.id }.toSet().size)
        assertEquals(Layout.entries.toSet(), LOOK_LAYOUTS.toSet())
        assertEquals(LOOK_LAYOUTS.size, LOOK_LAYOUTS.toSet().size)
        val mainBoard = src("ui/boards/Main.kt")
        for (lay in Layout.entries) assertTrue("${lay.name} has no board", mainBoard.contains("Layout.${lay.name} ->"))
        for (lay in newLayouts) {
            assertTrue("${lay.name} is NEW", lay.isNew)
            assertTrue("${lay.name}'s own bar is one of the six more", BarStyle.of("auto", lay) in newBars)
        }
        assertEquals(newLayouts, filterLayouts(LayoutFilter.New) { false })
        // the order in the picker: Hearth's own, the ten from Dec 11, then the six new
        assertEquals(newLayouts, LOOK_LAYOUTS.drop(11))
    }

    @Test fun everyBarIsRegisteredAndWorksOnPagesAndOverOtherApps() {
        assertEquals(13, BarStyle.entries.size)
        assertEquals(BarStyle.entries.size, BarStyle.entries.map { it.id }.toSet().size)
        val bar = src("ui/bar/Bar.kt")
        val frame = bar.substring(bar.indexOf("fun BarFrame("), bar.indexOf("data class Note("))
        val only = bar.substring(bar.indexOf("fun BarOnly("))
        for (b in newBars) {
            assertTrue("${b.name} has its height from the boards", b.height in 150..250)
            assertTrue("${b.name} on every page", frame.contains("BarStyle.${b.name}"))
            assertTrue("${b.name} over other apps", only.contains("BarStyle.${b.name}"))
            assertTrue("${b.name} is drawn", src("ui/bar/NewBars.kt").contains("fun ${barFun.getValue(b)}("))
        }
        assertEquals(mapOf(BarStyle.Keys to 250, BarStyle.Tabs to 180, BarStyle.Corners to 150, BarStyle.Dock to 170, BarStyle.Glass to 170, BarStyle.Hvac to 230), newBars.associateWith { it.height })
        // over other apps a panel can't open above the bar: its page opens instead
        val nb = src("ui/bar/NewBars.kt")
        val ask = body(nb, "asker")
        assertTrue(ask.contains("LocalOverlay.current") && ask.contains("ctl.openClimate()") && ask.contains("ctl.recents()") && ask.contains("ctl.music()"))
    }

    // ---- Stock stereo right before Maps (the owner, Dec 12)

    @Test fun everyBarHasStockRightBeforeMaps() {
        val nb = src("ui/bar/NewBars.kt")
        for (b in newBars) {
            val f = body(nb, barFun.getValue(b))
            // the Stock key itself (holding Home opens the Chevy screen too since Dec 12, so look at the last one before Maps)
            val maps = f.indexOf("ctl.maps"); val stock = f.lastIndexOf("ctl.stock", maps)
            assertTrue("${b.name} has Stock stereo", stock >= 0)
            assertTrue("${b.name} has Maps", maps >= 0)
            assertTrue("${b.name}: Stock stereo comes right before Maps", stock < maps)
            assertFalse("${b.name}: nothing between Stock and Maps", f.substring(stock, maps).contains("ctl.music") || f.substring(stock, maps).contains("ctl.home"))
        }
        for ((b, keys) in BAR_KEYS) assertEquals("${b.name}'s keys", keys.indexOf("stock") + 1, keys.indexOf("maps"))
    }

    @Test fun everyLayoutHasStockRightBeforeMaps() {
        val nl = src("ui/boards/NewLayouts.kt")
        for (lay in newLayouts) {
            val f = body(nl, boardFun.getValue(lay)) + if (lay == Layout.Tiles) body(nl, "Tile") else ""
            if (lay == Layout.Calm) {
                // Calm has no map card: its Stereo sentence comes right before the Road (Maps) one
                assertEquals(Calm.LINES.indexOf("Stereo") + 1, Calm.LINES.indexOf("Road"))
                assertTrue(f.indexOf("line(624, \"Stereo\"") in 0 until f.indexOf("line(782, \"Road\""))
                continue
            }
            assertTrue("${lay.name} has the map with Stock stereo right before it", f.contains("MapsCard("))
            assertFalse("${lay.name}'s map keeps its Stock stereo strip", Regex("MapsCard\\([^\\n]*stock = false").containsMatchIn(f))
        }
        // the button rows: Stock stereo, then Maps
        for (lay in listOf(Layout.TowHaul to "Btn(", Layout.Trail to "Tb(")) {
            val f = body(nl, boardFun.getValue(lay.first))
            assertTrue("${lay.first.name}: Stock stereo button before Maps", f.indexOf("${lay.second}24, ") < f.indexOf("\"Maps\") { openMapsApp"))
            assertTrue(f.substring(f.indexOf("${lay.second}24, ")).startsWith("${lay.second}24, " + if (lay.first == Layout.TowHaul) "180, \"radio\"" else "\"radio\""))
        }
    }

    // ---- every one-tap item

    @Test fun everyLayoutHasEveryOneTapItem() {
        val nl = src("ui/boards/NewLayouts.kt")
        for (lay in newLayouts) {
            val f = body(nl, boardFun.getValue(lay)) + if (lay == Layout.Tiles) body(nl, "Tile") else ""
            val ownBar = body(src("ui/bar/NewBars.kt"), barFun.getValue(BarStyle.of("auto", lay)))
            fun has(what: String, vararg any: String) = assertTrue("${lay.name} has $what", any.any { f.contains(it) })
            has("speed", "speedMph")
            has("fuel %", "fuelPct", "Calm.fuel(")
            has("range", "rangeMi", "rangeMiles(")
            has("Fueling up", "FuelUpButton(")
            has("Maps", "openMapsApp(", "MapsCard(")
            has("what's playing", "nowPlaying()")
            has("the stock stereo", "openStock(")
            has("doors", "anyDoorOpen", "openWords(")
            has("tire pressures", "Wheel.FrontLeft")
            has("battery", "batteryV")
            has("trip", "Page.Trip")
            has("Settings", "openAllSettings(")
            // climate on the layout or on its own bar
            assertTrue("${lay.name} has the climate", f.contains("ctl.press(") || f.contains("ctl.openClimate") || ownBar.contains("ClimateKey.DriverUp"))
            // Home, Back, Open apps from its own bar (Split corners' Apps opens its Open apps panel)
            for (k in listOf("ctl.home", "ctl.back")) assertTrue("${lay.name}'s bar has $k", ownBar.contains(k))
            assertTrue("${lay.name}'s bar has Open apps", ownBar.contains("ctl.recents") || ownBar.contains("ask(if (panel == \"apps\") null else \"apps\")"))
        }
    }

    // ---- honest: never a made-up number

    @Test fun whatTheTruckCantGiveSaysSo() {
        assertEquals("— (needs the OBD adapter)", needsObd(null, "psi"))
        assertEquals("42 psi", needsObd(42.0, "psi"))
        assertEquals("— (not read)" to null, sevenPinWords(null))
        assertEquals("Connected" to true, sevenPinWords(true))
        assertEquals("-- %", gradeWords(null))
        assertEquals("+6 %", gradeWords(6.2))
        assertEquals("−3 %", gradeWords(-3.4))
        assertNull(towingMpg(emptyList()))
        assertNull("trips without a trailer aren't towing", towingMpg(listOf(Trip(0, 1, 100.0, 7.0))))
        assertEquals(10.0, towingMpg(listOf(Trip(0, 1, 100.0, 10.0, "Camper"), Trip(2, 3, 100.0, 5.0)))!!, 0.001)
        val tow = body(src("ui/boards/NewLayouts.kt"), "TowHaulBoard")
        // the trailer's tires keep their spots with "--" and a reason; the brake gain says why and sets nothing
        assertTrue(tow.contains("NO_TRAILER_SENSORS") && tow.contains("NO_TRAILER_SENSORS_WHY"))
        assertTrue(tow.contains("Psi(x, y, \"--\", \"TRAILER\", false, false, noSensor)"))
        assertTrue(tow.contains("BRAKE_GAIN_WHY"))
        val gain = tow.substring(tow.indexOf("val gainWhy"), tow.indexOf("row({ go(Page.Truck) }, { Text(\"Coolant\""))
        assertFalse("the brake gain controls nothing", gain.contains("ctl.") || gain.contains("settings.change"))
        assertTrue(NO_TRAILER_SENSORS.isNotBlank())
    }

    @Test fun calmSaysOnlyWhatItKnows() {
        val none = CalmIn(null, null, null, null, null, true, null, null, null, null, false, emptyList(), listOf(null, null, null, null), null, "--", "--", "--", null, false, 0.0, 0, null, emptyList(), null, 6, "Saturday")
        assertEquals("The fuel level isn't read yet.", Calm.fuel(none))
        assertEquals("No directions running.", Calm.road(none))
        assertEquals("Nothing playing.", Calm.music(none))
        assertEquals("Doors not read yet.", Calm.truck(none))
        assertEquals("The climate isn't read yet.", Calm.cabin(none))
        assertEquals("No miles yet today.", Calm.today(none))
        assertEquals("Nothing needs you right now.", Calm.status(none))
        assertEquals("Saturday morning · all quiet", Calm.headline(none))
        for (line in listOf(Calm.fuel(none), Calm.truck(none), Calm.cabin(none), Calm.today(none))) assertFalse("no number made up: $line", line.any { it.isDigit() })
        val full = none.copy(
            speedMph = 54.0, gear = "D", rpm = 1640.0, fuelPct = 62.0, rangeMi = 214, turnWhat = "Turn right onto US-75 N in 2.4 miles", turnDetail = "Home by 6:12",
            title = "Long Way Home", artist = "The Rivermen", doorsKnown = true, tires = listOf(60.0, 60.0, 80.0, 80.0), batteryV = 14.1,
            driverT = "72°", passengerT = "74°", fan = "3", air = "Face + feet", climateRead = true, milesToday = 86.4, minutesToday = 102, mpgToday = 15.8, outsideF = 38.0,
        )
        assertEquals("62 %, about 214 miles left.", Calm.fuel(full))
        assertEquals("Turn right onto US-75 N in 2.4 miles. Home by 6:12.", Calm.road(full))
        assertEquals("Long Way Home — The Rivermen", Calm.music(full))
        assertEquals("All good. Doors shut. Tires 60, 60, 80, 80 psi. Battery 14.1 V.", Calm.truck(full))
        assertEquals("72° for you, 74° passenger. Fan 3, face and feet.", Calm.cabin(full))
        assertEquals("86.4 miles in 1 h 42 min, 15.8 mpg.", Calm.today(full))
        assertEquals("in Drive · 1,640 rpm", Calm.speedUnder(full))
        assertEquals("Saturday morning · 38 °F outside · all quiet", Calm.headline(full))
        assertEquals("62 %. Set the tank size for miles left.", Calm.fuel(full.copy(rangeMi = null, tankSet = false)))
        // a warning moves to the top
        assertEquals("Coolant 236 °F", Calm.status(full.copy(warnings = listOf("Coolant 236 °F"))))
    }

    @Test fun gradeAndCompassComeFromTheGps() {
        val g = GradeMeter()
        assertNull(g.add(0.0, 1000.0))
        assertNull("not enough road yet", g.add(300.0, 1018.0))
        val v = g.add(300.0, 1036.0)!!
        assertEquals(6.0, v, 0.01)
        assertNull("no altitude: nothing new", GradeMeter().add(500.0, null))
        assertEquals("NW", compassPoint(312.0))
        assertEquals("N", compassPoint(359.0))
        assertEquals("E", compassPoint(91.0))
        assertTrue(mapsSearchUri("truck stop").startsWith("geo:0,0?q=truck"))
    }

    // ---- the picker lists them all, and the choices are remembered

    @Test fun thePickerListsEveryLayoutBarAccentAndChoice() {
        val page = src("ui/pages/StylePage.kt")
        val look = page.substring(page.indexOf("fun StylePage("))
        assertTrue(look.contains("LOOK_LAYOUTS") && look.contains("filterLayouts(") && look.contains("BarStyle.entries.chunked(3)"))
        assertTrue(look.contains("lay.isNew") && look.contains("\"NEW\""))
        assertTrue(look.contains("ACCENTS.forEach") && look.contains("\"Your own…\""))
        assertTrue(look.contains("BgMode.entries") && look.contains("TextSize.entries"))
        assertTrue("hold for a bigger preview", look.contains("onLongClick = { big = lay }"))
        assertEquals(8, ACCENTS.size)
        assertEquals(listOf("Dark", "Light", "Day & night"), BgMode.entries.map { it.words })
        assertEquals(listOf("A", "A+", "A++"), TextSize.entries.map { it.words })
    }

    @Test fun choicesAreRememberedAndNeverChangeByThemselves() {
        val d = Files.createTempDirectory("looks").toFile()
        val a = SettingsStore(d)
        assertTrue(a.change { copy(layout = "trail", bar = "corners", colors = ColorChoice.Accent(0xFFE0322B.toInt()).encode(), background = "dark", textSize = "a+", tiles = "maps:m,speed:s") })
        val b = SettingsStore(d).value.value // a restart
        assertEquals("trail", b.layout); assertEquals("corners", b.bar); assertEquals("dark", b.background); assertEquals("a+", b.textSize); assertEquals("maps:m,speed:s", b.tiles)
        assertEquals(ColorChoice.Accent(0xFFE0322B.toInt()), ColorChoice.parse(b.colors))
        // a file from before these settings: nothing changes by itself
        val old = TruckSettings.from(JSONObject("""{"layout":"rugged","bar":"slim","colors":"preset:rail"}"""))
        assertEquals("rugged", old.layout); assertEquals("slim", old.bar); assertEquals("preset:rail", old.colors)
        assertEquals("daynight", old.background); assertEquals("a", old.textSize); assertEquals("", old.tiles)
        assertEquals(TextSize.Normal, TextSize.of(old.textSize))
        // Day & night: a light layout is drawn dark only at night; a dark layout stays dark
        assertFalse(drawDark(BgMode.DayNight, ownIsLight = true, night = false))
        assertTrue(drawDark(BgMode.DayNight, ownIsLight = true, night = true))
        assertTrue(drawDark(BgMode.DayNight, ownIsLight = false, night = false))
        assertFalse(drawDark(BgMode.Light, ownIsLight = false, night = true))
        assertTrue(drawDark(BgMode.Dark, ownIsLight = true, night = false))
        assertEquals(ColorChoice.Style, ColorChoice.parse("accent:nonsense"))
    }

    @Test fun tilesMoveResizeComeOffAndGoBack() {
        val pages = parseTiles("")
        assertEquals(3, pages.size)
        assertEquals(DEFAULT_TILES, encodeTiles(pages))
        // page 1 as the mockup draws it: speed and fuel, maps and music, four small widgets, four app icons
        assertEquals(listOf(listOf("speed", "fuel"), listOf("maps", "music"), listOf("climate", "tires", "doors", "battery"), listOf("trip", "stock", "codes", "settings")), tileRows(pages[0]).map { r -> r.map { it.id } })
        val moved = TileEdit.move(pages, 0, 0, 1)
        assertEquals(listOf("fuel", "speed"), moved[0].take(2).map { it.id })
        val resized = TileEdit.resize(pages, 0, 0)
        assertEquals("s", resized[0][0].size)
        val off = TileEdit.remove(pages, 0, 0)
        assertTrue("speed" in TileEdit.missing(off))
        val back = TileEdit.add(off, 1, "speed")
        assertEquals("speed", back[1].last().id)
        assertEquals(back, parseTiles(encodeTiles(back)))
        // nonsense and repeats are dropped, never a crash
        assertEquals(listOf("maps"), parseTiles("maps:l,maps:m,rocket:s").flatten().map { it.id })
        assertEquals("l", parseTiles("maps:huge").flatten()[0].size)
    }
}
