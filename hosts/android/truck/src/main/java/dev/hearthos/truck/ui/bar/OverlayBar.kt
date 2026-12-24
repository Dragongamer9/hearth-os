package dev.hearthos.truck.ui.bar

import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.WindowManager
import android.widget.Toast
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.border
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import dev.hearthos.truck.MainActivity
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.followed
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.ClimateDriver
import dev.hearthos.truck.data.ClimateSender
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.StereoKeys
import dev.hearthos.truck.data.StereoVolume
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckLog
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.LocalStyle
import dev.hearthos.truck.ui.StyleNow
import dev.hearthos.truck.ui.styleLook
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** What a window outside an activity needs for Compose (a lifecycle and saved state). */
private class OverlayOwner : LifecycleOwner, SavedStateRegistryOwner {
    private val registry = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = registry
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry
    fun start() { saved.performRestore(null); registry.currentState = Lifecycle.State.RESUMED }
    fun stop() { registry.currentState = Lifecycle.State.DESTROYED }
}

/**
 * Hearth Truck's bar over every other app (the owner, Dec 11: "i want our bottom bar to replace the stock one too"):
 * a "Display over other apps" window at the bottom (the Side bar up the right edge) while another app is in front,
 * hidden while Hearth Truck itself is. Home opens Hearth Truck, Back goes back in the app in front (screen control or
 * Shizuku), Apps and Recents (Open apps), the truck's climate and the volume. The stereo's own bars are left alone
 * and this one sits just above them: the stereo's switch for its bars (persist.sys.show_navigationbar, a system
 * property) can only be changed with root, so nothing here can hide them for other apps, and there's always a way
 * back even if this window goes away. On by default since Dec 11 (the owner asked); untested on the stereo.
 */
object OverlayBar {
    private var view: ComposeView? = null
    private var owner: OverlayOwner? = null
    private val main = Handler(Looper.getMainLooper())

    fun allowed(ctx: Context) = Settings.canDrawOverlays(ctx)

    /** Our bar's window size in pixels (width, height) the last time it was laid out, or null. */
    @Volatile var sizePx: Pair<Int, Int>? = null

    /** Our bar is on screen now (checked live: the window is added). */
    val showing: Boolean get() = view != null

