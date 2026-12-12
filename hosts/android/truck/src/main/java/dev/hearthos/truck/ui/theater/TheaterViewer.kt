package dev.hearthos.truck.ui.theater

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color as AColor
import android.os.Handler
import android.os.Looper
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import dev.hearthos.theater.AdBlock
import dev.hearthos.theater.TheaterWeb
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.DriveGate
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray

/**
 * Theater's viewer on the truck: the title's page on its own site, with Theater's shared viewer (ad and pop-up
 * blocker, no pop-ups, no ads' redirects; hosts/android-shared/hearth-theater) and Hearth Truck's own Pause video while
 * driving: while it's on and the truck moves, the picture is covered and hidden, and the sound keeps playing.
 */
class ViewerHolder(ctx: Context, private val app: TruckApp, private var startUrl: String) {
    val root = FrameLayout(ctx)
    private val ui = Handler(Looper.getMainLooper())
    private var web: WebView? = null
    private var custom: View? = null
    private var customCb: WebChromeClient.CustomViewCallback? = null
    /** Why the page couldn't be loaded (the viewer says so with Try again), or null. */
    val failed = MutableStateFlow<String?>(null)
    val canGoBack = MutableStateFlow(false)
    /** The page is still opening (how far, 0 to 100) and nothing of it is drawn yet: the viewer says so instead of a
     *  plain black screen; null once the page shows. */
    val opening = MutableStateFlow<Int?>(0)

    init { root.setBackgroundColor(AColor.BLACK); build(startUrl) }

    @SuppressLint("SetJavaScriptEnabled", "AddJavascriptInterface")
    private fun build(url: String) {
        web?.let { root.removeView(it); try { it.destroy() } catch (_: Exception) {} }
        val w = WebView(root.context)
        web = w
        val blockAds = { app.settings.value.value.theaterAdBlock }
        TheaterWeb.setup(w, root.context)
        TheaterWeb.foreground(w)
        opening.value = 0
        TheaterWeb.loadAds(root.context, "theater/adblock.txt")
        val everyFrame = if (blockAds()) TheaterWeb.cleanEveryFrame(w) else false
        // the page cleaner counts the layers it takes away (the shield's count)
        w.addJavascriptInterface(object { @JavascriptInterface fun removed(n: Int) { AdBlock.count(n.coerceIn(0, 50)) } }, "HearthAds")
        w.webViewClient = object : TheaterWeb.Client(url, everyFrame, blockAds, reopen = { u -> ui.post { build(u ?: startUrl) } }, page = { ui.post { failed.value = null; canGoBack.value = web?.canGoBack() == true } }) {
            override fun failed(code: Int, words: String) { ui.post { failed.value = words.ifBlank { "error $code" } } }
            override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) { canGoBack.value = view.canGoBack() }
            override fun onPageCommitVisible(view: WebView, url: String?) { opening.value = null }
            override fun onPageFinished(view: WebView, url: String?) { super.onPageFinished(view, url); opening.value = null }
        }
        w.webChromeClient = object : TheaterWeb.Chrome() {
            override fun onShowCustomView(view: View, callback: CustomViewCallback) {
                custom = view; customCb = callback
                view.setBackgroundColor(AColor.BLACK)
                root.addView(view, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                TheaterNav.fullScreen.value = true
            }
            override fun onProgressChanged(view: WebView, newProgress: Int) { opening.value?.let { opening.value = maxOf(it, newProgress) } }
            override fun onHideCustomView() { custom?.let { root.removeView(it) }; custom = null; customCb = null }
        }
        root.addView(w, 0, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        w.loadUrl(url)
    }

    fun load(url: String) { startUrl = url; failed.value = null; opening.value = 0; web?.loadUrl(url) }
    fun retry() { failed.value = null; opening.value = 0; web?.reload() ?: build(startUrl) }

    /** Back: leaves the page's own full screen, then goes back a page; false when there's nothing to go back to. */
    fun leaveFull(): Boolean { if (custom != null) { customCb?.onCustomViewHidden(); return true }; return false }

    fun back(): Boolean {
        if (leaveFull()) return true
        val w = web ?: return false
        if (w.canGoBack()) { w.goBack(); return true }
        return false
    }

    /**
     * The picture shown or hidden (Pause video while driving). Hidden: nothing of the page is drawn (the view is see-
     * through and a card is drawn over it), and the page keeps running, so its sound keeps playing.
     */
    fun picture(on: Boolean) { root.alpha = if (on) 1f else 0f }

    /** The biggest video on the page: play or pause it (Pause sound on the card). */
    fun playPause(play: Boolean) = web?.evaluateJavascript(VIDEO_JS.replace("ACT", if (play) "v.play()" else "v.pause()"), null)

    /** Where the page's biggest video is ([pos], [dur] in seconds), or nothing when it has none. */
    fun where(got: (Double, Double, Boolean) -> Unit) = web?.evaluateJavascript(VIDEO_JS.replace("ACT", "return [v.currentTime,v.duration,v.paused]")) { r ->
        try { val a = JSONArray(r); got(a.getDouble(0), a.getDouble(1), a.getBoolean(2)) } catch (_: Exception) {}
    }

    fun destroy() {
        try { custom?.let { root.removeView(it) }; customCb?.onCustomViewHidden() } catch (_: Exception) {}
        web?.let { root.removeView(it); try { it.stopLoading(); it.destroy() } catch (_: Exception) {} }
        web = null
    }

    companion object {
        /** The page's biggest video (as Hearth TV's viewer finds it; one inside another site's frame isn't reached). */
        const val VIDEO_JS = "(function(){var v=[].slice.call(document.querySelectorAll('video')).sort(function(a,b){return b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight})[0];if(!v)return null;ACT})()"
    }
}

/**
 * The viewer's page lives while the viewer is on the screen, across full screen and back (the bar comes and goes, so
 * the screen is drawn anew, and the page mustn't load again); let go half a second after the viewer leaves.
 */
object ViewerKeep {
    private var holder: ViewerHolder? = null
    private var key: TheaterNav.Open? = null
    private var showing = 0
    private val ui = Handler(Looper.getMainLooper())
    /** Where you got to, kept when the viewer goes. */
    var onRelease: (() -> Unit)? = null

