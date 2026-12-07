package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.Dot
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.Warning
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.data.shownMph
import dev.hearthos.truck.ui.Bar
import dev.hearthos.truck.ui.BigValue
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Gap
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import dev.hearthos.truck.warnings
import kotlin.math.roundToInt

fun n0(v: Double?): String? = v?.let { "%,d".format(it.roundToInt()) }
fun n1(v: Double?): String? = v?.let { "%.1f".format(it) }

/** A reading's line under its number: Normal, Hot, Not read yet. */
@Composable
fun stateLine(v: Double?, warnAt: Double?, low: Boolean = false, normal: String = "Normal", warmAt: Double? = null) {
    val l = LocalLook.current
    when {
        v == null -> Label("Not read yet")
        warnAt != null && (if (low) v < warnAt else v >= warnAt) -> Label(if (low) "Low" else "Hot · rising", l.danger)
        warmAt != null && v >= warmAt -> Label("Warm", l.warn)
        else -> Label(normal, l.good)
    }
}

@Composable
fun Tile(name: String, value: String?, unit: String, modifier: Modifier, hot: Boolean = false, line: @Composable () -> Unit) {
    val l = LocalLook.current
    Card(modifier, border = if (hot) l.danger.copy(alpha = 0.6f) else null) {
        Label(name)
        Gap(4)
        BigValue(value, unit, 24.sp, if (hot) l.danger else null)
        Gap(3)
        line()
    }
}

/** The speedometer arc: the share of 0–100 mph filled in ember. */
fun DrawScope.speedArc(share: Float, track: Color, fill: Color) {
    val stroke = Stroke(10.dp.toPx(), cap = StrokeCap.Round)
    val d = minOf(size.width, size.height * 1.15f) - 30.dp.toPx()
    val tl = Offset((size.width - d) / 2, 18.dp.toPx())
    drawArc(track, 135f, 270f, false, tl, Size(d, d), style = stroke)
    if (share > 0f) drawArc(fill, 135f, 270f * share.coerceIn(0f, 1f), false, tl, Size(d, d), style = stroke)
}

/** The warning banner across the top (board 7): what's wrong, what to do, Got it. */
@Composable
fun WarningBanner(w: Warning, onGotIt: () -> Unit) {
    val l = LocalLook.current
    Card(Modifier.fillMaxWidth(), border = l.danger.copy(alpha = 0.6f), fill = l.danger.copy(alpha = 0.12f)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.width(36.dp).height(36.dp), contentAlignment = Alignment.Center) {
                Canvas(Modifier.fillMaxSize()) { drawCircle(l.danger) }
                Text("!", color = l.ink, fontWeight = FontWeight.Bold, fontSize = 18.sp)
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Words(w.title, 16.sp, weight = FontWeight.SemiBold)
                Label(w.about, l.soft, 13.sp)
            }
            Spacer(Modifier.width(8.dp))
            Pill("Got it", onClick = onGotIt)
        }
    }
}

/** The truck from the side (board 1): doors shut or open, tire pressures under the wheels, lights. */
@Composable
fun TruckSide(r: Readings, paint: Color, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    Canvas(modifier) {
        val sx = size.width / 540f
        val sy = size.height / 132f
        fun p(x: Float, y: Float) = Offset(x * sx, y * sy)
        val body = paint.copy(alpha = 0.9f)
        val cab = Path().apply { moveTo(28 * sx, 92 * sy); lineTo(28 * sx, 58 * sy); quadraticTo(28 * sx, 50 * sy, 36 * sx, 49 * sy); lineTo(150 * sx, 44 * sy); lineTo(182 * sx, 10 * sy); quadraticTo(186 * sx, 6 * sy, 194 * sx, 6 * sy); lineTo(322 * sx, 6 * sy); quadraticTo(330 * sx, 6 * sy, 332 * sx, 14 * sy); lineTo(338 * sx, 44 * sy); lineTo(338 * sx, 92 * sy); close() }
        drawPath(cab, body); drawPath(cab, l.line, style = Stroke(2f))
        val bed = Path().apply { moveTo(344 * sx, 40 * sy); lineTo(518 * sx, 40 * sy); lineTo(518 * sx, 92 * sy); lineTo(344 * sx, 92 * sy); close() }
        drawPath(bed, body); drawPath(bed, l.line, style = Stroke(2f))
        val glass = Color(0xFF141210)
        drawPath(Path().apply { moveTo(192 * sx, 14 * sy); lineTo(248 * sx, 14 * sy); lineTo(248 * sx, 42 * sy); lineTo(164 * sx, 44 * sy); close() }, glass)
        drawPath(Path().apply { moveTo(256 * sx, 14 * sy); lineTo(318 * sx, 14 * sy); lineTo(328 * sx, 42 * sy); lineTo(256 * sx, 42 * sy); close() }, glass)
        drawLine(l.line, p(252f, 8f), p(252f, 90f), 2f)
        // Open doors stand out.
        if (r.doors[Door.FrontLeft] == true || r.doors[Door.FrontRight] == true) drawRect(l.warn.copy(alpha = 0.35f), p(160f, 44f), Size(90 * sx, 46 * sy))
        if (r.doors[Door.RearLeft] == true || r.doors[Door.RearRight] == true) drawRect(l.warn.copy(alpha = 0.35f), p(254f, 44f), Size(82 * sx, 46 * sy))
        if (r.tailgateOpen == true) drawRect(l.warn.copy(alpha = 0.6f), p(512f, 40f), Size(8 * sx, 52 * sy))
        drawRect(l.flame.copy(alpha = if (r.lowBeams == true) 1f else 0.5f), p(28f, 56f), Size(16 * sx, 10 * sy))
        drawRect(l.danger.copy(alpha = 0.8f), p(508f, 50f), Size(10 * sx, 16 * sy))
        for (x in listOf(104f, 440f)) {
            drawCircle(l.bg, 24 * sy, p(x, 94f)); drawCircle(l.line, 24 * sy, p(x, 94f), style = Stroke(6f * sy)); drawCircle(l.panel3, 9 * sy, p(x, 94f))
        }
    }
}

