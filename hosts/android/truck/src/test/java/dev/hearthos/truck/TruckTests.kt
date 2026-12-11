package dev.hearthos.truck

import dev.hearthos.truck.data.CanListen
import dev.hearthos.truck.data.FillUp
import dev.hearthos.truck.data.Obd
import dev.hearthos.truck.data.SafeFile
import dev.hearthos.truck.data.TripMeter
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.Upkeep
import dev.hearthos.truck.data.csvRow
import dev.hearthos.truck.data.due
import dev.hearthos.truck.data.readCsv
import dev.hearthos.truck.data.shownMph
import dev.hearthos.truck.ui.pages.fit
import dev.hearthos.truck.ui.pages.sum
import dev.hearthos.truck.update.isUpdate
import dev.hearthos.truck.update.newer
import dev.hearthos.truck.update.truckTags
import dev.hearthos.truck.update.pick
import dev.hearthos.truck.update.releasesFrom
import dev.hearthos.truck.update.sumFor
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

class ObdTest {
    @Test fun bytesCleansAnswers() {
        assertEquals(listOf(0x41, 0x0D, 0x3C), Obd.bytes("SEARCHING...\r41 0D 3C\r\r>"))
        assertNull(Obd.bytes("NO DATA"))
    }

    @Test fun valuesAreUsUnits() {
        assertEquals(37.28, Obd.value("010D", listOf(0x41, 0x0D, 60))!!, 0.01) // 60 km/h in mph
        assertEquals(2000.0, Obd.value("010C", listOf(0x41, 0x0C, 0x1F, 0x40))!!, 0.01)
        assertEquals(212.0, Obd.value("0105", listOf(0x41, 0x05, 140))!!, 0.01) // 100 °C
        assertEquals(14.2, Obd.value("0142", listOf(0x41, 0x42, 0x37, 0x78))!!, 0.01)
        assertEquals(194.0, Obd.value(Obd.GM_TRANS, listOf(0x62, 0x19, 0x40, 130))!!, 0.01) // 90 °C
        assertNull(Obd.value("010D", listOf(0x41, 0x0C, 60))) // another reading's answer
    }

    @Test fun codesBothLayouts() {
        assertEquals(listOf("P0128"), Obd.codes(listOf(0x43, 0x01, 0x01, 0x28)))
        assertEquals(listOf("P0128"), Obd.codes(listOf(0x43, 0x01, 0x28, 0, 0, 0, 0)))
        assertEquals(listOf("P0420", "C0035"), Obd.codes(listOf(0x43, 0x04, 0x20, 0x40, 0x35)))
        assertTrue(Obd.codes(listOf(0x43, 0x00)).isEmpty())
    }

    @Test fun unknownCodeStillExplained() {
        assertTrue(Obd.meaning("P1234").what.contains("P1234"))
    }
}

class UpdateTest {
    @Test fun versionsCompareByNumber() {
        assertTrue(newer("1.18.10", "1.18.9"))
        assertTrue(newer("1.19.1", "1.18.9"))
        assertFalse(newer("1.18.1", "1.18.1"))
        assertFalse(newer("1.18.2-test", "1.18.2"))
    }

    private val json = """[
      {"tag_name":"truck-1.18.3-test.4","prerelease":true,"draft":false,"body":"test","assets":[{"name":"hearth-truck.apk","browser_download_url":"u3"},{"name":"SHA256SUMS.txt","browser_download_url":"s3"}]},
      {"tag_name":"truck-1.18.2","prerelease":false,"draft":false,"body":"main","assets":[{"name":"hearth-truck.apk","browser_download_url":"u2"}]},
      {"tag_name":"truck-1.18.9","prerelease":false,"draft":true,"body":"","assets":[{"name":"hearth-truck.apk","browser_download_url":"u9"}]},
      {"tag_name":"1.19","prerelease":false,"draft":false,"body":"Hearth OS","assets":[{"name":"Hearth-android.apk","browser_download_url":"os"}]},
      {"tag_name":"truck-1.18.4","prerelease":false,"draft":false,"body":"no apk","assets":[]}
    ]"""

    @Test fun channelsPickTheRightRelease() {
        val rs = releasesFrom(json)
        assertEquals(2, rs.size) // drafts, Hearth OS releases and releases without an APK are left out
        assertEquals("1.18.2", pick(rs, "main")!!.version)
        assertEquals("1.18.3-test.4", pick(rs, "test")!!.version)
        assertNull(pick(rs, "main")!!.sumsUrl) // and so it won't install
    }

