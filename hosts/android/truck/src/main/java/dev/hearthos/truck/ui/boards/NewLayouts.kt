package dev.hearthos.truck.ui.boards

import android.content.Context
import android.graphics.Paint
import android.widget.Toast
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.AirMode
import dev.hearthos.truck.data.BRAKE_GAIN_WHY
import dev.hearthos.truck.data.Calm
import dev.hearthos.truck.data.CalmIn
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.FIND_ON_THE_WAY
import dev.hearthos.truck.data.Gps
import dev.hearthos.truck.data.Music
import dev.hearthos.truck.data.NO_TRAILER_SENSORS
import dev.hearthos.truck.data.NO_TRAILER_SENSORS_WHY
import dev.hearthos.truck.data.TILE_SIZES
import dev.hearthos.truck.data.TileEdit
import dev.hearthos.truck.data.TileSpot
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.data.compassPoint
import dev.hearthos.truck.data.encodeTiles
import dev.hearthos.truck.data.gradeWords
import dev.hearthos.truck.data.mapsSearchUri
import dev.hearthos.truck.data.mmss
import dev.hearthos.truck.data.needsObd
import dev.hearthos.truck.data.parseTiles
import dev.hearthos.truck.data.rangeMiles
import dev.hearthos.truck.data.sevenPinWords
import dev.hearthos.truck.data.tankSet
import dev.hearthos.truck.data.tileRows
import dev.hearthos.truck.data.towingMpg
import dev.hearthos.truck.ui.BoardFit
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.shape
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.hearth
import dev.hearthos.truck.ui.asDark
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.bar.LocalPreview
import dev.hearthos.truck.ui.bar.repeatPress
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.pages.MapsApps
import dev.hearthos.truck.ui.pages.openSettings
import kotlinx.coroutines.launch
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/*
 * The six more layouts (docs/mockups/hearth-truck-more-layouts, layouts.html; the owner, Dec 12, 5:44 am: "that's
 * fine, add them all"): Tow & haul, Calm, Co-pilot, Tiles, Glass and Trail. Drawn in the mockups' units, everything
 * from real readings ("--" or why, never a made-up number), Stock stereo right before Maps on each (the owner, Dec 12),
 * and anything that belongs to a setting opens Settings at that row (openSettings).
 */

// ================================================================= shared bits

/** A layout's own Settings button: Settings itself from the top, the same as Quick settings' "All settings ›". */
fun openAllSettings(go: (Page) -> Unit) = go(Page.Settings) // = "All settings ›"

private fun say(ctx: Context, words: String?) { if (words != null) Toast.makeText(ctx, words, Toast.LENGTH_LONG).show() }

/** The maps app full screen (Google Maps, Waze or Apple Maps, as picked); says why when it can't. */
fun openMapsApp(app: TruckApp, ctx: Context) = say(ctx, MapsApps.open(ctx, app.settings.value.value.mapsApp, beside = false)?.let { "Maps: $it" })

/** The player that's playing (or the first one on the stereo); says why when there's none. */
fun openPlayerApp(ctx: Context) {
    val p = Music.now.value?.pkg ?: Music.choices(ctx).firstOrNull()?.first
    if (p == null) say(ctx, "No music player was found on this stereo.") else if (!Music.open(ctx, p)) say(ctx, "Couldn't open the player.")
}

/** Sends a search to Google Maps (Co-pilot's "Find on the way"); says why when Google Maps isn't there. */
fun findInMaps(ctx: Context, what: String) {
    val i = android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(mapsSearchUri(what))).setPackage(MapsApps.GOOGLE).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
    if (runCatching { ctx.startActivity(i) }.isFailure) say(ctx, "Google Maps isn't on this stereo, so Find on the way can't send it there.")
}

private fun deg0(v: Double?) = v?.roundToInt()?.let { "$it °F" } ?: "--"

/** The map's own dark words and buttons, also on a light page (a light look's dark text was lost on the map). */
@Composable
private fun DarkMap(content: @Composable () -> Unit) {
    val l = LocalLook.current
    if (!l.light) content() else androidx.compose.runtime.CompositionLocalProvider(LocalLook provides l.asDark()) { content() }
}

/** A card saying why something can't be shown (the trailer's sensors, the brake gain), with OK. */
@Composable
private fun WhyCard(text: String?, close: () -> Unit) {
    if (text == null) return
    val l = LocalLook.current
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.5f)).pointerInput(Unit) { detectTapGestures { close() } }, contentAlignment = Alignment.Center) {
        Column(Modifier.width(820.dp).clip(RoundedCornerShape(30.dp)).background(mix(l.bg, l.text, 0.06f)).border(2.dp, l.accent.copy(alpha = 0.6f), RoundedCornerShape(30.dp)).padding(40.dp)) {
            Text(text, color = l.text, fontSize = 28.sp, lineHeight = 38.sp)
            Spacer(Modifier.height(26.dp))
            Text("OK", color = l.accent, fontSize = 26.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.align(Alignment.End).clip(RoundedCornerShape(20.dp)).border(1.dp, l.accent, RoundedCornerShape(20.dp)).clickable(onClick = close).padding(horizontal = 30.dp, vertical = 12.dp))
        }
    }
}

/** Previous, play/pause, next, in a row (`play` colors the middle one). */
@Composable
private fun Controls(color: Color, play: Color, size: Dp, gap: Dp, modifier: Modifier = Modifier, round: Color? = null, bigRound: Color? = null) {
    val (n, _) = nowPlaying()
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(gap, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
        @Composable fun b(kind: String, c: Color, bg: Color?, s: Dp, act: () -> Unit) =
            Box(Modifier.size(s + if (bg != null) 40.dp else 16.dp).clip(CircleShape).background(bg ?: Color.Transparent).clickable(enabled = n != null, onClick = act), contentAlignment = Alignment.Center) { MediaIcon(kind, if (n != null) c else c.copy(alpha = 0.35f), s) }
        b("prev", color, round, size) { Music.previous() }
        b(if (n?.playing == true) "pause" else "play", play, bigRound ?: round, if (bigRound != null) size * 1.2f else size) { Music.playPause() }
        b("next", color, round, size) { Music.next() }
    }
}

/** The pickup from the side (the mockups' stand-in, for the drawn spots: Trail's slope, Glass's preview). */
private val PICKUP_SIDE = PathParser().parsePathString("M6 88V50q0-8 8-9l62-3 22-23q3-3 8-3h54q5 0 5 5v34h83q4 0 4 4v33z").toPath()
private val PICKUP_WIN1 = PathParser().parsePathString("M84 38l18-19h30v19z").toPath()
private val PICKUP_WIN2 = PathParser().parsePathString("M138 19h18v19h-18z").toPath()

private fun DrawScope.pickupSide(x: Float, y: Float, w: Float, body: Color, flip: Boolean = false) {
    val k = w / 260f
    withTransform({ translate(x, y); if (flip) scale(-1f, 1f, Offset(w / 2, 0f)); scale(k, k, Offset.Zero) }) {
        drawPath(PICKUP_SIDE, body)
        drawPath(PICKUP_WIN1, Color.Black.copy(alpha = 0.45f)); drawPath(PICKUP_WIN2, Color.Black.copy(alpha = 0.45f))
        drawLine(Color.Black.copy(alpha = 0.18f), Offset(6f, 66f), Offset(254f, 66f), 3f)
        for (cx in listOf(58f, 206f)) { drawCircle(Color(0xFF111111), 22f, Offset(cx, 88f)); drawCircle(Color(0xFF888888), 9f, Offset(cx, 88f)) }
    }
}

/** The trailer from above (Tow & haul): tongue, body, two axles. Its tires are drawn unlit: there are no trailer sensors. */
private fun DrawScope.trailerTop(x: Float, y: Float, w: Float, body: Color, edge: Color) {
    val k = w / 140f
    withTransform({ translate(x, y); scale(k, k, Offset.Zero) }) {
        drawPath(Path().apply { moveTo(70f, 0f); lineTo(50f, 50f); lineTo(90f, 50f); close() }, edge, style = Stroke(6f))
        for (ty in listOf(180f, 222f)) { drawRoundRect(Color(0xFF111111), Offset(4f, ty), Size(10f, 34f), CornerRadius(3f)); drawRoundRect(Color(0xFF111111), Offset(126f, ty), Size(10f, 34f), CornerRadius(3f)) }
        drawRoundRect(body, Offset(12f, 50f), Size(116f, 246f), CornerRadius(8f))
        drawLine(Color.Black.copy(alpha = 0.25f), Offset(24f, 70f), Offset(116f, 70f), 3f)
        drawLine(Color.Black.copy(alpha = 0.25f), Offset(24f, 276f), Offset(116f, 276f), 3f)
    }
}

/** The four tire pressures (front left, front right, rear left, rear right), "--" where not read. */
private fun psi(r: dev.hearthos.truck.data.Readings, w: Wheel): String = r.tires[w]?.psi?.roundToInt()?.toString() ?: "--"

/** Whether a tire is low (by Settings › Warnings' tire low by). */
private fun low(b: Board, w: Wheel): Boolean {
    val p = b.r.tires[w]?.psi ?: return false
    val want = if (w == Wheel.FrontLeft || w == Wheel.FrontRight) b.s.tireFrontPsi else b.s.tireRearPsi
    return p <= want - b.s.warnTireLowPsi
}

/** Miles today and how long (from the trip log and the trip now). */
private fun todayMinutes(app: TruckApp): Long {
    val trips = app.logbook.trips.value
    val dayStart = java.util.Calendar.getInstance().apply { set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0) }.timeInMillis
    val cur = app.meter.current()
    return (trips.filter { it.start >= dayStart } + cur).sumOf { (it.end - it.start).coerceAtLeast(0) } / 60_000
}

/** The open-door words ("Front left door, tailgate"). */
private fun openWords(r: dev.hearthos.truck.data.Readings): List<String> =
    r.doors.filter { it.value }.keys.map { it.words } + listOfNotNull(if (r.tailgateOpen == true) "tailgate" else null, if (r.hoodOpen == true) "hood" else null)

// ================================================================= 1 · Tow & haul

