package dev.hearthos.truck.ui.boards

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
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
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.QApp
import dev.hearthos.truck.data.QuickSwitch
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkState
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.LocalPreview
import dev.hearthos.truck.ui.bar.onBrush
import dev.hearthos.truck.ui.card
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.pages.openSettings
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape
import dev.hearthos.truck.update.UpdateState
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** The top line of every page in Hearth's look: the page, the date, the outside temperature, Hearth Link and the internet. */
@Composable
fun HearthTop(title: String, r: Readings, go: (Page) -> Unit) {
    val l = LocalLook.current
    val link by HearthLink.state.collectAsState()
    val net by dev.hearthos.truck.data.Internet.now.collectAsState()
    Row(Modifier.fillMaxWidth().height(92.dp).padding(start = 36.dp, end = 36.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, color = l.text, fontSize = 32.sp, fontWeight = FontWeight.Bold, maxLines = 1)
        Text(clock(nowMillis(), "EEE, MMM d"), color = l.soft, fontSize = 26.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.padding(start = 22.dp))
        Spacer(Modifier.weight(1f))
        Row(horizontalArrangement = Arrangement.spacedBy(26.dp), verticalAlignment = Alignment.CenterVertically) {
            val data = LocalOpenData.current
            @Composable fun part(icon: String?, words: String?, color: Color, tap: (() -> Unit)?) =
                Row(if (tap != null) Modifier.clickable(onClick = tap) else Modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    if (icon != null) Icon(icon, color, 30.dp)
                    if (words != null) Text(words, color = color, fontSize = 26.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                }
            // the truck's data says so when there's none; otherwise the outside temperature (both open Truck data)
            if (sourceWords(r) == null) part("h-warn", "No truck data yet", l.warn, data)
            else part("h-sun", (r.outsideF?.let { "${it.toInt()}°" } ?: "--°") + " outside", l.text, data)
            part("h-link", if (link is LinkState.Broken || link is LinkState.NotHere) "Hearth Link off" else "Hearth Link", if (link is LinkState.Running) l.text else l.soft) { go(Page.Laptop) }
            part("h-wifi", null, if (net?.working == true) l.text else if (net == null) l.soft else l.warn) { openSettings(go, "internet") }
        }
    }
}

/** One thick ring filled to the speed (of 120 mph), the number, mph, and the gear with the rpm (docs/mockups/hearth-match). */
@Composable
fun HearthRing(r: Readings, size: Dp, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val speed = r.speedMph ?: r.gpsMph
    Box(modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val w = this.size.width; val rad = w * 0.43f; val at = Offset(w / 2 - rad, w / 2 - rad); val sz = Size(rad * 2, rad * 2)
            val cap = if (l.cut) StrokeCap.Butt else StrokeCap.Round
            drawArc(l.fx?.track ?: l.panel3, 135f, 270f, false, at, sz, style = Stroke(w * 0.06f, cap = cap))
            val sweep = 270f * ((speed ?: 0.0) / 120.0).toFloat().coerceIn(0f, 1f)
            if (speed != null && sweep > 0f) {
                if (l.cut) for ((a, b) in listOf(0.10f to 0.16f, 0.085f to 0.22f)) drawArc(l.accent.copy(alpha = b), 135f, sweep, false, at, sz, style = Stroke(w * a, cap = cap))
                drawArc(l.accent, 135f, sweep, false, at, sz, style = Stroke(w * 0.06f, cap = cap))
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(speed?.roundToInt()?.toString() ?: "--", color = l.text, fontSize = (size.value * 0.35f).sp, lineHeight = (size.value * 0.35f).sp, fontWeight = FontWeight.Bold, maxLines = 1)
            Text("mph", color = l.soft, fontSize = (size.value * 0.085f).sp, fontWeight = FontWeight.Medium)
            Text(listOfNotNull(r.gear, r.rpm?.let { "%,d rpm".format(it.roundToInt()) } ?: "-- rpm").joinToString(", "), color = l.text, fontSize = 25.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.padding(top = 8.dp))
        }
    }
}

/** How full a reading's bar is: its own everyday range, 0 to 1 (null when it hasn't been read). */
object HearthGauge {
    private fun share(v: Double?, low: Double, high: Double): Float? = v?.let { ((it - low) / (high - low)).toFloat().coerceIn(0f, 1f) }
    fun fuel(pct: Double?) = share(pct, 0.0, 100.0)
    fun hot(f: Double?) = share(f, 100.0, 270.0)
    fun oil(psi: Double?) = share(psi, 0.0, 80.0)
    fun volts(v: Double?) = share(v, 10.0, 16.0)
}

/** A reading with its bar: icon, name, value; the bar in the look's second color, or amber when it's past his limit. */
@Composable
private fun GaugeRow(icon: String, name: String, value: String, share: Float?, color: Color, bad: Boolean = false, tap: (() -> Unit)? = null) {
    val l = LocalLook.current
    Column(if (tap != null) Modifier.clickable(onClick = tap) else Modifier, verticalArrangement = Arrangement.spacedBy(9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(11.dp)) {
            Icon(icon, if (bad) l.warn else l.text, 30.dp)
            Text(name, color = if (bad) l.warn else l.text, fontSize = 25.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.weight(1f), overflow = TextOverflow.Ellipsis)
            Text(value, color = if (bad) l.warn else l.text, fontSize = 31.sp, fontWeight = FontWeight.Bold, maxLines = 1)
        }
        Box(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(5.dp)).background(l.fx?.track ?: l.panel3)) {
            if (share != null) Box(Modifier.fillMaxWidth(share).height(10.dp).clip(RoundedCornerShape(5.dp)).background(if (bad) l.warn else color))
        }
    }
}

