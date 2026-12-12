package dev.hearthos.stream

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.os.Build
import android.view.Surface
import dev.hearthos.stream.HsProto.Msg
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.DataInputStream
import java.io.OutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread

/**
 * What a Hearth Stream player needs from the app it's in (Hearth TV, Hearth Truck): its own Hearth Link (the service
 * running on this device, one JSON request at a time) and its log.
 */
interface HsLink {
    /** Hearth Link is in this build and can run here (Android 9 and newer). */
    fun available(): Boolean
    /** One request to this device's Hearth Link: {ok, data} or {ok: false, error}. Blocking. */
    fun call(cmd: String, args: JSONObject, timeoutMs: Int): JSONObject
    fun log(line: String)
}

/**
 * One Hearth Stream session on a Hearth TV or Hearth Truck (docs/HEARTH-STREAM.md, "Playing on the TV and the truck"),
 * the same protocol as PC Remote Play's player (hosts/pc-remote-play/src/stream/hs.rs): Hearth Link on this device
 * opens the session to the PC
 * (moonlight.app.connect, kind "stream": the PC starts hearth-stream-host for it, and its ports appear here at
 * 127.77.x.y), then Hello → Ready on the control stream, hello datagrams every half second to the picture's and sound's
 * ports, the picture decoded by MediaCodec onto the screen in low-latency mode, the sound (Opus) by MediaCodec into an
 * AudioTrack, Stats and Ping every second, Keyframe after a lost picture, Bye at the end.
 *
 * Everything runs off the window's thread; [Listener] is called from the session's threads.
 */