/** L1 Tow & haul: the rig from above with every tire, transmission huge, brake gain, towing range at towing mpg. */
@Composable
fun TowHaulBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1670) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val b = rememberBoard(app, go)
    val r = b.r
    val trips by app.logbook.trips.collectAsState()
    val trailers by app.logbook.trailers.collectAsState()
    val grade by Gps.grade.collectAsState()
    val stock = rememberStock()
    var why by remember { mutableStateOf<String?>(null) }
    val amber = l.accent
    val panel = l.fx?.glass ?: l.panel
    val edge = l.fx?.edge ?: l.line
    val dim = l.muted
    val good = l.good
    @Composable fun P(x: Int, y: Int, w: Int, h: Int, pad: Dp = 0.dp, body: @Composable BoxScope.() -> Unit) =
        Box(Modifier.at(x, y, w, h).clip(RoundedCornerShape(14.dp)).background(panel).border(1.dp, edge, RoundedCornerShape(14.dp)).padding(pad), content = body)
    @Composable fun K(t: String, m: Modifier = Modifier) = Text(t.uppercase(), color = dim, fontSize = 17.sp, letterSpacing = 2.4.sp, fontWeight = FontWeight.SemiBold, modifier = m)
    val heavy = FontWeight.Black
    Box(Modifier.fillMaxSize()) {
        // the top: TOW / HAUL, what the truck says about the trailer and Tow/Haul, the source, outside, Settings
        Row(Modifier.offset(30.dp, 16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            Text("TOW / HAUL", color = amber, fontSize = 44.sp, fontWeight = heavy, letterSpacing = 0.5.sp)
            val words = listOfNotNull(
                when (r.trailerPlugged) { true -> "Trailer connected"; false -> "No trailer plugged in"; null -> "Trailer: not read" },
                when (r.towHaul) { true -> "Tow/Haul on"; false -> "Tow/Haul off"; null -> null },
            )
            Text(words.joinToString(" · "), color = dim, fontSize = 20.sp)
        }
        Row(Modifier.align(Alignment.TopEnd).padding(top = 16.dp, end = 24.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            @Composable fun chip(click: (() -> Unit)?, body: @Composable () -> Unit) = Row(
                Modifier.height(52.dp).clip(RoundedCornerShape(10.dp)).background(panel).border(1.dp, edge, RoundedCornerShape(10.dp)).then(if (click != null) Modifier.clickable(onClick = click) else Modifier).padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) { body() }
            val src = sourceWords(r)
            chip(LocalOpenData.current) { GlowDot(if (src != null) good else l.warn); Text(src ?: "No truck data yet", color = l.text, fontSize = 20.sp) }
            chip(null) { Text(r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F", color = l.text, fontSize = 20.sp) }
            chip({ openAllSettings(go) }) { Icon("gear", l.text, 30.dp); Text("Settings", color = l.text, fontSize = 20.sp) }
        }
        // the hazard stripe
        Canvas(Modifier.at(0, 84, 1200, 10)) {
            var x = -20f
            while (x < size.width + 20f) {
                drawPath(Path().apply { moveTo(x, size.height); lineTo(x + 18f, 0f); lineTo(x + 36f, 0f); lineTo(x + 18f, size.height); close() }, amber)
                x += 50.9f
            }
        }

        // the rig from above: the truck's four tires (real), the hitch, the trailer (no sensors)
        P(24, 112, 620, 640) {
            K("The rig · tires in psi", Modifier.offset(24.dp, 20.dp))
            TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.at(226, 56, 140, 250), labels = false)
            Box(Modifier.at(286, 300, 20, 34).clip(RoundedCornerShape(4.dp)).background(if (r.trailerPlugged == true) amber else dim.copy(alpha = 0.4f)))
            Canvas(Modifier.at(226, 326, 140, 300)) { trailerTop(0f, 0f, size.width, mix(l.bg, l.text, 0.22f), dim) }
            @Composable fun Psi(x: Int, y: Int, v: String, name: String, warn: Boolean, known: Boolean, click: () -> Unit) =
                Column(
                    Modifier.at(x, y, 96, 58).clip(RoundedCornerShape(10.dp)).background(l.bg).border(2.dp, if (!known) dim.copy(alpha = 0.4f) else if (warn) amber else good, RoundedCornerShape(10.dp)).clickable(onClick = click),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                ) {
                    Text(v, color = if (!known) dim else if (warn) amber else l.text, fontSize = 26.sp, fontWeight = FontWeight.Bold, lineHeight = 26.sp)
                    Text(name, color = dim, fontSize = 12.sp, letterSpacing = 1.sp, lineHeight = 12.sp)
                }
            val truck = { go(Page.Truck) }
            Psi(112, 84, psi(r, Wheel.FrontLeft), "FRONT L", low(b, Wheel.FrontLeft), r.tires[Wheel.FrontLeft] != null, truck)
            Psi(404, 84, psi(r, Wheel.FrontRight), "FRONT R", low(b, Wheel.FrontRight), r.tires[Wheel.FrontRight] != null, truck)
            Psi(112, 240, psi(r, Wheel.RearLeft), "REAR L", low(b, Wheel.RearLeft), r.tires[Wheel.RearLeft] != null, truck)
            Psi(404, 240, psi(r, Wheel.RearRight), "REAR R", low(b, Wheel.RearRight), r.tires[Wheel.RearRight] != null, truck)
            // the trailer's tires keep their spots, but nothing reads them: never a number (tap says why)
            val noSensor = { why = NO_TRAILER_SENSORS_WHY }
            listOf(112 to 500, 404 to 500, 112 to 566, 404 to 566).forEach { (x, y) -> Psi(x, y, "--", "TRAILER", false, false, noSensor) }
            val (pin, pinOk) = sevenPinWords(r.trailerPlugged)
            Column(Modifier.offset(24.dp, 396.dp).width(180.dp).clickable(onClick = noSensor)) {
                Text("7-pin", color = dim, fontSize = 18.sp)
                Text(pin, color = when (pinOk) { true -> good; false -> l.text; null -> dim }, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                Text("Lights: no sensor", color = dim, fontSize = 18.sp)
            }
            Column(Modifier.offset(428.dp, 396.dp).width(180.dp).clickable(onClick = noSensor)) {
                Text("Trailer tires", color = amber, fontSize = 18.sp)
                Text(NO_TRAILER_SENSORS, color = amber, fontSize = 22.sp, fontWeight = FontWeight.Bold, lineHeight = 26.sp)
                Text("Tap to see why", color = dim, fontSize = 18.sp)
            }
        }

        // what towing needs to watch: transmission huge, brake gain (not ours to set), coolant, oil, battery
        P(664, 112, 512, 640, pad = 0.dp) {
            Column(Modifier.fillMaxSize().padding(horizontal = 26.dp, vertical = 20.dp)) {
                K("Transmission")
                val tr = r.transF
                Row(verticalAlignment = Alignment.Bottom) {
                    Text(tr?.roundToInt()?.toString() ?: "--", color = l.text, fontSize = 150.sp, fontWeight = heavy, lineHeight = 158.sp)
                    Text(if (tr != null) "°F" else "", color = dim, fontSize = 60.sp, fontWeight = heavy, modifier = Modifier.padding(bottom = 22.dp))
                }
                if (tr == null) Text("— (needs the OBD adapter)", color = dim, fontSize = 19.sp, modifier = Modifier.clickable { openSettings(go, "truck-data") })
                Box(Modifier.padding(vertical = 4.dp).fillMaxWidth().height(14.dp).clip(RoundedCornerShape(7.dp)).background(mix(l.bg, l.text, 0.15f))) {
                    tr?.let { v -> Box(Modifier.fillMaxWidth((((v - 100) / 150).toFloat()).coerceIn(0f, 1f)).fillMaxHeight().background(if (v >= b.s.warnTransF) l.warn else amber)) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("Cool", color = dim, fontSize = 16.sp)
                    // the watch line is Settings › Warnings' own (a tap opens it there)
                    Text("Watch ${b.s.warnTransF.roundToInt()} °F", color = dim, fontSize = 16.sp, modifier = Modifier.clickable { openSettings(go, "warnings") })
                    Text("Hot 250 °F", color = dim, fontSize = 16.sp)
                }
                Spacer(Modifier.height(18.dp))
                @Composable fun row(click: (() -> Unit)?, left: @Composable () -> Unit, right: @Composable () -> Unit) {
                    Row(Modifier.fillMaxWidth().height(64.dp).then(if (click != null) Modifier.clickable(onClick = click) else Modifier), verticalAlignment = Alignment.CenterVertically) {
                        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) { left() }
                        right()
                    }
                    Box(Modifier.fillMaxWidth().height(1.dp).background(edge))
                }
                // the brake gain: the truck's own controller keeps it, so − / + are off and say why (never pretend)
                val gainWhy = { why = BRAKE_GAIN_WHY }
                row(gainWhy, { Icon("brake", l.text, 30.dp); Text(" Trailer brake gain", color = l.text, fontSize = 22.sp) }) {
                    Icon("minus", dim.copy(alpha = 0.4f), 30.dp)
                    Text("  —  ", color = dim, fontSize = 34.sp, fontWeight = heavy)
                    Icon("plus", dim.copy(alpha = 0.4f), 30.dp)
                }
                row({ go(Page.Truck) }, { Text("Coolant", color = l.text, fontSize = 22.sp) }) { Text(deg0(r.coolantF), color = l.text, fontSize = 22.sp, fontWeight = FontWeight.Bold) }
                row({ go(Page.Truck) }, { Text("Oil pressure", color = l.text, fontSize = 22.sp) }) { Text(needsObd(r.oilPsi, "psi"), color = if (r.oilPsi == null) dim else l.text, fontSize = if (r.oilPsi == null) 18.sp else 22.sp, fontWeight = FontWeight.Bold) }
                row({ go(Page.Truck) }, { Icon("batt", l.text, 30.dp); Text(" Battery", color = l.text, fontSize = 22.sp) }) { Text(r.batteryV?.let { "%.1f V".format(it) } ?: "--", color = l.text, fontSize = 22.sp, fontWeight = FontWeight.Bold) }
            }
        }

        // speed, and fuel with the range at towing mpg (from the trip log's own towing trips)
        P(24, 772, 440, 290) {
            Column(Modifier.padding(horizontal = 26.dp, vertical = 20.dp)) {
                K("Speed")
                Text(n(r.speedMph ?: r.gpsMph), color = l.text, fontSize = 168.sp, fontWeight = heavy, lineHeight = 168.sp, maxLines = 1)
                Text(listOfNotNull("mph", r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }, grade?.let { "grade " + gradeWords(it) }).joinToString(" · "), color = dim, fontSize = 21.sp, maxLines = 1)
            }
        }
        P(484, 772, 692, 290) {
            val towing = b.trailer.isNotEmpty() || r.trailerPlugged == true
            val tmpg = towingMpg(trips)
            val mpg = if (towing) tmpg else b.tripMpg
            val range = rangeMiles(r.fuelPct, b.s.tankGal, mpg)
            Column(Modifier.padding(horizontal = 26.dp, vertical = 20.dp)) {
                K(if (towing) "Fuel · towing" else "Fuel")
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    Row(verticalAlignment = Alignment.Bottom) {
                        Text(r.fuelPct?.roundToInt()?.toString() ?: "--", color = l.text, fontSize = 110.sp, fontWeight = heavy, lineHeight = 116.sp)
                        Text("%", color = l.text, fontSize = 50.sp, fontWeight = heavy, modifier = Modifier.padding(bottom = 14.dp))
                    }
                    Column(Modifier.padding(bottom = 14.dp).width(200.dp).clickable { if (!tankSet(b.s.tankGal)) openSettings(go, "tank") else go(Page.Trip) }) {
                        Text(range?.let { "≈ %,d mi".format(it) } ?: if (!tankSet(b.s.tankGal)) "Set the tank size" else "-- mi", color = l.text, fontSize = 26.sp)
                        Text(
                            when { mpg != null -> "%.1f mpg".format(mpg) + if (towing) " towing" else ""; towing -> "no towing trips logged yet"; else -> "mpg after a few miles" },
                            color = dim, fontSize = 18.sp, lineHeight = 22.sp, maxLines = 2,
                        )
                    }
                }
                Box(Modifier.padding(top = 10.dp).width(330.dp).height(14.dp).clip(RoundedCornerShape(7.dp)).background(mix(l.bg, l.text, 0.15f))) {
                    r.fuelPct?.let { Box(Modifier.fillMaxWidth((it / 100).toFloat().coerceIn(0f, 1f)).fillMaxHeight().background(amber)) }
                }
            }
            FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 112.dp, end = 22.dp).width(250.dp), lines = 2, height = 150.dp, size = 26.sp, fill = amber, fg = l.ink, edge = amber, activeFill = amber, activeFg = l.ink, radius = 12.dp)
        }

        // the map (Stock stereo right before it), the next turn on a truck route, the trailer it's set for; now playing
        DarkMap { MapsCard(app, Modifier.at(24, 1082, 740, 260).clip(RoundedCornerShape(14.dp)), buttons = false, stockWidth = 150.dp) {
            Row(Modifier.padding(start = 20.dp, top = 18.dp).clip(RoundedCornerShape(10.dp)).background(l.bg.copy(alpha = 0.92f)).padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                b.turn?.let { TurnArrow(it.left(), amber, 40.dp) }
                Column {
                    Text(b.turn?.let { t -> t.parts().let { (d, road) -> listOf(road.removePrefix("Turn ").removePrefix("turn "), d).filter { it.isNotBlank() }.joinToString(" in ") } } ?: "No directions running", color = l.text, fontSize = 24.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                    val tr = trailers.firstOrNull { it.name == b.trailer }
                    Text(tr?.let { "Pulling ${it.name} · ${it.feet} ft" } ?: "No trailer picked · Towing ›", color = dim, fontSize = 17.sp, modifier = Modifier.clickable { go(Page.Towing) })
                }
            }
            Row(Modifier.align(Alignment.BottomEnd).padding(16.dp).clip(RoundedCornerShape(10.dp)).background(l.bg.copy(alpha = 0.92f)).clickable { openMapsApp(app, ctx) }.padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon("map", amber, 30.dp); Text(dev.hearthos.truck.ui.boards.MAPS_CHOICES.firstOrNull { it.first == b.s.mapsApp }?.second ?: "Maps", color = l.text, fontSize = 19.sp)
            }
        } }
        P(784, 1082, 392, 260) {
            val (np, _) = nowPlaying()
            Column(Modifier.padding(20.dp)) {
                K("Now playing")
                Row(Modifier.padding(top = 12.dp).clickable { openPlayerApp(ctx) }, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Art(np, Modifier.size(96.dp), 8.dp, 0.sp)
                    Column {
                        Text(np?.title?.ifBlank { null } ?: if (musicWhyNot() != null) "Allow Music" else "Nothing playing", color = l.text, fontSize = 23.sp, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(np?.artist.orEmpty(), color = dim, fontSize = 19.sp, maxLines = 1)
                    }
                }
                Controls(l.text, amber, 44.dp, 46.dp, Modifier.fillMaxWidth().padding(top = 14.dp))
            }
        }

        // the status strip: doors and tailgate, codes, trip, lights (each opens its page)
        P(24, 1362, 1152, 96) {
            Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.SpaceAround, verticalAlignment = Alignment.CenterVertically) {
                @Composable fun st(icon: String, words: String, ok: Boolean?, click: () -> Unit) = Row(Modifier.clickable(onClick = click), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(icon, when (ok) { true -> good; false -> l.warn; null -> l.text }, 30.dp); Text(words, color = l.text, fontSize = 21.sp)
                }
                val doorsKnown = r.doors.isNotEmpty() || r.tailgateOpen != null
                st("door", when { !doorsKnown -> "Doors --"; r.anyDoorOpen -> "Something's open"; else -> "Doors & tailgate shut" }, if (doorsKnown) !r.anyDoorOpen else null) { go(Page.Truck) }
                st("codes", b.items[0].text, b.items[0].ok) { go(Page.Codes) }
                st("trip", "Trip %.1f mi".format(app.meter.current().miles), null) { go(Page.Trip) }
                st("light", b.items[4].text, if (r.lowBeams == true) true else null) { go(Page.Truck) }
            }
        }

        // the one-tap buttons (Stock stereo right before Maps, the owner, Dec 12)
        @Composable fun Btn(x: Int, w: Int, icon: String, name: String, click: () -> Unit) = Column(
            Modifier.at(x, 1478, w, 172).clip(RoundedCornerShape(12.dp)).background(mix(panel, l.text, 0.04f)).border(1.dp, edge, RoundedCornerShape(12.dp)).clickable(onClick = click),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
        ) { Icon(icon, amber, 48.dp); Spacer(Modifier.height(8.dp)); Text(name.uppercase(), color = l.text, fontSize = 19.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 1.sp, maxLines = 1) }
        Btn(24, 180, "radio", "Stock stereo") { openStock(ctx, stock) }
        Btn(218, 180, "map", "Maps") { openMapsApp(app, ctx) }
        Btn(412, 180, "music", "Music") { openPlayerApp(ctx) }
        Btn(606, 180, "trailer", "Trailers") { go(Page.Towing) }
        Btn(800, 180, "trip", "Trip") { go(Page.Trip) }
        Btn(994, 182, "gear", "Settings") { openAllSettings(go) }
        WhyCard(why) { why = null }
    }
}

