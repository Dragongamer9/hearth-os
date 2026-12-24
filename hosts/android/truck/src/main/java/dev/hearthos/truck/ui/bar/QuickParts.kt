package dev.hearthos.truck.ui.bar

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.QApp
import dev.hearthos.truck.data.QuickSwitch
import dev.hearthos.truck.data.wedgeAt
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.shape
import kotlin.math.cos
import kotlin.math.sin

/*
 * The quick switch's parts on our bars (docs/mockups/hearth-truck-quick-switch): A's three-way switch (a raised tab, or
 * three tall keys on the side rail), C's Swap key (tap flips back, hold brings up the wedges) and the wedges.
 */

/** The dark words on a lit (accent-filled) part. */
private val ON_TEXT = Color(0xFF0A1530)

/** Lays its content out turned on its side (with `.rotate(-90f)` after it): a pull tab's name reading up the edge. */
fun Modifier.vertical(): Modifier = this.layout { m, _ ->
    val p = m.measure(androidx.compose.ui.unit.Constraints())
    layout(p.height, p.width) { p.place(-(p.width / 2 - p.height / 2), -(p.height / 2 - p.width / 2)) }
}

/** "Opens full screen": the small mark on Stereo and Maps without Shizuku (they can't sit inside the card). */
@Composable
fun FullMark(color: Color, size: Dp = 18.dp, modifier: Modifier = Modifier) = Icon("out", color, size, 2.2f, modifier)

/**
 * A: Stereo | Maps | Music as one raised tab, the one showing lit (the One bar's middle, and over the bars that have no
 * keys of their own for it). A tap goes there (QuickSwitch.kt says where).
 */
