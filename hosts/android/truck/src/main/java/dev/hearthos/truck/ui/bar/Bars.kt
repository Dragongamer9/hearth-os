@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)

package dev.hearthos.truck.ui.bar

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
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
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.LocalStyle
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.delay
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin

/** This truck's climate buttons (the owner, Dec 11: no AUTO, MAX A/C, seats, ECO or outside air): name, lit, what it does. */
fun climateItems(ctl: BarCtl): List<Triple<String, Boolean, () -> Unit>> = listOf(
    Triple("Power", ctl.lit(ClimateKey.Power), { ctl.press(ClimateKey.Power) }),
    Triple("A/C", ctl.lit(ClimateKey.Ac), { ctl.press(ClimateKey.Ac) }),
    Triple("Recirculate", ctl.lit(ClimateKey.Recirculate), { ctl.press(ClimateKey.Recirculate) }),
    Triple("SYNC", ctl.sync, ctl.toggleSync),
) + dev.hearthos.truck.data.AirMode.entries.map { m -> Triple(m.words, ctl.airMode == m, { ctl.air(m) }) } + listOf(
    Triple("MAX defrost", ctl.lit(ClimateKey.MaxDefrost), { ctl.press(ClimateKey.MaxDefrost) }),
    Triple("Rear defrost", ctl.lit(ClimateKey.RearDefrost), { ctl.press(ClimateKey.RearDefrost) }),
)

