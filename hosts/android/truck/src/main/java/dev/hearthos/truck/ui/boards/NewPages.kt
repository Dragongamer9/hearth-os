package dev.hearthos.truck.ui.boards

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.CARD_IDS
import dev.hearthos.truck.data.CardSpot
import dev.hearthos.truck.data.DEFAULT_CARDS
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.FillUp
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.data.cardRows
import dev.hearthos.truck.data.due
import dev.hearthos.truck.data.encodeCards
import dev.hearthos.truck.data.parseCards
import dev.hearthos.truck.ui.BoardFit
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.pages.ChipButton
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

// ============================================================== C · Cards you arrange

/** Each card's name (Add a card, and the label in edit). */
val CARD_NAMES = mapOf(
    "maps" to "Maps", "speed" to "Speed", "music" to "Music", "truck" to "Your truck", "engine" to "Engine", "fuel" to "Fuel", "warnings" to "Warnings",
    "pc" to "Play a PC", "trip" to "Trip & fuel", "codes" to "Trouble codes", "towing" to "Towing", "laptop" to "Laptop & Xbox", "claude" to "Talk to Claude",
    "switches" to "Quick switches", "climate" to "Outside & climate", "tires" to "Tires", "battery" to "Battery", "clock" to "Clock", "upkeep" to "Upkeep", "theater" to "Theater",
)

/** A card's height in units: the map is taller, a third is shorter; tall makes it half again. */
private fun cardHeight(c: CardSpot): Int = (when { c.id == "maps" -> 420; c.size == "third" -> 240; else -> 300 }).let { if (c.tall) (it * 1.5f).toInt() else it }

