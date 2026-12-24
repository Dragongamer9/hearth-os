package dev.hearthos.truck.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.hearthos.truck.ui.pages.spot
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.Constraints

/** The card shape of the look (cut corners for Gaming). */
@Composable
fun cardShape(): Shape {
    val l = LocalLook.current
    return if (l.chamfer) CutCornerShape(12.dp) else l.shape(l.radius.dp)
}

/** A card: the look's panel, its line, its corners. */
@Composable
fun Card(modifier: Modifier = Modifier, border: Color? = null, fill: Color? = null, pad: Int = 14, content: @Composable ColumnScope.() -> Unit) {
    val l = LocalLook.current
    val shape = cardShape()
    Column(
        modifier.clip(shape).background(fill ?: l.fx?.glass ?: l.panel).then(if (border != null) Modifier.border(1.dp, border, shape) else if (l.rim != null) Modifier.rim(l, shape) else Modifier.border(1.dp, l.fx?.edge ?: l.line.copy(alpha = 0.6f), shape)).padding(pad.dp),
        content = content,
    )
}

@Composable
fun Label(text: String, color: Color? = null, size: TextUnit = 12.sp, modifier: Modifier = Modifier) {
    Text(text, color = color ?: LocalLook.current.muted, fontSize = size, modifier = modifier)
}

@Composable
fun Words(text: String, size: TextUnit = 15.sp, color: Color? = null, weight: FontWeight = FontWeight.Normal, modifier: Modifier = Modifier) {
    Text(text, color = color ?: LocalLook.current.text, fontSize = size, fontWeight = weight, modifier = modifier)
}

@Composable
fun Mono(text: String, size: TextUnit = 13.sp, color: Color? = null) {
    Text(text, color = color ?: LocalLook.current.soft, fontSize = size, fontFamily = FontFamily.Monospace)
}

/** A big number with its unit after it ("196 °F"); "—" when it hasn't been read. */
@Composable
fun BigValue(value: String?, unit: String, size: TextUnit = 26.sp, color: Color? = null) {
    val l = LocalLook.current
    Row(verticalAlignment = Alignment.Bottom) {
        Text(value ?: "—", color = color ?: l.text, fontSize = size, fontWeight = FontWeight.Medium)
        if (value != null && unit.isNotEmpty()) {
            Spacer(Modifier.width(5.dp))
            Text(unit, color = l.muted, fontSize = 13.sp, modifier = Modifier.padding(bottom = 3.dp))
        }
    }
}

/** A pill button; greyed (and saying why, in `whyNot`) when it can't be used right now. */
@Composable
fun Pill(text: String, ember: Boolean = false, enabled: Boolean = true, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val l = LocalLook.current
    val fill = when {
        !enabled -> l.panel2.copy(alpha = 0.6f)
        ember -> l.ember
        else -> l.panel2
    }
    val color = when {
        !enabled -> l.muted.copy(alpha = 0.7f)
        ember -> l.ink
        else -> l.text
    }
    val shape = if (l.cut) l.shape(10.dp) else RoundedCornerShape(99.dp)
    Box(
        modifier.clip(shape).background(fill).border(1.dp, if (ember && enabled) fill else l.line.copy(alpha = 0.7f), shape)
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 18.dp, vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = color, fontSize = 14.sp, fontWeight = FontWeight.Medium) }
}

/** A small coloured state ("Normal", "Open", "Found · decoding"). */
@Composable
fun Chip(text: String, color: Color) {
    Box(Modifier.clip(RoundedCornerShape(99.dp)).background(color.copy(alpha = 0.14f)).padding(horizontal = 10.dp, vertical = 4.dp)) {
        Text(text, color = color, fontSize = 12.sp)
    }
}

/** A switch like Hearth's (ember when on). */
@Composable
fun Toggle(on: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    val l = LocalLook.current
    Box(
        Modifier.size(40.dp, 23.dp).clip(if (l.cut) RoundedCornerShape(2.dp, 7.dp, 2.dp, 7.dp) else RoundedCornerShape(99.dp)).background(if (on) l.ember else l.panel3).clickable(enabled = enabled) { onChange(!on) }.padding(3.dp),
        contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart,
    ) { Box(Modifier.size(17.dp).clip(if (l.cut) RoundedCornerShape(1.dp, 5.dp, 1.dp, 5.dp) else RoundedCornerShape(99.dp)).background(if (on) Color.White else l.muted)) }
}

