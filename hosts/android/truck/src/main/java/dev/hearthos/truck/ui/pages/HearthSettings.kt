package dev.hearthos.truck.ui.pages

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.BuildConfig
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.Brightness
import dev.hearthos.truck.data.ColorChoice
import dev.hearthos.truck.data.HearthLook
import dev.hearthos.truck.data.LOOK_LAYOUTS
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.NavListener
import dev.hearthos.truck.data.PcFollow
import dev.hearthos.truck.data.TextSize
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.backToBefore
import dev.hearthos.truck.data.followed
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkState
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalBaseDensity
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.onBrush
import dev.hearthos.truck.ui.boards.BigSwitch
import dev.hearthos.truck.ui.boards.HearthTop
import dev.hearthos.truck.ui.boards.openNotificationAccess
import dev.hearthos.truck.ui.boards.storeWords
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/** Settings' sections, with the PC's names, then Hearth's own (red flag 24); `about`: the line under the name. */
enum class Sec(val icon: String, val label: String, val about: String, val hearth: Boolean = false) {
    System("h-desk", "System", "Starting, the home screen and this stereo"),
    Bluetooth("h-bt", "Bluetooth & devices", "Your phone and the truck's adapter"),
    Network("h-wifi", "Network & internet", "The cloud SIM and Wi-Fi"),
    Personal("h-contrast", "Personalization", "The same as on your PC"),
    Apps("h-files", "Apps", "Everything on the stereo"),
    Accounts("h-user", "Accounts", "Who's signed in on the stereo"),
    Time("h-clock", "Time & language", "The clock and the words"),
    Access("h-helper", "Accessibility", "Easier to read, and said out loud"),
    Privacy("h-lock", "Privacy & security", "What Hearth Truck may use, checked now"),
    Updates("h-download", "Updates", "Hearth Truck's own"),
    Truck("h-truck", "Truck & gauges", "Your truck, its data and warnings", true),
    Bars("h-stereo", "Stereo and bars", "The stereo's own bars and Hearth's", true),
    Theater("h-film", "Theater", "Your video sites", true),
    Play("h-play", "Remote play", "Your PCs on this screen", true),
    Devices("h-link", "Your devices", "Everything on Hearth Link", true),
    Ai("h-chat", "AI and Claude", "Talk to Claude, and let him work here", true),
    Store("h-store", "Hearth Store", "What Hearth keeps up to date here", true),
    Help("h-doc", "Help & logs", "Send logs, or start over", true),
}

/** A setting search can find: its row (SettingsSpot's keys), its name, its section, and other words for it. */
class Finds(val key: String, val name: String, val sec: Sec, val words: String = "")