/** What a card shows (the same readings as every main screen). */
@Composable
private fun CardBody(app: TruckApp, b: Board, id: String, go: (Page) -> Unit, editing: Boolean) {
    val l = LocalLook.current
    val r = b.r
    @Composable fun lab(t: String) = Lab(t, 24.sp)
    when (id) {
        "maps" -> if (editing) Box(Modifier.fillMaxSize().background(mix(l.bg, l.text, 0.06f))) else MapsCard(app, Modifier.fillMaxSize(), buttonsTop = 24.dp)
        "music" -> Box(Modifier.fillMaxSize().padding(26.dp)) {
            val (nn, _) = nowPlaying()
            val why = musicWhyNot()
            Column { lab("Music"); Spacer(Modifier.height(16.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    Art(nn, Modifier.size(150.dp), 14.dp, 0.sp)
                    Column {
                        Text(if (why != null) "Allow Music" else nn?.title ?: "Nothing playing", color = l.text, fontSize = 30.sp, maxLines = 1)
                        Lab(if (why != null) "Notification access, once" else nn?.artist.orEmpty(), 23.sp)
                        Row(Modifier.padding(top = 24.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                            if (why != null) ChipButton("Allow it") { openNotificationAccess(app) }
                            else { Box(Modifier.clickable { dev.hearthos.truck.data.Music.previous() }) { MediaIcon("prev", l.text, 34.dp) }; Box(Modifier.clickable { dev.hearthos.truck.data.Music.playPause() }) { MediaIcon(if (nn?.playing == true) "pause" else "play", l.text, 34.dp) }; Box(Modifier.clickable { dev.hearthos.truck.data.Music.next() }) { MediaIcon("next", l.text, 34.dp) } }
                        }
                    }
                }
            }
        }
        "speed" -> Column(Modifier.padding(26.dp)) { lab("Speed"); Big(n(r.speedMph ?: r.gpsMph), 120.sp); Lab(listOfNotNull("mph", r.gear).joinToString(" · "), 26.sp) }
        "truck" -> Row(Modifier.fillMaxSize().padding(26.dp)) {
            Column(Modifier.weight(1f)) { lab("Your truck"); TruckModel(app, r, "side", Modifier.padding(top = 10.dp).fillMaxWidth().height(180.dp)) { Box(Modifier.padding(top = 20.dp).size(260.dp, 150.dp).graphicsLayer { rotationZ = 90f }) { TruckAbove(r, b.s.tireFrontPsi, b.s.tireRearPsi, b.s.warnTireLowPsi, Modifier.size(150.dp, 257.dp), labels = false) } } }
            Column(Modifier.padding(top = 100.dp)) { Lab(b.items[1].text, 24.sp); Lab(b.items[2].text, 24.sp) }
        }
        "engine" -> Column(Modifier.padding(26.dp)) {
            lab("Engine")
            Row(Modifier.padding(top = 14.dp)) { Column(Modifier.weight(1f)) { Lab("Coolant"); Big(r.coolantF?.let { "${it.roundToInt()}°" } ?: "--", 58.sp) }; Column(Modifier.weight(1f)) { Lab("Trans"); Big(r.transF?.let { "${it.roundToInt()}°" } ?: "--", 58.sp) } }
            Row(Modifier.padding(top = 8.dp)) { Column(Modifier.weight(1f)) { Lab("Oil"); Row(verticalAlignment = Alignment.Bottom) { Big(n(r.oilPsi), 58.sp); Lab(" psi", 24.sp) } }; Column(Modifier.weight(1f)) { Lab("RPM"); Big(n(r.rpm), 58.sp) } }
        }
        "fuel" -> Column(Modifier.padding(26.dp)) {
            // Fueling up, one tap, on the fuel card (the owner, Dec 11); not while arranging the cards
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) { lab("Fuel"); Spacer(Modifier.weight(1f)); if (!editing) FuelUpButton(app, short = true, size = 18.sp, height = 48.dp) }
            Big(r.fuelPct?.let { "${it.roundToInt()}%" } ?: "--", 80.sp); Lab(b.rangeMi?.let { "%,d mi left".format(it) } ?: "-- mi left", 23.sp) }
        "warnings" -> Column(Modifier.padding(26.dp)) {
            lab("Warnings")
            Text(when (b.clear) { true -> "All clear"; false -> "${b.warnings.size + (b.codes?.size ?: 0)} to see"; null -> "Not read yet" }, color = when (b.clear) { true -> l.good; false -> l.warn; null -> l.soft }, fontSize = 36.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(top = 20.dp))
            Lab(b.items.take(2).joinToString(" · ") { it.text.lowercase() }.replaceFirstChar { it.uppercase() }, 22.sp)
        }
        "clock" -> Column(Modifier.padding(26.dp)) { lab("Clock"); Big(clock(nowMillis()), 90.sp); Lab(clock(nowMillis(), "EEEE, MMM d"), 23.sp) }
        "tires" -> Column(Modifier.padding(26.dp)) { lab("Tires"); Big(b.tires, 44.sp); Lab("psi · front left, right, rear left, right", 20.sp) }
        "battery" -> Column(Modifier.padding(26.dp)) { lab("Battery"); Big(r.batteryV?.let { "%.1f".format(it) } ?: "--", 80.sp); Lab("V", 23.sp) }
        "climate" -> Column(Modifier.padding(26.dp)) {
            lab("Outside & climate"); Big(r.outsideF?.let { "${it.roundToInt()} °F" } ?: "--", 64.sp)
            Lab("Inside " + dev.hearthos.truck.data.tempWords(r.climate?.left) + " / " + dev.hearthos.truck.data.tempWords(r.climate?.right), 23.sp)
        }
        "theater" -> Column(Modifier.fillMaxSize().clickable(enabled = !editing) { go(Page.Theater) }.padding(26.dp)) {
            Icon("theater", l.accent, 52.dp); Spacer(Modifier.height(10.dp))
            Text("Theater", color = l.text, fontSize = 32.sp, fontWeight = FontWeight.Medium)
            val n = app.theater.data.collectAsState().value.sites.size
            Lab(if (n == 0) "Add a video site" else "$n site${if (n == 1) "" else "s"}", 24.sp)
        }
        "upkeep" -> Column(Modifier.padding(26.dp).clickable { go(Page.Upkeep) }) {
            lab("Upkeep")
            val list by app.logbook.upkeep.collectAsState()
            val next = list.mapNotNull { u -> u.due(r.odometerMi)?.let { u to it.second } }.minByOrNull { it.second }
            Text(next?.let { "${it.first.name} in %,d mi".format(it.second.roundToInt()) } ?: "Needs the odometer", color = l.text, fontSize = 30.sp, modifier = Modifier.padding(top = 20.dp))
        }
        "switches" -> Column(Modifier.padding(26.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            lab("Quick switches")
            switches(app, b.s).forEach { (_, name, sw) -> Row(verticalAlignment = Alignment.CenterVertically) { Text(name, color = l.text, fontSize = 22.sp, modifier = Modifier.weight(1f)); BigSwitch(sw.first) { sw.second(it) } } }
        }
        else -> {
            // the one-tap tiles: Play a PC, Trip & fuel, Trouble codes, Towing, Laptop & Xbox, Talk to Claude (Laptop & Xbox
            // isn't a main-screen tile since Theater took its place, so its card makes its own)
            val t = if (id == "laptop") TileItem("laptop", "Laptop & Xbox", "Laptop & Xbox", "Elgato", false) { go(Page.Laptop) }
                else b.tiles.first { it.icon == mapOf("pc" to "stream", "trip" to "pump", "codes" to "codes", "towing" to "trailer", "claude" to "claude")[id] }
            Column(Modifier.fillMaxSize().clickable(enabled = !editing, onClick = t.go).padding(26.dp)) {
                Icon(t.icon, l.accent, 52.dp); Spacer(Modifier.height(10.dp))
                Text(t.title, color = l.text, fontSize = 32.sp, fontWeight = FontWeight.Medium)
                Row(verticalAlignment = Alignment.CenterVertically) { if (t.hot) Text("● ", color = l.good, fontSize = 24.sp); Lab(t.sub, 24.sp) }
            }
        }
    }
}

/**
 * Board C: Cards you arrange. Hold a card to move it (drop it on another card's place), − takes it off, drag its
 * corner to make it wider or narrower (sideways) or tall (down); Add a card puts one back. Saved when you tap Done.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CardsBoard(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    var editing by remember { mutableStateOf(false) }
    var cards by remember(b.s.cardOrder) { mutableStateOf(parseCards(b.s.cardOrder)) }
    val bounds = remember { mutableStateMapOf<String, Rect>() }
    var dragging by remember { mutableStateOf<String?>(null) }
    var drag by remember { mutableStateOf(Offset.Zero) }
    var over by remember { mutableStateOf<String?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxSize()) {
        if (editing) Row(Modifier.fillMaxWidth().height(92.dp).padding(horizontal = 40.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            Text(clock(nowMillis()), color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Light)
            Lab("Editing your layout", 25.sp, modifier = Modifier.weight(1f))
            ChipButton("↺ Reset") { cards = parseCards(DEFAULT_CARDS) }
            ChipButton("Done", prime = true) {
                failed = if (app.settings.change { copy(cardOrder = encodeCards(cards)) }) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}"
                if (failed == null) editing = false
            }
        } else TopStrip(b.r, { go(Page.Quick) })
        failed?.let { Lab(it, 22.sp, l.warn, Modifier.padding(horizontal = 40.dp)) }
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState(), enabled = dragging == null).padding(horizontal = 24.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
            Spacer(Modifier.height(4.dp))
            cardRows(cards).forEach { row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(22.dp)) {
                    row.forEach { c ->
                        val shape = RoundedCornerShape(30.dp)
                        val isDrag = dragging == c.id
                        Box(
                            Modifier.weight(c.units.toFloat()).height(cardHeight(c).dp)
                                .onGloballyPositioned { bounds[c.id] = it.boundsInRoot() }
                                .graphicsLayer { if (isDrag) { translationX = drag.x; translationY = drag.y; rotationZ = 2f; shadowElevation = 30f } }
                                .clip(shape).background(l.fx?.glass ?: l.panel)
                                .border(if (over == c.id) 3.dp else 1.dp, if (over == c.id) l.accent else (l.fx?.edge ?: l.line), shape)
                                .pointerInput(c.id, editing) {
                                    detectDragGesturesAfterLongPress(
                                        onDragStart = { editing = true; dragging = c.id; drag = Offset.Zero },
                                        onDrag = { ch, d ->
                                            ch.consume(); drag += d
                                            val me = bounds[c.id] ?: return@detectDragGesturesAfterLongPress
                                            val p = me.center + drag
                                            over = bounds.entries.firstOrNull { it.key != c.id && it.value.contains(p) }?.key
                                        },
                                        onDragEnd = {
                                            over?.let { target -> val from = cards.indexOfFirst { it.id == c.id }; val to = cards.indexOfFirst { it.id == target }; if (from >= 0 && to >= 0) cards = cards.toMutableList().apply { add(to, removeAt(from)) } }
                                            dragging = null; over = null; drag = Offset.Zero
                                        },
                                        onDragCancel = { dragging = null; over = null; drag = Offset.Zero },
                                    )
                                },
                        ) {
                            CardBody(app, b, c.id, go, editing)
                            if (over == c.id) Text("Drop here", color = l.accent, fontSize = 24.sp, modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 20.dp))
                            if (editing) {
                                if (c.id == "maps") Text("Maps · ${c.size}", color = l.text, fontSize = 23.sp, modifier = Modifier.offset(70.dp, 20.dp).clip(RoundedCornerShape(12.dp)).background(l.bg.copy(alpha = 0.85f)).padding(horizontal = 14.dp, vertical = 6.dp))
                                // − takes it off
                                Box(Modifier.offset(12.dp, 12.dp).size(46.dp).clip(CircleShape).background(Color(0xFFEF4444)).clickable { cards = cards.filter { it.id != c.id } }, contentAlignment = Alignment.Center) { Text("−", color = Color.White, fontSize = 30.sp) }
                                // the corner: drag sideways for wider or narrower, down or up for tall
                                Box(Modifier.align(Alignment.BottomEnd).size(70.dp).pointerInput(c.id) {
                                    var dx = 0f; var dy = 0f
                                    detectDragGestures(onDragStart = { dx = 0f; dy = 0f }, onDragEnd = {
                                        val sizes = listOf("third", "half", "wide")
                                        var next = c
                                        if (kotlin.math.abs(dx) > 60) next = next.copy(size = sizes[(sizes.indexOf(c.size) + if (dx > 0) 1 else -1).coerceIn(0, 2)])
                                        if (kotlin.math.abs(dy) > 60) next = next.copy(tall = dy > 0)
                                        cards = cards.map { if (it.id == c.id) next else it }
                                    }) { ch, d -> ch.consume(); dx += d.x; dy += d.y }
                                }, contentAlignment = Alignment.Center) { Text("⋮⋮", color = l.soft, fontSize = 26.sp) }
                            }
                        }
                    }
                    // a row that isn't full keeps its cards their own width
                    val left = 6 - row.sumOf { it.units }
                    if (left > 0) Spacer(Modifier.weight(left.toFloat()))
                }
            }
            if (editing) {
                // Add a card
                val dashed = PathEffect.dashPathEffect(floatArrayOf(10f, 8f))
                Column(Modifier.fillMaxWidth().padding(bottom = 20.dp)) {
                    Box(Modifier.fillMaxWidth()) {
                        Canvas(Modifier.matchParentSize()) { drawRoundRect(l.accent.copy(alpha = 0.6f), size = size, cornerRadius = CornerRadius(30f), style = Stroke(3f, pathEffect = dashed)) }
                        Column(Modifier.padding(28.dp)) {
                            Text("＋ Add a card", color = l.accent, fontSize = 30.sp)
                            Spacer(Modifier.height(20.dp))
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                                CARD_IDS.filter { id -> cards.none { it.id == id } }.forEach { id ->
                                    ChipButton(CARD_NAMES[id] ?: id) { cards = cards + CardSpot(id, if (id == "maps") "wide" else "third") }
                                }
                            }
                            Spacer(Modifier.height(16.dp))
                            Lab("Hold any card to move it; − takes it off; drag a corner to make it wide or tall. Saved the moment you tap Done.", 22.sp)
                        }
                    }
                }
            } else Row(Modifier.fillMaxWidth().padding(bottom = 20.dp), horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
                // Fueling up stays one tap away when the fuel card is taken off
                if (cards.none { it.id == "fuel" }) FuelUpButton(app, height = 62.dp)
                ChipButton("Edit layout") { editing = true }
            }
        }
    }
}

// ============================================================== Your truck (new look)

/** Your truck in the new look (more.html): the truck from above with each tire's card, doors, lights, the readings, the tiles, health. */
@Composable
fun TruckNewPage(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val upkeep by app.logbook.upkeep.collectAsState()
    Box(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Quick) }, signals = false, outside = false)
        Text("Your truck", color = l.text, fontSize = 64.sp, fontWeight = FontWeight.Light, modifier = Modifier.offset(40.dp, 110.dp))
        Lab("${b.s.truck} · Crew Cab · 8 ft bed · " + (dev.hearthos.truck.ui.pages.PAINTS.firstOrNull { it.second.equals(b.s.paint, true) }?.first ?: "your paint"), 22.sp, modifier = Modifier.offset(42.dp, 188.dp))
        // the owner's truck from above, big (lamps lit, open parts outlined), and the rear sensors under it
        TruckModel(app, r, "top", Modifier.at(400, 270, 400, 860))
        // which model it is: the stereo's own, or his own truck model and why the stereo's wasn't used
        val shown by dev.hearthos.truck.data.StereoModel.shown.collectAsState()
        Lab(shown?.second ?: "Loading the 3D truck…", 20.sp, modifier = Modifier.offset(42.dp, 226.dp))
        Canvas(Modifier.at(440, 290, 320, 870)) {
            val k = size.width / 320f
            // rear sensors: four marks, brighter the closer something is
            val near = r.parkRear
            for (i in 0..3) {
                val v = near?.getOrNull(i) ?: 0
                val c = if (near == null) l.soft.copy(alpha = 0.3f) else if (v >= 5) l.warn else l.good.copy(alpha = 0.5f + v / 14f)
                val x0 = (70f + i * 50f) * k
                drawPath(Path().apply { moveTo(x0, 840f * k); lineTo(x0 + 40f * k, 840f * k); lineTo(x0 + 34f * k, 856f * k); lineTo(x0 + 6f * k, 856f * k); close() }, c)
            }
        }
        @Composable fun tireCard(x: Int, y: Int, name: String, w: Wheel) = GlassPanel(Modifier.at(x, y, 320, 170), radius = 26.dp, pad = 22.dp) {
            Lab(name)
            Row(verticalAlignment = Alignment.Bottom) { Big(r.tires[w]?.psi?.roundToInt()?.toString() ?: "--", 58.sp); Lab(" psi" + (r.tires[w]?.tempF?.let { " · ${it.roundToInt()} °F" } ?: ""), 24.sp, modifier = Modifier.padding(bottom = 10.dp)) }
        }
        tireCard(40, 300, "Front left tire", Wheel.FrontLeft); tireCard(840, 300, "Front right tire", Wheel.FrontRight)
        tireCard(40, 820, "Rear left tire", Wheel.RearLeft); tireCard(840, 820, "Rear right tire", Wheel.RearRight)
        @Composable fun line(name: String, v: String, ok: Boolean?) = Row(Modifier.padding(top = 10.dp)) { Text("$name ", color = l.text, fontSize = 24.sp); Text(v, color = when (ok) { true -> l.good; false -> l.warn; null -> l.soft }, fontSize = 24.sp) }
        GlassPanel(Modifier.at(40, 500, 320, 290), radius = 26.dp, pad = 22.dp) {
            Lab("Doors")
            val shut = r.doors.isNotEmpty() && r.doors.values.none { it }
            Text(if (r.doors.isEmpty()) "Not read yet" else if (shut) "All four shut" else r.doors.filterValues { it }.keys.joinToString { it.words } + " open", color = if (r.doors.isEmpty()) l.soft else if (shut) l.good else l.warn, fontSize = 24.sp, modifier = Modifier.padding(top = 10.dp))
            line("Tailgate", when (r.tailgateOpen) { true -> "open"; false -> "shut"; null -> "--" }, r.tailgateOpen?.not())
            line("Hood", when (r.hoodOpen) { true -> "open"; false -> "shut"; null -> "--" }, r.hoodOpen?.not())
            line("Locked", "--", null)
        }
        GlassPanel(Modifier.at(840, 500, 320, 290), radius = 26.dp, pad = 22.dp) {
            Lab("Lights")
            line("Headlights", when (r.lowBeams) { true -> "on"; false -> "off"; null -> "--" }, r.lowBeams)
            line("Turn signal", when (r.turnSignal) { null -> "--"; "" -> "off"; else -> r.turnSignal!! }, null)
            line("Parking brake", when (r.parkingBrake) { true -> "on"; false -> "off"; null -> "--" }, null)
            line("Drive mode", r.driveMode ?: "--", null)
        }
        GlassPanel(Modifier.at(40, 1170, 1120, 150), radius = 26.dp) {
            Row(Modifier.fillMaxSize().padding(horizontal = 30.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Reading("Battery", r.batteryV?.let { "%.1f".format(it) } ?: "--", "V", 54.sp)
                Reading("Oil life", n(r.oilLifePct), "%", 54.sp)
                Reading("Outside", n(r.outsideF), "°F", 54.sp)
                Column { Lab("Rear sensors"); val p = r.parkRear; Text(when { p == null -> "--"; p.any { it > 0 } -> "Something behind"; else -> "Clear" }, color = when { p == null -> l.soft; p.any { it >= 5 } -> l.warn; else -> l.good }, fontSize = 32.sp) }
                Reading("Odometer", r.odometerMi?.let { "%,d".format(it.roundToInt()) } ?: "--", "mi", 54.sp)
            }
        }
        listOf(Triple("codes", "Trouble codes", Page.Codes), Triple("trailer", "Towing", Page.Towing), Triple("oil", "Upkeep", Page.Upkeep), Triple("power", "Remote start", Page.RemoteStart)).forEachIndexed { i, (icon, name, p) ->
            MiniTile(TileItem(icon, name, name, "", false) { go(p) }, Modifier.at(40 + i * 284, 1347, 268, 150), textSize = 22)
        }
        GlassPanel(Modifier.at(40, 1520, 1120, 200).clickable { go(Page.Codes) }, radius = 26.dp, pad = 30.dp) {
            Lab("Health")
            val codes = b.codes
            Text(when { codes == null -> "Trouble codes not read yet"; codes.isEmpty() -> "No trouble codes"; else -> "${codes.size} trouble code${if (codes.size == 1) "" else "s"}: ${codes.take(3).joinToString()}" }, color = when { codes == null -> l.soft; codes.isEmpty() -> l.good; else -> l.warn }, fontSize = 32.sp, modifier = Modifier.padding(top = 10.dp))
            val next = upkeep.mapNotNull { u -> u.due(r.odometerMi)?.let { u.name.lowercase() to it.second } }.sortedBy { it.second }.take(2)
            Lab(if (next.isEmpty()) "Next upkeep: needs the odometer" else "Next upkeep: " + next.joinToString(" · ") { (name, mi) -> if (mi < 0) "$name overdue by %,d mi".format(-mi.roundToInt()) else "$name in %,d mi".format(mi.roundToInt()) }, 22.sp, modifier = Modifier.padding(top = 8.dp))
        }
    }
}

