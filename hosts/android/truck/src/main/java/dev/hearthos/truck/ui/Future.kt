package dev.hearthos.truck.ui

import android.graphics.BlurMaskFilter
import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import dev.hearthos.truck.data.shownMph
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckHistory
import dev.hearthos.truck.data.Wheel
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * The futuristic looks (docs/mockups/hearth-truck-future, checklist docs/mockups/checklists/hearth-truck-future.md):
 * the background, glass, and board 1's Drive screen. Every value shown is the truck's real reading, or "—" when it
 * hasn't been read (never a made-up number).
 */

/** The look's background: its three-step gradient, the halo behind the dial, and its own touch (grid, synthwave floor, carbon fiber). */
fun Modifier.futureBackground(fx: Fx): Modifier = this
    .background(Brush.verticalGradient(listOf(fx.bgTop, fx.bgMid, fx.bgBot)))
    .drawBehind {
        if (fx.rays) arcadeRays(fx.glow2, fx.rpmA)
        if (fx.spots) glassSpots()
        if (fx.halo.alpha > 0f) drawCircle(Brush.radialGradient(listOf(fx.halo, Color.Transparent), center = Offset(size.width / 2, size.height * 0.28f), radius = size.width * 0.8f), radius = size.width * 0.8f, center = Offset(size.width / 2, size.height * 0.28f))
        if (fx.carbon) {
            val step = 12.dp.toPx()
            var x = -size.height
            while (x < size.width) {
                drawLine(Color.White.copy(alpha = 0.025f), Offset(x, size.height), Offset(x + size.height, 0f), strokeWidth = step / 2)
                x += step
            }
        }
        fx.grid?.let { g ->
            val step = 40.dp.toPx()
            var x = 0f
            while (x < size.width) { drawLine(g, Offset(x, 0f), Offset(x, size.height * 0.7f)); x += step }
            var y = 0f
            while (y < size.height * 0.7f) { drawLine(g, Offset(0f, y), Offset(size.width, y)); y += step }
        }
        if (fx.synthFloor) {
            val horizon = size.height * 0.36f
            drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color(0x66FF5F6D), Color.Transparent), startY = horizon - 120f, endY = horizon + 40f), topLeft = Offset(0f, horizon - 120f), size = Size(size.width, 160f))
            val line = fx.glow2.copy(alpha = 0.35f)
            for (k in 0..14) { val t = k / 14f; val yy = horizon + (size.height - horizon) * t * t; drawLine(line, Offset(0f, yy), Offset(size.width, yy), strokeWidth = 2f) }
            for (k in -12..12) { val xx = size.width / 2 + k * size.width / 10; drawLine(line, Offset(size.width / 2 + k * 30f, horizon), Offset(xx, size.height), strokeWidth = 2f) }
        }
    }

/** A glass card. */
@Composable
fun Glass(modifier: Modifier = Modifier, edge: Color? = null, pad: Int = 18, content: @Composable () -> Unit) {
    val l = LocalLook.current
    val fx = l.fx ?: return Card(modifier, pad = pad) { content() }
    val shape = l.shape(l.radius.dp)
    Box(modifier.clip(shape).background(fx.glass).then(if (edge != null) Modifier.border(1.dp, edge, shape) else Modifier.rim(l, shape)).padding(pad.dp)) { content() }
}

/** Numbers in the look's own type: thin, monospace for the HUD, italic and bold for carbon. */
@Composable
fun FxNumber(text: String, size: TextUnit, color: Color? = null, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val fx = l.fx
    Text(
        text, color = color ?: l.text, fontSize = size, modifier = modifier,
        fontWeight = if (fx?.italic == true) FontWeight.SemiBold else FontWeight.ExtraLight,
        fontStyle = if (fx?.italic == true) FontStyle.Italic else FontStyle.Normal,
        fontFamily = if (fx?.mono == true) FontFamily.Monospace else FontFamily.Default,
    )
}

