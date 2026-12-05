package dev.hearthos.truck.stream

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.limelight.binding.audio.AndroidAudioRenderer
import com.limelight.nvstream.NvConnection
import com.limelight.nvstream.NvConnectionListener
import com.limelight.nvstream.StreamConfiguration
import com.limelight.nvstream.http.ComputerDetails
import com.limelight.nvstream.input.MouseButtonPacket
import com.limelight.nvstream.jni.MoonBridge
import dev.hearthos.truck.TruckApp
import kotlin.math.abs

/** The stream's size and quality for the truck's Wi-Fi: 1080p at 60, 20 Mbps (the laptop scales its screen to it). */
const val STREAM_WIDTH = 1920
const val STREAM_HEIGHT = 1080
const val STREAM_FPS = 60
const val STREAM_KBPS = 20_000

/** Where the stream sits in a view of w×h, kept 16:9 and centred (the head unit is tall; the laptop is wide). */
fun fitFrame(w: Int, h: Int): IntArray {
    val byWidth = w * STREAM_HEIGHT / STREAM_WIDTH
    return if (byWidth <= h) intArrayOf(0, (h - byWidth) / 2, w, byWidth) else { val bw = h * STREAM_WIDTH / STREAM_HEIGHT; intArrayOf((w - bw) / 2, 0, bw, h) }
}

/**
 * The laptop's screen on the head unit, full screen: Sunshine's Desktop through Moonlight's core, the picture decoded
 * in hardware, the sound through the head unit's speakers. Touch works the laptop: tap to click, hold to right-click,
 * drag with two fingers to scroll. Back ends it (the laptop keeps running).
 */
class StreamActivity : Activity(), NvConnectionListener, SurfaceHolder.Callback {
    private lateinit var status: TextView
    private lateinit var panel: LinearLayout
    private lateinit var surfaceView: SurfaceView
    private var conn: NvConnection? = null
    private var decoder: Decoder? = null
    @Volatile private var started = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        val root = object : FrameLayout(this) {
            override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
                super.onLayout(changed, l, t, r, b)
                val f = fitFrame(r - l, b - t)
                surfaceView.layout(f[0], f[1], f[0] + f[2], f[1] + f[3])
            }
        }
        root.setBackgroundColor(Color.BLACK)
        surfaceView = SurfaceView(this)
        surfaceView.holder.addCallback(this)
        root.addView(surfaceView)
        panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(48, 48, 48, 48)
        }
        status = TextView(this).apply { setTextColor(Color.WHITE); textSize = 20f; gravity = Gravity.CENTER; text = "Connecting to the laptop…" }
        val back = Button(this).apply { text = "Back to Hearth Truck"; setOnClickListener { finish() } }
        panel.addView(status); panel.addView(back)
        root.addView(panel, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
        setContentView(root)
        surfaceView.setOnTouchListener { v, e -> touch(v, e); true }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        if (started) return
        val laptop = (application as TruckApp).laptop
        val info = laptop.info.value
        val cert = laptop.cert()
        if (!info.paired || cert == null) { say("The laptop isn't paired yet. Go back and pair it on the Laptop page."); return }
        started = true
        val (host, port) = addressOf(info.address)
        val config = StreamConfiguration.Builder()
            .setApp(laptop.app(intent.getStringExtra("app") ?: "Desktop"))
            .setResolution(STREAM_WIDTH, STREAM_HEIGHT)
            .setRefreshRate(STREAM_FPS)
            .setBitrate(STREAM_KBPS)
            .setAudioConfiguration(MoonBridge.AUDIO_CONFIGURATION_STEREO)
            .setSupportedVideoFormats(supportedFormats())
            .build()
        decoder = Decoder(holder.surface)
        conn = NvConnection(applicationContext, ComputerDetails.AddressTuple(host, port), 0, laptop.uniqueId, config, laptop.crypto, cert)
        conn!!.start(AndroidAudioRenderer(this, false), decoder!!, this)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}
    override fun surfaceDestroyed(holder: SurfaceHolder) { stopStream() }

    override fun onDestroy() { stopStream(); super.onDestroy() }

    private fun stopStream() {
        val c = conn ?: return
        conn = null
        Thread { runCatching { c.stop() } }.start()
    }

    private fun say(text: String) = runOnUiThread { status.text = text; panel.visibility = View.VISIBLE }

    // Touch: a tap clicks, holding right-clicks, two fingers scroll; the pointer goes where the finger is.
    private var downAt = 0L
    private var moved = false
    private var lastY = 0f
    private fun touch(v: View, e: MotionEvent) {
        val c = conn ?: return
        val x = e.x.coerceIn(0f, v.width.toFloat()).toInt().toShort()
        val y = e.y.coerceIn(0f, v.height.toFloat()).toInt().toShort()
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { downAt = e.eventTime; moved = false; lastY = e.y; c.sendMousePosition(x, y, v.width.toShort(), v.height.toShort()) }
            MotionEvent.ACTION_MOVE -> {
                if (e.pointerCount >= 2) {
                    val dy = e.y - lastY
                    if (abs(dy) > 8) { MoonBridge.sendMouseHighResScroll((dy * 4).toInt().toShort()); lastY = e.y; moved = true }
                } else {
                    if (abs(e.y - lastY) > 12) moved = true
                    c.sendMousePosition(x, y, v.width.toShort(), v.height.toShort())
                }
            }
            MotionEvent.ACTION_UP -> if (!moved) {
                val button = if (e.eventTime - downAt > 600) MouseButtonPacket.BUTTON_RIGHT else MouseButtonPacket.BUTTON_LEFT
                c.sendMouseButtonDown(button); c.sendMouseButtonUp(button)
            }
        }
    }

    // What the connection says.
    override fun stageStarting(stage: String) = say("Connecting: $stage…")
    override fun stageComplete(stage: String) {}
    override fun stageFailed(stage: String, portFlags: Int, errorCode: Int) {
        started = false
        say(if (portFlags != 0) "The laptop's streaming ports didn't answer. On the laptop, Settings › Remote play: allow the home network (not only Tailscale), then try again."
            else "Couldn't start ($stage${if (errorCode != 0) ", $errorCode" else ""}). Check the laptop is awake and try again.")
    }
    override fun connectionStarted() = runOnUiThread { panel.visibility = View.GONE }
    override fun connectionTerminated(errorCode: Int) {
        started = false
        say(when (errorCode) {
            MoonBridge.ML_ERROR_GRACEFUL_TERMINATION -> "The laptop ended the stream."
            MoonBridge.ML_ERROR_NO_VIDEO_TRAFFIC -> "No picture came through. The truck's Wi-Fi may be blocking it; try again closer to the laptop."
            else -> "The stream stopped. Try again."
        })
    }
    override fun connectionStatusUpdate(connectionStatus: Int) {
        if (connectionStatus == MoonBridge.CONN_STATUS_POOR) runOnUiThread { status.text = "The Wi-Fi is slow right now" }
    }
    override fun displayMessage(message: String) = say(message)
    override fun displayTransientMessage(message: String) {}
    override fun rumble(controllerNumber: Short, lowFreqMotor: Short, highFreqMotor: Short) {}
    override fun rumbleTriggers(controllerNumber: Short, leftTrigger: Short, rightTrigger: Short) {}
    override fun setHdrMode(enabled: Boolean, hdrMetadata: ByteArray?) {}
    override fun setMotionEventState(controllerNumber: Short, motionType: Byte, reportRateHz: Short) {}
    override fun setControllerLED(controllerNumber: Short, r: Byte, g: Byte, b: Byte) {}
}
