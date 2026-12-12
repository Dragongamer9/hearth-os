package dev.hearthos.truck.ui.theater

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.theater.AdBlock
import dev.hearthos.theater.Item
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.DriveGate
import dev.hearthos.truck.data.TheaterSite
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.boards.GlowDot
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.StripPill
import dev.hearthos.truck.ui.boards.clock
import dev.hearthos.truck.ui.boards.nowMillis
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.delay

/** The truck's driving state for Theater, looked at twice a second (DriveGate; Settings › Theater's switch). */
@Composable
fun rememberDrive(app: TruckApp): DriveGate.State {
    val s by app.settings.value.collectAsState()
    val gate = remember { DriveGate.Gate() }
    var st by remember { mutableStateOf(gate.now(s.theaterPauseWhileDriving, TruckData.readings.value)) }
    LaunchedEffect(s.theaterPauseWhileDriving) {
        while (true) { st = gate.now(s.theaterPauseWhileDriving, TruckData.readings.value); delay(500) }
    }
    return st
}

/** "Parked · P · 0 mph" (green) or "Moving · 38 mph · D" (amber): the real state, never a guess. */
@Composable
fun DrivePill(d: DriveGate.State, onClick: (() -> Unit)? = null) {
    val l = LocalLook.current
    StripPill(onClick = onClick) {
        GlowDot(if (d.video && d.why != DriveGate.Why.Off) l.good else if (d.why == DriveGate.Why.Off) l.soft else l.warn)
        Text(
            when (d.why) {
                DriveGate.Why.Parked -> listOfNotNull("Parked", d.gear, d.mph?.let { "${Math.round(it)} mph" }).joinToString(" · ")
                DriveGate.Why.Off -> "Video while driving: on" + (d.mph?.let { " · ${Math.round(it)} mph" } ?: "")
                DriveGate.Why.Checking -> "Checking the speed"
                DriveGate.Why.NoSpeed -> "Speed not read"
                else -> listOfNotNull(d.why.words, d.mph?.let { "${Math.round(it)} mph" }, d.gear).joinToString(" · ")
            }, color = l.text, fontSize = 24.sp, maxLines = 1,
        )
    }
}