    @Test fun testBuildsUpdateByNumber() {
        assertTrue(isUpdate("1.18.1-test.6", "1.18.1", 5))
        assertFalse(isUpdate("1.18.1-test.5", "1.18.1", 5))
        assertFalse(isUpdate("1.18.1", "1.18.1", 5))
        assertTrue(isUpdate("1.18.2", "1.18.1", 9))
        assertFalse(isUpdate("1.18.0-test.99", "1.18.1", 1))
    }

    @Test fun tagsNewestFirst() {
        val json = """[{"ref":"refs/tags/truck-1.18.1-test.5"},{"ref":"refs/tags/truck-1.18.1-test.12"},{"ref":"refs/tags/truck-1.18.2"},{"ref":"refs/tags/v1.18.0"}]"""
        assertEquals(listOf("truck-1.18.2", "truck-1.18.1-test.12", "truck-1.18.1-test.5"), truckTags(json))
    }

    @Test fun checksumLookup() {
        val sums = "ABCDEF  hearth-truck.apk\n123456 *other.apk\n"
        assertEquals("abcdef", sumFor(sums, "hearth-truck.apk"))
        assertEquals("123456", sumFor(sums, "other.apk"))
        assertNull(sumFor(sums, "missing.apk"))
    }
}

class SafeFileTest {
    private fun dir(): File = Files.createTempDirectory("truck").toFile()

    @Test fun mergesAndKeepsBackup() {
        val f = SafeFile(File(dir(), "s.json"))
        assertTrue(f.save(JSONObject().put("a", 1).put("b", 2)).isSuccess)
        assertTrue(f.save(JSONObject().put("b", 3)).isSuccess)
        val l = f.load() as SafeFile.Loaded.Good
        assertEquals(1, l.json.getInt("a"))
        assertEquals(3, l.json.getInt("b"))
        assertTrue(File(f.file.path + ".bak").exists())
    }

    @Test fun neverSavesOverABrokenFile() {
        val d = dir()
        val file = File(d, "s.json").apply { writeText("{broken") }
        val f = SafeFile(file)
        assertTrue(f.load() is SafeFile.Loaded.Broken)
        assertTrue(f.save(JSONObject().put("a", 1)).isFailure)
        assertEquals("{broken", file.readText())
    }

    @Test fun brokenFileKeptAsideWhenBackupUsed() {
        val d = dir()
        val file = File(d, "s.json")
        val f = SafeFile(file)
        f.save(JSONObject().put("a", 1)); f.save(JSONObject().put("a", 2))
        file.writeText("{broken")
        assertTrue((f.load() as SafeFile.Loaded.Good).fromBackup)
        assertTrue(f.save(JSONObject().put("b", 1)).isSuccess)
        assertEquals("{broken", File(file.path + ".broken").readText())
    }

    @Test fun settingsRoundTrip() {
        val s = TruckSettings(look = "zen", updates = "test", paint = "#0E0F11")
        assertEquals(s, TruckSettings.from(s.toJson()))
    }
}

class TripTest {
    @Test fun meterAddsMilesAndGallons() {
        val m = TripMeter()
        m.step(1_000, 60.0, 6.0); m.step(11_000, 60.0, 6.0) // 10 s at 60 mph
        assertEquals(60.0 * 10 / 3600, m.current().miles, 1e-6)
        assertEquals(6.0 * 10 / 3600, m.current().gallons, 1e-6)
    }

    @Test fun gapEndsATrip() {
        val m = TripMeter()
        var t = 1_000L
        repeat(400) { m.step(t, 60.0, 6.0); t += 5_000 } // over 5 miles
        val done = m.step(t + 6 * 60_000, 0.0, 0.0)
        assertTrue(done != null && done.miles > 5)
        assertEquals(0.0, m.current().miles, 1e-9)
    }

    @Test fun tripsSumAndMpg() {
        val s = sum(listOf(dev.hearthos.truck.data.Trip(0, 60_000, 10.0, 1.0), dev.hearthos.truck.data.Trip(60_000, 120_000, 20.0, 2.0)))
        assertEquals(30.0, s.miles, 1e-9)
        assertEquals(10.0, s.mpg!!, 1e-9)
        assertEquals(2L, s.minutes)
    }

