package dev.hearthos.truck.ui.boards

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.hearth
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape
import kotlinx.coroutines.launch

/** A big reading: its name over the number and unit ("Coolant", "196 °F"). */
@Composable
fun Reading(name: String, value: String, unit: String, size: TextUnit = 58.sp, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    Column(modifier) {
        Lab(name)
        Row(verticalAlignment = Alignment.Bottom) {
            Big(value, size)
            Text(unit, color = l.soft, fontSize = 24.sp, modifier = Modifier.padding(start = 6.dp, bottom = (size.value * 0.16f).dp))
        }
    }
}

/** A thin bar filled to a share (fuel), in the look's light. */
@Composable
fun FillBar(share: Float?, height: Dp = 14.dp, modifier: Modifier = Modifier, color: Brush? = null) {
    val l = LocalLook.current
    Box(modifier.fillMaxWidth().height(height).clip(RoundedCornerShape(height / 2)).background(l.soft.copy(alpha = 0.18f))) {
        if (share != null) Box(Modifier.fillMaxWidth(share.coerceIn(0f, 1f)).height(height).clip(RoundedCornerShape(height / 2)).background(color ?: Brush.horizontalGradient(listOf(l.fx?.glow ?: l.accent, l.accent))))
    }
}

/** The warnings strip: All clear (or how many need you) and each item with its icon, good in green. */
@Composable
fun WarnStrip(b: Board, modifier: Modifier, icons: Boolean = true, size: TextUnit = 22.sp, gap: Dp = 28.dp) {
    val l = LocalLook.current
    GlassPanel(modifier, radius = 26.dp) {
        Row(Modifier.fillMaxSize().padding(horizontal = 28.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
            Text(when (b.clear) { true -> "All clear"; false -> "${b.warnings.size + (b.codes?.size ?: 0)} to see"; null -> "Not read yet" }, color = when (b.clear) { true -> l.good; false -> l.warn; null -> l.soft }, fontSize = 26.sp, fontWeight = FontWeight.Medium)
            b.items.forEach { w ->
                val c = when (w.ok) { true -> l.good; false -> l.warn; null -> l.soft }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (icons) Icon(w.icon, c, 44.dp)
                    Text(w.text, color = c, fontSize = size, maxLines = 1)
                }
            }
        }
    }
}

/** A one-tap tile (board 1): icon, name, the line under it; lit when it's live (a PC that's on). */
@Composable
fun TileCard(t: TileItem, modifier: Modifier, okSub: Boolean = false) {
    val l = LocalLook.current
    val shape = l.shape(28.dp)
    Column(
        modifier.clip(shape).background(l.fx?.glass ?: l.panel).then(if (t.hot) Modifier.border(1.5.dp, l.accent.copy(alpha = 0.55f), shape) else Modifier.rim(l, shape))
            .clickable(onClick = t.go).padding(horizontal = 22.dp, vertical = if (l.hearth) 12.dp else 18.dp),
        verticalArrangement = Arrangement.spacedBy(if (l.hearth) 3.dp else 8.dp),
    ) {
        Icon(t.icon, l.lit2, 44.dp)
        Spacer(Modifier.height(2.dp))
        Text(t.title, color = l.text, fontSize = 25.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (t.hot) { Text("● ", color = l.good, fontSize = 21.sp) }
            Text(t.sub, color = if (okSub) l.good else l.soft, fontSize = 21.sp, maxLines = 1)
        }
    }
}

/** The three quick switches in a row (board 1). */
@Composable
fun SwitchRow(app: TruckApp, s: TruckSettings, modifier: Modifier) {
    val l = LocalLook.current
    GlassPanel(modifier, radius = 26.dp) {
        Row(Modifier.fillMaxSize().padding(horizontal = 26.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            switches(app, s).forEach { (icon, name, sw) ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    Icon(icon, if (sw.first && icon == "hide") l.accent else l.soft, 44.dp)
                    Text(name, color = l.text, fontSize = 22.sp)
                    BigSwitch(sw.first) { v -> sw.second(v) }
                }
            }
        }
    }
}

/** The page dots under the top card (Stock stereo · Maps · Music); tap one to go there. */
@Composable
fun Dots(count: Int, on: Int, modifier: Modifier, pick: (Int) -> Unit) {
    val l = LocalLook.current
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
        repeat(count) { k ->
            Box(Modifier.padding(vertical = 10.dp).size(if (k == on) 34.dp else 10.dp, 10.dp).clip(RoundedCornerShape(5.dp)).background(if (k == on) l.accent else l.muted).clickable { pick(k) })
        }
    }
}

/**
 * The slider's cards, in order: Stock stereo right before Maps (the owner, Dec 12: "That's the app I want before the
 * maps on my main screen, my stock Chevy stereo"), then Music. It opens on Maps.
 */
val TOP_CARDS = listOf("stock", "maps", "music")
val MAP_PAGE = TOP_CARDS.indexOf("maps")

/** Which card the slider opens on (Maps; CI's pictures can ask for Stock stereo or Music). */
fun startPage(music: Boolean, stock: Boolean): Int = TOP_CARDS.indexOf(if (music) "music" else if (stock) "stock" else "maps")

/**
 * Board 1's top card: Stock stereo (the truck's factory Chevy screen), live Maps, Music; swiped or a dot tapped. On
 * the map, sideways drags pan the map, so the card only swipes away from the others back to Maps; the dots work both
 * ways.
 */
