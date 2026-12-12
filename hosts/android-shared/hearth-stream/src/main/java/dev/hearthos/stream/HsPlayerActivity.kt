package dev.hearthos.stream

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.os.VibrationEffect
import android.view.Gravity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import dev.hearthos.stream.HsMedia.Pad
import dev.hearthos.stream.HsProto.Msg

/**
 * The Hearth Stream player's window, shared by Hearth TV and Hearth Truck (each has its own StreamActivity that says
 * which Hearth Link to use and what it's called): one of your PCs, full screen (docs/HEARTH-STREAM.md, "Playing on the
 * TV and the truck"). Started by PC Remote Play's "Play on <TV or truck>" (Hearth Link's tv.play, kind "stream") or by
 * the app's own page.
 *
 * While it connects, each step shows (reaching the PC, starting, the picture, the sound, the controls); a step that
 * fails says what went wrong in plain words, with Try again and Back. While it plays: the remote's ▲▼◀▶ are the
 * controller's D-pad, OK is A, Back is B; holding Back (or ☰ on the remote, or Select + Start on a controller) opens
 * the menu: Keep playing or End stream. On a touch screen a small ⋯ button opens it too. A keyboard types on the PC, a
 * mouse moves its pointer, and touch is the PC's mouse (TouchMap: tap to click, drag, hold to right-click, two fingers
 * to scroll, a two-finger tap to right-click).
 */
abstract class HsPlayerActivity : Activity() {
    /** This device's Hearth Link. */
    protected abstract fun hsLink(): HsLink
    /** This device, in "Playing <PC> on this <device>": "TV", "truck". */
    protected abstract val deviceWord: String
    /** Its errors' "This TV" / "This screen". */
    protected open val hereWord: String get() = "This $deviceWord"
    /** The name the PC shows for who's connected, until Hearth Link says this device's own. */
    protected abstract val defaultName: String

    private val ui = Handler(Looper.getMainLooper())
    private lateinit var root: FrameLayout
    private lateinit var surfaceView: SurfaceView
    private lateinit var panel: LinearLayout
    private lateinit var title: TextView
    private lateinit var why: TextView
    private lateinit var buttons: LinearLayout
    private lateinit var menu: LinearLayout
    private lateinit var chip: TextView
    private val stepViews = HashMap<Int, TextView>()
    private var session: HsSession? = null
    private var pc = ""
    private var pcName = "your PC"
    private var playing = false
    private var failed = false
    private var gen = 0