    @Test fun upkeepDue() {
        val u = Upkeep("Oil", 7500.0, 40_000.0)
        assertEquals(0.5, u.due(43_750.0)!!.first, 1e-9)
        assertEquals(-500.0, u.due(48_000.0)!!.second, 1e-9)
        assertNull(u.due(null))
        assertNull(Upkeep("Plugs", 97_500.0, null).due(50_000.0))
    }

    @Test fun fillUpHoldsUsUnits() {
        val f = FillUp(0, 30.5, 95.0, 41_000.0)
        assertEquals(3.11, f.dollars / f.gallons, 0.01)
    }
}

class RecordingTest {
    @Test fun namesHaveNoCommas() { dev.hearthos.truck.data.RECORDABLE.forEach { assertFalse(it.second.contains(',')) } }


    @Test fun csvRoundTrip() {
        val text = "seconds,Speed (mph)\n" + csvRow(0.0, listOf(55.0)) + "\n" + csvRow(1.0, listOf(null)) + "\n"
        val (head, cols) = readCsv(text)
        assertEquals(listOf("seconds", "Speed (mph)"), head)
        assertEquals(55.0, cols[1][0]!!, 1e-9)
        assertNull(cols[1][1])
    }

    @Test fun mapFitKeepsPointsInside() {
        val pts = listOf(35.0 to -97.0, 35.01 to -96.99, 35.02 to -97.02)
        val at = fit(pts, 400f, 300f)
        pts.forEach { p -> val o = at(p); assertTrue(o.x in 0f..400f && o.y in 0f..300f) }
    }
}

class StreamTest {
    @Test fun laptopAddresses() {
        assertEquals("192.168.1.20" to 47989, dev.hearthos.truck.stream.addressOf("192.168.1.20"))
        assertEquals("laptop.tail1234.ts.net" to 47989, dev.hearthos.truck.stream.addressOf(" http://laptop.tail1234.ts.net/ "))
        assertEquals("10.0.0.5" to 48000, dev.hearthos.truck.stream.addressOf("10.0.0.5:48000"))
    }

    @Test fun streamFitsATallScreen() {
        // The head unit is tall: the 16:9 picture spans its width, centred top to bottom.
        val f = dev.hearthos.truck.stream.fitFrame(1080, 1920)
        assertEquals(listOf(0, (1920 - 607) / 2, 1080, 607), f.toList())
        // On a wide screen it spans the height.
        val g = dev.hearthos.truck.stream.fitFrame(3000, 1080)
        assertEquals(listOf((3000 - 1920) / 2, 0, 1920, 1080), g.toList())
    }
}

class CanListenTest {
    private fun raise(kind: Int, vararg data: Int): ByteArray {
        val sum = kind + data.size + data.sum()
        return (listOf(0x2E, kind, data.size) + data.toList() + listOf(0xFF - (sum and 0xFF))).map { it.toByte() }.toByteArray()
    }

    @Test fun raiseMessagesAreCutAndListedOnceEachWithTheirChanges() {
        // The owner, Dec 5: listen to the CAN box so it can be decoded. Two kinds of message, one changing, with
        // noise between, split across reads as a serial line delivers them.
        val stream = raise(0x41, 0x02, 0x10) + byteArrayOf(0x00, 0x13) + raise(0x41, 0x02, 0x10) + raise(0x24, 0x80) + raise(0x41, 0x02, 0x11)
        val heard = listOf(CanListen.Heard(0, stream.copyOfRange(0, 5)), CanListen.Heard(40, stream.copyOfRange(5, stream.size)))
        val g = CanListen.guess(heard)
        assertEquals("Raise", g.maker)
        assertEquals(4, g.messages)
        assertEquals(2, g.kinds.size)
        val k41 = g.kinds.first { it.key == "2E 41" }
        assertEquals(3, k41.count)
        assertEquals(listOf("02 02 10", "02 02 11"), k41.payloads)
        assertEquals(2, g.leftover)
        assertTrue(g.words.contains("Raise") && g.words.contains("2 kinds"))
        val r = CanListen.report("/dev/ttyS3", 38400, true, heard, g, "VIKNAN test")
        assertTrue(r.contains("2E 41 ×3") && r.contains("2E 24 ×1") && r.contains("38400 baud"))
    }

