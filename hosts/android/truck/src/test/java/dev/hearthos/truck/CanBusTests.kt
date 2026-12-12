package dev.hearthos.truck

import dev.hearthos.truck.data.BoxAsk
import dev.hearthos.truck.data.CanBox
import dev.hearthos.truck.data.CanListen
import dev.hearthos.truck.data.CanBus
import dev.hearthos.truck.data.Slcan
import dev.hearthos.truck.data.Dbc
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.Elm
import dev.hearthos.truck.data.GmCan
import dev.hearthos.truck.data.GmTires
import dev.hearthos.truck.data.Obd
import dev.hearthos.truck.data.Pids
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSignals
import dev.hearthos.truck.data.Wheel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Reading everything through the CAN bus: opendbc's GM file decoding real-looking frames (made with cantools from the
 * same file), the ELM's monitor lines (BUFFER FULL, NO DATA, CAN ERROR …), the readings asked by number, and the
 * red flag that Hearth Truck never sends anything that writes, clears, actuates or unlocks.
 */
class CanBusTests {
    private fun f(hex: String) = hex.split(' ').filter { it.isNotEmpty() }.map { it.toInt(16).toByte() }.toByteArray()
    private fun apply(id: Int, hex: String, r: Readings = Readings()): Readings = GmCan.toReadings(id, f(hex))!!.first.invoke(r)

    @Test fun theGmFileLoads() {
        val db = Dbc.gm
        assertTrue("opendbc's GM file has its 49 messages", db.size >= 45)
        assertEquals("ECMEngineStatus", db[0x0C9]?.name)
        assertEquals("EBCMWheelSpdFront", db[0x348]?.name)
        val rpm = db[0x0C9]!!.signals.first { it.name == "EngineRPM" }
        assertEquals(15, rpm.start); assertEquals(16, rpm.length); assertFalse(rpm.intel); assertEquals(0.25, rpm.factor, 0.0)
        assertEquals("D", db[0x135]!!.signals.first { it.name == "PRNDL" }.values[2])
        assertTrue("the licence travels with it", Dbc::class.java.classLoader!!.getResource("opendbc/LICENSE.txt") != null)
    }

    // Frames below were made with cantools from the same DBC file (reference encoder), so these check the decoder.
    @Test fun engineStatus() {
        val r = apply(0x0C9, "00 09 DC 00 21 01 00 00")
        assertEquals(631.0, r.rpm!!, 0.01)
        assertEquals(12.94, r.throttlePct!!, 0.01)
        assertEquals(true, r.brakePressed)
    }

    @Test fun speedIsMph() = assertEquals(74.0, apply(0x3E9, "1C E8 00 00 1C E8 00 00").speedMph!!, 0.001)

    @Test fun wheelSpeedsInMph() {
        var r = apply(0x348, "0C 8F 06 48 00")
        r = apply(0x34A, "0C 8F 06 48 0A", r)
        assertEquals(99.9865 * 0.621371, r.wheelMph[Wheel.FrontLeft]!!, 0.01)
        assertEquals(50.0088 * 0.621371, r.wheelMph[Wheel.FrontRight]!!, 0.01)
        assertEquals(4, r.wheelMph.size)
        val words = GmCan.decodeAll(0x34A, f("0C 8F 06 48 0A")).associateBy { it.key }
        assertEquals("Forward", words["EBCMWheelSpdRear.RLWheelDir"]!!.text)
        assertEquals("Reverse", words["EBCMWheelSpdRear.RRWheelDir"]!!.text)
        assertEquals("mph", words["EBCMWheelSpdRear.RLWheelSpd"]!!.unit)
    }

    @Test fun steeringIsSigned() = assertEquals(-45.5, apply(0x1E5, "00 FD 28 0F FD 00 00 00").steeringDeg!!, 0.001)

    @Test fun doorsAndBelts() {
        val r = apply(0x12A, "00 12 80 00 00 00 00 00")
        assertEquals(true, r.doors[Door.FrontLeft]); assertEquals(false, r.doors[Door.FrontRight])
        assertEquals(false, r.doors[Door.RearLeft]); assertEquals(true, r.doors[Door.RearRight])
        assertEquals(true, r.driverBelt); assertEquals(false, r.passengerBelt)
    }

