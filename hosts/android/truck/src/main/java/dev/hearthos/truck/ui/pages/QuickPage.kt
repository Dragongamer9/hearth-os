package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.MainActivity
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.bridge.Bridge
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.ColorChoice
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.StereoVolume
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkState
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.LocalStyle
import dev.hearthos.truck.ui.Look
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.boards.BigSwitch
import dev.hearthos.truck.ui.boards.GlassPanel
import dev.hearthos.truck.ui.boards.GlowDot
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.TopStrip
import dev.hearthos.truck.ui.lookFor
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.shape
import dev.hearthos.truck.ui.styleLook
import dev.hearthos.truck.update.UpdateState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** The color presets: each style's own colors, then the 17 looks from before (nothing he had is lost). */
val COLOR_PRESETS: List<Look> by lazy {
    val styleIds = Layout.entries.map { it.palette }.distinct()
    styleIds.map { lookFor(it) } + dev.hearthos.truck.ui.LOOKS.filter { it.id !in styleIds }
}

/** A color swatch: the background with the accent across its corner (as the mockups draw the looks). */
@Composable
fun Swatch(look: Look, on: Boolean, size: Int = 70, onClick: () -> Unit) {
    val shape = RoundedCornerShape((size / 4).dp)
    Box(
        Modifier.size(size.dp).clip(shape)
            .background(Brush.linearGradient(0f to (look.fx?.bgMid ?: look.bg), 0.5f to (look.fx?.bgMid ?: look.bg), 0.5f to look.accent, 1f to mix(look.accent, Color.White, 0.25f)))
            .border(if (on) 3.dp else 1.dp, if (on) Color.White else Color.White.copy(alpha = 0.15f), shape).clickable(onClick = onClick),
    )
}

/** A Quick settings switch card (an icon, its name, what it's doing now, the switch). */
@Composable
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
private fun SwitchCard(icon: String, name: String, now: String, on: Boolean, modifier: Modifier, nowColor: Color? = null, settings: (() -> Unit)? = null, change: (Boolean) -> Unit) {
    val l = LocalLook.current
    // a tap flips it; a long press opens Settings at its own row (the owner, Dec 12)
    GlassPanel(modifier.height(150.dp).then(if (settings != null) Modifier.combinedClickable(onLongClick = settings) { change(!on) } else Modifier), lit = on, radius = 30.dp) {
        Row(Modifier.fillMaxSize().padding(horizontal = 30.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, if (on) l.accent else l.soft, 48.dp)
            Spacer(Modifier.width(22.dp))
            Column(Modifier.weight(1f)) {
                Text(name, color = l.text, fontSize = 28.sp, fontWeight = FontWeight.Medium, lineHeight = 32.sp)
                Lab(now, 21.sp, nowColor)
            }
            Spacer(Modifier.width(12.dp))
            BigSwitch(on) { change(it) }
        }
    }
}

/** A Quick settings tile (an icon, its name, a line about it). */
@Composable
fun QuickTile(icon: String?, name: String, about: String, modifier: Modifier, onClick: () -> Unit) {
    val l = LocalLook.current
    GlassPanel(modifier.height(168.dp).clickable(onClick = onClick), radius = 28.dp, pad = 26.dp) {
        if (icon != null) { Icon(icon, l.accent, 44.dp); Spacer(Modifier.height(10.dp)) }
        Text(name, color = l.text, fontSize = 27.sp, fontWeight = FontWeight.Medium)
        Lab(about, 21.sp)
    }
}