    private fun open(ctx: Context, screen: String) = runCatching {
        ctx.startActivity(Intent(ctx, MainActivity::class.java).putExtra("screen", screen).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT))
    }

    private fun say(ctx: Context, words: String?) { if (words != null) main.post { Toast.makeText(ctx, words, Toast.LENGTH_LONG).show() } }

    /** Shows it (when it's on and allowed); nothing when it's already there. */
    fun show(app: TruckApp) {
        val s = app.settings.value.value
        if (view != null || !s.overlayBar || !allowed(app)) return
        // Hide by hand lasts while you're in other apps; coming back to Hearth Truck and out again shows the bar
        BarHide.byHand.value = false; BarHide.peekUntil.value = 0L
        val wm = app.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        val o = OverlayOwner().also { it.start() }
        val layout0 = Layout.of(s.layout)
        val side = BarStyle.of(s.bar, layout0) == BarStyle.Side
        val cv = ComposeView(app).apply {
            setViewTreeLifecycleOwner(o)
            setViewTreeSavedStateRegistryOwner(o)
            setContent {
                val st by app.settings.value.collectAsState()
                val fl = st.followed(dev.hearthos.truck.data.PcFollow.now.collectAsState().value)
                val r by TruckData.readings.collectAsState()
                val vol by StereoVolume.now.collectAsState()
                val layout = Layout.of(st.layout)
                val bar = BarStyle.of(st.bar, layout)
                val why = androidx.compose.runtime.remember { ClimateSender.whyNot(app) }
                // the quick switch over other apps: a pick brings that one up full screen; the one in front is lit
                val qFront by dev.hearthos.truck.data.QuickSwitch.front.collectAsState()
                val qLast by app.quick.last.collectAsState()
                val qCur by app.quick.current.collectAsState()
                val qOpts = dev.hearthos.truck.data.QuickSwitch.opts(st)
                val qSwapTo = dev.hearthos.truck.data.flipTarget(qFront ?: qCur, qLast)
                if (qOpts.bar || qOpts.pages || qOpts.swap) androidx.compose.runtime.LaunchedEffect(Unit) { QuickOverlay.watchFront(app) }
                val ctl = BarCtl(
                    climate = r.climate, climateWhyNot = why, vol = vol, moving = (r.speedMph ?: r.gpsMph ?: 0.0) > 3.0,
                    home = { open(app, "Main") },
                    back = { app.scope.launch(Dispatchers.IO) { say(app, StereoKeys.back()) } },
                    apps = { open(app, "Apps") },
                    openClimate = { open(app, "Climate") },
                    press = { k -> if (why != null) say(app, why) else ClimateSender.press(app, k) },
                    volStep = { d -> StereoVolume.step(app, d) },
                    mute = { StereoVolume.toggleMute(app) },
                    setVol = { v -> StereoVolume.set(app, v) },
                    recents = { open(app, "OpenApps") }, // Hearth Truck's own Open apps page, never Android's Recents
                    air = { m -> if (why != null) say(app, why) else ClimateDriver.setAir(app, m) { out -> if (!out.ok) say(app, out.words) } },
                    sync = st.syncTemps,
                    toggleSync = { val on = !st.syncTemps; if (app.settings.change { copy(syncTemps = on) } && on) ClimateDriver.sync(app) },
                    maps = { dev.hearthos.truck.ui.boards.openMapsApp(app, app) },
                    music = { dev.hearthos.truck.ui.boards.openPlayerApp(app) },
                    stock = { openStockNow(app) },
                    outsideF = r.outsideF,
                    openQuick = { open(app, "Quick") }, search = { dev.hearthos.truck.data.QuickSearch.ask.value = true; open(app, "Quick") },
                    quick = qOpts, showing = qFront, pick = { a -> QuickGo.overApps(app, a) }, swapTo = qSwapTo,
                    swap = { QuickGo.overApps(app, qSwapTo) }, swapHold = { QuickOverlay.showWedges(app) },
                )
                val k = resources.displayMetrics.widthPixels / 1200f
                CompositionLocalProvider(
                    LocalDensity provides Density(k, 1f), LocalLook provides dev.hearthos.truck.ui.pageLook(fl.colors, layout, dev.hearthos.truck.data.BgMode.of(fl.background), dev.hearthos.truck.data.Sun.isNight(app.place.value, System.currentTimeMillis(), java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY)), fl.hearthLook), LocalStyle provides StyleNow(layout, bar, st.sideBarLeft), LocalOverlay provides true,
                ) {
                    val side = bar == BarStyle.Side
                    // "Apps go full screen": our bar hides (by hand, or while the app in front is full screen); a thin
                    // edge strip brings it back for a few seconds, so Home and Back are always one swipe away
                    val hideable = st.appsUnderBar == "full"
                    val byHand by BarHide.byHand.collectAsState()
                    val immersive by BarHide.immersive.collectAsState()
                    val peekUntil by BarHide.peekUntil.collectAsState()
                    var now by androidx.compose.runtime.remember { androidx.compose.runtime.mutableLongStateOf(System.currentTimeMillis()) }
                    androidx.compose.runtime.LaunchedEffect(peekUntil) { now = System.currentTimeMillis(); val left = peekUntil - now; if (left > 0) { kotlinx.coroutines.delay(left + 50); now = System.currentTimeMillis() } }
                    if (BarHide.hidden(hideable, byHand, immersive, peekUntil, now)) EdgeStrip(side) { BarHide.peek() }
                    else Box((if (side) Modifier.fillMaxHeight() else Modifier.fillMaxWidth()).then(if (hideable) Modifier.keepPeeking() else Modifier)) {
                        BarOnly(bar, ctl)
                        if (hideable) HideTab(Modifier.align(if (side) androidx.compose.ui.Alignment.BottomStart else androidx.compose.ui.Alignment.TopEnd)) { BarHide.hideByHand() }
                    }
                }
            }
        }
        val lp = WindowManager.LayoutParams(
            if (side) WindowManager.LayoutParams.WRAP_CONTENT else WindowManager.LayoutParams.MATCH_PARENT,
            if (side) WindowManager.LayoutParams.MATCH_PARENT else WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = if (side) (if (s.sideBarLeft) Gravity.START else Gravity.END) else Gravity.BOTTOM
            // our bar sits on the cutout ("Apps stop above our bar"), never pushed off it
            if (android.os.Build.VERSION.SDK_INT >= 30) layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            // the root watchdog (StockBars) looks for this window's name to know our bar is up
            title = dev.hearthos.truck.data.StockBars.WINDOW
            // sits just above the stereo's own bars (never under them): this stereo keeps its bars switch
            // (persist.sys.show_navigationbar) to system apps, so they can't be hidden for other apps without root
            if (android.os.Build.VERSION.SDK_INT >= 30) setFitInsetsTypes(android.view.WindowInsets.Type.navigationBars() or android.view.WindowInsets.Type.statusBars())
        }
        // an app going full screen hides the system bars: our bar follows it in "Apps go full screen"
        cv.setOnApplyWindowInsetsListener { v, insets -> BarHide.insets(insets); v.onApplyWindowInsets(insets) }
        // its real size, for the cutout ("Apps stop above our bar" keeps apps exactly this far away)
        cv.addOnLayoutChangeListener { v, _, _, _, _, _, _, _, _ -> if (v.width > 0 && v.height > 0) sizePx = v.width to v.height }
        runCatching { wm.addView(cv, lp) }
            .onSuccess {
                view = cv; owner = o; TruckLog.log("bar over other apps: shown")
                // B's pull tabs on the screen's edges ride with our bar
                QuickOverlay.showTabs(app)
                // the stereo's bars switched off: if anything turned the setting back on, it goes off again (and it's logged)
                if (s.stockBarsOffAtRestart) app.scope.launch(Dispatchers.IO) { dev.hearthos.truck.data.StockBars.reapply(app.filesDir, "when our bar came up")?.let { app.stockBars.value = it } }
            }
            .onFailure { o.stop(); TruckLog.log("bar over other apps: couldn't show it: ${it.message}") }
    }

    fun hide(ctx: Context) {
        QuickOverlay.hideAll(ctx)
        val v = view ?: return
        runCatching { (ctx.applicationContext.getSystemService(Context.WINDOW_SERVICE) as WindowManager).removeView(v) }
        owner?.stop(); view = null; owner = null; sizePx = null
    }
}

