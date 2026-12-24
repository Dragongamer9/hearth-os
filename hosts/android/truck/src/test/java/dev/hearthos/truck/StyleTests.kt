package dev.hearthos.truck

import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.Climate
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.data.ColorChoice
import dev.hearthos.truck.data.Colors5
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.Sun
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.argbToHsv
import dev.hearthos.truck.data.hexOf
import dev.hearthos.truck.data.hsvToArgb
import dev.hearthos.truck.data.lit
import dev.hearthos.truck.data.parseHex
import dev.hearthos.truck.data.tempWords
import dev.hearthos.truck.ui.boards.left
import dev.hearthos.truck.ui.boards.parts
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** The new look's style and colors (docs/mockups/checklists/hearth-truck-new-look.md). */
class StyleTest {
    private fun dir(): File = Files.createTempDirectory("style").toFile()

    @Test fun layoutBarAndColorsAreRememberedAcrossRestarts() {
        val d = dir()
        val a = SettingsStore(d)
        assertTrue(a.change { copy(layout = "cockpit", bar = "pill", colors = "preset:rail", hideStereoBars = false, cardOrder = "music:half,maps:wide") })
        val b = SettingsStore(d) // a restart: read from the file again
        assertEquals("cockpit", b.value.value.layout)
        assertEquals("pill", b.value.value.bar)
        assertEquals("preset:rail", b.value.value.colors)
        assertFalse(b.value.value.hideStereoBars)
        assertEquals("music:half,maps:wide", b.value.value.cardOrder)
    }

    @Test fun newSettingsStartAsTheNewLookWithTheStereoBarsHidden() {
        val s = TruckSettings()
        assertEquals("hearth", s.layout)
        assertEquals("auto", s.bar)
        assertEquals("", s.colors)
        assertTrue(s.hideStereoBars)
    }

    @Test fun anOldLookCarriesOnAsAColorPresetWithoutChanging() {
        // a settings file from before the new look, where he picked Cabin
        val old = TruckSettings.from(JSONObject("""{"look":"cabin","speakWarnings":false}"""))
        assertEquals("preset:cabin", old.colors)
        assertEquals("cabin", old.look)
        assertEquals(ColorChoice.Preset("cabin"), ColorChoice.parse(old.colors))
        assertFalse(old.speakWarnings)
        // and the file isn't rewritten by itself: changing something else keeps the look as it was
        val d = dir()
        File(d, "settings.json").writeText("""{"look":"aurora"}""")
        val st = SettingsStore(d)
        assertEquals("preset:aurora", st.value.value.colors)
        assertTrue(st.change { copy(speakWarnings = false) })
        val again = SettingsStore(d)
        assertEquals("preset:aurora", again.value.value.colors)
        assertEquals("aurora", again.value.value.look)
        // he never picked a look: the layout's own colors
        assertEquals("", TruckSettings.from(JSONObject("""{"speakWarnings":true}""")).colors)
        // colors he picked later win over the old look
        assertEquals("", TruckSettings.from(JSONObject("""{"look":"zen","colors":""}""")).colors)
        assertEquals("preset:rail", TruckSettings.from(JSONObject("""{"look":"zen","colors":"preset:rail"}""")).colors)
    }

    @Test fun layoutsAndBars() {
        assertEquals(Layout.Drive, Layout.of("nonsense"))
        assertEquals(Layout.Cockpit, Layout.of("cockpit"))
        assertEquals(BarStyle.One, BarStyle.of("auto", Layout.Drive))
        assertEquals(BarStyle.Curved, BarStyle.of("auto", Layout.Orbit))
        assertEquals(BarStyle.Side, BarStyle.of("auto", Layout.Rail))
        assertEquals(BarStyle.Knobs, BarStyle.of("auto", Layout.Lanes))
        assertEquals(BarStyle.Pill, BarStyle.of("auto", Layout.Outrun))
        assertEquals(BarStyle.Slim, BarStyle.of("auto", Layout.Rugged))
        assertEquals(BarStyle.Pill, BarStyle.of("pill", Layout.Drive))
        assertEquals(17, Layout.entries.size)
        assertEquals(13, BarStyle.entries.size)
        assertEquals(BarStyle.Hearth, BarStyle.of("auto", Layout.Hearth))
        assertEquals(BarStyle.Keys, BarStyle.of("auto", Layout.TowHaul))
        assertEquals(BarStyle.Hvac, BarStyle.of("auto", Layout.Trail))
        assertEquals(Layout.entries.size, Layout.entries.map { it.id }.toSet().size)
    }