/** An arc with a soft glow under it (the glow drawn with a blur on the platform canvas). */
private fun DrawScope.glowArc(color: Brush, glowColor: Color, start: Float, sweep: Float, r: Float, width: Float) {
    if (sweep <= 0.1f) return
    val c = Offset(size.width / 2, size.height / 2)
    drawIntoCanvas { cv ->
        val p = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE; strokeWidth = width * 1.6f; strokeCap = Paint.Cap.ROUND
            this.color = glowColor.copy(alpha = 0.55f).toArgb(); maskFilter = BlurMaskFilter(width * 1.2f, BlurMaskFilter.Blur.NORMAL)
        }
        cv.nativeCanvas.drawArc(c.x - r, c.y - r, c.x + r, c.y + r, start, sweep, false, p)
    }
    drawArc(color, start, sweep, false, topLeft = Offset(c.x - r, c.y - r), size = Size(r * 2, r * 2), style = Stroke(width, cap = StrokeCap.Round))
}

/** Board 1's dial: speed on the glowing ring (0–100 mph over 270°), RPM on the outer ring (0–6,000), ticks, the tip. */
@Composable
fun SpeedDial(r: Readings, towing: Boolean, modifier: Modifier = Modifier, from: String = "truck", pick: ((String) -> Unit)? = null) {
    val l = LocalLook.current
    val fx = l.fx ?: return
    val speed = r.shownMph(from)
    val rpm = r.rpm
    Box(modifier.fillMaxWidth().aspectRatio(1f), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val w = size.minDimension
            val c = Offset(size.width / 2, size.height / 2)
            val rSpeed = w * 0.39f
            val rRpm = w * 0.455f
            // ticks every 2 mph, long every 10
            for (k in 0..50) {
                val a = Math.toRadians((135 + k * 270.0 / 50))
                val r1 = if (k % 5 == 0) w * 0.408f else w * 0.42f
                val r2 = w * 0.432f
                drawLine(if (k % 5 == 0) fx.tick.copy(alpha = 0.8f) else fx.tick, Offset(c.x + r1 * cos(a).toFloat(), c.y + r1 * sin(a).toFloat()), Offset(c.x + r2 * cos(a).toFloat(), c.y + r2 * sin(a).toFloat()), strokeWidth = if (k % 5 == 0) 3f else 2f)
            }
            drawArc(fx.track, 135f, 270f, false, topLeft = Offset(c.x - rRpm, c.y - rRpm), size = Size(rRpm * 2, rRpm * 2), style = Stroke(w * 0.011f, cap = StrokeCap.Round))
            drawArc(fx.track, 135f, 270f, false, topLeft = Offset(c.x - rSpeed, c.y - rSpeed), size = Size(rSpeed * 2, rSpeed * 2), style = Stroke(w * 0.03f, cap = StrokeCap.Round))
            rpm?.let { glowArc(Brush.sweepGradient(listOf(fx.rpmA, fx.rpmB, fx.rpmA), c), fx.rpmA, 135f, (it / 6000.0 * 270).toFloat().coerceIn(0f, 270f), rRpm, w * 0.011f) }
            speed?.let { s ->
                val sweep = (s / 100.0 * 270).toFloat().coerceIn(0f, 270f)
                glowArc(Brush.sweepGradient(listOf(fx.glow, fx.glow2, fx.glow), c), fx.glow2, 135f, sweep, rSpeed, w * 0.03f)
                val a = Math.toRadians(135.0 + sweep)
                drawCircle(Color.White, w * 0.016f, Offset(c.x + rSpeed * cos(a).toFloat(), c.y + rSpeed * sin(a).toFloat()))
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            FxNumber(speed?.roundToInt()?.toString() ?: "—", 120.sp)
            Text("MPH", color = l.soft, fontSize = 15.sp, letterSpacing = 6.sp)
            // the toggle under the speed: the truck's own speed (like the dash) or the GPS's
            if (pick != null) {
                Spacer(Modifier.height(8.dp))
                Row(Modifier.clip(RoundedCornerShape(99.dp)).border(1.dp, fx.edge, RoundedCornerShape(99.dp))) {
                    for ((id, name) in listOf("truck" to "Gauge", "gps" to "GPS")) {
                        val on = from == id
                        Text(name, color = if (on) l.text else l.soft, fontSize = 13.sp, modifier = Modifier.clip(RoundedCornerShape(99.dp)).background(if (on) fx.glow2.copy(alpha = 0.25f) else Color.Transparent).clickable { pick(id) }.padding(horizontal = 14.dp, vertical = 5.dp))
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                r.gear?.let { Text(it, color = fx.glow2, fontSize = 15.sp) }
                Text(rpm?.let { "%,d rpm".format(it.roundToInt()) } ?: "rpm not read yet", color = fx.rpmA, fontSize = 15.sp)
                if (towing) Text("towing", color = fx.warn, fontSize = 15.sp)
            }
        }
    }
}

/** The truck from above: doors, tailgate and hood lit when open, tire pressures at the corners, rear sensor arcs. */
@Composable
fun TruckTop(r: Readings, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val fx = l.fx ?: return
    Box(modifier) {
        Canvas(Modifier.fillMaxSize()) {
            val w = size.width; val h = size.height
            val bw = w * 0.3f; val bh = h * 0.86f
            val x0 = (w - bw) / 2; val y0 = h * 0.04f
            val line = fx.glow2
            fun door(open: Boolean?, x: Float, y1: Float, y2: Float) = drawLine(when (open) { true -> fx.warn; false -> fx.good; null -> fx.tick }, Offset(x, y1), Offset(x, y2), strokeWidth = 7f, cap = StrokeCap.Round)
            drawRoundRect(line, Offset(x0, y0), Size(bw, bh), CornerRadius(bw * 0.22f), style = Stroke(3f))
            drawRoundRect(line.copy(alpha = 0.55f), Offset(x0 + bw * 0.12f, y0 + bh * 0.28f), Size(bw * 0.76f, bh * 0.3f), CornerRadius(10f), style = Stroke(2f))
            drawRoundRect(line.copy(alpha = 0.4f), Offset(x0 + bw * 0.08f, y0 + bh * 0.64f), Size(bw * 0.84f, bh * 0.33f), CornerRadius(8f), style = Stroke(2f))
            val windshield = Path().apply { moveTo(x0 + bw * 0.1f, y0 + bh * 0.2f); lineTo(x0 + bw * 0.9f, y0 + bh * 0.2f); lineTo(x0 + bw * 0.84f, y0 + bh * 0.27f); lineTo(x0 + bw * 0.16f, y0 + bh * 0.27f); close() }
            drawPath(windshield, line.copy(alpha = 0.7f), style = Stroke(2f))
            door(r.doors[Door.FrontLeft], x0 - 2f, y0 + bh * 0.28f, y0 + bh * 0.43f)
            door(r.doors[Door.RearLeft], x0 - 2f, y0 + bh * 0.44f, y0 + bh * 0.59f)
            door(r.doors[Door.FrontRight], x0 + bw + 2f, y0 + bh * 0.28f, y0 + bh * 0.43f)
            door(r.doors[Door.RearRight], x0 + bw + 2f, y0 + bh * 0.44f, y0 + bh * 0.59f)
            drawLine(when (r.tailgateOpen) { true -> fx.warn; false -> fx.good; null -> fx.tick }, Offset(x0 + bw * 0.1f, y0 + bh - 4f), Offset(x0 + bw * 0.9f, y0 + bh - 4f), strokeWidth = 7f, cap = StrokeCap.Round)
            if (r.hoodOpen == true) drawLine(fx.warn, Offset(x0 + bw * 0.15f, y0 + bh * 0.1f), Offset(x0 + bw * 0.85f, y0 + bh * 0.1f), strokeWidth = 7f, cap = StrokeCap.Round)
            for ((cx, cy) in listOf(x0 - 10f to y0 + bh * 0.16f, x0 + bw + 10f to y0 + bh * 0.16f, x0 - 10f to y0 + bh * 0.76f, x0 + bw + 10f to y0 + bh * 0.76f))
                drawRoundRect(line.copy(alpha = 0.6f), Offset(cx - 8f, cy - 22f), Size(16f, 44f), CornerRadius(5f))
            // rear sensors: brighter as something gets closer
            val near = r.parkRear?.maxOrNull() ?: 0
            for (k in 0..1) {
                val alpha = if (near > 0) (0.25f + near / 10f) else 0.15f
                drawArc((if (near >= 5) fx.warn else line).copy(alpha = alpha.coerceAtMost(1f)), 20f, 140f, false, Offset(x0 - bw * (0.15f + k * 0.12f), y0 + bh * (0.8f + k * 0.02f)), Size(bw * (1.3f + k * 0.24f), bh * 0.3f), style = Stroke(3f))
            }
        }
        val psi = { wh: Wheel -> r.tires[wh]?.psi?.roundToInt()?.let { "$it psi" } ?: "— psi" }
        Text(psi(Wheel.FrontLeft), color = l.text, fontSize = 13.sp, modifier = Modifier.align(Alignment.TopStart).padding(top = 30.dp))
        Text(psi(Wheel.FrontRight), color = l.text, fontSize = 13.sp, modifier = Modifier.align(Alignment.TopEnd).padding(top = 30.dp))
        Text(psi(Wheel.RearLeft), color = l.text, fontSize = 13.sp, modifier = Modifier.align(Alignment.BottomStart).padding(bottom = 60.dp))
        Text(psi(Wheel.RearRight), color = l.text, fontSize = 13.sp, modifier = Modifier.align(Alignment.BottomEnd).padding(bottom = 60.dp))
    }
}

/** A reading's last few minutes as a thin line (from TruckHistory). */
@Composable
fun Sparkline(points: List<Double>, color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier.fillMaxWidth().height(16.dp)) {
        if (points.size < 2) return@Canvas
        val lo = points.min(); val hi = points.max(); val span = (hi - lo).takeIf { it > 0.5 } ?: 1.0
        val p = Path()
        points.forEachIndexed { k, v ->
            val x = size.width * k / (points.size - 1); val y = size.height - ((v - lo) / span * size.height).toFloat()
            if (k == 0) p.moveTo(x, y) else p.lineTo(x, y)
        }
        drawPath(p, color, style = Stroke(3f))
    }
}

/** One temperature-style card: name, big value, how it's doing, the last few minutes. */
@Composable
private fun FxStat(name: String, value: String?, unit: String, state: Pair<String, Color>?, history: List<Double>, line: Color, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    Glass(modifier, pad = 16) {
        Column {
            Text(name, color = l.soft, fontSize = 13.sp)
            Row(verticalAlignment = Alignment.Bottom) {
                FxNumber(value ?: "—", 40.sp)
                Text(" $unit", color = l.soft, fontSize = 14.sp, modifier = Modifier.padding(bottom = 7.dp))
                Spacer(Modifier.weight(1f))
                Text(state?.let { "● ${it.first}" } ?: "not read yet", color = state?.second ?: l.muted, fontSize = 12.sp, modifier = Modifier.padding(bottom = 9.dp))
            }
            Sparkline(history, line)
        }
    }
}

/** Board 1: the Drive screen in a futuristic look. */
@Composable
fun FutureDrive(app: TruckApp, warnCoolant: Double, warnTrans: Double, warnOil: Double, tankGal: Double, towing: Boolean, speedFrom: String = "truck", top: @Composable () -> Unit) {
    val l = LocalLook.current
    val fx = l.fx ?: return
    val r by TruckData.readings.collectAsState()
    val hist by TruckHistory.points.collectAsState()
    fun state(v: Double?, warn: Double, low: Boolean = false): Pair<String, Color>? = when {
        v == null -> null
        low && v <= warn -> "low" to fx.warn
        !low && v >= warn -> "hot" to fx.warn
        else -> (if (low) "good" else "normal") to fx.good
    }
    val trip = app.meter.current()
    val codes by app.codes.collectAsState()
    // the no-scroll layout (docs/mockups/hearth-truck-fit, board 1): everything on one screen, scaled to fit by FitPage
    FitPage(12) {
        top()
        // the dial between the turn signals, the outside temperature over it
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            val sig = r.turnSignal
            Text("◀", color = if (sig == "left" || sig == "hazards") fx.good else fx.track, fontSize = 34.sp)
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(r.outsideF?.let { "${it.roundToInt()} °F outside" } ?: "outside: not read yet", color = l.soft, fontSize = 14.sp)
                SpeedDial(r, towing, Modifier.widthIn(max = (androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp * 0.95f).dp).fillMaxWidth(0.78f), speedFrom) { id -> app.settings.change { copy(speedFrom = id) } }
            }
            Text("▶", color = if (sig == "right" || sig == "hazards") fx.good else fx.track, fontSize = 34.sp)
        }
        // coolant, transmission, oil pressure and battery in one row
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            FxStat("Coolant", r.coolantF?.roundToInt()?.toString(), "°F", state(r.coolantF, warnCoolant), hist["coolant"].orEmpty(), fx.glow2, Modifier.weight(1f))
            FxStat("Transmission", r.transF?.roundToInt()?.toString(), "°F", state(r.transF, warnTrans), hist["trans"].orEmpty(), fx.rpmA, Modifier.weight(1f))
            FxStat("Oil pressure", r.oilPsi?.roundToInt()?.toString(), "psi", state(r.oilPsi, warnOil, low = true), hist["oil"].orEmpty(), fx.good, Modifier.weight(1f))
            FxStat("Battery", r.batteryV?.let { "%.1f".format(it) }, "V", r.batteryV?.let { if (it >= 13.2) "charging" to fx.good else "not charging" to fx.warn }, emptyList(), fx.glow, Modifier.weight(1f))
        }
        // the truck and its doors beside fuel and climate
        Row(Modifier.fillMaxWidth().height(250.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Glass(Modifier.weight(1.1f).fillMaxHeight(), pad = 14) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TruckTop(r, Modifier.width(150.dp).fillMaxHeight())
                    Column(Modifier.padding(start = 12.dp)) {
                        Text("Your truck", color = l.soft, fontSize = 13.sp)
                        Text(if (r.doors.isEmpty()) "Doors not read yet" else if (r.anyDoorOpen) "Something's open" else "All shut", color = if (r.anyDoorOpen) fx.warn else l.text, fontSize = 18.sp)
                        Spacer(Modifier.height(8.dp))
                        Text("Tires " + listOf(Wheel.FrontLeft, Wheel.FrontRight, Wheel.RearLeft, Wheel.RearRight).joinToString(" / ") { w -> r.tires[w]?.psi?.roundToInt()?.toString() ?: "—" } + " psi", color = l.soft, fontSize = 13.sp)
                        r.parkRear?.takeIf { p -> p.any { it > 0 } }?.let { Text("Something behind", color = fx.warn, fontSize = 13.sp) }
                    }
                }
            }
            Glass(Modifier.weight(1f).fillMaxHeight(), pad = 16) {
                Column {
                    Text("Fuel", color = l.soft, fontSize = 13.sp)
                    Row(verticalAlignment = Alignment.Bottom) {
                        FxNumber(r.fuelPct?.roundToInt()?.toString() ?: "—", 34.sp)
                        // range in miles beside the fuel: the gallons left at this tank's mpg (board 1)
                        val fills by app.logbook.fillUps.collectAsState()
                        val trips by app.logbook.trips.collectAsState()
                        val lastFill = fills.maxOfOrNull { it.at } ?: 0L
                        val mpg = dev.hearthos.truck.ui.pages.sum(trips.filter { it.start >= lastFill } + trip).mpg ?: dev.hearthos.truck.ui.pages.sum(trips).mpg
                        val range = dev.hearthos.truck.data.rangeMiles(r.fuelPct, tankGal, mpg)
                        Text(r.fuelPct?.let { " % · ${(it / 100 * tankGal).roundToInt()} gal" + (range?.let { m -> " · %,d mi".format(m) } ?: "") } ?: " needs the OBD adapter", color = l.soft, fontSize = 13.sp, modifier = Modifier.padding(bottom = 6.dp))
                    }
                    Box(Modifier.fillMaxWidth().padding(vertical = 8.dp).height(6.dp).clip(RoundedCornerShape(3.dp)).background(fx.track)) {
                        r.fuelPct?.let { Box(Modifier.fillMaxWidth((it / 100).toFloat().coerceIn(0f, 1f)).height(6.dp).background(Brush.horizontalGradient(listOf(fx.glow, fx.glow2)))) }
                    }
                    val c = r.climate
                    Text(if (c == null) "Climate" else listOfNotNull("Climate", if (c.ac) "A/C" else null, if (c.auto) "Auto" else null).joinToString(" · "), color = l.soft, fontSize = 13.sp)
                    Row(verticalAlignment = Alignment.Bottom) {
                        FxNumber(c?.let { if (!it.on) "Off" else it.left.ifBlank { "On" } } ?: "—", 30.sp)
                        Text(c?.takeIf { it.on }?.let { listOfNotNull(if (it.fan > 0) " fan ${it.fan}" else null, it.blowing.lowercase().ifEmpty { null }).joinToString(" · ") } ?: "", color = l.soft, fontSize = 13.sp, modifier = Modifier.padding(bottom = 5.dp))
                    }
                }
            }
        }
        // this trip and the codes in one line
        Glass(Modifier.fillMaxWidth(), pad = 14) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("This trip", color = l.soft, fontSize = 13.sp, modifier = Modifier.weight(1f))
                Text("%.1f mi".format(trip.miles), color = l.text, fontSize = 16.sp, modifier = Modifier.weight(1f))
                Text(trip.mpg?.let { "%.1f mpg".format(it) } ?: "— mpg", color = l.text, fontSize = 16.sp, modifier = Modifier.weight(1f))
                Text(when { codes == null -> "Codes not read yet"; codes!!.isEmpty() -> "No trouble codes"; else -> "${codes!!.size} trouble code${if (codes!!.size == 1) "" else "s"}" }, color = when { codes == null -> l.muted; codes!!.isEmpty() -> fx.good; else -> fx.warn }, fontSize = 14.sp)
            }
        }
    }
}