    @Test fun gearCoolantSignalsPower() {
        assertEquals("D", apply(0x135, "02 00 00 00 00 00 00 00").gear)
        assertEquals("D", apply(0x1F5, "00 00 00 04 00 00 09 00").gear)
        assertEquals(194.0, apply(0x4C1, "00 00 82 00 00 00 00 00").coolantF!!, 0.01)
        val t = apply(0x140, "80 00 04")
        assertEquals("left", t.turnSignal); assertEquals(true, t.highBeams)
        val p = apply(0x1F1, "02 00 00 00 10 00 00 00")
        assertEquals("Run", p.powerMode); assertEquals(true, p.parkingBrake)
        val c = apply(0x3D1, "00 00 06 8A 80 00 00 00")
        assertEquals(true, c.cruiseOn); assertEquals(104.625 * 0.621371, c.cruiseSetMph!!, 0.01)
        assertEquals(-1.61 / 9.80665, apply(0x1E9, "4F D8 00 00 00 00 00 00").lateralG!!, 0.001)
        assertEquals(50.0, apply(0x1A1, "00 00 00 00 00 00 7F").pedalPct!!, 0.01)
        assertEquals(true, apply(0x0F1, "02 28 00 00 00 00").brakePressed)
    }

    @Test fun shortFramesDecodeNothingWrong() {
        // a 2-byte frame for a message whose signal sits in byte 3: no value, not a made-up one
        assertNull(Dbc.gm[0x4C1]!!.signals.first().value(f("00 00")))
        assertTrue(GmCan.decodeAll(0x7FF, f("00")).isEmpty())
    }

    @Test fun heardFramesFeedTheReadingsAsOBDSniff() {
        TruckData.clear(); CanBus.clear()
        CanBus.heard(listOf(0x3E9 to f("1C E8 00 00 1C E8 00 00"), 0x3E9 to f("1D 4C 00 00 1D 4C 00 00"), 0x123 to f("01 02")), 500)
        val r = TruckData.readings.value
        assertEquals(75.0, r.speedMph!!, 0.001)
        assertEquals(Source.CanSniff, r.from["speed"])
        val fr = CanBus.frames.value
        assertEquals(2, fr[0x3E9]!!.count); assertEquals(1, fr[0x3E9]!!.changes); assertEquals(4.0, fr[0x3E9]!!.perSecond, 0.001)
        assertEquals("", fr[0x123]!!.name)
        assertTrue(CanBus.report().contains("123 (not in opendbc)"))
        val row = TruckSignals.rows(r).first { it.words == "Speed" }
        assertEquals("75 mph", row.value); assertEquals("OBD sniff", row.source)
        assertEquals("not read yet", TruckSignals.rows(r).first { it.words == "Oil life" }.value)
    }

    // ---- the ELM's monitor lines ----

    @Test fun monitorLines() {
        assertEquals(0x0C9, (Elm.line("0C9 00 09 DC 00 21 01 00 00") as Elm.Line.Frame).id)
        val noSpaces = Elm.line("0C90009DC0021010000") as Elm.Line.Frame
        assertEquals(0x0C9, noSpaces.id); assertEquals(8, noSpaces.data.size)
        val withLen = Elm.line("3E9 8 1C E8 00 00 1C E8 00 00") as Elm.Line.Frame
        assertEquals(8, withLen.data.size); assertEquals(0x1C.toByte(), withLen.data[0])
        val ext = Elm.line("18 DA F1 10 03 41 0D 00") as Elm.Line.Frame
        assertTrue(ext.extended); assertEquals(0x18DAF110, ext.id)
        assertEquals(0x1E5, (Elm.line("1E5 00 FD 28 0F FD 00 00 00 <RX ERROR") as Elm.Line.Frame).id)
        assertEquals(Elm.Line.BufferFull, Elm.line("BUFFER FULL"))
        assertEquals(Elm.Line.NoData, Elm.line("NO DATA"))
        assertEquals(Elm.Line.CanError, Elm.line("CAN ERROR"))
        assertEquals(Elm.Line.Stopped, Elm.line("STOPPED"))
        assertEquals(Elm.Line.Unknown, Elm.line("?"))
        assertEquals(Elm.Line.Other, Elm.line("SEARCHING..."))
        assertEquals(Elm.Line.Other, Elm.line("0C9 00 GG"))
    }

