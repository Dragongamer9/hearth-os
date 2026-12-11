package dev.hearthos.tv.stream

import org.json.JSONArray
import org.json.JSONObject
import java.io.DataInputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/**
 * Hearth Stream's control stream (hosts/hearth-stream/src/proto.rs): one message per frame, a 4-byte big-endian length
 * then that many bytes of JSON, `t` naming the message in camelCase, exactly as the Rust side's serde writes it.
 */
object HsProto {
    /** This protocol's version (proto.rs VERSION). */
    const val VERSION = 1
    /** The biggest message either side accepts. */
    const val MAX_MSG = 256 * 1024

    /** Steps the host names in Fail (proto.rs). */
    const val STEP_REACH = 1
    const val STEP_LET_IN = 2
    const val STEP_START = 3
    const val STEP_PICTURE = 4
    const val STEP_SOUND = 5
    const val STEP_CONTROLS = 6

    sealed class Msg {
        data class Hello(val v: Int, val name: String, val width: Int, val height: Int, val fps: Int, val kbps: Int, val codecs: List<String>, val channels: Int) : Msg()
        data class Ready(val codec: String, val width: Int, val height: Int, val fps: Int, val kbps: Int, val screen: String, val encoder: String) : Msg()
        data class Fail(val step: Int, val why: String) : Msg()
        object Keyframe : Msg()
        data class Stats(val frames: Long, val lost: Long, val kbps: Long) : Msg()
        data class Bitrate(val kbps: Long) : Msg()
        data class Ping(val ms: Long) : Msg()
        data class Pong(val ms: Long) : Msg()
        data class Key(val code: Int, val down: Boolean) : Msg()
        data class Move(val dx: Int, val dy: Int) : Msg()
        data class At(val x: Int, val y: Int, val w: Int, val h: Int) : Msg()
        data class Button(val b: Int, val down: Boolean) : Msg()
        data class Scroll(val v: Int) : Msg()
        data class Text(val s: String) : Msg()
        data class Pad(val buttons: Int, val lt: Int, val rt: Int, val lx: Int, val ly: Int, val rx: Int, val ry: Int) : Msg()
        data class Rumble(val low: Int, val high: Int) : Msg()
        object Bye : Msg()
    }

    private fun u8(v: Int) = v.coerceIn(0, 255)
    private fun u16(v: Int) = v.coerceIn(0, 65535)
    private fun i16(v: Int) = v.coerceIn(-32768, 32767)
    private fun u32(v: Long) = v.coerceIn(0L, 0xffffffffL)

    /** The message as the Rust side reads it (numbers kept inside their Rust types, or the host would skip it). */
    fun toJson(m: Msg): JSONObject = when (m) {
        is Msg.Hello -> JSONObject().put("t", "hello").put("v", m.v).put("name", m.name).put("width", m.width).put("height", m.height)
            .put("fps", m.fps).put("kbps", m.kbps).put("codecs", JSONArray(m.codecs)).put("channels", m.channels)
        is Msg.Ready -> JSONObject().put("t", "ready").put("codec", m.codec).put("width", m.width).put("height", m.height).put("fps", m.fps)
            .put("kbps", m.kbps).put("screen", m.screen).put("encoder", m.encoder)
        is Msg.Fail -> JSONObject().put("t", "fail").put("step", u8(m.step)).put("why", m.why)
        Msg.Keyframe -> JSONObject().put("t", "keyframe")
        is Msg.Stats -> JSONObject().put("t", "stats").put("frames", u32(m.frames)).put("lost", u32(m.lost)).put("kbps", u32(m.kbps))
        is Msg.Bitrate -> JSONObject().put("t", "bitrate").put("kbps", u32(m.kbps))
        is Msg.Ping -> JSONObject().put("t", "ping").put("ms", m.ms.coerceAtLeast(0))
        is Msg.Pong -> JSONObject().put("t", "pong").put("ms", m.ms.coerceAtLeast(0))
        is Msg.Key -> JSONObject().put("t", "key").put("code", u16(m.code)).put("down", m.down)
        is Msg.Move -> JSONObject().put("t", "move").put("dx", m.dx).put("dy", m.dy)
        is Msg.At -> JSONObject().put("t", "at").put("x", m.x).put("y", m.y).put("w", m.w).put("h", m.h)
        is Msg.Button -> JSONObject().put("t", "button").put("b", u8(m.b)).put("down", m.down)
        is Msg.Scroll -> JSONObject().put("t", "scroll").put("v", m.v)
        is Msg.Text -> JSONObject().put("t", "text").put("s", m.s)
        is Msg.Pad -> JSONObject().put("t", "pad").put("buttons", m.buttons.toLong() and 0xffffffffL).put("lt", u8(m.lt)).put("rt", u8(m.rt))
            .put("lx", i16(m.lx)).put("ly", i16(m.ly)).put("rx", i16(m.rx)).put("ry", i16(m.ry))
        is Msg.Rumble -> JSONObject().put("t", "rumble").put("low", u16(m.low)).put("high", u16(m.high))
        Msg.Bye -> JSONObject().put("t", "bye")
    }