/** Board 3's radar: rings, a sweep and a dot for each code, the count in the middle (no animation: nothing runs at rest). */
@Composable
fun CodeRadar(count: Int?, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val fx = l.fx ?: return
    val hot = (count ?: 0) > 0
    val tone = if (hot) fx.warn else fx.good
    Box(modifier.fillMaxWidth().height(300.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val c = Offset(size.width / 2, size.height / 2)
            val r = size.minDimension * 0.46f
            for (k in 1..3) drawCircle(fx.glow2.copy(alpha = 0.12f + k * 0.02f), r * k / 3f, c, style = Stroke(2f))
            drawArc(Brush.sweepGradient(listOf(Color.Transparent, tone.copy(alpha = 0.5f)), c), -70f, 70f, true, topLeft = Offset(c.x - r, c.y - r), size = Size(r * 2, r * 2))
            repeat((count ?: 0).coerceAtMost(8)) { k ->
                val a = Math.toRadians(-50.0 + k * 37.0); val d = r * (0.55f + (k % 3) * 0.15f)
                drawCircle(tone, 10f, Offset(c.x + d * cos(a).toFloat(), c.y + d * sin(a).toFloat()))
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            FxNumber(count?.toString() ?: "—", 84.sp)
            Text(when { count == null -> "not read yet"; count == 1 -> "trouble code"; else -> "trouble codes" }, color = if (count == null) l.muted else tone, fontSize = 15.sp)
        }
    }
}