    @Test fun hexColorsAreReadAndWritten() {
        assertEquals(0xFF6FE8FF.toInt(), parseHex("#6fe8ff"))
        assertEquals(0xFF6FE8FF.toInt(), parseHex("6FE8FF"))
        assertEquals(0xFFAABBCC.toInt(), parseHex("#abc"))
        assertEquals(0x80112233.toInt(), parseHex("#80112233"))
        assertEquals(0xFF000000.toInt(), parseHex(" #000000 "))
        assertNull(parseHex("#12345"))
        assertNull(parseHex("zzzzzz"))
        assertNull(parseHex(""))
        assertNull(parseHex(null))
        assertEquals("#6FE8FF", hexOf(0xFF6FE8FF.toInt()))
        assertEquals("#000000", hexOf(0xFF000000.toInt()))
    }

    @Test fun colorChoicesSaveAndRestore() {
        val c = Colors5(0xFF6FE8FF.toInt(), 0xFF070B22.toInt(), 0xFF141A3A.toInt(), 0xFFEAF2FF.toInt(), 0xFFFF8A3D.toInt())
        val custom = ColorChoice.Custom("aurora", c)
        assertEquals("custom:aurora|#6FE8FF|#070B22|#141A3A|#EAF2FF|#FF8A3D", custom.encode())
        assertEquals(custom, ColorChoice.parse(custom.encode()))
        assertEquals(ColorChoice.Preset("rail"), ColorChoice.parse("preset:rail"))
        assertEquals(ColorChoice.Style, ColorChoice.parse(""))
        assertEquals(ColorChoice.Style, ColorChoice.parse(null))
        // a damaged value is the layout's own colors (never a crash)
        assertEquals(ColorChoice.Style, ColorChoice.parse("custom:aurora|#nothex|#070B22|#141A3A|#EAF2FF|#FF8A3D"))
        assertEquals(ColorChoice.Style, ColorChoice.parse("custom:aurora|#6FE8FF"))
        assertEquals(ColorChoice.Style, ColorChoice.parse("preset:"))
        assertEquals(c.copy(text = 0xFF000000.toInt()), c.with(3, 0xFF000000.toInt()))
        // saved through the settings file and read back
        val d = dir()
        assertTrue(SettingsStore(d).change { copy(colors = custom.encode()) })
        assertEquals(custom, ColorChoice.parse(SettingsStore(d).value.value.colors))
    }

    @Test fun theColorWheelRoundTrips() {
        for (argb in listOf(0xFFFF0000.toInt(), 0xFF6FE8FF.toInt(), 0xFFC6FF3D.toInt(), 0xFF808080.toInt(), 0xFF000000.toInt())) {
            val h = argbToHsv(argb)
            assertEquals(hexOf(argb), hexOf(hsvToArgb(h[0], h[1], h[2])))
        }
        assertEquals("#00FF00", hexOf(hsvToArgb(120f, 1f, 1f)))
    }