/** Whether a bar is drawn over other apps (its climate panels then open Hearth Truck's climate page instead). */
val LocalOverlay = androidx.compose.runtime.staticCompositionLocalOf { false }

/**
 * Our bar hiding for full-screen apps (the owner, Dec 12: "a way to hide our bar so an app can be completely full
 * screen"): Hide on the bar, or the app in front going full screen; a swipe up (or a tap) on the bottom edge shows it
 * for a few seconds. Only in Settings' "Apps go full screen".
 */
object BarHide {
    val byHand = kotlinx.coroutines.flow.MutableStateFlow(false)
    val immersive = kotlinx.coroutines.flow.MutableStateFlow(false)
    val peekUntil = kotlinx.coroutines.flow.MutableStateFlow(0L)
    private var sawStatusBar = false
    const val PEEK_MS = 6000L

    /** Whether the bar is folded to its edge strip now. */
    fun hidden(hideable: Boolean, byHand: Boolean, immersive: Boolean, peekUntil: Long, now: Long): Boolean =
        hideable && (byHand || immersive) && now >= peekUntil

    fun hideByHand() { byHand.value = true; peekUntil.value = 0L }
    fun peek() { peekUntil.value = System.currentTimeMillis() + PEEK_MS }

    /** The app in front hid the status bar (only after it's been seen, so a stereo without one never hides our bar). */
    fun insets(i: android.view.WindowInsets) {
        if (android.os.Build.VERSION.SDK_INT < 30) return
        val shown = i.isVisible(android.view.WindowInsets.Type.statusBars())
        if (shown) sawStatusBar = true
        val full = sawStatusBar && !shown
        if (immersive.value != full) immersive.value = full
    }
}