    @Test fun aBadChecksumIsNotAMessageAndSilenceIsSaid() {
        val bad = raise(0x41, 0x01).also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() }
        assertNull(CanListen.raiseAt(bad, 0))
        val g = CanListen.guess(listOf(CanListen.Heard(0, bad)))
        assertEquals(0, g.messages)
        assertTrue(g.words.contains("no messages"))
        assertTrue(CanListen.guess(emptyList()).words.startsWith("Nothing came in"))
    }

    @Test fun hiworldFramingIsKnownToo() {
        val body = listOf(0x02, 0x12, 0x01, 0x02) // length (data bytes), kind, data
        val frame = (listOf(0x5A, 0xA5) + body + listOf((body.sum() - 1) and 0xFF)).map { it.toByte() }.toByteArray()
        assertEquals(frame.size, CanListen.hiworldAt(frame + frame, 0))
        val g = CanListen.guess(listOf(CanListen.Heard(0, frame + frame)))
        assertEquals("Hiworld", g.maker)
        assertEquals(2, g.messages)
    }
}

class TruckLogTest {
    @Test fun theReportIsAHearthLogTheServiceTakesWithTheCanBoxPartsAndKeepsItsHeadWhenTrimmed() {
        // The owner, Dec 5: report logs like Hearth OS does. The bug-report service only takes text starting
        // "Hearth logs"; the head unit and CAN box parts stay when a long log is cut to its newest lines.
        val r = dev.hearthos.truck.data.TruckLog.report("1.18.1", "VIKNAN test · Android 14", listOf("The CAN box" to "Serial lines: /dev/ttyS3 readable"))
        assertTrue(r.startsWith("Hearth logs · ") && r.contains("Hearth Truck 1.18.1 (truck)"))
        assertTrue(r.contains("===== The CAN box =====") && r.contains("/dev/ttyS3"))
        val long = r + "x".repeat(10) + "\n" + (1..20000).joinToString("\n") { "line $it" }
        val cut = dev.hearthos.truck.data.TruckLog.trimForSending(long, 50_000)
        assertTrue(cut.length <= 50_000)
        assertTrue(cut.startsWith("Hearth logs") && cut.contains("/dev/ttyS3") && cut.contains("older lines left out") && cut.endsWith("line 20000"))
        assertEquals("What%E2%80%99s up", dev.hearthos.truck.data.TruckLog.headerNote("What’s up"))
    }
}

class HeadUnitTest {
    @Test fun theHeadUnitsCarDataBecomesReadingsInUsUnits() {
        // The owner's head unit (Dec 5 logs) is a ZXW GT7 Pro: its CAN box lines are locked, so the readings come
        // from the head unit's own car service, which keeps them as KSW's carData.
        val json = "{\"carData\":{\"airTemperature\":20.0,\"carDoor\":80,\"distanceUnitType\":0,\"engineTurnS\":1500,\"handbrake\":true,\"speed\":100,\"temperatureUnitType\":0},\"systemMode\":0}"
        val (change, names) = dev.hearthos.truck.data.HeadUnit.readings(json)!!
        val r = dev.hearthos.truck.data.Readings().change()
        assertEquals(62.14, r.speedMph!!, 0.01)
        assertEquals(1500.0, r.rpm!!, 0.01)
        assertEquals(68.0, r.outsideF!!, 0.01)
        assertEquals(true, r.parkingBrake)
        assertEquals(true, r.doors[dev.hearthos.truck.data.Door.FrontLeft]) // 0x50: front left and rear left
        assertEquals(true, r.doors[dev.hearthos.truck.data.Door.RearLeft])
        assertEquals(false, r.doors[dev.hearthos.truck.data.Door.FrontRight])
        assertTrue(names.containsAll(listOf("speed", "rpm", "doors")))
        assertNull(dev.hearthos.truck.data.HeadUnit.readings("{\"systemMode\":0}"))
    }
}