/** Every row a link or search opens, and the section it's in (HearthLookTests keeps it complete). */
val SETTINGS: List<Finds> = listOf(
    Finds("look", "Look", Sec.Personal, "arcade glass solid theme dark light colors"), Finds("follow-pc", "Follow my PC", Sec.Personal, "theme same as pc sync"),
    Finds("style", "Home layout and bottom bar", Sec.Personal, "layouts bars style cockpit outrun"), Finds("night", "Darker at night", Sec.Personal, "dim sunset"),
    Finds("wallpaper", "Wallpaper", Sec.Personal, "background picture"), Finds("text-size", "Text size", Sec.Access, "bigger letters large"),
    Finds("brightness", "Brightness", Sec.System, "screen light dim"), Finds("open-on-start", "Open when the truck starts", Sec.System, "boot start"),
    Finds("home-screen", "Make Hearth Truck the home screen", Sec.System, "launcher default"), Finds("shizuku-no-wifi", "Shizuku: starts by itself", Sec.System, "shizuku adb"),
    Finds("shizuku-boot", "Wireless debugging at start", Sec.System, "shizuku adb wi-fi"),
    Finds("bluetooth", "Bluetooth", Sec.Bluetooth, "phone pair"), Finds("internet", "Internet", Sec.Network, "wi-fi sim cloud data hotspot obd"),
    Finds("apps", "Apps", Sec.Apps, "programs"), Finds("accounts", "Accounts", Sec.Accounts, "google sign in"), Finds("clock", "Clock and language", Sec.Time, "time zone date"),
    Finds("permissions", "What Hearth Truck may use", Sec.Privacy, "permissions location notifications allow"), Finds("updates", "Updates", Sec.Updates, "version test main channel"),
    Finds("tank", "Tank size", Sec.Truck, "fuel gallons"), Finds("truck-data", "Where readings come from", Sec.Truck, "can box obd adapter gauges"),
    Finds("obd-pause", "Pause OBD", Sec.Truck, "adapter"), Finds("warnings", "Warnings", Sec.Truck, "say out loud hot tire oil"),
    Finds("hide-bars", "Hide the stereo's bars", Sec.Bars, "bottom"), Finds("door-popup", "Hide the stereo's door pop-up", Sec.Bars, "doors"),
    Finds("bar-room", "Other apps and our bar", Sec.Bars, "full screen space"), Finds("stock-bars", "Hide the stereo's bars in every app", Sec.Bars),
    Finds("stock-bars-restart", "The stereo's bottom bars", Sec.Bars, "off for good"), Finds("stock-bars-back", "Bring the stock bars back", Sec.Bars),
    Finds("quick-switch", "Switch between Stereo, Maps and Music", Sec.Bars, "swap"), Finds("theater", "Theater", Sec.Theater, "video driving ads"),
    Finds("devices", "Your devices", Sec.Devices, "hearth link pair pc"), Finds("claude", "Talk to Claude and the Bridge", Sec.Ai, "shizuku screen control ai"),
    Finds("store", "Hearth Store", Sec.Store, "apps updates"), Finds("logs", "Send logs", Sec.Help, "help problem report bug"),
)

/** The section a row is in (System for one that isn't known; openSettings logs those). */
fun sectionOf(key: String?): Sec? = key?.let { k -> SETTINGS.firstOrNull { it.key == k }?.sec }

/** The section last open, so coming back to Settings is where he was (this drive only). */
object SettingsAt { val sec = MutableStateFlow(Sec.Personal) }

/** Settings, laid out as on the PC (docs/mockups/hearth-truck-match-hearth, TruckArcade3 and TruckGlass3): the sections down the side, one open. */
@Composable
fun SettingsPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val sec by SettingsAt.sec.collectAsState()
    var words by remember { mutableStateOf("") }
    // a link opens Settings at its row (SettingsLink.kt; the owner, Dec 12), in its section
    val target by SettingsSpot.target.collectAsState()
    LaunchedEffect(target) { sectionOf(target)?.let { SettingsAt.sec.value = it; words = "" } }
    val spots = remember(sec) { SpotRows() }
    val scroll = remember(sec) { androidx.compose.foundation.ScrollState(0) }
    ScrollToSpot(spots, scroll)
    Column(Modifier.fillMaxSize()) {
        HearthTop("Settings", r, go)
        val shape = l.shape(34.dp)
        Column(
            Modifier.padding(start = 24.dp, end = 24.dp, bottom = 20.dp).fillMaxWidth().weight(1f).clip(shape).background(l.fx?.glass ?: l.panel).rim(l, shape).padding(26.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Settings", color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Bold, modifier = Modifier.width(346.dp).padding(start = 18.dp))
                val hits = rank(SETTINGS, words, { it.name }, { it.words })
                HearthSearch(words, "Find a setting", 78.dp, 27.sp, go = { hits.firstOrNull()?.let { openSettings(go, it.key) } }) { words = it }
            }
            Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                SideList(sec) { SettingsAt.sec.value = it; words = "" }
                Column(Modifier.weight(1f).fillMaxHeight().onGloballyPositioned { spots.top = it }.verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(24.dp)) {
                    if (words.isNotBlank()) {
                        val hits = rank(SETTINGS, words, { it.name }, { it.words })
                        if (hits.isEmpty()) Text("No setting has \"${words.trim()}\" in it. Try another word.", color = l.soft, fontSize = 26.sp)
                        else Column(Modifier.fillMaxWidth().hearthCard().padding(horizontal = 24.dp)) {
                            hits.forEachIndexed { k, f -> Box(Modifier.clickable { openSettings(go, f.key) }) { HearthRow(f.sec.icon, f.name, f.sec.label, line = k > 0) } }
                        }
                    } else {
                        Column {
                            Text(sec.label, color = l.text, fontSize = 42.sp, lineHeight = 48.sp, fontWeight = FontWeight.Bold)
                            Text(sec.about, color = l.soft, fontSize = 25.sp)
                        }
                        CompositionLocalProvider(LocalSpotRows provides spots) { Section(app, go, sec) }
                    }
                    Spacer(Modifier.height(10.dp))
                }
            }
        }
    }
}