@Composable
fun TopCard(app: TruckApp, card: Modifier, dots: Modifier) {
    val l = LocalLook.current
    // the quick switch (QuickSwitch.kt): a pick turns the card; Expand and back keep the page it was on
    val pager = rememberPagerState(initialPage = cardStart(dev.hearthos.truck.data.QuickSwitch.cardAsk.value?.first, dev.hearthos.truck.data.QuickSwitch.card.value, startPage(startOnMusic, startOnStock))) { TOP_CARDS.size }
    val scope = rememberCoroutineScope()
    val shape = l.shape(34.dp)
    val st by app.settings.value.collectAsState()
    val pages = dev.hearthos.truck.data.QuickSwitch.opts(st).pages
    // the small pictures in Settings › Look draw this card too: only the real one tells and takes picks
    if (!dev.hearthos.truck.ui.bar.LocalPreview.current) QuickCardSync(app, pager)
    Box(card.clip(shape).rim(l, shape)) {
        HorizontalPager(pager, Modifier.fillMaxSize(), userScrollEnabled = TOP_CARDS[pager.currentPage] == "music") { p ->
            when (TOP_CARDS[p]) { "maps" -> MapsCard(app, Modifier.fillMaxSize(), stock = false); "stock" -> LiveStockCard(Modifier.fillMaxSize()); else -> MusicCard(Modifier.fillMaxSize()) }
        }
        // B: the next and last one peek in at the edges (swipe in from an edge; the map's middle still pans)
        if (pages) CardPeeks(pager)
    }
    // B: three named tabs (and Expand) in place of the dots
    if (pages) NamedTabs(pager, emptySet(), dots)
    else Dots(TOP_CARDS.size, pager.currentPage, dots) { k -> scope.launch { pager.animateScrollToPage(k) } }
}

/** CI's pictures of board 1b open the top card on Music (debug builds, --es card music). */
var startOnMusic = false
/** CI's picture of the Stock stereo card (debug builds, --es card stock). */
var startOnStock = false

/** Board 1: Drive, the new main screen. */
@Composable
fun DriveBoard(app: TruckApp, go: (Page) -> Unit) {
    dev.hearthos.truck.ui.BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    // the quick switch's B: named tabs need a little more room under the card; Expand makes full pages
    val qb = dev.hearthos.truck.data.QuickSwitch.opts(b.s).pages
    val expanded by dev.hearthos.truck.data.QuickSwitch.expanded.collectAsState()
    if (qb && expanded) Box(Modifier.fillMaxSize()) {
        GaugeStrip(b, Modifier.at(20, 14, 1160, 80))
        TopCard(app, Modifier.at(20, 108, 1160, 1550), Modifier.offset(0.dp, 1670.dp).fillMaxWidth().height(60.dp))
    }
    else Box(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Quick) })
        if (qb) TopCard(app, Modifier.at(20, 100, 1160, 628), Modifier.offset(0.dp, 738.dp).fillMaxWidth().height(52.dp))
        else TopCard(app, Modifier.at(20, 100, 1160, 650), Modifier.offset(0.dp, 756.dp).fillMaxWidth().height(30.dp))
        // speed, the truck, the engine
        GlassPanel(Modifier.at(20, 796, 1160, 390), radius = 30.dp) {
            Box(Modifier.fillMaxSize()) {
                SpeedRing(r, 380.dp, Modifier.offset(10.dp, 5.dp))
                TruckTopLive(app, r, Modifier.at(410, 15, 210, 360))
                Column(Modifier.offset(650.dp, if (l.hearth) 16.dp else 26.dp).width(480.dp), verticalArrangement = Arrangement.spacedBy(if (l.hearth) 6.dp else 22.dp)) {
                    Row {
                        Reading("Coolant", n(r.coolantF), "°F", modifier = Modifier.weight(1f))
                        Reading("Transmission", n(r.transF), "°F", modifier = Modifier.weight(1f))
                    }
                    Row {
                        Reading("Oil pressure", n(r.oilPsi), "psi", modifier = Modifier.weight(1f))
                        Reading("Battery", r.batteryV?.let { "%.1f".format(it) } ?: "--", "V", modifier = Modifier.weight(1f))
                    }
                    Column {
                        Lab("Fuel · " + (b.rangeMi?.let { "%,d mi left".format(it) } ?: "-- mi left"))
                        FillBar(r.fuelPct?.let { (it / 100).toFloat() }, modifier = Modifier.padding(top = 12.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Row(verticalAlignment = Alignment.Bottom) { Big(n(r.fuelPct), 40.sp); Text(" %", color = l.soft, fontSize = 24.sp, modifier = Modifier.padding(bottom = 6.dp)) }
                            Spacer(Modifier.weight(1f))
                            // Fueling up, one tap, beside the fuel level (the owner, Dec 11)
                            FuelUpButton(app, lines = 2, size = 21.sp, height = 64.dp)
                        }
                    }
                }
            }
        }
        WarnStrip(b, Modifier.at(20, 1202, 1160, 96))
        b.tiles.forEachIndexed { k, t ->
            TileCard(t, Modifier.at(20 + (k % 4) * 294, 1314 + (k / 4) * 176, 278, 160), okSub = t.icon == "codes" && b.codes?.isEmpty() == true)
        }
        SwitchRow(app, b.s, Modifier.at(20, 1666, 1160, 72))
    }
}
}