/** A small rounded button of the new look ("All settings ›", "Mute", "Play"). */
@Composable
fun ChipButton(text: String, prime: Boolean = false, enabled: Boolean = true, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val l = LocalLook.current
    val shape = if (l.cut) l.shape(12.dp) else RoundedCornerShape(20.dp)
    Box(
        modifier.height(62.dp).clip(shape)
            .background(if (prime) Brush.horizontalGradient(listOf(l.accent.copy(alpha = 0.25f), (l.fx?.rpmA ?: l.accent).copy(alpha = 0.25f))) else androidx.compose.ui.graphics.SolidColor(l.fx?.glass ?: l.panel))
            .border(1.dp, if (prime) l.accent.copy(alpha = 0.6f) else (l.fx?.edge ?: l.line), shape)
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 26.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = if (enabled) l.text else l.muted, fontSize = 23.sp) }
}

/** The volume slider: the real level, dragged or tapped to set it. */
@Composable
fun VolumeSlider(level: Int?, max: Int, modifier: Modifier = Modifier, set: (Int) -> Unit) {
    val l = LocalLook.current
    BoxWithConstraints(modifier.height(60.dp)) {
        val w = constraints.maxWidth.toFloat()
        fun at(x: Float) = ((x / w).coerceIn(0f, 1f) * max).toInt()
        val share = if (level == null || max <= 0) 0f else level.toFloat() / max
        Box(Modifier.fillMaxSize().pointerInput(max) {
            detectTapGestures { set(at(it.x)) }
        }.pointerInput(max) {
            detectDragGestures { change, _ -> set(at(change.position.x)) }
        }, contentAlignment = Alignment.CenterStart) {
            Box(Modifier.fillMaxWidth().height(16.dp).clip(RoundedCornerShape(8.dp)).background(l.soft.copy(alpha = 0.18f)))
            Box(Modifier.fillMaxWidth(share).height(16.dp).clip(RoundedCornerShape(8.dp)).background(Brush.horizontalGradient(listOf(mix(l.accent, l.bg, 0.3f), l.accent))))
            if (level != null) Box(Modifier.offset(x = with(androidx.compose.ui.platform.LocalDensity.current) { (w * share).toDp() - 20.dp }).size(40.dp).clip(RoundedCornerShape(20.dp)).background(Color.White))
        }
    }
}