    @Test fun climateCodesAreTheStereosGmKeys() {
        // only what the owner's truck has (Dec 11): no AUTO, MAX A/C, SYNC code, seats, ECO or outside air
        val want = mapOf(
            ClimateKey.Power to 1, ClimateKey.DriverDown to 2, ClimateKey.DriverUp to 3, ClimateKey.PassengerDown to 4, ClimateKey.PassengerUp to 5,
            ClimateKey.Face to 7, ClimateKey.Feet to 8, ClimateKey.FanDown to 9, ClimateKey.FanUp to 10, ClimateKey.FrontDefrost to 6,
            ClimateKey.MaxDefrost to 19, ClimateKey.RearDefrost to 20, ClimateKey.Ac to 23, ClimateKey.Recirculate to 25,
            ClimateKey.WindshieldFeet to 32, ClimateKey.FaceFeet to 33, ClimateKey.ModeUp to 37, ClimateKey.ModeDown to 38,
        )
        assertEquals(ClimateKey.entries.toSet(), want.keys)
        want.forEach { (k, code) -> assertEquals(k.name, code, k.code); assertEquals(k, ClimateKey.byCode(code)) }
        for (gone in listOf(16, 21, 24, 11, 12, 13, 14, 28, 35, 18)) assertNull("code $gone isn't sent", ClimateKey.byCode(gone))
        assertEquals("UI_NUM_CHWY_UI4_NAVI_sendCarAirKey", ClimateKey.ACTION)
        assertEquals("CAN_KEY_CODE", ClimateKey.EXTRA)
        // the air directions and front defrost aren't proven on the truck yet
        assertEquals(setOf(ClimateKey.Face, ClimateKey.Feet, ClimateKey.FaceFeet, ClimateKey.WindshieldFeet, ClimateKey.FrontDefrost), ClimateKey.entries.filter { !it.tried }.toSet())
        assertTrue(ClimateKey.FanUp.repeats && ClimateKey.DriverUp.repeats && !ClimateKey.Ac.repeats)
    }

    @Test fun buttonsAreLitFromTheTrucksRealClimate() {
        val c = Climate(on = true, ac = true, auto = false, fan = 3, left = "82°F", right = "82°F", recirculate = false, defrost = false, blowing = "Face and feet", maxDefrost = true)
        assertEquals(true, ClimateKey.Ac.lit(c))
        assertEquals(true, ClimateKey.MaxDefrost.lit(c))
        assertEquals(false, ClimateKey.FrontDefrost.lit(c))
        assertEquals(true, ClimateKey.FaceFeet.lit(c))
        assertEquals(false, ClimateKey.Face.lit(c))
        assertEquals(false, ClimateKey.Recirculate.lit(c))
        assertEquals(true, ClimateKey.FrontDefrost.lit(c.copy(blowing = "Windshield")))
        assertEquals(dev.hearthos.truck.data.AirMode.FaceFeet, dev.hearthos.truck.data.AirMode.of(c))
        assertNull(dev.hearthos.truck.data.AirMode.of(null))
        assertNull(ClimateKey.Ac.lit(null))
        assertEquals("82°", tempWords("82°F"))
        assertEquals("LO", tempWords("LO"))
        assertEquals("--", tempWords(""))
        assertEquals("--", tempWords(null))
    }

    /** A pretend truck: MODE steps round the five directions; some codes do nothing (as on the owner's truck). */
    private class FakeTruck(var climate: Climate, val works: Set<Int>) {
        val order = listOf("Face", "Face and feet", "Feet", "Windshield and feet", "Windshield")
        val sent = mutableListOf<Int>()
        fun press(code: Int) {
            sent += code
            if (code !in works) return
            climate = when (code) {
                37 -> climate.copy(blowing = order[(order.indexOf(climate.blowing) + 1) % order.size])
                7 -> climate.copy(blowing = "Face"); 8 -> climate.copy(blowing = "Feet")
                5 -> climate.copy(right = "${dev.hearthos.truck.data.tempNumber(climate.right)!! + 1}°F")
                4 -> climate.copy(right = "${dev.hearthos.truck.data.tempNumber(climate.right)!! - 1}°F")
                else -> climate
            }
        }
    }

    private val base = Climate(on = true, ac = true, auto = false, fan = 3, left = "82°F", right = "78°F", recirculate = false, defrost = false, blowing = "Face")