@Composable
private fun SideList(sec: Sec, pick: (Sec) -> Unit) {
    val l = LocalLook.current
    Column(Modifier.width(322.dp).fillMaxHeight().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Sec.entries.forEach { x ->
            if (x == Sec.Truck) Text("Hearth", color = l.lit2, fontSize = 23.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 18.dp, top = 20.dp, bottom = 8.dp))
            val on = x == sec
            Row(
                Modifier.fillMaxWidth().height(66.dp).clip(l.shape(l.radius.dp)).background(if (on) l.onBrush() else SolidColor(Color.Transparent)).clickable { pick(x) }.padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Icon(x.icon, if (on) l.ink else l.text, 32.dp)
                Text(x.label, color = if (on) l.ink else l.text, fontSize = 25.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Medium, maxLines = 1)
            }
        }
    }
}

/** The rows from before, a little bigger than the screen's own units so they match this page's. */
@Composable
private fun Older(app: TruckApp, go: (Page) -> Unit, sec: Sec) {
    val d = LocalDensity.current
    val base = LocalBaseDensity.current ?: d
    CompositionLocalProvider(LocalDensity provides Density(maxOf(base.density, d.density * 1.55f), base.fontScale)) { SettingsCards(app, go, sec) }
}

@Composable
private fun Group(content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) = Column(Modifier.fillMaxWidth().hearthCard().padding(horizontal = 24.dp, vertical = 4.dp), content = content)