    @Test fun aWindowWithOverruns() {
        val w = Elm.window("0C9 00 09 DC 00 21 01 00 00\r3E9 1C E8 00 00 1C E8 00 00\rBUFFER FULL\r\r>")
        assertEquals(2, w.frames.size); assertEquals(1, w.bufferFull); assertFalse(w.unknown)
        val bad = Elm.window("?\r\r")
        assertTrue(bad.unknown); assertTrue(bad.frames.isEmpty())
        assertEquals(2, Elm.window("CAN ERROR\rCAN ERROR\r").canErrors)
        assertTrue(Elm.window("NO DATA\r").noData)
    }

    @Test fun listeningInTurn() {
        val known = listOf(0x0C9, 0x3E9, 0x1E5, 0x100, 0x200, 0x300, 0x400, 0x500, 0x600)
        val a = Elm.plan(known, 0, 2); val b = Elm.plan(known, 1, 2); val c = Elm.plan(known, 2, 2)
        assertTrue(a.containsAll(listOf(0x0C9, 0x3E9, 0x1E5)))
        assertEquals(listOf(0x100, 0x200), a.drop(3)); assertEquals(listOf(0x300, 0x400), b.drop(3)); assertEquals(listOf(0x500, 0x600), c.drop(3))
        // every id gets its turn
        val seen = (0 until 10).flatMap { Elm.plan(known, it, 2) }.toSet()
        assertEquals(known.toSet(), seen)
        assertTrue(Elm.isStn("STN2120 v5.6.19")); assertFalse(Elm.isStn("?"))
    }

    // ---- asked by number ----

    @Test fun supportedPids() {
        // 41 00 BE 3F A8 13: 01, 03–07, 0B–10 …, 20 (next block) set
        val s = Pids.supported(listOf(0x41, 0x00, 0xBE, 0x3F, 0xA8, 0x13))
        assertTrue(0x01 in s); assertFalse(0x02 in s); assertTrue(0x0C in s); assertTrue(0x0D in s); assertTrue(0x20 in s)
        assertTrue(Pids.supported(listOf(0x7F, 0x01, 0x12)).isEmpty())
    }

    @Test fun gmAndStandardDecoding() {
        val trans = Pids.GM.first { it.command == "221940" }
        assertEquals(176.0, Pids.decode(trans, listOf(0x62, 0x19, 0x40, 0x78))!!, 0.01)
        assertNull("another PID's answer isn't this one", Pids.decode(trans, listOf(0x62, 0x19, 0x41, 0x78)))
        assertNull("a refusal (7F 22 31) isn't a value", Pids.decode(trans, Obd.bytes("7F 22 31")))
        assertNull(Pids.decode(trans, Obd.bytes("NO DATA")))
        val baro = Pids.STANDARD.first { it.command == "0133" }
        assertEquals(29.53, Pids.decode(baro, listOf(0x41, 0x33, 100))!!, 0.01)
        val maf = Pids.STANDARD.first { it.command == "0110" }
        assertEquals(1000 / 100.0 * 0.132277, Pids.decode(maf, listOf(0x41, 0x10, 0x03, 0xE8))!!, 0.0001)
        assertNull("not plausible: 255 rpm·4 garbage", Pids.decode(Pids.STANDARD.first { it.command == "010C" }, listOf(0x41, 0x0C, 0xFF, 0xFF)))
    }

    // ---- RED FLAG: never write ----

