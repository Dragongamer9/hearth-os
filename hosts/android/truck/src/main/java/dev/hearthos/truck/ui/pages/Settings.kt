package dev.hearthos.truck.ui.pages

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.BuildConfig
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.TruckLog
import dev.hearthos.truck.data.tankSet
import dev.hearthos.truck.bridge.Bridge
import dev.hearthos.truck.bridge.ScreenService
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.LOOKS
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Row2
import dev.hearthos.truck.ui.Toggle
import dev.hearthos.truck.ui.Words
import dev.hearthos.truck.update.UpdateState
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text

/** The pages from before the new look that no tile opens, listed in Settings › More. */
val MORE_PAGES = listOf(Page.Gauges, Page.Maps, Page.Truck3D, Page.TripLog)

/** Paint colours GM offered on the 2020 2500 HD (the owner's is Summit White). */
val PAINTS = listOf(
    "Summit White" to "#F2F2EE", "Black" to "#0E0F11", "Silver Ice" to "#A9ADB1", "Satin Steel" to "#6C6F72",
    "Red Hot" to "#B3151B", "Northsky Blue" to "#1F3355", "Shadow Gray" to "#45474A", "Oakwood" to "#5A4A3A",
)

/** Turns the "use as the home screen" entry on or off (the HOME alias in the manifest). */
fun setHomeAlias(context: Context, on: Boolean): Boolean = runCatching {
    context.packageManager.setComponentEnabledSetting(
        ComponentName(context, "dev.hearthos.truck.HomeScreen"),
        if (on) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED,
        PackageManager.DONT_KILL_APP,
    )
}.isSuccess

/** Whether the home-screen entry is on, checked live (never the saved guess). */
fun homeAliasOn(context: Context): Boolean = runCatching {
    context.packageManager.getComponentEnabledSetting(ComponentName(context, "dev.hearthos.truck.HomeScreen")) == PackageManager.COMPONENT_ENABLED_STATE_ENABLED
}.getOrDefault(false)