@Composable
fun RaisedSwitch(ctl: BarCtl, seg: Dp = 200.dp, h: Dp = 76.dp, stacked: Boolean = false, text: TextUnit = 21.sp) {
    val l = LocalLook.current
    val shape = if (l.cut) l.shape(20.dp) else RoundedCornerShape(h / 2 + 6.dp)
    Row(
        Modifier.clip(shape).background(barBrush(l)).border(1.5.dp, l.fx?.edge ?: l.line, shape).padding(6.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        QApp.entries.forEach { a ->
            val on = ctl.showing == a
            val c = if (on) (if (l.rim != null) l.ink else ON_TEXT) else l.soft
            val m = Modifier.width(seg).height(h).clip(if (l.cut) l.shape(14.dp) else RoundedCornerShape(h / 2)).background(if (on) l.accent else Color.Transparent)
                .pointerInput(a, ctl.pick) { detectTapGestures { ctl.pick(a) } }.semantics { contentDescription = a.label + if (a in ctl.marks) ", opens full screen" else "" }
            if (stacked) Column(m, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Row(verticalAlignment = Alignment.CenterVertically) { Icon(a.icon, c, 30.dp); if (a in ctl.marks) FullMark(c, 16.dp, Modifier.padding(start = 2.dp)) }
                Text(a.label, color = if (on) (if (l.rim != null) l.ink else ON_TEXT) else l.text, fontSize = (text.value - 4).sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
            } else Row(m, horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                Icon(a.icon, c, 34.dp)
                Spacer(Modifier.width(10.dp))
                Text(a.label, color = if (on) (if (l.rim != null) l.ink else ON_TEXT) else l.text, fontSize = text, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
                if (a in ctl.marks) FullMark(c, 18.dp, Modifier.padding(start = 6.dp))
            }
        }
    }
}

/**
 * A bar with A's raised tab over it: the bar keeps its own height under the tab (`lift` above it), the tab overlapping
 * the bar's top edge a little so it reads as one piece. Without A on, just the bar.
 */
@Composable
fun WithRaisedSwitch(ctl: BarCtl, lift: Dp = 64.dp, align: Alignment = Alignment.TopCenter, startPad: Dp = 0.dp, bar: @Composable () -> Unit) {
    if (!ctl.quick.bar) { bar(); return }
    Box(Modifier.fillMaxWidth()) {
        Column(Modifier.fillMaxWidth()) {
            Spacer(Modifier.height(lift))
            bar()
        }
        Box(Modifier.align(align).padding(start = startPad)) { RaisedSwitch(ctl) }
    }
}

/** A: one key of the switch in a bar that has keys of its own (Hard keys, the tabs, the corners, the dock, HVAC). */
fun quickTap(ctl: BarCtl, a: QApp, old: () -> Unit): () -> Unit = if (ctl.quick.bar) ({ ctl.pick(a) }) else old

/** What a bar names the stereo's key: "Stereo" with A on (the boards), "Stock" as before. */
fun stereoName(ctl: BarCtl): String = if (ctl.quick.bar) "Stereo" else "Stock"

/**
 * C: Swap's touch. A tap flips back to the last one; holding brings up the wedges (in Hearth Truck under the finger, so
 * sliding onto one and letting go picks it; over other apps in their own window, where a tap picks).
 */
fun Modifier.swapGesture(ctl: BarCtl, overlay: Boolean): Modifier = composed {
    var origin by remember { mutableStateOf(Offset.Zero) }
    this.onGloballyPositioned { origin = it.positionInRoot() }.pointerInput(ctl.swap, ctl.swapHold, overlay) {
        awaitEachGesture {
            val down = awaitFirstDown()
            var how = 0 // 0 held, 1 lifted (a tap), 2 slid off
            withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) { how = if (waitForUpOrCancellation() != null) 1 else 2 }
            when (how) {
                1 -> ctl.swap()
                0 -> {
                    ctl.swapHold()
                    if (!overlay) {
                        QuickSwitch.finger.value = (origin.x + down.position.x) to (origin.y + down.position.y)
                        while (true) {
                            val e = awaitPointerEvent()
                            val c = e.changes.firstOrNull() ?: break
                            if (!c.pressed) break
                            QuickSwitch.finger.value = (origin.x + c.position.x) to (origin.y + c.position.y)
                            c.consume()
                        }
                        QuickSwitch.finger.value = null
                    }
                }
                else -> {}
            }
        }
    }
}

/** C: what the Swap key shows: ⇄ and where a tap goes ("Swap to" over "Stereo"). */
@Composable
fun SwapFace(ctl: BarCtl, color: Color, icon: Dp = 34.dp, words: Boolean = true, size: TextUnit = 14.sp) {
    val to = ctl.swapTo
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon("swap", color, icon)
            Icon(to.icon, color.copy(alpha = 0.8f), icon * 0.6f)
        }
        if (words) {
            Text("Swap to", color = color.copy(alpha = 0.75f), fontSize = (size.value - 2).sp, maxLines = 1)
            Text(to.label, color = color, fontSize = size, fontWeight = FontWeight.SemiBold, maxLines = 1)
        }
    }
}

/** C: the Swap key as most bars draw it (a rounded key with SwapFace), its own size and colors. */
@Composable
fun SwapKey(ctl: BarCtl, w: Dp, h: Dp, color: Color, bg: Color? = null, edge: Color? = null, radius: Dp = 20.dp, icon: Dp = 34.dp, words: Boolean = true, size: TextUnit = 15.sp, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val overlay = LocalOverlay.current
    val shape = RoundedCornerShape(radius)
    // the board's Swap key stands out: tinted in the look's light, with its edge lit
    Box(
        modifier.size(w, h).clip(shape).background(bg ?: l.accent.copy(alpha = 0.16f)).border(1.5.dp, edge ?: l.accent.copy(alpha = 0.6f), shape)
            .swapGesture(ctl, overlay).semantics { contentDescription = "Swap to ${ctl.swapTo.label}; hold for all three" },
        contentAlignment = Alignment.Center,
    ) { SwapFace(ctl, color, icon, words, size) }
}

// ---------------------------------------------------------------- the wedges

/** Where the wedges' hub sits, down the screen: just over a bottom bar (the board), the middle beside the side rail. */
fun wedgeHubY(side: Boolean): Float = if (side) 0.55f else 0.78f

/** The wedges' sizes (design units): the hub's radius and the wedges' outer radius. */
const val WEDGE_INNER = 120f
const val WEDGE_OUTER = 420f

/**
 * C held: three big wedges over the screen (Stereo, Maps, Music) around a hub that says "let go". `hover` is lit (the
 * one under the finger); Stereo and Maps say "opens full screen" without Shizuku. A tap on a wedge picks it, anywhere
 * else closes them.
 */
