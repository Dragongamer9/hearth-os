package dev.hearthos.truck.ui.boards

import android.widget.Toast
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import dev.hearthos.truck.data.StereoApp
import dev.hearthos.truck.data.StereoNav
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The Stock stereo card's app as it is now: the Console (the truck's factory screen) or the launcher, or why there's none (checked live when shown). */
data class StockNow(val app: StereoApp?, val why: String?, val looked: Boolean)

@Composable
fun rememberStock(): StockNow {
    val ctx = LocalContext.current
    var now by remember { mutableStateOf(StockNow(null, null, false)) }
    LaunchedEffect(Unit) { val (a, w) = withContext(Dispatchers.IO) { StereoNav.stockHome(ctx) }; now = StockNow(a, w, true) }
    return now
}

/** Opens the stock stereo (the truck's factory screen); a toast says why when it can't. */
fun openStock(ctx: android.content.Context, s: StockNow) {
    val words = when {
        s.app != null -> StereoNav.openStock(ctx, s.app)
        !s.looked -> "Still looking for the stock stereo…"
        else -> s.why ?: "The stereo's own home screen wasn't found."
    }
    if (words != null) Toast.makeText(ctx, words, Toast.LENGTH_LONG).show()
}

/**
 * The Stock stereo card (in the home screen's slider, right before Maps; the owner, Dec 12): opens the truck's factory
 * Chevy screen (the stereo's Console app), or the stereo's own launcher when there's no Console. Disabled, with the
 * reason, when neither is there.
 */
@Composable
fun StockStereoCard(modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s = rememberStock()
    val icon by androidx.compose.runtime.produceState<ImageBitmap?>(null, s.app) {
        value = s.app?.let { a -> withContext(Dispatchers.IO) { runCatching { StereoNav.icon(ctx, a)?.toBitmap(192, 192)?.asImageBitmap() }.getOrNull() } }
    }
    val ok = s.app != null
    Box(
        modifier.background(Brush.linearGradient(listOf(mix(l.bg, l.accent, 0.10f), mix(l.bg, Color.Black, 0.25f))))
            .clickable(enabled = ok) { openStock(ctx, s) }.padding(48.dp),
    ) {
        Column(Modifier.align(Alignment.CenterStart)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(150.dp).clip(RoundedCornerShape(34.dp)).background(mix(l.bg, l.text, 0.08f)), contentAlignment = Alignment.Center) {
                    icon?.let { Image(it, null, Modifier.size(120.dp)) } ?: dev.hearthos.truck.ui.Icon("home", if (ok) l.accent else l.muted, 80.dp)
                }
                Spacer(Modifier.width(36.dp))
                Column {
                    Text("Stock stereo", color = if (ok) l.text else l.muted, fontSize = 54.sp)
                    Lab(
                        when {
                            !s.looked -> "Looking for the stock stereo…"
                            ok -> stockWords(s.app!!)
                            else -> s.why!!
                        },
                        24.sp,
                    )
                }
            }
            Spacer(Modifier.height(36.dp))
            dev.hearthos.truck.ui.pages.ChipButton(if (ok) "Open the stock stereo" else "Not available on this stereo", prime = ok, enabled = ok) { openStock(ctx, s) }
        }
    }
}

/**
 * The Stock stereo button over the map, for layouts with no slider (in the same place as the card). Greyed when the
 * stereo's launcher isn't there; tapping it then says why.
 */
@Composable
fun StockStereoButton(modifier: Modifier = Modifier, label: String = "Stock stereo") {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s = rememberStock()
    val ok = s.app != null
    val shape = RoundedCornerShape(20.dp)
    Box(
        modifier.height(56.dp).clip(shape).background(mix(l.bg, Color.Black, 0.2f).copy(alpha = 0.82f)).border(1.dp, l.fx?.edge ?: l.line, shape)
            .clickable { openStock(ctx, s) }.padding(horizontal = 26.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            dev.hearthos.truck.ui.Icon("home", if (ok) l.text else l.muted, 28.dp)
            Text(label, color = if (ok) l.text else l.muted, fontSize = 23.sp)
        }
    }
}

/** What the Stock stereo card says about the app it opens. */
fun stockWords(a: StereoApp): String =
    if (a.pkg + "/" + a.activity in dev.hearthos.truck.data.FACTORY_SCREEN) "Your truck's own Chevy screen: its home, music, phone and settings (${a.label}). Home on the bar brings you back."
    else "The stereo's own screens: its radio, settings and car pages (${a.label}). Home on the bar brings you back."