class LatestFileTest {
    @Test fun updatesComeFromTheSmallFileEachReleaseWrites() {
        // The owner, Dec 5: "Couldn't reach GitHub (GitHub said 403)": GitHub's API allows 60 asks an hour, so the
        // app reads the plain file each release writes instead.
        val r = dev.hearthos.truck.update.latestFrom("{\"tag\":\"truck-1.18.1-test.26\",\"version\":\"1.18.1-test.26\",\"test\":true,\"apk\":\"https://x/hearth-truck.apk\",\"sums\":\"https://x/SHA256SUMS.txt\"}")!!
        assertEquals("1.18.1-test.26", r.version)
        assertTrue(r.test)
        assertTrue(dev.hearthos.truck.update.isUpdate(r.version, "1.18.1", 24))
        assertFalse(dev.hearthos.truck.update.isUpdate(r.version, "1.18.1", 26))
        assertNull(dev.hearthos.truck.update.latestFrom("{\"tag\":\"truck-1\"}"))
    }

    // The stereo's CAN app (ZXW, GM parser), with what the owner's truck sent on Dec 6.
    @Test
    fun stereoSpeedRpmAndDoors() {
        val (mph, rpm) = dev.hearthos.truck.data.StereoFeed.speedRpm(byteArrayOf(0x00, 0x02, 0x77))!!
        assertEquals(0.0, mph, 0.01)
        assertEquals(631.0, rpm, 0.01)
        val (mph2, _) = dev.hearthos.truck.data.StereoFeed.speedRpm(byteArrayOf(0x86.toByte(), 0x07, 0xD0.toByte()))!!
        assertEquals(83.3, mph2, 0.1) // 134 km/h
        assertNull(dev.hearthos.truck.data.StereoFeed.speedRpm(byteArrayOf(0x00)))
        val d = dev.hearthos.truck.data.StereoFeed.doors(0x80 or 0x08)
        assertTrue(d.doors[dev.hearthos.truck.data.Door.FrontLeft] == true)
        assertTrue(d.doors[dev.hearthos.truck.data.Door.RearRight] == false)
        assertTrue(d.tailgate)
        assertFalse(d.hood)
        assertTrue(dev.hearthos.truck.data.StereoFeed.doors(0x04).hood)
    }

    // The stereo's dashboard packet, as the owner's truck sent it on Dec 6.
    @Test
    fun stereoDashboardValues() {
        val f = dev.hearthos.truck.data.StereoFeed
        assertEquals(177.0, f.temperatureF("177 °F")!!, 0.01)
        assertNull(f.temperatureF("-40 °F")) // the oil temperature it doesn't report
        assertNull(f.temperatureF("--"))
        assertEquals(212.0, f.temperatureF("100 °C")!!, 0.01)
        assertEquals(23.2, f.pressurePsi("23.2 PSI")!!, 0.01)
        assertEquals(14.5, f.pressurePsi("100 kPa")!!, 0.1)
        assertNull(f.volts("--"))
        assertEquals(41.0, f.temperatureF("5°C")!!, 0.01) // outside, as the stereo writes it
        assertEquals(-4.0, f.temperatureF("-20°C")!!, 0.01)
        assertEquals(41.0, f.temperatureF("41°F")!!, 0.01)
        val (change, names) = f.fromDashboard(
            mapOf("waterTemp" to "176 °F", "transTemp" to "186 °F", "oilPressure" to "23.2 PSI", "oilTemp" to "-40 °F", "batteryVoltage" to "--", "innage" to "--", "outsideTemperature" to "--"),
            mapOf("iOilLife" to 0),
        )
        assertEquals(listOf("coolant", "trans", "oil"), names)
        val r = dev.hearthos.truck.data.Readings(batteryV = 12.5).change()
        assertEquals(176.0, r.coolantF!!, 0.01)
        assertEquals(186.0, r.transF!!, 0.01)
        assertEquals(23.2, r.oilPsi!!, 0.01)
        assertEquals(12.5, r.batteryV!!, 0.01) // an OBD reading isn't wiped by the stereo's "--"
        assertNull(r.oilLifePct)
    }

    // Turn signals, parking sensors and the climate control, as the stereo's GM parser sends them.
    @Test
    fun stereoSignalsSensorsClimate() {
        val f = dev.hearthos.truck.data.StereoFeed
        assertEquals("right", f.signal(128)); assertEquals("left", f.signal(64)); assertEquals("hazards", f.signal(192)); assertEquals("", f.signal(0))
        assertEquals(listOf(0, 1, 7, 0), f.parkRear(byteArrayOf(1, 0, 0, 0, 0, -1, 11, 111, -1)))
        assertNull(f.parkRear(byteArrayOf(1, 2)))
        val c = f.climate(mapOf("bAirOn" to true, "bAcOn" to true, "bFunDirectLevel" to true, "bFunDirectFoot" to true), mapOf("m_byLeftTemp" to "72°F", "m_byRighTemp" to "70°F"), mapOf("byFunStrength" to 3))
        assertTrue(c.on && c.ac)
        assertEquals("Face and feet", c.blowing)
        assertEquals(3, c.fan)
        assertEquals("72°F", c.left)
    }