@Composable
fun SettingsPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val up by app.updater.state.collectAsState()
    val found by app.canFound.collectAsState()
    val link by app.obd.state.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var failed by remember { mutableStateOf<String?>(null) }
    var home by remember { mutableStateOf(homeAliasOn(context)) }
    fun set(f: TruckSettings.() -> TruckSettings) { failed = if (app.settings.change(f)) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your earlier settings are kept." }

    // a link opens Settings at its row (SettingsLink.kt; the owner, Dec 12), not at the top
    val spots = remember { SpotRows() }
    val scroll = rememberScrollState()
    ScrollToSpot(spots, scroll)
    androidx.compose.runtime.CompositionLocalProvider(LocalSpotRows provides spots) {
    Column(Modifier.fillMaxSize().onGloballyPositioned { spots.top = it }.verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        (failed ?: app.settings.problem)?.let { Card(Modifier.fillMaxWidth(), border = l.warn) { Label(it, l.warn, 13.sp) } }

        Card(Modifier.fillMaxWidth()) {
            Label("Your truck")
            Pair2("Truck", s.truck)
            Pair2("Cab and bed", s.cabBed)
            Pair2("Engine", s.engine)
            // the tank: Fueling up and the fill-ups work the gallons out from it (one gallon a tap)
            val tankOk = dev.hearthos.truck.data.tankSet(s.tankGal)
            Row2("Tank", spot = "tank", about = if (tankOk) "${s.tankGal.toInt()} gal · fill-ups work the gallons out from it" else "Not set: fill-ups can't work out the gallons until it is") {
                Pill("−", enabled = tankOk && s.tankGal > 5) { set { copy(tankGal = (tankGal - 1).coerceAtLeast(5.0)) } }
                Text(if (tankOk) "${s.tankGal.toInt()} gal" else "--", color = l.text, fontSize = 15.sp, modifier = Modifier.padding(horizontal = 10.dp))
                Pill("+", enabled = !tankOk || s.tankGal < 100) { set { copy(tankGal = if (tankSet(tankGal)) (tankGal + 1).coerceAtMost(100.0) else 36.0) } }
            }
            Row2("Paint", PAINTS.firstOrNull { it.second.equals(s.paint, true) }?.first ?: s.paint) {}
            Row(Modifier.fillMaxWidth().padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PAINTS.forEach { (name, hex) ->
                    val on = hex.equals(s.paint, true)
                    Box(Modifier.size(34.dp).clip(RoundedCornerShape(99.dp)).background(Color(android.graphics.Color.parseColor(hex)))
                        .border(if (on) 3.dp else 1.dp, if (on) l.ember else l.line, RoundedCornerShape(99.dp)).clickable { set { copy(paint = hex) } })
                }
            }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Truck data")
            Row2("Where readings come from", found?.words?.let { "CAN box: $it · OBD-II: ${link.words}" } ?: "Looking for the CAN box…", spot = "truck-data") { Pill("Find truck data") { go(Page.FindData) } }
            // Pause OBD (the owner's traction-light scare, Dec 12): nothing at all goes to the adapter; shown live
            Row2("Pause OBD", spot = "obd-pause", about = if (s.obdPaused) "On: Hearth Truck sends nothing to the OBD adapter, not even a connect. The CAN box still gives what it can." else "Off: the OBD adapter is read (${link.words.lowercase()}). Only plain reads go to the truck.") {
                Toggle(s.obdPaused) { v -> set { copy(obdPaused = v) }; if (v) app.obd.stop() }
            }
        }

        // Internet: its own section (the cloud SIM and Wi-Fi together; the owner, Dec 11)
        Box(Modifier.fillMaxWidth().spot("internet")) { InternetCard(app, s, { f -> set(f) }, go) }

        // Theater: its own section (red flag 24), Settings › Theater
        Card(Modifier.fillMaxWidth()) {
            Label("Theater")
            Row2("Your video sites", spot = "theater", about = (if (s.theaterPauseWhileDriving) "Pause video while driving: on" else "Pause video while driving: off") + " · ad and pop-up blocker " + (if (s.theaterAdBlock) "on" else "off")) { Pill("Open", ember = true) { go(Page.TheaterSettings) } }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Style")
            val lay = dev.hearthos.truck.data.Layout.of(s.layout)
            Row2("Layout, bar and colors", spot = "style", about = "${lay.label} · ${dev.hearthos.truck.data.BarStyle.of(s.bar, lay).label} · " + when (val c = dev.hearthos.truck.data.ColorChoice.parse(s.colors)) {
                dev.hearthos.truck.data.ColorChoice.Style -> "the layout's own colors"
                is dev.hearthos.truck.data.ColorChoice.Preset -> "${dev.hearthos.truck.ui.lookFor(c.id).label} colors"
                is dev.hearthos.truck.data.ColorChoice.Custom -> "your own colors"
                is dev.hearthos.truck.data.ColorChoice.Accent -> (dev.hearthos.truck.data.ACCENTS.firstOrNull { it.second == c.argb }?.first ?: "your") + " accent"
            }) { Pill("Change", ember = true) { go(Page.Style) } }
            Row2("Hide the stereo's bars", spot = "hide-bars", about = "Its two bottom bars hide while Hearth Truck is in front; swipe up from the bottom to see them for a moment") { Toggle(s.hideStereoBars) { v -> set { copy(hideStereoBars = v) } } }
            // the stereo's own door pop-up (its own setting, put back as it was when this is off)
            val doorWords by app.doorPopup.collectAsState()
            Row2("Hide the stereo's door pop-up", spot = "door-popup", about = (doorWords ?: if (s.hideStereoDoorPopup) "On: needs Shizuku running to change the stereo's setting" else "Off: the stereo shows its own door pop-up") + " Hearth Truck shows open doors on its truck picture.") {
                Toggle(s.hideStereoDoorPopup) { v ->
                    set { copy(hideStereoDoorPopup = v) }
                    app.scope.launch(kotlinx.coroutines.Dispatchers.IO) { app.doorPopup.value = dev.hearthos.truck.data.StereoDoorPopup.apply(app.filesDir, v) }
                }
            }
            Row2("Darker at night", "Dims the screen after sunset", spot = "night") { Toggle(s.darkerAtNight) { v -> set { copy(darkerAtNight = v) } } }
            // our bar over every other app (the stereo's own bar is left as it is, so there's always a way back)
            var confirmBarOff by remember { mutableStateOf(false) }
            var barOffSaid by remember { mutableStateOf<String?>(null) }
            if (confirmBarOff) androidx.compose.material3.AlertDialog(
                onDismissRequest = { confirmBarOff = false },
                title = { Text("Turn our bar off?") },
                text = { Text("The stereo's own bars are off, so without ours you'd have no bar at all. Hearth Truck turns the stereo's bars back on first (they come back after you restart the stereo), then turns ours off.") },
                confirmButton = { androidx.compose.material3.TextButton({
                    confirmBarOff = false
                    app.scope.launch(Dispatchers.IO) {
                        val back = dev.hearthos.truck.data.StockBars.allBack(app.filesDir)
                        if (back == null) {
                            app.settings.change { copy(overlayBar = false, stockBarsOffAtRestart = false, hideStockBarsEverywhere = false) }
                            dev.hearthos.truck.ui.bar.BarService.stop(context)
                            barOffSaid = "The stereo's bars are back on (restart the stereo to see them) and our bar is off."
                        } else barOffSaid = "Our bar stays on: $back"
                    }
                }) { Text("Bring the stereo's bars back, then turn ours off") } },
                dismissButton = { androidx.compose.material3.TextButton({ confirmBarOff = false }) { Text("Keep our bar") } },
            )
            barOffSaid?.let { Label(it, l.soft, 13.sp) }
            var overlayOk by remember { mutableStateOf(dev.hearthos.truck.ui.bar.OverlayBar.allowed(context)) }
            androidx.compose.runtime.LaunchedEffect(Unit) { while (true) { overlayOk = dev.hearthos.truck.ui.bar.OverlayBar.allowed(context); kotlinx.coroutines.delay(2000) } }
            Row2("Our bar over every app", if (!overlayOk) "Needs Android's \"Display over other apps\" for Hearth Truck (once)" else if (s.overlayBar) "On: shown while another app is in front" else "Off: other apps show the stereo's own bar") {
                if (!overlayOk) Pill("Allow it", ember = true) { runCatching { context.startActivity(android.content.Intent(android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION, android.net.Uri.parse("package:${context.packageName}")).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                else Toggle(s.overlayBar) { v ->
                    // never no bar at all: with the stereo's bars off, ours only goes after they're back (the owner, Dec 12)
                    if (!v && dev.hearthos.truck.data.ourBarOffNeedsStockBack(s.stockBarsOffAtRestart, s.hideStockBarsEverywhere)) confirmBarOff = true
                    else { set { copy(overlayBar = v) }; if (v) dev.hearthos.truck.ui.bar.BarService.start(context) else { dev.hearthos.truck.ui.bar.BarService.stop(context); dev.hearthos.truck.ui.bar.OverlayBar.hide(context) } }
                }
            }
            // the quick switch between Stereo, Maps and Music (Settings › Look has its three switches and pictures)
            // each of A, B and C has its own switch here too (the owner: a switch for each in Look and in Other apps and our
            // bar); the same saved settings as Look's, so they always agree and never change by themselves
            Row2("Switch between Stereo, Maps and Music", spot = "quick-switch", about = quickWords(s) + " · on our bar and over other apps · pictures in Look") { Pill("See them in Look", ember = true) { dev.hearthos.truck.data.QuickSwitch.lookAt.value = true; go(Page.Style) } }
            QUICK_CHOICES.forEach { c ->
                Row2("${c.letter} · ${c.name}", spot = "quick-switch-${c.letter.lowercase()}", about = c.about) {
                    Toggle(quickOn(s, c.letter)) { v -> set(quickChange(c.letter, v)) }
                }
            }
            // other apps and our bar (the owner, Dec 12): above it (a cutout where our bar is), or full screen with our bar hiding
            val barShz by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
            var cutoutOn by remember { mutableStateOf<Boolean?>(null) }
            var roomSaid by remember { mutableStateOf<String?>(null) }
            androidx.compose.runtime.LaunchedEffect(barShz, s.appsUnderBar) { cutoutOn = withContext(Dispatchers.IO) { dev.hearthos.truck.data.BarCutout.state() } }
            Row2("Other apps and our bar", spot = "bar-room", about = (roomSaid?.let { "$it " } ?: "") + appsUnderBarWords(s.appsUnderBar, cutoutOn, barShz == "Ready")) {
                Pill("Above our bar", ember = s.appsUnderBar == "above", enabled = s.overlayBar && barShz == "Ready") {
                    val on = s.appsUnderBar != "above"
                    scope.launch {
                        roomSaid = withContext(Dispatchers.IO) { if (on) app.applyBarCutout() else dev.hearthos.truck.data.BarCutout.remove() }
                        if (roomSaid == null) set { copy(appsUnderBar = if (on) "above" else "") }
                        cutoutOn = withContext(Dispatchers.IO) { dev.hearthos.truck.data.BarCutout.state() }
                    }
                }
                Pill("Full screen", ember = s.appsUnderBar == "full", enabled = s.overlayBar) {
                    val on = s.appsUnderBar != "full"
                    scope.launch {
                        if (s.appsUnderBar == "above") roomSaid = withContext(Dispatchers.IO) { dev.hearthos.truck.data.BarCutout.remove() }
                        if (roomSaid == null) set { copy(appsUnderBar = if (on) "full" else "") }
                        cutoutOn = withContext(Dispatchers.IO) { dev.hearthos.truck.data.BarCutout.state() }
                    }
                }
            }
            // how much room other apps leave for our bar (the owner, Dec 12: "a setting that lets you adjust the amount on the
            // bottom and the side"); live (the space moves when you let go) and remembered
            if (s.appsUnderBar == "above") {
                val st = dev.hearthos.truck.data.BarStyle.of(s.bar, dev.hearthos.truck.data.Layout.of(s.layout))
                val measured = dev.hearthos.truck.ui.bar.OverlayBar.sizePx
                val bottomBar = if (st == dev.hearthos.truck.data.BarStyle.Side) dev.hearthos.truck.data.BarCutout.designHeight(dev.hearthos.truck.data.BarStyle.One) else dev.hearthos.truck.data.BarCutout.area(st, false, measured).thickness
                val sideBar = if (st == dev.hearthos.truck.data.BarStyle.Side) dev.hearthos.truck.data.BarCutout.area(st, false, measured).thickness else dev.hearthos.truck.data.BarCutout.SIDE_WIDTH
                SpaceSlider("Bottom space", s.bottomSpacePx, bottomBar, st != dev.hearthos.truck.data.BarStyle.Side, "bottom") { v -> set { copy(bottomSpacePx = v) } }
                SpaceSlider("Side space", s.sideSpacePx, sideBar, st == dev.hearthos.truck.data.BarStyle.Side, "side") { v -> set { copy(sideSpacePx = v) } }
            }
            if (dev.hearthos.truck.data.BarStyle.of(s.bar, dev.hearthos.truck.data.Layout.of(s.layout)) == dev.hearthos.truck.data.BarStyle.Side)
                Row2("Side bar on the", sideEdgeWords(s.appsUnderBar == "above")) {
                    Pill("Left", ember = s.sideBarLeft) { set { copy(sideBarLeft = true) } }
                    Pill("Right", ember = !s.sideBarLeft) { set { copy(sideBarLeft = false) } }
                }
            // the stereo's own bars hidden in every app too (root stereos; his tap, since the bottom flashes)
            val barsWords by app.stockBars.collectAsState()
            val canHide = overlayOk && s.overlayBar
            Row2("Hide the stereo's bars in every app", spot = "stock-bars", about = barsWords ?: if (s.stockBarsForGood) "Not needed: the stereo's bars are off for good (below)." else if (!canHide) "Needs \"Our bar over every app\" on first" else if (s.hideStockBarsEverywhere) "On: they come back by themselves if our bar goes away" else "Turning it on makes the bottom of the screen flash once. They come back by themselves if our bar goes away, and when you turn this off.") {
                Toggle(s.hideStockBarsEverywhere && canHide && !s.stockBarsForGood) { v ->
                    if (s.stockBarsForGood) app.stockBars.value = "The stereo's bars are off for good, so this isn't needed. Bring the stock bars back first to use it."
                    else if (!canHide) app.stockBars.value = "Turn on \"Our bar over every app\" first (and allow Display over other apps)."
                    else {
                        set { copy(hideStockBarsEverywhere = v) }
                        app.stockBars.value = if (v) "Hiding them… the bottom of the screen will flash once." else "Bringing them back…"
                        app.scope.launch(kotlinx.coroutines.Dispatchers.IO) {
                            app.stockBars.value = if (v) dev.hearthos.truck.data.StockBars.hide(app.filesDir) else dev.hearthos.truck.data.StockBars.restore(app.filesDir, "switched off", byPerson = true)
                            // it couldn't hide them: the switch shows the real state (off), and the words above say why
                            if (v && !dev.hearthos.truck.data.StockBars.load(app.filesDir).hidden) app.settings.change { copy(hideStockBarsEverywhere = false) }
                        }
                    }
                }
            }
            // the stereo's own bars (the owner, Dec 19: "disable the stock bottom bars completely because they just keep
            // coming back"): Showing, off while our bar is up (the older way, with its safety check), or off for good
            // (nothing brings them back by itself; only his tap). The stereo reads the setting only at power-on.
            var homeIsOurs by remember { mutableStateOf(dev.hearthos.truck.data.StereoNav.currentHome(context)?.startsWith(context.packageName + "/") == true) }
            androidx.compose.runtime.LaunchedEffect(Unit) { while (true) { kotlinx.coroutines.delay(3000); homeIsOurs = dev.hearthos.truck.data.StereoNav.currentHome(context)?.startsWith(context.packageName + "/") == true } }
            val forGoodWhyNot = dev.hearthos.truck.data.StockBars.forGoodWhyNot(homeIsOurs, s.overlayBar, overlayOk)
            val barsMode = dev.hearthos.truck.data.StockBars.mode(s.stockBarsOffAtRestart, s.stockBarsForGood)
            fun pickBars(m: dev.hearthos.truck.data.StockBars.Mode) {
                if (m == barsMode) return
                app.stockBars.value = when (m) { dev.hearthos.truck.data.StockBars.Mode.Showing -> "Bringing them back…"; else -> "Changing the stereo's setting…" }
                app.scope.launch(kotlinx.coroutines.Dispatchers.IO) {
                    when (m) {
                        dev.hearthos.truck.data.StockBars.Mode.Showing -> {
                            val words = dev.hearthos.truck.data.StockBars.bringBack(app.filesDir)
                            if (words == dev.hearthos.truck.data.StockBars.ON_WORDS) app.settings.change { copy(stockBarsOffAtRestart = false, stockBarsForGood = false) }
                            app.stockBars.value = words
                        }
                        dev.hearthos.truck.data.StockBars.Mode.WhileOurBar -> {
                            dev.hearthos.truck.data.StockBars.forGood = false
                            val words = dev.hearthos.truck.data.StockBars.offAtRestart(app.filesDir)
                            // it didn't take: the choice shows the real state, the words say why
                            if (words == dev.hearthos.truck.data.StockBars.OFF_WORDS) app.settings.change { copy(stockBarsOffAtRestart = true, stockBarsForGood = false) }
                            else dev.hearthos.truck.data.StockBars.forGood = s.stockBarsForGood
                            app.stockBars.value = words
                        }
                        dev.hearthos.truck.data.StockBars.Mode.ForGood -> {
                            val words = dev.hearthos.truck.data.StockBars.chooseForGood(app.filesDir)
                            if (words == dev.hearthos.truck.data.StockBars.FOR_GOOD_WORDS) app.settings.change { copy(stockBarsOffAtRestart = true, stockBarsForGood = true, hideStockBarsEverywhere = false) }
                            else dev.hearthos.truck.data.StockBars.forGood = s.stockBarsForGood
                            app.stockBars.value = words
                        }
                    }
                }
            }
            Row2("The stereo's bottom bars", spot = "stock-bars-restart", about = when (barsMode) {
                dev.hearthos.truck.data.StockBars.Mode.ForGood -> dev.hearthos.truck.data.StockBars.FOR_GOOD_WORDS + (forGoodWhyNot?.let { " Careful, without the stereo's bars: $it" } ?: "")
                dev.hearthos.truck.data.StockBars.Mode.WhileOurBar -> dev.hearthos.truck.data.StockBars.OFF_WORDS
                dev.hearthos.truck.data.StockBars.Mode.Showing -> if (!canHide) "Needs \"Our bar over every app\" on first" else "Showing. Hearth Truck never restarts the stereo: after a change you restart it once."
            }) {}
            // the three choices on their own line under the words (beside them they squeezed the words into a sliver)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth().padding(bottom = 6.dp)) {
                Pill(dev.hearthos.truck.data.StockBars.Mode.Showing.label, ember = barsMode == dev.hearthos.truck.data.StockBars.Mode.Showing) { pickBars(dev.hearthos.truck.data.StockBars.Mode.Showing) }
                Pill(dev.hearthos.truck.data.StockBars.Mode.WhileOurBar.label, ember = barsMode == dev.hearthos.truck.data.StockBars.Mode.WhileOurBar, enabled = canHide) { pickBars(dev.hearthos.truck.data.StockBars.Mode.WhileOurBar) }
                Pill(dev.hearthos.truck.data.StockBars.Mode.ForGood.label, ember = barsMode == dev.hearthos.truck.data.StockBars.Mode.ForGood, enabled = forGoodWhyNot == null || barsMode == dev.hearthos.truck.data.StockBars.Mode.ForGood) { pickBars(dev.hearthos.truck.data.StockBars.Mode.ForGood) }
            }
            // why Off for good can't be picked yet (a disabled control says why: red flag 17)
            if (forGoodWhyNot != null && barsMode != dev.hearthos.truck.data.StockBars.Mode.ForGood) Label("Off for good: $forGoodWhyNot", l.soft, 13.sp)
            // always a way back without a terminal (red flag 20)
            if (barsMode != dev.hearthos.truck.data.StockBars.Mode.Showing) Row2("Bring the stock bars back", spot = "stock-bars-back", about = "Ways back: " + dev.hearthos.truck.data.StockBars.waysBack(barsMode).joinToString("; ") + ".") {
                Pill("Bring the stock bars back", ember = true) { pickBars(dev.hearthos.truck.data.StockBars.Mode.Showing) }
            }
            Label(dev.hearthos.truck.data.StockBars.WONT_OPEN_HELP, l.soft, 13.sp)
        }

        Card(Modifier.fillMaxWidth().spot("warnings")) {
            Label("Warnings")
            Pair2("Engine hotter than", "${s.warnCoolantF.toInt()} °F")
            Pair2("Transmission hotter than", "${s.warnTransF.toInt()} °F")
            Pair2("Oil pressure under", "${s.warnOilPsi.toInt()} psi")
            Pair2("Tire low by", "${s.warnTireLowPsi.toInt()} psi (wanted ${s.tireFrontPsi.toInt()} front, ${s.tireRearPsi.toInt()} rear)")
            Row2("Say warnings out loud") { Toggle(s.speakWarnings) { v -> set { copy(speakWarnings = v) } } }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Starting")
            Row2("Open when the truck starts", "When the head unit turns on", spot = "open-on-start") { Toggle(s.openOnStart) { v -> set { copy(openOnStart = v) } } }
            // Shizuku when the truck starts (the owner, Dec 12): his tap allows it, never Hearth Truck by itself; checked live
            val shz by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
            var shzNow by remember { mutableStateOf(dev.hearthos.truck.data.ShizukuBoot.now(context)) }
            var shzSaid by remember { mutableStateOf<String?>(null) }
            androidx.compose.runtime.LaunchedEffect(shz) { while (true) { shzNow = withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuBoot.now(context) }; kotlinx.coroutines.delay(3000) } }
            // Shizuku: starts by itself with no Wi-Fi (the owner, Dec 19), its real state read live every 3 s while this
            // page is open (red flag 18); plain words and a button for every failure (red flag 20)
            val noWifiLast by dev.hearthos.truck.data.ShizukuStart.last.collectAsState()
            val noWifiTrying by dev.hearthos.truck.data.ShizukuStart.trying.collectAsState()
            var noWifiFacts by remember { mutableStateOf<dev.hearthos.truck.data.ShizukuStart.Facts?>(null) }
            var noWifiSaid by remember { mutableStateOf<String?>(null) }
            var noWifiBusy by remember { mutableStateOf(false) }
            androidx.compose.runtime.LaunchedEffect(shz, s.shizukuNoWifi, s.wirelessDebugAtStart) { while (true) { noWifiFacts = withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuStart.facts(context, app.settings.value.value) }; kotlinx.coroutines.delay(3000) } }
            val nf = noWifiFacts
            val st = nf?.let { dev.hearthos.truck.data.ShizukuStart.status(it, noWifiLast, noWifiTrying || noWifiBusy) }
            Row2("Shizuku: starts by itself", spot = "shizuku-no-wifi", about = (noWifiSaid?.let { "$it " } ?: "") + (st?.words ?: "Checking…")) {
                st?.button?.let { b ->
                    Pill(b.label, ember = true, enabled = !noWifiBusy) {
                        when (b) {
                            dev.hearthos.truck.data.ShizukuStart.Button.GetShizuku, dev.hearthos.truck.data.ShizukuStart.Button.OpenShizuku -> dev.hearthos.truck.ui.boards.openShizuku(context)
                            dev.hearthos.truck.data.ShizukuStart.Button.AllowShizuku -> { dev.hearthos.truck.bridge.Bridge.askShizuku(); dev.hearthos.truck.bridge.ShizukuWatch.check("allow tapped") }
                            dev.hearthos.truck.data.ShizukuStart.Button.SetUp -> scope.launch {
                                noWifiBusy = true
                                val (words, ok) = withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuStart.setUp(context) }
                                if (ok) set { copy(shizukuNoWifi = true) }
                                noWifiSaid = words; noWifiBusy = false
                            }
                            dev.hearthos.truck.data.ShizukuStart.Button.TryAgain -> scope.launch {
                                noWifiBusy = true
                                withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuStart.tryOnce(context, app.settings.value.value, 0, "Try again") }
                                noWifiSaid = null; noWifiBusy = false
                            }
                        }
                    }
                }
                if (st?.canTurnOff == true) Pill("Turn off", enabled = !noWifiBusy) {
                    scope.launch {
                        noWifiBusy = true
                        noWifiSaid = withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuStart.turnOff(context) }
                        set { copy(shizukuNoWifi = false) }
                        noWifiBusy = false
                    }
                }
            }
            val plan = dev.hearthos.truck.data.ShizukuBoot.plan(shzNow, shz, s.wirelessDebugAtStart)
            Row2("Or: Wireless debugging when a Wi-Fi is joined", spot = "shizuku-boot", about = (shzSaid?.let { "$it " } ?: "") + plan.words) {
                val b = plan.button
                if (b == null) Toggle(s.wirelessDebugAtStart) { v -> set { copy(wirelessDebugAtStart = v) } }
                else Pill(b, ember = plan is dev.hearthos.truck.data.ShizukuBoot.Plan.Allow, enabled = plan.enabled) {
                    if (plan is dev.hearthos.truck.data.ShizukuBoot.Plan.GetShizuku) dev.hearthos.truck.ui.boards.openShizuku(context)
                    else scope.launch {
                        shzSaid = withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuBoot.allow(context) }
                        shzNow = withContext(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuBoot.now(context) }
                    }
                }
            }
            // the home screen (the owner, Dec 11: "i want our Launcher to become the new default one"), read live
            var homeNow by remember { mutableStateOf(dev.hearthos.truck.data.StereoNav.currentHome(context)) }
            var homeSaid by remember { mutableStateOf<String?>(null) }
            val ours = homeNow?.startsWith(context.packageName + "/") == true
            val stock = remember { dev.hearthos.truck.data.StereoNav.otherHomes(context) }
            Row2("Make Hearth Truck the home screen", spot = "home-screen", about = if (ours) "On: Home opens Hearth Truck" else "Home opens ${stock.firstOrNull()?.label ?: "the stereo's launcher"} now") {
                Pill(if (ours) "It is" else "Make it", ember = !ours, enabled = !ours) {
                    setHomeAlias(context, true); home = homeAliasOn(context); set { copy(homeScreen = true) }
                    scope.launch {
                        homeSaid = withContext(Dispatchers.IO) { dev.hearthos.truck.data.StereoNav.makeHome(context, android.content.ComponentName(context, "dev.hearthos.truck.HomeScreen").flattenToString()) }
                        kotlinx.coroutines.delay(800); homeNow = dev.hearthos.truck.data.StereoNav.currentHome(context)
                    }
                }
            }
            Row2("Back to the stereo's launcher", if (stock.isEmpty()) "The stereo's own launcher wasn't found" else "${stock.first().label} (it's never turned off, so there's always a home)") {
                Pill("Use it", enabled = stock.isNotEmpty() && ours) {
                    scope.launch {
                        homeSaid = withContext(Dispatchers.IO) { dev.hearthos.truck.data.StereoNav.makeHome(context, "${stock.first().pkg}/${stock.first().activity}") }
                        kotlinx.coroutines.delay(800); homeNow = dev.hearthos.truck.data.StereoNav.currentHome(context)
                    }
                }
            }
            homeSaid?.let { Label(it, l.soft, 13.sp) }
            Row2("Home screen layout") { Pill("Open") { go(Page.Home) } }
        }

        Card(Modifier.fillMaxWidth().spot("updates")) {
            Label("Updates")
            Row2("Version", BuildConfig.VERSION_NAME + if (BuildConfig.BUILD_NUMBER > 0) " (build ${BuildConfig.BUILD_NUMBER})" else "") {}
            Row2("Channel", if (s.updates == "test") "Test: newest builds first, may have bugs" else "Main: finished releases") {
                Pill("Main", ember = s.updates != "test") { set { copy(updates = "main") } }
                Pill("Test", ember = s.updates == "test") { set { copy(updates = "test") } }
            }
            Row2("Only on Wi-Fi", "Don't download over the truck's hotspot") { Toggle(s.updateOnWifiOnly) { v -> set { copy(updateOnWifiOnly = v) } } }
            val busy = up is UpdateState.Checking || up is UpdateState.Downloading || up is UpdateState.Installing
            Row2(if (up is UpdateState.Idle) "From GitHub releases" else up.words) {
                when (val u = up) {
                    is UpdateState.Available -> Pill("Install ${u.release.version}", ember = true, enabled = !busy) { scope.launch { app.updater.install(u.release) } }
                    is UpdateState.Failed -> Pill("Try again") { scope.launch { app.updater.check(s.updates) } }
                    else -> Pill("Check now", enabled = !busy) { scope.launch { app.updater.check(s.updates) } }
                }
            }
            (up as? UpdateState.Available)?.release?.notes?.takeIf { it.isNotBlank() }?.let { Label(it.take(600), l.soft, 13.sp) }
        }

        Box(Modifier.fillMaxWidth().spot("claude")) { Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { ClaudeCards(app) } }

        // Help & logs: the same "Send logs to the developer" as Hearth OS (the report lands in hearth-logs, with a code).
        var note by remember { mutableStateOf("") }
        var sending by remember { mutableStateOf(false) }
        var sent by remember { mutableStateOf<String?>(null) }
        var sendFailed by remember { mutableStateOf<String?>(null) }
        Card(Modifier.fillMaxWidth().spot("logs")) {
            Label("Help & logs")
            Words("Send logs to the developer", 15.sp)
            Label("Sends Hearth Truck's log, what it found of the CAN box and the last recording. No places, trips or accounts.", l.soft, 13.sp)
            OutlinedTextField(note, { note = it.take(500) }, label = { Text("What happened? (optional)") }, modifier = Modifier.fillMaxWidth(), minLines = 2)
            Cols {
                Pill(if (sending) "Sending…" else if (sendFailed != null) "Try again" else "Send logs", ember = true, enabled = !sending, modifier = Modifier.weight(1f)) {
                    sending = true
                    sendFailed = null
                    scope.launch {
                        val r = withContext(Dispatchers.IO) { runCatching { TruckLog.send(app.logReport(), BuildConfig.VERSION_NAME, note) } }
                        sending = false
                        r.onSuccess { code -> sent = code; note = ""; TruckLog.log("logs sent: $code") }
                        r.onFailure { e -> sendFailed = e.message ?: "Sending didn't work. Check the internet connection and try again." }
                    }
                }
            }
            sent?.let { Words("Sent. Your code is $it: tell Claude this code.", 14.sp, l.good) }
            sendFailed?.let { Label(it, l.warn, 13.sp) }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("More")
            MORE_PAGES.forEach { p -> Row2(p.tabName + " (from before the new look)", p.subtitle(s)) { Pill("Open") { go(p) } } }
            Row2("Remote start", "Needs a remote start module in the truck") { Pill("Open") { go(Page.RemoteStart) } }
            Row2("Laptop", "Your laptop's screen on this one") { Pill("Open") { go(Page.Laptop) } }
            Row2("Xbox", "Through the Elgato, from the laptop") { Pill("Open") { go(Page.Xbox) } }
            Row2("Run first start again") { Pill("Start") { go(Page.FirstStart) } }
        }
        Words("Hearth Truck ${BuildConfig.VERSION_NAME}", 12.sp, l.muted, FontWeight.Normal, Modifier.align(Alignment.CenterHorizontally).padding(bottom = 8.dp))
        Box(Modifier.height(4.dp))
    }
    }
}

