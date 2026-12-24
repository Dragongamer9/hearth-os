package dev.hearthos.truck.ui.boards

import android.graphics.SurfaceTexture
import android.view.Surface
import android.view.TextureView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.bridge.Bridge
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.Music
import dev.hearthos.truck.data.NowPlaying
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.data.mmss
import dev.hearthos.truck.maps.LiveMaps
import dev.hearthos.truck.maps.MapsState
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.hearth
import dev.hearthos.truck.ui.bar.LocalPreview
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.pages.MapsApps
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

/** Places a part where the mockup has it (x, y, width, height in the mockup's units). */
fun Modifier.at(x: Int, y: Int, w: Int, h: Int): Modifier = this.offset(x.dp, y.dp).size(w.dp, h.dp)

/** An arc on a ring, from 135° round 270° (the mockups' gauges). */
fun DrawScope.ringArc(brush: Brush, c: Offset, r: Float, share: Float, width: Float, total: Float = 270f, start: Float = 135f) {
    if (share <= 0.002f) return
    drawArc(brush, start, total * share.coerceIn(0f, 1f), false, topLeft = Offset(c.x - r, c.y - r), size = Size(r * 2, r * 2), style = Stroke(width, cap = StrokeCap.Round))
}

/** Board 1's speed ring: speed (0–120 mph) on the glowing inner ring, RPM (0–6,000) on the outer, the speed big in the middle. */
@Composable
fun SpeedRing(r: Readings, size: Dp, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val fx = l.fx
    val speed = r.speedMph ?: r.gpsMph
    Box(modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val w = this.size.minDimension
            val c = Offset(this.size.width / 2, this.size.height / 2)
            val rr = w * 300f / 660f; val rs = w * 258f / 660f
            val track = (fx?.track ?: l.soft.copy(alpha = 0.12f))
            ringArc(androidx.compose.ui.graphics.SolidColor(track), c, rr, 1f, w * 16f / 660f)
            ringArc(androidx.compose.ui.graphics.SolidColor(track), c, rs, 1f, w * 30f / 660f)
            r.rpm?.let { ringArc(Brush.sweepGradient(listOf(fx?.rpmA ?: l.accent, fx?.rpmB ?: l.warn, fx?.rpmA ?: l.accent), c), c, rr, (it / 6000.0).toFloat(), w * 16f / 660f) }
            speed?.let {
                val share = (it / 120.0).toFloat()
                val br = Brush.sweepGradient(listOf(fx?.glow ?: l.accent, l.accent, fx?.glow ?: l.accent), c)
                drawArc(l.accent.copy(alpha = 0.18f), 135f, 270f * share.coerceIn(0f, 1f), false, topLeft = Offset(c.x - rs, c.y - rs), size = Size(rs * 2, rs * 2), style = Stroke(w * 46f / 660f, cap = StrokeCap.Round))
                ringArc(br, c, rs, share, w * 30f / 660f)
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.offset(y = (size.value * 0.03f).dp)) {
            Big(speed?.roundToInt()?.toString() ?: "--", (size.value * 0.35f).sp)
            Text("mph", color = l.soft, fontSize = (size.value * 0.061f).sp)
            Spacer(Modifier.height((size.value * 0.06f).dp))
            Text(listOfNotNull(r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) } ?: "rpm --").joinToString(" · "), color = l.text, fontSize = (size.value * 0.061f).sp)
        }
    }
}