    // OBD-II extras: readiness, the VIN, freeze frames and more readings.
    @Test
    fun obdExtras() {
        // light on, 1 code; misfire/fuel/components done; catalyst and EVAP supported, EVAP not done (gas engine)
        val r = Obd.readiness(listOf(0x41, 0x01, 0x81, 0x07, 0x05, 0x04))!!
        assertTrue(r.lightOn); assertEquals(1, r.codes)
        assertEquals(listOf("Fuel vapor (EVAP)"), r.notDone)
        assertTrue("Catalyst" in r.done && "Misfire" in r.done)
        assertNull(Obd.readiness(listOf(0x41, 0x0C, 0x10, 0x00)))
        // a CAN VIN answer, frame-numbered, as ELM327 adapters write it
        assertEquals("1GC4YNEY0LF123456", Obd.vin("014\r\n0: 49 02 01 31 47 43\r\n1: 34 59 4E 45 59 30 4C\r\n2: 46 31 32 33 34 35 36"))
        assertNull(Obd.vin("NO DATA"))
        // freeze frame coolant 90 °C (42 05 00 82) reads like a live answer
        assertEquals(194.0, Obd.value("0105", Obd.freezeAsLive(listOf(0x42, 0x05, 0x00, 0x82))!!)!!, 0.01)
        assertEquals(50.0, Obd.value("0104", listOf(0x41, 0x04, 0x80))!!, 0.5)
        assertEquals(62.1, Obd.value("0131", listOf(0x41, 0x31, 0x00, 0x64))!!, 0.1)
        assertEquals("Grille shutters not working right", Obd.meaning("P059F").what)
    }


    // A fill-up is spotted when the fuel jumps while parked; sloshing and driving don't count.
    @Test
    fun fillUpsAreSpotted() {
        val d = dev.hearthos.truck.data.FillUpDetector()
        var t = 0L
        // driving, the gauge sloshing 30–34 %
        for (k in 0 until 20) { assertNull(d.step(t, 30.0 + (k % 3) * 2, 55.0)); t += 30_000 }
        // parked at the pump, filling to 95 %
        for (k in 0 until 4) { assertNull(d.step(t, 31.0, 0.0)); t += 30_000 }
        var got: Double? = null
        for (k in 0 until 6) { got = got ?: d.step(t, 95.0, 0.0); t += 30_000 }
        assertNotNull(got)
        assertTrue(got!! > 50)
        // not twice for the same fill-up
        assertNull(d.step(t, 96.0, 0.0))
        // a trip ends five minutes after nothing comes in
        val m = dev.hearthos.truck.data.TripMeter()
        for (k in 0..6) m.step(1_000L + k * 10_000, 60.0, 2.0)
        assertNull(m.idle(61_000 + 4 * 60_000))
        val done = m.idle(61_000 + 6 * 60_000)!!
        assertEquals(1.0, done.miles, 0.05)
    }

    // The adapter joined privately (its Wi-Fi name and password) is remembered, and older settings files without it still load.
    @Test
    fun privateAdapterWifiIsRemembered() {
        val S = dev.hearthos.truck.data.TruckSettings
        val t = dev.hearthos.truck.data.TruckSettings(obdSsid = "WiFi_OBDII", obdPass = "12345678")
        val back = S.from(t.toJson())
        assertEquals("WiFi_OBDII", back.obdSsid)
        assertEquals("12345678", back.obdPass)
        assertEquals("", S.from(org.json.JSONObject("{\"truck\":\"x\"}")).obdSsid)
    }