/** Talk to Claude (the chat) and the bridge (Claude working on this stereo): in Settings and on its own page. */
@Composable
fun ClaudeCards(app: TruckApp) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    fun set(f: TruckSettings.() -> TruckSettings) { app.settings.change(f) }
    // Bridge & chat: Claude working on this stereo (only while it's on), and talking to Claude from here.
        val bridgeStatus by Bridge.status.collectAsState()
        val recent by Bridge.recent.collectAsState()
        val chat by Bridge.chat.collectAsState()
        var screenOn by remember { mutableStateOf(ScreenService.running != null) }
        var shizuku by remember { mutableStateOf("Checking…") }
        androidx.compose.runtime.LaunchedEffect(Unit) {
            while (true) {
                screenOn = ScreenService.running != null
                shizuku = withContext(Dispatchers.IO) { Bridge.shizuku() }
                kotlinx.coroutines.delay(2000)
            }
        }
        var words by remember { mutableStateOf("") }
        var saying by remember { mutableStateOf(false) }
        Card(Modifier.fillMaxWidth()) {
            Label("Talk to Claude")
            if (chat.isEmpty()) Label("Ask anything about the truck or this app. Claude answers here while he's working with you.", l.soft, 13.sp)
            chat.takeLast(12).forEach { (claude, text) ->
                Words((if (claude) "Claude: " else "You: ") + text, 14.sp, if (claude) l.good else null)
            }
            OutlinedTextField(words, { words = it.take(2000) }, label = { Text("Write to Claude") }, modifier = Modifier.fillMaxWidth(), minLines = 1)
            Cols {
                Pill(if (saying) "Sending…" else "Send", ember = true, enabled = words.isNotBlank() && !saying, modifier = Modifier.weight(1f)) {
                    val text = words.trim()
                    saying = true
                    scope.launch {
                        val r = withContext(Dispatchers.IO) { Bridge.say(context, text, BuildConfig.VERSION_NAME) }
                        saying = false
                        if (r.isSuccess) words = ""
                    }
                }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Label("Bridge (Claude works on this stereo)")
            Row2("Bridge", "Claude can look around and try things here while this is on") { Toggle(s.bridge) { on -> set { copy(bridge = on) } } }
            Label(bridgeStatus, if (s.bridge) l.good else l.muted, 13.sp)
            Row2("Screen control", if (screenOn) "On: Claude can see and tap the screen" else "Off: lets Claude see the screen and tap like a finger") {
                if (!screenOn) Pill("Turn on") { context.startActivity(android.content.Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }
            }
            Row2("Developer powers (Shizuku)", shizuku) {
                when {
                    shizuku == "Ready" -> {}
                    shizuku.contains("isn't installed") || shizuku.contains("isn't running") -> Pill(if (shizuku.contains("installed")) "Get Shizuku" else "Open Shizuku") {
                        val open = context.packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api")
                        context.startActivity((open ?: android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/RikkaApps/Shizuku/releases/latest"))).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
                    }
                    else -> Pill("Allow") { Bridge.askShizuku() }
                }
            }
            if (recent.isNotEmpty()) {
                Label("What Claude did last:")
                recent.forEach { Label("• $it", l.soft, 12.sp) }
            }
        }

}

/** The Talk to Claude tile's page. */
@Composable
fun ClaudePage(app: TruckApp) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) { ClaudeCards(app) }
}

/** What Settings says about other apps and our bar, from the setting and the cutout's real state (null: can't tell). */
fun appsUnderBarWords(mode: String, cutoutOn: Boolean?, shizuku: Boolean): String = when (mode) {
    "above" -> when (cutoutOn) {
        true -> "Above our bar: other apps stop at our bar's edge; full-screen apps still use the whole screen. Tap again to let apps go under it."
        false -> "Above our bar is picked, but the stereo's setting for it isn't on (tap Above our bar again)."
        null -> "Above our bar is picked; whether it's on can't be checked without Shizuku running."
    }
    "full" -> "Full screen: other apps use the whole screen while they're full screen, and Hide on our bar folds it away. A swipe up from the bottom edge brings it back for a few seconds, so Home and Back are always there."
    else -> "Apps draw under our bar now. Above our bar keeps them at its edge" + (if (shizuku) "" else " (needs Shizuku running)") + "; Full screen lets them use the whole screen and our bar hides."
}

/** What a space slider says: the pixels, and how that compares to the bar's own size. */
fun spaceWords(px: Int, bar: Int, used: Boolean, edge: String): String =
    (if (px == bar) "$px px: our bar's own size" else if (px == 0) "0 px: apps go right to the $edge edge" else "$px px (our bar is $bar px)") +
        if (used) "" else " · used when the bar is on the $edge"

/** Bottom space / Side space: 0 to twice the bar, the bar's own size to start with; saved when you let go. */
@Composable
fun SpaceSlider(name: String, saved: Int, bar: Int, used: Boolean, edge: String, save: (Int) -> Unit) {
    val now = if (saved >= 0) saved else bar
    var v by remember(now) { mutableStateOf(now.toFloat()) }
    Row2(name, spaceWords(v.toInt(), bar, used, edge)) {
        androidx.compose.material3.Slider(value = v, onValueChange = { v = it }, valueRange = 0f..(bar * 2f).coerceAtLeast(1f), onValueChangeFinished = { save(v.toInt()) }, modifier = Modifier.width(260.dp))
        Pill("Bar's size", enabled = saved >= 0 && saved != bar) { v = bar.toFloat(); save(-1) }
    }
}