private fun open(ctx: Context, action: String) { runCatching { ctx.startActivity(Intent(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { android.widget.Toast.makeText(ctx, "This stereo has no page for that in Android's settings.", android.widget.Toast.LENGTH_LONG).show() } }

@Composable
private fun Section(app: TruckApp, go: (Page) -> Unit, sec: Sec) {
    val ctx = LocalContext.current
    val s by app.settings.value.collectAsState()
    val link by HearthLink.state.collectAsState()
    when (sec) {
        Sec.Personal -> Personalization(app, go)
        Sec.System -> {
            var level by remember { mutableStateOf(Brightness.read(ctx)) }
            var need by remember { mutableStateOf(false) }
            val scope = rememberCoroutineScope()
            Column(Modifier.spot("brightness"), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("Brightness", color = LocalLook.current.text, fontSize = 30.sp, fontWeight = FontWeight.Bold)
                HearthSlide("h-sun", level?.let { it / 255f }, "Brightness") { v -> scope.launch { need = !withContext(Dispatchers.IO) { Brightness.set(ctx, (v * 255).toInt()) }; level = Brightness.read(ctx) } }
                if (need) HearthButton("Let Hearth Truck change the brightness", on = true) { Brightness.ask(ctx); need = false }
            }
            Older(app, go, sec)
            Group {
                HearthRow("h-info", "This stereo", "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}, Android ${android.os.Build.VERSION.RELEASE}", line = false)
                HearthRow("h-truck", "Hearth Truck", BuildConfig.VERSION_NAME)
            }
        }
        Sec.Bluetooth -> {
            val bt by produceState("Checking…" to false) { while (true) { value = withContext(Dispatchers.IO) { bluetoothWords(ctx) }; delay(3000) } }
            val adapter by app.obd.state.collectAsState()
            Group {
                HearthRow("h-bt", "Bluetooth", bt.first, line = false, spot = "bluetooth") { HearthButton("Open", height = 64.dp) { open(ctx, Settings.ACTION_BLUETOOTH_SETTINGS) } }
                HearthRow("h-gear", "The truck's adapter (OBD-II)", adapter.words) { HearthButton("Find truck data", height = 64.dp) { go(Page.FindData) } }
            }
        }
        Sec.Apps -> {
            val n by produceState<Int?>(null) { value = withContext(Dispatchers.IO) { dev.hearthos.truck.data.StereoNav.apps(ctx).size } }
            Group {
                HearthRow("h-apps", "Every app", n?.let { "$it on the stereo" } ?: "Counting…", line = false, spot = "apps") { HearthButton("Open", height = 64.dp) { go(Page.Apps) } }
                HearthRow("h-files", "Open now", "Switch to one, or close it") { HearthButton("Open", height = 64.dp) { go(Page.OpenApps) } }
                HearthRow("h-download", "Manage and remove", "Android's own list") { HearthButton("Open", height = 64.dp) { open(ctx, Settings.ACTION_APPLICATION_SETTINGS) } }
            }
            Older(app, go, sec)
        }
        Sec.Accounts -> Group {
            HearthRow("h-user", "Accounts on this stereo", "Google and others sign in through Android. Hearth Truck has no account of its own.", line = false, spot = "accounts") { HearthButton("Open", height = 64.dp) { open(ctx, Settings.ACTION_SYNC_SETTINGS) } }
            HearthRow("h-link", "Hearth Link", (link as? LinkState.Running)?.let { "This truck is \"${it.name}\" to your PCs" } ?: "Not running") { HearthButton("Your devices", height = 64.dp) { SettingsAt.sec.value = Sec.Devices } }
        }
        Sec.Time -> Group {
            val now = dev.hearthos.truck.ui.boards.nowMillis()
            HearthRow("h-clock", "Clock", dev.hearthos.truck.ui.boards.clock(now, "h:mm a, EEEE, MMMM d") + ", " + java.util.TimeZone.getDefault().getDisplayName(false, java.util.TimeZone.LONG), line = false, spot = "clock") { HearthButton("Change", height = 64.dp) { open(ctx, Settings.ACTION_DATE_SETTINGS) } }
            HearthRow("h-globe", "Language", java.util.Locale.getDefault().displayLanguage) { HearthButton("Change", height = 64.dp) { open(ctx, Settings.ACTION_LOCALE_SETTINGS) } }
            HearthRow("h-doc", "Units", "Miles, gallons, °F and psi")
        }
        Sec.Access -> Group {
            TextSizeRow(app, s, line = false)
            HearthRow("h-volume", "Say warnings out loud", "Hot engine, low tire, low oil") { BigSwitch(s.speakWarnings) { v -> app.settings.change { copy(speakWarnings = v) } } }
            HearthRow("h-helper", "Android's own", "Bigger touch targets, screen reader and more") { HearthButton("Open", height = 64.dp) { open(ctx, Settings.ACTION_ACCESSIBILITY_SETTINGS) } }
        }
        Sec.Privacy -> Permissions(app)
        Sec.Play -> { Group { Spacer(Modifier.height(14.dp)); PcsBlock(go); Spacer(Modifier.height(14.dp)) }; Older(app, go, sec) }
        Sec.Devices -> {
            LaunchedEffect(Unit) { while (true) { withContext(Dispatchers.IO) { HearthLink.refresh(ctx.applicationContext) }; delay(4000) } }
            Column(Modifier.spot("devices"), verticalArrangement = Arrangement.spacedBy(24.dp)) {
                Group {
                    when (val k = link) {
                        is LinkState.Running -> {
                            HearthRow("h-truck", k.name, "This truck", line = false)
                            k.pcs.forEach { p -> HearthRow(if (p.kind == "tv") "h-film" else if (p.kind == "phone") "h-user" else "h-desk", p.name, if (p.online) "On" else "Asleep or off") { if (p.online) HearthButton("Play", height = 64.dp) { HearthLink.play(ctx.applicationContext, p.id, p.name) } } }
                            HearthRow("h-link", "Add a device", "Pair one of your PCs with this truck") { HearthButton("Pair", on = true, height = 64.dp) { go(Page.Laptop) } }
                        }
                        LinkState.Starting -> HearthRow("h-link", "Hearth Link", "Starting on this screen…", line = false)
                        LinkState.NotHere -> HearthRow("h-link", "Hearth Link", "It isn't in this copy of Hearth Truck.", line = false) { HearthButton("Updates", height = 64.dp) { openSettings(go, "updates") } }
                        is LinkState.Broken -> HearthRow("h-link", "Hearth Link", k.why, line = false) { HearthButton("Try again", on = true, height = 64.dp) { app.scope.launch(Dispatchers.IO) { HearthLink.start(ctx.applicationContext); HearthLink.refresh(ctx.applicationContext) } } }
                    }
                }
            }
        }
        Sec.Store -> Group {
            val up by app.updater.state.collectAsState()
            HearthRow("h-truck", "Hearth Truck", BuildConfig.VERSION_NAME + ", " + storeWords(up).lowercase(), line = false, spot = "store") { HearthButton("Updates", height = 64.dp) { openSettings(go, "updates") } }
            HearthRow("h-link", "Hearth Link", if (HearthLink.available(ctx)) "Comes with Hearth Truck and updates with it" else "Not in this copy")
            HearthRow("h-film", "Theater", "Comes with Hearth Truck and updates with it") { HearthButton("Open", height = 64.dp) { go(Page.Theater) } }
        }
        else -> Older(app, go, sec)
    }
}

/** What Hearth Truck may use, each read from Android now, with the button that changes it. */
@Composable
private fun Permissions(app: TruckApp) {
    val ctx = LocalContext.current
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) { while (true) { delay(2000); tick++ } }
    val shizuku by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
    fun has(p: String) = ctx.checkSelfPermission(p) == android.content.pm.PackageManager.PERMISSION_GRANTED
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { tick++ }
    val mine = { runCatching { ctx.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + ctx.packageName)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }; Unit }
    val t = tick
    Column(Modifier.spot("permissions")) {
        Group {
            @Composable fun row(icon: String, name: String, why: String, on: Boolean, first: Boolean = false, allow: () -> Unit) =
                HearthRow(icon, name, (if (on) "Allowed. " else "Not allowed. ") + why, line = !first) { HearthButton(if (on) "Change" else "Allow", on = !on, height = 64.dp) { if (on) mine() else allow() } }
            val loc = remember(t) { has(android.Manifest.permission.ACCESS_FINE_LOCATION) }
            row("h-pin", "Location", "Sunset, trips on the map, and speed from GPS.", loc, true) { ask.launch(arrayOf(android.Manifest.permission.ACCESS_FINE_LOCATION, android.Manifest.permission.ACCESS_COARSE_LOCATION)) }
            row("h-quiet", "Notifications", "What's playing, the next turn, and the list in quick settings.", remember(t) { NavListener.allowed(ctx) }) { openNotificationAccess(ctx) }
            row("h-stereo", "Over other apps", "Hearth's bar while another app is in front.", remember(t) { dev.hearthos.truck.ui.bar.OverlayBar.allowed(ctx) }) { runCatching { ctx.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + ctx.packageName)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
            row("h-sun", "Brightness", "The slider in quick settings.", remember(t) { Brightness.allowed(ctx) }) { Brightness.ask(ctx) }
            if (android.os.Build.VERSION.SDK_INT >= 31) row("h-bt", "Bluetooth", "The truck's adapter.", remember(t) { has(android.Manifest.permission.BLUETOOTH_CONNECT) }) { ask.launch(arrayOf(android.Manifest.permission.BLUETOOTH_CONNECT, android.Manifest.permission.BLUETOOTH_SCAN)) }
            HearthRow("h-lock", "Shizuku", "$shizuku. Turns the stereo's own bars off, and lets Claude help while the Bridge is on.") { if (shizuku != "Ready") HearthButton("Open", height = 64.dp) { dev.hearthos.truck.ui.boards.openShizuku(ctx) } }
        }
    }
}

@Composable
private fun TextSizeRow(app: TruckApp, s: TruckSettings, line: Boolean = true) {
    val names = listOf(TextSize.Normal to "Normal", TextSize.Bigger to "Large", TextSize.Biggest to "Largest")
    val now = TextSize.of(s.textSize)
    HearthRow("h-keyboard", "Text size", "Easier to read while driving", line = line, spot = "text-size") { HearthDrop(names.first { it.first == now }.second, names, now) { t -> app.settings.change { copy(textSize = t.id) } } }
}

/** The six accents, the same as on the PC (the first is each look's own pink, orange or gold). */
val HEARTH_ACCENTS = listOf("Pink" to 0xFFFF2E88, "Orange" to 0xFFFF8A2E, "Gold" to 0xFFFFD34A, "Green" to 0xFF4AE06A, "Cyan" to 0xFF23D3EE, "Purple" to 0xFF9A7BF0)

@Composable
private fun Personalization(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val s by app.settings.value.collectAsState()
    val pc by PcFollow.now.collectAsState()
    val why by PcFollow.problem.collectAsState()
    val link by HearthLink.state.collectAsState()
    val pcs = (link as? LinkState.Running)?.pcs.orEmpty()
    var failed by remember { mutableStateOf<String?>(null) }
    var said by remember { mutableStateOf<String?>(null) }
    fun set(f: TruckSettings.() -> TruckSettings) { failed = if (app.settings.change(f)) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your earlier settings are kept." }
    /** Picking your own look or color while following the PC: yours wins, and it says Follow is off (red flag 9). */
    fun own(f: TruckSettings.() -> TruckSettings) {
        val was = s.followPc && pc != null
        set { (if (was) followed(pc) else this).copy(followPc = false).f().copy(styleBefore = styleBefore) }
        said = if (was) "Follow my PC is off now, because you picked your own." else null
    }
    val shown = s.followed(pc)
    (failed ?: app.settings.problem)?.let { Text(it, color = l.warn, fontSize = 24.sp) }
    Column(Modifier.fillMaxWidth().hearthCard().padding(horizontal = 24.dp, vertical = 4.dp)) {
        HearthRow("h-link", "Follow my PC", when {
            !s.followPc -> "Look, colors and wallpaper picked here"
            pc != null && why == null -> "Look, colors and wallpaper from ${pc!!.pc}"
            pc != null -> "As ${pc!!.pc} was last seen. $why."
            pcs.isEmpty() -> "Pair a PC first (Your devices); picked here until then"
            else -> (why ?: "Asking your PC") + "; picked here until then"
        }, line = false, spot = "follow-pc") {
            BigSwitch(s.followPc) { v -> said = null; set { copy(followPc = v) }; if (v) scope.launch(Dispatchers.IO) { PcFollow.again(app) } }
        }
        if (s.followPc && pcs.size > 1) HearthRow("h-desk", "Which PC", "The one whose look comes here") {
            HearthDrop(pcs.firstOrNull { it.id == s.followPcId }?.name ?: "The first one on", listOf("" to "The first one on") + pcs.map { it.id to it.name }, s.followPcId) { id -> set { copy(followPcId = id) }; scope.launch(Dispatchers.IO) { PcFollow.again(app) } }
        }
    }
    said?.let { Text(it, color = l.lit2, fontSize = 24.sp) }
    Column(Modifier.spot("look"), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        Text("Look", color = l.text, fontSize = 30.sp, fontWeight = FontWeight.Bold)
        Row(horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            listOf(HearthLook.Arcade, HearthLook.Glass, HearthLook.Solid).forEach { k ->
                Column(Modifier.weight(1f).clickable { own { copy(hearthLook = k.id, colors = if (ColorChoice.parse(colors) is ColorChoice.Accent) colors else "") } }, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    LookPicture(k, HearthLook.of(shown.hearthLook) == k)
                    Text(k.label, color = l.text, fontSize = 25.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
    Column(Modifier.fillMaxWidth().hearthCard().padding(horizontal = 24.dp, vertical = 4.dp)) {
        Row(Modifier.padding(top = 20.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            Icon("h-contrast", l.text, 38.dp)
            Text("Accent", color = l.text, fontSize = 28.sp, fontWeight = FontWeight.SemiBold)
        }
        val choice = ColorChoice.parse(shown.colors)
        // no accent picked: the look's own is lit (Arcade's pink, Glass's and Solid's orange)
        val at = (choice as? ColorChoice.Accent)?.argb ?: if (HearthLook.of(shown.hearthLook) == HearthLook.Arcade) 0xFFFF2E88.toInt() else 0xFFFF8A2E.toInt()
        Row(Modifier.padding(top = 14.dp, bottom = 22.dp), horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            HEARTH_ACCENTS.forEach { (name, c) ->
                val lit = c.toInt() == at
                Box(Modifier.size(72.dp).then(if (lit) Modifier.border(4.dp, l.text, l.shape(18.dp)) else Modifier).padding(if (lit) 8.dp else 4.dp).clip(l.shape(14.dp)).background(Color(c))
                    .clickable { own { copy(colors = ColorChoice.Accent(c.toInt()).encode()) } }.semantics { contentDescription = name + if (lit) ", picked" else "" })
            }
        }
        HearthRow("h-sun", "Darker at night", "After sunset where the truck is", spot = "night") { BigSwitch(s.darkerAtNight) { v -> set { copy(darkerAtNight = v) } } }
        val lay = Layout.of(s.layout)
        val more = "pictures"
        HearthRow("h-truck", "Home layout", "Hearth, Cockpit, Outrun and ${LOOK_LAYOUTS.size - 3} more", spot = "style") {
            HearthDrop(lay.label, listOf(more to "See them as pictures…") + LOOK_LAYOUTS.map { it.id to it.label }, lay.id) { id -> if (id == more) go(Page.Style) else set { copy(layout = id) } }
        }
        val bar = BarStyle.of(s.bar, lay)
        HearthRow("h-stereo", "Bottom bar", bar.about) {
            HearthDrop(bar.label, listOf(more to "See them as pictures…", "auto" to "The layout's own") + BarStyle.entries.map { it.id to it.label }, if (s.bar == "auto") "auto" else bar.id) { id -> if (id == more) go(Page.Style) else set { copy(bar = id) } }
        }
        TextSizeRow(app, s)
        val mine = remember(s.wallpaper) { File(ctx.filesDir, MY_WALLPAPER).exists() }
        val pick = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { u ->
            if (u != null) scope.launch {
                val ok = withContext(Dispatchers.IO) { keepWallpaper(ctx, u) }
                if (ok) { set { copy(wallpaper = "mine") }; MyWallpaper.version.value++ } else failed = "That picture couldn't be read. Pick another one."
            }
        }
        HearthRow("h-photos", "Wallpaper", when { s.wallpaper == "mine" && mine -> "Your own picture"; s.wallpaper == "look" || !s.followPc -> "The look's own"; pc?.wallpaper?.isNotBlank() == true -> "From your PC"; else -> "From your PC (it uses its look's own)" }, spot = "wallpaper") {
            HearthDrop("Change", listOf("pc" to "From my PC", "look" to "The look's own", "pick" to "Pick a picture…"), s.wallpaper) { w -> if (w == "pick") runCatching { pick.launch("image/*") }.onFailure { failed = "There's no app on this stereo to pick a picture with." } else set { copy(wallpaper = w) } }
        }
        if (s.styleBefore.isNotEmpty()) HearthRow("h-back2", "Go back to how it was", "The layout, bar and colors from before Hearth's look") { HearthButton("Go back", height = 64.dp) { set { backToBefore() } } }
        else if (HearthLook.of(s.hearthLook) == HearthLook.Own) HearthRow("h-contrast", "Each layout's own colors", "On, as before Hearth's look. Pick a look above for all of them.")
    }
}

/** A look, small: its background, a panel and a bar, as in the mockup. */
@Composable
private fun LookPicture(k: HearthLook, on: Boolean) {
    val l = LocalLook.current
    val bg = when (k) {
        HearthLook.Arcade -> Brush.linearGradient(listOf(Color(0xFF0D0B16), Color(0xFF4A0F3A)))
        HearthLook.Glass -> Brush.linearGradient(listOf(Color(0xFF2D7BF0), Color(0xFFD8325F), Color(0xFFD9822E)))
        else -> SolidColor(Color(0xFF14171D))
    }
    val shape = l.shape(l.radius.dp)
    Box(Modifier.fillMaxWidth().height(176.dp).clip(shape).background(bg).border(if (on) 5.dp else 1.dp, if (on) l.accent else l.soft, shape)) {
        val panel = Modifier.align(Alignment.TopCenter).offset(y = 38.dp).fillMaxWidth(0.64f).height(76.dp)
        when (k) {
            HearthLook.Arcade -> {
                Box(panel.border(3.dp, Color(0xFF23D3EE), androidx.compose.foundation.shape.RoundedCornerShape(4.dp, 18.dp, 4.dp, 18.dp)))
                Box(Modifier.align(Alignment.BottomCenter).offset(y = (-30).dp).fillMaxWidth().height(4.dp).background(Color(0xFFFF2E88)))
            }
            HearthLook.Glass -> {
                Box(panel.clip(androidx.compose.foundation.shape.RoundedCornerShape(16.dp)).background(Color.White.copy(alpha = 0.25f)).border(2.dp, Color.White.copy(alpha = 0.75f), androidx.compose.foundation.shape.RoundedCornerShape(16.dp)))
                Box(Modifier.align(Alignment.BottomCenter).offset(y = (-14).dp).fillMaxWidth(0.44f).height(26.dp).clip(androidx.compose.foundation.shape.RoundedCornerShape(20.dp)).background(Color.White.copy(alpha = 0.4f)))
            }
            else -> {
                Box(panel.clip(androidx.compose.foundation.shape.RoundedCornerShape(10.dp)).background(Color(0xFF2B303A)))
                Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(28.dp).background(Color(0xFF2B303A)))
            }
        }
    }
}

private const val MY_WALLPAPER = "my-wallpaper.jpg"

/** Counts the pictures picked, so the page behind changes right away. */
object MyWallpaper { val version = MutableStateFlow(0) }

/** Keeps his own picture in the app's folder, at most the screen's size (the new one first, so a bad one never loses the old). */
private fun keepWallpaper(ctx: Context, u: Uri): Boolean = runCatching {
    val bytes = ctx.contentResolver.openInputStream(u)!!.use { it.readBytes() }
    val size = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
    android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, size)
    var k = 1
    while (maxOf(size.outWidth, size.outHeight) / (k * 2) >= 1920) k *= 2
    val bmp = android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, android.graphics.BitmapFactory.Options().apply { inSampleSize = k }) ?: return false
    val t = File(ctx.filesDir, "$MY_WALLPAPER.new")
    t.outputStream().use { bmp.compress(android.graphics.Bitmap.CompressFormat.JPEG, 88, it) }
    t.renameTo(File(ctx.filesDir, MY_WALLPAPER))
}.getOrDefault(false)

/** The wallpaper behind every page: his own picture, or his PC's while Follow is on; nothing (the look's own) otherwise. */
@Composable
fun WallpaperLayer(app: TruckApp, s: TruckSettings) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val pcs by PcFollow.wallpaper.collectAsState()
    val v by MyWallpaper.version.collectAsState()
    val mine by produceState<android.graphics.Bitmap?>(null, s.wallpaper, v) { value = if (s.wallpaper != "mine") null else withContext(Dispatchers.IO) { runCatching { android.graphics.BitmapFactory.decodeFile(File(ctx.filesDir, MY_WALLPAPER).path) }.getOrNull() } }
    val b = when (s.wallpaper) { "mine" -> mine; "pc" -> if (s.followPc) pcs else null; else -> null } ?: return
    Box(Modifier.fillMaxSize()) {
        Image(b.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        // dimmed a little, so the words that sit right on it can be read
        Box(Modifier.fillMaxSize().background(l.bg.copy(alpha = 0.45f)))
    }
}