    // Bridge results made while offline are kept and sent oldest first (the owner's lost CloudSIM results, Dec 6).
    @Test
    fun bridgeResultsWaitUntilSent() {
        val dir = java.nio.file.Files.createTempDirectory("outbox").toFile()
        val box = dev.hearthos.truck.bridge.Outbox(dir)
        assertNull(box.next())
        box.add("first"); Thread.sleep(5); box.add("second")
        val (f, text) = box.next()!!
        assertEquals("first", text)
        // not sent (offline): still there next time
        assertEquals("first", box.next()!!.second)
        box.sent(f)
        assertEquals("second", box.next()!!.second)
        repeat(dev.hearthos.truck.bridge.Outbox.MAX + 5) { box.add("x$it") }
        assertEquals(dev.hearthos.truck.bridge.Outbox.MAX, box.size)
        // pieces added in the same millisecond keep their order
        val d2 = java.nio.file.Files.createTempDirectory("outbox2").toFile()
        val b2 = dev.hearthos.truck.bridge.Outbox(d2)
        repeat(50) { b2.add("p$it") }
        repeat(50) { val (f2, t2) = b2.next()!!; assertEquals("p$it", t2); b2.sent(f2) }
        // one that won't send goes to the back, so the next can go
        b2.add("stuck"); Thread.sleep(3); b2.add("next")
        val (s, _) = b2.next()!!; b2.later(s)
        assertEquals("next", b2.next()!!.second)
    }

    // A big job result arrives in pieces small enough to reach Claude whole (Dec 8: four parts sent together were cut
    // short by the 600,000-character limit and never arrived).
    @Test
    fun bigBridgeResultsGoInPieces() {
        val B = dev.hearthos.truck.bridge.Bridge
        assertEquals(1, B.pieces("a", "adb ls", "short").size)
        val big = "x".repeat(B.PIECE * 3 + 10)
        val ps = B.pieces("f1", "file /x", big)
        assertEquals(4, ps.size)
        assertTrue(ps.all { it.length < dev.hearthos.truck.data.TruckLog.MAX_SEND })
        assertTrue(ps[1].contains("(part 2 of 4)"))
        val back = ps.joinToString("") { it.substringAfter("=====\n").substringBefore("\n===== end of part") }
        assertEquals(big, back)
        // reports go out spaced, so GitHub files each one (every other piece was lost when sent back to back)
        assertTrue(B.SPACING_MS >= 5_000)
    }

    // The speed shown follows the Gauge / GPS toggle, and falls back to the other when one isn't there.
    @Test
    fun speedFromGaugeOrGps() {
        val r = dev.hearthos.truck.data.Readings(speedMph = 58.0, gpsMph = 60.0)
        assertEquals(58.0, r.shownMph("truck")!!, 0.01)
        assertEquals(60.0, r.shownMph("gps")!!, 0.01)
        assertEquals(60.0, dev.hearthos.truck.data.Readings(gpsMph = 60.0).shownMph("truck")!!, 0.01)
        assertEquals("truck", TruckSettings().speedFrom)
        assertEquals("gps", TruckSettings.from(TruckSettings(speedFrom = "gps").toJson()).speedFrom)
    }

    // Either price box fills the other from the gallons (the owner: "It auto fills the other").
    @Test
    fun priceBoxesFillEachOther() {
        assertEquals("3.250", dev.hearthos.truck.data.otherPrice("65.00", 20.0, true))
        assertEquals("65.00", dev.hearthos.truck.data.otherPrice("3.25", 20.0, false))
        assertEquals("", dev.hearthos.truck.data.otherPrice("abc", 20.0, true))
        assertEquals("", dev.hearthos.truck.data.otherPrice("3.25", null, false))
    }

    // The gauge strip over the map says what's real and "—" for what isn't read.
    @Test
    fun gaugeStripOverTheMap() {
        assertEquals("58 mph   1,543 rpm   183°F", dev.hearthos.truck.data.MapsOverlay.text(dev.hearthos.truck.data.Readings(speedMph = 58.2, rpm = 1543.0, coolantF = 183.4)))
        assertEquals("— mph   — rpm   —°F", dev.hearthos.truck.data.MapsOverlay.text(dev.hearthos.truck.data.Readings()))
        // the Maps page (the gauge strip over Maps) is still there, from Settings › More since the new look's bar
        assertTrue(dev.hearthos.truck.ui.Page.Maps in dev.hearthos.truck.ui.pages.MORE_PAGES)
    }