/** Whether Android's Reduce motion (animations off) is on: the slim bar then snaps instead of growing. */
fun reduceMotion(ctx: android.content.Context): Boolean =
    runCatching { android.provider.Settings.Global.getFloat(ctx.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }.getOrDefault(false)

// ---------------------------------------------------------------- bar 1: curved, with a raised Home

/** Bar 1: icons only, curving up around a big raised Home; a temperature tap fans the climate out of the bar. */
@Composable
fun CurvedBar(ctl: BarCtl, fan: Boolean, setFan0: (Boolean) -> Unit) {
    val l = LocalLook.current
    val overlay = LocalOverlay.current
    val setFan: (Boolean) -> Unit = { if (overlay) ctl.openClimate() else setFan0(it) }
    val home = l.fx?.rpmA ?: l.accent
    Box(Modifier.fillMaxWidth().height(210.dp)) {
        Canvas(Modifier.fillMaxSize()) {
            val k = size.width / 1200f
            val p = Path().apply {
                moveTo(0f, 70f * k); lineTo(450f * k, 70f * k)
                cubicTo(500f * k, 70f * k, 505f * k, 20f * k, 600f * k, 20f * k)
                cubicTo(695f * k, 20f * k, 700f * k, 70f * k, 750f * k, 70f * k)
                lineTo(size.width, 70f * k); lineTo(size.width, size.height); lineTo(0f, size.height); close()
            }
            drawPath(p, Brush.verticalGradient(listOf(mix(l.bg, l.text, 0.08f), mix(l.bg, Color.Black, 0.2f))))
            drawPath(p, l.soft.copy(alpha = 0.25f), style = Stroke(2f * k))
        }
        @Composable fun item(x: Int, w: Int = 92, click: () -> Unit, body: @Composable () -> Unit) =
            Column(Modifier.offset(x.dp, 76.dp).size(w.dp, 100.dp).clip(RoundedCornerShape(20.dp)).clickable(onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) { body() }
        @Composable fun ic(name: String, on: Boolean) = Icon(name, if (on) l.accent else l.soft, 44.dp)
        @Composable fun small(t: String) = Text(t, color = l.soft, fontSize = 15.sp)
        // the left keys share 4…236; with the quick switch's A on, Stock moves into the raised tab, C's Swap takes its place
        val left = listOfNotNull("back", "apps", "recents", if (ctl.quick.swap) "swap" else if (!ctl.quick.bar) "stock" else null)
        val lw = 232 / left.size
        left.forEachIndexed { i, k ->
            when (k) {
                "back" -> item(4 + i * lw, w = lw, click = ctl.back) { ic("back", false) }
                "apps" -> item(4 + i * lw, w = lw, click = ctl.apps) { ic("apps", false) }
                "recents" -> item(4 + i * lw, w = lw, click = ctl.recents) { ic("recents", false) }
                "stock" -> item(4 + i * lw, w = lw, click = ctl.stock) { ic("radio", false) }
                else -> SwapKey(ctl, lw.dp, 100.dp, l.soft, icon = 30.dp, words = false, modifier = Modifier.offset((4 + i * lw).dp, 76.dp))
            }
        }
        // A: Stereo | Maps | Music on the flat part left of the raised Home
        if (ctl.quick.bar) Box(Modifier.offset(14.dp, 0.dp)) { RaisedSwitch(ctl, seg = 130.dp, h = 52.dp, text = 18.sp) }
        Column(Modifier.offset(236.dp, 76.dp).size(110.dp, 100.dp).clip(RoundedCornerShape(20.dp)).tempGesture({ setFan(!fan) }, { ctl.press(ClimateKey.DriverUp) }, { ctl.press(ClimateKey.DriverDown) }), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Text(ctl.driver, color = l.text, fontSize = 40.sp, fontWeight = FontWeight.SemiBold); small("driver")
        }
        item(346, w = 80, click = { ctl.nextAir() }) { ic("facefeet", false) }
        item(426, w = 92, click = { ctl.press(ClimateKey.FanUp) }) { ic("fan", false); small(ctl.fan) }
        Box(Modifier.offset(530.dp, 4.dp).size(140.dp).clip(CircleShape).background(Brush.radialGradient(listOf(mix(home, Color.White, 0.25f), home))).combinedClickable(onLongClick = ctl.stock, onClick = ctl.home), contentAlignment = Alignment.Center) {
            Icon("home", Color.White, 62.dp)
        }
        item(712, click = { ctl.press(ClimateKey.Ac) }) { ic("snow", ctl.lit(ClimateKey.Ac)) }
        item(802, click = { ctl.defrost() }) { ic("defrost", ctl.lit(ClimateKey.FrontDefrost)) }
        item(892, click = { ctl.press(ClimateKey.Recirculate) }) { ic("recirc", ctl.lit(ClimateKey.Recirculate)) }
        Column(Modifier.offset(982.dp, 76.dp).size(110.dp, 100.dp).clip(RoundedCornerShape(20.dp)).tempGesture({ setFan(!fan) }, { ctl.press(ClimateKey.PassengerUp) }, { ctl.press(ClimateKey.PassengerDown) }), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Text(ctl.passenger, color = l.text, fontSize = 40.sp, fontWeight = FontWeight.SemiBold); small("pass.")
        }
        Column(Modifier.offset(1098.dp, 76.dp).size(92.dp, 100.dp).clip(RoundedCornerShape(20.dp)).repeatPress(onPress = { ctl.volStep(1) }), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            ic("vol", false); Text(ctl.volume, color = l.soft, fontSize = 15.sp, modifier = Modifier.clickable(onClick = ctl.mute))
        }
    }
}

/** The climate fanned out of the curved bar: every button on two arcs, the driver temperature with − and + in the middle. */
@Composable
fun CurvedFan(ctl: BarCtl, close: () -> Unit) {
    val l = LocalLook.current
    // outer arc and inner arc, left to right (the mockup's order)
    val all = climateItems(ctl).associateBy { it.first }
    val outer = listOf("Power", "A/C", "Recirculate", "MAX defrost", "Rear defrost", "SYNC").mapNotNull { all[it] }.map { it.copy(first = it.first.replace("Recirculate", "Recirc").replace(" defrost", " def.")) }
    val inner = dev.hearthos.truck.data.AirMode.entries.mapNotNull { all[it.words] }.map { it.copy(first = it.first.replace("Feet + windshield", "Feet+wind").replace("Face + feet", "Face+feet")) }
    Box(Modifier.fillMaxSize().clickable(onClick = close)) {
        Box(Modifier.align(Alignment.BottomCenter).offset(y = (-170).dp).size(1120.dp, 560.dp)) {
            Canvas(Modifier.fillMaxSize()) {
                val c = Offset(size.width / 2, size.height)
                drawArc(mix(l.bg, l.text, 0.1f).copy(alpha = 0.96f), 180f, 180f, true, Offset(0f, 0f), Size(size.width, size.height * 2))
                drawArc(l.accent.copy(alpha = 0.6f), 180f, 180f, false, Offset(0f, 0f), Size(size.width, size.height * 2), style = Stroke(3f))
                drawArc(l.bg, 180f, 180f, true, Offset(c.x - 270f * size.width / 1120f, c.y - 270f * size.width / 1120f), Size(540f * size.width / 1120f, 540f * size.width / 1120f))
            }
            fun place(n: Int, i: Int, radius: Float): Pair<Float, Float> {
                val a = Math.toRadians(180.0 + 180.0 * (i + 0.5) / n)
                return (560f + radius * cos(a).toFloat()) to (560f + radius * sin(a).toFloat())
            }
            (outer.mapIndexed { i, p -> p to place(outer.size, i, 470f) } + inner.mapIndexed { i, p -> p to place(inner.size, i, 355f) }).forEach { (item, xy) ->
                val (name, on, act) = item
                Box(
                    Modifier.offset((xy.first - 55f).dp, (xy.second - 35f).dp).size(110.dp, 70.dp).clip(RoundedCornerShape(35.dp))
                        .background(if (on) l.accent.copy(alpha = 0.18f) else Color.Transparent).border(2.dp, if (on) l.accent else l.soft.copy(alpha = 0.4f), RoundedCornerShape(35.dp))
                        .clickable(onClick = act),
                    contentAlignment = Alignment.Center,
                ) { Text(name, color = if (on) l.accent else l.text, fontSize = 18.sp, maxLines = 1) }
            }
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 20.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(ctl.driver, color = l.text, fontSize = 96.sp, fontWeight = FontWeight.ExtraLight)
                Text("DRIVER" + if (ctl.sync) " · SYNC ON" else "", color = l.soft, fontSize = 24.sp, letterSpacing = 6.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(40.dp)) {
                    Box(Modifier.size(70.dp).repeatPress { ctl.press(ClimateKey.DriverDown) }, contentAlignment = Alignment.Center) { Text("−", color = l.accent, fontSize = 50.sp) }
                    Box(Modifier.size(70.dp).repeatPress { ctl.press(ClimateKey.DriverUp) }, contentAlignment = Alignment.Center) { Text("+", color = l.accent, fontSize = 50.sp) }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- bar 2: the side bar

/** Bar 2: the climate up the right edge; ▲▼ step a temperature, tapping its number opens the panel to its left. */
@Composable
fun SideBar(ctl: BarCtl, nav: Boolean, panel: Boolean, setPanel0: (Boolean) -> Unit) {
    val l = LocalLook.current
    val overlay = LocalOverlay.current
    val setPanel: (Boolean) -> Unit = { if (overlay) ctl.openClimate() else setPanel0(it) }
    val edge = mix(l.bg, l.text, 0.12f)
    Column(Modifier.width(140.dp).fillMaxHeight().background(mix(l.bg, Color.Black, 0.35f)).border(1.dp, edge).padding(vertical = 18.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val bh = if (ctl.quick.bar) 74.dp else 88.dp
        @Composable fun b(icon: String, name: String, on: Boolean, long: (() -> Unit)? = null, click: () -> Unit) =
            Column(Modifier.size(118.dp, bh).clip(RoundedCornerShape(10.dp)).border(1.dp, if (on) l.accent else edge, RoundedCornerShape(10.dp)).combinedClickable(onLongClick = long, onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon(icon, if (on) l.accent else l.soft, 34.dp); Text(name, color = if (on) l.accent else l.soft, fontSize = 14.sp)
            }
        @Composable fun tv(value: String, name: String, up: () -> Unit, down: () -> Unit, plus: Boolean = false, tap: (() -> Unit)? = null) =
            Column(Modifier.width(118.dp).clip(RoundedCornerShape(10.dp)).background(mix(l.bg, l.text, 0.06f)).padding(vertical = 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(if (plus) "＋" else "▲", color = l.soft, fontSize = if (plus) 24.sp else 30.sp, modifier = Modifier.repeatPress(onPress = up))
                Text(value, color = l.text, fontSize = if (plus) 36.sp else 44.sp, fontWeight = FontWeight.Bold, modifier = if (tap != null) Modifier.clickable(onClick = tap) else Modifier)
                Text(name.uppercase(), color = l.soft, fontSize = 14.sp, letterSpacing = 1.4.sp)
                Text(if (plus) "－" else "▼", color = l.soft, fontSize = if (plus) 24.sp else 30.sp, modifier = Modifier.repeatPress(onPress = down))
            }
        // the quick switch: C's Swap is the top key, then A's three tall keys (Stock moves into them; the board's side bar)
        if (ctl.quick.swap) SwapKey(ctl, 118.dp, 96.dp, l.accent, bg = mix(l.bg, l.accent, 0.12f), edge = l.accent, radius = 10.dp, icon = 30.dp, size = 14.sp)
        if (ctl.quick.bar) dev.hearthos.truck.data.QApp.entries.forEach { a ->
            val on = ctl.showing == a
            Column(
                Modifier.size(118.dp, 112.dp).clip(RoundedCornerShape(12.dp)).background(if (on) l.accent else mix(l.bg, l.text, 0.05f)).border(1.dp, if (on) l.accent else edge, RoundedCornerShape(12.dp)).clickable { ctl.pick(a) },
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
            ) {
                val c = if (on) Color(0xFF0A1530) else l.soft
                Row(verticalAlignment = Alignment.CenterVertically) { Icon(a.icon, c, 38.dp); if (a in ctl.marks) FullMark(c, 16.dp) }
                Text(a.label, color = if (on) Color(0xFF0A1530) else l.text, fontSize = 16.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal)
            }
        }
        if (nav) { b("home", "Home", false, ctl.stock, ctl.home); b("back", "Back", false, click = ctl.back); b("apps", "Apps", false, click = ctl.apps); b("recents", "Recents", false, click = ctl.recents) }
        if (!ctl.quick.bar) b("radio", "Stock", false, click = ctl.stock)
        tv(ctl.driver, "Driver", { ctl.press(ClimateKey.DriverUp) }, { ctl.press(ClimateKey.DriverDown) }, tap = { setPanel(!panel) })
        b("power", if (ctl.climate?.on == false) "Off" else "On", ctl.lit(ClimateKey.Power)) { ctl.press(ClimateKey.Power) }
        b("snow", "A/C", ctl.lit(ClimateKey.Ac)) { ctl.press(ClimateKey.Ac) }
        b("defrost", "Defrost", ctl.lit(ClimateKey.FrontDefrost)) { ctl.defrost() }
        b("facefeet", "Air", false) { setPanel(!panel) }
        b("recirc", "Recirc", ctl.lit(ClimateKey.Recirculate)) { ctl.press(ClimateKey.Recirculate) }
        tv(ctl.fan, "Fan", { ctl.press(ClimateKey.FanUp) }, { ctl.press(ClimateKey.FanDown) }, plus = true)
        tv(ctl.passenger, "Pass.", { ctl.press(ClimateKey.PassengerUp) }, { ctl.press(ClimateKey.PassengerDown) }, tap = { setPanel(!panel) })
        Spacer(Modifier.weight(1f))
        tv(ctl.volume, "Vol", { ctl.volStep(1) }, { ctl.volStep(-1) }, plus = true, tap = ctl.mute)
    }
}

/** The side bar's panel: every climate button in a grid of three, and the fan. */
@Composable
fun SidePanel(ctl: BarCtl, modifier: Modifier, close: () -> Unit) {
    val l = LocalLook.current
    val edge = mix(l.bg, l.text, 0.12f)
    Column(modifier.clip(RoundedCornerShape(4.dp)).background(mix(l.bg, Color.Black, 0.2f)).border(1.dp, l.accent, RoundedCornerShape(4.dp)).padding(30.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("CLIMATE · OPENS FROM THE SIDE BAR", color = l.accent, fontSize = 18.sp, letterSpacing = 3.sp, modifier = Modifier.weight(1f))
            Text("✕", color = l.soft, fontSize = 30.sp, modifier = Modifier.clickable(onClick = close).padding(8.dp))
        }
        Spacer(Modifier.height(20.dp))
        climateItems(ctl).chunked(3).forEach { row ->
            Row(Modifier.fillMaxWidth().padding(bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                row.forEach { (name, on, act) ->
                    Box(Modifier.weight(1f).height(110.dp).clip(RoundedCornerShape(4.dp)).background(mix(l.bg, l.text, 0.04f)).border(1.dp, if (on) l.accent else edge, RoundedCornerShape(4.dp)).clickable(onClick = act), contentAlignment = Alignment.Center) {
                        Text(name, color = if (on) l.accent else l.text, fontSize = 23.sp, textAlign = TextAlign.Center)
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        Spacer(Modifier.height(24.dp))
        Text("FAN", color = l.soft, fontSize = 18.sp, letterSpacing = 2.sp)
        Spacer(Modifier.height(16.dp))
        Row(Modifier.fillMaxWidth().height(140.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
            val max = ctl.climate?.fanMax ?: 8
            val f = ctl.climate?.let { if (it.on) it.fan else 0 }
            for (i in 1..max) Box(Modifier.weight(1f).fillMaxHeight(0.28f + 0.72f * i / max).background(if (f != null && i <= f) l.accent else mix(l.bg, l.text, 0.1f)).clickable {
                // tap a step: the fan button pressed until it gets there
                val now = f ?: return@clickable
                repeat(kotlin.math.abs(i - now)) { ctl.press(if (i > now) ClimateKey.FanUp else ClimateKey.FanDown) }
            })
        }
    }
}

// ---------------------------------------------------------------- bar 3: knobs

/** A temperature knob: turned with a finger, each step of the turn presses the truck's own temperature button once. */
@Composable
fun Knob(value: String, name: String, up: () -> Unit, down: () -> Unit, turning: (Int?) -> Unit, light: Boolean) {
    val l = LocalLook.current
    var angle by remember { mutableFloatStateOf(-45f) }
    Box(
        Modifier.size(196.dp).pointerInput(Unit) {
            awaitEachGesture {
                val first = awaitFirstDown()
                val c = Offset(size.width / 2f, size.height / 2f)
                var last = Math.toDegrees(atan2((first.position - c).y.toDouble(), (first.position - c).x.toDouble())).toFloat()
                var acc = 0f; var steps = 0
                turning(0)
                do {
                    val e = awaitPointerEvent()
                    val ch = e.changes.firstOrNull() ?: break
                    if (!ch.pressed) break
                    val now = Math.toDegrees(atan2((ch.position - c).y.toDouble(), (ch.position - c).x.toDouble())).toFloat()
                    var d = now - last; if (d > 180) d -= 360; if (d < -180) d += 360
                    last = now; acc += d; angle += d
                    while (acc >= 18f) { up(); steps++; acc -= 18f; turning(steps) }
                    while (acc <= -18f) { down(); steps--; acc += 18f; turning(steps) }
                    ch.consume()
                } while (true)
                turning(null)
            }
        },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            drawArc(Brush.sweepGradient(listOf(Color(0xFF2A6DF4), Color(0xFFE63B2E), Color(0xFF333333), Color(0xFF2A6DF4)), center), 135f, 270f, false, Offset(7f, 7f), Size(size.width - 14f, size.height - 14f), style = Stroke(14f))
            drawCircle(Brush.radialGradient(listOf(Color(0xFF2B2B2B), Color(0xFF0C0C0C)), center = Offset(size.width * 0.4f, size.height * 0.3f), radius = size.width / 2), size.width / 2 - 14f)
            val a = Math.toRadians(angle.toDouble() - 90)
            val rr = size.width / 2 - 14f
            drawCircle(Color(0xFF111111), 16f, Offset(center.x + rr * cos(a).toFloat(), center.y + rr * sin(a).toFloat()))
            drawCircle(Color.White, 12f, Offset(center.x + rr * cos(a).toFloat(), center.y + rr * sin(a).toFloat()))
        }
        Column(Modifier.align(Alignment.Center), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(value, color = Color(0xFFF3EFE6), fontSize = 54.sp, fontWeight = FontWeight.Black)
            Text(name.uppercase(), color = Color(0xFFAAAAAA), fontSize = 15.sp, letterSpacing = 2.sp)
        }
    }
}

/** Bar 3: split, with temperature knobs at each end; the climate buttons and fan, then Home, Back, Apps and volume. */
@Composable
fun KnobsBar(ctl: BarCtl, turning: (String, Int?) -> Unit) {
    val l = LocalLook.current
    val on = l.accent
    Box(Modifier.fillMaxWidth().height(240.dp).background(if (l.light) Color(0xFF111111) else mix(l.bg, Color.Black, 0.45f))) {
        Box(Modifier.offset(24.dp, 22.dp)) { Knob(ctl.driver, "Driver", { ctl.press(ClimateKey.DriverUp) }, { ctl.press(ClimateKey.DriverDown) }, { turning("Driver", it) }, l.light) }
        @Composable fun s(x: Int, y: Int, icon: String, name: String, lit: Boolean, click: () -> Unit) =
            Column(Modifier.offset(x.dp, y.dp).size(92.dp, 84.dp).clip(RoundedCornerShape(16.dp)).background(if (lit) on else Color.Transparent).clickable(onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon(icon, if (lit) Color.White else Color(0xFFAAAAAA), 36.dp); Text(name, color = if (lit) Color.White else Color(0xFFAAAAAA), fontSize = 15.sp)
            }
        s(240, 30, "snow", "A/C", ctl.lit(ClimateKey.Ac)) { ctl.press(ClimateKey.Ac) }
        s(340, 30, "defrost", "Defrost", ctl.lit(ClimateKey.FrontDefrost)) { ctl.defrost() }
        s(440, 30, "recirc", "Recirc", ctl.lit(ClimateKey.Recirculate)) { ctl.press(ClimateKey.Recirculate) }
        s(240, 132, "facefeet", "Air", false) { ctl.nextAir() }
        @Composable fun step(x: Int, w: Int, value: String, name: String, down: () -> Unit, up: () -> Unit, tap: (() -> Unit)? = null) =
            Row(Modifier.offset(x.dp, 132.dp).size(w.dp, 84.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceEvenly) {
                Text("‹", color = Color(0xFFF3EFE6), fontSize = 30.sp, modifier = Modifier.repeatPress(onPress = down).padding(10.dp))
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = if (tap != null) Modifier.clickable(onClick = tap) else Modifier) {
                    Text(value, color = Color(0xFFF3EFE6), fontSize = 34.sp, fontWeight = FontWeight.Black); Text(name, color = Color(0xFFAAAAAA), fontSize = 15.sp)
                }
                Text("›", color = Color(0xFFF3EFE6), fontSize = 30.sp, modifier = Modifier.repeatPress(onPress = up).padding(10.dp))
            }
        step(340, 192, ctl.fan, "fan", { ctl.press(ClimateKey.FanDown) }, { ctl.press(ClimateKey.FanUp) })
        Box(Modifier.offset(556.dp, 30.dp).size(2.dp, 180.dp).background(Color(0xFF333333)))
        @Composable fun n(x: Int, icon: String, name: String, long: (() -> Unit)? = null, click: () -> Unit) =
            Column(Modifier.offset(x.dp, 30.dp).size(78.dp, 84.dp).clip(RoundedCornerShape(16.dp)).combinedClickable(onLongClick = long, onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon(icon, Color(0xFFF3EFE6), 44.dp); Text(name, color = Color(0xFFF3EFE6), fontSize = 15.sp)
            }
        // with the quick switch's A on, Stock moves into the raised tab over the bar; C's Swap key takes its place
        val keys = listOfNotNull("home", if (ctl.quick.swap) "swap" else if (!ctl.quick.bar) "stock" else null, "back", "apps", "recents")
        keys.forEachIndexed { i, k ->
            val x = 578 + i * 80
            when (k) {
                "home" -> n(x, "home", "Home", ctl.stock, ctl.home)
                "stock" -> n(x, "radio", "Stock", click = ctl.stock)
                "back" -> n(x, "back", "Back", click = ctl.back)
                "apps" -> n(x, "apps", "Apps", click = ctl.apps)
                "recents" -> n(x, "recents", "Recents", click = ctl.recents)
                else -> SwapKey(ctl, 78.dp, 84.dp, Color(0xFFF3EFE6), radius = 16.dp, icon = 30.dp, size = 13.sp, modifier = Modifier.offset(x.dp, 30.dp))
            }
        }
        step(580, 284, ctl.volume, "vol", { ctl.volStep(-1) }, { ctl.volStep(1) }, ctl.mute)
        Box(Modifier.offset(980.dp, 22.dp)) { Knob(ctl.passenger, "Passenger", { ctl.press(ClimateKey.PassengerUp) }, { ctl.press(ClimateKey.PassengerDown) }, { turning("Passenger", it) }, l.light) }
    }
}

/** What a knob shows while it's turned: the temperature, whose, and how many steps ("↓ 3"). */
@Composable
fun KnobPopup(which: String, steps: Int, value: String, left: Boolean) {
    Box(Modifier.fillMaxSize(), contentAlignment = if (left) Alignment.BottomStart else Alignment.BottomEnd) {
        Column(Modifier.padding(start = 40.dp, end = 40.dp, bottom = 100.dp).size(260.dp, 240.dp).clip(RoundedCornerShape(22.dp)).background(Color(0xFF111111)), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Text(value, color = Color(0xFFF3EFE6), fontSize = 96.sp, fontWeight = FontWeight.Black)
            Text("${which.uppercase()} · ${if (steps < 0) "↓" else "↑"} ${kotlin.math.abs(steps)}", color = Color(0xFFAAAAAA), fontSize = 22.sp, letterSpacing = 3.sp)
        }
    }
}

// ---------------------------------------------------------------- bar 4: floating pill and climate tab

/** Bar 4: a floating pill (Back, Home, Apps, volume) with the climate as a tab on top; swipe the tab up (or tap it) for the sheet. */
@Composable
fun PillBar(ctl: BarCtl, sheet: Boolean, setSheet0: (Boolean) -> Unit) {
    val l = LocalLook.current
    val overlay = LocalOverlay.current
    val setSheet: (Boolean) -> Unit = { if (overlay) ctl.openClimate() else setSheet0(it) }
    val cyan = l.fx?.glow ?: l.accent
    val pink = l.accent
    val mono = if (l.fx?.mono == true) FontFamily.Monospace else null
    Box(Modifier.fillMaxWidth().height(245.dp)) {
        // A: Stereo | Maps | Music beside the climate tab, top left
        if (ctl.quick.bar) Box(Modifier.offset(6.dp, 4.dp)) { RaisedSwitch(ctl, seg = 96.dp, h = 62.dp, stacked = true, text = 18.sp) }
        Row(
            Modifier.offset(320.dp, 0.dp).size(560.dp, 78.dp).clip(RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp, bottomStart = 10.dp, bottomEnd = 10.dp)).background(l.bg.copy(alpha = 0.9f))
                .border(2.dp, pink, RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp, bottomStart = 10.dp, bottomEnd = 10.dp))
                .pointerInput(sheet) { detectVerticalDragGestures { _, dy -> if (dy < -8) setSheet(true); if (dy > 8) setSheet(false) } }.clickable { setSheet(!sheet) },
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceAround,
        ) {
            Text(if (sheet) "▼" else "▲", color = Color(0xFFFFE14D), fontSize = 30.sp, fontFamily = mono)
            Text(ctl.driver, color = l.text, fontSize = 30.sp, fontFamily = mono)
            Text("A/C", color = if (ctl.lit(ClimateKey.Ac)) cyan else l.muted, fontSize = 30.sp, fontFamily = mono)
            Text("DEF", color = if (ctl.lit(ClimateKey.FrontDefrost)) cyan else l.muted, fontSize = 30.sp, fontFamily = mono)
            Text("FAN ${ctl.fan}", color = l.text, fontSize = 30.sp, fontFamily = mono)
            Text(ctl.passenger, color = l.text, fontSize = 30.sp, fontFamily = mono)
        }
        Row(
            Modifier.offset(170.dp, 85.dp).size(860.dp, 120.dp).clip(RoundedCornerShape(60.dp)).background(l.bg.copy(alpha = 0.9f)).border(2.dp, cyan, RoundedCornerShape(60.dp)).padding(horizontal = 30.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceAround,
        ) {
            Box(Modifier.size(80.dp).clickable(onClick = ctl.back), contentAlignment = Alignment.Center) { Icon("back", cyan, 44.dp) }
            Box(Modifier.size(96.dp).clip(CircleShape).border(3.dp, pink, CircleShape).combinedClickable(onLongClick = ctl.stock, onClick = ctl.home), contentAlignment = Alignment.Center) { Icon("home", pink, 44.dp) }
            // with the quick switch's A on, Stock moves into the switch at the top left; C's Swap takes its place
            if (ctl.quick.swap) SwapKey(ctl, 80.dp, 100.dp, cyan, icon = 36.dp, words = false)
            else if (!ctl.quick.bar) Box(Modifier.size(80.dp).clickable(onClick = ctl.stock), contentAlignment = Alignment.Center) { Icon("radio", cyan, 44.dp) }
            Box(Modifier.size(80.dp).clickable(onClick = ctl.apps), contentAlignment = Alignment.Center) { Icon("apps", cyan, 44.dp) }
            Box(Modifier.size(80.dp).clickable(onClick = ctl.recents), contentAlignment = Alignment.Center) { Icon("recents", cyan, 44.dp) }
            Box(Modifier.size(2.dp, 60.dp).background(cyan))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("‹", color = Color(0xFFFFE14D), fontSize = 30.sp, modifier = Modifier.repeatPress { ctl.volStep(-1) }.padding(14.dp))
                Text("VOL ${ctl.volume}", color = Color(0xFFFFE14D), fontSize = 34.sp, fontFamily = mono, modifier = Modifier.clickable(onClick = ctl.mute))
                Text("›", color = Color(0xFFFFE14D), fontSize = 30.sp, modifier = Modifier.repeatPress { ctl.volStep(1) }.padding(14.dp))
            }
        }
    }
}

/** The pill's climate sheet: both temperatures with [−] [+], SYNC, every button as [X] / [ ], the fan. */
@Composable
fun PillSheet(ctl: BarCtl, modifier: Modifier, close: () -> Unit) {
    val l = LocalLook.current
    val cyan = l.fx?.glow ?: l.accent
    val yellow = Color(0xFFFFE14D)
    val mono = FontFamily.Monospace
    Column(modifier.background(l.bg.copy(alpha = 0.96f)).border(2.dp, l.accent).pointerInput(Unit) { detectVerticalDragGestures { _, dy -> if (dy > 10) close() } }.padding(30.dp)) {
        Text("> CLIMATE", color = l.accent, fontSize = 34.sp, fontFamily = mono)
        Spacer(Modifier.height(20.dp))
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(ctl.driver, color = yellow, fontSize = 90.sp, fontFamily = mono)
                Row { Text("[−]", color = cyan, fontSize = 40.sp, fontFamily = mono, modifier = Modifier.repeatPress { ctl.press(ClimateKey.DriverDown) }); Spacer(Modifier.width(30.dp)); Text("[+]", color = cyan, fontSize = 40.sp, fontFamily = mono, modifier = Modifier.repeatPress { ctl.press(ClimateKey.DriverUp) }) }
            }
            Text("[SYNC]", color = if (ctl.sync) cyan else l.muted, fontSize = 30.sp, fontFamily = mono, modifier = Modifier.clickable(onClick = ctl.toggleSync))
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.End) {
                Text(ctl.passenger, color = yellow, fontSize = 90.sp, fontFamily = mono)
                Row { Text("[−]", color = cyan, fontSize = 40.sp, fontFamily = mono, modifier = Modifier.repeatPress { ctl.press(ClimateKey.PassengerDown) }); Spacer(Modifier.width(30.dp)); Text("[+]", color = cyan, fontSize = 40.sp, fontFamily = mono, modifier = Modifier.repeatPress { ctl.press(ClimateKey.PassengerUp) }) }
            }
        }
        Spacer(Modifier.height(30.dp))
        climateItems(ctl).filter { it.first != "SYNC" }.chunked(4).forEach { row ->
            Row(Modifier.fillMaxWidth().padding(vertical = 12.dp)) {
                row.forEach { (name, on, act) ->
                    Text((if (on) "[X] " else "[ ] ") + name.uppercase().replace("FEET + WINDSHIELD", "FEET+WIND").replace("FACE + FEET", "FACE+FEET").replace("RECIRCULATE", "RECIRC").replace(" DEFROST", " DEF"), color = if (on) yellow else l.text, fontSize = 24.sp, fontFamily = mono, maxLines = 1, modifier = Modifier.weight(1f).clickable(onClick = act))
                }
            }
        }
        Spacer(Modifier.height(16.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("FAN ", color = cyan, fontSize = 28.sp, fontFamily = mono)
            Text("[−] ", color = cyan, fontSize = 28.sp, fontFamily = mono, modifier = Modifier.repeatPress { ctl.press(ClimateKey.FanDown) })
            val max = ctl.climate?.fanMax ?: 8; val f = ctl.climate?.let { if (it.on) it.fan else 0 } ?: 0
            Text("▮".repeat(f) + "▯".repeat((max - f).coerceAtLeast(0)), color = yellow, fontSize = 28.sp, fontFamily = mono)
            Text(" [+]", color = cyan, fontSize = 28.sp, fontFamily = mono, modifier = Modifier.repeatPress { ctl.press(ClimateKey.FanUp) })
        }
    }
}

// ---------------------------------------------------------------- bar 5: slim while driving

/**
 * Bar 5: while the truck moves it's one slim line that reads out the climate and volume; touched, it grows into
 * big glove-friendly buttons and slims again after 5 seconds untouched. Parked, it stays big. Reduce motion: it snaps.
 */
@Composable
fun SlimBar(ctl: BarCtl) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    var touchedAt by remember { mutableLongStateOf(0L) }
    var tick by remember { mutableIntStateOf(0) }
    val recent = remember(touchedAt, tick) { System.currentTimeMillis() - touchedAt < 5000 }
    val big = !ctl.moving || recent
    LaunchedEffect(touchedAt) { if (touchedAt > 0) { delay(5100); tick++ } }
    val snapIt = reduceMotion(ctx)
    val h by animateDpAsState(if (big) 300.dp else 96.dp, if (snapIt) snap() else tween(250), label = "slim")
    val orange = l.accent
    val cream = Color(0xFFF1E8D0)
    val metal = Brush.verticalGradient(listOf(Color(0xFF5A5E64), Color(0xFF3B3E43), Color(0xFF2C2E32)))
    Box(Modifier.fillMaxWidth().height(h).background(metal).border(3.dp, Color(0xFF1A1B1D)).pointerInput(Unit) {
        awaitEachGesture { awaitFirstDown(requireUnconsumed = false); touchedAt = System.currentTimeMillis() }
    }) {
        if (!big) Row(Modifier.fillMaxSize().padding(horizontal = 26.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(26.dp)) {
            Box(Modifier.size(80.dp, 10.dp).clip(RoundedCornerShape(5.dp)).background(orange))
            // C's Swap key stays on the slim strip while driving too (every bar has it; tap flips back, hold for the wedges)
            if (ctl.quick.swap) SwapKey(ctl, 140.dp, 76.dp, orange, radius = 12.dp, icon = 26.dp, size = 13.sp)
            Text(ctl.driver, color = cream, fontSize = 30.sp, fontWeight = FontWeight.Bold)
            Text("A/C", color = if (ctl.lit(ClimateKey.Ac)) orange else cream.copy(alpha = 0.5f), fontSize = 30.sp, fontWeight = FontWeight.Bold)
            Text("DEFROST", color = if (ctl.lit(ClimateKey.FrontDefrost)) orange else cream.copy(alpha = 0.5f), fontSize = 30.sp, fontWeight = FontWeight.Bold)
            Text("FAN ${ctl.fan}", color = cream, fontSize = 30.sp, fontWeight = FontWeight.Bold)
            Text(ctl.passenger, color = cream, fontSize = 30.sp, fontWeight = FontWeight.Bold)
            Spacer(Modifier.weight(1f))
            Text("VOL ${ctl.volume}", color = cream, fontSize = 30.sp, fontWeight = FontWeight.Bold)
            Text("TOUCH FOR ALL", color = Color(0xFFD9CFB5), fontSize = 22.sp, fontWeight = FontWeight.Bold)
        } else Column(Modifier.fillMaxSize().padding(horizontal = 26.dp, vertical = 20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                RugKey(200, 110, click = null, hold = ctl.openClimate) { Text("DRIVER", color = Color(0xFFD9CFB5), fontSize = 20.sp, letterSpacing = 2.sp); Text(ctl.driver, color = cream, fontSize = 52.sp, fontWeight = FontWeight.Bold) }
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { RugKey(90, 50, repeat = { ctl.press(ClimateKey.DriverUp) }) { Text("▲", color = cream, fontSize = 30.sp) }; RugKey(90, 50, repeat = { ctl.press(ClimateKey.DriverDown) }) { Text("▼", color = cream, fontSize = 30.sp) } }
                RugKey(130, 110, click = { ctl.press(ClimateKey.Ac) }) { Icon("snow", if (ctl.lit(ClimateKey.Ac)) orange else cream, 44.dp); Text("A/C", color = if (ctl.lit(ClimateKey.Ac)) orange else cream, fontSize = 20.sp) }
                RugKey(130, 110, click = { ctl.defrost() }) { Icon("defrost", if (ctl.lit(ClimateKey.FrontDefrost)) orange else cream, 44.dp); Text("DEFROST", color = if (ctl.lit(ClimateKey.FrontDefrost)) orange else cream, fontSize = 20.sp) }
                RugKey(130, 110, click = { ctl.nextAir() }) { Icon("facefeet", cream, 44.dp); Text("AIR", color = cream, fontSize = 20.sp) }
                RugKey(130, 110, click = { ctl.press(ClimateKey.Recirculate) }) { Icon("recirc", if (ctl.lit(ClimateKey.Recirculate)) orange else cream, 44.dp); Text("RECIRC", color = if (ctl.lit(ClimateKey.Recirculate)) orange else cream, fontSize = 20.sp) }
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { RugKey(90, 50, repeat = { ctl.press(ClimateKey.PassengerUp) }) { Text("▲", color = cream, fontSize = 30.sp) }; RugKey(90, 50, repeat = { ctl.press(ClimateKey.PassengerDown) }) { Text("▼", color = cream, fontSize = 30.sp) } }
                RugKey(150, 110, click = null, hold = ctl.openClimate) { Text("PASS.", color = Color(0xFFD9CFB5), fontSize = 20.sp, letterSpacing = 2.sp); Text(ctl.passenger, color = cream, fontSize = 52.sp, fontWeight = FontWeight.Bold) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                RugKey(116, 110, click = ctl.home, hold = ctl.stock) { Icon("home", orange, 44.dp); Text("HOME", color = cream, fontSize = 20.sp) }
                // with the quick switch's A on, Stock moves into the raised tab; C's Swap takes its place
                if (ctl.quick.swap) RugKey(116, 110) { Box(Modifier.size(116.dp, 110.dp).swapGesture(ctl, LocalOverlay.current), contentAlignment = Alignment.Center) { SwapFace(ctl, orange, 34.dp, size = 16.sp) } }
                else if (!ctl.quick.bar) RugKey(116, 110, click = ctl.stock) { Icon("radio", orange, 44.dp); Text("STOCK", color = cream, fontSize = 20.sp) }
                RugKey(116, 110, click = ctl.back) { Icon("back", orange, 44.dp); Text("BACK", color = cream, fontSize = 20.sp) }
                RugKey(116, 110, click = ctl.apps) { Icon("apps", orange, 44.dp); Text("APPS", color = cream, fontSize = 20.sp) }
                RugKey(116, 110, click = ctl.recents) { Icon("recents", orange, 44.dp); Text("RECENTS", color = cream, fontSize = 20.sp) }
                RugKey(250, 110) { Text("FAN", color = Color(0xFFD9CFB5), fontSize = 20.sp, letterSpacing = 2.sp); RugStep(ctl.fan, { ctl.press(ClimateKey.FanDown) }, { ctl.press(ClimateKey.FanUp) }) }
                RugKey(250, 110) { Text("VOLUME", color = Color(0xFFD9CFB5), fontSize = 20.sp, letterSpacing = 2.sp); RugStep(ctl.volume, { ctl.volStep(-1) }, { ctl.volStep(1) }, ctl.mute) }
            }
        }
    }
}

@Composable
private fun RugStep(value: String, down: () -> Unit, up: () -> Unit, tap: (() -> Unit)? = null) {
    val cream = Color(0xFFF1E8D0)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
        Text("‹", color = cream, fontSize = 44.sp, fontWeight = FontWeight.Bold, modifier = Modifier.repeatPress(onPress = down))
        Text(value, color = cream, fontSize = 44.sp, fontWeight = FontWeight.Bold, modifier = if (tap != null) Modifier.clickable(onClick = tap) else Modifier)
        Text("›", color = cream, fontSize = 44.sp, fontWeight = FontWeight.Bold, modifier = Modifier.repeatPress(onPress = up))
    }
}

/** A rugged rubber key (the slim bar grown, Rugged's tiles). */
@Composable
fun RugKey(w: Int, h: Int, click: (() -> Unit)? = null, hold: (() -> Unit)? = null, repeat: (() -> Unit)? = null, content: @Composable () -> Unit) {
    var m = Modifier.size(w.dp, h.dp).clip(RoundedCornerShape(16.dp)).background(Brush.verticalGradient(listOf(Color(0xFF26282B), Color(0xFF141517))))
    if (click != null) m = m.clickable(onClick = click)
    if (repeat != null) m = m.repeatPress(onPress = repeat)
    if (hold != null) m = m.pointerInput(Unit) { detectTapGestures(onLongPress = { hold() }) }
    Column(m, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) { content() }
}

/** Where the side bar puts Home, Back and Apps: on it, unless the layout has its own rail (Rail). */
@Composable
fun sideNav(): Boolean = LocalStyle.current.layout != Layout.Rail