/** The thin edge our hidden bar leaves: a swipe up (or a tap) brings the bar back. */
@androidx.compose.runtime.Composable
private fun EdgeStrip(side: Boolean, show: () -> Unit) {
    val l = LocalLook.current
    Box(
        (if (side) Modifier.fillMaxHeight().width(18.dp) else Modifier.fillMaxWidth().height(18.dp))
            .pointerInput(Unit) { detectDragGestures { _, d -> if ((side && d.x < -6) || (!side && d.y < -6)) show() } }
            .pointerInput(Unit) { detectTapGestures { show() } },
        contentAlignment = androidx.compose.ui.Alignment.Center,
    ) { Box(Modifier.size(if (side) 5.dp else 90.dp, if (side) 90.dp else 5.dp).clip(RoundedCornerShape(3.dp)).background(l.soft.copy(alpha = 0.45f))) }
}

/** Hide, on our bar (folds it to the edge strip until a swipe up). */
@androidx.compose.runtime.Composable
private fun HideTab(modifier: Modifier, hide: () -> Unit) {
    val l = LocalLook.current
    Box(modifier.padding(6.dp).size(64.dp, 34.dp).clip(RoundedCornerShape(17.dp)).background(Color.Black.copy(alpha = 0.45f)).clickable(onClick = hide), contentAlignment = androidx.compose.ui.Alignment.Center) {
        androidx.compose.material3.Text("Hide ▾", color = l.text, fontSize = 14.sp)
    }
}

/** While the bar is shown after a swipe, every touch on it keeps it up a few seconds more. */
private fun Modifier.keepPeeking(): Modifier = this.pointerInput(Unit) {
    awaitEachGesture { awaitFirstDown(requireUnconsumed = false); if (BarHide.peekUntil.value > 0) BarHide.peek() }
}

/**
 * The quick switch's own windows over other apps (docs/mockups/hearth-truck-quick-switch): B's pull tabs on the screen's
 * left and right edges naming the one before and after the app in front (tap it or pull it in), and C's wedges when Swap
 * is held on our bar (a tap on one picks it; anywhere else closes them).
 */
object QuickOverlay {
    private val windows = mutableMapOf<String, Pair<ComposeView, OverlayOwner>>()
    private val main = Handler(Looper.getMainLooper())

    private fun add(app: TruckApp, key: String, lp: WindowManager.LayoutParams, body: @androidx.compose.runtime.Composable () -> Unit) {
        if (windows.containsKey(key) || !OverlayBar.allowed(app)) return
        val wm = app.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        val o = OverlayOwner().also { it.start() }
        val cv = ComposeView(app).apply {
            setViewTreeLifecycleOwner(o)
            setViewTreeSavedStateRegistryOwner(o)
            setContent {
                val st by app.settings.value.collectAsState()
                val fl = st.followed(dev.hearthos.truck.data.PcFollow.now.collectAsState().value)
                val layout = Layout.of(st.layout)
                val k = resources.displayMetrics.widthPixels / 1200f
                CompositionLocalProvider(
                    LocalDensity provides Density(k, 1f), LocalLook provides dev.hearthos.truck.ui.pageLook(fl.colors, layout, dev.hearthos.truck.data.BgMode.of(fl.background), false, fl.hearthLook), LocalOverlay provides true,
                ) { body() }
            }
        }
        lp.title = "Hearth Truck quick switch"
        runCatching { wm.addView(cv, lp) }.onSuccess { windows[key] = cv to o }.onFailure { o.stop(); TruckLog.log("quick switch window $key: ${it.message}") }
    }

    private fun remove(ctx: Context, key: String) {
        val (v, o) = windows.remove(key) ?: return
        runCatching { (ctx.applicationContext.getSystemService(Context.WINDOW_SERVICE) as WindowManager).removeView(v) }
        o.stop()
    }

    private fun params(w: Int, h: Int, gravity: Int) = WindowManager.LayoutParams(
        w, h, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE, PixelFormat.TRANSLUCENT,
    ).apply { this.gravity = gravity }

