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
import dev.hearthos.truck.data.cardOrder
import dev.hearthos.truck.data.hexOf
import dev.hearthos.truck.data.hsvToArgb
import dev.hearthos.truck.data.lit
import dev.hearthos.truck.data.parseHex
import dev.hearthos.truck.data.tempWords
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
        assertTrue(a.change { copy(layout = "cockpit", bar = "pill", colors = "preset:rail", hideStereoBars = false, cardOrder = "music,maps") })
        val b = SettingsStore(d) // a restart: read from the file again
        assertEquals("cockpit", b.value.value.layout)
        assertEquals("pill", b.value.value.bar)
        assertEquals("preset:rail", b.value.value.colors)
        assertFalse(b.value.value.hideStereoBars)
        assertEquals("music,maps", b.value.value.cardOrder)
    }

    @Test fun newSettingsStartAsTheNewLookWithTheStereoBarsHidden() {
        val s = TruckSettings()
        assertEquals("drive", s.layout)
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
        assertEquals(10, Layout.entries.size)
        assertEquals(6, BarStyle.entries.size)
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
        val want = mapOf(
            ClimateKey.Power to 1, ClimateKey.DriverDown to 2, ClimateKey.DriverUp to 3, ClimateKey.PassengerDown to 4, ClimateKey.PassengerUp to 5,
            ClimateKey.Face to 7, ClimateKey.Feet to 8, ClimateKey.FanDown to 9, ClimateKey.FanUp to 10,
            ClimateKey.DriverSeatHeat to 11, ClimateKey.DriverSeatCool to 12, ClimateKey.PassengerSeatHeat to 13, ClimateKey.PassengerSeatCool to 14,
            ClimateKey.Sync to 16, ClimateKey.FrontDefrost to 18, ClimateKey.MaxDefrost to 19, ClimateKey.RearDefrost to 20, ClimateKey.Auto to 21,
            ClimateKey.Ac to 23, ClimateKey.MaxAc to 24, ClimateKey.Recirculate to 25, ClimateKey.Eco to 28, ClimateKey.WindshieldFeet to 32,
            ClimateKey.FaceFeet to 33, ClimateKey.OutsideAir to 35, ClimateKey.ModeUp to 37, ClimateKey.ModeDown to 38,
        )
        assertEquals(ClimateKey.entries.toSet(), want.keys)
        want.forEach { (k, code) -> assertEquals(k.name, code, k.code); assertEquals(k, ClimateKey.byCode(code)) }
        assertEquals("UI_NUM_CHWY_UI4_NAVI_sendCarAirKey", ClimateKey.ACTION)
        assertEquals("CAN_KEY_CODE", ClimateKey.EXTRA)
        // the two codes that differ between the stereo's GM pages aren't tried on the truck yet
        assertEquals(setOf(ClimateKey.FrontDefrost, ClimateKey.FaceFeet), ClimateKey.entries.filter { !it.tried }.toSet())
        assertTrue(ClimateKey.FanUp.repeats && ClimateKey.DriverUp.repeats && !ClimateKey.Ac.repeats)
    }

    @Test fun buttonsAreLitFromTheTrucksRealClimate() {
        val c = Climate(on = true, ac = true, auto = false, fan = 3, left = "82°F", right = "82°F", recirculate = false, defrost = true, blowing = "Face and feet", seatHeatLeft = 2, sync = true)
        assertEquals(true, ClimateKey.Ac.lit(c))
        assertEquals(false, ClimateKey.MaxAc.lit(c))
        assertEquals(true, ClimateKey.FrontDefrost.lit(c))
        assertEquals(true, ClimateKey.FaceFeet.lit(c))
        assertEquals(false, ClimateKey.Face.lit(c))
        assertEquals(true, ClimateKey.DriverSeatHeat.lit(c))
        assertEquals(false, ClimateKey.PassengerSeatHeat.lit(c))
        assertEquals(true, ClimateKey.Sync.lit(c))
        assertEquals(true, ClimateKey.OutsideAir.lit(c))
        assertEquals(false, ClimateKey.Recirculate.lit(c))
        // not read yet: nothing is lit, and that's said as "not known" (null), never a guess
        assertNull(ClimateKey.Ac.lit(null))
        assertEquals("82°", tempWords("82°F"))
        assertEquals("LO", tempWords("LO"))
        assertEquals("--", tempWords(""))
        assertEquals("--", tempWords(null))
    }

    @Test fun cardsKeepTheirOrder() {
        assertEquals(listOf("music", "maps", "speed", "truck", "readings", "warnings", "tiles", "switches"), cardOrder("music,maps,nonsense,music"))
        assertEquals(dev.hearthos.truck.data.CARD_IDS, cardOrder(""))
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