/**
 * The Stock stereo strip right before the map, on its left (layouts with no slider; the owner, Dec 12): the factory
 * screen's icon and "Stock stereo", one tap. Greyed, and says why on a tap, when it isn't there.
 */
@Composable
fun StockStereoStrip(modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s = rememberStock()
    val ok = s.app != null
    val icon by androidx.compose.runtime.produceState<ImageBitmap?>(null, s.app) {
        value = s.app?.let { a -> withContext(Dispatchers.IO) { runCatching { StereoNav.icon(ctx, a)?.toBitmap(128, 128)?.asImageBitmap() }.getOrNull() } }
    }
    Column(
        modifier.background(Brush.verticalGradient(listOf(mix(l.bg, l.accent, 0.14f), mix(l.bg, Color.Black, 0.3f)))).clickable { openStock(ctx, s) }.padding(horizontal = 10.dp, vertical = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Box(Modifier.size(84.dp).clip(RoundedCornerShape(22.dp)).background(mix(l.bg, l.text, 0.08f)), contentAlignment = Alignment.Center) {
            icon?.let { Image(it, null, Modifier.size(64.dp)) } ?: dev.hearthos.truck.ui.Icon("home", if (ok) l.accent else l.muted, 48.dp)
        }
        Spacer(Modifier.height(12.dp))
        Text("Stock stereo", color = if (ok) l.text else l.muted, fontSize = 21.sp, textAlign = androidx.compose.ui.text.style.TextAlign.Center, maxLines = 2)
    }
}

/** What the live Chevy screen card says when the Console can't show in it (null: it can). */
fun liveStockWhy(isConsole: Boolean, why: String?): String? = when {
    !isConsole -> null
    why == null -> null
    else -> "Your Chevy screen needs Shizuku to show here. $why It shows up here by itself as soon as Shizuku starts; until then, Open full opens it as its own app."
}

/**
 * The Stock stereo card, live (the owner, Dec 12: "can we have it show instead of requiring to open a different app?"):
 * the truck's factory Chevy screen (the Console app) on its own display inside the card, touched in place, like Maps.
 * Expand makes it fill the main screen, Full app opens it as its own app. Without Shizuku it says why, with Open full and
 * Start Shizuku, and fills itself in the moment Shizuku starts. Without the Console (another stereo) it's the plain
 * Stock stereo card (the stereo's own launcher).
 */
@Composable
fun LiveStockCard(modifier: Modifier = Modifier, expandedView: Boolean = false) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val preview = dev.hearthos.truck.ui.bar.LocalPreview.current
    val s = rememberStock()
    val isConsole = s.app?.let { it.pkg + "/" + it.activity in dev.hearthos.truck.data.FACTORY_SCREEN } == true
    if (preview || (s.looked && !isConsole)) { StockStereoCard(modifier); return }
    val live = dev.hearthos.truck.maps.LiveConsole
    val shizuku by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
    var why by remember { mutableStateOf(live.whyNot()) }
    val state by live.state.collectAsState()
    val big by live.expanded.collectAsState()
    var retry by remember { mutableStateOf(0) }
    androidx.compose.runtime.LaunchedEffect(shizuku) {
        why = withContext(Dispatchers.IO) { live.whyNot() }
        val st = live.state.value
        if (why == null && (st is dev.hearthos.truck.maps.MapsState.NeedsShizuku || st is dev.hearthos.truck.maps.MapsState.Failed)) retry++
    }
    val words = liveStockWhy(isConsole, why)
    Box(modifier.background(Color(0xFF15181E))) {
        when {
            !s.looked -> Lab("Looking for the stock stereo…", 24.sp, modifier = Modifier.align(Alignment.Center))
            // the card while the Console fills the main screen: the one display is there
            big && !expandedView -> Column(Modifier.align(Alignment.Center), horizontalAlignment = Alignment.CenterHorizontally) {
                Lab("Your Chevy screen is open full size.", 24.sp)
                Spacer(Modifier.height(14.dp))
                dev.hearthos.truck.ui.pages.ChipButton("Shrink", prime = true) { live.expanded.value = false }
            }
            words != null -> Column(Modifier.fillMaxSize().padding(28.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                Text("Stock stereo", color = l.text, fontSize = 30.sp)
                Spacer(Modifier.height(6.dp))
                Text(words, color = l.soft, fontSize = 19.sp, maxLines = 4, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                Spacer(Modifier.height(16.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    dev.hearthos.truck.ui.pages.ChipButton("Open full", prime = true) { openStock(ctx, s) }
                    if (shizuku.contains("isn't allowed")) dev.hearthos.truck.ui.pages.ChipButton("Allow Shizuku") { dev.hearthos.truck.bridge.Bridge.askShizuku(); dev.hearthos.truck.bridge.ShizukuWatch.check("Allow tapped") }
                    else dev.hearthos.truck.ui.pages.ChipButton(if (shizuku.contains("isn't installed")) "Get Shizuku" else "Start Shizuku") { openShizuku(ctx) }
                }
            }
            else -> {
                val a = s.app!!
                val comp = a.pkg + "/" + a.activity
                val dpi = ctx.resources.displayMetrics.densityDpi
                // the Console's own title strip ("Console", 230 px from the top at 320 dpi; its Chevy picture starts below it,
                // bridge job console-views1) sits above the card's top edge: the screen is that much taller and moved up,
                // so the picture fills the card; touches map by themselves (the view's own coordinates are the screen's)
                val cropPx = consoleTopCrop(dpi)
                val cropDp = with(androidx.compose.ui.platform.LocalDensity.current) { cropPx.toDp() }
                androidx.compose.runtime.key(retry, expandedView) {
                    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize().clipToBounds()) {
                    androidx.compose.ui.viewinterop.AndroidView(
                        factory = { c ->
                            android.view.TextureView(c).apply {
                                var surface: android.view.Surface? = null
                                surfaceTextureListener = object : android.view.TextureView.SurfaceTextureListener {
                                    override fun onSurfaceTextureAvailable(st: android.graphics.SurfaceTexture, w: Int, h: Int) {
                                        st.setDefaultBufferSize(w, h); surface = android.view.Surface(st)
                                        live.showComponent(c, surface!!, w, h, dpi, comp)
                                    }
                                    override fun onSurfaceTextureSizeChanged(st: android.graphics.SurfaceTexture, w: Int, h: Int) {
                                        st.setDefaultBufferSize(w, h); surface?.let { live.showComponent(c, it, w, h, dpi, comp) }
                                    }
                                    override fun onSurfaceTextureDestroyed(st: android.graphics.SurfaceTexture): Boolean { live.hide(gone = true); surface?.release(); surface = null; return true }
                                    override fun onSurfaceTextureUpdated(st: android.graphics.SurfaceTexture) {}
                                }
                                setOnTouchListener { _, ev -> live.touch(ev); true }
                            }
                        },
                        modifier = Modifier.requiredSize(maxWidth, maxHeight + cropDp).offset(y = -cropDp / 2),
                    )
                    }
                }
                when (val st = state) {
                    is dev.hearthos.truck.maps.MapsState.Starting -> Lab("Opening your Chevy screen here…", 24.sp, modifier = Modifier.align(Alignment.Center))
                    is dev.hearthos.truck.maps.MapsState.Failed, is dev.hearthos.truck.maps.MapsState.NeedsShizuku -> Column(Modifier.align(Alignment.Center).clip(RoundedCornerShape(24.dp)).background(l.bg.copy(alpha = 0.88f)).padding(26.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(st.words, color = l.text, fontSize = 21.sp, maxLines = 3)
                        Spacer(Modifier.height(12.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            dev.hearthos.truck.ui.pages.ChipButton("Try again", prime = true) { retry++ }
                            dev.hearthos.truck.ui.pages.ChipButton("Open full") { openStock(ctx, s) }
                        }
                    }
                    else -> {}
                }
                // Expand / Shrink and Full app over the screen's top-right corner
                Row(Modifier.align(Alignment.TopEnd).padding(14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    MapButton(if (expandedView) "Shrink" else "⤢ Expand") { live.expanded.value = !expandedView }
                    MapButton("Full app") { live.expanded.value = false; openStock(ctx, s) }
                }
            }
        }
    }
}

/** How much of the Console's top (its own "Console" title) sits above the card: 230 px at 320 dpi, read on the stereo. */
fun consoleTopCrop(dpi: Int): Int = (230 * dpi / 320f).toInt()