/** The shield: ads and pop-ups the blocker stopped today. */
@Composable
fun Shield(app: TruckApp, short: Boolean = false) {
    val l = LocalLook.current
    val on = app.settings.value.collectAsState().value.theaterAdBlock
    var n by remember { mutableIntStateOf(AdBlock.todayCount()) }
    LaunchedEffect(Unit) { while (true) { n = AdBlock.todayCount(); delay(2000) } }
    val shape = RoundedCornerShape(999.dp)
    Row(Modifier.clip(shape).border(1.dp, (if (on) l.good else l.muted).copy(alpha = 0.4f), shape).padding(horizontal = 18.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Icon("shield", if (on) l.good else l.muted, 28.dp, stroke = 2f)
        Text(if (!on) "Blocker off" else if (short) "$n stopped" else "$n ads and pop-ups stopped today", color = if (on) l.good else l.muted, fontSize = 20.sp, maxLines = 1)
    }
}

/** Theater's top: the time, the date, the truck's state, and Quick. */
@Composable
fun TheaterTop(app: TruckApp, d: DriveGate.State, quick: () -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    Row(Modifier.fillMaxWidth().height(92.dp).padding(horizontal = 40.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
        Text(clock(t), color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Light)
        Text(clock(t, "EEE, MMM d"), color = l.soft, fontSize = 25.sp)
        Spacer(Modifier.weight(1f))
        DrivePill(d)
        StripPill(onClick = quick) { Icon("gear", l.soft, 30.dp); Text("Quick", color = l.soft, fontSize = 25.sp) }
    }
}

/** A big rounded button of Theater (Watch, Favorite, Turn off / Keep on). */
@Composable
fun ActButton(text: String, modifier: Modifier = Modifier, prime: Boolean = false, icon: String? = null, iconColor: Color? = null, enabled: Boolean = true, height: Dp = 96.dp, size: TextUnit = 27.sp, onClick: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(28.dp)
    Row(
        modifier.height(height).clip(shape)
            .background(if (prime && enabled) Brush.horizontalGradient(listOf(l.accent, mix(l.accent, l.fx?.rpmA ?: l.accent, 0.5f))) else Brush.horizontalGradient(listOf(l.fx?.glass ?: l.panel, l.fx?.glass ?: l.panel)))
            .border(1.dp, if (prime) Color.Transparent else (l.fx?.edge ?: l.line), shape)
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 26.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center,
    ) {
        val fg = if (!enabled) l.muted else if (prime) inkOn(l.accent) else l.text
        if (icon != null) { Icon(icon, iconColor ?: fg, 36.dp, stroke = 2f); Spacer(Modifier.width(14.dp)) }
        Text(text, color = fg, fontSize = size, fontWeight = if (prime) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** Dark or light words on a color (the accent's buttons). */
fun inkOn(c: Color): Color = if (c.red * 0.3f + c.green * 0.59f + c.blue * 0.11f > 0.55f) Color(0xFF06122A) else Color.White

/** A shelf chip (All, Anime, TV…). */
@Composable
fun ShelfChip(text: String, on: Boolean, onClick: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(32.dp)
    Box(
        Modifier.height(64.dp).clip(shape).background(if (on) Brush.horizontalGradient(listOf(l.accent, mix(l.accent, l.fx?.rpmA ?: l.accent, 0.5f))) else Brush.horizontalGradient(listOf(l.fx?.glass ?: l.panel, l.fx?.glass ?: l.panel)))
            .border(1.dp, if (on) Color.Transparent else (l.fx?.edge ?: l.line), shape).clickable(onClick = onClick).padding(horizontal = 28.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = if (on) inkOn(l.accent) else l.soft, fontSize = 24.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal) }
}

/** The colors a card without a poster gets (from its name, so it's always the same). */
private val ART = listOf(0xFFFF8AD8 to 0xFF7A5CFF, 0xFFFFB347 to 0xFFFF5D7A, 0xFF5CF2B0 to 0xFF2FB7FF, 0xFF9B8CFF to 0xFF2A2F55, 0xFFFF9A3C to 0xFF7A2AA0, 0xFF6FE8FF to 0xFF3C5AFF, 0xFFFFD36B to 0xFFE0731F, 0xFFFF5D7A to 0xFF3A0A4F)
fun artColors(name: String): List<Color> = ART[Math.floorMod(name.hashCode(), ART.size)].let { (a, b) -> listOf(Color(a), Color(b)) }

/** A poster (or its name on its colors while it loads, or when the site has none), with a star and a progress bar. */
@Composable
fun Poster(app: TruckApp, item: Item, w: Dp, h: Dp, fav: Boolean = false, progress: Double = 0.0, nameSize: TextUnit = 24.sp) {
    val l = LocalLook.current
    val img = rememberPoster(app, item.image)
    val shape = RoundedCornerShape(20.dp)
    Box(Modifier.size(w, h).clip(shape).background(Brush.linearGradient(artColors(item.title))).border(1.dp, l.fx?.edge ?: l.line, shape)) {
        if (img != null) Image(img, contentDescription = item.title, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
        else Text(item.title, color = Color.White, fontSize = nameSize, fontWeight = FontWeight.SemiBold, lineHeight = (nameSize.value * 1.15f).sp, maxLines = 3, overflow = TextOverflow.Ellipsis, modifier = Modifier.align(Alignment.BottomStart).padding(14.dp))
        if (fav) Box(Modifier.align(Alignment.TopEnd).padding(10.dp).size(44.dp).clip(RoundedCornerShape(22.dp)).background(Color(0xB3050818)), contentAlignment = Alignment.Center) { Icon("star", Color(0xFFFFD36B), 28.dp, stroke = 2.2f) }
        if (progress > 0.005) Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(8.dp).background(Color(0x73000000))) {
            Box(Modifier.fillMaxWidth(progress.toFloat().coerceIn(0f, 1f)).fillMaxHeight().background(l.accent))
        }
    }
}

/** A card in a row: the poster, the name and a line under it. Tap: its page; hold: its options. */
@Composable
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
fun TitleCard(app: TruckApp, item: Item, sub: String, w: Dp, h: Dp, fav: Boolean = false, progress: Double = 0.0, nameSize: TextUnit = 24.sp, hold: (() -> Unit)? = null, tap: () -> Unit) {
    val l = LocalLook.current
    Column(Modifier.width(w).combinedClickable(onLongClick = hold, onClick = tap), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Poster(app, item, w, h, fav, progress, nameSize)
        Text(item.title, color = l.text, fontSize = 23.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(sub, color = l.soft, fontSize = 19.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A row's heading: its name, a note, and See all › when there's more than fits. */
@Composable
fun RowHead(name: String, note: String = "", more: (() -> Unit)? = null) {
    val l = LocalLook.current
    Row(Modifier.fillMaxWidth().padding(horizontal = 40.dp), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(name, color = l.text, fontSize = 30.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        if (note.isNotEmpty()) Text(note, color = l.soft, fontSize = 21.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
        Spacer(Modifier.weight(1f))
        if (more != null) Text("See all ›", color = l.accent, fontSize = 22.sp, modifier = Modifier.clickable(onClick = more).padding(vertical = 4.dp))
    }
}

/** A row of cards you swipe sideways. */
@Composable
fun <T> CardRow(list: List<T>, card: @Composable (T) -> Unit) {
    LazyRow(Modifier.fillMaxWidth(), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 40.dp), horizontalArrangement = Arrangement.spacedBy(22.dp)) {
        items(list) { card(it) }
    }
}

/** Grey cards while a site is being read ("Reading the site…"). */
@Composable
fun ReadingRow(name: String) {
    val l = LocalLook.current
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        RowHead(name, "Reading the site…")
        Row(Modifier.padding(horizontal = 40.dp), horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            repeat(6) { Box(Modifier.size(170.dp, 160.dp).clip(RoundedCornerShape(20.dp)).background(l.soft.copy(alpha = 0.12f))) }
        }
    }
}

/** A site's tile in Your sites: its letter on its color, its name, what it has. */
@Composable
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
fun SiteTile(site: TheaterSite, about: String, hold: () -> Unit, tap: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(26.dp)
    Column(Modifier.size(250.dp, 190.dp).clip(shape).background(l.fx?.glass ?: l.panel).border(1.dp, l.fx?.edge ?: l.line, shape).combinedClickable(onLongClick = hold, onClick = tap).padding(22.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.size(56.dp).clip(RoundedCornerShape(16.dp)).background(artColors(site.name)[1]), contentAlignment = Alignment.Center) {
            Text(site.name.take(1).uppercase(), color = Color.White, fontSize = 26.sp, fontWeight = FontWeight.Bold)
        }
        Spacer(Modifier.height(6.dp))
        Text(site.name, color = l.text, fontSize = 24.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Lab(about, 19.sp)
    }
}

/** The dashed Add a site tile. */
@Composable
fun AddTile(tap: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(26.dp)
    Box(Modifier.size(250.dp, 190.dp).clip(shape).border(1.5.dp, l.accent.copy(alpha = 0.5f), shape).clickable(onClick = tap), contentAlignment = Alignment.Center) {
        Text("＋ Add a site", color = l.accent, fontSize = 24.sp)
    }
}

/** A sheet over the page (dimmed behind; a tap outside closes it). */
@Composable
fun Sheet(close: () -> Unit, top: Dp = 300.dp, content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    val l = LocalLook.current
    Box(Modifier.fillMaxSize().background(Color(0xA802040E)).clickable(interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null, onClick = close)) {
        Column(
            Modifier.padding(start = 70.dp, end = 70.dp, top = top).fillMaxWidth().clip(RoundedCornerShape(36.dp)).background(mix(l.fx?.bgMid ?: l.bg, l.accent, 0.08f))
                .border(1.dp, l.accent.copy(alpha = 0.45f), RoundedCornerShape(36.dp))
                .clickable(interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null) {}.padding(50.dp),
            verticalArrangement = Arrangement.spacedBy(22.dp), content = content,
        )
    }
}

/** "8:15 pm yesterday" style: when you last opened something. */
fun whenWords(t: Long, now: Long = System.currentTimeMillis()): String {
    val day = 24 * 3600 * 1000L
    val cal = java.util.Calendar.getInstance().apply { timeInMillis = now; set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0); set(java.util.Calendar.MILLISECOND, 0) }
    val midnight = cal.timeInMillis
    val time = clock(t, "h:mm a").lowercase()
    return when {
        t >= midnight -> "today, $time"
        t >= midnight - day -> "yesterday, $time"
        t >= midnight - 6 * day -> clock(t, "EEEE") + ", $time"
        else -> clock(t, "MMM d")
    }
}