    private var app: TruckApp? = null

    fun get(ctx: Context, app: TruckApp, o: TheaterNav.Open): ViewerHolder {
        // no hidden catalog reading beside the page being watched (it shared the page's renderer and slowed it)
        if (key != o) { release(); this.app = app; TheaterReads.hold(app, true); holder = ViewerHolder(ctx, app, o.item.url); key = o }
        return holder!!
    }
    fun shown() { showing++ }
    fun gone() { showing--; ui.postDelayed({ if (showing <= 0) release() }, 500) }
    fun release() {
        onRelease?.invoke(); onRelease = null
        // a moment for the page to say where its video was, then it's let go
        val h = holder
        if (h != null) ui.postDelayed({ h.destroy() }, 600)
        holder = null; key = null
        app?.let { TheaterReads.hold(it, false) }; app = null
        TheaterNav.fullScreen.value = false
    }
}

@Composable
fun TheaterViewerPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val open by TheaterNav.viewing.collectAsState()
    val o = open
    if (o == null) { LaunchedEffect(Unit) { go(Page.Theater) }; return }
    val full by TheaterNav.fullScreen.collectAsState()
    val d = rememberDrive(app)
    val data by app.theater.data.collectAsState()
    val site = data.site(o.site)
    val kept = data.kept(o.site, o.item.url)
    val holder = remember(o) { ViewerKeep.get(ctx, app, o) }
    val failed by holder.failed.collectAsState()
    val canBack by holder.canGoBack.collectAsState()
    val opening by holder.opening.collectAsState()
    var soundPaused by remember(o) { mutableStateOf(false) }
    // the GPS every second while the viewer is open (a parked truck's speed stays fresh)
    DisposableEffect(Unit) { app.gpsEverySecond(true); onDispose { app.gpsEverySecond(false) } }
    // where you got to, kept for Continue (every 30 s and when you leave)
    fun keepPlace() = holder.where { pos, dur, _ -> app.theater.change { progress(o.site, o.item.url, pos, dur) } }
    DisposableEffect(holder) { ViewerKeep.shown(); ViewerKeep.onRelease = { keepPlace() }; onDispose { ViewerKeep.gone() } }
    LaunchedEffect(holder) { while (true) { delay(30_000); keepPlace() } }
    LaunchedEffect(d.video) { holder.picture(d.video) }
    BackHandler(enabled = full || canBack) { if (full) { holder.leaveFull(); TheaterNav.fullScreen.value = false } else holder.back() }
    Column(Modifier.fillMaxSize().background(Color.Black)) {
        if (!full) Row(Modifier.fillMaxWidth().height(120.dp).background(mix(l.fx?.bgMid ?: l.bg, Color.Black, 0.5f)).padding(horizontal = 26.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            StripButton("chl") { go(if (TheaterNav.title.value != null) Page.TheaterTitle else Page.Theater) }
            Column(Modifier.weight(1f)) {
                Text(o.item.title, color = l.text, fontSize = 28.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(site?.name ?: dev.hearthos.theater.CatalogRules.hostName(o.item.url), color = l.soft, fontSize = 20.sp, maxLines = 1)
            }
            Shield(app, short = true)
            if (o.item.url != site?.url) StripButton("star", if (kept?.fav == true) Color(0xFFFFD36B) else l.text) { app.theater.change { favorite(o.site, o.item, kept?.fav != true, System.currentTimeMillis()) } }
            StripButton("full") { TheaterNav.fullScreen.value = true }
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            AndroidView({ (holder.root.parent as? android.view.ViewGroup)?.removeView(holder.root); holder.root }, Modifier.fillMaxSize())
            // never a plain black screen while the page opens: which site, and how far it's got
            val op = opening
            if (op != null && failed == null && d.video) Column(Modifier.align(Alignment.Center).padding(60.dp).clip(RoundedCornerShape(36.dp)).background(l.fx?.glass ?: l.panel).padding(50.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(20.dp)) {
                Text("Opening ${site?.name ?: dev.hearthos.theater.CatalogRules.hostName(o.item.url)}…", color = l.text, fontSize = 32.sp)
                Box(Modifier.size(420.dp, 10.dp).clip(RoundedCornerShape(5.dp)).background(l.line)) {
                    Box(Modifier.fillMaxWidth(op.coerceIn(3, 100) / 100f).height(10.dp).background(l.accent))
                }
                Lab(if (op < 10) "Waiting for the site to answer" else "Loading the page ($op %)", 22.sp, l.soft)
            }
            failed?.let { why ->
                Column(Modifier.align(Alignment.Center).padding(60.dp).clip(RoundedCornerShape(36.dp)).background(l.fx?.glass ?: l.panel).padding(50.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(20.dp)) {
                    Text("The page couldn't be loaded", color = l.text, fontSize = 36.sp)
                    Lab("${site?.name ?: "The site"} didn't answer ($why). Check the internet, then try again.", 24.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                        ActButton("Try again", prime = true) { holder.retry() }
                        ActButton("Back to Theater") { go(Page.Theater) }
                    }
                }
            }
            if (!d.video) DriveCover(d, soundPaused, { soundPaused = !soundPaused; holder.playPause(!soundPaused) }) { go(Page.Theater) }
            if (full) Box(Modifier.align(Alignment.TopEnd).padding(20.dp)) { StripButton("unfull") { holder.leaveFull(); TheaterNav.fullScreen.value = false } }
        }
    }
}

@Composable
private fun StripButton(icon: String, color: Color? = null, onClick: () -> Unit) {
    val l = LocalLook.current
    Box(Modifier.size(84.dp).clip(RoundedCornerShape(24.dp)).background(l.fx?.glass ?: l.panel).border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(24.dp)).clickable(onClick = onClick), contentAlignment = Alignment.Center) {
        Icon(icon, color ?: l.text, 40.dp, stroke = 2f)
    }
}

/**
 * Board 3a · "Video pauses while driving — sound keeps playing": over the whole page (nothing of it shows), with why
 * (the speed, the gear and where they came from), Pause sound, Back to Theater, and where the setting is.
 */
@Composable
fun DriveCover(d: DriveGate.State, soundPaused: Boolean, sound: () -> Unit, back: () -> Unit) {
    val l = LocalLook.current
    Box(Modifier.fillMaxSize().background(mix(l.fx?.bgMid ?: l.bg, Color.Black, 0.6f)).clickable(interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null) {}) {
        Column(
            Modifier.align(Alignment.TopCenter).padding(start = 70.dp, end = 70.dp, top = 180.dp).fillMaxWidth().clip(RoundedCornerShape(40.dp))
                .background(mix(l.fx?.bgMid ?: l.bg, l.accent, 0.10f)).border(1.dp, l.accent.copy(alpha = 0.55f), RoundedCornerShape(40.dp)).padding(56.dp),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            Icon("truck", l.accent, 110.dp)
            Text("Video pauses while driving —\nsound keeps playing", color = l.text, fontSize = 50.sp, lineHeight = 58.sp, textAlign = TextAlign.Center)
            // why, from the real readings: "Moving · 38 mph · D · from the CAN box"
            dev.hearthos.truck.ui.boards.StripPill {
                dev.hearthos.truck.ui.boards.GlowDot(l.warn)
                Text(DriveGate.line(d), color = l.text, fontSize = 26.sp, maxLines = 1)
            }
            Lab(when (d.why) {
                DriveGate.Why.Checking -> "Checking the truck's speed (the CAN box, the OBD adapter, then the GPS). The picture comes back by itself when it says you're parked."
                DriveGate.Why.NoSpeed -> "The truck's speed isn't being read (CAN box, OBD and GPS are quiet), so the picture stays hidden until it says you're parked."
                DriveGate.Why.InGear -> "Put it in Park and the picture comes back by itself."
                DriveGate.Why.Settling -> "Stopped: the picture comes back in a moment if you stay stopped."
                else -> "The picture comes back by itself when you stop in Park (P and 0 mph)."
            }, 26.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                ActButton(if (soundPaused) "Play sound" else "Pause sound", Modifier.weight(1f), icon = if (soundPaused) "play" else "pause", onClick = sound)
                ActButton("Back to Theater", Modifier.weight(1f), icon = "chl", onClick = back)
            }
            Lab("Settings › Theater › Pause video while driving: On", 21.sp, l.muted)
        }
    }
}