@Composable
fun GaugesPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    val trailer by app.logbook.activeTrailer.collectAsState()
    val codes by app.codes.collectAsState()
    val warns = warnings(r, s, trailer.isNotEmpty())
    var dismissed by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(setOf<String>()) }
    if (l.fx != null) {
        dev.hearthos.truck.ui.FutureDrive(app, s.warnCoolantF, s.warnTransF, s.warnOilPsi, s.tankGal, trailer.isNotEmpty(), s.speedFrom) {
            warns.firstOrNull { it.key !in dismissed }?.let { w -> WarningBanner(w) { dismissed = dismissed + w.key } }
        }
        return
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        warns.firstOrNull { it.key !in dismissed }?.let { w -> WarningBanner(w) { dismissed = dismissed + w.key } }
        Cols {
            Card(Modifier.weight(1.3f).height(214.dp)) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    val shown = r.shownMph(s.speedFrom)
                    Canvas(Modifier.fillMaxSize()) { speedArc(((shown ?: 0.0) / 100.0).toFloat(), l.panel3, l.ember) }
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(n0(shown) ?: "—", color = l.text, fontSize = 72.sp, fontWeight = FontWeight.Medium)
                        Label("mph", size = 13.sp)
                        // the toggle under the speed: the truck's own speed (like the dash) or the GPS's
                        Row { for ((id, name) in listOf("truck" to "Gauge", "gps" to "GPS")) Pill(name, ember = s.speedFrom == id) { app.settings.change { copy(speedFrom = id) } } }
                        Gap(8)
                        Text(listOfNotNull(r.gear?.let { "D · $it" }, if (trailer.isNotEmpty()) "towing" else null).joinToString(" · ").ifEmpty { if (r.speedMph == null) "Not read yet" else "" }, color = l.flame, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
                    }
                }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Card(Modifier.fillMaxWidth().height(102.dp)) { Label("Engine"); BigValue(n0(r.rpm), "rpm", 30.sp); Gap(8); Bar(r.rpm?.let { (it / 5000).toFloat() }) }
                Card(Modifier.fillMaxWidth().height(102.dp)) {
                    Label("Fuel"); BigValue(n0(r.fuelPct), r.fuelPct?.let { "% · ${(it / 100 * s.tankGal).roundToInt()} gal" } ?: "", 30.sp); Gap(8); Bar(r.fuelPct?.let { (it / 100).toFloat() }, l.soft)
                }
            }
        }
        Cols {
            Tile("Coolant", n0(r.coolantF), "°F", Modifier.weight(1f), hot = (r.coolantF ?: 0.0) >= s.warnCoolantF) { stateLine(r.coolantF, s.warnCoolantF, warmAt = 210.0) }
            Tile("Transmission", n0(r.transF), "°F", Modifier.weight(1f), hot = (r.transF ?: 0.0) >= s.warnTransF) { stateLine(r.transF, s.warnTransF, warmAt = 205.0) }
            Tile("Oil pressure", n0(r.oilPsi), "psi", Modifier.weight(1f)) { stateLine(r.oilPsi, s.warnOilPsi, low = true) }
        }
        Cols {
            Tile("Battery", n1(r.batteryV), "V", Modifier.weight(1f)) { if (r.batteryV == null) Label("Not read yet") else if (r.batteryV!! >= 13.2) Label("Charging", l.good) else Label("Not charging", l.warn) }
            Tile("Oil life", n0(r.oilLifePct), "%", Modifier.weight(1f)) { if (r.oilLifePct == null) Label("Not read yet") else if (r.oilLifePct!! < 40) Label("Change soon", l.warn) else Label("Good", l.good) }
            Tile("Outside", n0(r.outsideF), "°F", Modifier.weight(1f)) { if (r.outsideF == null) Label("Not read yet") else Label(" ") }
        }
        // More from the OBD-II adapter, once it has them
        if (r.loadPct != null || r.oilTempF != null || r.intakeF != null || r.throttlePct != null) Cols {
            Tile("Engine load", n0(r.loadPct), "%", Modifier.weight(1f)) { Bar(r.loadPct?.let { (it / 100).toFloat() }) }
            Tile("Oil temp", n0(r.oilTempF), "°F", Modifier.weight(1f)) { if (r.oilTempF == null) Label("Not read yet") else Label(" ") }
            Tile("Intake air", n0(r.intakeF), "°F", Modifier.weight(1f)) { if (r.intakeF == null) Label("Not read yet") else Label(" ") }
        }
        // The climate control and the turn signals, as the stereo shows them
        if (r.climate != null || !r.turnSignal.isNullOrEmpty()) Card(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Label("Climate")
                    val c = r.climate
                    if (c == null) Label("Not read yet")
                    else if (!c.on) Words("Off", 18.sp, weight = FontWeight.Medium)
                    else {
                        Words(listOf(c.left, c.right).filter { it.isNotBlank() }.distinct().joinToString(" · ").ifEmpty { "On" }, 18.sp, weight = FontWeight.Medium)
                        Label(listOfNotNull(if (c.ac) "A/C" else null, if (c.auto) "Auto" else null, if (c.fan > 0) "Fan ${c.fan}" else null, c.blowing.ifEmpty { null }, if (c.recirculate) "Recirculating" else null, if (c.defrost) "Defrost" else null).joinToString(" · "))
                    }
                }
                when (r.turnSignal) {
                    "left" -> Words("◀ Left signal", 15.sp, color = l.good)
                    "right" -> Words("Right signal ▶", 15.sp, color = l.good)
                    "hazards" -> Words("◀ Hazards ▶", 15.sp, color = l.warn)
                }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth()) {
                Words("Your truck", 14.sp, weight = FontWeight.Medium, modifier = Modifier.weight(1f))
                Label(if (r.doors.isEmpty()) "Doors not read yet" else if (r.anyDoorOpen) "Something's open" else "All doors shut")
            }
            r.parkRear?.takeIf { p -> p.any { it > 0 } }?.let { p -> Label("Rear sensors: something behind (" + p.joinToString(" ") { if (it == 0) "·" else it.toString() } + ", 7 is closest)", l.warn) }
            TruckSide(r, Color(android.graphics.Color.parseColor(s.paint)), Modifier.fillMaxWidth().height(132.dp))
            Row(Modifier.fillMaxWidth()) {
                Label("Front " + listOf(Wheel.FrontLeft, Wheel.FrontRight).joinToString(" / ") { r.tires[it]?.psi?.roundToInt()?.toString() ?: "—" } + " psi", modifier = Modifier.weight(1f))
                Label("Rear " + listOf(Wheel.RearLeft, Wheel.RearRight).joinToString(" / ") { r.tires[it]?.psi?.roundToInt()?.toString() ?: "—" } + " psi")
            }
        }
        val t = app.meter.current()
        Card(Modifier.fillMaxWidth()) {
            Label("This trip"); Gap(6)
            Cols(8) {
                Column(Modifier.weight(1f)) { Label("Miles"); BigValue(n1(t.miles), "", 19.sp) }
                Column(Modifier.weight(1f)) { Label("Average"); BigValue(n1(t.mpg), "mpg", 19.sp) }
                Column(Modifier.weight(1f)) { Label("Fuel used"); BigValue(n1(t.gallons), "gal", 19.sp) }
                Column(Modifier.weight(1f)) { Label("Range"); BigValue(n0(r.fuelPct?.let { pct -> t.mpg?.let { it * pct / 100 * s.tankGal } }), "mi", 19.sp) }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Dot(if (codes == null) l.muted else if (codes!!.isEmpty()) l.good else l.warn)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Words(when { codes == null -> "Trouble codes not read yet"; codes!!.isEmpty() -> "No trouble codes"; else -> "${codes!!.size} trouble code${if (codes!!.size == 1) "" else "s"}" }, 14.sp, weight = FontWeight.Medium)
                    Label(if (codes == null) "Needs the OBD-II adapter or the CAN box" else "Check engine light ${if (codes!!.isEmpty()) "off" else "on"}")
                }
                Pill("Codes", onClick = { go(Page.Codes) })
            }
        }
        Gap(4)
    }
}