    @Test fun anAirDirectionUsesItsCodeWhenItWorks() {
        val t = FakeTruck(base, setOf(8, 37))
        val o = dev.hearthos.truck.data.driveAirMode(dev.hearthos.truck.data.AirMode.Feet, { t.climate }, t::press)
        assertTrue(o.ok); assertEquals(listOf(8), t.sent)
    }

    @Test fun anAirDirectionStepsModeWhenItsCodeDoesNothing() {
        val t = FakeTruck(base, setOf(37))
        val o = dev.hearthos.truck.data.driveAirMode(dev.hearthos.truck.data.AirMode.Windshield, { t.climate }, t::press)
        assertTrue(o.words, o.ok)
        assertEquals("Windshield", t.climate.blowing)
        assertEquals(listOf(6, 37, 37, 37, 37), t.sent) // its own code once, then MODE until the truck shows it
    }

    @Test fun anAirDirectionStopsWhenNothingChanges() {
        val t = FakeTruck(base, emptySet())
        val o = dev.hearthos.truck.data.driveAirMode(dev.hearthos.truck.data.AirMode.Feet, { t.climate }, t::press)
        assertFalse(o.ok)
        assertEquals(listOf(8, 37), t.sent) // one MODE press that changed nothing: stopped, never blind repeats
    }

    @Test fun theLitDirectionIsLeftAlone() {
        val t = FakeTruck(base, setOf(7, 8, 37))
        assertTrue(dev.hearthos.truck.data.driveAirMode(dev.hearthos.truck.data.AirMode.Face, { t.climate }, t::press).ok)
        assertTrue(t.sent.isEmpty())
    }

    @Test fun hearthsSyncStepsThePassengerToTheDriver() {
        val t = FakeTruck(base, setOf(4, 5))
        val o = dev.hearthos.truck.data.matchPassenger({ t.climate }, t::press)
        assertTrue(o.words, o.ok)
        assertEquals("82°F", t.climate.right)
        assertEquals(List(4) { 5 }, t.sent)
        assertFalse(16 in t.sent) // the truck has no SYNC: code 16 is never sent
        // stops when the passenger's doesn't move; nothing when one isn't a number
        val stuck = FakeTruck(base, emptySet())
        assertFalse(dev.hearthos.truck.data.matchPassenger({ stuck.climate }, stuck::press).ok)
        assertEquals(1, stuck.sent.size)
        val lo = FakeTruck(base.copy(left = "LO"), setOf(4, 5))
        assertFalse(dev.hearthos.truck.data.matchPassenger({ lo.climate }, lo::press).ok)
        assertTrue(lo.sent.isEmpty())
    }

    @Test fun cardsKeepTheirOrderAndSize() {
        val d = dev.hearthos.truck.data.parseCards("")
        assertEquals(listOf("maps", "speed", "music", "truck", "engine", "fuel", "warnings", "pc"), d.map { it.id })
        assertEquals("wide", d[0].size)
        val mine = dev.hearthos.truck.data.parseCards("music:wide:tall,nonsense:half,maps:huge,music:third,clock:third")
        assertEquals(listOf(dev.hearthos.truck.data.CardSpot("music", "wide", true), dev.hearthos.truck.data.CardSpot("maps", "half"), dev.hearthos.truck.data.CardSpot("clock", "third")), mine)
        assertEquals("music:wide:tall,maps:half,clock:third", dev.hearthos.truck.data.encodeCards(mine))
        // packed in rows of six sixths, as the mockup: wide | half half | half half | third third third
        assertEquals(listOf(1, 2, 2, 3), dev.hearthos.truck.data.cardRows(d).map { it.size })
        // saved and read back
        val dir = dir()
        assertTrue(SettingsStore(dir).change { copy(cardOrder = dev.hearthos.truck.data.encodeCards(mine)) })
        assertEquals(mine, dev.hearthos.truck.data.parseCards(SettingsStore(dir).value.value.cardOrder))
    }

