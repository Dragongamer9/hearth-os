package dev.hearthos.truck.ui.boards

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.Music
import dev.hearthos.truck.ui.BoardFit
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.hearth
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.pages.MapsApps
import kotlin.math.cos
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import kotlin.math.sin

/** Opens the maps app full screen (a "Maps" button on a board). */
private fun fullMaps(app: TruckApp) = MapsApps.open(app, app.settings.value.value.mapsApp, beside = false)

/** Opens the player that's playing (or the first one on the stereo). */
private fun openPlayer(app: TruckApp) {
    val p = Music.now.value?.pkg ?: Music.choices(app).firstOrNull()?.first ?: return
    Music.open(app, p)
}

private fun deg(v: Double?, unit: String = "°") = v?.roundToInt()?.let { "$it$unit" } ?: "--"

// ============================================================== 1 · Orbit

/** Board more2-1: Orbit, a round watch face with everything orbiting it. */
@Composable
fun OrbitBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1780) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val hot = l.fx?.rpmA ?: l.warn
    Box(Modifier.fillMaxSize()) {
        Text(clock(nowMillis()), color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Light, modifier = Modifier.offset(40.dp, 28.dp))
        Row(Modifier.align(Alignment.TopEnd).padding(top = 36.dp, end = 40.dp), horizontalArrangement = Arrangement.spacedBy(26.dp)) {
            Text("● ", color = if (sourceWords(r) != null) l.accent else l.warn, fontSize = 22.sp); Text(sourceWords(r) ?: "No truck data yet", color = l.soft, fontSize = 22.sp, modifier = Modifier.offset((-26).dp))
            Text(r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F", color = l.soft, fontSize = 22.sp)
        }
        // the dial (centre 600, 710)
        Canvas(Modifier.at(0, 110, 1200, 1200)) {
            val k = size.width / 1200f
            val c = Offset(600f * k, 600f * k)
            drawCircle(Brush.radialGradient(listOf(mix(l.bg, l.text, 0.08f), mix(l.bg, Color.Black, 0.3f)), c, 345f * k), 345f * k, c)
            drawCircle(l.soft.copy(alpha = 0.35f), 345f * k, c, style = Stroke(4f * k))
            for (t in 0..60) {
                val a = Math.toRadians(135.0 + t * 270.0 / 60)
                val r1 = (if (t % 5 == 0) 312f else 325f) * k; val r2 = 338f * k
                drawLine(if (t % 5 == 0) l.soft else l.soft.copy(alpha = 0.3f), Offset(c.x + r1 * cos(a).toFloat(), c.y + r1 * sin(a).toFloat()), Offset(c.x + r2 * cos(a).toFloat(), c.y + r2 * sin(a).toFloat()), (if (t % 5 == 0) 4f else 2f) * k)
            }
            ringArc(SolidColor(l.accent.copy(alpha = 0.12f)), c, 300f * k, 1f, 26f * k)
            (r.speedMph ?: r.gpsMph)?.let { ringArc(Brush.sweepGradient(listOf(l.accent, mix(l.accent, Color.White, 0.4f), l.accent), c), c, 300f * k, (it / 120.0).toFloat(), 26f * k) }
            ringArc(SolidColor(hot.copy(alpha = 0.15f)), c, 262f * k, 1f, 8f * k)
            r.rpm?.let { ringArc(SolidColor(hot), c, 262f * k, (it / 6000.0).toFloat(), 8f * k) }
            // fuel along the bottom of the face
            val fc = Offset(600f * k, 619.4f * k); val fr = 260f * k
            drawArc(l.soft.copy(alpha = 0.15f), 117.5f, -55f, false, Offset(fc.x - fr, fc.y - fr), Size(fr * 2, fr * 2), style = Stroke(10f * k, cap = StrokeCap.Round))
            r.fuelPct?.let { drawArc(l.accent, 117.5f, -55f * (it / 100.0).toFloat().coerceIn(0f, 1f), false, Offset(fc.x - fr, fc.y - fr), Size(fr * 2, fr * 2), style = Stroke(10f * k, cap = StrokeCap.Round)) }
        }
        Column(Modifier.offset(0.dp, 110.dp + 440.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Big(n(r.speedMph ?: r.gpsMph), 230.sp, Color.White)
            Text(listOfNotNull("MPH", r.gear, r.rpm?.let { "%,d RPM".format(it.roundToInt()) }).joinToString(" · "), color = l.soft, fontSize = 28.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 6.sp)
            Row(Modifier.padding(top = 26.dp), horizontalArrangement = Arrangement.spacedBy(40.dp)) {
                listOf(deg(r.coolantF) to "COOLANT", deg(r.transF) to "TRANS", n(r.oilPsi) to "OIL PSI").forEach { (v, w) ->
                    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.width(110.dp)) { Text(v, color = Color.White, fontSize = 40.sp, fontWeight = FontWeight.Light); Text(w, color = l.soft, fontSize = 16.sp, letterSpacing = 3.sp) }
                }
            }
            Text("● " + when (b.clear) { true -> "ALL CLEAR"; false -> "${b.warnings.size + (b.codes?.size ?: 0)} TO SEE"; null -> "NOT READ YET" }, color = when (b.clear) { true -> l.accent; false -> l.warn; null -> l.soft }, fontSize = 22.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 3.sp, modifier = Modifier.padding(top = 18.dp))
            Spacer(Modifier.height(if (l.hearth) 22.dp else 64.dp))
            Text("FUEL ${r.fuelPct?.roundToInt()?.let { "$it%" } ?: "--"} · ${b.rangeMi?.let { "%,d MI".format(it) } ?: "-- MI"}", color = l.soft, fontSize = 18.sp, letterSpacing = 3.sp)
        }
        // the satellites round the dial
        val sats = listOf(
            Triple("map", "Maps", { fullMaps(app); Unit }), Triple("music", "Music", { openPlayer(app) }), Triple("stream", "Play a PC", b.tiles[0].go),
            Triple("codes", "Codes", { go(Page.Codes) }), Triple("truck", "Your truck", { go(Page.Truck) }), Triple("pump", "Trip & fuel", { go(Page.Trip) }),
            Triple("trailer", "Towing", { go(Page.Towing) }), Triple("laptop", "Laptop", { go(Page.Laptop) }), Triple("claude", "Claude", { go(Page.Claude) }), Triple("gear", "Quick", { go(Page.Quick) }),
        )
        sats.forEachIndexed { i, (icon, name, act) ->
            val a = Math.toRadians(-90.0 + i * 36)
            val x = 600 + 455 * cos(a); val y = (710 + 455 * sin(a)).coerceAtMost(1190.0)
            val lit = icon == "map" && b.turn != null
            Column(
                Modifier.offset((x - 75).dp, (y - 75).dp).size(150.dp).clip(CircleShape).background(Brush.radialGradient(listOf(mix(l.bg, l.text, 0.14f), mix(l.bg, l.text, 0.04f))))
                    .border(2.dp, if (lit) hot else l.soft.copy(alpha = 0.25f), CircleShape).clickable(onClick = act),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
            ) { Icon(icon, if (lit) hot else l.accent, 46.dp); Spacer(Modifier.height(4.dp)); Text(name, color = l.soft, fontSize = 18.sp, fontWeight = FontWeight.SemiBold) }
        }
        // the live map lens and now playing
        val lens = RoundedCornerShape(topStart = 150.dp, bottomStart = 150.dp, topEnd = 40.dp, bottomEnd = 40.dp)
        // Stock stereo in the lens's round end, right before the map (the owner, Dec 12)
        MapsCard(app, Modifier.at(40, 1290, 760, 300).clip(lens).border(2.dp, l.soft.copy(alpha = 0.3f), lens), buttons = false, stockWidth = 200.dp) {
            b.turn?.let { t -> TurnChip(t, Modifier.offset(20.dp, 20.dp)) }
        }
        val pod = RoundedCornerShape(topStart = 40.dp, bottomStart = 40.dp, topEnd = 150.dp, bottomEnd = 150.dp)
        NowPlayingBlock(Modifier.at(820, 1290, 340, 300).clip(pod).background(Brush.linearGradient(listOf(Color(0xFF3A1D3A), mix(l.bg, l.text, 0.05f)))).border(2.dp, l.soft.copy(alpha = 0.3f), pod).padding(30.dp), hot)
        // Fueling up, one tap, beside the round switches (the owner, Dec 11)
        FuelUpButton(app, Modifier.at(40, 1610, 310, 96), lines = 2, short = true, size = 22.sp, height = 96.dp, radius = 48.dp, fill = mix(l.bg, l.text, 0.06f))
        // the three round switches
        switches(app, b.s).forEachIndexed { i, (_, _, sw) ->
            val short = listOf("BARS" to "hidden", "NIGHT" to "dim", "SAY" to "warnings")[i]
            Column(
                Modifier.offset((372 + i * 180).dp, 1610.dp).size(96.dp).clip(CircleShape).background(if (sw.first) l.accent.copy(alpha = 0.15f) else Color.Transparent)
                    .border(3.dp, if (sw.first) l.accent else l.soft.copy(alpha = 0.25f), CircleShape).clickable { sw.second(!sw.first) },
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
            ) { Text(short.first, color = if (sw.first) l.accent else l.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold); Text(short.second, color = if (sw.first) l.accent else l.text, fontSize = 12.sp) }
        }
    }
}