// ================================================================= 2 · Calm

/** L2 Calm: text first on warm paper, one big speed and seven plain sentences from real readings. */
@Composable
fun CalmBoard(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) = BoardFit(1200, 1740) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val b = rememberBoard(app, go)
    val r = b.r
    val (np, _) = nowPlaying()
    val stock = rememberStock()
    val t = nowMillis()
    val serif = FontFamily.Serif
    val mut = l.muted
    val c = CalmIn(
        speedMph = r.speedMph ?: r.gpsMph, gear = r.gear, rpm = r.rpm, fuelPct = r.fuelPct, rangeMi = b.rangeMi, tankSet = tankSet(b.s.tankGal),
        turnWhat = b.turn?.what, turnDetail = b.turn?.detail, title = np?.title, artist = np?.artist,
        doorsKnown = r.doors.isNotEmpty() || r.tailgateOpen != null, open = openWords(r),
        tires = listOf(Wheel.FrontLeft, Wheel.FrontRight, Wheel.RearLeft, Wheel.RearRight).map { r.tires[it]?.psi }, batteryV = r.batteryV,
        driverT = ctl.driver, passengerT = ctl.passenger, fan = ctl.fan, air = ctl.airMode?.words, climateRead = r.climate != null,
        milesToday = b.miToday, minutesToday = todayMinutes(app), mpgToday = b.tripMpg,
        warnings = b.warnings.map { it.title }, outsideF = r.outsideF, hour = java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY),
        weekday = clock(t, "EEEE"),
    )
    Box(Modifier.fillMaxSize()) {
        Text(Calm.headline(c), color = mut, fontSize = 22.sp, modifier = Modifier.offset(70.dp, 46.dp))
        Box(Modifier.align(Alignment.TopEnd).padding(top = 30.dp, end = 60.dp).size(72.dp).clip(CircleShape).border(2.dp, l.text, CircleShape).clickable { openAllSettings(go) }, contentAlignment = Alignment.Center) { Icon("gear", l.text, 30.dp) }
        Text(n(c.speedMph), color = l.text, fontSize = 330.sp, fontFamily = serif, lineHeight = 330.sp, letterSpacing = (-12).sp, modifier = Modifier.offset(62.dp, 100.dp))
        Text("miles an hour", color = l.text, fontSize = 54.sp, fontFamily = serif, modifier = Modifier.offset(520.dp, 200.dp))
        Text(Calm.speedUnder(c), color = mut, fontSize = 22.sp, modifier = Modifier.offset(524.dp, 280.dp))
        // a warning moves up here in red (and is read out when Say warnings is on)
        Text(Calm.status(c), color = if (c.warnings.isEmpty()) l.accent else l.danger, fontSize = 28.sp, fontFamily = serif, maxLines = 2, modifier = Modifier.offset(524.dp, 340.dp).width(620.dp).clickable(enabled = c.warnings.isNotEmpty()) { go(Page.Truck) })

        @Composable fun line(top: Int, label: String, text: androidx.compose.ui.text.AnnotatedString, click: (() -> Unit)?, actions: @Composable () -> Unit) {
            Box(Modifier.offset(70.dp, top.dp).size(1060.dp, 158.dp)) {
                Box(Modifier.fillMaxWidth().height(1.dp).background(mix(l.bg, l.text, 0.15f)))
                Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(30.dp)) {
                    Text(label.uppercase(), color = mut, fontSize = 18.sp, letterSpacing = 2.5.sp, modifier = Modifier.width(120.dp))
                    Text(text, color = l.text, fontSize = 36.sp, fontFamily = serif, lineHeight = 45.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f).then(if (click != null) Modifier.clickable(onClick = click) else Modifier))
                    actions()
                }
            }
        }
        @Composable fun act(icon: String?, words: String, fill: Boolean = false, click: () -> Unit) = Row(
            Modifier.height(72.dp).clip(RoundedCornerShape(36.dp)).background(if (fill) l.accent else Color.Transparent).border(2.dp, if (fill) l.accent else l.text, RoundedCornerShape(36.dp)).clickable(onClick = click).padding(horizontal = 26.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) { if (icon != null) Icon(icon, if (fill) Color.White else l.text, 30.dp); Text(words, color = if (fill) Color.White else l.text, fontSize = 21.sp, fontWeight = FontWeight.SemiBold) }
        @Composable fun rd(icon: String?, kind: String? = null, filled: Boolean = false, repeat: Boolean = false, click: () -> Unit) = Box(
            Modifier.size(72.dp).clip(CircleShape).background(if (filled) l.text else Color.Transparent).border(2.dp, l.text, CircleShape).then(if (repeat) Modifier.repeatPress(onPress = click) else Modifier.clickable(onClick = click)),
            contentAlignment = Alignment.Center,
        ) { if (kind != null) MediaIcon(kind, if (filled) l.bg else l.text, 30.dp) else Icon(icon ?: "plus", l.text, 30.dp) }
        fun plain(s: String) = buildAnnotatedString { append(s) }
        fun mutedTail(a: String, tail: String?) = buildAnnotatedString { append(a); if (!tail.isNullOrBlank()) withStyle(SpanStyle(color = mut)) { append(tail) } }

        // 1 Fuel, with Fueling up
        val fuelWords = Calm.fuel(c)
        line(466, "Fuel", buildAnnotatedString {
            val m = Regex("about [\\d,]+ miles").find(fuelWords)
            if (m == null) append(fuelWords) else { append(fuelWords.substring(0, m.range.first)); append("about "); withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(m.value.removePrefix("about ")) }; append(fuelWords.substring(m.range.last + 1)) }
        }, { if (!c.tankSet) openSettings(go, "tank") else go(Page.Trip) }) {
            FuelUpButton(app, Modifier, lines = 1, height = 72.dp, size = 21.sp, fill = l.accent, fg = Color.White, edge = l.accent, radius = 36.dp, activeFg = l.text)
        }
        // 2 the stock stereo, right before the road (the owner, Dec 12)
        line(624, "Stereo", mutedTail("The truck's own screen, ", "for radio and its settings."), { openStock(ctx, stock) }) { act("radio", "Stock stereo") { openStock(ctx, stock) } }
        // 3 the road (the next turn)
        line(782, "Road", if (c.turnWhat.isNullOrBlank()) mutedTail("No directions running. ", "Maps is one tap away.") else mutedTail(c.turnWhat + ". ", c.turnDetail?.let { "$it." }), { openMapsApp(app, ctx) }) { act("map", "Maps") { openMapsApp(app, ctx) } }
        // 4 music
        line(940, "Music", if (np?.title.isNullOrBlank()) plain(Calm.music(c)) else mutedTail(np!!.title, np.artist.takeIf { it.isNotBlank() }?.let { " — $it" }), { openPlayerApp(ctx) }) {
            val on = np != null
            rd(null, "prev") { if (on) Music.previous() }
            rd(null, if (np?.playing == true) "pause" else "play", filled = true) { if (on) Music.playPause() else openPlayerApp(ctx) }
            rd(null, "next") { if (on) Music.next() }
        }
        // 5 the truck
        line(1098, "Truck", plain(Calm.truck(c)), { go(Page.Truck) }) {}
        // 6 the cabin, with − / + for his temperature
        line(1256, "Cabin", plain(Calm.cabin(c)), { ctl.openClimate() }) {
            rd("minus", repeat = true) { ctl.press(ClimateKey.DriverDown) }
            rd("plus", repeat = true) { ctl.press(ClimateKey.DriverUp) }
        }
        // 7 today
        val today = Calm.today(c)
        line(1414, "Today", if (today.contains(", ")) mutedTail(today.substringBeforeLast(", ") + ", ", today.substringAfterLast(", ")) else plain(today), { go(Page.Trip) }) { act(null, "Trip") { go(Page.Trip) } }
        Box(Modifier.offset(70.dp, 1572.dp).size(1060.dp, 1.dp).background(mix(l.bg, l.text, 0.15f)))
        Text(
            buildAnnotatedString {
                append("Only what matters, in words. A warning moves to the top in red and is read out if ")
                withStyle(SpanStyle(textDecoration = androidx.compose.ui.text.style.TextDecoration.Underline)) { append("Say warnings") }
                append(if (b.s.speakWarnings) " is on." else " is on (it's off now).")
            },
            color = mut, fontSize = 20.sp, modifier = Modifier.offset(70.dp, 1600.dp).clickable { openSettings(go, "warnings") },
        )
    }
}

// ================================================================= 3 · Co-pilot