    // The controller as it is now (keys, the hat, sticks and triggers), sent whole on each change.
    private var keyBits = 0
    private var hatBits = 0
    private var lt = 0; private var rt = 0; private var lx = 0; private var ly = 0; private var rx = 0; private var ry = 0
    private var lastPad: Msg.Pad? = null
    private var padDevice = -1
    private var backHeld = false
    private val backHold = Runnable { backHeld = true; showMenu(true) }
    private var mouseButtons = 0
    private lateinit var menuButton: TextView
    private var touchScreen = false
    private val touchMap = TouchMap(slopPx = 0f, notchPx = 0f)
    private val longPress = Runnable { if (playing) touchMap.longPress(SystemClock.uptimeMillis()).forEach { m -> session?.send(m) } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        root = FrameLayout(this).apply { setBackgroundColor(Color.BLACK) }
        surfaceView = SurfaceView(this)
        root.addView(surfaceView, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT, Gravity.CENTER))
        surfaceView.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(h: SurfaceHolder) { session?.setSurface(h.surface) }
            override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, hh: Int) {}
            override fun surfaceDestroyed(h: SurfaceHolder) { session?.setSurface(null) }
        })
        buildPanel()
        buildMenu()
        chip = text("", 15f, Color.WHITE).apply {
            background = round(0xCC1F2430.toInt(), 12f, 0, 0); setPadding(dp(16), dp(10), dp(16), dp(10)); visibility = View.GONE
        }
        root.addView(chip, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = dp(24) })
        // A touch screen (the truck's) has no Back to hold: a small button opens the menu while it plays.
        touchScreen = packageManager.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN)
        touchMap.configure(slopPx = dp(12).toFloat(), notchPx = dp(36).toFloat())
        menuButton = text("⋯", 26f, Color.WHITE, bold = true).apply {
            gravity = Gravity.CENTER; background = round(0x991F2430.toInt(), 28f, 0, 0); visibility = View.GONE
            contentDescription = "Menu"; isFocusable = false
            setOnClickListener { showMenu(true) }
        }
        root.addView(menuButton, FrameLayout.LayoutParams(dp(56), dp(56), Gravity.TOP or Gravity.END).apply { topMargin = dp(16); marginEnd = dp(16) })
        setContentView(root)
        // Touch on the picture is the PC's mouse (TouchMap).
        surfaceView.setOnTouchListener { v, e -> touch(v, e); true }
        open(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        // Another PC asked for while one plays: the old one ends, the new one starts.
        if (intent.getStringExtra("pc") != pc) { session?.end(); session = null; open(intent) }
    }

    private fun open(i: Intent) {
        pc = i.getStringExtra("pc").orEmpty()
        pcName = i.getStringExtra("name")?.takeIf { it.isNotBlank() } ?: "your PC"
        if (!Regex("^[0-9a-fA-F]{64}$").matches(pc)) {
            setSteps(); failed = true
            showFailure(HsProto.STEP_REACH, "That isn't one of your PCs (ask again from PC Remote Play)")
            return
        }
        start()
    }

    private fun start() {
        session?.end()
        gen++
        val g = gen
        playing = false; failed = false; keyBits = 0; hatBits = 0; lastPad = null
        setSteps()
        title.text = "Playing $pcName on this $deviceWord"
        why.visibility = View.GONE
        showButtons(listOf("Cancel" to { finish() }))
        panel.visibility = View.VISIBLE
        showMenu(false)
        surfaceView.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT, Gravity.CENTER)
        val s = HsSession(hsLink(), pc, pcName, defaultName, hereWord, object : HsSession.Listener {
            override fun step(step: Int, state: Int, line: String) = ui.post { if (g == gen) markStep(step, state, line) }.let {}
            override fun failed(step: Int, why: String) = ui.post { if (g == gen) { failed = true; showFailure(step, why) } }.let {}
            override fun playing(w: Int, h: Int) = ui.post { if (g == gen) startedPlaying(w, h) }.let {}
            override fun stats(fps: Int, kbps: Long, lost: Long, rttMs: Long) {}
            override fun rumble(low: Int, high: Int) = ui.post { if (g == gen) rumbleNow(low, high) }.let {}
        })
        session = s
        if (surfaceView.holder.surface?.isValid == true) s.setSurface(surfaceView.holder.surface)
        s.start()
    }

    override fun onStop() {
        super.onStop()
        ui.removeCallbacks(longPress)
        // Nothing plays behind another app or the home screen: the PC is told, and Hearth Link's connection closes.
        session?.end(); session = null
        if (!isFinishing) finish()
    }

    // ------------------------------------------------------------------ the steps and errors

    private fun stepTitle(step: Int) = HsProto.stepWords(step, pcName)

    private fun setSteps() {
        for ((k, v) in stepViews) v.text = "○  ${stepTitle(k)}"
        for (v in stepViews.values) v.setTextColor(MUTED)
    }

    private fun markStep(step: Int, state: Int, line: String) {
        val key = if (step == HsProto.STEP_LET_IN) HsProto.STEP_REACH else step
        val v = stepViews[key] ?: return
        val mark = when (state) { 1 -> "✓"; 2 -> "✕"; else -> "…" }
        v.text = "$mark  ${stepTitle(key)}${if (line.isNotBlank()) "\n     $line" else ""}"
        v.setTextColor(when (state) { 1 -> OK; 2 -> BAD; else -> Color.WHITE })
        // The sound or the controls not working while it plays: said for a few seconds, and it plays on.
        if (state == 2 && playing && (key == HsProto.STEP_SOUND || key == HsProto.STEP_CONTROLS)) note(line, 8000)
    }

    private fun showFailure(step: Int, text: String) {
        playing = false
        menuButton.visibility = View.GONE
        showMenu(false)
        panel.visibility = View.VISIBLE
        title.text = "${stepTitle(if (step == HsProto.STEP_LET_IN) HsProto.STEP_REACH else step)} didn't work"
        why.text = text
        why.visibility = View.VISIBLE
        showButtons(listOf("Try again" to { start() }, "Back" to { finish() }))
    }

    private fun startedPlaying(w: Int, h: Int) {
        playing = true
        panel.visibility = View.GONE
        menuButton.visibility = if (touchScreen) View.VISIBLE else View.GONE
        // The picture fitted to the TV, its own shape kept.
        val sw = root.width.takeIf { it > 0 } ?: resources.displayMetrics.widthPixels
        val sh = root.height.takeIf { it > 0 } ?: resources.displayMetrics.heightPixels
        val scale = minOf(sw.toFloat() / w, sh.toFloat() / h)
        surfaceView.layoutParams = FrameLayout.LayoutParams((w * scale).toInt(), (h * scale).toInt(), Gravity.CENTER)
        note(if (touchScreen) "Playing $pcName · ⋯ for the menu" else "Playing $pcName · hold Back for the menu", 4000)
    }

    private fun note(s: String, ms: Long) {
        chip.text = s
        chip.visibility = View.VISIBLE
        ui.removeCallbacksAndMessages(chip)
        ui.postAtTime({ chip.visibility = View.GONE }, chip, SystemClock.uptimeMillis() + ms)
    }

    private fun showMenu(on: Boolean) {
        menu.visibility = if (on) View.VISIBLE else View.GONE
        if (on) {
            // Whatever was held is let go on the PC first (the controller, and a finger dragging).
            keyBits = 0; hatBits = 0; sendPad()
            ui.removeCallbacks(longPress)
            touchMap.cancel().forEach { m -> session?.send(m) }
            menu.getChildAt(1)?.requestFocus()
        }
    }

    // ------------------------------------------------------------------ input

    private fun overlayUp() = panel.visibility == View.VISIBLE || menu.visibility == View.VISIBLE

    override fun dispatchKeyEvent(e: KeyEvent): Boolean {
        val code = e.keyCode
        if (PadMap.tvsOwn(code)) return super.dispatchKeyEvent(e)
        if (overlayUp()) {
            // The menu: Back is Keep playing. Connecting or failed: Back leaves.
            if (code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_BUTTON_B) {
                if (e.action == KeyEvent.ACTION_UP) {
                    ui.removeCallbacks(backHold)
                    when {
                        // The release of the Back that was held to open the menu: the menu stays.
                        backHeld -> backHeld = false
                        menu.visibility == View.VISIBLE && playing -> showMenu(false)
                        menu.visibility != View.VISIBLE -> finish()
                    }
                }
                return true
            }
            if (code == KeyEvent.KEYCODE_BUTTON_A && e.action == KeyEvent.ACTION_UP) { currentFocus?.performClick(); return true }
            if (code == KeyEvent.KEYCODE_BUTTON_A) return true
            return super.dispatchKeyEvent(e)
        }
        if (!playing) return super.dispatchKeyEvent(e)
        val src = e.source
        val pad = (src and InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD || (src and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
        if (pad) padDevice = e.deviceId
        if (PadMap.opensMenu(code)) { if (e.action == KeyEvent.ACTION_DOWN) showMenu(true); return true }
        // The remote's Back: a tap is B, held it's the menu.
        if (code == KeyEvent.KEYCODE_BACK && !pad) {
            if (e.action == KeyEvent.ACTION_DOWN && e.repeatCount == 0) { backHeld = false; ui.postDelayed(backHold, PadMap.HOLD_MS) }
            if (e.action == KeyEvent.ACTION_UP) {
                ui.removeCallbacks(backHold)
                if (!backHeld) tap(Pad.B)
                backHeld = false
            }
            return true
        }
        val keyboard = !pad && e.device?.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC && e.scanCode > 0
        val bit = PadMap.bit(code)
        if (bit != 0 && !keyboard) {
            if (e.repeatCount > 0) return true
            keyBits = if (e.action == KeyEvent.ACTION_DOWN) keyBits or bit else keyBits and bit.inv()
            if (PadMap.menuChord(keyBits)) { showMenu(true); return true }
            sendPad()
            return true
        }
        // The remote's OK sent as Enter by some remotes: A.
        if (!keyboard && (code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER)) {
            if (e.repeatCount == 0) { keyBits = if (e.action == KeyEvent.ACTION_DOWN) keyBits or Pad.A else keyBits and Pad.A.inv(); sendPad() }
            return true
        }
        // A keyboard: its keys as the PC's (Android's scan codes are Linux's key codes).
        if (keyboard && e.repeatCount == 0 && (e.action == KeyEvent.ACTION_DOWN || e.action == KeyEvent.ACTION_UP)) {
            session?.send(Msg.Key(e.scanCode, e.action == KeyEvent.ACTION_DOWN))
            return true
        }
        return super.dispatchKeyEvent(e)
    }

    /** A quick press and release (the remote's Back as B). */
    private fun tap(bit: Int) {
        keyBits = keyBits or bit; sendPad()
        ui.postDelayed({ keyBits = keyBits and bit.inv(); sendPad() }, 80)
    }

    override fun dispatchGenericMotionEvent(e: MotionEvent): Boolean {
        if (!playing || overlayUp()) return super.dispatchGenericMotionEvent(e)
        val src = e.source
        if ((src and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK && e.action == MotionEvent.ACTION_MOVE) {
            padDevice = e.deviceId
            lx = PadMap.stick(e.getAxisValue(MotionEvent.AXIS_X), false)
            ly = PadMap.stick(e.getAxisValue(MotionEvent.AXIS_Y), true)
            rx = PadMap.stick(e.getAxisValue(MotionEvent.AXIS_Z), false)
            ry = PadMap.stick(e.getAxisValue(MotionEvent.AXIS_RZ), true)
            lt = PadMap.trigger(maxOf(e.getAxisValue(MotionEvent.AXIS_LTRIGGER), e.getAxisValue(MotionEvent.AXIS_BRAKE)))
            rt = PadMap.trigger(maxOf(e.getAxisValue(MotionEvent.AXIS_RTRIGGER), e.getAxisValue(MotionEvent.AXIS_GAS)))
            hatBits = PadMap.hat(e.getAxisValue(MotionEvent.AXIS_HAT_X), e.getAxisValue(MotionEvent.AXIS_HAT_Y))
            if (PadMap.menuChord(keyBits or hatBits)) { showMenu(true); return true }
            sendPad()
            return true
        }
        if ((src and InputDevice.SOURCE_MOUSE) == InputDevice.SOURCE_MOUSE) { mouse(e); return true }
        return super.dispatchGenericMotionEvent(e)
    }

    private fun sendPad() {
        val m = Msg.Pad(keyBits or hatBits, lt, rt, lx, ly, rx, ry)
        if (m == lastPad) return
        lastPad = m
        session?.send(m)
    }

    /** Where on the PC's screen a point of the TV's is. */
    private fun at(x: Float, y: Float): Msg.At {
        val w = surfaceView.width.coerceAtLeast(1); val h = surfaceView.height.coerceAtLeast(1)
        val px = (x - surfaceView.left).toInt().coerceIn(0, w - 1); val py = (y - surfaceView.top).toInt().coerceIn(0, h - 1)
        return Msg.At(px, py, w, h)
    }

    private fun mouse(e: MotionEvent) {
        val s = session ?: return
        when (e.actionMasked) {
            MotionEvent.ACTION_HOVER_MOVE, MotionEvent.ACTION_MOVE -> s.send(at(e.x, e.y))
            MotionEvent.ACTION_SCROLL -> {
                val v = e.getAxisValue(MotionEvent.AXIS_VSCROLL)
                if (v != 0f) s.send(Msg.Scroll(if (v > 0) maxOf(1, v.toInt()) else minOf(-1, v.toInt())))
            }
            MotionEvent.ACTION_BUTTON_PRESS, MotionEvent.ACTION_BUTTON_RELEASE -> {
                val b = PadMap.mouseButton(e.actionButton)
                if (b != 0) { s.send(at(e.x, e.y)); s.send(Msg.Button(b, e.actionMasked == MotionEvent.ACTION_BUTTON_PRESS)) }
            }
        }
        mouseButtons = e.buttonState
    }

    private fun touch(v: View, e: MotionEvent) {
        if (!playing || overlayUp()) return
        val s = session ?: return
        val x = e.x + v.left; val y = e.y + v.top
        val t = SystemClock.uptimeMillis()
        val out = when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                ui.removeCallbacks(longPress); ui.postDelayed(longPress, TouchMap.LONG_MS)
                touchMap.down(at(x, y), x, y, t)
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                ui.removeCallbacks(longPress)
                touchMap.secondDown(avgY(e) + v.top, t)
            }
            MotionEvent.ACTION_MOVE -> {
                val msgs = touchMap.move(at(x, y), x, y, e.pointerCount, avgY(e) + v.top)
                if (touchMap.dragging) ui.removeCallbacks(longPress)
                msgs
            }
            MotionEvent.ACTION_UP -> { ui.removeCallbacks(longPress); touchMap.up(at(x, y), t) }
            MotionEvent.ACTION_CANCEL -> { ui.removeCallbacks(longPress); touchMap.cancel() }
            else -> emptyList()
        }
        out.forEach { s.send(it) }
    }

    private fun avgY(e: MotionEvent): Float {
        var sum = 0f
        for (i in 0 until e.pointerCount) sum += e.getY(i)
        return sum / e.pointerCount.coerceAtLeast(1)
    }

    /** The PC's rumble on the controller that last played (when it has a motor). */
    private fun rumbleNow(low: Int, high: Int) {
        val dev = InputDevice.getDevice(padDevice) ?: return
        try {
            @Suppress("DEPRECATION")
            val vib = dev.vibrator
            if (!vib.hasVibrator()) return
            val amp = (maxOf(low, high) / 257).coerceIn(0, 255)
            if (amp == 0) vib.cancel() else vib.vibrate(VibrationEffect.createOneShot(200, amp))
        } catch (_: Exception) {}
    }

    // ------------------------------------------------------------------ the look (plain; Hearth TV's colours)

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    private fun round(fill: Int, r: Float, stroke: Int, strokeColor: Int) = GradientDrawable().apply {
        setColor(fill); cornerRadius = r * resources.displayMetrics.density
        if (stroke > 0) setStroke(stroke, strokeColor)
    }

    private fun text(s: String, sp: Float, color: Int, bold: Boolean = false) = TextView(this).apply {
        text = s; textSize = sp; setTextColor(color); if (bold) typeface = Typeface.DEFAULT_BOLD
    }

    /** A button the remote, a controller, a mouse and touch all work; its focus ring always shows. */
    private fun button(label: String, onClick: () -> Unit) = Button(this).apply {
        text = label; isAllCaps = false; textSize = 18f; setTextColor(Color.WHITE)
        isFocusable = true; isFocusableInTouchMode = true
        background = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_focused), round(ACCENT, 12f, dp(3), Color.WHITE))
            addState(intArrayOf(android.R.attr.state_pressed), round(ACCENT, 12f, 0, 0))
            addState(intArrayOf(), round(CARD2, 12f, 0, 0))
        }
        setPadding(dp(28), dp(12), dp(28), dp(12))
        setOnClickListener { onClick() }
    }

    private fun buildPanel() {
        panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = round(CARD, 20f, 0, 0)
            setPadding(dp(40), dp(32), dp(40), dp(32))
        }
        title = text("", 28f, Color.WHITE, bold = true)
        panel.addView(title)
        panel.addView(View(this), LinearLayout.LayoutParams(1, dp(16)))
        for (st in listOf(HsProto.STEP_REACH, HsProto.STEP_START, HsProto.STEP_PICTURE, HsProto.STEP_SOUND, HsProto.STEP_CONTROLS)) {
            val v = text("", 18f, MUTED)
            v.setPadding(0, dp(6), 0, dp(6))
            stepViews[st] = v
            panel.addView(v)
        }
        why = text("", 18f, BAD).apply { setPadding(0, dp(16), 0, 0); visibility = View.GONE }
        panel.addView(why)
        buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(24), 0, 0) }
        panel.addView(buttons)
        // Fits a narrow screen too (the truck's is portrait): never wider than the screen.
        root.addView(panel, FrameLayout.LayoutParams(minOf(dp(720), resources.displayMetrics.widthPixels - dp(32)), ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
    }

    private fun showButtons(l: List<Pair<String, () -> Unit>>) {
        buttons.removeAllViews()
        for ((i, b) in l.withIndex()) {
            val v = button(b.first, b.second)
            buttons.addView(v, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { if (i > 0) marginStart = dp(16) })
        }
        buttons.getChildAt(0)?.requestFocus()
    }

    private fun buildMenu() {
        menu = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = round(CARD, 20f, 0, 0)
            setPadding(dp(40), dp(32), dp(40), dp(32))
            visibility = View.GONE
        }
        menu.addView(text("Playing on this $deviceWord", 24f, Color.WHITE, bold = true).apply { setPadding(0, 0, 0, dp(20)) })
        menu.addView(button("Keep playing") { showMenu(false) })
        menu.addView(View(this), LinearLayout.LayoutParams(1, dp(12)))
        menu.addView(button("End stream") { finish() })
        menu.addView(text(menuHint(), 15f, MUTED).apply { setPadding(0, dp(20), 0, 0) })
        root.addView(menu, FrameLayout.LayoutParams(minOf(dp(520), resources.displayMetrics.widthPixels - dp(32)), ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
    }

    private fun menuHint() = if (packageManager.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN))
        "Tap ⋯ at the top, hold Back, or press Select + Start on a controller, for this menu. Touch: tap to click, hold to right-click, two fingers to scroll."
    else "Hold Back, or press ☰ on the remote or Select + Start on a controller, for this menu."

    companion object {
        private const val CARD = 0xF21F2430.toInt()
        private const val CARD2 = 0xFF2C3340.toInt()
        private const val ACCENT = 0xFFE0702A.toInt()
        private const val OK = 0xFF7FD48A.toInt()
        private const val BAD = 0xFFFF8A80.toInt()
        private const val MUTED = 0xFFA9B0BD.toInt()

    }
}
