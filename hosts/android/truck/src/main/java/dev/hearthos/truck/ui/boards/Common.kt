package dev.hearthos.truck.ui.boards

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape
import kotlinx.coroutines.delay
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Where the truck's readings are coming from, in the top strip's words ("CAN box + OBD"); null when nothing yet. */
fun sourceWords(r: Readings): String? {
    val s = r.from.values.toSet()
    val can = Source.CanBox in s; val obd = Source.Obd in s; val gps = Source.Gps in s
    return when {
        can && obd -> "CAN box + OBD"
        can -> "CAN box"
        obd -> "OBD"
        gps -> "GPS only"
        else -> null
    }
}

/** Opens the Truck data page (every CAN / OBD signal live), from where the readings' source is shown. */
val LocalOpenData = androidx.compose.runtime.staticCompositionLocalOf<(() -> Unit)?> { null }

/** The time now, ticking (checked every 10 s; nothing runs faster at rest). */
@Composable
fun nowMillis(): Long {
    var t by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) { while (true) { delay(10_000); t = System.currentTimeMillis() } }
    return t
}

fun clock(t: Long, pattern: String = "h:mm"): String = SimpleDateFormat(pattern, Locale.US).format(Date(t))

/** A turn signal arrow: dim when off, lit (and glowing) when it blinks that way. */
@Composable
fun SignalArrow(left: Boolean, on: Boolean, color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier.size(58.dp, 40.dp)) {
        val w = size.width; val h = size.height
        val c = color.copy(alpha = if (on) 1f else 0.18f)
        val p = Path().apply {
            if (left) { moveTo(0f, h / 2); lineTo(w * 0.45f, 0f); lineTo(w * 0.45f, h * 0.3f); lineTo(w, h * 0.3f); lineTo(w, h * 0.7f); lineTo(w * 0.45f, h * 0.7f); lineTo(w * 0.45f, h); close() }
            else { moveTo(w, h / 2); lineTo(w * 0.55f, 0f); lineTo(w * 0.55f, h * 0.3f); lineTo(0f, h * 0.3f); lineTo(0f, h * 0.7f); lineTo(w * 0.55f, h * 0.7f); lineTo(w * 0.55f, h); close() }
        }
        if (on) drawCircle(Brush.radialGradient(listOf(color.copy(alpha = 0.35f), Color.Transparent), Offset(w / 2, h / 2), w * 0.7f), w * 0.7f, Offset(w / 2, h / 2))
        drawPath(p, c)
    }
}

/** A pill in the top strip. */
@Composable
fun StripPill(modifier: Modifier = Modifier, lit: Boolean = false, onClick: (() -> Unit)? = null, content: @Composable () -> Unit) {
    val l = LocalLook.current
    val shape = if (l.cut) l.shape(14.dp) else RoundedCornerShape(999.dp)
    Row(
        modifier.clip(shape).background((l.fx?.glass ?: l.panel)).border(1.dp, if (lit) l.accent.copy(alpha = 0.6f) else (l.fx?.edge ?: l.line), shape)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).padding(horizontal = 22.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) { content() }
}

@Composable
fun GlowDot(color: Color, size: Dp = 12.dp) {
    Box(Modifier.size(size).clip(RoundedCornerShape(99.dp)).background(color))
}

/**
 * The top strip of the new look (boards 1 and 4): the turn signals at each end (board 1), the time and date, where
 * the readings come from, the outside temperature, and Quick (Quick settings).
 */