/** Board 1's truck from above: the body, windshield, cab and bed, the four tires lit by pressure with their psi beside. */
@Composable
fun TruckAbove(r: Readings, wantFront: Double, wantRear: Double, lowBy: Double, modifier: Modifier = Modifier, line: Color? = null, labels: Boolean = true) {
    val l = LocalLook.current
    Box(modifier) {
        Canvas(Modifier.fillMaxSize()) {
            val k = size.width / 210f
            fun rr(x: Float, y: Float, w: Float, h: Float, rad: Float, c: Color, fill: Boolean = false, sw: Float = 3f) =
                if (fill) drawRoundRect(c, Offset(x * k, y * k), Size(w * k, h * k), CornerRadius(rad * k))
                else drawRoundRect(c, Offset(x * k, y * k), Size(w * k, h * k), CornerRadius(rad * k), style = Stroke(sw * k))
            val edge = line ?: l.text
            val open = r.anyDoorOpen
            rr(45f, 20f, 120f, 320f, 34f, Color(0x1AF2F2EE), fill = true)
            rr(45f, 20f, 120f, 320f, 34f, if (open) l.warn else edge)
            rr(58f, 70f, 94f, 50f, 10f, l.accent.copy(alpha = 0.25f), fill = true)
            rr(58f, 128f, 94f, 70f, 6f, edge.copy(alpha = 0.5f), sw = 2f)
            rr(58f, 210f, 94f, 118f, 6f, edge.copy(alpha = 0.35f), sw = 2f)
            fun tire(w: Wheel, x: Float, y: Float) {
                val want = if (w == Wheel.FrontLeft || w == Wheel.FrontRight) wantFront else wantRear
                val p = r.tires[w]?.psi
                val c = when { p == null -> l.soft.copy(alpha = 0.35f); p <= want - lowBy -> l.warn; else -> l.good }
                rr(x, y, 16f, 44f, 6f, c, fill = true)
            }
            tire(Wheel.FrontLeft, 30f, 60f); tire(Wheel.FrontRight, 164f, 60f); tire(Wheel.RearLeft, 30f, 250f); tire(Wheel.RearRight, 164f, 250f)
            // a door that's open: its side lit
            listOf(Door.FrontLeft to (45f to 128f), Door.RearLeft to (45f to 200f), Door.FrontRight to (165f to 128f), Door.RearRight to (165f to 200f)).forEach { (d, p) ->
                if (r.doors[d] == true) drawLine(l.warn, Offset(p.first * k, p.second * k), Offset(p.first * k, (p.second + 60f) * k), 7f * k, StrokeCap.Round)
            }
            if (r.tailgateOpen == true) drawLine(l.warn, Offset(60f * k, 338f * k), Offset(150f * k, 338f * k), 7f * k, StrokeCap.Round)
            if (r.hoodOpen == true) drawLine(l.warn, Offset(60f * k, 24f * k), Offset(150f * k, 24f * k), 7f * k, StrokeCap.Round)
        }
        if (labels) {
            val psi = { w: Wheel -> r.tires[w]?.psi?.roundToInt()?.toString() ?: "--" }
            val f = 17.sp
            Text(psi(Wheel.FrontLeft), color = l.soft, fontSize = f, modifier = Modifier.align(Alignment.TopStart).offset(y = 38.dp))
            Text(psi(Wheel.FrontRight), color = l.soft, fontSize = f, modifier = Modifier.align(Alignment.TopEnd).offset(y = 38.dp))
            Text(psi(Wheel.RearLeft), color = l.soft, fontSize = f, modifier = Modifier.align(Alignment.TopStart).offset(y = 298.dp))
            Text(psi(Wheel.RearRight), color = l.soft, fontSize = f, modifier = Modifier.align(Alignment.TopEnd).offset(y = 298.dp))
        }
    }
}

/** Previous, play/pause, next (drawn, like the mockups'). */
@Composable
fun MediaIcon(kind: String, color: Color, size: Dp) {
    Canvas(Modifier.size(size)) {
        val w = this.size.width; val h = this.size.height
        when (kind) {
            "prev" -> { drawRect(color, Offset(w * 0.08f, h * 0.2f), Size(w * 0.1f, h * 0.6f)); drawPath(Path().apply { moveTo(w * 0.55f, h * 0.2f); lineTo(w * 0.18f, h * 0.5f); lineTo(w * 0.55f, h * 0.8f); close(); moveTo(w * 0.92f, h * 0.2f); lineTo(w * 0.55f, h * 0.5f); lineTo(w * 0.92f, h * 0.8f); close() }, color) }
            "next" -> { drawRect(color, Offset(w * 0.82f, h * 0.2f), Size(w * 0.1f, h * 0.6f)); drawPath(Path().apply { moveTo(w * 0.45f, h * 0.2f); lineTo(w * 0.82f, h * 0.5f); lineTo(w * 0.45f, h * 0.8f); close(); moveTo(w * 0.08f, h * 0.2f); lineTo(w * 0.45f, h * 0.5f); lineTo(w * 0.08f, h * 0.8f); close() }, color) }
            "pause" -> { drawRect(color, Offset(w * 0.22f, h * 0.15f), Size(w * 0.18f, h * 0.7f)); drawRect(color, Offset(w * 0.6f, h * 0.15f), Size(w * 0.18f, h * 0.7f)) }
            else -> drawPath(Path().apply { moveTo(w * 0.25f, h * 0.12f); lineTo(w * 0.85f, h * 0.5f); lineTo(w * 0.25f, h * 0.88f); close() }, color)
        }
    }
}

