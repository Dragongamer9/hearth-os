package dev.hearthos.stream

import dev.hearthos.stream.HsProto.Msg
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.EOFException
import java.io.IOException

/** The control stream as proto.rs writes and reads it. */
class HsProtoTest {
    @Test fun messagesGoBothWaysAndReadAsSent() {
        val all = listOf(
            Msg.Hello(HsProto.VERSION, "Living room TV", 1920, 1080, 60, 20000, listOf("hevc", "h264"), 2),
            Msg.Ready("hevc", 1920, 1080, 60, 20000, "DP-1", "nvh265enc"),
            Msg.Fail(4, "No screen to show"),
            Msg.Keyframe,
            Msg.Stats(60, 1, 18000),
            Msg.Ping(1_796_331_605_000),
            Msg.Pong(1_796_331_605_000),
            Msg.Pad(0x1000, 0, 255, -32768, 32767, 0, 0),
            Msg.Key(30, true),
            Msg.At(10, 20, 1920, 1080),
            Msg.Button(3, false),
            Msg.Scroll(-2),
            Msg.Text("héllo"),
            Msg.Rumble(65535, 0),
            Msg.Bye,
        )
        val out = ByteArrayOutputStream()
        for (m in all) HsProto.write(out, m)
        val i = ByteArrayInputStream(out.toByteArray())
        for (m in all) assertEquals(m, HsProto.read(i))
        try { HsProto.read(i); fail("past the end") } catch (_: EOFException) {}
    }

    @Test fun theJsonIsWhatTheRustSideWrites() {
        // serde: tag "t", variant names in camelCase, fields as named.
        assertEquals("""{"t":"keyframe"}""", HsProto.toJson(Msg.Keyframe).toString())
        assertEquals("""{"t":"bye"}""", HsProto.toJson(Msg.Bye).toString())
        val h = HsProto.toJson(Msg.Hello(1, "TV", 1920, 1080, 60, 20000, listOf("hevc", "h264"), 2))
        assertEquals(setOf("t", "v", "name", "width", "height", "fps", "kbps", "codecs", "channels"), h.keys().asSequence().toSet())
        assertEquals("hello", h.getString("t"))
        assertEquals(setOf("t", "buttons", "lt", "rt", "lx", "ly", "rx", "ry"), HsProto.toJson(Msg.Pad(0, 0, 0, 0, 0, 0, 0)).keys().asSequence().toSet())
        assertEquals(setOf("t", "frames", "lost", "kbps"), HsProto.toJson(Msg.Stats(0, 0, 0)).keys().asSequence().toSet())
        // What the host sends, exactly as Rust writes it.
        assertEquals(Msg.Ready("h264", 1280, 720, 60, 15000, "Game Mode", "vah264enc"),
            HsProto.fromJson(JSONObject("""{"t":"ready","codec":"h264","width":1280,"height":720,"fps":60,"kbps":15000,"screen":"Game Mode","encoder":"vah264enc"}""")))
        assertEquals(Msg.Fail(6, "No virtual controller"), HsProto.fromJson(JSONObject("""{"t":"fail","step":6,"why":"No virtual controller"}""")))
        assertEquals(Msg.Bitrate(16000), HsProto.fromJson(JSONObject("""{"t":"bitrate","kbps":16000}""")))
    }

    @Test fun numbersStayInsideTheRustTypes() {
        // The host would skip a Pad whose trigger isn't a u8 or a stick that isn't an i16: kept in range here.
        val p = HsProto.toJson(Msg.Pad(-1, 300, -5, 40000, -40000, 0, 0))
        assertEquals(4294967295L, p.getLong("buttons"))
        assertEquals(255, p.getInt("lt")); assertEquals(0, p.getInt("rt"))
        assertEquals(32767, p.getInt("lx")); assertEquals(-32768, p.getInt("ly"))
        assertEquals(0L, HsProto.toJson(Msg.Stats(-3, 0, 0)).getLong("frames"))
        // And read back the same controller.
        assertEquals(-1, (HsProto.fromJson(p) as Msg.Pad).buttons)
    }

    @Test fun aMessageFromANewerHostIsSkippedNotFatal() {
        val out = ByteArrayOutputStream()
        val b = """{"t":"somethingNew","x":1}""".toByteArray()
        out.write(byteArrayOf(0, 0, 0, b.size.toByte())); out.write(b)
        HsProto.write(out, Msg.Keyframe)
        val i = ByteArrayInputStream(out.toByteArray())
        assertNull(HsProto.read(i))
        assertEquals(Msg.Keyframe, HsProto.read(i))
    }

    @Test fun aHugeLengthIsRefused() {
        val n = HsProto.MAX_MSG + 1
        val i = ByteArrayInputStream(byteArrayOf((n ushr 24).toByte(), (n ushr 16).toByte(), (n ushr 8).toByte(), n.toByte()))
        try { HsProto.read(i); fail("refused") } catch (e: IOException) { assertTrue(e !is EOFException) }
    }

    @Test fun codecsBestFirst() {
        assertEquals(listOf("hevc", "h264"), HsProto.codecOrder(hevc = true, h264 = true))
        assertEquals(listOf("h264"), HsProto.codecOrder(hevc = false, h264 = true))
        assertTrue(HsProto.codecOrder(hevc = false, h264 = false).isEmpty())
    }

    @Test fun eachStepIsNamed() {
        assertEquals("Reaching Nvidia PC", HsProto.stepWords(HsProto.STEP_REACH, "Nvidia PC"))
        assertEquals("Reaching Nvidia PC", HsProto.stepWords(HsProto.STEP_LET_IN, "Nvidia PC"))
        assertEquals("Starting Hearth Stream on Nvidia PC", HsProto.stepWords(HsProto.STEP_START, "Nvidia PC"))
        assertEquals("The picture", HsProto.stepWords(HsProto.STEP_PICTURE, "x"))
        assertEquals("The sound", HsProto.stepWords(HsProto.STEP_SOUND, "x"))
        assertEquals("The controls", HsProto.stepWords(HsProto.STEP_CONTROLS, "x"))
    }

    @Test fun hearthLinksAddressIsRead() {
        val a = HsSession.parseHost("127.77.12.200:47789")!!
        assertEquals("127.77.12.200", a.address.hostAddress); assertEquals(47789, a.port)
        for (bad in listOf("", "127.77.1.2", "127.77.1:47789", "host:47789", "127.77.1.2:0", "127.77.1.2:65530", "127.77.1.300:47789")) assertNull(bad, HsSession.parseHost(bad))
    }

    @Test fun opusSetupIsOggs() {
        val h = Opus.head(2)
        assertEquals(19, h.size)
        assertEquals("OpusHead", String(h, 0, 8, Charsets.US_ASCII))
        assertEquals(listOf(1, 2, 0x38, 0x01, 0x80, 0xBB, 0, 0, 0, 0, 0), h.copyOfRange(8, 19).map { it.toInt() and 0xff })
        assertEquals(listOf(0xA0, 0x2E, 0x63, 0, 0, 0, 0, 0), Opus.nanos(6_500_000).map { it.toInt() and 0xff })
    }
}