@Composable
fun Wedges(centerPx: Offset, hover: QApp?, marks: Set<QApp>, pick: (QApp) -> Unit, close: () -> Unit) {
    val l = LocalLook.current
    val d = LocalDensity.current
    val inner = with(d) { WEDGE_INNER.dp.toPx() }
    val outer = with(d) { WEDGE_OUTER.dp.toPx() }
    Box(
        Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.35f)).pointerInput(centerPx) {
            detectTapGestures { p -> wedgeAt(p.x - centerPx.x, p.y - centerPx.y, inner, outer)?.let(pick) ?: close() }
        },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            QApp.entries.forEachIndexed { i, a ->
                val on = a == hover
                val start = 180f + 60f * i
                drawArc(if (on) l.accent else mix(l.bg, l.accent, 0.18f).copy(alpha = 0.96f), start, 60f, true, centerPx - Offset(outer, outer), Size(outer * 2, outer * 2))
                drawArc(l.accent.copy(alpha = 0.7f), start, 60f, true, centerPx - Offset(outer, outer), Size(outer * 2, outer * 2), style = Stroke(3f))
            }
            drawCircle(l.bg, inner + 8f, centerPx)
            drawCircle(l.accent, inner, centerPx, style = Stroke(4f))
        }
        // each wedge's icon and name, at its middle; the hub
        val dens = d.density
        QApp.entries.forEachIndexed { i, a ->
            val on = a == hover
            val ang = Math.toRadians(210.0 + 60.0 * i)
            val r = (inner + outer) / 2f
            val x = centerPx.x + r * cos(ang).toFloat()
            val y = centerPx.y + r * sin(ang).toFloat()
            val c = if (on) (if (l.rim != null) l.ink else ON_TEXT) else l.text
            Column(Modifier.offset((x / dens - 110f).dp, (y / dens - 70f).dp).size(220.dp, 140.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon(a.icon, c, 64.dp)
                Text(a.long, color = c, fontSize = 28.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                if (a in marks) Text("opens full screen", color = c.copy(alpha = 0.8f), fontSize = 18.sp, maxLines = 1, textAlign = TextAlign.Center)
            }
        }
        Column(Modifier.offset((centerPx.x / dens - 80f).dp, (centerPx.y / dens - 60f).dp).size(160.dp, 120.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Icon("swap", l.text, 48.dp)
            Text("let go", color = l.soft, fontSize = 20.sp)
        }
    }
}

/**
 * C held in Hearth Truck: the wedges over the page and bar, the hub low in the middle of the screen. Sliding onto one and
 * letting go picks it; letting go elsewhere leaves them up for a tap.
 */
@Composable
fun WedgesLayer(ctl: BarCtl) {
    val open by QuickSwitch.wedges.collectAsState()
    if (!open) return
    val finger by QuickSwitch.finger.collectAsState()
    val d = LocalDensity.current
    var origin by remember { mutableStateOf(Offset.Zero) }
    var lastHover by remember { mutableStateOf<QApp?>(null) }
    var seen by remember { mutableStateOf(false) }
    BoxWithConstraints(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }) {
        val center = Offset(constraints.maxWidth / 2f, constraints.maxHeight * wedgeHubY(dev.hearthos.truck.ui.LocalStyle.current.bar == dev.hearthos.truck.data.BarStyle.Side))
        val inner = with(d) { WEDGE_INNER.dp.toPx() }
        val outer = with(d) { WEDGE_OUTER.dp.toPx() }
        val hover = finger?.let { (fx, fy) -> wedgeAt(fx - origin.x - center.x, fy - origin.y - center.y, inner, outer) }
        // the finger lifted over a wedge: that one; elsewhere: they stay up for a tap
        LaunchedEffect(finger) {
            if (finger != null) { seen = true; lastHover = hover }
            else if (seen) {
                seen = false
                lastHover?.let { a -> QuickSwitch.wedges.value = false; ctl.pick(a) }
            }
        }
        Wedges(center, hover ?: QuickSwitch.demoHover, ctl.marks, { a -> QuickSwitch.wedges.value = false; ctl.pick(a) }) { QuickSwitch.wedges.value = false }
    }
}