/** Board 4: Quick settings (what was deep in Settings, one tap from the main screen). */
@Composable
fun QuickPage(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s by app.settings.value.collectAsState()
    val r by TruckData.readings.collectAsState()
    val barsShowing by MainActivity.stereoBarsShowing.collectAsState()
    val style = LocalStyle.current
    var failed by remember { mutableStateOf<String?>(null) }
    fun set(f: TruckSettings.() -> TruckSettings) { failed = if (app.settings.change(f)) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your earlier settings are kept." }
    Column(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Main) }, signals = false, outside = false)
        Column(
            Modifier.padding(horizontal = 16.dp).padding(top = 8.dp).fillMaxWidth().weight(1f).clip(RoundedCornerShape(40.dp)).background(l.fx?.glass ?: l.panel)
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(40.dp)).verticalScroll(rememberScrollState()).padding(horizontal = 40.dp, vertical = 34.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Quick settings", color = l.text, fontSize = 56.sp, fontWeight = FontWeight.Light, modifier = Modifier.weight(1f))
                ChipButton("All settings ›") { go(Page.Settings) }
            }
            failed?.let { Lab(it, 21.sp, l.warn) }
            Spacer(Modifier.height(30.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                SwitchCard("hide", "Hide the stereo's bars", when {
                    !s.hideStereoBars -> "Off: the stereo's own bars show"
                    barsShowing == true -> "The stereo kept its bars showing"
                    else -> "On: Hearth Truck's own bar"
                }, s.hideStereoBars, Modifier.weight(1f), if (s.hideStereoBars && barsShowing == true) l.warn else null, { openSettings(go, "hide-bars") }) { v -> set { copy(hideStereoBars = v) } }
                SwitchCard("moon", "Darker at night", "Dims after sunset", s.darkerAtNight, Modifier.weight(1f), settings = { openSettings(go, "night") }) { v -> set { copy(darkerAtNight = v) } }
            }
            Spacer(Modifier.height(20.dp))
            // the stereo's bars off for good (the owner, Dec 19); offered once Hearth Truck is home and its bar is over every
            // app; turning it off brings them back (his tap is the only way they come back)
            val barsSaid by app.stockBars.collectAsState()
            val homeOurs = remember { dev.hearthos.truck.data.StereoNav.currentHome(ctx)?.startsWith(ctx.packageName + "/") == true }
            val forGoodWhyNot = dev.hearthos.truck.data.StockBars.forGoodWhyNot(homeOurs, s.overlayBar, dev.hearthos.truck.ui.bar.OverlayBar.allowed(ctx))
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                SwitchCard("hide", "Stock bars: off for good", when {
                    s.stockBarsForGood -> "On: only you bring them back"
                    forGoodWhyNot != null -> forGoodWhyNot.substringBefore(" (")
                    else -> barsSaid?.takeIf { it.startsWith("Couldn") } ?: "Off"
                }, s.stockBarsForGood, Modifier.weight(1f), if (!s.stockBarsForGood && forGoodWhyNot != null) l.warn else null, { openSettings(go, "stock-bars-restart") }) { v ->
                    if (v && forGoodWhyNot != null) { openSettings(go, "stock-bars-restart"); return@SwitchCard }
                    app.scope.launch(kotlinx.coroutines.Dispatchers.IO) {
                        if (v) {
                            val words = dev.hearthos.truck.data.StockBars.chooseForGood(app.filesDir)
                            if (words == dev.hearthos.truck.data.StockBars.FOR_GOOD_WORDS) app.settings.change { copy(stockBarsOffAtRestart = true, stockBarsForGood = true, hideStockBarsEverywhere = false) }
                            else dev.hearthos.truck.data.StockBars.forGood = false
                            app.stockBars.value = words
                        } else {
                            val words = dev.hearthos.truck.data.StockBars.bringBack(app.filesDir)
                            if (words == dev.hearthos.truck.data.StockBars.ON_WORDS) app.settings.change { copy(stockBarsOffAtRestart = false, stockBarsForGood = false) }
                            else dev.hearthos.truck.data.StockBars.forGood = true
                            app.stockBars.value = words
                        }
                    }
                }
                Spacer(Modifier.weight(1f))
            }
            barsSaid?.let { if (it.startsWith("Couldn") || it.startsWith("The stereo didn")) Lab(it, 21.sp, l.warn) }
            Spacer(Modifier.height(20.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                SwitchCard("speak", "Say warnings out loud", if (s.speakWarnings) "On" else "Off", s.speakWarnings, Modifier.weight(1f), settings = { openSettings(go, "warnings") }) { v -> set { copy(speakWarnings = v) } }
                SwitchCard("power", "Open when the truck starts", if (s.openOnStart) "On" else "Off", s.openOnStart, Modifier.weight(1f), settings = { openSettings(go, "open-on-start") }) { v -> set { copy(openOnStart = v) } }
            }
            Spacer(Modifier.height(20.dp))
            // Internet: which way it goes now, and the cloud SIM kept on with Wi-Fi (Settings › Internet has the rest)
            val net by dev.hearthos.truck.data.Internet.now.collectAsState()
            val netNote by dev.hearthos.truck.data.Internet.note.collectAsState()
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                val n = net
                val own by dev.hearthos.truck.data.OwnWifiLink.state.collectAsState()
                SwitchCard("wifi", "OBD + cloud SIM together", when {
                    !s.obdOwnLink -> if (n?.working == true) "Off · internet: ${n?.way?.words}" else "Off"
                    own is dev.hearthos.truck.data.OwnWifiLink.State.Up -> "On · internet: " + (n?.way?.words ?: "…")
                    else -> own.words.substringBefore(". ")
                }, s.obdOwnLink, Modifier.weight(1f), if (s.obdOwnLink && own is dev.hearthos.truck.data.OwnWifiLink.State.Failed || n != null && !n.working || netNote?.bad == true) l.warn else null, { openSettings(go, "internet") }) { v -> set { copy(obdOwnLink = v) } }
                SwitchCard("signal", "Back to the SIM when Wi-Fi drops", if (s.simBackOnWifiDrop) "On" else "Off", s.simBackOnWifiDrop, Modifier.weight(1f), settings = { openSettings(go, "internet") }) { v -> set { copy(simBackOnWifiDrop = v) } }
            }
            if (net?.working == false || netNote?.bad == true) {
                Spacer(Modifier.height(12.dp))
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    val fix = netNote?.fix ?: net?.let { dev.hearthos.truck.data.InternetRules.explain(it, s.keepSimWithWifi, dev.hearthos.truck.data.CloudSim.installed(ctx)).second }
                    val whyNot = if (fix == "sim") simButtonWhyNot(net, dev.hearthos.truck.data.CloudSim.installed(ctx)) else null
                    if (fix != null) ChipButton(internetFixLabel(fix, s.obdSsid), prime = true, enabled = whyNot == null) { runInternetFix(app, fix, go) }
                    ChipButton("Internet settings ›") { openSettings(go, "internet") }
                    whyNot?.let { Lab(it, 21.sp) }
                }
            }
            Spacer(Modifier.height(40.dp))
            // Style: the layout, the bar, the colors (Settings › Style has the previews and the color editor)
            Lab("Style")
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                ChipButton("Layout: ${style.layout.label} ›", prime = true) { go(Page.Style) }
                ChipButton("Bar: ${style.bar.label} ›") { go(Page.Style) }
                ChipButton("Colors ›") { go(Page.Style) }
            }
            Spacer(Modifier.height(18.dp))
            val choice = ColorChoice.parse(s.colors)
            val presets = listOf<Look?>(null) + COLOR_PRESETS
            presets.chunked(13).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.padding(bottom = 14.dp)) {
                    row.forEach { p ->
                        if (p == null) Swatch(styleLook("", style.layout, s.hearthLook), choice is ColorChoice.Style) { set { copy(colors = "") } }
                        else Swatch(p, (choice as? ColorChoice.Preset)?.id == p.id) { set { copy(colors = ColorChoice.Preset(p.id).encode()) } }
                    }
                }
            }
            Spacer(Modifier.height(26.dp))
            Lab("Volume")
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon("vol", l.soft, 44.dp)
                Spacer(Modifier.width(18.dp))
                VolumeSlider(ctl.vol?.level, ctl.vol?.max ?: 30, Modifier.weight(1f)) { ctl.setVol(it) }
                Text(ctl.volume, color = l.text, fontSize = 44.sp, fontWeight = FontWeight.ExtraLight, modifier = Modifier.padding(horizontal = 26.dp))
                ChipButton(if (ctl.vol?.muted == true) "Unmute" else "Mute", enabled = ctl.vol != null, onClick = ctl.mute)
            }
            Spacer(Modifier.height(30.dp))
            PcsBlock(go)
            Spacer(Modifier.height(30.dp))
            val up by app.updater.state.collectAsState()
            val found by app.canFound.collectAsState()
            val link by app.obd.state.collectAsState()
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                QuickTile("update", "Updates", (if (s.updates == "test") "Test" else "Main") + " · " + when (up) { is UpdateState.Idle -> "check now"; else -> up.words.lowercase() }, Modifier.weight(1f)) { openSettings(go, "updates") }
                QuickTile("log", "Send logs", "To the developer", Modifier.weight(1f)) { openSettings(go, "logs") }
                QuickTile("claude", "Talk to Claude", if (s.bridge) "Bridge on" else "Bridge off", Modifier.weight(1f)) { go(Page.Claude) }
            }
            Spacer(Modifier.height(20.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                QuickTile(null, "Find truck data", "CAN box " + (if (found != null) "✓" else "?") + " · OBD " + (if (link is dev.hearthos.truck.data.LinkState.Reading) "✓" else "?"), Modifier.weight(1f)) { go(Page.FindData) }
                QuickTile(null, "Warnings", "Engine ${s.warnCoolantF.toInt()} °F · trans ${s.warnTransF.toInt()} °F", Modifier.weight(1f)) { openSettings(go, "warnings") }
                QuickTile(null, "Your truck", (PAINTS.firstOrNull { it.second.equals(s.paint, true) }?.first ?: "Paint") + " · " + s.engine.substringBefore(" V"), Modifier.weight(1f)) { go(Page.Truck) }
            }
            Spacer(Modifier.height(20.dp))
            // Theater (docs/mockups/hearth-truck-theater): your video sites, and its own settings
            val sites = app.theater.data.collectAsState().value.sites.size
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                QuickTile("theater", "Theater", if (sites == 0) "Add a video site" else "$sites site${if (sites == 1) "" else "s"}", Modifier.weight(1f)) { go(Page.Theater) }
                QuickTile("truck", "Video while driving", if (s.theaterPauseWhileDriving) "Paused while moving" else "Plays while moving", Modifier.weight(1f)) { go(Page.TheaterSettings) }
                Spacer(Modifier.weight(1f))
            }
        }
    }
}