    @Test fun neverWrites() {
        for (bad in listOf("04", "14FF00", "2E1940FF", "2F1234030", "2701", "3101FF00", "1002", "1101", "2802", "8502", "AE01", "3400", "3B90", "ATBRD23", "ATMA0", "ATSH7E8", "ATSH000", "STPX", "ATCAF0\rATSH7E0", "ATPP0CSV00"))
            assertNotNull("must refuse $bad", Elm.refuse(bad))
        assertNull("clearing only when the owner pressed Clear", Elm.refuse("04", ownerClear = true))
        assertNotNull("even then, only plain 04", Elm.refuse("14FF00", ownerClear = true))
        for (ok in listOf("ATZ", "ATMA", "ATCRA0C9", "ATCRA", "ATAR", "ATCSM1", "ATH1", "ATS0", "ATCAF0", "ATSP6", "ATDPN", "ATI", "STI", "STMA", "STFAC", "STFAP0C9,7FF", "010C", "0100", "03", "07", "0A", "0902", "020200", "221940", "ATSH7E2"))
            assertNull("may send $ok", Elm.refuse(ok))
    }

    @Test fun everyCommandTheAppHasPassesTheReadOnlyRule() {
        val all = Obd.init() + Obd.POLL.map { it.first } + Obd.FREEZE.map { it.first } + listOf(Obd.READINESS, Obd.VIN, Obd.GM_TRANS) +
            Pids.STANDARD.map { it.command } + Pids.GM.map { it.command }
        all.forEach { assertNull("$it must be a read", Elm.refuse(it)) }
        // the link's own literal commands (ask(…, "X")), straight from its source
        val src = File("src/main/java/dev/hearthos/truck/data/ObdLink.kt").readText()
        val literals = Regex("""ask\([^"\n)]*"([^"$%]+)"""").findAll(src).map { it.groupValues[1] }.toList() +
            Regex("""listOf\(("AT[^)]*)\)""").findAll(src).flatMap { m -> Regex(""""([^"]+)"""").findAll(m.groupValues[1]).map { it.groupValues[1] } }.toList()
        assertTrue(literals.size > 10)
        literals.forEach { c -> assertNull("ObdLink sends $c", Elm.refuse(c, ownerClear = c == "04")) }
        assertTrue("04 is only sent from clearCodes, with the owner's press", src.contains("ask(i, o, \"04\", ownerClear = true)"))
        assertEquals(1, Regex("""ownerClear = true""").findAll(src).count())
    }

    // ---- the CAN box's own stream (no OBD port) ----

    /** A Raise message: 2E kind len data… checksum (0xFF − (kind + len + data)). */
    private fun raise(kind: Int, vararg d: Int): ByteArray {
        val sum = kind + d.size + d.sum()
        return (listOf(0x2E, kind, d.size) + d.toList() + listOf((0xFF - (sum and 0xFF)) and 0xFF)).map { it.toByte() }.toByteArray()
    }

    @Test fun boxMessagesAreCutAndChecked() {
        val two = raise(0x14, 0x02, 0x77) + raise(0x0B, 0x04, 0xA0)
        val m = CanBox.messages(two)
        assertEquals(listOf(0x14, 0x0B), m.map { it.first })
        assertEquals(2, m[0].second.size)
        val bad = raise(0x14, 0x02, 0x77).also { it[it.size - 1] = 0 }
        // a wrong checksum: still taken when it's the only message (the event center may drop checksums) …
        assertEquals(1, CanBox.messages(bad).size)
        // … but noise isn't a message
        assertTrue(CanBox.messages(byteArrayOf(0x01, 0x02, 0x03)).isEmpty())
    }

    @Test fun boxValuesLikeTheStereosOwnCode() {
        fun r(kind: Int, vararg d: Int) = CanBox.toReadings(kind, d.map { it.toByte() }.toByteArray())!!.first.invoke(Readings())
        assertEquals(631.0, r(0x14, 0x02, 0x77).rpm!!, 0.0)
        assertEquals(74.0 * 0.621371, r(0x0B, 0x04, 0xA0).speedMph!!, 0.001) // 0x04A0 / 16 = 74 km/h
        assertEquals("right", r(0x15, 0x40).turnSignal); assertEquals("left", r(0x15, 0x80).turnSignal); assertEquals("hazards", r(0x15, 0x20).turnSignal); assertEquals("", r(0x15, 0x00).turnSignal)
        val d = r(0x24, 0x40 or 0x20 or 0x08, 0x80)
        assertEquals(true, d.doors[Door.FrontLeft]); assertEquals(false, d.doors[Door.FrontRight]); assertEquals(true, d.doors[Door.RearRight])
        assertEquals(true, d.tailgateOpen); assertEquals(true, d.hoodOpen)
        assertEquals(41.0, r(0x31, 0, 0, 5).outsideF!!, 0.01); assertEquals(23.0, r(0x31, 0, 0, 0x85).outsideF!!, 0.01)
        // the owner's truck idling (Dec 6 stereo log): oil 23.2 PSI, coolant 177 °F, transmission 186 °F, oil temp not reported
        val dash = r(0x36, 0x00, 0xE8, 0x00, 0x7E, 0x79)
        assertEquals(23.2, dash.oilPsi!!, 0.001); assertEquals(186.8, dash.transF!!, 0.01); assertEquals(177.8, dash.coolantF!!, 0.01)
        assertNull("raw 0 oil temp is 'not reported', never -40 °F", dash.oilTempF)
        assertNull("all 'none' gives nothing", CanBox.toReadings(0x36, byteArrayOf(-1, -1, -1, -1, -1)))
        assertEquals(listOf(0, 3, 7, 7), r(0x22, 0, 3, 7, 9).parkRear)
        assertEquals(-390, CanBox.steeringRaw(byteArrayOf(0x7A, 0xFE.toByte())))
        assertNull("an unknown kind is kept raw, never guessed", CanBox.toReadings(0x77, byteArrayOf(1, 2)))
    }

    @Test fun boxStreamFeedsReadingsAndTheList() {
        TruckData.clear()
        CanBox.took(raise(0x14, 0x02, 0x77) + raise(0x77, 0x01, 0x02))
        assertEquals(631.0, TruckData.readings.value.rpm!!, 0.0)
        assertEquals(Source.CanBox, TruckData.readings.value.from["rpm"])
        assertTrue(CanBox.heard.value)
        assertEquals("Not known yet", CanBox.kinds.value[0x77]!!.words)
        assertTrue(CanBox.report().contains("0x77 Not known yet"))
        assertEquals("CAN box", TruckSignals.rows(TruckData.readings.value).first { it.words == "Engine rpm" }.source)
    }

    // ---- the USB CAN adapter (slcan) ----

    @Test fun slcanLines() {
        val f = Slcan.line("t0C9800 09 DC 00 21 01 00 00".replace(" ", "")) as Slcan.Line.Frame
        assertEquals(0x0C9, f.id); assertEquals(8, f.data.size); assertEquals(0x09.toByte(), f.data[1])
        val withTime = Slcan.line("t3E921CE81A2B") as Slcan.Line.Frame // 2 bytes then a 4-digit time
        assertEquals(2, withTime.data.size)
        val ext = Slcan.line("T18DAF110203410D") as Slcan.Line.Frame
        assertTrue(ext.extended); assertEquals(0x18DAF110, ext.id)
        assertEquals(0, (Slcan.line("r1230") as Slcan.Line.Frame).data.size)
        assertEquals(Slcan.Line.Ok, Slcan.line(""))
        assertEquals(Slcan.Line.Error, Slcan.line("\u0007"))
        assertEquals(Slcan.Line.Other, Slcan.line("t0C99"))
        assertEquals(Slcan.Line.Other, Slcan.line("t0C92ZZ00"))
        val buf = StringBuilder()
        assertEquals(listOf("t0C9100"), Slcan.split(buf, "t0C9100\rt3E9"))
        assertEquals(listOf("t3E9100", "\u0007"), Slcan.split(buf, "100\r\u0007"))
        assertEquals("S6", Slcan.speedCommand(500_000)); assertNull(Slcan.speedCommand(33_333))
    }

    @Test fun slcanNeverWrites() {
        for (ok in listOf("C", "S6", "S0", "L", "Z0", "V", "v", "N", "F")) assertNull("may send $ok", Slcan.refuse(ok))
        for (bad in listOf("O", "t0C9100", "T18DAF1100", "r1230", "R18DAF1100", "s031C", "S9", "M00000000", "W2", "X1"))
            assertNotNull("must refuse $bad", Slcan.refuse(bad))
        val src = File("src/main/java/dev/hearthos/truck/data/Slcan.kt").readText()
        assertTrue("opens listen-only", src.contains("listOf(\"C\", sCmd, \"Z0\", \"L\")"))
        assertFalse("never opens normally", Regex("""send\([^)]*"O""").containsMatchIn(src))
    }


    /** The owner's truck idling, Dec 11 10:17 (bridge job can-all1: MCU_MSG_CAN_ALL_INFO reaches Hearth Truck). */
    @Test fun realBoxFramesFromTheOwnersTruck() {
        fun hx(h: String) = h.split(' ').map { it.toInt(16).toByte() }.toByteArray()
        TruckData.clear()
        // the event center puts A5 before the message and one byte after it
        CanBox.took(hx("A5 2E 14 02 02 2B BC 25"))
        assertEquals(555.0, TruckData.readings.value.rpm!!, 0.0)
        CanBox.took(hx("A5 2E 36 07 01 00 00 7F 7B 00 00 C7 20"))
        val r = TruckData.readings.value
        assertEquals(25.6, r.oilPsi!!, 0.001)
        assertEquals(188.6, r.transF!!, 0.01)
        assertEquals(181.4, r.coolantF!!, 0.01)
        assertNull("oil temp isn't reported on his truck (raw 0)", r.oilTempF)
        CanBox.took(hx("A5 2E 24 03 00 04 80 54 24"))
        assertEquals(false, TruckData.readings.value.doors[Door.FrontLeft]); assertEquals(false, TruckData.readings.value.hoodOpen)
        CanBox.took(hx("A5 2E 30 10 38 33 62 4D 5F 73 5F 36 4C 32 36 30 38 31 35 20 9C 17"))
        assertEquals("83bM_s_6L260815", CanBox.version.value)
        assertEquals(listOf(0x29), CanBox.messages(hx("A5 2E 29 04 00 00 00 00 D2 23")).map { it.first })
    }


    // ---- asking the box (its data request only) ----

    @Test fun boxRequestFraming() {
        // the CAN app's own start-up request for the doors (0x24): 2E 90 01 24 cs, cs = (90+01+24) xor FF = 4A
        assertEquals(listOf(0x2E, 0x90, 0x01, 0x24, 0x4A), BoxAsk.request(0x24).map { it.toInt() and 0xFF })
        assertEquals(listOf(0x0D, 0x08, 0x2E, 0x90, 0x01, 0x36, 0x38), BoxAsk.wrapped(0x36).map { it.toInt() and 0xFF })
        // the same checksum rule the box's own messages use (0xFF − sum)
        val r = BoxAsk.request(0x30)
        assertEquals(0xFF - ((0x90 + 0x01 + 0x30) and 0xFF), r[4].toInt() and 0xFF)
        assertNotNull(CanListen.raiseAt(r, 0))
    }

    @Test fun boxAskOnlyEverSendsTheDataRequest() {
        for (k in BoxAsk.ASKABLE) assertNull("may ask for 0x%02X".format(k), BoxAsk.refuse(BoxAsk.wrapped(k)))
        fun b(vararg x: Int) = x.map { it.toByte() }.toByteArray()
        // climate key (2E E0 02 code press), a wrong checksum, another command, a kind not on the list, unwrapped
        assertNotNull(BoxAsk.refuse(b(0x0D, 0x08, 0x2E, 0xE0, 0x02, 0x01, 0x01, 0x1B)))
        assertNotNull(BoxAsk.refuse(b(0x0D, 0x08, 0x2E, 0x90, 0x01, 0x24, 0x00)))
        assertNotNull(BoxAsk.refuse(b(0x0D, 0x08, 0x2E, 0x91, 0x01, 0x24, 0x49)))
        assertNotNull(BoxAsk.refuse(BoxAsk.wrapped(0x7F)))
        assertNotNull(BoxAsk.refuse(BoxAsk.request(0x24)))
        assertNotNull(BoxAsk.refuse(b(0x0D, 0x08, 0xFF)))
        val src = File("src/main/java/dev/hearthos/truck/data/BoxAsk.kt").readText()
        assertEquals("one transact, and it's sendCanbusData", 1, Regex("""\.transact\(""").findAll(src).count())
        assertTrue(src.contains("b.transact(SEND_CANBUS_DATA, data, reply, 0)"))
        assertTrue("the guard runs before sending", src.indexOf("refuse(bytes)?.let") < src.indexOf("b.transact("))
    }

    @Test fun askingInTurn() {
        // first every kind once, then only the ones that answered
        assertEquals(BoxAsk.ASKABLE.min(), BoxAsk.next(0, emptySet(), emptySet()))
        val all = BoxAsk.ASKABLE
        assertEquals(0x24, BoxAsk.next(0, setOf(0x24, 0x36), all)); assertEquals(0x36, BoxAsk.next(1, setOf(0x24, 0x36), all))
        assertNull(BoxAsk.next(0, emptySet(), all))
    }

    @Test fun askedAnswersAreMarked() {
        TruckData.clear()
        // nothing asked: the box's own message stays "CAN box"
        CanBox.took(raise(0x31, 0, 0, 5))
        assertEquals(Source.CanBox, TruckData.readings.value.from["outside"])
        assertFalse(BoxAsk.isAnswer(0x60))
    }


    // ---- tire pressures from the body module (OBD (GM)) ----

    @Test fun tireReadsFraming() {
        assertEquals("22248E", GmTires.command(0x248E))
        assertEquals(listOf("ATSH241", "ATCRA641"), GmTires.TO_BCM)
        assertEquals(listOf("ATCRA", "ATAR", "ATSH7DF"), GmTires.BACK)
        (GmTires.TO_BCM + GmTires.BACK + GmTires.CANDIDATES.map { GmTires.command(it.id) } + GmTires.SCAN.map { GmTires.command(it) })
            .forEach { assertNull("$it must be a read", Elm.refuse(it)) }
        assertEquals(128, GmTires.SCAN.size)
    }

    @Test fun tireDecoding() {
        val lf = GmTires.CANDIDATES.first { it.wheel == Wheel.FrontLeft }
        assertEquals(60.0, GmTires.psi(GmTires.data(lf.id, listOf(0x62, 0x24, 0x8E, 60)))!!, 0.0)
        assertNull("another identifier's answer", GmTires.data(lf.id, listOf(0x62, 0x24, 0x8F, 60)))
        assertNull("a refusal is no reading", GmTires.data(lf.id, Obd.bytes("7F 22 31")))
        assertNull("NO DATA", GmTires.data(lf.id, Obd.bytes("NO DATA")))
        assertNull("255 = no sensor", GmTires.psi(listOf(255)))
        assertNull("0 = no sensor", GmTires.psi(listOf(0)))
        assertEquals("OBD (GM)", TruckSignals.sourceWords(Source.ObdGm))
    }

    @Test fun tireReadsStayReadOnly() {
        // the body module may be addressed, but only ever read
        assertNull(Elm.refuse("ATSH241")); assertNull(Elm.refuse("ATSH25F")); assertNotNull(Elm.refuse("ATSH260"))
        for (bad in listOf("2E248E3C", "3101FF00", "2703", "1003", "1101", "14FFFFFF", "2F248E0300", "AE01"))
            assertNotNull("must refuse $bad", Elm.refuse(bad))
        val src = File("src/main/java/dev/hearthos/truck/data/GmTires.kt").readText()
        assertFalse(Regex(""""2[EF]|"31|"27|"10""").containsMatchIn(src))
    }

}