/** The track's art, or a gradient with its name when the player gives none. */
@Composable
fun Art(n: NowPlaying?, modifier: Modifier, radius: Dp, nameSize: TextUnit = 40.sp) {
    val art = n?.art
    Box(modifier.clip(RoundedCornerShape(radius)).background(Brush.linearGradient(listOf(Color(0xFFFF8A3D), Color(0xFFFF5D7A), Color(0xFF6A4CFF)))), contentAlignment = Alignment.BottomStart) {
        if (art != null) Image(art.asImageBitmap(), n?.title, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else if (nameSize.value > 0f && n != null) Text(n.title, color = Color.White.copy(alpha = 0.9f), fontSize = nameSize, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(24.dp), maxLines = 2)
    }
}

/** What's playing, kept moving while it plays (one tick a second, only while playing). */
@Composable
fun nowPlaying(): Pair<NowPlaying?, Long> {
    val ctx = LocalContext.current
    val n by Music.now.collectAsState()
    var allowedTick by remember { mutableIntStateOf(0) }
    var pos by remember { mutableLongStateOf(0L) }
    LaunchedEffect(Unit) { while (!Music.allowed(ctx)) { delay(3000); allowedTick++ }; Music.start(ctx) }
    LaunchedEffect(n) { while (true) { pos = n?.position() ?: 0L; if (n?.playing != true) break; delay(1000) } }
    return n to pos
}

/** Asks for notification access (the Music card and the next turn), or null when it's allowed. */
@Composable
fun musicWhyNot(): String? {
    val ctx = LocalContext.current
    var ok by remember { mutableStateOf(Music.allowed(ctx)) }
    LaunchedEffect(Unit) { while (!ok) { delay(3000); ok = Music.allowed(ctx) } }
    return if (ok) null else "Music needs Android's notification access for Hearth Truck (once); it reads what's playing, the next turn, and the notifications it lists for you. Nothing is saved or sent."
}

fun openNotificationAccess(ctx: android.content.Context) = runCatching {
    ctx.startActivity(android.content.Intent(android.provider.Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** Board 1b: the Music card (now playing from any player). */
@Composable
fun MusicCard(modifier: Modifier) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val why = musicWhyNot()
    val (n, pos) = nowPlaying()
    var menu by remember { mutableStateOf(false) }
    Box(modifier.background(Brush.linearGradient(listOf(mix(l.bg, Color(0xFFFF5D7A), 0.22f), mix(l.bg, Color(0xFF9B8CFF), 0.18f), l.bg)))) {
        Art(n, Modifier.at(44, 44, 400, 400), 26.dp)
        Column(Modifier.offset(490.dp, 56.dp).width(630.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                GlowDot(if (n?.playing == true) Color(0xFF1ED760) else l.soft, 34.dp)
                Spacer(Modifier.width(12.dp))
                Lab(when { why != null -> "Music"; n == null -> "Nothing playing"; else -> n.app + if (n.playing) " · playing" else " · paused" })
            }
            Spacer(Modifier.height(26.dp))
            Text(n?.title?.ifBlank { null } ?: if (why != null) "Allow Music" else "Nothing playing", color = l.text, fontSize = 54.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Spacer(Modifier.height(12.dp))
            Text(why ?: n?.artist ?: "Start a song in any player and it shows here", color = l.soft, fontSize = if (why != null) 24.sp else 30.sp, maxLines = 3)
            if (why == null) {
                Spacer(Modifier.height(60.dp))
                val share = if (n != null && n.durationMs > 0) pos.toFloat() / n.durationMs else 0f
                Box(Modifier.fillMaxWidth().height(26.dp), contentAlignment = Alignment.CenterStart) {
                    Box(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(5.dp)).background(Color.White.copy(alpha = 0.18f)))
                    Box(Modifier.fillMaxWidth(share.coerceIn(0f, 1f)).height(10.dp).clip(RoundedCornerShape(5.dp)).background(Color.White))
                    if (n != null) Box(Modifier.offset(x = (630f * share.coerceIn(0f, 1f) - 13f).dp).size(26.dp).clip(RoundedCornerShape(13.dp)).background(Color.White))
                }
                Row(Modifier.fillMaxWidth().padding(top = 12.dp)) {
                    Lab(if (n != null) mmss(pos) else "--:--", 20.sp, modifier = Modifier.weight(1f))
                    Lab(if (n != null && n.durationMs > 0) mmss(n.durationMs) else "--:--", 20.sp)
                }
            }
        }
        if (why == null) Row(Modifier.offset(490.dp, 360.dp).width(630.dp).height(120.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            Box(Modifier.size(80.dp).clickable(enabled = n != null) { Music.previous() }, contentAlignment = Alignment.Center) { MediaIcon("prev", l.text, 50.dp) }
            Box(Modifier.size(120.dp).clip(RoundedCornerShape(60.dp)).background(Color.White).clickable(enabled = n != null) { Music.playPause() }, contentAlignment = Alignment.Center) {
                MediaIcon(if (n?.playing == true) "pause" else "play", Color(0xFF0A0E2C), 56.dp)
            }
            Box(Modifier.size(80.dp).clickable(enabled = n != null) { Music.next() }, contentAlignment = Alignment.Center) { MediaIcon("next", l.text, 50.dp) }
        }
        Row(Modifier.align(Alignment.BottomStart).padding(start = if (l.hearth && why != null) 490.dp else 44.dp, end = 40.dp, bottom = 30.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (why != null) dev.hearthos.truck.ui.pages.ChipButton("Allow it", prime = true) { openNotificationAccess(ctx) }
            else {
                dev.hearthos.truck.ui.pages.ChipButton(n?.let { "Open ${it.app}" } ?: "Open a player", prime = true, enabled = n != null || Music.choices(ctx).isNotEmpty()) {
                    if (n != null) Music.open(ctx, n.pkg) else menu = true
                }
                Spacer(Modifier.width(16.dp))
                Box {
                    dev.hearthos.truck.ui.pages.ChipButton("Other player ▾") { menu = true }
                    DropdownMenu(menu, { menu = false }) {
                        val list = Music.choices(ctx)
                        if (list.isEmpty()) DropdownMenuItem({ Text("No players found on this stereo") }, {}, enabled = false)
                        list.forEach { (pkg, name) ->
                            DropdownMenuItem({ Text(name, fontSize = 24.sp) }, {
                                menu = false
                                if (Music.players.value.any { it.first == pkg }) Music.pick(pkg) else Music.open(ctx, pkg)
                            })
                        }
                    }
                }
            }
            Spacer(Modifier.weight(1f))
            Lab("Any player that shows \"now playing\"", 22.sp)
        }
    }
}

/** The maps apps Maps ▾ offers (package, name). */
val MAPS_CHOICES = listOf(MapsApps.GOOGLE to "Google Maps", MapsApps.WAZE to "Waze", MapsApps.CARPLAY to "Apple Maps (CarPlay)")

/**
 * What the Maps card says when the live map can't sit in it (no blank card, red flag 20): the title, the words, and the
 * Shizuku button (null when Shizuku isn't the reason). Null when the live map can show.
 */
data class MapsFallback(val title: String, val body: String, val shizukuButton: String?)

fun mapsFallback(mapsName: String, installed: Boolean, why: String?, shizuku: String): MapsFallback? = when {
    !installed -> MapsFallback("$mapsName isn't on this stereo", "Pick another from Maps ▾, or get it from Google Play.", null)
    why == null -> null
    else -> MapsFallback(
        "$mapsName needs Shizuku to sit inside Hearth Truck",
        "$why It shows up here by itself as soon as Shizuku starts. Until then, open it full screen" +
            (if (shizuku.contains("isn't running")) "; Start Shizuku opens Shizuku, tap Start there." else "."),
        when {
            shizuku.contains("isn't allowed") -> "Allow Shizuku"
            shizuku.contains("isn't running") -> "Start Shizuku"
            shizuku.contains("isn't installed") -> "Get Shizuku"
            why.contains("too old") -> "Update Shizuku"
            else -> null
        },
    )
}

/**
 * Start Shizuku: when starting by itself is set up, Hearth Truck starts it right here (no Wi-Fi, no other app); if that
 * doesn't work, or it isn't set up, the Shizuku app opens (where Start is).
 */
fun openShizuku(ctx: android.content.Context) {
    val app = ctx.applicationContext as? dev.hearthos.truck.TruckApp
    val installed = ctx.packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api") != null
    if (app == null || !installed || !app.settings.value.value.shizukuNoWifi || !dev.hearthos.truck.data.ShizukuStart.keyMade(app)) { openShizukuApp(ctx); return }
    if (dev.hearthos.truck.data.ShizukuStart.trying.value) return // already starting
    android.widget.Toast.makeText(ctx, "Starting Shizuku…", android.widget.Toast.LENGTH_LONG).show()
    app.scope.launch(kotlinx.coroutines.Dispatchers.IO) {
        val o = dev.hearthos.truck.data.ShizukuStart.tryOnce(app, app.settings.value.value, 0, "Start Shizuku tapped")
        if (o != dev.hearthos.truck.data.ShizukuStart.Outcome.Started && o != dev.hearthos.truck.data.ShizukuStart.Outcome.AlreadyRunning) kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Main) {
            android.widget.Toast.makeText(ctx, o.words, android.widget.Toast.LENGTH_LONG).show()
            // the stereo is asking on screen to allow Hearth Truck: leave that question in front
            if (o != dev.hearthos.truck.data.ShizukuStart.Outcome.NotAllowed) openShizukuApp(ctx)
        }
    }
}

/** Opens the Shizuku app (where Start is), or its download page when it isn't on the stereo. */
fun openShizukuApp(ctx: android.content.Context) {
    val open = ctx.packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api")
    runCatching { ctx.startActivity((open ?: android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/RikkaApps/Shizuku/releases/latest"))).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }
        .onFailure { android.widget.Toast.makeText(ctx, "Couldn't open Shizuku: ${it.message}", android.widget.Toast.LENGTH_LONG).show() }
}

/**
 * Board 1's live Maps card: Google Maps (or Waze, Apple Maps through CarPlay) running on its own display inside the
 * card, touched here (LiveMaps, through Shizuku). Without Shizuku it says why, with Open full screen, Beside and Start
 * Shizuku, and fills itself in the moment Shizuku starts (ShizukuWatch; the owner, Dec 12).
 * `buttons`: Full screen and Maps ▾ over it (the mockups' corner buttons); `extra` draws more over it (a next turn).
 * `stock`: the Stock stereo strip right before the map, on its left (layouts with no slider; the slider has its own
 * card; the owner, Dec 12: the stock Chevy stereo "before the maps").
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MapsCard(app: TruckApp, modifier: Modifier, buttons: Boolean = true, buttonsAt: Alignment = Alignment.TopEnd, buttonsTop: Dp = 180.dp, stock: Boolean = true, stockWidth: Dp = 160.dp, extra: @Composable BoxScope.() -> Unit = {}) {
    if (stock) {
        Row(modifier) {
            StockStereoStrip(Modifier.fillMaxHeight().width(stockWidth))
            MapsCard(app, Modifier.weight(1f).fillMaxHeight(), buttons, buttonsAt, buttonsTop, stock = false, extra = extra)
        }
        return
    }
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s by app.settings.value.collectAsState()
    val pkg = s.mapsApp
    val preview = LocalPreview.current
    var why by remember { mutableStateOf(if (preview) null else LiveMaps.whyNot()) }
    val shizuku by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
    val state by LiveMaps.state.collectAsState()
    var said by remember { mutableStateOf<String?>(null) }
    var menu by remember { mutableStateOf(false) }
    var retry by remember { mutableIntStateOf(0) }
    // Shizuku started, stopped or answered: look again at once, and a map that couldn't start tries again by itself
    if (!preview) LaunchedEffect(shizuku) {
        why = withContext(Dispatchers.IO) { LiveMaps.whyNot() }
        val st = LiveMaps.state.value
        if (why == null && (st is MapsState.NeedsShizuku || st is MapsState.Failed)) retry++
    }
    val installed = remember(pkg) { MapsApps.installed(ctx, pkg) }
    val mapsName = MAPS_CHOICES.firstOrNull { it.first == pkg }?.second ?: "Maps"
    Box(modifier.background(if (l.hearth) l.fx?.glass ?: l.panel else Color(0xFF1D2533))) {
        val fallback = if (preview) null else mapsFallback(mapsName, installed, why, shizuku)
        when {
            preview -> Canvas(Modifier.fillMaxSize()) {
                // a sketch of a map, only for the small pictures in Settings › Style
                val w = size.width; val h = size.height
                drawLine(Color(0xFF3D4A60), Offset(0f, h * 0.58f), Offset(w, h * 0.5f), h * 0.034f)
                drawLine(Color(0xFF3D4A60), Offset(w * 0.55f, 0f), Offset(w * 0.57f, h), h * 0.025f)
                drawLine(Color(0xFF4AA3FF), Offset(w * 0.08f, h * 0.92f), Offset(w * 0.84f, h * 0.1f), h * 0.018f, StrokeCap.Round)
            }
            fallback != null -> BoxWithConstraints(Modifier.fillMaxSize()) {
                // small cards (Cockpit, Outrun, Lanes, Orbit) get the short form, so nothing overlaps (the owner's CI pictures, Dec 12)
                val small = maxHeight < 380.dp || maxWidth < 560.dp
                Column(
                    Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = if (small) 22.dp else if (buttons) 200.dp else 40.dp, vertical = if (small) 16.dp else 40.dp),
                    verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (!small) { Icon("map", l.accent, 72.dp); Spacer(Modifier.height(16.dp)) }
                    Text(fallback.title, color = l.text, fontSize = if (small) 22.sp else 32.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                    Spacer(Modifier.height(if (small) 4.dp else 8.dp))
                    Text(fallback.body, color = l.soft, fontSize = if (small) 17.sp else 23.sp, maxLines = if (small) 3 else 5, overflow = TextOverflow.Ellipsis, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                    Spacer(Modifier.height(if (small) 10.dp else 22.dp))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (installed) {
                            dev.hearthos.truck.ui.pages.ChipButton(if (small) "Full screen" else "Open $mapsName full screen", prime = true) { said = MapsApps.open(ctx, pkg, beside = false) }
                            if (!small) dev.hearthos.truck.ui.pages.ChipButton("Beside (split screen)") { said = MapsApps.open(ctx, pkg, beside = true) }
                        } else dev.hearthos.truck.ui.pages.ChipButton("Get it", prime = true) { MapsApps.store(ctx, pkg) }
                        when (val sb = fallback.shizukuButton) {
                            null -> {}
                            "Allow Shizuku" -> dev.hearthos.truck.ui.pages.ChipButton(sb) { Bridge.askShizuku(); dev.hearthos.truck.bridge.ShizukuWatch.check("Allow tapped") }
                            else -> dev.hearthos.truck.ui.pages.ChipButton(sb) { openShizuku(ctx) }
                        }
                    }
                    said?.let { Lab(it, if (small) 17.sp else 21.sp, l.warn) }
                }
            }
            else -> {
                val dpi = ctx.resources.displayMetrics.densityDpi
                key2(pkg, retry) {
                    AndroidView(
                        factory = { c ->
                            TextureView(c).apply {
                                var surface: Surface? = null
                                surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                                    override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) {
                                        st.setDefaultBufferSize(w, h)
                                        surface = Surface(st)
                                        LiveMaps.show(c, surface!!, w, h, dpi, pkg)
                                    }
                                    override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) {
                                        st.setDefaultBufferSize(w, h)
                                        surface?.let { LiveMaps.show(c, it, w, h, dpi, pkg) }
                                    }
                                    override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean { LiveMaps.hide(gone = true); surface?.release(); surface = null; return true }
                                    override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}
                                }
                                setOnTouchListener { _, ev -> LiveMaps.touch(ev); true }
                            }
                        },
                        modifier = Modifier.fillMaxSize(),
                    )
                }
                DisposableEffect(Unit) { onDispose { LiveMaps.hide() } }
                when (val st = state) {
                    is MapsState.Starting -> Lab(st.words, 26.sp, modifier = Modifier.align(Alignment.Center))
                    is MapsState.Failed, is MapsState.NeedsShizuku -> Column(Modifier.align(Alignment.Center).clip(RoundedCornerShape(24.dp)).background(l.bg.copy(alpha = 0.85f)).padding(30.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(st.words, color = l.text, fontSize = 24.sp)
                        Spacer(Modifier.height(14.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                            dev.hearthos.truck.ui.pages.ChipButton("Try again", prime = true) { retry++ }
                            dev.hearthos.truck.ui.pages.ChipButton("Open beside (split screen)") { said = MapsApps.open(ctx, pkg, beside = true) }
                        }
                    }
                    else -> {}
                }
            }
        }
        // what a layout draws over the map (a next turn, its own ⤢ button) only over a map: the card's own words and
        // buttons are there otherwise, and nothing may sit on them (Cockpit's overlap, Dec 12)
        if (fallback == null) extra()
        if (buttons) Column(Modifier.align(buttonsAt).padding(top = if (buttonsAt == Alignment.TopEnd) buttonsTop else 0.dp, end = 24.dp, bottom = if (buttonsAt == Alignment.BottomEnd) 24.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(12.dp), horizontalAlignment = Alignment.End) {
            MapButton("⤢ Full screen", enabled = installed) { said = MapsApps.open(ctx, pkg, beside = false) }
            Box {
                MapButton("Maps ▾") { menu = true }
                DropdownMenu(menu, { menu = false }) {
                    MAPS_CHOICES.forEach { (p, name) ->
                        val has = MapsApps.installed(ctx, p)
                        DropdownMenuItem({ Text(name + if (has) "" else " (not on this stereo)", fontSize = 24.sp) }, {
                            menu = false
                            app.settings.change { copy(mapsApp = p) }
                            if (has && state is MapsState.Showing) LiveMaps.switchTo(ctx, p)
                        })
                    }
                }
            }
        }
    }
}

@Composable
private fun key2(a: Any?, b: Any?, content: @Composable () -> Unit) = androidx.compose.runtime.key(a, b) { content() }

/** A button over the map (dark glass). */
@Composable
fun MapButton(text: String, enabled: Boolean = true, onClick: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(20.dp)
    Box(
        Modifier.height(56.dp).clip(shape).background(mix(l.bg, Color.Black, 0.2f).copy(alpha = 0.82f)).border(1.dp, l.fx?.edge ?: l.line, shape)
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 26.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = if (enabled) l.text else l.muted, fontSize = 23.sp) }
}

/** A next-turn arrow (the mockups' "turn"), mirrored for a left turn. */
@Composable
fun TurnArrow(left: Boolean, color: Color, size: Dp, stroke: Float = 2.4f) {
    Box(Modifier.size(size).then(if (left) Modifier.graphicsLayerScaleX(-1f) else Modifier)) { Icon("turn", color, size, stroke) }
}

private fun Modifier.graphicsLayerScaleX(x: Float) = this.graphicsLayer { scaleX = x }

/**
 * The owner's own truck model (assets/truck/truck.glb through truck.html): painted his colour, its lamps lit from
 * the truck's real data, open doors, hood and tailgate as glowing outlines with a label. `view`: front3q, rear (from
 * behind), top (from above, front up) or side. In Settings › Style's tiny pictures the drawn truck stands in for it.
 */
@Composable
fun TruckModel(app: TruckApp, r: Readings, view: String, modifier: Modifier, fallback: @Composable () -> Unit = {}) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    if (LocalPreview.current) { Box(modifier) { fallback() }; return }
    dev.hearthos.truck.ui.pages.Truck3D(r, s.paint, "#%06X".format(0xFFFFFF and l.warn.toArgbInt()), modifier, view)
}

private fun Color.toArgbInt(): Int = this.toArgb()

/** The truck from above with its tire pressures at the corners (board 1's card), on the owner's model. */
@Composable
fun TruckTopLive(app: TruckApp, r: Readings, modifier: Modifier) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    Box(modifier) {
        TruckModel(app, r, "top", Modifier.fillMaxSize().padding(horizontal = 30.dp)) { TruckAbove(r, s.tireFrontPsi, s.tireRearPsi, s.warnTireLowPsi, Modifier.fillMaxSize(), labels = false) }
        val psi = { w: Wheel -> r.tires[w]?.psi?.roundToInt()?.toString() ?: "--" }
        Text(psi(Wheel.FrontLeft), color = l.soft, fontSize = 17.sp, modifier = Modifier.align(Alignment.TopStart).offset(y = 38.dp))
        Text(psi(Wheel.FrontRight), color = l.soft, fontSize = 17.sp, modifier = Modifier.align(Alignment.TopEnd).offset(y = 38.dp))
        Text(psi(Wheel.RearLeft), color = l.soft, fontSize = 17.sp, modifier = Modifier.align(Alignment.TopStart).offset(y = 298.dp))
        Text(psi(Wheel.RearRight), color = l.soft, fontSize = 17.sp, modifier = Modifier.align(Alignment.TopEnd).offset(y = 298.dp))
    }
}
