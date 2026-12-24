package dev.hearthos.truck.ui.pages

import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.MediaStore
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.Warning
import dev.hearthos.truck.data.AppNotices
import dev.hearthos.truck.data.Brightness
import dev.hearthos.truck.data.HiddenNotices
import dev.hearthos.truck.data.Music
import dev.hearthos.truck.data.NavListener
import dev.hearthos.truck.data.Notice
import dev.hearthos.truck.data.PcFollow
import dev.hearthos.truck.data.PcPrinter
import dev.hearthos.truck.data.QuickSearch
import dev.hearthos.truck.data.StereoApp
import dev.hearthos.truck.data.StereoNav
import dev.hearthos.truck.data.StockBars
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkState
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.boards.Art
import dev.hearthos.truck.ui.boards.HearthTop
import dev.hearthos.truck.ui.boards.MediaIcon
import dev.hearthos.truck.ui.boards.musicWhyNot
import dev.hearthos.truck.ui.boards.nowPlaying
import dev.hearthos.truck.ui.boards.openNotificationAccess
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape
import dev.hearthos.truck.update.UpdateState
import dev.hearthos.truck.warnings
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** One thing search found: an app, a setting, a page, a PC, a place or music. */
class Found(val icon: String, val name: String, val about: String, val open: () -> Unit)

/** Search puts names that start with the words first, then the ones that have them anywhere. */
fun <T> rank(all: List<T>, words: String, name: (T) -> String, more: (T) -> String = { "" }): List<T> {
    val w = words.trim().lowercase()
    if (w.isEmpty()) return emptyList()
    return all.mapNotNull { x ->
        val n = name(x).lowercase()
        val at = when { n.startsWith(w) -> 0; n.split(' ').any { it.startsWith(w) } -> 1; w in n -> 2; w in more(x).lowercase() -> 3; else -> return@mapNotNull null }
        at to x
    }.sortedBy { it.first }.map { it.second }
}

/**
 * Search and quick settings, as on the PC (docs/mockups/hearth-truck-match-hearth, TruckArcade2 and TruckGlass2): the search box,
 * nine tiles, volume and brightness, what's playing, and notifications. Tap a tile to change it; hold it for its settings.
 */
@Composable
fun QuickPage(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    var words by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    val ask by QuickSearch.ask.collectAsState()
    // Search on the bar: the box is ready to type in
    LaunchedEffect(ask) { if (ask) { QuickSearch.ask.value = false; delay(150); runCatching { focus.requestFocus() } } }
    Column(Modifier.fillMaxSize()) {
        HearthTop("Quick", r, go)
        val shape = l.shape(34.dp)
        Column(
            Modifier.padding(start = 24.dp, end = 24.dp, bottom = 20.dp).fillMaxWidth().weight(1f).clip(shape).background(l.fx?.glass ?: l.panel).rim(l, shape).verticalScroll(rememberScrollState()).padding(28.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            val found = findAll(app, words, go)
            HearthSearch(words, "Apps, places, music and settings", 92.dp, 32.sp, focus, go = { found.firstOrNull()?.open?.invoke() }) { words = it }
            if (words.isNotBlank()) Results(found)
            else {
                app.settings.problem?.let { Text(it, color = l.warn, fontSize = 24.sp) }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Quick settings", color = l.text, fontSize = 34.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                    HearthButton("All settings", "h-settings") { go(Page.Settings) }
                }
                Tiles(app, s, go)
                HearthSlide("h-volume", ctl.vol?.let { if (it.muted) 0f else it.level.toFloat() / it.max.coerceAtLeast(1) }, "Volume") { v -> ctl.setVol((v * (ctl.vol?.max ?: 30)).toInt()) }
                BrightnessSlide(app)
                NowPlayingCard(app)
                Notifications(app, s, go)
            }
        }
    }
}