/** "↱ 0.4 mi · US-287 N" on a dark chip over a map. */
@Composable
fun TurnChip(t: dev.hearthos.truck.data.NextTurn, modifier: Modifier = Modifier, upper: Boolean = false, mono: Boolean = false, color: Color = Color.White) {
    val (d, road) = t.parts()
    val words = (if (t.left()) "↰ " else "↱ ") + listOf(d, road.removePrefix("Turn ").removePrefix("turn ")).filter { it.isNotBlank() }.joinToString(" · ")
    Text(if (upper) words.uppercase() else words, color = color, fontSize = 22.sp, fontFamily = if (mono) FontFamily.Monospace else null, maxLines = 1,
        modifier = modifier.clip(RoundedCornerShape(14.dp)).background(Color.Black.copy(alpha = 0.6f)).padding(horizontal = 16.dp, vertical = 6.dp))
}

/** NOW PLAYING with the song, the artist and the three buttons (Orbit's pod). */
@Composable
fun NowPlayingBlock(modifier: Modifier, play: Color) {
    val l = LocalLook.current
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val why = musicWhyNot()
    val (n, _) = nowPlaying()
    Column(modifier) {
        Text("NOW PLAYING", color = l.soft, fontSize = 16.sp, letterSpacing = 3.sp)
        Text(if (why != null) "Allow Music" else n?.title ?: "Nothing playing", color = l.text, fontSize = 26.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 10.dp).then(if (why != null) Modifier.clickable { openNotificationAccess(ctx) } else Modifier))
        Text(if (why != null) "Tap to allow notification access" else n?.artist.orEmpty(), color = l.soft, fontSize = 18.sp, maxLines = 1)
        Row(Modifier.padding(top = 30.dp), horizontalArrangement = Arrangement.spacedBy(30.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.clickable { Music.previous() }) { MediaIcon("prev", l.text, 40.dp) }
            Box(Modifier.clickable { Music.playPause() }) { MediaIcon(if (n?.playing == true) "pause" else "play", play, 40.dp) }
            Box(Modifier.clickable { Music.next() }) { MediaIcon("next", l.text, 40.dp) }
        }
    }
}

// ============================================================== 2 · Rail