class HsSession(
    private val link: HsLink,
    val pc: String,
    val pcName: String,
    private var me: String,
    /** This device in words, for its errors: "This TV", "This screen". */
    private val here: String,
    private val l: Listener,
    /** What it asks for: 1080p at 60 fps, 20 Mbps (the PC lowers the bitrate by itself when the link is slow). */
    private var want: Want = Want(),
) {
    data class Want(val width: Int = W, val height: Int = H, val fps: Int = FPS, val kbps: Int = KBPS)

    interface Listener {
        /** A step (HsProto.STEP_*): [state] 0 working on it, 1 done, 2 didn't work; [line] says what in plain words. */
        fun step(step: Int, state: Int, line: String)
        /** The stream can't go on: which step, and why in plain words. */
        fun failed(step: Int, why: String)
        /** The first picture is on the screen (its size, to fit it to the TV). */
        fun playing(w: Int, h: Int)
        /** Once a second while playing. */
        fun stats(fps: Int, kbps: Long, lost: Long, rttMs: Long)
        fun rumble(low: Int, high: Int)
    }

    private val stop = AtomicBoolean(false)
    private val surfaceReady = CountDownLatch(1)
    @Volatile private var surface: Surface? = null
    @Volatile private var socket: Socket? = null
    private var vsock: DatagramSocket? = null
    private var asock: DatagramSocket? = null
    private var video: MediaCodec? = null
    private var audio: MediaCodec? = null
    private var track: AudioTrack? = null
    private val out = LinkedBlockingQueue<Msg>()
    private val frames = ArrayBlockingQueue<HsMedia.Frame>(6)
    private val sounds = ArrayBlockingQueue<HsMedia.Frame>(12)
    private val decoded = AtomicLong()
    private val bytes = AtomicLong()
    private val lost = AtomicLong()
    private val rtt = AtomicLong()
    private val started = AtomicBoolean(false)
    @Volatile private var needKey = true
    @Volatile private var lastAsk = 0L
    private val linkOpen = AtomicBoolean(false)

    fun setSurface(s: Surface?) {
        surface = s
        if (s != null) surfaceReady.countDown()
    }

    /** Sends a message to the PC (keys, the controller, the mouse), in order, off the caller's thread. */
    fun send(m: Msg) {
        if (!stop.get() && socket != null) out.offer(m)
    }

    fun start() { thread(name = "hs-session", isDaemon = true) { run() } }

    /** Ends it on purpose (Bye to the PC, Hearth Link's connection closed). */
    fun end() {
        if (stop.getAndSet(true)) return
        thread(name = "hs-end", isDaemon = true) { cleanup(true) }
    }

    private fun fail(step: Int, why: String) {
        if (stop.getAndSet(true)) return
        link.log("hearth stream: $why (step $step)")
        l.step(step, 2, why)
        l.failed(step, why)
        thread(name = "hs-end", isDaemon = true) { cleanup(true) }
    }

    private fun cleanup(bye: Boolean) {
        val s = socket
        if (bye && s != null) try { synchronized(this) { HsProto.write(s.getOutputStream(), Msg.Bye) } } catch (_: Exception) {}
        try { s?.close() } catch (_: Exception) {}
        try { vsock?.close() } catch (_: Exception) {}
        try { asock?.close() } catch (_: Exception) {}
        try { video?.stop() } catch (_: Exception) {}
        try { video?.release() } catch (_: Exception) {}
        try { audio?.stop() } catch (_: Exception) {}
        try { audio?.release() } catch (_: Exception) {}
        try { track?.stop() } catch (_: Exception) {}
        try { track?.release() } catch (_: Exception) {}
        video = null; audio = null; track = null
        if (linkOpen.getAndSet(false)) link.call("moonlight.disconnect", JSONObject(), 10_000)
    }

    private fun run() {
        try { session() } catch (e: Exception) {
            link.log("hearth stream: $e")
            fail(HsProto.STEP_PICTURE, "The stream stopped (${e.message ?: e.javaClass.simpleName})")
        }
    }

    private fun session() {
        // 1. Reaching the PC: Hearth Link on this TV asks it, and opens the session's ports here.
        l.step(HsProto.STEP_REACH, 0, "Asking $pcName through Hearth Link")
        if (!link.available()) return fail(HsProto.STEP_REACH, "Hearth Link isn't on ${here.replaceFirstChar { it.lowercase() }} (it needs Android 9 or newer)")
        var r = link.call("moonlight.app.connect", JSONObject().put("id", pc).put("kind", "stream"), 200_000)
        // A session left open (Hearth TV closed without ending it): ended, and asked once more.
        if (r.optBoolean("ok") != true && r.optString("error").contains("connected to another one already")) {
            link.call("moonlight.disconnect", JSONObject(), 10_000)
            r = link.call("moonlight.app.connect", JSONObject().put("id", pc).put("kind", "stream"), 200_000)
        }
        if (stop.get()) return
        if (r.optBoolean("ok") != true) {
            val e = r.optString("error").ifBlank { "Hearth Link didn't answer" }.removePrefix("connection: ")
            return fail(if (e.contains("Hearth Stream") || e.contains("Turn on")) HsProto.STEP_START else HsProto.STEP_REACH, e)
        }
        linkOpen.set(true)
        // The name the PC shows for who's connected: this device's own name in Hearth Link.
        link.call("status", JSONObject(), 5_000).optJSONObject("data")?.optJSONObject("me")?.optString("name")?.takeIf { it.isNotBlank() }?.let { me = it }
        val data = r.optJSONObject("data") ?: JSONObject()
        val hostPort = data.optString("host")
        val relay = data.optBoolean("relay")
        val at = parseHost(hostPort) ?: return fail(HsProto.STEP_REACH, "Hearth Link gave an address that isn't one ($hostPort)")
        l.step(HsProto.STEP_REACH, 1, if (relay) "Reached $pcName through Hearth Link's relay" else "Reached $pcName")

        // 2. Starting: the control stream, Hello, Ready.
        l.step(HsProto.STEP_START, 0, "Starting Hearth Stream on $pcName")
        var s: Socket? = null
        for (i in 0 until 30) {
            if (stop.get()) return
            try { s = Socket().apply { tcpNoDelay = true; connect(at, 3000) }; break } catch (_: Exception) { Thread.sleep(300) }
        }
        val sock = s ?: return fail(HsProto.STEP_START, "$pcName didn't start its Hearth Stream")
        socket = sock
        // The biggest picture this screen's decoders take, up to the one asked for: a head unit's decoder may stop below
        // 1080p, and that's no reason to play nothing (the owner's truck, Dec 11, 2026: "no H.264 or HEVC decoder").
        val pick = Decoders.pick(want.width, want.height)
            ?: return fail(HsProto.STEP_PICTURE, "$here has no video decoder Hearth Stream can use (${Decoders.describe()})")
        val codecs = pick.codecs
        if (pick.width != want.width || pick.height != want.height) want = want.copy(width = pick.width, height = pick.height)
        val os = sock.getOutputStream()
        try {
            synchronized(this) { HsProto.write(os, Msg.Hello(HsProto.VERSION, me, want.width, want.height, want.fps, want.kbps, codecs, 2)) }
        } catch (e: Exception) { return fail(HsProto.STEP_START, "$pcName stopped answering (${e.message})") }
        sock.soTimeout = 40_000
        val ins = DataInputStream(BufferedInputStream(sock.getInputStream()))
        var got: Msg.Ready? = null
        while (got == null) {
            val m = try { HsProto.read(ins) } catch (e: Exception) { return fail(HsProto.STEP_START, "$pcName didn't start the picture (${e.message})") }
            if (m is Msg.Ready) got = m
            if (m is Msg.Fail) return fail(m.step.coerceIn(1, 6), m.why)
            if (stop.get()) return
        }
        val ready: Msg.Ready = got ?: return
        link.log("hearth stream from $pcName: ${ready.codec} ${ready.width}x${ready.height} at ${ready.fps} (${ready.screen}, ${ready.encoder})")
        l.step(HsProto.STEP_START, 1, "$pcName is sending ${if (ready.codec == "hevc") "HEVC" else "H.264"} ${ready.width}×${ready.height} at ${ready.fps} fps")
        sock.soTimeout = 0

        // 3. The picture: MediaCodec onto the screen.
        l.step(HsProto.STEP_PICTURE, 0, "Waiting for the first picture")
        if (!surfaceReady.await(10, TimeUnit.SECONDS) || surface == null) return fail(HsProto.STEP_PICTURE, "The screen wasn't ready for the picture")
        val mime = if (ready.codec == "hevc") "video/hevc" else "video/avc"
        video = try { openVideo(mime, ready.width, ready.height, surface!!) } catch (e: Exception) {
            return fail(HsProto.STEP_PICTURE, "$here's decoder couldn't start (${e.message ?: e.javaClass.simpleName})")
        }
        // 4. The sound (a stream with no sound still plays).
        l.step(HsProto.STEP_SOUND, 0, "Starting the sound")
        try { openAudio() ; l.step(HsProto.STEP_SOUND, 1, "Sound from $pcName") } catch (e: Exception) {
            link.log("hearth stream: no sound: $e")
            l.step(HsProto.STEP_SOUND, 2, "$here couldn't play the PC's sound (${e.message ?: "no Opus decoder"}); the picture plays on")
        }

        val host = at.address
        val v = DatagramSocket(InetSocketAddress(InetAddress.getByName("127.0.0.1"), 0)).also { vsock = it }
        val a = DatagramSocket(InetSocketAddress(InetAddress.getByName("127.0.0.1"), 0)).also { asock = it }
        val vto = InetSocketAddress(host, at.port + HsMedia.VIDEO_OFF)
        val ato = InetSocketAddress(host, at.port + HsMedia.AUDIO_OFF)
        // The way back for the picture and the sound, kept open.
        thread(name = "hs-hello", isDaemon = true) {
            val h = HsMedia.hello()
            while (!stop.get()) {
                try { v.send(DatagramPacket(h, h.size, vto)); a.send(DatagramPacket(h, h.size, ato)) } catch (_: Exception) {}
                Thread.sleep(500)
            }
        }
        thread(name = "hs-video-in", isDaemon = true) { videoIn(v) }
        thread(name = "hs-video-feed", isDaemon = true) { videoFeed() }
        thread(name = "hs-video-out", isDaemon = true) { videoOut(ready.width, ready.height) }
        if (audio != null) {
            thread(name = "hs-audio-in", isDaemon = true) { audioIn(a) }
            thread(name = "hs-audio", isDaemon = true) { audioLoop() }
        }
        thread(name = "hs-writer", isDaemon = true) { writer(os) }
        thread(name = "hs-control", isDaemon = true) { control(ins) }
        // 5. The controls: the control stream is open, so the remote and the controller go to the PC.
        l.step(HsProto.STEP_CONTROLS, 1, "Your controls play on $pcName")

        // Once a second: what arrived, to the PC (it sets the bitrate from it) and to the window.
        var lastD = 0L; var lastB = 0L; var lastL = 0L; var waited = 0
        while (!stop.get()) {
            Thread.sleep(1000)
            val d = decoded.get(); val b = bytes.get(); val lo = lost.get()
            val kbps = (b - lastB) * 8 / 1000
            out.offer(Msg.Stats(d - lastD, lo - lastL, kbps))
            out.offer(Msg.Ping(System.currentTimeMillis()))
            if (!started.get()) {
                waited++
                // No picture after 20 seconds: said plainly, not a spinner forever.
                if (waited >= 20) return fail(HsProto.STEP_PICTURE, "No picture came from $pcName in 20 seconds. Check it's in Desktop Mode, then Try again")
            } else l.stats((d - lastD).toInt(), kbps, lo, rtt.get())
            lastD = d; lastB = b; lastL = lo
        }
    }

    private fun writer(os: OutputStream) {
        while (!stop.get()) {
            val m = out.poll(500, TimeUnit.MILLISECONDS) ?: continue
            try { synchronized(this) { HsProto.write(os, m) } } catch (e: Exception) {
                if (!stop.get()) fail(HsProto.STEP_PICTURE, "$pcName stopped answering")
                return
            }
        }
    }

    private fun control(ins: DataInputStream) {
        while (!stop.get()) {
            val m = try { HsProto.read(ins) } catch (e: Exception) {
                if (!stop.get()) fail(HsProto.STEP_PICTURE, "$pcName ended the stream")
                return
            }
            when (m) {
                is Msg.Pong -> rtt.set((System.currentTimeMillis() - m.ms).coerceAtLeast(0))
                is Msg.Fail -> {
                    link.log("hearth stream: ${m.why} (step ${m.step})")
                    // The controls not working isn't the end of the picture: said, and it plays on.
                    if (m.step >= HsProto.STEP_CONTROLS) l.step(HsProto.STEP_CONTROLS, 2, m.why)
                    else return fail(m.step.coerceIn(1, 5), m.why)
                }
                is Msg.Bitrate -> link.log("hearth stream: $pcName moved to ${m.kbps} kbps")
                is Msg.Rumble -> l.rumble(m.low, m.high)
                Msg.Bye -> { if (!stop.get()) fail(HsProto.STEP_PICTURE, "$pcName ended the stream"); return }
                else -> {}
            }
        }
    }

    private fun videoIn(sock: DatagramSocket) {
        val asm = HsMedia.Assembler()
        val buf = ByteArray(4096)
        val p = DatagramPacket(buf, buf.size)
        var lostSeen = 0L
        sock.soTimeout = 250
        while (!stop.get()) {
            try { p.length = buf.size; sock.receive(p) } catch (_: Exception) { continue }
            bytes.addAndGet(p.length.toLong())
            val f = asm.push(buf, p.length) ?: continue
            if (asm.lost > lostSeen) { lost.addAndGet(asm.lost - lostSeen); lostSeen = asm.lost; needKey = true }
            // After a lost picture, wait for a whole one (and ask for it, at most every half second).
            if (needKey && !f.key) { askKey(); continue }
            needKey = false
            if (!frames.offer(f)) {
                // The decoder fell behind: start again from a whole picture rather than show a growing delay.
                frames.clear(); needKey = true; askKey()
            }
        }
    }

    private fun askKey() {
        val now = System.currentTimeMillis()
        if (now - lastAsk > 500) { lastAsk = now; out.offer(Msg.Keyframe) }
    }

    private fun openVideo(mime: String, w: Int, h: Int, s: Surface): MediaCodec {
        val f = MediaFormat.createVideoFormat(mime, w, h)
        f.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 4 * 1024 * 1024)
        if (Build.VERSION.SDK_INT >= 30) f.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        f.setInteger(MediaFormat.KEY_PRIORITY, 0)
        // Some TV chips' own low-latency switches (ignored by the others).
        f.setInteger("vendor.low-latency.enable", 1)
        f.setInteger("vdec-lowlatency", 1)
        val c = MediaCodec.createDecoderByType(mime)
        try {
            c.configure(f, s, null, 0)
        } catch (e: Exception) {
            // A decoder that refuses the extra switches gets the plain format.
            c.reset()
            val plain = MediaFormat.createVideoFormat(mime, w, h).apply { setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 4 * 1024 * 1024) }
            c.configure(plain, s, null, 0)
        }
        c.start()
        return c
    }

    private fun videoFeed() {
        while (!stop.get()) {
            val f = frames.poll(250, TimeUnit.MILLISECONDS) ?: continue
            val c = video ?: return
            try {
                val i = c.dequeueInputBuffer(50_000)
                if (i < 0) { needKey = true; askKey(); continue }
                val b = c.getInputBuffer(i) ?: continue
                if (f.data.size > b.capacity()) { c.queueInputBuffer(i, 0, 0, f.ptsUs, 0); needKey = true; askKey(); continue }
                b.clear(); b.put(f.data)
                c.queueInputBuffer(i, 0, f.data.size, f.ptsUs, if (f.key) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
            } catch (e: Exception) {
                if (!stop.get()) fail(HsProto.STEP_PICTURE, "$here's decoder stopped (${e.message ?: e.javaClass.simpleName})")
                return
            }
        }
    }

    private fun videoOut(w: Int, h: Int) {
        val info = MediaCodec.BufferInfo()
        while (!stop.get()) {
            val c = video ?: return
            try {
                val o = c.dequeueOutputBuffer(info, 50_000)
                if (o >= 0) {
                    c.releaseOutputBuffer(o, true)
                    decoded.incrementAndGet()
                    if (!started.getAndSet(true)) {
                        l.step(HsProto.STEP_PICTURE, 1, "Picture from $pcName")
                        l.playing(w, h)
                    }
                }
            } catch (e: Exception) {
                if (!stop.get()) fail(HsProto.STEP_PICTURE, "$here's decoder stopped (${e.message ?: e.javaClass.simpleName})")
                return
            }
        }
    }

    private fun openAudio() {
        val f = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_OPUS, 48_000, 2)
        f.setByteBuffer("csd-0", ByteBuffer.wrap(Opus.head(2)))
        f.setByteBuffer("csd-1", ByteBuffer.wrap(Opus.nanos(Opus.PRE_SKIP * 1_000_000_000L / 48_000)))
        f.setByteBuffer("csd-2", ByteBuffer.wrap(Opus.nanos(80_000_000L)))
        val c = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_AUDIO_OPUS)
        c.configure(f, null, null, 0)
        c.start()
        audio = c
        val min = AudioTrack.getMinBufferSize(48_000, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT)
        val b = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build())
            .setAudioFormat(AudioFormat.Builder().setSampleRate(48_000).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build())
            .setBufferSizeInBytes(maxOf(min, 48_000 * 4 / 10))
            .setTransferMode(AudioTrack.MODE_STREAM)
        if (Build.VERSION.SDK_INT >= 26) b.setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
        track = b.build().also { it.play() }
    }

    private fun audioIn(sock: DatagramSocket) {
        val asm = HsMedia.Assembler()
        val buf = ByteArray(4096)
        val p = DatagramPacket(buf, buf.size)
        sock.soTimeout = 250
        while (!stop.get()) {
            try { p.length = buf.size; sock.receive(p) } catch (_: Exception) { continue }
            val f = asm.push(buf, p.length) ?: continue
            // Sound that piles up is dropped (it would only fall further behind the picture).
            if (!sounds.offer(f)) { sounds.clear(); sounds.offer(f) }
        }
    }

    private fun audioLoop() {
        val info = MediaCodec.BufferInfo()
        var pcm = ByteArray(0)
        while (!stop.get()) {
            val c = audio ?: return
            val t = track ?: return
            try {
                val f = sounds.poll(100, TimeUnit.MILLISECONDS)
                if (f != null) {
                    val i = c.dequeueInputBuffer(10_000)
                    if (i >= 0) {
                        val b = c.getInputBuffer(i)
                        if (b != null && f.data.size <= b.capacity()) {
                            b.clear(); b.put(f.data)
                            c.queueInputBuffer(i, 0, f.data.size, f.ptsUs, 0)
                        } else c.queueInputBuffer(i, 0, 0, f.ptsUs, 0)
                    }
                }
                while (true) {
                    val o = c.dequeueOutputBuffer(info, 0)
                    if (o < 0) break
                    val ob = c.getOutputBuffer(o)
                    if (ob != null && info.size > 0) {
                        if (pcm.size < info.size) pcm = ByteArray(info.size)
                        ob.position(info.offset); ob.get(pcm, 0, info.size)
                        t.write(pcm, 0, info.size, AudioTrack.WRITE_NON_BLOCKING)
                    }
                    c.releaseOutputBuffer(o, false)
                }
            } catch (e: Exception) {
                if (!stop.get()) { link.log("hearth stream: sound stopped: $e"); l.step(HsProto.STEP_SOUND, 2, "The sound stopped on ${here.replaceFirstChar { it.lowercase() }}; the picture plays on") }
                return
            }
        }
    }

    companion object {
        /** What the TV asks for: 1080p at 60 fps, 20 Mbps (the PC lowers it by itself when the link is slow). */
        const val W = 1920
        const val H = 1080
        const val FPS = 60
        const val KBPS = 20_000

        /** "127.77.1.2:47789" → its address (Hearth Link's tunnel on this TV). */
        fun parseHost(s: String): InetSocketAddress? {
            val i = s.lastIndexOf(':')
            if (i <= 0) return null
            val ip = s.substring(0, i)
            val port = s.substring(i + 1).toIntOrNull()?.takeIf { it in 1..65535 - HsMedia.AUDIO_OFF } ?: return null
            val parts = ip.split('.')
            if (parts.size != 4 || parts.any { p -> p.toIntOrNull()?.let { it in 0..255 } != true }) return null
            return InetSocketAddress(InetAddress.getByAddress(parts.map { it.toInt().toByte() }.toByteArray()), port)
        }
    }
}