/** Play a PC · Hearth Stream: your PCs, live from Hearth Link, with Play (on) or Wake (asleep). */
@Composable
fun PcsBlock(go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current.applicationContext
    val state by HearthLink.state.collectAsState()
    val scope = rememberCoroutineScope()
    var note by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { while (true) { withContext(Dispatchers.IO) { HearthLink.refresh(ctx) }; delay(4000) } }
    Lab("Play a PC · Hearth Stream")
    Spacer(Modifier.height(10.dp))
    when (val st = state) {
        is LinkState.Running -> {
            if (st.pcs.isEmpty()) Row(Modifier.fillMaxWidth().padding(vertical = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                Lab("No PC is paired with this truck yet.", 25.sp, modifier = Modifier.weight(1f))
                ChipButton("Pair a PC") { go(Page.Laptop) }
            }
            st.pcs.forEachIndexed { k, pc ->
                Row(Modifier.fillMaxWidth().padding(vertical = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                    GlowDot(if (pc.online) l.good else l.muted, 20.dp)
                    Spacer(Modifier.width(14.dp))
                    Text(pc.name, color = l.text, fontSize = 25.sp)
                    if (!pc.online) Lab(" asleep", 23.sp)
                    Spacer(Modifier.weight(1f))
                    if (pc.online) ChipButton("Play", prime = true) { HearthLink.play(ctx, pc.id, pc.name) }
                    else ChipButton("Wake") {
                        note = "Waking ${pc.name}…"
                        scope.launch {
                            val res = withContext(Dispatchers.IO) { HearthLink.call(ctx, "peer.wake", JSONObject().put("id", pc.id), 30_000) }
                            note = if (res.optBoolean("ok")) "Wake sent to ${pc.name}: it shows as on in a moment." else res.optString("error").ifBlank { "${pc.name} couldn't be woken" }
                        }
                    }
                }
                if (k < st.pcs.size - 1) Box(Modifier.fillMaxWidth().height(1.dp).background(l.soft.copy(alpha = 0.12f)))
            }
        }
        LinkState.Starting -> Lab("Hearth Link is starting on this screen…", 23.sp)
        LinkState.NotHere -> Lab("Hearth Link isn't in this copy of Hearth Truck. Get the latest in Settings › Updates.", 23.sp, l.warn)
        is LinkState.Broken -> Row(verticalAlignment = Alignment.CenterVertically) {
            Lab(st.why, 23.sp, l.warn, Modifier.weight(1f))
            ChipButton("Try again") { scope.launch(Dispatchers.IO) { HearthLink.start(ctx); HearthLink.refresh(ctx) } }
        }
    }
    note?.let { Lab(it, 21.sp) }
}