/** Board more2-2: Rail (pages down a rail on the left, the climate down the right in the side bar). */
@Composable
fun RailBoard(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) = BoardFit(1060, 1920) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val panel = mix(l.bg, l.text, 0.05f)
    val edge = mix(l.bg, l.text, 0.12f)
    var music by remember { mutableStateOf(false) }
    @Composable fun p(x: Int, y: Int, w: Int, h: Int, content: @Composable () -> Unit) =
        Box(Modifier.at(x, y, w, h).clip(RoundedCornerShape(8.dp)).background(panel).border(1.dp, edge, RoundedCornerShape(8.dp))) { content() }
    @Composable fun k(t: String) = Text(t.uppercase(), color = l.soft, fontSize = 17.sp, letterSpacing = 2.sp)
    Box(Modifier.fillMaxSize()) {
        // the left rail
        Column(Modifier.width(150.dp).fillMaxHeight().background(mix(l.bg, Color.Black, 0.35f)).border(1.dp, edge).padding(top = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            @Composable fun ri(icon: String, name: String, on: Boolean = false, click: () -> Unit) =
                Column(Modifier.size(118.dp, 104.dp).clip(RoundedCornerShape(10.dp)).background(if (on) l.accent else Color.Transparent).clickable(onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                    Icon(icon, if (on) mix(l.bg, Color.Black, 0.3f) else l.soft, 44.dp); Spacer(Modifier.height(6.dp)); Text(name, color = if (on) mix(l.bg, Color.Black, 0.3f) else l.soft, fontSize = 16.sp)
                }
            ri("engine", "Drive", on = !music) { music = false }
            ri("map", "Maps") { music = false; fullMaps(app) }
            ri("music", "Music", on = music) { music = !music }
            ri("truck", "Truck") { go(Page.Truck) }
            ri("codes", "Codes") { go(Page.Codes) }
            ri("pump", "Trip") { go(Page.Trip) }
            ri("trailer", "Tow") { go(Page.Towing) }
            ri("stream", "Play PC", click = b.tiles[0].go)
            ri("laptop", "Laptop") { go(Page.Laptop) }
            ri("gear", "Quick") { go(Page.Quick) }
            Spacer(Modifier.weight(1f))
            ri("home", "Home", click = ctl.home); ri("back", "Back", click = ctl.back); ri("apps", "Apps", click = ctl.apps); ri("recents", "Recents", click = ctl.recents)
            Spacer(Modifier.height(10.dp))
        }
        Row(Modifier.offset(180.dp, 30.dp).width(850.dp), verticalAlignment = Alignment.Bottom) {
            Text("Drive", color = Color.White, fontSize = 44.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
            Text("${clock(nowMillis())} · ${r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F"} · ", color = l.soft, fontSize = 17.sp, letterSpacing = 2.sp)
            Text((sourceWords(r) ?: "NO DATA").replace("CAN box", "CAN").replace("OBD", "OBD").uppercase(), color = l.accent, fontSize = 17.sp, letterSpacing = 2.sp, modifier = Modifier.clickable { go(Page.AllData) })
        }
        // the live map (or Music), the next turn, Maps ▾ ⤢, and now playing along its bottom
        p(180, 110, 850, 640) {
            if (music) MusicCard(Modifier.fillMaxSize()) else MapsCard(app, Modifier.fillMaxSize(), buttons = false) {
                b.turn?.let { t ->
                    Row(Modifier.padding(20.dp).clip(RoundedCornerShape(8.dp)).background(l.accent).padding(horizontal = 22.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        TurnArrow(t.left(), mix(l.bg, Color.Black, 0.3f), 40.dp)
                        Text(t.parts().let { (d, rd) -> listOf(d, rd.removePrefix("Turn ")).filter { it.isNotBlank() }.joinToString(" · ") }, color = mix(l.bg, Color.Black, 0.3f), fontSize = 30.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                    }
                }
                Row(Modifier.align(Alignment.TopEnd).padding(20.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    MapButton("⤢") { fullMaps(app) }
                }
                val (nn, _) = nowPlaying()
                Row(Modifier.align(Alignment.BottomCenter).padding(20.dp).fillMaxWidth().height(96.dp).clip(RoundedCornerShape(8.dp)).background(mix(l.bg, Color.Black, 0.3f).copy(alpha = 0.92f)).padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    Art(nn, Modifier.size(64.dp), 6.dp, 0.sp)
                    Column(Modifier.weight(1f)) {
                        Text(nn?.title ?: "Nothing playing", color = Color.White, fontSize = 24.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                        Text(listOfNotNull(nn?.artist?.ifBlank { null }, nn?.app).joinToString(" · ").ifBlank { "Music" }, color = l.soft, fontSize = 17.sp, maxLines = 1)
                    }
                    Box(Modifier.clickable { Music.previous() }) { MediaIcon("prev", Color.White, 34.dp) }
                    Box(Modifier.clickable { Music.playPause() }) { MediaIcon(if (nn?.playing == true) "pause" else "play", l.accent, 34.dp) }
                    Box(Modifier.clickable { Music.next() }) { MediaIcon("next", Color.White, 34.dp) }
                }
            }
        }
        p(180, 770, 415, 330) {
            Column(Modifier.padding(24.dp)) { k("Speed"); Text(n(r.speedMph ?: r.gpsMph), color = Color.White, fontSize = 170.sp, fontWeight = FontWeight.Bold, lineHeight = 170.sp); Text(listOfNotNull("mph", r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · "), color = l.soft, fontSize = 17.sp, letterSpacing = 1.sp) }
        }
        p(615, 770, 415, 330) {
            Column(Modifier.padding(24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row { Column(Modifier.weight(1f)) { k("Coolant"); Text(deg(r.coolantF), color = Color.White, fontSize = 54.sp, fontWeight = FontWeight.Bold) }; Column(Modifier.weight(1f)) { k("Trans"); Text(deg(r.transF), color = Color.White, fontSize = 54.sp, fontWeight = FontWeight.Bold) } }
                Row { Column(Modifier.weight(1f)) { k("Oil"); Row(verticalAlignment = Alignment.Bottom) { Text(n(r.oilPsi), color = Color.White, fontSize = 54.sp, fontWeight = FontWeight.Bold); Text(" psi", color = l.soft, fontSize = 22.sp, modifier = Modifier.padding(bottom = 10.dp)) } }; Column(Modifier.weight(1f)) { k("Fuel"); Text(deg(r.fuelPct, "%"), color = Color.White, fontSize = 54.sp, fontWeight = FontWeight.Bold) } }
            }
        }
        p(180, 1120, 850, 300) {
            Row(Modifier.fillMaxSize().padding(24.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(30.dp)) {
                TruckModel(app, r, "top", Modifier.size(150.dp, 257.dp)) { TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.size(150.dp, 257.dp), Color.White, labels = false) }
                Column(Modifier.weight(1f)) {
                    k("Your truck")
                    listOf(
                        b.items[1].ok to (if (r.anyDoorOpen) "Something's open" else if (b.items[1].ok == null) "Doors not read yet" else "Doors, tailgate, hood shut"),
                        b.items[2].ok to "Tires ${b.tires} psi",
                        b.items[0].ok to (b.items[0].text.replace("No codes", "No trouble codes") + " · battery ${r.batteryV?.let { "%.1f V".format(it) } ?: "--"}"),
                    ).forEach { (ok, t) -> Row(Modifier.padding(top = 8.dp)) { Text("● ", color = when (ok) { true -> l.accent; false -> l.warn; null -> l.soft }, fontSize = 26.sp); Text(t, color = l.text, fontSize = 26.sp, maxLines = 1) } }
                }
            }
        }
        p(180, 1440, 850, 150) {
            Column(Modifier.padding(horizontal = 24.dp, vertical = 20.dp)) {
                k("Quick")
                Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    switches(app, b.s).forEach { (_, name, sw) ->
                        Text(name, color = if (sw.first) mix(l.bg, Color.Black, 0.3f) else l.soft, fontSize = 22.sp, fontWeight = if (sw.first) FontWeight.Bold else FontWeight.Normal,
                            modifier = Modifier.clip(RoundedCornerShape(8.dp)).background(if (sw.first) l.accent else Color.Transparent).border(1.dp, if (sw.first) l.accent else edge, RoundedCornerShape(8.dp)).clickable { sw.second(!sw.first) }.padding(horizontal = 20.dp, vertical = 12.dp))
                    }
                }
            }
        }
        p(180, 1610, 850, 270) {
            Column(Modifier.padding(horizontal = 24.dp, vertical = 20.dp).clickable { go(Page.Trip) }) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    k("Trip & fuel"); Spacer(Modifier.weight(1f))
                    // Fueling up, one tap (the owner, Dec 11)
                    FuelUpButton(app, lines = 2, size = 21.sp, height = 64.dp, radius = 8.dp, fill = mix(l.bg, Color.Black, 0.25f), activeFill = l.accent, activeFg = mix(l.bg, Color.Black, 0.3f))
                }
                Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                    listOf("%.0f".format(b.miToday) to "mi today", (b.tripMpg?.let { "%.1f".format(it) } ?: "--") to "mpg", (b.rangeMi?.toString() ?: "--") to "mi left", (monthCost(app)?.let { "$%,.0f".format(it) } ?: "--") to "this month").forEach { (v, w) ->
                        Column { Text(v, color = Color.White, fontSize = 60.sp, fontWeight = FontWeight.Bold); k(w) }
                    }
                }
            }
        }
    }
}

/** What fuel cost this month (from the fill-ups with a price), or null when none has one. */
fun monthCost(app: TruckApp): Double? {
    val start = java.util.Calendar.getInstance().apply { set(java.util.Calendar.DAY_OF_MONTH, 1); set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0) }.timeInMillis
    val f = app.logbook.fillUps.value.filter { it.at >= start && it.dollars > 0 }
    return if (f.isEmpty()) null else f.sumOf { it.dollars }
}

// ============================================================== 3 · Lanes

/** Board more2-3: Lanes (bands like a magazine page on paper: 01 Drive, 02 Map, 03 Music, 04 Truck, 05 Go). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun LanesBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1680) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val ink = l.text
    val red = l.accent
    val grey = mix(l.text, l.bg, 0.55f)
    val heavy = FontWeight.Black
    @Composable fun band(y: Int, h: Int, title: String, content: @Composable () -> Unit) =
        Box(Modifier.at(0, y, 1200, h)) {
            Box(Modifier.fillMaxWidth().height(2.dp).background(ink))
            Text(title.uppercase(), color = ink, fontSize = 20.sp, fontWeight = FontWeight.Bold, letterSpacing = 4.sp, modifier = Modifier.offset(40.dp, 18.dp))
            content()
        }
    Box(Modifier.fillMaxSize()) {
        Row(Modifier.offset(40.dp, 26.dp).width(1120.dp)) {
            Text(clock(nowMillis(), "h:mm a · EEE"), color = ink, fontSize = 24.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            Text("${r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F"} · ", color = ink, fontSize = 24.sp, fontWeight = FontWeight.SemiBold)
            Text("● ", color = if (sourceWords(r) != null) red else grey, fontSize = 24.sp); Text("Truck data", color = ink, fontSize = 24.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.clickable { go(Page.AllData) })
        }
        // the lane index
        Column(Modifier.offset(1166.dp, 200.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Box(Modifier.size(12.dp, 44.dp).clip(RoundedCornerShape(6.dp)).background(ink)); repeat(3) { Box(Modifier.size(12.dp).clip(CircleShape).background(grey.copy(alpha = 0.5f))) }
        }
        band(90, 460, "01 Drive") {
            Text(n(r.speedMph ?: r.gpsMph), color = ink, fontSize = 360.sp, fontWeight = heavy, letterSpacing = (-14).sp, lineHeight = 330.sp, modifier = Modifier.offset(30.dp, 40.dp))
            Text("mph", color = ink, fontSize = 40.sp, fontWeight = FontWeight.Bold, modifier = Modifier.offset(520.dp, 110.dp))
            Text(listOfNotNull(r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · ").ifBlank { "rpm --" }, color = grey, fontSize = 28.sp, modifier = Modifier.offset(520.dp, 170.dp))
            Column(Modifier.at(760, 70, 380, 340).clip(RoundedCornerShape(24.dp)).background(ink).padding(28.dp)) {
                val t = b.turn
                TurnArrow(t?.left() == true, l.bg, 110.dp, 2.2f)
                val (d, road) = t?.parts() ?: ("" to "")
                Text(if (t == null) "No route" else d.ifBlank { t.what }, color = l.bg, fontSize = 72.sp, fontWeight = heavy, modifier = Modifier.padding(top = 10.dp), maxLines = 1)
                Text(if (t == null) "Start directions in Maps" else road.removePrefix("Turn "), color = mix(l.bg, ink, 0.3f), fontSize = 24.sp, modifier = Modifier.padding(top = 8.dp), maxLines = 2)
            }
        }
        band(550, 360, "02 Map") {
            MapsCard(app, Modifier.at(40, 60, 1100, 280).clip(RoundedCornerShape(24.dp)).border(2.dp, ink, RoundedCornerShape(24.dp)), buttons = false) {
                Text("⤢ Google Maps".replace("Google Maps", dev.hearthos.truck.ui.boards.MAPS_CHOICES.firstOrNull { it.first == b.s.mapsApp }?.second ?: "Maps"), color = l.bg, fontSize = 24.sp, fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp).clip(RoundedCornerShape(36.dp)).background(ink).clickable { fullMaps(app) }.padding(horizontal = 26.dp, vertical = 12.dp))
            }
        }
        band(910, 250, "03 Music") {
            val why = musicWhyNot()
            val (nn, pos) = nowPlaying()
            Art(nn, Modifier.at(40, 62, 170, 170), 14.dp, 0.sp)
            Column(Modifier.offset(240.dp, 70.dp).width(580.dp)) {
                Text(if (why != null) "Allow Music" else nn?.title ?: "Nothing playing", color = ink, fontSize = 52.sp, fontWeight = heavy, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(if (why != null) "Notification access, once" else listOfNotNull(nn?.artist?.ifBlank { null }, nn?.app).joinToString(" · "), color = grey, fontSize = 26.sp, modifier = Modifier.padding(top = 6.dp), maxLines = 1)
                FillBar(nn?.takeIf { it.durationMs > 0 }?.let { pos.toFloat() / it.durationMs }, 6.dp, Modifier.padding(top = 24.dp).width(560.dp), SolidColor(ink))
            }
            Row(Modifier.align(Alignment.TopEnd).padding(top = 90.dp, end = 40.dp), horizontalArrangement = Arrangement.spacedBy(20.dp), verticalAlignment = Alignment.CenterVertically) {
                if (why != null) dev.hearthos.truck.ui.pages.ChipButton("Allow it") { openNotificationAccess(app) }
                else {
                    Box(Modifier.clickable { Music.previous() }) { MediaIcon("prev", ink, 44.dp) }
                    Box(Modifier.size(100.dp).clip(CircleShape).background(red).clickable { Music.playPause() }, contentAlignment = Alignment.Center) { MediaIcon(if (nn?.playing == true) "pause" else "play", Color.White, 44.dp) }
                    Box(Modifier.clickable { Music.next() }) { MediaIcon("next", ink, 44.dp) }
                }
            }
        }
        band(1160, 300, "04 Truck") {
            // Fueling up, one tap, above the fuel (the owner, Dec 11)
            FuelUpButton(app, Modifier.offset(700.dp, 6.dp).width(460.dp), lines = 2, size = 20.sp, height = 56.dp, radius = 26.dp, fg = ink, edge = ink, fill = Color.Transparent, activeFill = ink, activeFg = l.bg)
            Row(Modifier.offset(40.dp, 66.dp).width(1100.dp)) {
                listOf(deg(r.coolantF) to "Coolant", deg(r.transF) to "Transmission", n(r.oilPsi) to "Oil psi", deg(r.fuelPct, "%") to "Fuel · ${b.rangeMi?.let { "%,d mi".format(it) } ?: "-- mi"}", (r.batteryV?.let { "%.1f".format(it) } ?: "--") to "Battery V").forEach { (v, w) ->
                    Column(Modifier.weight(1f)) { Text(v, color = ink, fontSize = 76.sp, fontWeight = heavy); Text(w, color = grey, fontSize = 22.sp) }
                }
            }
            Row(Modifier.offset(40.dp, 210.dp)) {
                Text(when (b.clear) { true -> "ALL CLEAR"; false -> "${b.warnings.size + (b.codes?.size ?: 0)} TO SEE"; null -> "NOT READ YET" }, color = if (b.clear == false) red else ink, fontSize = 26.sp, fontWeight = FontWeight.Bold)
                Text(" · " + b.items.take(1).joinToString { it.text.lowercase() } + " · " + (if (r.anyDoorOpen) "something's open" else "doors, tailgate and hood shut") + " · tires ${b.tires}", color = grey, fontSize = 26.sp, maxLines = 1)
            }
        }
        band(1460, 220, "05 Go") {
            FlowRow(Modifier.offset(40.dp, 64.dp).width(1120.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                @Composable fun chip(t: String, black: Boolean, click: () -> Unit) =
                    Text(t, color = if (black) l.bg else ink, fontSize = 24.sp, fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.height(72.dp).clip(RoundedCornerShape(36.dp)).background(if (black) ink else Color.Transparent).border(2.dp, ink, RoundedCornerShape(36.dp)).clickable(onClick = click).padding(horizontal = 26.dp, vertical = 18.dp))
                b.tiles.dropLast(1).forEachIndexed { i, t -> chip(if (i == 0) "▶ ${t.title}" else t.short.replace("Trouble codes", "Codes"), i == 0 && t.hot, t.go) }
                switches(app, b.s).forEach { (_, name, sw) -> chip((if (sw.first) "✓ " else "") + name.replace("Stereo's bars hidden", "Bars hidden").replace("Darker at night", "Night dim"), sw.first) { sw.second(!sw.first) } }
                chip("Quick ›", false) { go(Page.Quick) }
            }
        }
    }
}

// ============================================================== 4 · Outrun

/** Board more2-4: Outrun (80s synth on a glowing screen: the sun with the speed, a grid road, a printout of the engine). */
@Composable
fun OutrunBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1675) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val pink = l.accent
    val cyan = l.fx?.glow ?: l.accent
    val yellow = Color(0xFFFFE14D)
    val mono = FontFamily.Monospace
    @Composable fun box(x: Int, y: Int, w: Int, h: Int, edge: Color = cyan, content: @Composable () -> Unit) =
        Box(Modifier.at(x, y, w, h).background(l.bg.copy(alpha = 0.75f)).border(2.dp, edge)) { content() }
    Box(Modifier.fillMaxSize()) {
        Canvas(Modifier.at(0, 60, 1200, 760)) {
            val k = size.width / 1200f
            // the floor
            val line = pink.copy(alpha = 0.8f)
            for (i in 0..24) drawLine(line, Offset(600f * k, 380f * k), Offset((i * 100f) * k, 760f * k), 2f * k)
            listOf(390f, 405f, 425f, 455f, 495f, 550f, 620f, 700f).forEach { y -> drawLine(line, Offset(0f, y * k), Offset(size.width, y * k), 2f * k) }
            // the sun, cut by stripes towards its bottom
            val c = Offset(600f * k, 380f * k); val rad = 300f * k
            drawArc(Brush.verticalGradient(listOf(yellow, Color(0xFFFF7A3C), pink), c.y - rad, c.y), 180f, 180f, true, Offset(c.x - rad, c.y - rad), Size(rad * 2, rad * 2))
            listOf(250f to 14f, 290f to 18f, 325f to 22f, 355f to 26f).forEach { (y, h) -> drawRect(l.bg, Offset(0f, y * k), Size(size.width, h * k)) }
        }
        Text(n(r.speedMph ?: r.gpsMph), color = Color.White, fontSize = 250.sp, fontWeight = FontWeight.Bold, fontFamily = mono, textAlign = TextAlign.Center, modifier = Modifier.offset(0.dp, 110.dp).fillMaxWidth())
        Text("M P H" + (r.gear?.let { "  ·  $it" } ?: ""), color = cyan, fontSize = 34.sp, fontFamily = mono, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center,
            modifier = Modifier.offset(470.dp, 455.dp).size(260.dp, 50.dp).background(l.bg))
        Row(Modifier.offset(36.dp, 24.dp).width(1128.dp)) {
            Text("HEARTH TRUCK // DRIVE", color = pink, fontSize = 28.sp, fontFamily = mono, modifier = Modifier.weight(1f))
            Text("${clock(nowMillis(), "HH:mm")}  ${r.outsideF?.let { "${it.roundToInt()}°F" } ?: "--°F"}  ${(sourceWords(r) ?: "NO DATA").replace("CAN box + OBD", "CAN+OBD").uppercase()}", color = cyan, fontSize = 28.sp, fontFamily = mono)
        }
        // rpm as glowing blocks (the last four the red zone)
        Row(Modifier.offset(150.dp, 830.dp).width(900.dp).height(34.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            val lit = ((r.rpm ?: 0.0) / 6000.0 * 30).roundToInt()
            for (i in 0 until 30) Box(Modifier.weight(1f).fillMaxHeight().background(if (i < lit) (if (i >= 26) pink else cyan) else if (i >= 26) pink.copy(alpha = 0.35f) else cyan.copy(alpha = 0.15f)))
        }
        Text("RPM ${r.rpm?.roundToInt() ?: "--"}", color = cyan, fontSize = 24.sp, fontFamily = mono, modifier = Modifier.offset(150.dp, 874.dp))
        box(36, 930, 560, 330) {
            Column(Modifier.padding(24.dp)) {
                fun ok(v: Double?, warn: Double, low: Boolean = false) = when { v == null -> "--"; (if (low) v < warn else v >= warn) -> "HOT"; else -> "OK" }
                listOf(
                    Triple("COOLANT .......", r.coolantF?.let { "${it.roundToInt()}°F" } ?: "--", ok(r.coolantF, b.s.warnCoolantF)),
                    Triple("TRANS .........", r.transF?.let { "${it.roundToInt()}°F" } ?: "--", ok(r.transF, b.s.warnTransF)),
                    Triple("OIL ...........", r.oilPsi?.let { "${it.roundToInt()} PSI" } ?: "--", ok(r.oilPsi, b.s.warnOilPsi, true).replace("HOT", "LOW")),
                    Triple("FUEL ..........", r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", b.rangeMi?.let { "${it}MI" } ?: "--"),
                    Triple("DOORS/TIRES ...", "", if (b.items[1].ok == false || b.items[2].ok == false) "CHECK" else if (b.items[1].ok == null && b.items[2].ok == null) "--" else "ALL OK"),
                ).forEach { (name, v, s) ->
                    Row { Text(name, color = l.text, fontSize = 30.sp, fontFamily = mono, maxLines = 1); Text(v, color = yellow, fontSize = 30.sp, fontFamily = mono); Text(" $s", color = if (s == "HOT" || s == "LOW" || s == "CHECK") pink else cyan, fontSize = 30.sp, fontFamily = mono) }
                }
                // Fueling up, one tap, under the fuel line (the owner, Dec 11)
                FuelUpButton(app, Modifier.padding(top = 12.dp), short = true, size = 24.sp, height = 54.dp, mono = true, upper = true, radius = 0.dp, fg = yellow, edge = pink, fill = Color.Transparent, activeFill = pink.copy(alpha = 0.3f), activeFg = Color.White)
            }
        }
        box(616, 930, 548, 330) {
            MapsCard(app, Modifier.fillMaxSize(), buttons = false) {
                b.turn?.let { t -> TurnChip(t, Modifier.padding(16.dp), upper = true, mono = true, color = yellow) }
                Text("[MAPS ⤢]", color = cyan, fontSize = 22.sp, fontFamily = mono, modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp).clickable { fullMaps(app) })
            }
        }
        box(36, 1280, 1128, 96, pink) {
            val (nn, _) = nowPlaying()
            val why = musicWhyNot()
            Row(Modifier.fillMaxSize().padding(horizontal = 24.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                Text("♪", color = pink, fontSize = 30.sp)
                Text(if (why != null) "NOW PLAYING > ALLOW NOTIFICATION ACCESS FOR MUSIC" else "NOW PLAYING > " + (nn?.let { listOf(it.title, it.artist, it.app).filter { s -> s.isNotBlank() }.joinToString(" - ") } ?: "NOTHING") .uppercase() + " >>>", color = l.text, fontSize = 30.sp, fontFamily = mono, maxLines = 1, overflow = TextOverflow.Clip, modifier = Modifier.weight(1f).then(if (why != null) Modifier.clickable { openNotificationAccess(app) } else Modifier))
                Text("[|<]", color = cyan, fontSize = 30.sp, fontFamily = mono, modifier = Modifier.clickable { Music.previous() })
                Text(if (nn?.playing == true) "[||]" else "[ >]", color = cyan, fontSize = 30.sp, fontFamily = mono, modifier = Modifier.clickable { Music.playPause() })
                Text("[>|]", color = cyan, fontSize = 30.sp, fontFamily = mono, modifier = Modifier.clickable { Music.next() })
            }
        }
        @Composable fun menu(x: Int, w: Int, rows: List<Triple<String, String, () -> Unit>>) = box(x, 1396, w, 262) {
            Column(Modifier.padding(horizontal = 24.dp, vertical = 4.dp)) {
                rows.forEachIndexed { i, (tag, t, act) ->
                    Row(Modifier.fillMaxWidth().height(50.dp).clickable(onClick = act), verticalAlignment = Alignment.CenterVertically) {
                        Text(tag, color = if (tag.startsWith("[X]") || tag.startsWith("[ ]")) cyan else yellow, fontSize = 26.sp, fontFamily = mono); Text(" $t", color = l.text, fontSize = 26.sp, fontFamily = mono, maxLines = 1)
                    }
                    if (i < rows.size - 1) Box(Modifier.fillMaxWidth().height(1.dp).background(cyan.copy(alpha = 0.3f)))
                }
            }
        }
        val t = b.tiles
        menu(36, 560, listOf(Triple("[1]", "PLAY A PC", t[0].go), Triple("[2]", "TROUBLE CODES", t[1].go), Triple("[3]", "YOUR TRUCK", t[2].go), Triple("[4]", "TRIP & FUEL", t[3].go), Triple("[5]", "TOWING", t[4].go)))
        val sw = switches(app, b.s)
        menu(616, 548, listOf(Triple("[6]", "LAPTOP & XBOX", t[5].go), Triple("[7]", "TALK TO CLAUDE", t[6].go)) + sw.map { (_, name, s) ->
            Triple(if (s.first) "[X]" else "[ ]", name.uppercase().replace("STEREO'S BARS HIDDEN", "STEREO BARS HIDDEN").replace("DARKER AT NIGHT", "NIGHT DIM"), { s.second(!s.first) })
        })
        // scan lines over everything (drawn only, never touched)
        Canvas(Modifier.fillMaxSize()) { var y = 0f; while (y < size.height) { drawRect(Color.Black.copy(alpha = 0.22f), Offset(0f, y), Size(size.width, 2f)); y += 5f } }
    }
}

// ============================================================== 5 · Rugged

/** One of Rugged's needle dials (cream face, ticks, numbers, the red zone, the orange needle), as the mockup draws them. */
private fun DrawScope.rugDial(cx: Float, cy: Float, rad: Float, lo: Float, hi: Float, step: Float, v: Float?, redFrom: Float?, k: Float) {
    val c = Offset(cx * k, cy * k); val r = rad * k
    drawCircle(Color(0xFF0E0F10), r + 14 * k, c); drawCircle(Color(0xFF55585D), r + 14 * k, c, style = Stroke(6 * k)); drawCircle(Color(0xFFF1E8D0), r, c)
    fun a(x: Float) = Math.toRadians((135 + 270 * (x - lo) / (hi - lo)).toDouble())
    redFrom?.let { val a0 = 135 + 270 * (it - lo) / (hi - lo); drawArc(Color(0xFFD6281E), a0, 405f - a0, false, Offset(c.x - r + 8 * k, c.y - r + 8 * k), Size((r - 8 * k) * 2, (r - 8 * k) * 2), style = Stroke(12 * k)) }
    var x = lo
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF1A1A1A.toInt(); textSize = 32f * k; textAlign = Paint.Align.CENTER; typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD) }
    while (x <= hi + 0.001f) {
        val an = a(x); val major = kotlin.math.abs(((x - lo) / step) % 1f) < 0.01f
        val r1 = if (major) r - 30 * k else r - 18 * k
        drawLine(Color(0xFF1A1A1A), Offset(c.x + r1 * cos(an).toFloat(), c.y + r1 * sin(an).toFloat()), Offset(c.x + (r - 4 * k) * cos(an).toFloat(), c.y + (r - 4 * k) * sin(an).toFloat()), (if (major) 5f else 2f) * k)
        if (major && rad > 150) drawIntoCanvas { it.nativeCanvas.drawText(x.roundToInt().toString(), c.x + (r - 62 * k) * cos(an).toFloat(), c.y + (r - 62 * k) * sin(an).toFloat() + 12 * k, paint) }
        x += step / 2
    }
    v?.let {
        val an = a(it.coerceIn(lo, hi))
        drawLine(Color(0xFFFF7B00), Offset(c.x - 30 * k * cos(an).toFloat(), c.y - 30 * k * sin(an).toFloat()), Offset(c.x + (r - 26 * k) * cos(an).toFloat(), c.y + (r - 26 * k) * sin(an).toFloat()), (if (rad > 150) 9f else 6f) * k, StrokeCap.Round)
    }
    drawCircle(Color(0xFF1A1A1A), (if (rad > 150) 24f else 14f) * k, c)
}

private val CREAM = Color(0xFFF1E8D0)
private val LABEL = Color(0xFFD9CFB5)
private val METAL = Brush.verticalGradient(listOf(Color(0xFF5A5E64), Color(0xFF3B3E43), Color(0xFF2C2E32)))

/** Board more2-5: Rugged (a brushed-metal instrument panel with needles, lamps, toggles and rubber buttons). */
@Composable
fun RuggedBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1824) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val orange = l.accent
    val bold = FontWeight.Bold
    Box(Modifier.fillMaxSize().background(METAL)) {
        Row(Modifier.offset(36.dp, 24.dp).width(1128.dp)) {
            Text(clock(nowMillis(), "h:mm a"), color = CREAM, fontSize = 28.sp, fontWeight = bold, letterSpacing = 2.sp, modifier = Modifier.weight(1f))
            Text("HEARTH · 2500 HD", color = orange, fontSize = 28.sp, fontWeight = bold, letterSpacing = 2.sp, modifier = Modifier.weight(1f), textAlign = TextAlign.Center)
            Text(r.outsideF?.let { "${it.roundToInt()}°F" } ?: "--°F", color = CREAM, fontSize = 28.sp, fontWeight = bold, modifier = Modifier.weight(1f), textAlign = TextAlign.End)
        }
        // the dial plate
        Box(Modifier.at(24, 84, 1152, 620).clip(RoundedCornerShape(18.dp)).background(Color(0xFF1B1C1E))) {
            Canvas(Modifier.fillMaxSize()) {
                val k = size.width / 1152f
                rugDial(300f, 236f, 196f, 0f, 120f, 20f, (r.speedMph ?: r.gpsMph)?.toFloat(), null, k)
                rugDial(852f, 236f, 196f, 0f, 6f, 1f, r.rpm?.let { (it / 1000).toFloat() }, 5f, k)
                rugDial(100f, 535f, 64f, 0f, 100f, 50f, r.fuelPct?.toFloat(), null, k)
                rugDial(380f, 535f, 64f, 100f, 260f, 80f, r.coolantF?.toFloat(), b.s.warnCoolantF.toFloat(), k)
                rugDial(660f, 535f, 64f, 0f, 80f, 40f, r.oilPsi?.toFloat(), null, k)
                rugDial(920f, 535f, 64f, 100f, 260f, 80f, r.transF?.toFloat(), b.s.warnTransF.toFloat(), k)
                listOf(Offset(22f, 22f), Offset(size.width / k - 22f, 22f), Offset(22f, size.height / k - 22f), Offset(size.width / k - 22f, size.height / k - 22f)).forEach { p ->
                    drawCircle(Brush.radialGradient(listOf(Color(0xFFD8DADD), Color(0xFF6B6E73)), Offset(p.x * k - 3 * k, p.y * k - 3 * k), 8 * k), 8 * k, Offset(p.x * k, p.y * k))
                }
            }
            // the big dials' names and values, the small dials' beside them
            Column(Modifier.offset(200.dp, 300.dp).width(200.dp), horizontalAlignment = Alignment.CenterHorizontally) { Text("MPH", color = Color(0xFF1A1A1A), fontSize = 30.sp, fontWeight = bold, letterSpacing = 3.sp); Text(n(r.speedMph ?: r.gpsMph), color = Color(0xFFD6281E), fontSize = 40.sp, fontWeight = bold) }
            Column(Modifier.offset(722.dp, 300.dp).width(260.dp), horizontalAlignment = Alignment.CenterHorizontally) { Text("RPM ×1000", color = Color(0xFF1A1A1A), fontSize = if (l.hearth) 24.sp else 30.sp, fontWeight = bold, letterSpacing = if (l.hearth) 1.sp else 3.sp, maxLines = 1); Text(n(r.rpm), color = Color(0xFFD6281E), fontSize = 40.sp, fontWeight = bold) }
            listOf(100 to ("FUEL" to deg(r.fuelPct, "%")), 380 to ("COOLANT" to deg(r.coolantF)), 660 to ("OIL PSI" to n(r.oilPsi)), 920 to ("TRANS" to deg(r.transF))).forEach { (x, p) ->
                Column(Modifier.offset((x + 94).dp, 500.dp)) { Text(p.first, color = LABEL, fontSize = if (l.hearth) 19.sp else 22.sp, fontWeight = bold, letterSpacing = if (l.hearth) 1.sp else 3.sp, maxLines = 1); Text(p.second, color = orange, fontSize = 38.sp, fontWeight = bold) }
            }
        }
        // the lamps: lit only when something's wrong; ALL CLEAR otherwise
        Row(Modifier.at(24, 724, 1152, 130).clip(RoundedCornerShape(18.dp)).background(METAL), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceAround) {
            val w = b.warnings.map { it.key }
            listOf("engine" to ((b.codes?.isNotEmpty() == true) || r.checkEngine == true), "oil" to ("oil" in w), "batt" to ("battery" in w), "therm" to ("coolant" in w || "trans" in w), "door" to r.anyDoorOpen, "tire" to w.any { it.startsWith("tire") }).forEach { (icon, on) ->
                Box(Modifier.size(74.dp).clip(CircleShape).background(if (on) Brush.radialGradient(listOf(Color(0xFFFFCF7A), orange)) else Brush.radialGradient(listOf(Color(0xFF3A3C40), Color(0xFF16171A)))).border(4.dp, Color(0xFF55585D), CircleShape), contentAlignment = Alignment.Center) {
                    Icon(icon, if (on) Color(0xFF2B1300) else Color(0xFF55585D), 40.dp)
                }
            }
            val clear = b.clear
            Box(Modifier.size(180.dp, 74.dp).clip(RoundedCornerShape(37.dp)).background(Brush.radialGradient(if (clear == false) listOf(Color(0xFFFFCF7A), orange) else if (clear == true) listOf(Color(0xFF9DFFB0), Color(0xFF1FBF4C)) else listOf(Color(0xFF3A3C40), Color(0xFF16171A)))), contentAlignment = Alignment.Center) {
                Text(when (clear) { true -> "ALL CLEAR"; false -> "${b.warnings.size + (b.codes?.size ?: 0)} TO SEE"; null -> "NO DATA" }, color = if (clear == null) Color(0xFF888888) else Color(0xFF062B10), fontSize = 26.sp, fontWeight = bold, letterSpacing = 2.sp)
            }
        }
        // the live map in a bezel (swipe it for Stock stereo and Music)
        Box(Modifier.at(24, 874, 700, 420).clip(RoundedCornerShape(18.dp)).background(Color(0xFF111111)).padding(16.dp)) {
            // Stock stereo right before Maps, then Music (TOP_CARDS); it opens on Maps
            val pager = rememberPagerState(initialPage = cardStart(dev.hearthos.truck.data.QuickSwitch.cardAsk.value?.first, null, MAP_PAGE)) { TOP_CARDS.size }
            // the quick switch (QuickSwitch.kt): the bar's Stereo | Maps | Music and Swap turn this slider too; B's peeks
            if (!dev.hearthos.truck.ui.bar.LocalPreview.current) QuickCardSync(app, pager)
            Box(Modifier.fillMaxSize().clip(RoundedCornerShape(10.dp))) {
                HorizontalPager(pager, Modifier.fillMaxSize(), userScrollEnabled = TOP_CARDS[pager.currentPage] == "music") { p ->
                    when (TOP_CARDS[p]) {
                        "maps" -> MapsCard(app, Modifier.fillMaxSize(), buttons = false, stock = false) {
                            b.turn?.let { t -> TurnChip(t, Modifier.padding(14.dp), upper = true) }
                        }
                        "stock" -> LiveStockCard(Modifier.fillMaxSize())
                        else -> MusicCard(Modifier.fillMaxSize())
                    }
                }
                Row(Modifier.align(Alignment.BottomEnd).padding(14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    val scope = androidx.compose.runtime.rememberCoroutineScope()
                    repeat(TOP_CARDS.size) { i -> Box(Modifier.size(if (pager.currentPage == i) 26.dp else 8.dp, 8.dp).clip(RoundedCornerShape(4.dp)).background(if (pager.currentPage == i) orange else Color(0xFF888888)).clickable { scope.launchPage(pager, i) }) }
                }
                if (dev.hearthos.truck.data.QuickSwitch.opts(b.s).pages) CardPeeks(pager, 46.dp)
            }
        }
        // the toggle switches
        Column(Modifier.at(744, 874, 432, 420).clip(RoundedCornerShape(18.dp)).background(METAL).padding(24.dp)) {
            Text("SWITCHES", color = LABEL, fontSize = 20.sp, fontWeight = bold, letterSpacing = 3.sp)
            Row(Modifier.fillMaxWidth().padding(top = 10.dp), horizontalArrangement = Arrangement.SpaceAround) {
                switches(app, b.s).forEach { (_, name, sw) ->
                    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.clickable { sw.second(!sw.first) }) {
                        Toggle(sw.first, name == "Stereo's bars hidden", orange)
                        Spacer(Modifier.height(20.dp))
                        Text(when (name) { "Stereo's bars hidden" -> "BARS OFF"; "Darker at night" -> "NIGHT DIM"; else -> "SAY WARN" }, color = LABEL, fontSize = 18.sp, fontWeight = bold, letterSpacing = 2.sp)
                    }
                }
            }
            // Fueling up, one tap, as a rubber key (the owner, Dec 11)
            Spacer(Modifier.height(12.dp))
            val fs by app.fueling.active.collectAsState()
            val (fw, _) = dev.hearthos.truck.data.fuelButtonWords(fs, true) { clock(it) }
            dev.hearthos.truck.ui.bar.RugKey(384, 66, click = { app.fuelTap() }) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    Icon("pump", orange, 36.dp)
                    Text((if (fs != null) "$fw · DONE" else fw).uppercase(), color = if (fs != null) orange else CREAM, fontSize = 23.sp, fontWeight = bold, letterSpacing = 1.sp, maxLines = 1)
                }
            }
        }
        // the rubber buttons
        val tiles = b.tiles
        val rug = listOf(Triple("stream", "PLAY PC", tiles[0].go), Triple("codes", "CODES", tiles[1].go), Triple("truck", "TRUCK", tiles[2].go), Triple("pump", "TRIP", tiles[3].go),
            Triple("trailer", "TOWING", tiles[4].go), Triple("theater", "THEATER", tiles[5].go), Triple("claude", "CLAUDE", tiles[6].go), Triple("music", "MUSIC", { openPlayer(app) }))
        rug.forEachIndexed { i, (icon, name, act) ->
            Box(Modifier.offset((24 + (i % 4) * 300).dp, (1316 + (i / 4) * 144).dp)) {
                dev.hearthos.truck.ui.bar.RugKey(250, 120, click = act) { Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) { Icon(icon, orange, 44.dp); Text(name, color = CREAM, fontSize = 26.sp, fontWeight = bold, letterSpacing = 1.sp) } }
            }
        }
        // now playing
        Row(Modifier.at(24, 1610, 1152, 180).clip(RoundedCornerShape(18.dp)).background(Color(0xFF141517)).padding(horizontal = 26.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(26.dp)) {
            val (nn, _) = nowPlaying()
            val why = musicWhyNot()
            Art(nn, Modifier.size(130.dp), 10.dp, 0.sp)
            Column(Modifier.weight(1f)) {
                Text("NOW PLAYING" + (nn?.app?.let { " · ${it.uppercase()}" } ?: ""), color = LABEL, fontSize = 20.sp, fontWeight = bold, letterSpacing = 2.sp)
                Text((if (why != null) "ALLOW MUSIC" else nn?.title ?: "NOTHING PLAYING").uppercase(), color = CREAM, fontSize = 40.sp, fontWeight = bold, maxLines = 1, modifier = if (why != null) Modifier.clickable { openNotificationAccess(app) } else Modifier)
                Text((if (why != null) "NOTIFICATION ACCESS, ONCE" else nn?.artist.orEmpty()).uppercase(), color = Color(0xFF9A917C), fontSize = 22.sp, maxLines = 1)
            }
            dev.hearthos.truck.ui.bar.RugKey(96, 96, click = { Music.previous() }) { MediaIcon("prev", CREAM, 30.dp) }
            dev.hearthos.truck.ui.bar.RugKey(96, 96, click = { Music.playPause() }) { MediaIcon(if (nn?.playing == true) "pause" else "play", orange, 30.dp) }
            dev.hearthos.truck.ui.bar.RugKey(96, 96, click = { Music.next() }) { MediaIcon("next", CREAM, 30.dp) }
        }
    }
}

private fun kotlinx.coroutines.CoroutineScope.launchPage(p: androidx.compose.foundation.pager.PagerState, i: Int) { launch { p.animateScrollToPage(i) } }

/** An aircraft toggle: the lever up when on (with its orange collar for the first), down when off. */
@Composable
private fun Toggle(on: Boolean, collar: Boolean, orange: Color) {
    Canvas(Modifier.size(80.dp, 200.dp)) {
        val w = size.width; val h = size.height
        drawRoundRect(Color(0xFF1C1D20), Offset(w * 0.25f, h * 0.27f), Size(w * 0.5f, h * 0.45f), androidx.compose.ui.geometry.CornerRadius(6f))
        if (on && collar) drawRect(orange, Offset(w * 0.05f, h * 0.18f), Size(w * 0.9f, h * 0.1f))
        val tip = if (on) Offset(w / 2, h * 0.08f) else Offset(w / 2, h * 0.92f)
        drawLine(Color(0xFFD8DADD), Offset(w / 2, h / 2), tip, 8f, StrokeCap.Round)
        drawCircle(Color(0xFFE5E5E5), 14f * w / 80f, tip)
    }
}