/** A thin bar filled to `share` (0..1). */
@Composable
fun Bar(share: Float?, color: Color? = null) {
    val l = LocalLook.current
    Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(l.panel3)) {
        if (share != null) Box(Modifier.fillMaxWidth(share.coerceIn(0f, 1f)).height(6.dp).clip(RoundedCornerShape(3.dp)).background(color ?: l.ember))
    }
}

/** A setting's row: its name (and a line under it), and its control on the right. */
@Composable
fun Row2(name: String, about: String = "", spot: String? = null, control: @Composable RowScope.() -> Unit) {
    val l = LocalLook.current
    // `spot`: the row's key, so a link can open Settings right here (dev.hearthos.truck.ui.pages.openSettings)
    // a control that would take more than half the row goes under the words instead of squeezing them into a sliver
    androidx.compose.ui.layout.Layout({
        Column { Words(name, 15.sp); if (about.isNotEmpty()) Label(about) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically, content = control)
    }, (if (spot != null) Modifier.spot(spot) else Modifier).fillMaxWidth().padding(vertical = 10.dp)) { (words, ctl), c ->
        val gap = 10.dp.roundToPx()
        val k = ctl.measure(c.copy(minWidth = 0, minHeight = 0))
        val under = k.width > c.maxWidth / 2
        val t = words.measure(c.copy(minWidth = 0, minHeight = 0, maxWidth = if (under || k.width == 0) c.maxWidth else (c.maxWidth - k.width - gap).coerceAtLeast(0)))
        val h = if (under) t.height + gap + k.height else maxOf(t.height, k.height)
        layout(c.maxWidth, h) {
            if (under) { t.place(0, 0); k.place(0, t.height + gap) } else { t.place(0, (h - t.height) / 2); k.place(c.maxWidth - k.width, (h - k.height) / 2) }
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(l.line.copy(alpha = 0.5f)))
}

/** A row of a name and its value on the right. */
@Composable
fun Pair2(name: String, value: String, color: Color? = null) {
    // The name keeps its own width (it's short); a long value wraps on the right instead of squeezing the name.
    val l = LocalLook.current
    Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Words(name, 15.sp, modifier = Modifier.padding(end = 14.dp))
        Text(value, color = color ?: l.soft, fontSize = 14.sp, textAlign = androidx.compose.ui.text.style.TextAlign.End, modifier = Modifier.weight(1f))
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(l.line.copy(alpha = 0.5f)))
}

@Composable
fun Gap(h: Int = 12) = Spacer(Modifier.height(h.dp))

@Composable
fun Cols(gap: Int = 12, content: @Composable RowScope.() -> Unit) = Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap.dp), content = content)

/**
 * A page that always fits the screen, no scrolling (the owner, Dec 6: "everything fits on the screens NO scrolling
 * down to see stuff"; docs/mockups/hearth-truck-fit). The page is laid out at its natural height; when that's taller
 * than the space between the top and the tab bar, everything in it (sizes and text alike) is drawn a little smaller
 * until it fits, and grows back when there's room. Never below half size, so nothing gets unreadable.
 */
@Composable
fun FitPage(gap: Int = 10, content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    val base = androidx.compose.ui.platform.LocalDensity.current
    var scale by androidx.compose.runtime.remember { androidx.compose.runtime.mutableFloatStateOf(1f) }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize().clipToBounds()) {
        val avail = constraints.maxHeight
        androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalDensity provides androidx.compose.ui.unit.Density(base.density * scale, base.fontScale)) {
            // shrinks to fit; on a very short screen (a phone sideways) where half size still doesn't fit, it scrolls
            // instead of cutting the bottom off (red flag 16)
            Column(Modifier.fillMaxSize().verticalScroll(androidx.compose.foundation.rememberScrollState())) {
                Column(
                    Modifier.fillMaxWidth().onSizeChanged { sz ->
                        val h = sz.height
                        if (avail <= 0 || avail == Constraints.Infinity || h <= 0) return@onSizeChanged
                        val next = when {
                            h > avail -> scale * avail / h * 0.99f
                            h < avail * 0.9f && scale < 1f -> minOf(1f, scale * avail / h * 0.99f)
                            else -> scale
                        }.coerceIn(0.5f, 1f)
                        if (kotlin.math.abs(next - scale) > 0.004f) scale = next
                    },
                    verticalArrangement = Arrangement.spacedBy(gap.dp),
                    content = content,
                )
            }
        }
    }
}