    // Google Maps' navigation notification becomes the next turn; its other notifications don't.
    @Test
    fun nextTurnFromMaps() {
        val n = dev.hearthos.truck.data.NavListener.turnFrom("Turn right onto Hwy 30", "0.4 mi · 6:12 PM ETA", "Google Maps")!!
        assertEquals("Turn right onto Hwy 30", n.what)
        assertNull(dev.hearthos.truck.data.NavListener.turnFrom("Location sharing is on", "Tap to manage", "Google Maps"))
        assertTrue(dev.hearthos.truck.data.MapsOverlay.text(dev.hearthos.truck.data.Readings(speedMph = 58.0), n).endsWith("Turn right onto Hwy 30 · 0.4 mi"))
    }

    // A job not done yet always runs while the Bridge is on, however often the same list is seen (Dec 6's skipped jobs).
    @Test
    fun bridgeRunsEveryUndoneJob() {
        val b = dev.hearthos.truck.bridge.Bridge
        assertTrue(b.shouldRun("g3", "adb", setOf("g1", "g2"), true))
        assertTrue(b.shouldRun("g3", "adb", setOf("g1", "g2"), true)) // the same list again: still runs
        assertFalse(b.shouldRun("g2", "adb", setOf("g1", "g2"), true))
        assertFalse(b.shouldRun("g3", "adb", emptySet(), false))
        assertTrue(b.shouldRun("s9", "say", emptySet(), false))
    }

    @Test fun bridgeRunsAReusedNameWithANewCommand() {
        // Dec 6: jobs named p1, g5, s4 were skipped because those names had run on Dec 5 with other commands
        val b = dev.hearthos.truck.bridge.Bridge
        val old = b.jobKey("p1", "{\"id\":\"p1\",\"do\":\"adb\",\"cmd\":\"id\"}")
        val new = b.jobKey("p1", "{\"id\":\"p1\",\"do\":\"adb\",\"cmd\":\"settings list global\"}")
        assertTrue(old != new)
        assertFalse(b.shouldRun("p1", "adb", setOf(old), true, old)) // the same job: once only
        assertTrue(b.shouldRun("p1", "adb", setOf(old), true, new)) // same name, new command: runs
        assertFalse(b.shouldRun("p1", "adb", setOf("p1"), true, new)) // done lists from before keep their jobs done
    }

    @Test fun cloudSimMessages() {
        // the owner, Dec 6: keep the cloud SIM on with Wi-Fi; the service takes uc_msg_api protobuf messages
        val C = dev.hearthos.truck.data.CloudSim
        val m = C.keepOnWithWifi(true)
        // msg_id 1004, token 2, config (field 2004) { key 3, value "1" }
        assertEquals("08ec071002a27d050803120131", C.hex(m))
        assertEquals("1=1004 2=2 2004={1=3 2=\"1\"}", C.describe(m))
        assertEquals("1=1006 2=2", C.describe(C.message(C.REQ_UI_CONFIG)))
        assertEquals(C.hex(m), C.hex(C.unhex(C.hex(m))))
    }

    @Test fun rangeFromFuelAndMpg() {
        // board 4 and board 1: miles left = gallons left at this tank's mpg
        val f = { p: Double?, t: Double, m: Double? -> dev.hearthos.truck.data.rangeMiles(p, t, m) }
        assertEquals(318, f(62.0, 36.0, 14.25))
        assertEquals(null, f(null, 36.0, 14.0))
        assertEquals(null, f(50.0, 36.0, null))
        assertEquals(null, f(50.0, 36.0, 0.0))
        assertEquals(0, f(-5.0, 36.0, 14.0))
    }

    @Test fun truckOutlineCallouts() {
        // fit board 2: callouts say only what's read live; the grille shutter code shows by its part
        val f = { r: dev.hearthos.truck.data.Readings, c: List<String> -> dev.hearthos.truck.ui.pages.callouts(r, c) }
        val none = f(dev.hearthos.truck.data.Readings(), emptyList())
        assertEquals("Doors not read yet", none.doors); assertEquals(null, none.doorsOk); assertEquals(null, none.front); assertEquals(null, none.code)
        val r = dev.hearthos.truck.data.Readings(doors = mapOf(dev.hearthos.truck.data.Door.values().first() to false), tailgateOpen = true)
        val c = f(r, listOf("P059F", "P0507"))
        assertEquals("Open: tailgate", c.doors); assertEquals(false, c.doorsOk)
        assertEquals("Grille shutters · P059F +1", c.code)
    }
}
