package dev.hearthos.truck.stream

import android.media.MediaCodec
import android.media.MediaCodecList
import android.media.MediaFormat
import android.os.Build
import android.view.Surface
import com.limelight.nvstream.av.video.VideoDecoderRenderer
import com.limelight.nvstream.jni.MoonBridge

/** Which video format the stream asks for, from what this screen's hardware decodes (H.265 when it can, else H.264). */
fun supportedFormats(): Int {
    val list = runCatching { MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.toList() }.getOrDefault(emptyList())
    fun has(mime: String) = list.any { !it.isEncoder && it.supportedTypes.any { t -> t.equals(mime, true) } }
    var f = MoonBridge.VIDEO_FORMAT_H264
    if (has(MediaFormat.MIMETYPE_VIDEO_HEVC)) f = f or MoonBridge.VIDEO_FORMAT_H265
    return f
}

/** The MIME type for a format Moonlight picked. */
fun mimeFor(format: Int): String = if (format and MoonBridge.VIDEO_FORMAT_MASK_H265 != 0) MediaFormat.MIMETYPE_VIDEO_HEVC else MediaFormat.MIMETYPE_VIDEO_AVC

/**
 * The laptop's picture, decoded by the screen's hardware straight onto the stream's surface. Each frame is shown as
 * soon as it's decoded (no queue, so it stays low-latency); a frame that can't be handed over asks for a fresh one.
 */
class Decoder(private val surface: Surface) : VideoDecoderRenderer() {
    private var codec: MediaCodec? = null
    private var output: Thread? = null
    @Volatile private var running = false
    @Volatile var frames = 0L
        private set

    override fun setup(format: Int, width: Int, height: Int, redrawRate: Int): Int = try {
        val c = MediaCodec.createDecoderByType(mimeFor(format))
        val f = MediaFormat.createVideoFormat(mimeFor(format), width, height)
        if (Build.VERSION.SDK_INT >= 30) f.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        f.setInteger(MediaFormat.KEY_OPERATING_RATE, Short.MAX_VALUE.toInt())
        c.configure(f, surface, null, 0)
        codec = c
        0
    } catch (e: Exception) {
        -1
    }

    override fun start() {
        val c = codec ?: return
        c.start()
        running = true
        output = Thread {
            val info = MediaCodec.BufferInfo()
            while (running) {
                val i = try { c.dequeueOutputBuffer(info, 50_000) } catch (e: IllegalStateException) { break }
                if (i >= 0) { runCatching { c.releaseOutputBuffer(i, true) }; frames++ }
            }
        }.apply { name = "truck-video-out"; start() }
    }

    override fun stop() {
        running = false
        output?.join(500)
    }

    override fun submitDecodeUnit(
        decodeUnitData: ByteArray, decodeUnitLength: Int, decodeUnitType: Int, frameNumber: Int, frameType: Int,
        frameHostProcessingLatency: Char, receiveTimeUs: Long, enqueueTimeUs: Long,
    ): Int {
        val c = codec ?: return MoonBridge.DR_NEED_IDR
        return try {
            val i = c.dequeueInputBuffer(20_000)
            if (i < 0) return MoonBridge.DR_NEED_IDR
            val buf = c.getInputBuffer(i) ?: return MoonBridge.DR_NEED_IDR
            buf.clear(); buf.put(decodeUnitData, 0, decodeUnitLength)
            val flags = if (decodeUnitType != MoonBridge.BUFFER_TYPE_PICDATA) MediaCodec.BUFFER_FLAG_CODEC_CONFIG else 0
            c.queueInputBuffer(i, 0, decodeUnitLength, receiveTimeUs, flags)
            MoonBridge.DR_OK
        } catch (e: Exception) {
            MoonBridge.DR_NEED_IDR
        }
    }

    override fun cleanup() {
        running = false
        runCatching { codec?.stop() }
        runCatching { codec?.release() }
        codec = null
    }

    override fun getCapabilities(): Int = 0

    override fun setHdrMode(enabled: Boolean, hdrMetadata: ByteArray?) {}
}