@Composable
fun TopStrip(r: Readings, quick: (() -> Unit)?, signals: Boolean = true, outside: Boolean = true) {
    val l = LocalLook.current
    val t = nowMillis()
    Row(Modifier.fillMaxWidth().height(92.dp).padding(horizontal = 40.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
        val sig = r.turnSignal
        if (signals) SignalArrow(true, sig == "left" || sig == "hazards", l.good)
        Text(clock(t), color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Light)
        Text(clock(t, "EEE, MMM d"), color = l.soft, fontSize = 25.sp)
        Spacer(Modifier.weight(1f))
        val src = sourceWords(r)
        StripPill(onClick = LocalOpenData.current) {
            GlowDot(if (src != null) l.good else l.warn)
            Text(src ?: "No truck data yet", color = l.soft, fontSize = 25.sp)
        }
        if (outside) StripPill { Text(r.outsideF?.let { "${it.toInt()} °F outside" } ?: "outside --", color = l.soft, fontSize = 25.sp) }
        if (quick != null) StripPill(lit = !signals, onClick = quick) {
            Icon("gear", if (!signals) l.accent else l.soft, 30.dp)
            Text("Quick", color = if (!signals) l.accent else l.soft, fontSize = 25.sp)
        }
        if (signals) SignalArrow(false, sig == "right" || sig == "hazards", l.good)
    }
}

/** A glass panel of the new look (30-unit corners, the look's edge). */
@Composable
fun GlassPanel(modifier: Modifier = Modifier, radius: Dp = 30.dp, lit: Boolean = false, pad: Dp = 0.dp, content: @Composable ColumnScope.() -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(radius)
    val fill = if (lit) Brush.linearGradient(listOf(l.accent.copy(alpha = 0.20f), (l.fx?.rpmA ?: l.accent).copy(alpha = 0.12f)))
        else androidx.compose.ui.graphics.SolidColor(l.fx?.glass ?: l.panel)
    Column(modifier.clip(shape).background(fill).then(if (lit) Modifier.border(1.5.dp, l.accent.copy(alpha = 0.55f), shape) else Modifier.rim(l, shape)).padding(pad), content = content)
}

/** A glass box (for layering things inside). */
@Composable
fun GlassBox(modifier: Modifier = Modifier, radius: Dp = 30.dp, content: @Composable BoxScope.() -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(radius)
    Box(modifier.clip(shape).background(l.fx?.glass ?: l.panel).rim(l, shape), content = content)
}

/** The new look's switch (84 × 46; the look's light when on). */
@Composable
fun BigSwitch(on: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    val l = LocalLook.current
    Box(
        Modifier.size(84.dp, 46.dp).clip(if (l.cut) RoundedCornerShape(3.dp, 12.dp, 3.dp, 12.dp) else RoundedCornerShape(23.dp))
            .background(if (on) Brush.horizontalGradient(listOf(mix(l.accent, l.bg, 0.3f), l.accent)) else Brush.horizontalGradient(listOf(l.soft.copy(alpha = 0.18f), l.soft.copy(alpha = 0.18f))))
            .clickable(enabled = enabled) { onChange(!on) }.padding(5.dp),
        contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart,
    ) { Box(Modifier.size(36.dp).clip(if (l.cut) RoundedCornerShape(2.dp, 9.dp, 2.dp, 9.dp) else RoundedCornerShape(18.dp)).background(if (on) Color.White else l.soft)) }
}

/** A label in the look's soft color. */
@Composable
fun Lab(text: String, size: TextUnit = 22.sp, color: Color? = null, modifier: Modifier = Modifier) =
    Text(text, color = color ?: LocalLook.current.soft, fontSize = size, modifier = modifier)

/** A big thin number. */
@Composable
fun Big(text: String, size: TextUnit, color: Color? = null, weight: FontWeight = FontWeight.ExtraLight, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    Text(text, color = color ?: l.text, fontSize = size, fontWeight = weight, modifier = modifier, maxLines = 1,
        fontFamily = if (l.fx?.mono == true) androidx.compose.ui.text.font.FontFamily.Monospace else null,
        fontStyle = if (l.fx?.italic == true) androidx.compose.ui.text.font.FontStyle.Italic else null)
}

/** A full-width page card of the new look with a title (Climate, Quick settings, Apps, Style). */
@Composable
fun SheetPage(title: String, sub: (@Composable () -> Unit)? = null, right: (@Composable () -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    val l = LocalLook.current
    GlassPanel(Modifier.padding(horizontal = 16.dp).fillMaxWidth().padding(top = 0.dp), radius = 40.dp, pad = 40.dp) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Text(title, color = l.text, fontSize = 56.sp, fontWeight = FontWeight.Light)
                sub?.let { Spacer(Modifier.height(8.dp)); it() }
            }
            right?.invoke()
        }
        Spacer(Modifier.height(30.dp))
        content()
    }
}

@Composable
fun Gap(h: Dp) = Spacer(Modifier.height(h))

@Composable
fun HGap(w: Dp) = Spacer(Modifier.width(w))