/** The Opus decoder's setup (MediaCodec wants Ogg's OpusHead and two times in nanoseconds). */
object Opus {
    /** opusenc's usual pre-skip at 48 kHz. */
    const val PRE_SKIP = 312

    /** OpusHead: version 1, channels, pre-skip, 48 kHz, no gain, channel mapping 0 (mono or stereo). */
    fun head(channels: Int): ByteArray = ByteBuffer.allocate(19).order(ByteOrder.LITTLE_ENDIAN).apply {
        put("OpusHead".toByteArray(Charsets.US_ASCII)); put(1); put(channels.toByte()); putShort(PRE_SKIP.toShort()); putInt(48_000); putShort(0); put(0)
    }.array()

    fun nanos(n: Long): ByteArray = ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN).putLong(n).array()
}

/** Which pictures this TV can decode (MediaCodecList). */
object Decoders {
    private fun infos(mime: String, w: Int, h: Int, sized: Boolean = true): List<MediaCodecInfo> = try {
        MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { ci ->
            !ci.isEncoder && ci.supportedTypes.any { it.equals(mime, true) } && (!sized ||
                (try { ci.getCapabilitiesForType(mime).videoCapabilities?.isSizeSupported(w, h) ?: true } catch (_: Exception) { true }))
        }
    } catch (_: Exception) { emptyList() }

