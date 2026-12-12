package dev.hearthos.truck.ui.boards

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.QApp
import dev.hearthos.truck.data.QuickSwitch
import dev.hearthos.truck.data.neighbors
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.bar.FullMark
import dev.hearthos.truck.ui.bar.vertical
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.launch

/*
 * The quick switch's B on the Drive screen (docs/mockups/hearth-truck-quick-switch, b-swipe-pages): the next and last
 * one peeking in at the card's edges (tap one, or swipe in from that edge; a swipe in the middle still pans the map),
 * three named tabs in place of the dots, and Expand: full pages with a slim gauge strip on top.
 */

/** Which page the card opens on: one asked for, the one it was on (Expand and back), else the usual one. */
fun cardStart(asked: QApp?, was: QApp?, usual: Int): Int = asked?.ordinal ?: was?.ordinal ?: usual

/**
 * The card and the quick switch kept together: the page showing is told (the bar's A lights it, Swap flips from it, and
 * it's remembered), and a pick from a bar key, a tab, a peek or a wedge turns the card.
 */
@Composable
fun QuickCardSync(app: TruckApp, pager: PagerState) {
    LaunchedEffect(pager) {
        snapshotFlow { pager.currentPage }.collect { p -> val a = QApp.at(p); QuickSwitch.card.value = a; app.quick.shown(a) }
    }
    val ask by QuickSwitch.cardAsk.collectAsState()
    LaunchedEffect(ask) {
        val a = ask?.first ?: return@LaunchedEffect
        QuickSwitch.cardAsk.value = null
        if (pager.currentPage != a.ordinal) pager.animateScrollToPage(a.ordinal)
    }
    DisposableEffect(Unit) { onDispose { QuickSwitch.card.value = null } }
}

/** B: the one before and after peeking in at the card's edges, inside the card (so they never touch a side rail). */
@Composable
fun BoxScope.CardPeeks(pager: PagerState, width: Dp = 58.dp) {
    val scope = rememberCoroutineScope()
    val (before, after) = neighbors(QApp.at(pager.currentPage))
    val go: (QApp) -> Unit = { a -> scope.launch { pager.animateScrollToPage(a.ordinal) } }
    before?.let { Peek(it, right = false, width = width, modifier = Modifier.align(Alignment.CenterStart), go = go) }
    after?.let { Peek(it, right = true, width = width, modifier = Modifier.align(Alignment.CenterEnd), go = go) }
}

/** One peek: ‹ or ›, the icon and its name up the edge; a tap goes there, and so does a swipe in from that edge. */
@Composable
private fun Peek(a: QApp, right: Boolean, width: Dp, modifier: Modifier, go: (QApp) -> Unit) {
    val l = LocalLook.current
    val shape = if (right) RoundedCornerShape(topStart = 22.dp, bottomStart = 22.dp) else RoundedCornerShape(topEnd = 22.dp, bottomEnd = 22.dp)
    Column(
        modifier.width(width).fillMaxHeight().padding(vertical = 14.dp).clip(shape).background(mix(l.bg, Color.Black, 0.25f).copy(alpha = 0.92f)).border(1.dp, l.fx?.edge ?: l.line, shape)
            .clickable { go(a) }
            .pointerInput(a, right) { detectHorizontalDragGestures { c, dx -> if ((right && dx < -8f) || (!right && dx > 8f)) { c.consume(); go(a) } } },
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
    ) {
        Icon(if (right) "chr" else "chl", l.soft, 30.dp)
        Icon(a.icon, l.accent, 32.dp)
        Text(a.long, color = l.text, fontSize = 19.sp, maxLines = 1, modifier = Modifier.vertical().rotate(if (right) 90f else -90f))
    }
}

/** B: the three named tabs under the card (in place of the dots), the one showing filled; Expand at the end. */
@Composable
fun NamedTabs(pager: PagerState, marks: Set<QApp>, modifier: Modifier, expand: Boolean = true) {
    val l = LocalLook.current
    val scope = rememberCoroutineScope()
    val expanded by QuickSwitch.expanded.collectAsState()
    Row(modifier.padding(horizontal = 24.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        QApp.entries.forEach { a ->
            val on = pager.currentPage == a.ordinal
            val shape = RoundedCornerShape(24.dp)
            Row(
                Modifier.weight(1f).fillMaxHeight().clip(shape).background(if (on) l.accent else mix(l.bg, l.text, 0.05f)).border(1.dp, if (on) l.accent else (l.fx?.edge ?: l.line), shape)
                    .clickable { scope.launch { pager.animateScrollToPage(a.ordinal) } },
                horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
            ) {
                val c = if (on) Color(0xFF0A1530) else l.soft
                Icon(a.icon, c, 28.dp)
                Spacer(Modifier.width(10.dp))
                Text(a.label, color = if (on) Color(0xFF0A1530) else l.text, fontSize = 22.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
                if (a in marks) FullMark(c, 18.dp, Modifier.padding(start = 6.dp))
            }
        }
        if (expand) {
            val shape = RoundedCornerShape(24.dp)
            Row(
                Modifier.fillMaxHeight().clip(shape).border(1.dp, l.fx?.edge ?: l.line, shape).clickable { QuickSwitch.expanded.value = !expanded }.padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(if (expanded) "unfull" else "full", l.soft, 26.dp)
                Spacer(Modifier.width(8.dp))
                Text(if (expanded) "Shrink" else "Expand", color = l.text, fontSize = 20.sp)
            }
        }
    }
}

/** B's Expand: the slim gauge strip over the full pages (speed and gear, fuel, coolant, battery, what needs you). */
@Composable
fun GaugeStrip(b: Board, modifier: Modifier) {
    val l = LocalLook.current
    val r = b.r
    GlassPanel(modifier, radius = 24.dp) {
        Row(Modifier.fillMaxSize().padding(horizontal = 26.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(30.dp)) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text(n(r.speedMph ?: r.gpsMph), color = l.text, fontSize = 40.sp, fontWeight = FontWeight.SemiBold)
                Text(" mph" + (r.gear?.let { " · $it" } ?: ""), color = l.soft, fontSize = 20.sp, modifier = Modifier.padding(bottom = 6.dp))
            }
            Text("Fuel " + (r.fuelPct?.let { "${n(it)} %" } ?: "--"), color = l.text, fontSize = 22.sp)
            Text((r.coolantF?.let { "${n(it)} °F" } ?: "-- °F") + " coolant", color = l.text, fontSize = 22.sp)
            Text((r.batteryV?.let { "%.1f V".format(it) } ?: "-- V"), color = l.text, fontSize = 22.sp)
            Spacer(Modifier.weight(1f))
            Text(when (b.clear) { true -> "All clear"; false -> "${b.warnings.size + (b.codes?.size ?: 0)} to see"; null -> "Not read yet" }, color = when (b.clear) { true -> l.good; false -> l.warn; null -> l.soft }, fontSize = 22.sp, fontWeight = FontWeight.Medium)
        }
    }
}
