package dev.hearthos.truck.ui.boards

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.Music
import dev.hearthos.truck.data.TruckHistory
import dev.hearthos.truck.data.parseHex
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.mix
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/** A small tile (Map first's drawer, Cockpit): the icon over its name. */
@Composable
fun MiniTile(t: TileItem, modifier: Modifier, iconSize: Int = 52, textSize: Int = 20, upper: Boolean = false) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(24.dp)
    Column(
        modifier.clip(shape).background(l.fx?.glass ?: l.panel).border(1.dp, if (t.hot) l.accent.copy(alpha = 0.55f) else (l.fx?.edge ?: l.line), shape).clickable(onClick = t.go),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Icon(t.icon, l.accent, iconSize.dp, 1.8f)
        Spacer(Modifier.height(8.dp))
        Text(if (upper) t.short.uppercase() else t.short, color = l.text, fontSize = textSize.sp, maxLines = 1)
    }
}

/** The next turn as a card (Map first): the arrow, the distance, the road; says how to get one when there's none. */
@Composable
fun TurnCard(b: Board, modifier: Modifier) {
    val l = LocalLook.current
    val t = b.turn
    val shape = RoundedCornerShape(30.dp)
    Row(
        modifier.clip(shape).background(Color(0xEB062818)).border(1.dp, l.good.copy(alpha = 0.5f), shape).padding(horizontal = 30.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(26.dp),
    ) {
        TurnArrow(t?.left() == true, Color.White, 90.dp, 2.2f)
        Column {
            val (dist, road) = t?.parts() ?: ("" to "")
            Text(dist.ifBlank { if (t == null) "No route" else t.what }, color = Color.White, fontSize = 56.sp, fontWeight = FontWeight.Light, maxLines = 1)
            Text(if (t == null) "Start directions in Maps for the next turn" else road, color = Color(0xFFC8F5DE), fontSize = 26.sp, maxLines = 1)
        }
    }
}

/** Board A: Map first (the live map two thirds, the slim gauge strip, the tiles in a drawer). */
@Composable
fun MapFirstBoard(app: TruckApp, go: (Page) -> Unit) {
    dev.hearthos.truck.ui.BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    var music by remember { mutableStateOf(false) }
    var open by remember { mutableStateOf(false) }
    Box(Modifier.fillMaxSize()) {
        // the map (or Music, from ♪) edge to edge
        Box(Modifier.at(0, 0, 1200, 1260)) {
            if (music) MusicCard(Modifier.fillMaxSize()) else MapsCard(app, Modifier.fillMaxSize(), buttons = false, stock = false)
        }
        Box(Modifier.fillMaxWidth().height(92.dp).background(Brush.verticalGradient(listOf(l.bg.copy(alpha = 0.85f), Color.Transparent))))
        TopStrip(r, { go(Page.Quick) }, signals = false)
        if (!music) TurnCard(b, Modifier.at(30, 110, 640, 150))
        Column(Modifier.offset(x = 0.dp, y = 110.dp).fillMaxWidth().padding(end = 30.dp), horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(14.dp)) {
            var menu by remember { mutableStateOf(false) }
            val ctx = androidx.compose.ui.platform.LocalContext.current
            val s by app.settings.value.collectAsState()
            // Stock stereo first, right before Maps (the owner, Dec 12)
            StockStereoButton()
            Box {
                MapButton("Maps ▾") { menu = true }
                androidx.compose.material3.DropdownMenu(menu, { menu = false }) {
                    MAPS_CHOICES.forEach { (p, name) ->
                        androidx.compose.material3.DropdownMenuItem({ Text(name, fontSize = 24.sp) }, { menu = false; music = false; app.settings.change { copy(mapsApp = p) }; dev.hearthos.truck.maps.LiveMaps.switchTo(ctx, p) })
                    }
                }
            }
            MapButton("⤢") { dev.hearthos.truck.ui.pages.MapsApps.open(ctx, s.mapsApp, beside = false) }
            MapButton(if (music) "Map" else "♪ Music") { music = !music }
            // Fueling up, one tap (the owner, Dec 11)
            FuelUpButton(app, lines = 2, height = 72.dp, fill = mix(l.bg, Color.Black, 0.2f).copy(alpha = 0.82f))
        }
        // the slim gauge strip on the map
        Row(
            Modifier.at(30, 1110, 1140, 130).clip(RoundedCornerShape(30.dp)).background(mix(l.bg, Color.Black, 0.1f).copy(alpha = 0.88f)).border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(30.dp)).padding(horizontal = 34.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.Bottom) { Big(n(r.speedMph ?: r.gpsMph), 92.sp); Text(" mph" + (r.gear?.let { " · $it" } ?: ""), color = l.soft, fontSize = 24.sp, modifier = Modifier.padding(bottom = 16.dp)) }
            StripValue("RPM", n(r.rpm))
            StripValue("Coolant", r.coolantF?.let { "${it.roundToInt()}°" } ?: "--")
            StripValue("Trans", r.transF?.let { "${it.roundToInt()}°" } ?: "--")
            StripValue("Oil", n(r.oilPsi), "psi")
            StripValue("Fuel", r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--")
        }
        // the drawer: the warnings at its edge; a swipe up shows the quick switches under the tiles
        val top by animateDpAsState(if (open) 1140.dp else 1262.dp, label = "drawer")
        Column(
            Modifier.offset(0.dp, top).fillMaxWidth().height(620.dp).clip(RoundedCornerShape(topStart = 40.dp, topEnd = 40.dp))
                .background(Brush.linearGradient(listOf(mix(l.bg, l.accent, 0.12f).copy(alpha = 0.97f), mix(l.bg, Color.Black, 0.1f).copy(alpha = 0.98f))))
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(topStart = 40.dp, topEnd = 40.dp))
                .pointerInput(Unit) { detectVerticalDragGestures { _, dy -> if (dy < -8) open = true; if (dy > 8) open = false } }
                .padding(horizontal = 30.dp, vertical = 18.dp),
        ) {
            Box(Modifier.align(Alignment.CenterHorizontally).size(90.dp, 8.dp).clip(RoundedCornerShape(4.dp)).background(l.muted).clickable { open = !open })
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("● " + b.line, color = when (b.clear) { true -> l.good; false -> l.warn; null -> l.soft }, fontSize = 26.sp, modifier = Modifier.weight(1f), maxLines = 1)
                Lab(if (open) "Swipe down to close" else "Swipe up for more")
            }
            Spacer(Modifier.height(22.dp))
            b.tiles.chunked(4).forEach { row ->
                Row(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    row.forEach { t -> MiniTile(t, Modifier.weight(1f).height(140.dp)) }
                }
            }
            if (open) SwitchRow(app, b.s, Modifier.fillMaxWidth().height(72.dp))
        }
    }
}
}