    @Test fun darkerAtNightKnowsWhenTheSunIsDown() {
        val texas = 32.7 to -97.3
        // Dec 11, 2026: 00:30 UTC on the 12th is 6:30 pm in Texas (after sunset); 18:00 UTC is noon
        assertTrue(Sun.isNight(texas, 1_797_035_400_000L, 18))
        assertFalse(Sun.isNight(texas, 1_797_012_000_000L, 12))
        // without a GPS fix: 7 pm to 7 am
        assertTrue(Sun.isNight(null, 0L, 22))
        assertFalse(Sun.isNight(null, 0L, 13))
    }
}

/** Stage 2 of the new look: the next turn, the music card's times. */
class BoardsTest {
    @Test fun theNextTurnSplitsIntoDistanceAndRoad() {
        val a = dev.hearthos.truck.data.NextTurn("0.4 mi", "Turn right onto US-287 N", "Google Maps")
        assertEquals("0.4 mi" to "Turn right onto US-287 N", a.parts())
        assertFalse(a.left())
        val b = dev.hearthos.truck.data.NextTurn("Turn left onto Main St", "0.2 mi · 6:12 PM", "Waze")
        assertEquals("0.2 mi" to "Turn left onto Main St", b.parts())
        assertTrue(b.left())
    }

    @Test fun musicTimes() {
        assertEquals("1:41", dev.hearthos.truck.data.mmss(101_000))
        assertEquals("0:00", dev.hearthos.truck.data.mmss(-5))
        val n = dev.hearthos.truck.data.NowPlaying("p", "Spotify", "Long Way Home", "The Open Road Band", null, true, 100_000, 242_000, 1_000, 1f)
        assertEquals(103_000L, n.position(4_000))
        assertEquals(100_000L, n.copy(playing = false).position(4_000))
        assertEquals(242_000L, n.position(1_000_000))
    }
}

/** The owner's truck model: what's open and what's lit, sent to it as JSON. */
class TruckModelTest {
    @Test fun lampsAndOpenPartsAreSentFromTheRealReadings() {
        val r = dev.hearthos.truck.data.Readings(lowBeams = true, turnSignal = "left", tailgateOpen = true, doors = mapOf(dev.hearthos.truck.data.Door.FrontLeft to true))
        val j = JSONObject(dev.hearthos.truck.ui.pages.openState(r, "#F2F2EE"))
        assertTrue(j.getBoolean("low"))
        assertEquals("left", j.getString("signal"))
        assertTrue(j.getBoolean("fl"))
        assertFalse(j.getBoolean("fr"))
        assertTrue(j.getBoolean("tail"))
        assertFalse(j.getBoolean("brake")) // no brake reading yet: never lit as a guess
        assertEquals("#F2F2EE", j.getString("paint"))
        // nothing read: everything off
        val none = JSONObject(dev.hearthos.truck.ui.pages.openState(dev.hearthos.truck.data.Readings()))
        assertFalse(none.getBoolean("low")); assertEquals("", none.getString("signal")); assertFalse(none.has("paint"))
    }

    @Test fun theModelIsTheOwnersAndHasEveryLamp() {
        val glb = java.io.File("src/main/assets/truck/truck.glb")
        assertTrue("truck.glb is in the app's assets", glb.isFile)
        val b = glb.readBytes()
        val len = java.nio.ByteBuffer.wrap(b, 12, 4).order(java.nio.ByteOrder.LITTLE_ENDIAN).int
        val names = JSONObject(String(b, 20, len)).getJSONArray("materials").let { a -> (0 until a.length()).map { a.getJSONObject(it).getString("name") } }
        for (m in listOf("paint", "glass", "trim", "headlight_left", "headlight_right", "taillight_left", "taillight_right", "turn_signal_front_left", "turn_signal_front_right", "turn_signal_rear_left", "turn_signal_rear_right", "brake_light"))
            assertTrue("material $m", m in names)
    }
}