/** L3 Co-pilot: the cab split in two, the driver's half and the passenger's half. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CoPilotBoard(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) = BoardFit(1200, 1770) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val b = rememberBoard(app, go)
    val r = b.r
    val (np, pos) = nowPlaying()
    val why = musicWhyNot()
    val stock = rememberStock()
    val blue = l.fx?.glow ?: l.accent
    val violet = l.fx?.rpmA ?: l.accent
    val orange = l.accent
    val mut = l.muted
    val card = Color.White.copy(alpha = if (l.light) 0.5f else 0.06f)
    val cardEdge = l.text.copy(alpha = 0.09f)
    @Composable fun C(x: Int, y: Int, w: Int, h: Int, bg: Color = card, body: @Composable BoxScope.() -> Unit) =
        Box(Modifier.at(x, y, w, h).clip(RoundedCornerShape(22.dp)).background(bg).border(1.dp, cardEdge, RoundedCornerShape(22.dp)), content = body)
    @Composable fun K(t: String, color: Color = mut, m: Modifier = Modifier) = Text(t.uppercase(), color = color, fontSize = 16.sp, letterSpacing = 2.sp, modifier = m)
    @Composable fun Mb(icon: String, on: Boolean, words: String? = null, click: () -> Unit) = Row(
        Modifier.height(78.dp).then(if (words == null) Modifier.width(78.dp) else Modifier).clip(RoundedCornerShape(18.dp)).background(if (on) orange else Color.Transparent)
            .border(1.dp, if (on) orange else l.text.copy(alpha = 0.1f), RoundedCornerShape(18.dp)).clickable(onClick = click).padding(horizontal = if (words != null) 16.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
    ) { Icon(icon, if (on) Color.White else mut, 38.dp); if (words != null) Text(words, color = l.text, fontSize = 19.sp) }
    @Composable fun Rb(icon: String, size: Int = 84, bg: Color = l.text.copy(alpha = 0.1f), repeat: Boolean = false, click: () -> Unit) = Box(
        Modifier.size(size.dp).clip(CircleShape).background(bg).then(if (repeat) Modifier.repeatPress(onPress = click) else Modifier.clickable(onClick = click)), contentAlignment = Alignment.Center,
    ) { Icon(icon, l.text, 38.dp) }
    Box(Modifier.fillMaxSize()) {
        // the two halves of the cab
        Box(Modifier.at(0, 0, 600, 1770).background(Brush.verticalGradient(listOf(l.fx?.bgTop ?: l.bg, l.fx?.bgBot ?: l.bg))))
        Box(Modifier.at(600, 0, 600, 1770).background(Brush.verticalGradient(listOf(mix(l.fx?.bgTop ?: l.bg, Color(0xFF6A2A7A), 0.28f), mix(l.fx?.bgBot ?: l.bg, Color(0xFF4A1A55), 0.22f)))))
        Text("● DRIVER", color = blue, fontSize = 19.sp, fontWeight = FontWeight.Bold, letterSpacing = 3.sp, modifier = Modifier.offset(36.dp, 28.dp))
        Text("● PASSENGER", color = violet, fontSize = 19.sp, fontWeight = FontWeight.Bold, letterSpacing = 3.sp, modifier = Modifier.offset(640.dp, 28.dp))
        Box(Modifier.at(540, 16, 120, 60).clip(RoundedCornerShape(30.dp)).background(mix(l.bg, l.text, 0.12f)).clickable { openAllSettings(go) }, contentAlignment = Alignment.Center) { Icon("gear", l.text, 30.dp) }

        // ---- the driver's half
        C(24, 84, 552, 400) {
            val sp = r.speedMph ?: r.gpsMph
            Canvas(Modifier.at(76, 20, 400, 360)) {
                val k = size.width / 400f
                val tl = Offset((200f - 170f) * k, (190f - 170f) * k); val sz = Size(340f * k, 340f * k)
                drawArc(l.text.copy(alpha = 0.1f), 135f, 270f, false, tl, sz, style = Stroke(22f * k, cap = StrokeCap.Round))
                sp?.let { drawArc(blue, 135f, 270f * (it / 120.0).toFloat().coerceIn(0f, 1f), false, tl, sz, style = Stroke(22f * k, cap = StrokeCap.Round)) }
            }
            Text(n(sp), color = l.text, fontSize = 150.sp, fontWeight = FontWeight.Bold, lineHeight = 150.sp, textAlign = TextAlign.Center, modifier = Modifier.offset(y = 110.dp).fillMaxWidth())
            Text(listOfNotNull("mph", r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · "), color = mut, fontSize = 24.sp, textAlign = TextAlign.Center, modifier = Modifier.offset(y = 270.dp).fillMaxWidth())
        }
        // the map, Stock stereo right before it
        DarkMap { MapsCard(app, Modifier.at(24, 504, 552, 230).clip(RoundedCornerShape(22.dp)), buttons = false, stockWidth = 130.dp) {
            b.turn?.let { t ->
                Row(Modifier.padding(start = 18.dp, top = 18.dp).clip(RoundedCornerShape(16.dp)).background(l.bg.copy(alpha = 0.92f)).padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    TurnArrow(t.left(), blue, 40.dp)
                    Column(Modifier.width(240.dp)) {
                        Text(t.what, color = l.text, fontSize = 26.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(t.detail, color = mut, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
            Row(Modifier.align(Alignment.BottomEnd).padding(16.dp).clip(RoundedCornerShape(14.dp)).background(l.bg.copy(alpha = 0.92f)).clickable { openMapsApp(app, ctx) }.padding(horizontal = 14.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Icon("map", l.text, 30.dp); Text(MAPS_CHOICES.firstOrNull { it.first == b.s.mapsApp }?.second ?: "Maps", color = l.text, fontSize = 18.sp)
            }
        } }
        C(24, 754, 552, 200) {
            Column(Modifier.padding(horizontal = 24.dp, vertical = 20.dp)) {
                K("Fuel")
                Text(r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", color = l.text, fontSize = 72.sp, fontWeight = FontWeight.Bold, lineHeight = 80.sp)
                Text(b.rangeMi?.let { "%,d mi left".format(it) } ?: if (!tankSet(b.s.tankGal)) "Set the tank size" else "-- mi left", color = mut, fontSize = 24.sp, modifier = Modifier.clickable { if (!tankSet(b.s.tankGal)) openSettings(go, "tank") else go(Page.Trip) })
                Spacer(Modifier.height(10.dp))
                Box(Modifier.width(250.dp)) { FillBar(dev.hearthos.truck.data.share(r.fuelPct, 100.0), 10.dp, color = androidx.compose.ui.graphics.SolidColor(blue)) }
            }
            FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 34.dp, end = 20.dp).width(220.dp), lines = 2, height = 132.dp, size = 23.sp, fill = orange, fg = Color.White, edge = orange, radius = 18.dp)
        }
        C(24, 974, 552, 330) {
            K("Your truck · tires psi", m = Modifier.offset(24.dp, 20.dp))
            Box(Modifier.at(186, 56, 160, 260).clickable { go(Page.Truck) }) { TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.fillMaxSize(), line = mut, labels = false) }
            @Composable fun pv(x: Int, y: Int, w: Wheel) = Text(psi(r, w), color = if (low(b, w)) l.warn else l.text, fontSize = 26.sp, fontWeight = FontWeight.Bold, modifier = Modifier.offset(x.dp, y.dp))
            pv(60, 90, Wheel.FrontLeft); pv(440, 90, Wheel.FrontRight); pv(60, 250, Wheel.RearLeft); pv(440, 250, Wheel.RearRight)
            Column(Modifier.offset(40.dp, 150.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) { Icon("door", mut, 22.dp); Text(" Doors", color = mut, fontSize = 17.sp) }
                Text(b.items[1].text.removePrefix("Doors ").let { if (it == "--") "not read" else it.lowercase() }, color = if (r.anyDoorOpen) l.warn else mut, fontSize = 17.sp)
            }
            Column(Modifier.offset(400.dp, 150.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) { Icon("batt", mut, 22.dp); Text(" " + (r.batteryV?.let { "%.1f V".format(it) } ?: "-- V"), color = mut, fontSize = 17.sp) }
                Text(b.items[0].text, color = if (b.items[0].ok == false) l.warn else mut, fontSize = 17.sp, modifier = Modifier.clickable { go(Page.Codes) })
            }
        }
        C(24, 1324, 552, 110) {
            Row(Modifier.fillMaxSize().padding(horizontal = 24.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    K("Trip")
                    Row(verticalAlignment = Alignment.Bottom) {
                        Text("%.1f mi".format(app.meter.current().miles), color = l.text, fontSize = 30.sp, fontWeight = FontWeight.Bold)
                        Text(" · " + (b.tripMpg?.let { "%.1f mpg".format(it) } ?: "-- mpg"), color = mut, fontSize = 20.sp)
                    }
                }
                Mb("trip", false) { go(Page.Trip) }
            }
        }
        C(24, 1454, 552, 290) {
            Column(Modifier.padding(horizontal = 22.dp, vertical = 18.dp)) {
                K("Your side")
                Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    Rb("minus", repeat = true) { ctl.press(ClimateKey.DriverDown) }
                    Text(ctl.driver, color = l.text, fontSize = 76.sp, fontWeight = FontWeight.Bold, modifier = Modifier.clickable(onClick = ctl.openClimate))
                    Rb("plus", repeat = true) { ctl.press(ClimateKey.DriverUp) }
                    Row(verticalAlignment = Alignment.CenterVertically) { Icon("fan", mut, 30.dp); Text(" ${ctl.fan}", color = mut, fontSize = 22.sp) }
                }
                Row(Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    AirMode.entries.forEach { a -> Mb(a.icon, ctl.airMode == a) { ctl.air(a) } }
                    Mb("rdefrost", ctl.lit(ClimateKey.RearDefrost)) { ctl.press(ClimateKey.RearDefrost) }
                }
            }
        }

        // ---- the passenger's half
        Box(Modifier.at(640, 84, 520, 520).clickable { openPlayerApp(ctx) }) { Art(np, Modifier.fillMaxSize(), 26.dp, 48.sp) }
        Column(Modifier.offset(640.dp, 630.dp).width(520.dp)) {
            Text(np?.title?.ifBlank { null } ?: if (why != null) "Allow Music" else "Nothing playing", color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis,
                modifier = if (why != null) Modifier.clickable { openNotificationAccess(ctx) } else Modifier)
            Text(if (why != null) "Tap to allow notification access" else listOfNotNull(np?.artist?.ifBlank { null }, np?.app).joinToString(" · ").ifEmpty { "Start a song in any player" }, color = mix(violet, l.text, 0.4f), fontSize = 24.sp, maxLines = 1)
            val share = if (np != null && np.durationMs > 0) (pos.toFloat() / np.durationMs).coerceIn(0f, 1f) else 0f
            Box(Modifier.padding(top = 22.dp).fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)).background(l.text.copy(alpha = 0.12f))) { Box(Modifier.fillMaxWidth(share).fillMaxHeight().background(violet)) }
            Row(Modifier.fillMaxWidth().padding(top = 6.dp)) {
                Text(if (np != null) mmss(pos) else "--:--", color = mut, fontSize = 17.sp, modifier = Modifier.weight(1f))
                Text(if (np != null && np.durationMs > 0) mmss(np.durationMs) else "--:--", color = mut, fontSize = 17.sp)
            }
            Controls(l.text, mix(l.bg, Color.Black, 0.2f), 40.dp, 40.dp, Modifier.fillMaxWidth().padding(top = 10.dp), round = l.text.copy(alpha = 0.1f), bigRound = violet)
        }
        C(624, 940, 552, 240) {
            Column(Modifier.padding(horizontal = 22.dp, vertical = 18.dp)) {
                K("Up next", mix(violet, mut, 0.5f))
                val q = np?.queue.orEmpty()
                if (q.isEmpty()) Text(if (np == null) "Nothing playing yet." else "${np.app} doesn't share what's next.", color = mut, fontSize = 23.sp, modifier = Modifier.padding(top = 14.dp))
                else Column(Modifier.padding(top = 6.dp)) {
                    q.forEach { (title, artist) ->
                        Text(buildAnnotatedString { append(title); if (artist.isNotBlank()) withStyle(SpanStyle(color = mix(violet, mut, 0.5f))) { append(" · $artist") } }, color = l.text, fontSize = 23.sp, lineHeight = 48.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
        // find on the way: sends a search to Google Maps on the driver's screen
        C(624, 1200, 552, 234) {
            var typing by remember { mutableStateOf<String?>(null) }
            Column(Modifier.padding(horizontal = 22.dp, vertical = 18.dp)) {
                K("Find on the way · sends to the driver's Maps", mix(violet, mut, 0.5f))
                val tt = typing
                if (tt == null) FlowRow(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    @Composable fun chip(icon: String?, words: String, click: () -> Unit) = Row(
                        Modifier.height(64.dp).clip(RoundedCornerShape(32.dp)).background(l.text.copy(alpha = 0.08f)).clickable(onClick = click).padding(horizontal = 22.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) { if (icon != null) Icon(icon, l.text, 30.dp); Text(words, color = l.text, fontSize = 21.sp) }
                    FIND_ON_THE_WAY.forEachIndexed { i, (name, query) -> chip(if (i == 0) "pump" else null, name) { findInMaps(ctx, query) } }
                    chip("search", "Search") { typing = "" }
                } else Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(tt, { typing = it }, singleLine = true, textStyle = TextStyle(fontSize = 22.sp, color = l.text), placeholder = { Text("A place or a kind of place", fontSize = 18.sp) }, modifier = Modifier.weight(1f))
                    Text("Go", color = l.accent, fontSize = 22.sp, modifier = Modifier.clip(RoundedCornerShape(20.dp)).border(1.dp, l.accent, RoundedCornerShape(20.dp)).clickable(enabled = tt.isNotBlank()) { findInMaps(ctx, tt); typing = null }.padding(horizontal = 18.dp, vertical = 10.dp))
                    Text("✕", color = mut, fontSize = 26.sp, modifier = Modifier.clickable { typing = null }.padding(8.dp))
                }
            }
        }
        C(624, 1454, 552, 290) {
            Column(Modifier.padding(horizontal = 22.dp, vertical = 18.dp)) {
                K("Passenger side", mix(violet, mut, 0.5f))
                Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    Rb("minus", repeat = true) { ctl.press(ClimateKey.PassengerDown) }
                    Text(ctl.passenger, color = l.text, fontSize = 76.sp, fontWeight = FontWeight.Bold, modifier = Modifier.clickable(onClick = ctl.openClimate))
                    Rb("plus", repeat = true) { ctl.press(ClimateKey.PassengerUp) }
                }
                Row(Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Mb("sync", ctl.sync, "Sync", ctl.toggleSync)
                    Mb("snow", ctl.lit(ClimateKey.Ac)) { ctl.press(ClimateKey.Ac) }
                    Mb("recirc", ctl.lit(ClimateKey.Recirculate)) { ctl.press(ClimateKey.Recirculate) }
                    Mb("radio", false, "Stock stereo") { openStock(ctx, stock) }
                }
            }
        }
    }
}

// ================================================================= 4 · Tiles

private val TILE_NAMES = mapOf(
    "speed" to "Speed", "fuel" to "Fuel", "maps" to "Maps", "music" to "Now playing", "climate" to "Climate", "tires" to "Tires psi", "doors" to "Doors",
    "battery" to "Battery", "engine" to "Engine", "outside" to "Outside", "oil" to "Oil life", "clock" to "Clock", "trip" to "Trip", "stock" to "Stock stereo",
    "codes" to "Codes", "settings" to "Settings", "truck" to "Your truck", "towing" to "Towing", "pc" to "Play a PC", "laptop" to "Laptop & Xbox",
    "claude" to "Talk to Claude", "quick" to "Quick settings", "look" to "Look", "apps" to "Apps", "theater" to "Theater",
)

/** L4 Tiles: rounded widgets and app icons on pages you swipe; hold one to move it, resize it, take it off or add one. */
@Composable
fun TilesBoard(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) = BoardFit(1200, 1750) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val saved = remember(s.tiles) { parseTiles(s.tiles) }
    var editing by remember { mutableStateOf<List<List<TileSpot>>?>(null) }
    var adding by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf<String?>(null) }
    val pages = editing ?: saved
    val pager = androidx.compose.foundation.pager.rememberPagerState { pages.size }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val r = rememberBoard(app, go).r
    val t = nowMillis()
    val white = Color.White
    Box(Modifier.fillMaxSize()) {
        Text(if (editing != null) "Editing your tiles" else clock(t, "EEE, MMM d"), color = white, fontSize = 22.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.offset(44.dp, 24.dp))
        val openData = LocalOpenData.current
        Row(Modifier.align(Alignment.TopEnd).padding(top = 20.dp, end = 44.dp), horizontalArrangement = Arrangement.spacedBy(18.dp), verticalAlignment = Alignment.CenterVertically) {
            if (editing != null) {
                @Composable fun eb(words: String, prime: Boolean, click: () -> Unit) = Text(words, color = if (prime) l.text else white, fontSize = 22.sp, fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.clip(RoundedCornerShape(24.dp)).background(if (prime) white else white.copy(alpha = 0.25f)).clickable(onClick = click).padding(horizontal = 22.dp, vertical = 8.dp))
                eb("＋ Add a tile", false) { adding = true }
                eb("Reset", false) { editing = parseTiles("") }
                eb("Done", true) {
                    val e = editing!!
                    failed = if (app.settings.change { copy(tiles = encodeTiles(e)) }) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your tiles from before are kept."
                    if (failed == null) editing = null
                }
            } else {
                val src = sourceWords(r)
                Text("● " + (src ?: "No truck data yet"), color = white, fontSize = 20.sp, modifier = Modifier.clickable { openData?.invoke() })
                Text(r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F", color = white, fontSize = 20.sp)
            }
        }
        failed?.let { Text(it, color = l.warn, fontSize = 20.sp, modifier = Modifier.offset(44.dp, 56.dp)) }
        androidx.compose.foundation.pager.HorizontalPager(pager, Modifier.at(0, 80, 1200, 1480)) { p ->
            val rows = tileRows(pages[p])
            Column(Modifier.fillMaxSize().padding(horizontal = 41.dp), verticalArrangement = Arrangement.spacedBy(26.dp)) {
                var index = 0
                rows.forEach { row ->
                    val icons = row.first().size == "i"
                    val h = if (icons) 240 else if (row.any { it.size == "l" }) 546 else 260
                    Row(Modifier.height(h.dp).padding(top = if (icons) 38.dp else 0.dp), horizontalArrangement = Arrangement.spacedBy(26.dp)) {
                        row.forEach { spot ->
                            val i = index++
                            val w = if (icons) 260 else spot.units * 260 + (spot.units - 1) * 26
                            val th = if (icons) 200 else if (spot.size == "l") 546 else 260
                            Box(Modifier.size(w.dp, th.dp).pointerInput(editing == null) { detectTapGestures(onLongPress = { if (editing == null) editing = pages }) }) {
                                Tile(app, go, ctl, spot, Modifier.fillMaxSize(), editing != null)
                                if (editing != null) TileEditBar(spot, i, pages[p].size, { editing = TileEdit.move(pages, p, i, it) }, { editing = TileEdit.resize(pages, p, i) }, { editing = TileEdit.remove(pages, p, i) })
                            }
                        }
                    }
                }
            }
        }
        // the page dots and the hint
        Row(Modifier.align(Alignment.TopCenter).padding(top = 1580.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            repeat(pages.size) { i -> Box(Modifier.size(14.dp).clip(CircleShape).background(white.copy(alpha = if (pager.currentPage == i) 1f else 0.45f)).clickable { scope.launchPage2(pager, i) }) }
        }
        Text(if (editing != null) "− takes a tile off · ‹ › moves it · the size chip resizes it · Done saves" else "Hold any tile to move it, resize it or add one · swipe for page ${if (pages.size > 1) (pager.currentPage + 2).coerceAtMost(pages.size) else 1}",
            color = white.copy(alpha = 0.85f), fontSize = 19.sp, textAlign = TextAlign.Center, modifier = Modifier.offset(y = 1620.dp).fillMaxWidth())
        if (adding) {
            val e = editing ?: pages
            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.45f)).pointerInput(Unit) { detectTapGestures { adding = false } }, contentAlignment = Alignment.Center) {
                Column(Modifier.width(900.dp).clip(RoundedCornerShape(40.dp)).background(Color.White.copy(alpha = 0.95f)).padding(36.dp)) {
                    Text("Add a tile to page ${pager.currentPage + 1}", color = Color(0xFF1D1D2B), fontSize = 30.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(20.dp))
                    val missing = TileEdit.missing(e)
                    if (missing.isEmpty()) Text("Every tile is already on a page.", color = Color(0xFF6B6B80), fontSize = 22.sp)
                    missing.chunked(3).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.padding(bottom = 14.dp)) {
                            row.forEach { id ->
                                Text(TILE_NAMES[id] ?: id, color = Color(0xFF1D1D2B), fontSize = 22.sp, modifier = Modifier.width(270.dp).clip(RoundedCornerShape(24.dp)).background(Color(0xFFE9E8F5)).clickable { editing = TileEdit.add(e, pager.currentPage, id); adding = false }.padding(horizontal = 20.dp, vertical = 16.dp))
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun kotlinx.coroutines.CoroutineScope.launchPage2(p: androidx.compose.foundation.pager.PagerState, i: Int) { launch { p.animateScrollToPage(i) } }

/** The edit chips on a tile: − (take it off), ‹ › (move it), and its size when it comes in more than one. */
@Composable
private fun BoxScope.TileEditBar(spot: TileSpot, i: Int, count: Int, move: (Int) -> Unit, resize: () -> Unit, remove: () -> Unit) {
    @Composable fun chip(words: String, enabled: Boolean = true, click: () -> Unit) = Text(words, color = Color.White, fontSize = 22.sp, fontWeight = FontWeight.Bold,
        modifier = Modifier.clip(RoundedCornerShape(18.dp)).background(Color(0xE61D1D2B).copy(alpha = if (enabled) 0.9f else 0.4f)).clickable(enabled = enabled, onClick = click).padding(horizontal = 14.dp, vertical = 6.dp))
    Box(Modifier.matchParentSize().clip(RoundedCornerShape(40.dp)).border(3.dp, Color.White, RoundedCornerShape(40.dp)))
    Row(Modifier.align(Alignment.TopStart).padding(10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) { chip("−", click = remove) }
    Row(Modifier.align(Alignment.BottomCenter).padding(10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        chip("‹", i > 0) { move(-1) }
        if ((TILE_SIZES[spot.id]?.size ?: 1) > 1) chip(when (spot.size) { "s" -> "Small"; "m" -> "Wide"; "l" -> "Big"; else -> spot.size }, click = resize)
        chip("›", i < count - 1) { move(1) }
    }
}

/** One tile: a widget (white or dark glass) or an app icon with its name under it. */
@Composable
private fun Tile(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl, spot: TileSpot, m: Modifier, editing: Boolean) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val b = rememberBoard(app, go)
    val r = b.r
    val stock = rememberStock()
    // Hearth's looks: every tile is one of the look's cards in its own words (white on see-through gray couldn't be read
    // over Arcade's black); the layout's own colors keep its light and dark tiles
    val ink = if (l.hearth) l.text else Color(0xFF1D1D2B)
    val sub = if (l.hearth) l.soft else Color(0xFF6B6B80)
    val green = l.good
    val light = if (l.hearth) l.fx?.glass ?: l.panel else Color.White.copy(alpha = 0.62f)
    val dark = if (l.hearth) light else Color(0xD11D1D2B)
    val round = if (l.cut) l.shape(26.dp) else RoundedCornerShape(52.dp)
    @Composable fun W(bg: Color, click: (() -> Unit)?, pad: Dp = 30.dp, body: @Composable BoxScope.() -> Unit) =
        Box(m.clip(round).background(bg).then(if (l.hearth) Modifier.rim(l, round) else Modifier).then(if (click != null && !editing) Modifier.clickable(onClick = click) else Modifier).padding(pad), content = body)
    @Composable fun K(icon: String, t: String, c: Color = sub) = Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) { Icon(icon, c, 22.dp); Text(t, color = c, fontSize = 19.sp, fontWeight = FontWeight.SemiBold) }
    @Composable fun App(icon: String, colors: List<Color>, label: String, click: () -> Unit) = Box(m) {
        Box(Modifier.size(200.dp).align(Alignment.TopCenter).clip(round).background(if (l.hearth) androidx.compose.ui.graphics.SolidColor(light) else Brush.linearGradient(colors)).then(if (l.hearth) Modifier.rim(l, round) else Modifier).then(if (!editing) Modifier.clickable(onClick = click) else Modifier), contentAlignment = Alignment.Center) { Icon(icon, if (l.hearth) l.lit2 else Color.White, 90.dp) }
        Text(label, color = Color.White, fontSize = 19.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.Center, maxLines = 1, modifier = Modifier.align(Alignment.BottomCenter).offset(y = 40.dp).fillMaxWidth())
    }
    when (spot.id) {
        "speed" -> W(light, { go(Page.Truck) }, 34.dp) {
            Column {
                K("truck", "Speed")
                Row(verticalAlignment = Alignment.Bottom) { Text(n(r.speedMph ?: r.gpsMph), color = ink, fontSize = if (spot.size == "s") 90.sp else if (l.hearth) 104.sp else 124.sp, fontWeight = FontWeight.SemiBold, lineHeight = 118.sp); Text(" mph", color = sub, fontSize = 36.sp, modifier = Modifier.padding(bottom = 22.dp)) }
                Text(listOfNotNull(r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · ").ifEmpty { "Not read yet" }, color = sub, fontSize = 19.sp)
            }
        }
        "fuel" -> W(dark, null, 34.dp) {
            K("pump", "Fuel", Color(0xFFB8B8CC))
            Canvas(Modifier.offset((-6).dp, 48.dp).size(150.dp)) {
                drawCircle(Color.White.copy(alpha = 0.15f), 60f / 150f * size.width, style = Stroke(16f / 150f * size.width))
                r.fuelPct?.let { drawArc(green, -90f, 360f * (it / 100.0).toFloat().coerceIn(0f, 1f), false, Offset(15f / 150f * size.width, 15f / 150f * size.width), Size(120f / 150f * size.width, 120f / 150f * size.width), style = Stroke(16f / 150f * size.width, cap = StrokeCap.Round)) }
            }
            Text(r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", color = Color.White, fontSize = 38.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center, modifier = Modifier.offset((-6).dp, 100.dp).width(150.dp))
            Text(b.rangeMi?.let { "%,d mi left".format(it) } ?: if (!tankSet(b.s.tankGal)) "Set the tank size" else "-- mi left", color = Color.White, fontSize = 24.sp, modifier = Modifier.offset(166.dp, 66.dp).clickable(enabled = !editing) { if (!tankSet(b.s.tankGal)) openSettings(go, "tank") else go(Page.Trip) })
            FuelUpButton(app, Modifier.offset(166.dp, 116.dp).width(310.dp), lines = 2, height = 84.dp, size = 22.sp, fill = if (l.hearth) l.accent else green, fg = if (l.hearth) l.ink else Color.White, edge = if (l.hearth) l.accent else green, radius = if (l.cut) 14.dp else 42.dp)
        }
        "maps" -> Box(m.clip(round)) {
            // the map (Stock stereo right before it), the next turn over it
            DarkMap { MapsCard(app, Modifier.fillMaxSize(), buttons = false, stockWidth = 140.dp) {
                Row(Modifier.padding(22.dp).fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(Color.White.copy(alpha = 0.92f)).clickable(enabled = !editing) { openMapsApp(app, ctx) }.padding(horizontal = 18.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    TurnArrow(b.turn?.left() == true, l.accent, 40.dp)
                    Column {
                        Text(b.turn?.let { tt -> tt.parts().let { (d, road) -> listOf(road.removePrefix("Turn ").removePrefix("turn "), d).filter { it.isNotBlank() }.joinToString(" in ") } } ?: "No directions running", color = Color(0xFF1D1D2B), fontSize = 23.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                        Text((MAPS_CHOICES.firstOrNull { it.first == b.s.mapsApp }?.second ?: "Maps") + " · tap for full screen", color = Color(0xFF6B6B80), fontSize = 16.sp, maxLines = 1)
                    }
                }
            } }
        }
        "music" -> W(dark, { openPlayerApp(ctx) }, 34.dp) {
            val (np, _) = nowPlaying()
            val why = musicWhyNot()
            K("music", "Now playing", Color(0xFFB8B8CC))
            if (spot.size == "l") {
                Art(np, Modifier.offset(y = 50.dp).size(250.dp), 30.dp, 0.sp)
                Column(Modifier.offset(276.dp, 66.dp).width(200.dp)) {
                    Text(np?.app ?: "", color = Color(0xFFB8B8CC), fontSize = 17.sp)
                    Spacer(Modifier.height(26.dp))
                    np?.queue?.firstOrNull()?.let { (tt, aa) ->
                        Text("Up next", color = Color(0xFFB8B8CC), fontSize = 17.sp); Text(tt, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold, maxLines = 1); Text(aa, color = Color(0xFFB8B8CC), fontSize = 17.sp, maxLines = 1)
                    }
                }
            }
            Column(Modifier.align(Alignment.BottomStart)) {
                Text(np?.title?.ifBlank { null } ?: if (why != null) "Allow Music" else "Nothing playing", color = Color.White, fontSize = 30.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    modifier = if (why != null && !editing) Modifier.clickable { openNotificationAccess(ctx) } else Modifier)
                Text(np?.artist ?: "", color = Color(0xFFB8B8CC), fontSize = 21.sp, maxLines = 1)
                Controls(Color.White, Color.White, 40.dp, 30.dp, Modifier.padding(top = 10.dp))
            }
        }
        "climate" -> W(light, { ctl.openClimate() }, 26.dp) {
            Column {
                K("fan", "Climate")
                Text("${ctl.driver}|${ctl.passenger}", color = ink, fontSize = 52.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 8.dp))
                Text(if (r.climate == null) "Not read yet" else "Fan ${ctl.fan}" + (ctl.airMode?.let { " · ${it.words.lowercase()}" } ?: ""), color = sub, fontSize = 17.sp)
            }
        }
        "tires" -> W(light, { go(Page.Truck) }, 26.dp) {
            K("tire", "Tires psi")
            Box(Modifier.offset(82.dp, 46.dp).size(46.dp, 110.dp)) { TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.fillMaxSize(), line = sub, labels = false) }
            @Composable fun pv(x: Int, y: Int, w: Wheel) = Text(psi(r, w), color = if (low(b, w)) l.warn else ink, fontSize = 28.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.offset(x.dp, y.dp))
            pv(14, 60, Wheel.FrontLeft); pv(154, 60, Wheel.FrontRight); pv(14, 126, Wheel.RearLeft); pv(154, 126, Wheel.RearRight)
            val anyLow = Wheel.entries.any { low(b, it) }
            Text(when { r.tires.isEmpty() -> "Not read yet"; anyLow -> "One is low"; else -> "All good" }, color = if (anyLow) l.warn else if (r.tires.isEmpty()) sub else green, fontSize = 17.sp, modifier = Modifier.align(Alignment.BottomStart))
        }
        "doors" -> W(light, { go(Page.Truck) }, 26.dp) {
            Column {
                K("door", "Doors")
                val known = r.doors.isNotEmpty() || r.tailgateOpen != null
                Text(when { !known -> "--"; r.anyDoorOpen -> "Open"; else -> "All shut" }, color = if (r.anyDoorOpen) l.warn else ink, fontSize = 44.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 18.dp))
                Text(if (!known) "Not read yet" else if (r.anyDoorOpen) openWords(r).joinToString(", ") else "Tailgate " + when (r.tailgateOpen) { true -> "open"; false -> "shut"; null -> "--" }, color = sub, fontSize = 17.sp, maxLines = 2)
            }
        }
        "battery" -> W(light, { go(Page.Truck) }, 26.dp) {
            Column {
                K("batt", "Battery")
                Row(verticalAlignment = Alignment.Bottom, modifier = Modifier.padding(top = 10.dp)) { Text(r.batteryV?.let { "%.1f".format(it) } ?: "--", color = ink, fontSize = 64.sp, fontWeight = FontWeight.SemiBold); Text(" V", color = ink, fontSize = 28.sp, modifier = Modifier.padding(bottom = 12.dp)) }
                val v = r.batteryV
                Text(when { v == null -> "Not read yet"; v >= 13.2 -> "Charging"; v >= 12.2 -> "OK"; else -> "Low" }, color = when { v == null -> sub; v >= 12.2 -> green; else -> l.warn }, fontSize = 17.sp)
            }
        }
        "engine" -> W(light, { go(Page.Truck) }, 26.dp) {
            Column {
                K("engine", "Engine")
                Row(Modifier.padding(top = 18.dp), horizontalArrangement = Arrangement.spacedBy(34.dp)) {
                    listOf("Coolant" to deg0(r.coolantF), "Trans" to (r.transF?.let { "${it.roundToInt()} °F" } ?: "--"), "Oil" to (r.oilPsi?.let { "${it.roundToInt()} psi" } ?: "--")).forEach { (k, v) ->
                        Column { Text(v, color = ink, fontSize = 34.sp, fontWeight = FontWeight.SemiBold); Text(k, color = sub, fontSize = 17.sp) }
                    }
                }
                if (r.transF == null || r.oilPsi == null) Text("Trans and oil need the OBD adapter", color = sub, fontSize = 16.sp, modifier = Modifier.padding(top = 8.dp).clickable(enabled = !editing) { openSettings(go, "truck-data") })
            }
        }
        "outside" -> W(light, null, 26.dp) { Column { K("therm", "Outside"); Text(r.outsideF?.let { "${it.roundToInt()}°" } ?: "--", color = ink, fontSize = 64.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 10.dp)) } }
        "oil" -> W(light, { go(Page.Upkeep) }, 26.dp) { Column { K("oil", "Oil life"); Text(r.oilLifePct?.let { "${it.roundToInt()}%" } ?: "--", color = ink, fontSize = 64.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 10.dp)) } }
        "clock" -> W(light, null, 26.dp) { val tt = nowMillis(); Column { K("gear", clock(tt, "EEEE")); Text(clock(tt), color = ink, fontSize = 64.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 10.dp)); Text(clock(tt, "MMMM d"), color = sub, fontSize = 17.sp) } }
        "trip" -> App("trip", listOf(Color(0xFFFFCC00), Color(0xFFFF9500)), "Trip · %.1f mi".format(app.meter.current().miles)) { go(Page.Trip) }
        "stock" -> App("radio", listOf(Color(0xFF8E8E93), Color(0xFF3A3A3C)), "Stock stereo") { openStock(ctx, stock) }
        "codes" -> App("codes", listOf(Color(0xFFFF6961), Color(0xFFFF2D55)), "Codes · " + when { b.codes == null -> "--"; b.codes.isEmpty() -> "none"; else -> "${b.codes.size}" }) { go(Page.Codes) }
        "settings" -> App("gear", listOf(Color(0xFFAEAEB2), Color(0xFF636366)), "Settings") { openAllSettings(go) }
        "truck" -> App("truck", listOf(Color(0xFF64D2FF), Color(0xFF0A84FF)), "Your truck") { go(Page.Truck) }
        "towing" -> App("trailer", listOf(Color(0xFFFFB000), Color(0xFFFF6A00)), "Towing") { go(Page.Towing) }
        "pc" -> App("stream", listOf(Color(0xFF30D158), Color(0xFF248A3D)), b.tiles[0].sub) { b.tiles[0].go() }
        "laptop" -> App("laptop", listOf(Color(0xFF5E5CE6), Color(0xFF3634A3)), "Laptop & Xbox") { go(Page.Laptop) }
        "claude" -> App("claude", listOf(Color(0xFFFF9F6B), Color(0xFFD9653B)), "Talk to Claude") { go(Page.Claude) }
        "quick" -> App("gear", listOf(Color(0xFF8E8CF2), Color(0xFF5E5CE6)), "Quick settings") { go(Page.Quick) }
        "look" -> App("light", listOf(Color(0xFFD78BD8), Color(0xFF8F8CF2)), "Look") { openSettings(go, "style") }
        "theater" -> App("theater", listOf(Color(0xFFFF5D7A), Color(0xFF7A5CFF)), "Theater") { go(Page.Theater) }
        else -> App("apps", listOf(Color(0xFF7EC8F8), Color(0xFF0A84FF)), "Apps") { go(Page.Apps) }
    }
}

// ================================================================= 5 · Glass

/** L5 Glass: Hearth's glass look over a soft wallpaper, the 3D truck as the hero. */
@Composable
fun GlassBoard(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) = BoardFit(1200, 1750) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val b = rememberBoard(app, go)
    val r = b.r
    val t = nowMillis()
    val stock = rememberStock()
    val (np, _) = nowPlaying()
    val fg = l.text
    val glass = if (l.light) Color.White.copy(alpha = 0.55f) else Color.White.copy(alpha = 0.12f)
    val edge = Color.White.copy(alpha = 0.28f)
    val acc = l.accent
    @Composable fun G(x: Int, y: Int, w: Int, h: Int, pad: Dp = 0.dp, body: @Composable BoxScope.() -> Unit) =
        Box(Modifier.at(x, y, w, h).clip(RoundedCornerShape(36.dp)).background(glass).border(1.dp, edge, RoundedCornerShape(36.dp)).padding(pad), content = body)
    @Composable fun Pill(m: Modifier, click: (() -> Unit)? = null, body: @Composable () -> Unit) = Row(
        m.height(58.dp).clip(RoundedCornerShape(29.dp)).background(Color.White.copy(alpha = 0.16f)).border(1.dp, Color.White.copy(alpha = 0.3f), RoundedCornerShape(29.dp)).then(if (click != null) Modifier.clickable(onClick = click) else Modifier).padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) { body() }
    @Composable fun K(t: String) = Text(t.uppercase(), color = fg.copy(alpha = 0.72f), fontSize = 17.sp, letterSpacing = 2.sp)
    @Composable fun Mb(icon: String, on: Boolean, size: Int = 86, repeat: Boolean = false, click: () -> Unit) = Box(
        Modifier.size(size.dp).clip(CircleShape).background(if (on) acc.copy(alpha = 0.35f) else Color.White.copy(alpha = 0.1f)).border(1.dp, if (on) acc else Color.Transparent, CircleShape)
            .then(if (repeat) Modifier.repeatPress(onPress = click) else Modifier.clickable(onClick = click)), contentAlignment = Alignment.Center,
    ) { Icon(icon, fg, if (size < 80) 30.dp else 38.dp) }
    Box(Modifier.fillMaxSize()) {
        // the wallpaper: soft color pools and a mountain line
        Canvas(Modifier.fillMaxSize()) {
            val k = size.width / 1200f
            drawRect(Brush.verticalGradient(listOf(l.fx?.bgTop ?: l.bg, l.fx?.bgBot ?: l.bg)))
            drawCircle(Brush.radialGradient(listOf(Color(0xFF2A6F97), Color.Transparent), Offset(180f * k, 384f * k), 650f * k), 650f * k, Offset(180f * k, 384f * k))
            drawCircle(Brush.radialGradient(listOf(Color(0xFFC2547A), Color.Transparent), Offset(1080f * k, 864f * k), 750f * k), 750f * k, Offset(1080f * k, 864f * k))
            drawCircle(Brush.radialGradient(listOf(Color(0xFFF08A3C), Color.Transparent), Offset(360f * k, 1728f * k), 800f * k), 800f * k, Offset(360f * k, 1728f * k))
            drawPath(Path().apply { moveTo(0f, 1480f * k); lineTo(180f * k, 1340f * k); lineTo(300f * k, 1420f * k); lineTo(470f * k, 1270f * k); lineTo(640f * k, 1410f * k); lineTo(800f * k, 1300f * k); lineTo(980f * k, 1430f * k); lineTo(1200f * k, 1320f * k); lineTo(1200f * k, size.height); lineTo(0f, size.height); close() }, Color(0x590A0A1E))
        }
        Pill(Modifier.offset(24.dp, 24.dp)) { Text(clock(t), color = fg, fontSize = 26.sp, fontWeight = FontWeight.Bold); Text(clock(t, "EEE, MMM d"), color = fg, fontSize = 21.sp) }
        Row(Modifier.align(Alignment.TopEnd).padding(top = 24.dp, end = 24.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            val src = sourceWords(r)
            Pill(Modifier, LocalOpenData.current) { Text("● " + (src ?: "No truck data yet") + " · " + (r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F"), color = fg, fontSize = 21.sp) }
            Box(Modifier.size(80.dp, 58.dp).clip(RoundedCornerShape(29.dp)).background(Color.White.copy(alpha = 0.16f)).border(1.dp, Color.White.copy(alpha = 0.3f), RoundedCornerShape(29.dp)).clickable { openAllSettings(go) }, contentAlignment = Alignment.Center) { Icon("gear", fg, 30.dp) }
        }

        // the hero: the 3D truck (loads at run time; drag to turn it), speed, doors, battery, codes and tires around it
        G(24, 104, 1152, 700) {
            Box(Modifier.at(300, 470, 560, 110).background(Brush.radialGradient(listOf(acc.copy(alpha = 0.55f), Color.Transparent))))
            TruckModel(app, r, "side", Modifier.at(150, 170, 860, 420)) {
                Canvas(Modifier.fillMaxSize()) { pickupSide(100f * size.width / 860f, 80f * size.width / 860f, 660f * size.width / 860f, Color(0xFFE9EEF7)) }
            }
            Text("3D truck (loads at run time) · drag to turn it", color = fg.copy(alpha = 0.6f), fontSize = 16.sp, textAlign = TextAlign.Center, modifier = Modifier.at(380, 600, 400, 30))
            Column(Modifier.offset(40.dp, 30.dp)) {
                K("Speed")
                Text(n(r.speedMph ?: r.gpsMph), color = fg, fontSize = 150.sp, fontWeight = FontWeight.ExtraLight, lineHeight = 150.sp)
                Text(listOfNotNull("mph", r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · "), color = fg.copy(alpha = 0.8f), fontSize = 22.sp)
            }
            Column(Modifier.align(Alignment.TopEnd).padding(top = 30.dp, end = 30.dp), horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Pill(Modifier, { go(Page.Truck) }) { Icon("door", fg, 30.dp); Text(when { r.doors.isEmpty() && r.tailgateOpen == null -> "Doors --"; r.anyDoorOpen -> "Something's open"; else -> "Doors shut" }, color = if (r.anyDoorOpen) l.warn else fg, fontSize = 21.sp) }
                Pill(Modifier, { go(Page.Truck) }) { Icon("batt", fg, 30.dp); Text(r.batteryV?.let { "%.1f V".format(it) } ?: "-- V", color = fg, fontSize = 21.sp) }
                Pill(Modifier, { go(Page.Codes) }) { Icon("codes", fg, 30.dp); Text(b.items[0].text, color = if (b.items[0].ok == false) l.warn else fg, fontSize = 21.sp) }
            }
            Pill(Modifier.offset(260.dp, 540.dp), { go(Page.Truck) }) { Text("${psi(r, Wheel.FrontLeft)} · ${psi(r, Wheel.RearLeft)} psi", color = if (low(b, Wheel.FrontLeft) || low(b, Wheel.RearLeft)) l.warn else fg, fontSize = 21.sp) }
            Pill(Modifier.offset(760.dp, 540.dp), { go(Page.Truck) }) { Text("${psi(r, Wheel.FrontRight)} · ${psi(r, Wheel.RearRight)} psi", color = if (low(b, Wheel.FrontRight) || low(b, Wheel.RearRight)) l.warn else fg, fontSize = 21.sp) }
        }

        G(24, 828, 560, 260, 0.dp) {
            Column(Modifier.padding(horizontal = 30.dp, vertical = 26.dp)) {
                K("Fuel")
                Text(r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", color = fg, fontSize = 84.sp, fontWeight = FontWeight.Light, lineHeight = 92.sp)
                Text(b.rangeMi?.let { "%,d mi left".format(it) } ?: if (!tankSet(b.s.tankGal)) "Set the tank size" else "-- mi left", color = fg.copy(alpha = 0.8f), fontSize = 21.sp, modifier = Modifier.clickable { if (!tankSet(b.s.tankGal)) openSettings(go, "tank") else go(Page.Trip) })
            }
            FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 60.dp, end = 24.dp).width(220.dp), lines = 2, height = 150.dp, size = 23.sp, fill = acc.copy(alpha = 0.3f), fg = fg, edge = acc, radius = 30.dp)
        }
        G(604, 828, 572, 260) {
            Column(Modifier.padding(horizontal = 30.dp, vertical = 26.dp)) {
                K("Trip")
                Row(verticalAlignment = Alignment.Bottom) { Text("%.1f".format(app.meter.current().miles), color = fg, fontSize = 84.sp, fontWeight = FontWeight.Light, lineHeight = 92.sp); Text(" mi", color = fg, fontSize = 32.sp, modifier = Modifier.padding(bottom = 14.dp)) }
                val mins = todayMinutes(app)
                Text(listOf(b.tripMpg?.let { "%.1f mpg".format(it) } ?: "-- mpg", if (mins >= 60) "${mins / 60} h ${mins % 60} min" else "$mins min").joinToString(" · "), color = fg.copy(alpha = 0.8f), fontSize = 21.sp)
            }
            Box(Modifier.align(Alignment.TopEnd).padding(top = 86.dp, end = 26.dp)) { Mb("trip", false) { go(Page.Trip) } }
        }
        // the map (Stock stereo right before it) and now playing
        DarkMap { MapsCard(app, Modifier.at(24, 1112, 680, 300).clip(RoundedCornerShape(36.dp)).border(1.dp, edge, RoundedCornerShape(36.dp)), buttons = false, stockWidth = 140.dp) {
            Row(Modifier.padding(20.dp).clip(RoundedCornerShape(24.dp)).background(Color.White.copy(alpha = 0.16f)).border(1.dp, Color.White.copy(alpha = 0.3f), RoundedCornerShape(24.dp)).clickable { openMapsApp(app, ctx) }.padding(horizontal = 18.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                TurnArrow(b.turn?.left() == true, fg, 40.dp)
                Column {
                    Text(b.turn?.let { tt -> tt.parts().let { (d, road) -> listOf(road.removePrefix("Turn ").removePrefix("turn "), d).filter { it.isNotBlank() }.joinToString(" in ") } } ?: "No directions running", color = fg, fontSize = 23.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                    Text((MAPS_CHOICES.firstOrNull { it.first == b.s.mapsApp }?.second ?: "Maps") + " · tap for full screen", color = fg.copy(alpha = 0.8f), fontSize = 16.sp)
                }
            }
        } }
        G(724, 1112, 452, 300, 26.dp) {
            Column {
                Row(Modifier.clickable { openPlayerApp(ctx) }, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                    Art(np, Modifier.size(110.dp), 22.dp, 0.sp)
                    Column {
                        Text(np?.title?.ifBlank { null } ?: if (musicWhyNot() != null) "Allow Music" else "Nothing playing", color = fg, fontSize = 25.sp, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(np?.artist.orEmpty(), color = fg.copy(alpha = 0.75f), fontSize = 19.sp, maxLines = 1)
                    }
                }
                Row(Modifier.fillMaxWidth().padding(top = 30.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                    Mb("prev2", false) { Music.previous() }
                    Box(Modifier.size(86.dp).clip(CircleShape).background(acc.copy(alpha = 0.35f)).border(1.dp, acc, CircleShape).clickable { if (np != null) Music.playPause() else openPlayerApp(ctx) }, contentAlignment = Alignment.Center) { MediaIcon(if (np?.playing == true) "pause" else "play", fg, 38.dp) }
                    Mb("next2", false) { Music.next() }
                }
            }
        }
        // the climate card: both temperatures, the fan, every air mode, A/C, recirculate, and the stock stereo
        G(24, 1436, 1152, 262) {
            Column(Modifier.padding(horizontal = 30.dp, vertical = 22.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Column {
                        K("Driver")
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) { Mb("minus", false, 64, true) { ctl.press(ClimateKey.DriverDown) }; Text(ctl.driver, color = fg, fontSize = 70.sp, fontWeight = FontWeight.Light, modifier = Modifier.clickable(onClick = ctl.openClimate)); Mb("plus", false, 64, true) { ctl.press(ClimateKey.DriverUp) } }
                    }
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        K("Fan")
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Box(Modifier.size(50.dp).repeatPress { ctl.press(ClimateKey.FanDown) }, contentAlignment = Alignment.Center) { Icon("minus", fg, 30.dp) }
                            Icon("fan", fg, 44.dp); Text(ctl.fan, color = fg, fontSize = 44.sp)
                            Box(Modifier.size(50.dp).repeatPress { ctl.press(ClimateKey.FanUp) }, contentAlignment = Alignment.Center) { Icon("plus", fg, 30.dp) }
                        }
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        K("Passenger")
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) { Mb("minus", false, 64, true) { ctl.press(ClimateKey.PassengerDown) }; Text(ctl.passenger, color = fg, fontSize = 70.sp, fontWeight = FontWeight.Light, modifier = Modifier.clickable(onClick = ctl.openClimate)); Mb("plus", false, 64, true) { ctl.press(ClimateKey.PassengerUp) } }
                    }
                }
                Row(Modifier.fillMaxWidth().padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    AirMode.entries.forEach { a -> Mb(a.icon, ctl.airMode == a) { ctl.air(a) } }
                    Mb("rdefrost", ctl.lit(ClimateKey.RearDefrost)) { ctl.press(ClimateKey.RearDefrost) }
                    Mb("recirc", ctl.lit(ClimateKey.Recirculate)) { ctl.press(ClimateKey.Recirculate) }
                    Mb("snow", ctl.lit(ClimateKey.Ac)) { ctl.press(ClimateKey.Ac) }
                    Spacer(Modifier.weight(1f))
                    Row(
                        Modifier.height(72.dp).clip(RoundedCornerShape(36.dp)).background(Color.White.copy(alpha = 0.16f)).border(1.dp, Color.White.copy(alpha = 0.3f), RoundedCornerShape(36.dp)).clickable { openStock(ctx, stock) }.padding(horizontal = 20.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) { Icon("radio", fg, 38.dp); Text("Stock stereo", color = fg, fontSize = 21.sp) }
                }
            }
        }
    }
}

// ================================================================= 6 · Trail

/** The contour lines (the mockup's topo(): rings of wobbling circles), drawn once for a size. */
private fun topoPaths(seeds: List<List<Double>>, k: Float): List<Pair<Path, Boolean>> {
    val out = mutableListOf<Pair<Path, Boolean>>()
    seeds.forEach { (cx, cy, nn, s) ->
        val ph = listOf(s * 1.3, s * 2.1, s * 0.7)
        for (kk in 1..nn.toInt()) {
            val p = Path()
            var a = 0
            while (a <= 360) {
                val t = a * Math.PI / 180
                val rr = kk * 34 + 14 * sin(3 * t + ph[0] + kk * .15) + 9 * sin(5 * t + ph[1]) + 6 * sin(2 * t + ph[2] + kk * .3)
                val x = ((cx + rr * cos(t)) * k).toFloat(); val y = ((cy + rr * sin(t)) * k).toFloat()
                if (a == 0) p.moveTo(x, y) else p.lineTo(x, y)
                a += 6
            }
            p.close()
            out += p to (kk % 5 == 0)
        }
    }
    return out
}

/** L6 Trail: a topographic page, a compass with the heading, speed, altitude and grade from the stereo's GPS. */
@Composable
fun TrailBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1690) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val b = rememberBoard(app, go)
    val r = b.r
    val fix by Gps.fix.collectAsState()
    val grade by Gps.grade.collectAsState()
    val climbed by Gps.climbed.collectAsState()
    val gpsOn by app.gpsOn.collectAsState()
    val fills by app.logbook.fillUps.collectAsState()
    val trips by app.logbook.trips.collectAsState()
    val stock = rememberStock()
    val acc = l.accent
    val tx = l.text
    val mut = l.muted
    val panel = l.fx?.glass ?: l.panel
    val edge = l.fx?.edge ?: l.line
    val heavy = FontWeight.Black
    @Composable fun P(x: Int, y: Int, w: Int, h: Int, pad: Dp = 0.dp, shape: androidx.compose.ui.graphics.Shape = RoundedCornerShape(10.dp), body: @Composable BoxScope.() -> Unit) =
        Box(Modifier.at(x, y, w, h).clip(shape).background(panel).border(1.dp, edge, shape).padding(pad), content = body)
    @Composable fun K(t: String) = Text(t.uppercase(), color = mut, fontSize = 16.sp, letterSpacing = 2.5.sp, fontWeight = FontWeight.Bold)
    Box(Modifier.fillMaxSize()) {
        // the contour lines (drawn, not a real map)
        val lineC = mix(l.bg, l.text, 0.12f); val idxC = mix(l.bg, l.text, 0.2f)
        Canvas(Modifier.fillMaxSize()) {
            val k = size.width / 1200f
            topoPaths(listOf(listOf(260.0, 520.0, 14.0, 1.0), listOf(980.0, 300.0, 10.0, 2.4), listOf(820.0, 1400.0, 16.0, 4.1), listOf(100.0, 1500.0, 8.0, 3.3)), k).forEach { (p, idx) ->
                drawPath(p, if (idx) idxC else lineC, style = Stroke((if (idx) 2.6f else 1.6f) * k))
            }
        }
        Row(Modifier.offset(30.dp, 20.dp), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            Text("TRAIL", color = acc, fontSize = 44.sp, fontWeight = heavy)
            Text(
                when { !gpsOn -> "GPS off · allow location"; fix == null -> "Waiting for a GPS fix"; else -> "GPS fix" + (fix?.satellites?.takeIf { it > 0 }?.let { " · $it satellites" } ?: "") },
                color = mut, fontSize = 20.sp, modifier = Modifier.padding(bottom = 8.dp).clickable(enabled = !gpsOn) { app.startGps() },
            )
        }
        Row(Modifier.align(Alignment.TopEnd).padding(top = 18.dp, end = 24.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.height(56.dp).clip(RoundedCornerShape(10.dp)).background(panel).border(1.dp, edge, RoundedCornerShape(10.dp)).padding(horizontal = 18.dp), contentAlignment = Alignment.Center) { Text(r.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F", color = tx, fontSize = 20.sp) }
            Box(Modifier.size(70.dp, 56.dp).clip(RoundedCornerShape(10.dp)).background(panel).border(1.dp, edge, RoundedCornerShape(10.dp)).clickable { openAllSettings(go) }, contentAlignment = Alignment.Center) { Icon("gear", tx, 30.dp) }
        }

        // the compass: the rose turns so the heading is at the top
        val heading = fix?.headingDeg
        P(24, 96, 560, 560, shape = CircleShape) {
            Canvas(Modifier.fillMaxSize()) {
                val k = size.width / 560f
                val c = Offset(280f * k, 280f * k)
                val hd = (heading ?: 0.0).toFloat()
                var a = 0
                while (a < 360) {
                    val t = Math.toRadians((a - hd - 90).toDouble())
                    val big = a % 45 == 0
                    val r1 = 262f * k; val r2 = (if (big) 226f else if (a % 15 == 0) 240f else 250f) * k
                    drawLine(if (a == 0) acc else mut.copy(alpha = if (heading == null) 0.4f else 1f), Offset(c.x + r1 * cos(t).toFloat(), c.y + r1 * sin(t).toFloat()), Offset(c.x + r2 * cos(t).toFloat(), c.y + r2 * sin(t).toFloat()), (if (big) 4f else 2f) * k)
                    a += 5
                }
                drawIntoCanvas { cv ->
                    val paint = Paint().apply { isAntiAlias = true; textAlign = Paint.Align.CENTER; typeface = android.graphics.Typeface.DEFAULT_BOLD }
                    listOf("N", "NE", "E", "SE", "S", "SW", "W", "NW").forEachIndexed { i, nm ->
                        val t = Math.toRadians((i * 45 - hd - 90).toDouble())
                        paint.textSize = (if (nm.length > 1) 22f else 30f) * k
                        paint.color = (if (nm == "N") acc else tx).toArgb()
                        cv.nativeCanvas.drawText(nm, c.x + 196f * k * cos(t).toFloat(), c.y + 10f * k + 196f * k * sin(t).toFloat(), paint)
                    }
                }
                drawPath(Path().apply { moveTo(280f * k, 40f * k); lineTo(264f * k, 14f * k); lineTo(296f * k, 14f * k); close() }, acc)
            }
            Text(heading?.let { compassPoint(it) } ?: "--", color = tx, fontSize = 96.sp, fontWeight = heavy, textAlign = TextAlign.Center, lineHeight = 96.sp, modifier = Modifier.offset(y = 200.dp).fillMaxWidth())
            Text(heading?.let { "${it.roundToInt()}°" } ?: "--°", color = acc, fontSize = 34.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center, modifier = Modifier.offset(y = 304.dp).fillMaxWidth())
            Text(if (heading == null) "heading shows once moving" else "heading", color = mut, fontSize = 17.sp, textAlign = TextAlign.Center, modifier = Modifier.offset(y = 350.dp).fillMaxWidth())
        }

        // speed, altitude and grade, the truck on the slope
        P(604, 96, 572, 560) {
            Column(Modifier.padding(horizontal = 28.dp, vertical = 22.dp)) {
                K("Speed")
                Row(verticalAlignment = Alignment.Bottom) { Text(n(r.speedMph ?: r.gpsMph), color = tx, fontSize = 120.sp, fontWeight = heavy, lineHeight = 120.sp); Text(" mph", color = mut, fontSize = 36.sp, fontWeight = heavy, modifier = Modifier.padding(bottom = 14.dp)) }
                Row(Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(40.dp)) {
                    Column { K("Altitude"); Row(verticalAlignment = Alignment.Bottom) { Text(fix?.altFt?.let { "%,d".format(it.roundToInt()) } ?: "--", color = tx, fontSize = 48.sp, fontWeight = heavy); Text(" ft", color = tx, fontSize = 22.sp, fontWeight = heavy, modifier = Modifier.padding(bottom = 8.dp)) } }
                    Column { K("Grade"); Text(gradeWords(grade), color = acc, fontSize = 48.sp, fontWeight = heavy) }
                }
            }
            val g = grade ?: 0.0
            Text(
                when { grade == null -> "Grade shows after a stretch of road · from GPS altitude"; g > 1.5 -> "Climbing · grade from GPS altitude"; g < -1.5 -> "Going down · grade from GPS altitude"; else -> "Level · grade from GPS altitude" },
                color = mut, fontSize = 17.sp, modifier = Modifier.offset(28.dp, 300.dp),
            )
            Canvas(Modifier.at(28, 330, 516, 200)) {
                val k = size.width / 516f
                val rise = (g.coerceIn(-15.0, 15.0) / 100.0 * 516.0).toFloat() * k
                drawPath(Path().apply { moveTo(0f, 190f * k); lineTo(516f * k, 190f * k - rise); lineTo(516f * k, 200f * k); lineTo(0f, 200f * k); close() }, mix(l.bg, l.text, 0.15f))
                val ang = Math.toDegrees(kotlin.math.atan(g / 100.0)).toFloat()
                rotate(-ang, Offset(265f * k, 150f * k)) { pickupSide(150f * k, 82f * k, 230f * k, mix(tx, l.bg, 0.12f), flip = true) }
            }
        }

        // tires and doors from above; fuel with range, Fueling up, battery and codes
        P(24, 676, 400, 300) {
            Box(Modifier.padding(horizontal = 22.dp, vertical = 18.dp)) { K("Tires psi · doors") }
            Box(Modifier.at(140, 52, 120, 230).clickable { go(Page.Truck) }) { TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.fillMaxSize(), line = mut, labels = false) }
            @Composable fun pv(x: Int, y: Int, w: Wheel) = Text(psi(r, w), color = if (low(b, w)) l.warn else tx, fontSize = 24.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center, modifier = Modifier.at(x, y, 70, 34))
            pv(50, 84, Wheel.FrontLeft); pv(280, 84, Wheel.FrontRight); pv(50, 220, Wheel.RearLeft); pv(280, 220, Wheel.RearRight)
            Row(Modifier.offset(22.dp, 150.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon("door", mut, 22.dp)
                Text(" " + when { r.doors.isEmpty() && r.tailgateOpen == null -> "--"; r.anyDoorOpen -> "open"; else -> "shut" }, color = if (r.anyDoorOpen) l.warn else mut, fontSize = 17.sp)
            }
        }
        P(444, 676, 732, 300) {
            Column(Modifier.padding(horizontal = 24.dp, vertical = 18.dp)) {
                K("Fuel")
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Text(r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", color = tx, fontSize = 96.sp, fontWeight = heavy)
                    Text(b.rangeMi?.let { "%,d mi left".format(it) } ?: if (!tankSet(b.s.tankGal)) "Set the tank size" else "-- mi left", color = tx, fontSize = 24.sp, modifier = Modifier.padding(bottom = 22.dp).clickable { if (!tankSet(b.s.tankGal)) openSettings(go, "tank") else go(Page.Trip) })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon("batt", mut, 22.dp); Text(" Battery " + (r.batteryV?.let { "%.1f V".format(it) } ?: "--") + " · ", color = mut, fontSize = 20.sp)
                    Icon("codes", mut, 22.dp); Text(" " + b.items[0].text.lowercase(), color = if (b.items[0].ok == false) l.warn else mut, fontSize = 20.sp, modifier = Modifier.clickable { go(Page.Codes) })
                }
            }
            FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 56.dp, end = 24.dp).width(250.dp), lines = 2, height = 190.dp, size = 26.sp, fill = acc, fg = l.bg, edge = acc, activeFill = acc, activeFg = l.bg, radius = 10.dp)
        }

        // the terrain map (Stock stereo right before it), and the trip like an odometer
        DarkMap { MapsCard(app, Modifier.at(24, 996, 760, 330).clip(RoundedCornerShape(10.dp)).border(1.dp, edge, RoundedCornerShape(10.dp)), buttons = false, stockWidth = 150.dp) {
            Column(Modifier.padding(18.dp).clip(RoundedCornerShape(8.dp)).background(panel).clickable { openMapsApp(app, ctx) }.padding(horizontal = 16.dp, vertical = 10.dp)) {
                Text(b.turn?.what ?: "No directions running", color = tx, fontSize = 23.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                Text((MAPS_CHOICES.firstOrNull { it.first == b.s.mapsApp }?.second ?: "Maps") + (b.turn?.detail?.takeIf { it.isNotBlank() }?.let { " · $it" } ?: " · tap for full screen"), color = mut, fontSize = 17.sp, maxLines = 1)
            }
        } }
        P(804, 996, 372, 330) {
            val cur = app.meter.current()
            val lastFill = fills.maxOfOrNull { it.at } ?: 0L
            val sinceFill = if (lastFill > 0) trips.filter { it.start >= lastFill }.sumOf { it.miles } + cur.miles else null
            Column(Modifier.padding(horizontal = 22.dp, vertical = 18.dp)) {
                K("Trip")
                Text("%06.1f".format(b.miToday.coerceAtMost(99999.9)), color = tx, fontSize = 46.sp, fontFamily = FontFamily.Monospace, letterSpacing = 3.sp,
                    modifier = Modifier.padding(vertical = 10.dp).clip(RoundedCornerShape(4.dp)).background(Color(0xFF0C0D0B)).padding(horizontal = 8.dp, vertical = 4.dp))
                val mins = todayMinutes(app)
                Text(
                    listOf(
                        "miles today",
                        (b.tripMpg?.let { "%.1f mpg".format(it) } ?: "-- mpg") + " · " + (if (mins >= 60) "${mins / 60} h ${mins % 60} min" else "$mins min"),
                        if (fix?.altFt == null) "climbed: needs GPS altitude" else "climbed %,d ft".format(climbed.roundToInt()) + if (Gps.climbSince > 0 && java.util.Calendar.getInstance().apply { timeInMillis = Gps.climbSince }.get(java.util.Calendar.HOUR_OF_DAY) > 0) " since " + clock(Gps.climbSince, "h:mm a") else "",
                        sinceFill?.let { "since fill-up %,d mi".format(it.roundToInt()) } ?: "since fill-up: no fill-up yet",
                    ).joinToString("\n"),
                    color = mut, fontSize = 20.sp, lineHeight = 32.sp,
                )
            }
            Box(Modifier.align(Alignment.BottomStart).padding(start = 22.dp, bottom = 18.dp).height(52.dp).clip(RoundedCornerShape(8.dp)).border(1.dp, edge, RoundedCornerShape(8.dp))
                .clickable { synchronized(app.meter) { app.meter.restart() }?.let { done -> app.logbook.addTrip(done.copy(trailer = b.trailer)) } }.padding(horizontal = 18.dp), contentAlignment = Alignment.Center) { Text("Reset trip", color = tx, fontSize = 18.sp) }
        }
        // music
        P(24, 1346, 1152, 120) {
            val (np, _) = nowPlaying()
            val musicWhy = musicWhyNot()
            Row(Modifier.fillMaxSize().padding(horizontal = 22.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Art(np, Modifier.size(80.dp), 6.dp, 0.sp)
                Text(buildAnnotatedString {
                    withStyle(SpanStyle(fontWeight = FontWeight.Bold, fontSize = 25.sp)) { append(np?.title?.ifBlank { null } ?: if (musicWhy != null) "Allow Music" else "Nothing playing") }
                    np?.artist?.takeIf { it.isNotBlank() }?.let { withStyle(SpanStyle(color = mut, fontSize = 20.sp)) { append(" · $it") } }
                }, color = tx, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).clickable { if (musicWhy != null) openNotificationAccess(ctx) else openPlayerApp(ctx) })
                Controls(tx, acc, 40.dp, 20.dp)
            }
        }
        // the buttons (Stock stereo right before Maps, the owner, Dec 12)
        @Composable fun Tb(x: Int, icon: String, name: String, click: () -> Unit) = Column(
            Modifier.at(x, 1486, 220, 180).clip(RoundedCornerShape(10.dp)).background(panel).border(1.dp, edge, RoundedCornerShape(10.dp)).clickable(onClick = click),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
        ) { Icon(icon, acc, 46.dp); Spacer(Modifier.height(8.dp)); Text(name.uppercase(), color = tx, fontSize = 19.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.5.sp, maxLines = 1) }
        Tb(24, "radio", "Stock stereo") { openStock(ctx, stock) }
        Tb(257, "map", "Maps") { openMapsApp(app, ctx) }
        Tb(490, "music", "Music") { openPlayerApp(ctx) }
        Tb(723, "trip", "Trip") { go(Page.Trip) }
        Tb(956, "gear", "Settings") { openAllSettings(go) }
    }
}