@Composable
private fun StripValue(name: String, value: String, unit: String = "") {
    val l = LocalLook.current
    Column {
        Lab(name)
        Row(verticalAlignment = Alignment.Bottom) { Big(value, 44.sp); if (unit.isNotEmpty()) Text(" $unit", color = l.soft, fontSize = 24.sp, modifier = Modifier.padding(bottom = 6.dp)) }
    }
}

/** A reading with its bar (Cockpit's side gauges): the share is how far towards the warning it is. */
@Composable
private fun SideGauge(name: String, value: String, share: Float?, warn: Boolean, end: Boolean = false, under: String? = null) {
    val l = LocalLook.current
    Column(horizontalAlignment = if (end) Alignment.End else Alignment.Start, modifier = Modifier.width(180.dp)) {
        Lab(name)
        Big(value, 54.sp)
        if (share != null) FillBar(share, 8.dp, Modifier.padding(top = 8.dp), androidx.compose.ui.graphics.SolidColor(if (warn) l.warn else l.good))
        under?.let { Lab(it) }
    }
}

/** Board B: Cockpit (the truck on the road under a big speed ring; Maps and Music as small cards). */
@Composable
fun CockpitBoard(app: TruckApp, go: (Page) -> Unit) {
    dev.hearthos.truck.ui.BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val paint = parseHex(b.s.paint)?.let { Color(it) } ?: Color(0xFFEFEFEA)
    val preview = dev.hearthos.truck.ui.bar.LocalPreview.current
    Box(Modifier.fillMaxSize()) {
        // the road scene, the truck from behind in its own paint, and the speed ring over it
        Canvas(Modifier.at(0, 92, 1200, 820)) {
            val k = size.width / 1200f
            fun o(x: Float, y: Float) = Offset(x * k, y * k)
            drawRect(Brush.verticalGradient(listOf(Color(0xFF0C0C0C), mix(Color(0xFF0C0C0C), l.accent, 0.22f)), 0f, 380f * k), Offset.Zero, Size(size.width, 380f * k))
            drawRect(mix(Color(0xFF120E0B), l.bg, 0.3f), o(0f, 380f), Size(size.width, 440f * k))
            drawPath(Path().apply { moveTo(540f * k, 380f * k); lineTo(660f * k, 380f * k); lineTo(1080f * k, 820f * k); lineTo(120f * k, 820f * k); close() }, Brush.verticalGradient(listOf(Color(0xFF1A1410), Color(0xFF2A1D14)), 380f * k, 820f * k))
            drawLine(l.accent.copy(alpha = 0.8f), o(548f, 380f), o(160f, 820f), 6f * k)
            drawLine(l.accent.copy(alpha = 0.8f), o(652f, 380f), o(1040f, 820f), 6f * k)
            listOf(floatArrayOf(596f, 400f, 8f, 40f, 4f), floatArrayOf(592f, 480f, 16f, 70f, 8f), floatArrayOf(585f, 600f, 30f, 110f, 12f)).forEach { (x, y, w, h, g) ->
                drawPath(Path().apply { moveTo(x * k, y * k); lineTo((x + w) * k, y * k); lineTo((x + w + g) * k, (y + h) * k); lineTo((x - g) * k, (y + h) * k); close() }, mix(l.accent, Color.White, 0.5f).copy(alpha = 0.7f))
            }
            // the truck from behind: the owner's model over this (drawn here only in Settings › Style's small pictures)
            if (preview) {
            // the truck, from behind (translate 600, 630)
                fun t(x: Float, y: Float) = o(600f + x, 630f + y)
                fun rect(x: Float, y: Float, w: Float, h: Float, rad: Float, c: Color) = drawRoundRect(c, t(x, y), Size(w * k, h * k), CornerRadius(rad * k))
                drawOval(Color.Black.copy(alpha = 0.65f), t(-270f, 126f), Size(540f * k, 48f * k))
                rect(-250f, 70f, 90f, 90f, 16f, Color(0xFF111111)); rect(160f, 70f, 90f, 90f, 16f, Color(0xFF111111))
                drawPath(Path().apply { moveTo(t(-170f, -40f).x, t(-170f, -40f).y); lineTo(t(-152f, -190f).x, t(-152f, -190f).y); lineTo(t(-134f, -204f).x, t(-134f, -204f).y); lineTo(t(134f, -204f).x, t(134f, -204f).y); lineTo(t(152f, -190f).x, t(152f, -190f).y); lineTo(t(170f, -40f).x, t(170f, -40f).y); close() }, mix(paint, Color.Black, 0.08f))
                drawPath(Path().apply { moveTo(t(-128f, -60f).x, t(-128f, -60f).y); lineTo(t(-116f, -170f).x, t(-116f, -170f).y); lineTo(t(116f, -170f).x, t(116f, -170f).y); lineTo(t(128f, -60f).x, t(128f, -60f).y); close() }, Color(0xFF1B1B1B))
                rect(-212f, -150f, 40f, 56f, 8f, mix(paint, Color.Black, 0.15f)); rect(172f, -150f, 40f, 56f, 8f, mix(paint, Color.Black, 0.15f))
                rect(-230f, -48f, 460f, 148f, 14f, paint)
                drawLine(mix(paint, Color.Black, 0.2f), t(-200f, -10f), t(200f, -10f), 3f * k)
                // the taillights: bright when braking isn't known, so always lit as the mockup
                rect(-226f, -40f, 30f, 104f, 6f, Color(0xFFFF2D2D)); rect(196f, -40f, 30f, 104f, 6f, Color(0xFFFF2D2D))
                rect(-30f, 2f, 60f, 16f, 5f, mix(paint, Color.Black, 0.25f))
                rect(-240f, 100f, 480f, 34f, 8f, Color(0xFF5A5A56))
                rect(-40f, 104f, 80f, 24f, 3f, Color.White)
            }
            // the ring: 0–120 mph over 270°
            val c = o(600f, 300f); val rad = 250f * k
            drawArc(l.accent.copy(alpha = 0.12f), 135f, 270f, false, Offset(c.x - rad, c.y - rad), Size(rad * 2, rad * 2), style = Stroke(22f * k, cap = StrokeCap.Round))
            (r.speedMph ?: r.gpsMph)?.let { sp -> drawArc(Brush.sweepGradient(listOf(mix(l.accent, Color.White, 0.55f), l.accent), c), 135f, 270f * (sp / 120.0).toFloat().coerceIn(0f, 1f), false, Offset(c.x - rad, c.y - rad), Size(rad * 2, rad * 2), style = Stroke(22f * k, cap = StrokeCap.Round)) }
        }
        // the owner's own truck, from behind, its lamps lit from the truck (and the turn signal blinking)
        if (!preview) TruckModel(app, r, "rear", Modifier.at(300, 92 + 380, 600, 450))
        if (preview) Text("2500 HD", color = Color(0xFF9A9A94), fontSize = 30.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 8.sp, textAlign = TextAlign.Center, modifier = Modifier.at(400, 92 + 630 + 22, 400, 46))
        if (preview) Text("HEARTH", color = Color.Black, fontSize = 15.sp, textAlign = TextAlign.Center, modifier = Modifier.at(560, 92 + 630 + 104, 80, 24))
        Column(Modifier.offset(0.dp, 92.dp + 140.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Text((r.speedMph ?: r.gpsMph)?.roundToInt()?.toString() ?: "--", color = Color.White, fontSize = 190.sp, fontWeight = FontWeight.Light, fontStyle = FontStyle.Italic)
            Text(listOfNotNull("mph", r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · "), color = l.soft, fontSize = 30.sp)
        }
        TopStrip(r, { go(Page.Quick) }, signals = false)
        // the side gauges
        Column(Modifier.offset(36.dp, 150.dp), verticalArrangement = Arrangement.spacedBy(30.dp)) {
            SideGauge("Coolant", r.coolantF?.let { "${it.roundToInt()}°" } ?: "--", r.coolantF?.let { ((it - 100) / (b.s.warnCoolantF - 100)).toFloat() }, (r.coolantF ?: 0.0) >= b.s.warnCoolantF)
            SideGauge("Trans", r.transF?.let { "${it.roundToInt()}°" } ?: "--", r.transF?.let { ((it - 80) / (b.s.warnTransF - 80)).toFloat() }, (r.transF ?: 0.0) >= b.s.warnTransF)
        }
        Column(Modifier.offset(984.dp, 150.dp), verticalArrangement = Arrangement.spacedBy(30.dp), horizontalAlignment = Alignment.End) {
            Column(horizontalAlignment = Alignment.End, modifier = Modifier.width(180.dp)) {
                Lab("Oil")
                Row(verticalAlignment = Alignment.Bottom) { Big(n(r.oilPsi), 54.sp); Text(" psi", color = l.soft, fontSize = 24.sp, modifier = Modifier.padding(bottom = 8.dp)) }
            }
            SideGauge("Fuel", r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", null, false, end = true, under = b.rangeMi?.let { "%,d mi".format(it) } ?: "-- mi")
            // Fueling up, one tap, under the fuel level (the owner, Dec 11)
            FuelUpButton(app, Modifier.width(180.dp), lines = 2, short = true, size = 19.sp, height = 76.dp, icon = false)
        }
        // Maps and Music as small cards
        MapsCard(app, Modifier.at(24, 930, 568, 300).clip(RoundedCornerShape(28.dp)).border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(28.dp)), buttons = false) {
            b.turn?.let { t -> Text("↱ " + t.parts().let { (d, rd) -> listOf(d, rd).filter { it.isNotBlank() }.joinToString(" · ") }, color = Color.White, fontSize = 22.sp, modifier = Modifier.padding(18.dp).clip(RoundedCornerShape(12.dp)).background(Color.Black.copy(alpha = 0.6f)).padding(horizontal = 14.dp, vertical = 6.dp)) }
            Box(Modifier.align(Alignment.BottomEnd).padding(16.dp)) { MapButton("⤢ Maps") { dev.hearthos.truck.ui.pages.MapsApps.open(app, b.s.mapsApp, beside = false) } }
        }
        SmallMusic(Modifier.at(608, 930, 568, 300))
        // the warnings line, the tiles, the switches as words
        WarnStrip(b, Modifier.at(24, 1250, 1152, 84), icons = false, size = 22.sp)
        b.tiles.forEachIndexed { k, t -> MiniTile(t.copy(short = if (t.icon == "gear") "Quick" else t.short), Modifier.at(24 + (k % 4) * 292, 1354 + (k / 4) * 164, 278, 150)) }
        GlassPanel(Modifier.at(24, 1684, 1152, 60), radius = 20.dp) {
            Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceAround) {
                switches(app, b.s).forEach { (_, name, sw) ->
                    Row(Modifier.clickable { sw.second(!sw.first) }) {
                        Text("$name ", color = l.text, fontSize = 21.sp)
                        Text(if (sw.first) "On" else "Off", color = if (sw.first) l.good else l.muted, fontSize = 21.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}
}

/** Music as a small card (Cockpit): the art, the player, the song, previous / play-pause / next. */
@Composable
fun SmallMusic(modifier: Modifier) {
    val l = LocalLook.current
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val why = musicWhyNot()
    val (n, _) = nowPlaying()
    GlassPanel(modifier, radius = 28.dp) {
        Row(Modifier.fillMaxSize().padding(24.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            Art(n, Modifier.size(160.dp), 18.dp, 0.sp)
            Column(Modifier.weight(1f)) {
                Lab(if (why != null) "Music" else n?.app ?: "Nothing playing")
                Text(if (why != null) "Allow Music" else n?.title ?: "Start a song", color = l.text, fontSize = 30.sp, maxLines = 1, modifier = Modifier.padding(top = 6.dp))
                Lab(if (why != null) "Notification access, once" else n?.artist.orEmpty())
                Row(Modifier.padding(top = 20.dp), horizontalArrangement = Arrangement.spacedBy(30.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (why != null) dev.hearthos.truck.ui.pages.ChipButton("Allow it", prime = true) { openNotificationAccess(ctx) }
                    else {
                        Box(Modifier.clickable { Music.previous() }) { MediaIcon("prev", l.text, 36.dp) }
                        Box(Modifier.size(76.dp).clip(RoundedCornerShape(38.dp)).background(Color.White).clickable { Music.playPause() }, contentAlignment = Alignment.Center) { MediaIcon(if (n?.playing == true) "pause" else "play", Color(0xFF111111), 32.dp) }
                        Box(Modifier.clickable { Music.next() }) { MediaIcon("next", l.text, 36.dp) }
                    }
                }
            }
        }
    }
}

/** How fast a reading has been rising, in degrees a minute (from the last minute of samples), or null. */
fun risingPerMinute(key: String): Double? {
    val p = TruckHistory.points.value[key] ?: return null
    if (p.size < 13) return null
    return p.last() - p[p.size - 13]
}

/** Board D: Night (next turn, huge speed, only warnings); tap anywhere for the full screen for half a minute. */
@Composable
fun NightBoard(app: TruckApp, go: (Page) -> Unit) {
    dev.hearthos.truck.ui.BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    var full by remember { mutableStateOf(false) }
    if (full) {
        LaunchedEffect(Unit) { delay(30_000); full = false }
        Box(Modifier.fillMaxSize()) {
            DriveBoard(app, go)
            Box(Modifier.align(Alignment.TopCenter).padding(top = 100.dp)) { MapButton("Back to night") { full = false } }
        }
        return@BoardFit
    }
    val mono = FontFamily.Monospace
    Box(Modifier.fillMaxSize().clickable { full = true }) {
        Row(Modifier.fillMaxWidth().height(92.dp).padding(horizontal = 40.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(clock(nowMillis()), color = l.text, fontSize = 40.sp, fontFamily = mono, modifier = Modifier.weight(1f))
            // Night has no map or slider: the Stock stereo button sits in its top line
            StockStereoButton(Modifier.padding(end = 20.dp))
            // Fueling up, one tap (the owner, Dec 11)
            FuelUpButton(app, Modifier.padding(end = 30.dp), short = true, size = 21.sp, height = 56.dp, mono = true)
            Text(r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F", color = l.soft, fontSize = 25.sp, fontFamily = mono)
        }
        Column(Modifier.offset(0.dp, 150.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            val t = b.turn
            TurnArrow(t?.left() == true, if (t != null) l.accent else l.muted, 200.dp, 1.6f)
            val (dist, road) = t?.parts() ?: ("" to "")
            Text(if (t == null) "No route" else dist.ifBlank { t.what }, color = l.text, fontSize = 70.sp, fontFamily = mono)
            Text(if (t == null) "Start directions in Maps" else road, color = l.soft, fontSize = 32.sp, fontFamily = mono, maxLines = 1)
        }
        Column(Modifier.offset(0.dp, 640.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Text((r.speedMph ?: r.gpsMph)?.roundToInt()?.toString() ?: "--", color = l.accent, fontSize = 420.sp, fontFamily = mono, lineHeight = 420.sp)
            Text("MPH" + (r.gear?.let { " · $it" } ?: ""), color = l.soft, fontSize = 40.sp, fontFamily = mono, modifier = Modifier.padding(top = 10.dp))
            FillBar(r.rpm?.let { (it / 6000.0).toFloat() }, 10.dp, Modifier.padding(top = 40.dp).width(800.dp), androidx.compose.ui.graphics.SolidColor(l.accent))
            Text(r.rpm?.let { "%,d RPM".format(it.roundToInt()) } ?: "-- RPM", color = l.soft, fontSize = 26.sp, fontFamily = mono, modifier = Modifier.padding(top = 12.dp))
        }
        // only a warning, when there is one
        b.warnings.firstOrNull()?.let { w ->
            val rise = when (w.key) { "trans" -> risingPerMinute("trans"); "coolant" -> risingPerMinute("coolant"); else -> null }?.takeIf { it >= 1 }
            Row(
                Modifier.at(60, 1380, 1080, 170).clip(RoundedCornerShape(24.dp)).background(l.warn.copy(alpha = 0.12f)).border(1.dp, l.warn.copy(alpha = 0.7f), RoundedCornerShape(24.dp)).clickable { go(Page.Gauges) }.padding(horizontal = 34.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(30.dp),
            ) {
                Icon("codes", l.warn, 80.dp)
                Column {
                    Text(w.title.replace(" is hot · ", " ").replace("·", ""), color = l.warn, fontSize = 38.sp, fontFamily = mono, maxLines = 1)
                    Text((rise?.let { "Rising ${it.roundToInt()}° a minute · " } ?: "") + w.about.lowercase().trimEnd('.') + " · tap to see it", color = mix(l.warn, l.text, 0.3f).copy(alpha = 0.8f), fontSize = 24.sp, fontFamily = mono, maxLines = 2)
                }
            }
        }
        Text("Nothing else until something needs you · tap anywhere for the full screen", color = l.muted, fontSize = 24.sp, fontFamily = mono, textAlign = TextAlign.Center, modifier = Modifier.offset(0.dp, 1600.dp).fillMaxWidth())
    }
}
}