/** Stereo, Maps, Music: the switch on the top card (Hearth's own segmented switch). */
@Composable
private fun CardSwitch(on: Int, modifier: Modifier, pick: (Int) -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(l.radius.dp)
    Row(modifier.clip(l.shape(26.dp)).background(if (l.cut) l.fx!!.glass else l.bg.copy(alpha = 0.82f)).rim(l, l.shape(26.dp)).padding(8.dp)) {
        QApp.entries.forEachIndexed { k, a ->
            val c = if (k == on) l.ink else l.text
            Row(
                Modifier.height(72.dp).clip(shape).background(if (k == on) l.onBrush() else SolidColor(Color.Transparent)).clickable { pick(k) }.padding(horizontal = 30.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Icon(when (a) { QApp.Stereo -> "h-stereo"; QApp.Maps -> "h-pin"; QApp.Music -> "h-music" }, c, 32.dp)
                Text(a.label, color = c, fontSize = 26.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** The top card: the live stock stereo, Maps (with the next turn) or Music, and the switch between them. */
@Composable
private fun HearthCard(app: TruckApp, b: Board, modifier: Modifier) {
    val l = LocalLook.current
    val pager = rememberPagerState(initialPage = cardStart(QuickSwitch.cardAsk.value?.first, QuickSwitch.card.value, startPage(startOnMusic, startOnStock))) { TOP_CARDS.size }
    val scope = rememberCoroutineScope()
    if (!LocalPreview.current) QuickCardSync(app, pager)
    val shape = l.shape(34.dp)
    Box(modifier.clip(shape).background(l.fx?.glass ?: l.panel).rim(l, shape)) {
        HorizontalPager(pager, Modifier.fillMaxSize(), userScrollEnabled = false) { p ->
            when (TOP_CARDS[p]) {
                "maps" -> MapsCard(app, Modifier.fillMaxSize(), buttons = false, stock = false)
                "stock" -> LiveStockCard(Modifier.fillMaxSize().padding(bottom = 104.dp))
                else -> MusicCard(Modifier.fillMaxSize().padding(bottom = 104.dp))
            }
        }
        // the next turn, only while there is one (nothing covers the map otherwise)
        val t = b.turn
        if (TOP_CARDS[pager.currentPage] == "maps" && t != null) {
            val (dist, road) = t.parts()
            val s2 = l.shape(26.dp)
            Row(
                Modifier.padding(22.dp).clip(s2).background(if (l.cut) l.fx!!.glass else l.bg.copy(alpha = 0.82f)).rim(l, s2).padding(horizontal = 26.dp, vertical = 18.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                TurnArrow(t.left(), l.text, 72.dp, 2.3f)
                Column {
                    Text(dist.ifBlank { t.what }, color = l.text, fontSize = 40.sp, lineHeight = 44.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                    if (dist.isNotBlank()) Text(road, color = l.text, fontSize = 26.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                }
            }
        }
        CardSwitch(pager.currentPage, Modifier.align(Alignment.BottomCenter).padding(bottom = 20.dp)) { k -> scope.launch { pager.scrollToPage(k) } }
    }
}

/** A state under the gauges: a tire, the doors, the codes; green when it's fine, amber when it needs you, dim until it's read. */
@Composable
private fun StateChip(icon: String, words: String, ok: Boolean?, modifier: Modifier, tap: () -> Unit) {
    val l = LocalLook.current
    val c = when (ok) { true -> l.good; false -> l.warn; null -> l.soft }
    val shape = l.shape(l.radius.dp)
    Row(
        modifier.height(70.dp).clip(shape).background(l.card).border(1.dp, if (l.cut) l.line else l.fx?.edge ?: l.line, shape).clickable(onClick = tap),
        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, c, 32.dp)
        Text(words, color = c, fontSize = 25.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** The tires in a few words: the one that's low with its pressure, or all of them fine. */
fun tireWords(b: Board): Pair<String, Boolean?> {
    val low = b.warnings.filter { it.key.startsWith("tire-") }
    if (low.isEmpty()) return (if (b.r.tires.isEmpty()) "Tires not read yet" else "Tires OK") to (if (b.r.tires.isEmpty()) null else true)
    return (if (low.size == 1) low[0].title.replace(" · ", " ") else "${low.size} tires low") to false
}

/** How many recordings are from the last 7 days, in words. */
fun recordingsWords(times: List<Long>, now: Long): String {
    val week = times.count { now - it < 7 * 86_400_000L }
    return when { times.isEmpty() -> "None yet"; week == 0 -> "${times.size} kept"; else -> "$week this week" }
}

@Composable
private fun HearthTile(icon: String, name: String, sub: String, modifier: Modifier, go: () -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(l.radius.dp + 12.dp)
    Column(modifier.clip(shape).background(l.fx?.glass ?: l.panel).rim(l, shape).clickable(onClick = go).padding(horizontal = 22.dp, vertical = 19.dp), verticalArrangement = Arrangement.SpaceBetween) {
        Icon(icon, l.lit2, 44.dp)
        Column {
            Text(name, color = l.text, fontSize = 28.sp, lineHeight = 32.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(sub, color = l.soft, fontSize = 23.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** Hearth's own home (docs/mockups/hearth-match, TruckArcade1 and TruckGlass1; the owner, Dec 24: "looks good", "Build both"). */
@Composable
fun HearthBoard(app: TruckApp, go: (Page) -> Unit) {
    dev.hearthos.truck.ui.BoardFit(1200, 1634) {
        val l = LocalLook.current
        val b = rememberBoard(app, go)
        val r = b.r
        val fueling by app.fueling.active.collectAsState()
        val up by app.updater.state.collectAsState()
        val link by HearthLink.state.collectAsState()
        var recordings by remember { mutableStateOf(emptyList<Long>()) }
        LaunchedEffect(Unit) { recordings = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching { app.recorder.list().map { it.lastModified() } }.getOrDefault(emptyList()) } }
        Box(Modifier.fillMaxSize()) {
            HearthTop("Drive", r, go)
            HearthCard(app, b, Modifier.at(24, 92, 1152, 640))
            val shape = l.shape(34.dp)
            Row(
                Modifier.at(24, 752, 1152, 432).clip(shape).background(l.fx?.glass ?: l.panel).rim(l, shape).padding(start = 22.dp, end = 34.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp),
            ) {
                HearthRing(r, 376.dp, Modifier.clickable { go(Page.Gauges) })
                Box(Modifier.size(180.dp, 340.dp).clickable { go(Page.Truck) }) {
                    TruckModel(app, r, "top", Modifier.fillMaxSize()) { TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.fillMaxSize(), labels = false) }
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(21.dp)) {
                    val bar2 = if (l.cut) l.fx!!.rpmA else l.lit2
                    // a tap at the pump says you're fueling up (the same one tap as every other home)
                    GaugeRow("h-fuel", if (fueling != null) "Fueling up, tap when done" else "Fuel, " + (b.rangeMi?.let { "%,d mi".format(it) } ?: "-- mi"), n(r.fuelPct) + " %", HearthGauge.fuel(r.fuelPct), l.accent) { app.fuelTap() }
                    GaugeRow("h-temp", "Coolant", n(r.coolantF) + "°", HearthGauge.hot(r.coolantF), bar2, bad = (r.coolantF ?: 0.0) >= b.s.warnCoolantF)
                    GaugeRow("h-gear", "Transmission", n(r.transF) + "°", HearthGauge.hot(r.transF), bar2, bad = (r.transF ?: 0.0) >= b.s.warnTransF)
                    GaugeRow("h-oil", "Oil pressure", n(r.oilPsi) + " psi", HearthGauge.oil(r.oilPsi), bar2, bad = b.warnings.any { it.key == "oil" })
                    GaugeRow("h-battery", "Battery", (r.batteryV?.let { "%.1f".format(it) } ?: "--") + " V", HearthGauge.volts(r.batteryV), bar2)
                }
            }
            Row(Modifier.at(24, 1202, 1152, 70), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                val (tw, tok) = tireWords(b)
                StateChip("h-tire", tw, tok, Modifier.weight(1f)) { go(Page.Truck) }
                val door = b.items.first { it.icon == "door" }
                StateChip("h-door", door.text.replace(" --", " not read yet"), door.ok, Modifier.weight(1f)) { go(Page.Truck) }
                val code = b.items.first { it.icon == "engine" }
                StateChip("h-warn", code.text.replace(" --", " not read yet"), code.ok, Modifier.weight(1f)) { go(Page.Codes) }
            }
            fun sub(icon: String) = b.tiles.first { it.icon == icon }
            val on = (link as? LinkState.Running)?.pcs.orEmpty().count { it.online }
            val tiles = listOf(
                Tile4("h-truck", "Your truck", "Doors, tires, lights") { go(Page.Truck) },
                Tile4("h-fuel", "Trip and fuel", sub("pump").sub) { go(Page.Trip) },
                Tile4("h-tow", "Towing", sub("trailer").sub) { go(Page.Towing) },
                Tile4("h-film", "Theater", sub("theater").sub.replace("&", "and")) { go(Page.Theater) },
                Tile4("h-games", "Play a PC", if (on > 0) "$on PC${if (on == 1) "" else "s"} on" else sub("stream").sub, sub("stream").go),
                Tile4("h-chat", "Talk to Claude", sub("claude").sub) { go(Page.Claude) },
                Tile4("h-store", "Hearth Store", storeWords(up)) { openSettings(go, "updates") },
                Tile4("h-camera", "Recordings", recordingsWords(recordings, System.currentTimeMillis())) { go(Page.Recordings) },
            )
            tiles.forEachIndexed { k, t -> HearthTile(t.icon, t.name, t.sub, Modifier.at(24 + (k % 4) * 292, 1290 + (k / 4) * 170, 276, 156), t.go) }
        }
    }
}

private class Tile4(val icon: String, val name: String, val sub: String, val go: () -> Unit)

/** What the Store tile says: the real state of Hearth Truck's own updates. */
fun storeWords(up: UpdateState): String = when (up) {
    is UpdateState.Idle -> "Check for updates"
    is UpdateState.UpToDate -> "Up to date"
    is UpdateState.Available -> "Update ready"
    is UpdateState.Failed -> "Couldn't check"
    else -> up.words
}