    /** B's pull tabs: one window on each edge, empty (nothing to touch) unless B is on and one of the three is in front. */
    fun showTabs(app: TruckApp) {
        val s = app.settings.value.value
        // the side bar's rail (on the left or the right): the tab on its edge sits just inside it (never on top of it)
        val rail = BarStyle.of(s.bar, Layout.of(s.layout)) == BarStyle.Side
        val railPx = (140 * app.resources.displayMetrics.widthPixels / 1200f).toInt()
        for (right in listOf(false, true)) {
            val lp = params(WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT, (if (right) Gravity.END else Gravity.START) or Gravity.CENTER_VERTICAL)
            if (rail && right != s.sideBarLeft) lp.x = railPx
            add(app, if (right) "tab-right" else "tab-left", lp) {
                val st by app.settings.value.collectAsState()
                val fl = st.followed(dev.hearthos.truck.data.PcFollow.now.collectAsState().value)
                val front by dev.hearthos.truck.data.QuickSwitch.front.collectAsState()
                val opts = dev.hearthos.truck.data.QuickSwitch.opts(st)
                val (before, after) = dev.hearthos.truck.data.neighbors(front)
                val to = if (right) after else before
                if (opts.pages && to != null) PullTab(to, right) { QuickGo.overApps(app, to) }
            }
        }
    }

    /** C held over another app: the wedges over the whole screen. */
    fun showWedges(app: TruckApp) {
        main.post {
            add(app, "wedges", params(WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT, Gravity.TOP or Gravity.START)) {
                androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
                    val st by app.settings.value.collectAsState()
                    val fl = st.followed(dev.hearthos.truck.data.PcFollow.now.collectAsState().value)
                    val c = androidx.compose.ui.geometry.Offset(constraints.maxWidth / 2f, constraints.maxHeight * wedgeHubY(BarStyle.of(st.bar, Layout.of(st.layout)) == BarStyle.Side))
                    Wedges(c, dev.hearthos.truck.data.QuickSwitch.demoHover, emptySet(), { a -> remove(app, "wedges"); QuickGo.overApps(app, a) }) { remove(app, "wedges") }
                }
            }
        }
    }

    fun hideAll(ctx: Context) { windows.keys.toList().forEach { remove(ctx, it) } }

    /**
     * Which of the three is in front, checked live while our bar is up (with Shizuku: the front app's package); without
     * Shizuku it stays the one Hearth Truck last brought up. Another app in front: none.
     */
    suspend fun watchFront(app: TruckApp) {
        while (true) {
            if (dev.hearthos.truck.data.QuickSwitch.demo == null && QuickGo.shizuku()) {
                val pkg = kotlinx.coroutines.withContext(Dispatchers.IO) { runCatching { StereoKeys.openTasks().firstOrNull { it.pkg != app.packageName }?.pkg }.getOrNull() }
                if (pkg != null) dev.hearthos.truck.data.QuickSwitch.front.value = dev.hearthos.truck.data.frontOf(pkg, app.settings.value.value.mapsApp, dev.hearthos.truck.data.Music.now.value?.pkg)
            }
            kotlinx.coroutines.delay(4000)
        }
    }

}

/** B over a full-screen app: a pull tab on the screen's edge naming the next one; tap it or pull it in. */
@androidx.compose.runtime.Composable
fun PullTab(to: dev.hearthos.truck.data.QApp, right: Boolean, go: () -> Unit) {
    val l = LocalLook.current
    val shape = if (right) RoundedCornerShape(topStart = 30.dp, bottomStart = 30.dp) else RoundedCornerShape(topEnd = 30.dp, bottomEnd = 30.dp)
    androidx.compose.foundation.layout.Column(
        Modifier.width(64.dp).height(260.dp).clip(shape).background(barBrush(l)).border(1.dp, l.fx?.edge ?: l.line, shape)
            .pointerInput(to) { detectTapGestures { go() } }
            .pointerInput(to, right) { detectDragGestures { _, d -> if ((right && d.x < -10) || (!right && d.x > 10)) go() } },
        horizontalAlignment = androidx.compose.ui.Alignment.CenterHorizontally, verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(10.dp, androidx.compose.ui.Alignment.CenterVertically),
    ) {
        dev.hearthos.truck.ui.Icon(if (right) "chl" else "chr", l.soft, 30.dp)
        dev.hearthos.truck.ui.Icon(to.icon, l.accent, 34.dp)
        androidx.compose.material3.Text(to.label, color = l.text, fontSize = 18.sp, maxLines = 1, modifier = Modifier.vertical().rotate(-90f))
    }
}