@Composable
private fun Results(found: List<Found>) {
    val l = LocalLook.current
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        found.forEachIndexed { k, f ->
            Row(Modifier.fillMaxWidth().hearthCard(k == 0).clickable(onClick = f.open).heightIn(min = 104.dp).padding(horizontal = 24.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Icon(f.icon, if (k == 0) l.ink else l.lit2, 44.dp)
                Column(Modifier.weight(1f)) {
                    Text(f.name, color = if (k == 0) l.ink else l.text, fontSize = 29.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(f.about, color = if (k == 0) l.ink else l.soft, fontSize = 23.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

/** Everything the words match: apps, settings and pages, PCs, then a place in Maps and music in the player (always there, so it's never a dead end). */
@Composable
private fun findAll(app: TruckApp, words: String, go: (Page) -> Unit): List<Found> {
    val ctx = LocalContext.current
    val apps by produceState(emptyList<StereoApp>()) { value = withContext(Dispatchers.IO) { StereoNav.apps(ctx) } }
    val link by HearthLink.state.collectAsState()
    val w = words.trim()
    if (w.isEmpty()) return emptyList()
    val s by app.settings.value.collectAsState()
    return buildList {
        rank(apps, w, { it.label }).take(5).forEach { a -> add(Found("h-apps", a.label, "App on the stereo") { StereoNav.open(ctx, a) }) }
        rank((link as? LinkState.Running)?.pcs.orEmpty(), w, { it.name }).forEach { p -> add(Found("h-desk", p.name, if (p.online) "Play this PC" else "Asleep: open Play a PC to wake it") { if (p.online) HearthLink.play(ctx.applicationContext, p.id, p.name) else go(Page.Laptop) }) }
        rank(SETTINGS, w, { it.name }, { it.words }).take(6).forEach { f -> add(Found(f.sec.icon, f.name, "Settings › ${f.sec.label}") { openSettings(go, f.key) }) }
        rank(FIND_PAGES, w, { it.title(s) }, { it.subtitle(s) }).take(4).forEach { p -> add(Found("h-truck", p.title(s), p.subtitle(s)) { go(p) }) }
        add(Found("h-pin", w, "Find it in Maps") { runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0?q=" + Uri.encode(w))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { go(Page.Maps) } })
        add(Found("h-music", w, "Play it") {
            val i = Intent(MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH).putExtra(android.app.SearchManager.QUERY, w).putExtra(MediaStore.EXTRA_MEDIA_FOCUS, "vnd.android.cursor.item/*").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            runCatching { ctx.startActivity(i) }.onFailure { android.widget.Toast.makeText(ctx, "No music app on the stereo can search. Get one, like Spotify or YouTube Music.", android.widget.Toast.LENGTH_LONG).show() }
        })
    }
}

/** The pages search can open. */
private val FIND_PAGES = listOf(Page.Truck, Page.Trip, Page.Towing, Page.Upkeep, Page.Map, Page.Recordings, Page.Codes, Page.Climate, Page.Apps, Page.OpenApps, Page.Theater, Page.Claude, Page.Laptop, Page.Xbox, Page.Gauges, Page.AllData)

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun QTile(icon: String, name: String, sub: String, on: Boolean, modifier: Modifier, hold: () -> Unit, tap: () -> Unit) {
    val l = LocalLook.current
    Row(
        modifier.height(128.dp).hearthCard(on).combinedClickable(onLongClick = hold, onClick = tap).padding(horizontal = 24.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Icon(icon, if (on) l.ink else l.text, 44.dp)
        Column {
            Text(name, color = if (on) l.ink else l.text, fontSize = 28.sp, lineHeight = 33.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(sub, color = if (on) l.ink else l.soft, fontSize = 23.sp, lineHeight = 28.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** What Bluetooth says: off, not allowed, on, or the phone or adapter that's connected (read live). */
fun bluetoothWords(ctx: android.content.Context): Pair<String, Boolean> = runCatching {
    val a = (ctx.getSystemService(android.content.Context.BLUETOOTH_SERVICE) as? android.bluetooth.BluetoothManager)?.adapter ?: return "Not on this stereo" to false
    if (!a.isEnabled) return "Off" to false
    val linked = a.bondedDevices.firstOrNull { d -> runCatching { d.javaClass.getMethod("isConnected").invoke(d) == true }.getOrDefault(false) }
    (linked?.name ?: "On") to true
}.getOrElse { "Not allowed yet" to false }

@Composable
private fun Tiles(app: TruckApp, s: TruckSettings, go: (Page) -> Unit) {
    val ctx = LocalContext.current
    val net by dev.hearthos.truck.data.Internet.now.collectAsState()
    val link by HearthLink.state.collectAsState()
    val fueling by app.fueling.active.collectAsState()
    val said by app.stockBars.collectAsState()
    // checked live: the stereo can keep its bars up whatever was asked
    val kept by dev.hearthos.truck.MainActivity.stereoBarsShowing.collectAsState()
    var bt by remember { mutableStateOf("…" to false) }
    LaunchedEffect(Unit) { while (true) { bt = withContext(Dispatchers.IO) { bluetoothWords(ctx) }; delay(3000) } }
    LaunchedEffect(Unit) { while (true) { withContext(Dispatchers.IO) { HearthLink.refresh(ctx.applicationContext) }; delay(4000) } }
    fun set(f: TruckSettings.() -> TruckSettings) { app.settings.change(f) }
    val on = (link as? LinkState.Running)?.pcs.orEmpty().count { it.online }
    val homeOurs = remember { StereoNav.currentHome(ctx)?.startsWith(ctx.packageName + "/") == true }
    val whyNot = StockBars.forGoodWhyNot(homeOurs, s.overlayBar, dev.hearthos.truck.ui.bar.OverlayBar.allowed(ctx))
    val dark = s.background == "dark"
    val tiles: List<@Composable (Modifier) -> Unit> = listOf(
        { m -> QTile("h-wifi", "Internet", net?.let { if (it.working) it.way.words else "No internet" } ?: "Checking…", net?.working == true, m, { openSettings(go, "internet") }) { openSettings(go, "internet") } },
        { m -> QTile("h-bt", "Bluetooth", bt.first, bt.second, m, { openSettings(go, "bluetooth") }) { runCatching { ctx.startActivity(Intent(android.provider.Settings.ACTION_BLUETOOTH_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { openSettings(go, "bluetooth") } } },
        { m -> QTile("h-link", "Hearth Link", when (val k = link) { is LinkState.Running -> if (k.pcs.isEmpty()) "Pair a PC" else if (on == 0) "PCs asleep" else "$on PC${if (on == 1) "" else "s"} on"; LinkState.Starting -> "Starting…"; else -> "Off" }, link is LinkState.Running, m, { openSettings(go, "devices") }) { go(Page.Laptop) } },
        { m -> QTile("h-moon", "Darker at night", if (s.darkerAtNight) "On, after sunset" else "Off", s.darkerAtNight, m, { openSettings(go, "night") }) { set { copy(darkerAtNight = !darkerAtNight) } } },
        { m -> QTile("h-quiet", "Quiet", if (s.quiet) "Serious ones only" else "Off", s.quiet, m, { openSettings(go, "warnings") }) { set { copy(quiet = !quiet) } } },
        { m -> QTile("h-volume", "Say warnings", if (s.speakWarnings) "On" else "Off", s.speakWarnings, m, { openSettings(go, "warnings") }) { set { copy(speakWarnings = !speakWarnings) } } },
        { m ->
            // off for good, or back: only his tap changes it (the owner, Dec 19); anything in the way opens its settings, which say what
            QTile("h-stereo", "Stereo's bars", if (s.stockBarsForGood) "Off for good" else if (kept == true && s.hideStereoBars) "The stereo kept them" else if (said?.startsWith("Couldn") == true) "Tap to see why" else "Showing", s.stockBarsForGood, m, { openSettings(go, "stock-bars-restart") }) {
                if (!s.stockBarsForGood && (whyNot != null || said?.startsWith("Couldn") == true)) { openSettings(go, "stock-bars-restart"); return@QTile }
                app.scope.launch(Dispatchers.IO) {
                    if (!s.stockBarsForGood) {
                        val words = StockBars.chooseForGood(app.filesDir)
                        if (words == StockBars.FOR_GOOD_WORDS) app.settings.change { copy(stockBarsOffAtRestart = true, stockBarsForGood = true, hideStockBarsEverywhere = false) } else StockBars.forGood = false
                        app.stockBars.value = words
                    } else {
                        val words = StockBars.bringBack(app.filesDir)
                        if (words == StockBars.ON_WORDS) app.settings.change { copy(stockBarsOffAtRestart = false, stockBarsForGood = false) } else StockBars.forGood = true
                        app.stockBars.value = words
                    }
                }
            }
        },
        { m -> QTile("h-fuel", "Fueling up", if (fueling != null) "Tap when done" else "Tap at the pump", fueling != null, m, { openSettings(go, "tank") }) { app.fuelTap() } },
        { m -> QTile("h-contrast", "Dark", when (s.background) { "dark" -> "On"; "light" -> "Off"; else -> "After sunset" }, dark, m, { openSettings(go, "look") }) { set { copy(background = if (dark) "light" else "dark", followPc = false) } } },
    )
    Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
        tiles.chunked(3).forEach { row -> Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(18.dp)) { row.forEach { it(Modifier.weight(1f)) } } }
    }
}

@Composable
private fun BrightnessSlide(app: TruckApp) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    var level by remember { mutableStateOf(Brightness.read(ctx)) }
    var need by remember { mutableStateOf(false) }
    var want by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(Unit) { while (true) { if (want == null) level = Brightness.read(ctx); delay(2000) } }
    // the last place the finger was, set once it rests (Shizuku takes a moment)
    LaunchedEffect(want) {
        val w = want ?: return@LaunchedEffect
        delay(60)
        need = !withContext(Dispatchers.IO) { Brightness.set(ctx, w) }
        level = Brightness.read(ctx); want = null
    }
    HearthSlide("h-sun", level?.let { it / 255f }, "Brightness") { v -> want = (v * 255).toInt() }
    if (need) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
        Text("Android asks you to let Hearth Truck change the brightness (once).", color = l.warn, fontSize = 24.sp, modifier = Modifier.weight(1f))
        HearthButton("Allow it", on = true) { Brightness.ask(ctx); need = false }
    }
}

@Composable
private fun NowPlayingCard(app: TruckApp) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val (n, _) = nowPlaying()
    val whyNot = musicWhyNot()
    Row(Modifier.fillMaxWidth().height(164.dp).hearthCard().padding(start = 20.dp, end = 28.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        Box(Modifier.size(122.dp).clip(l.shape(l.radius.dp)), contentAlignment = Alignment.Center) {
            Art(n, Modifier.fillMaxSize(), 0.dp, 0.sp)
            if (n?.art == null) Icon("h-music", Color.White, 56.dp)
        }
        Column(Modifier.weight(1f).clickable(enabled = n != null) { n?.let { Music.open(ctx, it.pkg) } }) {
            Text(n?.title?.ifBlank { n.app } ?: "Nothing playing", color = l.text, fontSize = 34.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(if (n != null) listOf(n.artist, "from ${n.app}").filter { it.isNotBlank() }.joinToString(", ") else whyNot ?: "Play something on the stereo and it shows here", color = l.soft, fontSize = 25.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (n != null) {
            fun key(kind: String, says: String, press: () -> Unit): @Composable () -> Unit = { Box(Modifier.size(76.dp).clickable(onClick = press).semantics { contentDescription = says }, contentAlignment = Alignment.Center) { MediaIcon(kind, l.text, 50.dp) } }
            key("prev", "Last song") { Music.previous() }()
            key(if (n.playing) "pause" else "play", if (n.playing) "Pause" else "Play") { Music.playPause() }()
            key("next", "Next song") { Music.next() }()
        } else if (whyNot != null) HearthButton("Allow it", on = true) { openNotificationAccess(ctx) }
        else HearthButton("Play") { Music.playPause() }
    }
}

/** What the truck itself has to say, as notifications (the same warnings the home shows). */
fun warningNotices(list: List<Warning>, go: (Page) -> Unit): List<Notice> = list.map { w ->
    val icon = when { w.key.startsWith("tire") -> "h-tire"; w.key == "coolant" -> "h-temp"; w.key == "trans" -> "h-gear"; w.key == "oil" -> "h-oil"; w.key.startsWith("door") -> "h-door"; w.key == "fuel" -> "h-fuel"; else -> "h-warn" }
    Notice("truck:" + w.key, icon, w.title.replace(" · ", ", "), w.about, "Show", { go(if (icon in setOf("h-tire", "h-door")) Page.Truck else Page.Gauges) })
}

@Composable
private fun Notifications(app: TruckApp, s: TruckSettings, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val trailer by app.logbook.activeTrailer.collectAsState()
    val up by app.updater.state.collectAsState()
    val posted by AppNotices.now.collectAsState()
    val hidden by HiddenNotices.hidden.collectAsState()
    val ctx = LocalContext.current
    var printers by remember { mutableStateOf(emptyList<PcPrinter>()) }
    var watch by remember { mutableStateOf<PcPrinter?>(null) }
    LaunchedEffect(Unit) { while (true) { printers = withContext(Dispatchers.IO) { runCatching { PcFollow.printers(app) }.getOrDefault(emptyList()) }.filter { it.printing }; delay(30_000) } }
    val all = buildList {
        addAll(warningNotices(warnings(r, s, trailer.isNotEmpty()), go))
        (up as? UpdateState.Available)?.let { u ->
            val key = "update"
            lateinit var me: Notice
            me = Notice(key, "h-store", "Hearth Truck update", "${u.release.version} is ready, tap to install it", "Later", { HiddenNotices.hide(me) }, { openSettings(go, "updates") }, stamp = u.release.version)
            add(me)
        }
        printers.forEach { p -> add(Notice("print:" + p.name, "h-printer", p.title, p.about, "Watch", { watch = p }, stamp = p.file)) }
        posted.forEach { p ->
            val label = runCatching { ctx.packageManager.getApplicationLabel(ctx.packageManager.getApplicationInfo(p.pkg, 0)).toString() }.getOrDefault("")
            add(Notice("app:" + p.key, "h-info", p.title, listOf(label, p.text).filter { it.isNotBlank() }.joinToString(": "), if (p.open != null) "Open" else "Clear", { p.open?.invoke() ?: NavListener.clear(p.key) }, stamp = p.title + p.text))
        }
    }
    val showing = HiddenNotices.showing(all, hidden)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("Notifications", color = l.text, fontSize = 34.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
        if (showing.isNotEmpty()) HearthButton("Clear all") {
            showing.forEach { HiddenNotices.hide(it) }
            posted.filter { it.clearable }.forEach { NavListener.clear(it.key) }
        }
    }
    if (showing.isEmpty()) Text("Nothing new", color = l.soft, fontSize = 26.sp)
    showing.forEach { n ->
        Row(Modifier.fillMaxWidth().hearthCard().clickable(onClick = n.open).heightIn(min = 112.dp).padding(horizontal = 24.dp, vertical = 18.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            Icon(n.icon, l.lit2, 44.dp)
            Column(Modifier.weight(1f)) {
                Text(n.title, color = l.text, fontSize = 29.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(n.about, color = l.soft, fontSize = 24.sp, lineHeight = 29.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            HearthButton(n.button, height = 66.dp, size = 25.sp) { n.act() }
        }
    }
    watch?.let { p -> WatchPrint(app, p) { watch = null } }
}

/** Watch: the printer's own camera through your PC (a new picture every few seconds), and how far along it is. */
@Composable
private fun WatchPrint(app: TruckApp, start: PcPrinter, close: () -> Unit) {
    val l = LocalLook.current
    var p by remember { mutableStateOf(start) }
    var pic by remember { mutableStateOf<Bitmap?>(null) }
    var looked by remember { mutableStateOf(false) }
    LaunchedEffect(start.name) {
        while (true) {
            withContext(Dispatchers.IO) {
                PcFollow.printers(app, picture = true).firstOrNull { it.name == start.name }?.let { n -> p = n; if (n.picture.isNotBlank()) PcFollow.picture(app, n.picture)?.let { pic = it } }
            }
            looked = true
            delay(4000)
        }
    }
    androidx.compose.ui.window.Dialog(onDismissRequest = close) {
        val shape = l.shape(26.dp)
        Column(Modifier.fillMaxWidth().clip(shape).background(l.panel).rim(l, shape).padding(28.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            Text(p.title, color = l.text, fontSize = 34.sp, fontWeight = FontWeight.Bold)
            Text(p.about, color = l.soft, fontSize = 25.sp)
            val b = pic
            if (b != null) Image(b.asImageBitmap(), "The printer's camera", Modifier.fillMaxWidth().height(520.dp).clip(l.shape(14.dp)), contentScale = ContentScale.Crop)
            else Text(if (looked) "No picture from the printer's camera. Your PC has to be on, at home with the printer." else "Asking your PC for a picture…", color = l.soft, fontSize = 25.sp)
            HearthButton("Close", on = true, modifier = Modifier.align(Alignment.End), press = close)
        }
    }
}
