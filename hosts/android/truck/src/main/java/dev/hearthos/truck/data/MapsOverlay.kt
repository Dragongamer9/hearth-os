package dev.hearthos.truck.data

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.MotionEvent
import android.view.WindowManager
import android.widget.TextView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * The gauge strip over the map (Maps tab): speed, rpm and coolant in a small rounded strip that floats over Google
 * Maps, Waze or CarPlay, dragged where he wants it. Needs "Display over other apps" (asked on the Maps tab). It only
 * redraws when a reading changes (nothing runs at rest).
 */
object MapsOverlay {
    private val _on = MutableStateFlow(false)
    val on: StateFlow<Boolean> = _on
    private var view: TextView? = null
    private var job: Job? = null
    private val main = Handler(Looper.getMainLooper())

    fun text(r: Readings, turn: NextTurn? = null): String = listOf(
        r.speedMph?.let { "${it.roundToInt()} mph" } ?: "— mph",
        r.rpm?.let { "%,d rpm".format(it.roundToInt()) } ?: "— rpm",
        r.coolantF?.let { "${it.roundToInt()}°F" } ?: "—°F",
    ).joinToString("   ") + (turn?.let { "\n" + it.what + (if (it.detail.isNotBlank()) " · " + it.detail.substringBefore("·").trim() else "") } ?: "")

    @SuppressLint("ClickableViewAccessibility")
    fun show(context: Context) {
        if (view != null || !Settings.canDrawOverlays(context)) return
        val app = context.applicationContext
        val wm = app.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        val tv = TextView(app).apply {
            setTextColor(Color.WHITE); textSize = 20f; typeface = Typeface.DEFAULT_BOLD
            setPadding(36, 18, 36, 18)
            background = GradientDrawable().apply { cornerRadius = 60f; setColor(Color.argb(200, 10, 16, 48)); setStroke(3, Color.argb(160, 111, 232, 255)) }
            text = text(TruckData.readings.value)
        }
        val lp = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP or Gravity.START; x = 40; y = 160 }
        var startX = 0; var startY = 0; var downX = 0f; var downY = 0f
        tv.setOnTouchListener { v, e ->
            when (e.action) {
                MotionEvent.ACTION_DOWN -> { startX = lp.x; startY = lp.y; downX = e.rawX; downY = e.rawY; true }
                MotionEvent.ACTION_MOVE -> { lp.x = startX + (e.rawX - downX).toInt(); lp.y = startY + (e.rawY - downY).toInt(); runCatching { wm.updateViewLayout(v, lp) }; true }
                else -> false
            }
        }
        runCatching { wm.addView(tv, lp) }.onSuccess {
            view = tv
            _on.value = true
            job = CoroutineScope(Dispatchers.Default).launch {
                var last = ""
                kotlinx.coroutines.flow.combine(TruckData.readings, NavListener.turn) { r, n -> text(r, n) }.collect { t ->
                    if (t != last) { last = t; main.post { view?.text = t } }
                }
            }
        }.onFailure { TruckLog.log("gauge strip: couldn't show it: ${it.message}") }
    }

    fun hide(context: Context) {
        job?.cancel(); job = null
        view?.let { v -> runCatching { (context.applicationContext.getSystemService(Context.WINDOW_SERVICE) as WindowManager).removeView(v) } }
        view = null
        _on.value = false
    }
}