// ============================================================== Trip & fuel (new look)

/** Trip & fuel in the new look: this trip, mpg over the last ten drives, fuel, this month, fill-ups. */
@Composable
fun TripNewPage(app: TruckApp, go: (Page) -> Unit) = BoardFit(1200, 1738) {
    val l = LocalLook.current
    val b = rememberBoard(app, go)
    val r = b.r
    val trips by app.logbook.trips.collectAsState()
    val fills by app.logbook.fillUps.collectAsState()
    val trip = app.meter.current()
    var adding by remember { mutableStateOf(false) }
    var pricing by remember { mutableStateOf<Long?>(null) }
    Box(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Quick) }, signals = false, outside = false)
        Text("Trip & fuel", color = l.text, fontSize = 64.sp, fontWeight = FontWeight.Light, modifier = Modifier.offset(40.dp, 110.dp))
        Lab("US gallons and miles", 22.sp, modifier = Modifier.offset(42.dp, 188.dp))
        GlassPanel(Modifier.at(40, 240, 1120, 300), radius = 26.dp, pad = 34.dp) {
            Lab("This trip" + if (trip.start > 0) " · started " + SimpleDateFormat("h:mm a", Locale.US).format(Date(trip.start)) else " · not started")
            Row(Modifier.fillMaxWidth().padding(top = 20.dp)) {
                val mins = if (trip.start > 0) ((trip.end - trip.start) / 60_000) else 0
                listOf(Triple("%.0f".format(trip.miles), "mi", "driven"), Triple("%d:%02d".format(mins / 60, mins % 60), "", "time"), Triple(trip.mpg?.let { "%.1f".format(it) } ?: "--", "mpg", "average"), Triple("%.1f".format(trip.gallons), "gal", "used")).forEach { (v, u, w) ->
                    Column(Modifier.weight(1f)) { Row(verticalAlignment = Alignment.Bottom) { Big(v, 72.sp); if (u.isNotEmpty()) Lab(" $u", 26.sp, modifier = Modifier.padding(bottom = 12.dp)) }; Lab(w) }
                }
            }
            Row(Modifier.padding(top = 20.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                ChipButton("Reset trip") { synchronized(app.meter) { app.meter.restart() }?.let { done -> app.logbook.addTrip(done.copy(trailer = b.trailer)) } }
                ChipButton("Trips on the map") { go(Page.Map) }
                ChipButton("Recordings") { go(Page.Recordings) }
            }
        }
        // mpg, last ten drives (towing drives in amber)
        GlassPanel(Modifier.at(40, 562, 1120, 378), radius = 26.dp, pad = 34.dp) {
            Row { Lab("Miles per gallon · last 10 drives", modifier = Modifier.weight(1f)); Lab("Towing drives in amber") }
            val last = trips.filter { it.mpg != null }.takeLast(10)
            Box(Modifier.fillMaxWidth().height(260.dp).padding(top = 20.dp)) {
                if (last.isEmpty()) Lab("No drives with fuel readings yet (mpg needs the OBD adapter).", 24.sp, modifier = Modifier.align(Alignment.Center))
                Canvas(Modifier.fillMaxSize()) {
                    val top = 20.0; val bottom = 5.0
                    fun y(v: Double) = size.height * (1f - ((v - bottom) / (top - bottom)).toFloat().coerceIn(0f, 1f))
                    for (v in listOf(20.0, 15.0, 10.0)) drawLine(l.soft.copy(alpha = 0.12f), Offset(60f, y(v)), Offset(size.width, y(v)), 1.5f)
                    val slot = (size.width - 60f) / 10f
                    last.forEachIndexed { i, t ->
                        val v = t.mpg ?: return@forEachIndexed
                        val x = 60f + i * slot + slot * 0.18f
                        val c = if (t.trailer.isNotEmpty()) l.warn else if (i == last.size - 1) mix(l.accent, Color.White, 0.35f) else l.accent
                        drawRoundRect(c, Offset(x, y(v)), Size(slot * 0.64f, size.height - y(v)), CornerRadius(14f))
                    }
                }
                Column(Modifier.fillMaxHeight(), verticalArrangement = Arrangement.SpaceBetween) { listOf("20", "15", "10", "").forEach { Lab(it, 18.sp) } }
            }
        }
        GlassPanel(Modifier.at(40, 962, 550, 218), radius = 26.dp, pad = 30.dp) {
            Lab("Fuel")
            Row(verticalAlignment = Alignment.Bottom) { Big(n(r.fuelPct), 80.sp); Lab(" %" + (r.fuelPct?.let { " · %.1f of %.0f gal".format(it / 100 * b.s.tankGal, b.s.tankGal) } ?: ""), 26.sp, modifier = Modifier.padding(bottom = 14.dp)) }
            Lab(b.rangeMi?.let { "About %,d mi left".format(it) + (b.tripMpg?.let { m -> " at %.1f mpg".format(m) } ?: "") } ?: "Range needs the fuel level and mpg", 23.sp)
        }
        GlassPanel(Modifier.at(610, 962, 550, 218), radius = 26.dp, pad = 30.dp) {
            Lab("This month")
            val start = java.util.Calendar.getInstance().apply { set(java.util.Calendar.DAY_OF_MONTH, 1); set(java.util.Calendar.HOUR_OF_DAY, 0) }.timeInMillis
            val mf = fills.filter { it.at >= start }
            val mt = dev.hearthos.truck.ui.pages.sum(trips.filter { it.start >= start })
            Big(monthCost(app)?.let { "$%,.0f".format(it) } ?: "--", 80.sp)
            Lab("%.0f gal · %,d mi".format(mf.sumOf { it.gallons }, mt.miles.roundToInt()) + (mt.mpg?.let { " · %.1f mpg".format(it) } ?: ""), 23.sp)
        }
        GlassPanel(Modifier.at(40, 1202, 1120, 528), radius = 26.dp, pad = 34.dp) {
            Row(verticalAlignment = Alignment.CenterVertically) { Lab("Fill-ups", modifier = Modifier.weight(1f)); ChipButton(if (adding) "Cancel" else "＋ Add a fill-up", prime = !adding) { adding = !adding } }
            if (adding) {
                var gal by remember { mutableStateOf("") }; var dollars by remember { mutableStateOf("") }
                val ok = (gal.toDoubleOrNull() ?: 0.0) > 0 && (dollars.toDoubleOrNull() ?: -1.0) >= 0
                Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(gal, { gal = it.take(6) }, label = { Text("Gallons", fontSize = 18.sp) }, singleLine = true, textStyle = TextStyle(fontSize = 24.sp, color = l.text), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.width(260.dp))
                    OutlinedTextField(dollars, { dollars = it.take(7) }, label = { Text("Total $", fontSize = 18.sp) }, singleLine = true, textStyle = TextStyle(fontSize = 24.sp, color = l.text), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.width(260.dp))
                    ChipButton("Save it", prime = true, enabled = ok) { app.logbook.addFillUp(FillUp(System.currentTimeMillis(), gal.toDouble(), dollars.toDouble(), r.odometerMi, place = app.place.value)); adding = false }
                }
            }
            val fmt = SimpleDateFormat("MMM d", Locale.US)
            if (fills.isEmpty()) Lab("No fill-ups yet: they're saved by themselves when the tank fills (with the OBD adapter), or add one.", 23.sp, modifier = Modifier.padding(top = 20.dp))
            fills.sortedByDescending { it.at }.take(if (adding) 3 else 4).forEachIndexed { i, f ->
                if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(l.soft.copy(alpha = 0.12f)))
                Row(Modifier.fillMaxWidth().height(66.dp), verticalAlignment = Alignment.CenterVertically) {
                    val place by produceState<String?>(null, f.place) { value = f.place?.let { p -> withContext(Dispatchers.IO) { placeName(app, p) } } }
                    Text(fmt.format(Date(f.at)) + (place?.let { " · $it" } ?: ""), color = l.text, fontSize = 25.sp, modifier = Modifier.weight(2.2f), maxLines = 1)
                    Text("%.1f gal".format(f.gallons), color = l.soft, fontSize = 25.sp, modifier = Modifier.weight(1f))
                    if (f.dollars > 0) {
                        Text("$%.2f/gal".format(f.dollars / f.gallons), color = l.text, fontSize = 25.sp, modifier = Modifier.weight(1.2f))
                        Text("$%.2f".format(f.dollars), color = l.text, fontSize = 25.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(0.8f), textAlign = androidx.compose.ui.text.style.TextAlign.End)
                    } else if (pricing == f.at) {
                        var price by remember { mutableStateOf("") }
                        OutlinedTextField(price, { price = it.take(7) }, label = { Text("Total $", fontSize = 16.sp) }, singleLine = true, textStyle = TextStyle(fontSize = 22.sp, color = l.text), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.width(200.dp))
                        ChipButton("Save", prime = true, enabled = price.toDoubleOrNull() != null) { app.logbook.setFillUpPrice(f.at, price.toDouble()); pricing = null }
                    } else ChipButton("Add the price") { pricing = f.at }
                }
            }
        }
    }
}

/** A place's town ("Amarillo"), from Android's geocoder; null when it can't tell (no network, no geocoder). */
fun placeName(ctx: android.content.Context, p: Pair<Double, Double>): String? = runCatching {
    @Suppress("DEPRECATION")
    android.location.Geocoder(ctx, Locale.US).getFromLocation(p.first, p.second, 1)?.firstOrNull()?.let { a -> listOfNotNull(a.featureName?.takeIf { f -> f.any { it.isLetter() } && f != a.locality }, a.locality).joinToString(", ").ifBlank { null } }
}.getOrNull()