    private fun software(ci: MediaCodecInfo): Boolean =
        if (Build.VERSION.SDK_INT >= 29) ci.isSoftwareOnly else ci.name.startsWith("OMX.google.", true) || ci.name.startsWith("c2.android.", true)

    /** A decoder on the TV's chip (HEVC in software is too slow at 1080p60 on a TV). */
    fun hardware(mime: String, w: Int, h: Int) = infos(mime, w, h).any { !software(it) }
    fun any(mime: String, w: Int, h: Int) = infos(mime, w, h).isNotEmpty()

    /** The codecs and size to ask for: the asked size if a decoder takes it, else the biggest of [SIZES] below it one
     *  does; an H.264 decoder that won't say what it takes is tried at 720p. Null only when there's no decoder at all. */
    data class Pick(val codecs: List<String>, val width: Int, val height: Int)

    fun pick(w: Int, h: Int): Pick? = choose(w, h, { mime, sw, sh -> if (mime == "video/hevc") hardware(mime, sw, sh) else any(mime, sw, sh) },
        { mime -> infos(mime, 0, 0, sized = false).isNotEmpty() })

    val SIZES = listOf(1920 to 1080, 1600 to 900, 1280 to 720, 1024 to 576, 854 to 480)

    fun choose(w: Int, h: Int, takes: (String, Int, Int) -> Boolean, has: (String) -> Boolean): Pick? {
        for ((sw, sh) in listOf(w to h) + SIZES.filter { it.first < w || it.second < h }) {
            val codecs = HsProto.codecOrder(takes("video/hevc", sw, sh), takes("video/avc", sw, sh))
            if (codecs.isNotEmpty()) return Pick(codecs, sw, sh)
        }
        return if (has("video/avc")) Pick(listOf("h264"), 1280, 720) else null
    }

    /** The video decoders this screen has, for the error (so a screen that has none says what it does have). */
    fun describe(): String = try {
        MediaCodecList(MediaCodecList.ALL_CODECS).codecInfos.filter { !it.isEncoder && it.supportedTypes.any { t -> t.startsWith("video/") } }
            .joinToString(", ") { it.name }.ifEmpty { "none found" }.take(300)
    } catch (e: Exception) { "couldn't list them: ${e.message}" }
}