    /** A message from its JSON; null for one this player doesn't know (a newer host's), which is skipped, not fatal. */
    fun fromJson(o: JSONObject): Msg? = try {
        when (o.optString("t")) {
            "hello" -> Msg.Hello(o.getInt("v"), o.getString("name"), o.getInt("width"), o.getInt("height"), o.getInt("fps"), o.getInt("kbps"),
                o.getJSONArray("codecs").let { a -> (0 until a.length()).map { a.getString(it) } }, o.getInt("channels"))
            "ready" -> Msg.Ready(o.getString("codec"), o.getInt("width"), o.getInt("height"), o.getInt("fps"), o.getInt("kbps"), o.optString("screen"), o.optString("encoder"))
            "fail" -> Msg.Fail(o.getInt("step"), o.getString("why"))
            "keyframe" -> Msg.Keyframe
            "stats" -> Msg.Stats(o.getLong("frames"), o.getLong("lost"), o.getLong("kbps"))
            "bitrate" -> Msg.Bitrate(o.getLong("kbps"))
            "ping" -> Msg.Ping(o.getLong("ms"))
            "pong" -> Msg.Pong(o.getLong("ms"))
            "key" -> Msg.Key(o.getInt("code"), o.getBoolean("down"))
            "move" -> Msg.Move(o.getInt("dx"), o.getInt("dy"))
            "at" -> Msg.At(o.getInt("x"), o.getInt("y"), o.getInt("w"), o.getInt("h"))
            "button" -> Msg.Button(o.getInt("b"), o.getBoolean("down"))
            "scroll" -> Msg.Scroll(o.getInt("v"))
            "text" -> Msg.Text(o.getString("s"))
            "pad" -> Msg.Pad(o.getLong("buttons").toInt(), o.getInt("lt"), o.getInt("rt"), o.getInt("lx"), o.getInt("ly"), o.getInt("rx"), o.getInt("ry"))
            "rumble" -> Msg.Rumble(o.getInt("low"), o.getInt("high"))
            "bye" -> Msg.Bye
            else -> null
        }
    } catch (_: Exception) { null }

    /** The bytes of one message on the wire. */
    fun frame(m: Msg): ByteArray {
        val b = toJson(m).toString().toByteArray(Charsets.UTF_8)
        if (b.size > MAX_MSG) throw IOException("message too big")
        val out = ByteArray(4 + b.size)
        out[0] = (b.size ushr 24).toByte(); out[1] = (b.size ushr 16).toByte(); out[2] = (b.size ushr 8).toByte(); out[3] = b.size.toByte()
        System.arraycopy(b, 0, out, 4, b.size)
        return out
    }

    fun write(o: OutputStream, m: Msg) {
        o.write(frame(m))
        o.flush()
    }

    /** Reads one message: null for an unknown one (skip it); EOFException at the end; IOException for a huge length. */
    fun read(i: InputStream): Msg? {
        val d = if (i is DataInputStream) i else DataInputStream(i)
        val n = try { d.readInt() } catch (e: EOFException) { throw e }
        if (n < 0 || n > MAX_MSG) throw IOException("message too big")
        val b = ByteArray(n)
        d.readFully(b)
        return try { fromJson(JSONObject(String(b, Charsets.UTF_8))) } catch (_: Exception) { null }
    }

    /** The codecs this player asks for, best first, from what its decoders can do (hevc before h264, as PC Remote Play). */
    fun codecOrder(hevc: Boolean, h264: Boolean): List<String> = buildList { if (hevc) add("hevc"); if (h264) add("h264") }

    /** The step a Hearth Link or host error belongs to, for "which step failed". */
    fun stepWords(step: Int, pc: String): String = when (step) {
        STEP_REACH, STEP_LET_IN -> "Reaching $pc"
        STEP_START -> "Starting Hearth Stream on $pc"
        STEP_PICTURE -> "The picture"
        STEP_SOUND -> "The sound"
        else -> "The controls"
    }
}
