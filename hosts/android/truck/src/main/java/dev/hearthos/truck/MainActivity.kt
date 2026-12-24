package dev.hearthos.truck

import android.os.Bundle
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import dev.hearthos.truck.data.backToBefore
import dev.hearthos.truck.data.followed
import dev.hearthos.truck.ui.family
import androidx.lifecycle.lifecycleScope
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.border
import dev.hearthos.truck.ui.futureBackground
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.Chip
import dev.hearthos.truck.ui.FlameTile
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.TabIcon
import dev.hearthos.truck.ui.lookFor
import dev.hearthos.truck.ui.pages.CodesPage
import dev.hearthos.truck.ui.pages.FindDataPage
import dev.hearthos.truck.ui.pages.TruckDataPage
import dev.hearthos.truck.ui.pages.FirstStartPage
import dev.hearthos.truck.ui.pages.GaugesPage
import dev.hearthos.truck.ui.pages.HomePage
import dev.hearthos.truck.ui.pages.LaptopPage
import dev.hearthos.truck.ui.pages.MapPage
import dev.hearthos.truck.ui.pages.RecordingsPage
import dev.hearthos.truck.ui.pages.RemoteStartPage
import dev.hearthos.truck.ui.pages.SettingsPage
import dev.hearthos.truck.ui.pages.TowingPage
import dev.hearthos.truck.ui.pages.TripPage
import dev.hearthos.truck.ui.pages.TruckPage
import dev.hearthos.truck.ui.pages.UpkeepPage
import dev.hearthos.truck.ui.pages.XboxPage
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Hearth Truck draws its own bar where "Apps stop above our bar" keeps other apps away (the cutout): its window
        // goes over the cutout, so the page never gets a gap at the bottom (or side)
        if (android.os.Build.VERSION.SDK_INT >= 30) window.attributes = window.attributes.apply { layoutInDisplayCutoutMode = android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS }
        // and its own insets: the page pads itself for the status bar only (systemBarsPadding), never for the cutout
        // (Dec 12, 11:37: Android's default padding squeezed Hearth Truck into the cutout's leftover too)
        androidx.core.view.WindowCompat.setDecorFitsSystemWindows(window, false)
        val app = application as TruckApp
        // A page to open on (CI's pictures, the home screen's tiles): ?screen=gauges, &look=cabin; CI's pictures also
        // pick a layout, a bar and colors (&layout=cockpit &bar=pill &colors=preset:rail), and debug builds can be
        // given example readings (&demo=true) so a picture can be laid beside its mockup.
        val start = intent.getStringExtra("screen")?.let { s -> Page.entries.firstOrNull { it.name.equals(s, true) } }
        val o = Overrides(intent.getStringExtra("look"), intent.getStringExtra("layout"), intent.getStringExtra("bar"), intent.getStringExtra("colors"), intent.getBooleanExtra("nodim", false), intent.getStringExtra("background"), intent.getStringExtra("hearth"))
        if (BuildConfig.DEBUG && intent.getBooleanExtra("demo", false)) dev.hearthos.truck.data.Demo.fill()
        if (BuildConfig.DEBUG && intent.getBooleanExtra("demo", false) && intent.getStringExtra("layout") == "towhaul") dev.hearthos.truck.data.Demo.towing()
        // CI's pictures of a bar's panel (the Tab bar's climate, Split corners' open apps, the players, HVAC's mode)
        if (BuildConfig.DEBUG) dev.hearthos.truck.ui.bar.demoPanel = intent.getStringExtra("panel")
        if (BuildConfig.DEBUG) dev.hearthos.truck.ui.boards.startOnMusic = intent.getStringExtra("card") == "music"
        if (BuildConfig.DEBUG) dev.hearthos.truck.ui.boards.startOnStock = intent.getStringExtra("card") == "stock"
        // CI's pictures of the quick switch (never saved): which ways (a,b,c), Shizuku as running, the one full screen,
        // Expand, Swap held
        if (BuildConfig.DEBUG) {
            val q = dev.hearthos.truck.data.QuickSwitch
            intent.getStringExtra("quick")?.let { q.demo = dev.hearthos.truck.data.QuickOpts.parse(it) }
            if (intent.hasExtra("quickshizuku")) q.demoShizuku = intent.getBooleanExtra("quickshizuku", false)
            intent.getStringExtra("quickfront")?.let { q.front.value = dev.hearthos.truck.data.QApp.of(it) }
            q.expanded.value = intent.getBooleanExtra("quickexpand", false)
            if (intent.getBooleanExtra("quicklook", false)) q.lookAt.value = true
            intent.getStringExtra("quickwedges")?.let { q.wedges.value = true; q.demoHover = dev.hearthos.truck.data.QApp.of(it) }
        }
        // CI's pictures of the Fueling up button while fueling, and of the sheet after (never saved)
        if (BuildConfig.DEBUG) intent.getStringExtra("fueling")?.let { demoFueling(app, it) }
        // CI's pictures of Theater: example sites and titles in memory only (never saved), the truck parked or moving
        if (BuildConfig.DEBUG && intent.getBooleanExtra("theaterdemo", false)) dev.hearthos.truck.ui.theater.TheaterDemo.fill(app, intent.getStringExtra("drive") ?: "parked", intent.getBooleanExtra("theaternote", false), lifecycleScope)
        // CI's picture of the one-tap offer (nothing is changed unless it's tapped)
        demoFix = BuildConfig.DEBUG && intent.getBooleanExtra("fixoffer", false)
        // Settings opened at one row (a link's deep link: &settings=tank; the owner, Dec 12), with screen=Settings
        intent.getStringExtra("settings")?.let { k -> if (k in dev.hearthos.truck.ui.pages.SettingsSpot.KEYS) dev.hearthos.truck.ui.pages.SettingsSpot.target.value = k }
        dev.hearthos.truck.data.StereoVolume.start(this)
        // Hide the stereo's own two bottom bars (its Android navigation bar) while this is in front, when that's on.
        lifecycleScope.launch { app.settings.value.collect { applyBars(it.hideStereoBars) } }
        setContent { HearthTruck(app, start, o, this) }
    }

    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        // Home, Apps, Recents and the climate from the bar over other apps open a page here
        intent.getStringExtra("screen")?.let { s -> Page.entries.firstOrNull { it.name.equals(s, true) } }?.let { goTo.value = it }
    }

    override fun onResume() {
        super.onResume()
        inFront = true
        // back in Hearth Truck: none of Stereo, Maps or Music is full screen in front now
        if (!(BuildConfig.DEBUG && intent.hasExtra("quickfront"))) dev.hearthos.truck.data.QuickSwitch.front.value = null
        // in front: our own bar is on the page, so the one over other apps goes
        dev.hearthos.truck.ui.bar.OverlayBar.hide(this)
    }

    override fun onPause() {
        super.onPause()
        inFront = false
        dev.hearthos.truck.ui.bar.OverlayBar.show(application as TruckApp)
        dev.hearthos.truck.ui.bar.BarService.start(this)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) applyBars((application as TruckApp).settings.value.value.hideStereoBars)
    }

    private fun applyBars(hide: Boolean) {
        val c = WindowCompat.getInsetsController(window, window.decorView)
        if (hide) {
            c.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            c.hide(WindowInsetsCompat.Type.systemBars())
        } else c.show(WindowInsetsCompat.Type.systemBars())
        // checked live a moment later: the maker's SystemUI might not hide them (Quick settings says so)
        window.decorView.postDelayed({
            val shown = ViewCompat.getRootWindowInsets(window.decorView)?.isVisible(WindowInsetsCompat.Type.navigationBars())
            stereoBarsShowing.value = shown
        }, 700)
    }

    companion object {
        /** Whether the stereo's bars are showing right now (null: couldn't tell), checked after each hide. */
        val stereoBarsShowing = MutableStateFlow<Boolean?>(null)
        /** Hearth Truck is in front now (its own bar is on the page). */
        @Volatile var inFront = false
        /** A page asked for from outside (the bar over other apps). */
        val goTo = MutableStateFlow<Page?>(null)
        /** CI's picture of the one-tap offer (debug builds). */
        @Volatile var demoFix = false
    }
}

/** CI's pictures (debug builds): "active" a fueling started at 23 %, "sheet" the price sheet, "ask" the sheet asking for gallons. */
private fun demoFueling(app: TruckApp, what: String) {
    val now = System.currentTimeMillis()
    val s = dev.hearthos.truck.data.FuelSession(now - 4 * 60_000, 23.0, now - 4 * 60_000, true, 48210.0)
    when (what) {
        "active" -> app.fueling.demo(s)
        "sheet" -> app.fuelSheet.value = FuelSheet(dev.hearthos.truck.data.FuelDone(s, now, 82.0, 21.2, "drove off", null), saved = true, error = null)
        "ask" -> {
            val none = s.copy(beforePct = null, beforeAt = null, beforeLive = false)
            app.fuelSheet.value = FuelSheet(dev.hearthos.truck.data.FuelDone(none, now, 80.0, null, "button", dev.hearthos.truck.data.fuelGallons(null, 80.0, 36.0).second), saved = false, error = null)
        }
    }
}

/** CI's choices for a picture (never saved). */
data class Overrides(val look: String?, val layout: String?, val bar: String?, val colors: String?, val noDim: Boolean = false, val background: String? = null, val hearth: String? = null)

@Composable
fun HearthTruck(app: TruckApp, start: Page?, o: Overrides, activity: ComponentActivity) {
    val settings by app.settings.value.collectAsState()
    val layout = dev.hearthos.truck.data.Layout.of(o.layout ?: settings.layout)
    val barStyle = dev.hearthos.truck.data.BarStyle.of(o.bar ?: settings.bar, layout)
    // Settings › Look › Background: Day & night draws a light layout dark after sunset (where the truck is)
    val placeNow by app.place.collectAsState()
    val nightNow = dev.hearthos.truck.data.Sun.isNight(placeNow, dev.hearthos.truck.ui.boards.nowMillis(), java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY))
    // Follow my PC: the PC's look over his own settings, which stay as they are
    val pcLook by dev.hearthos.truck.data.PcFollow.now.collectAsState()
    val shown = settings.followed(pcLook)
    val look = when {
        o.look != null -> lookFor(o.look)
        else -> dev.hearthos.truck.ui.pageLook(o.colors ?: shown.colors, layout, dev.hearthos.truck.data.BgMode.of(o.background ?: shown.background), nightNow && !o.noDim, o.hearth ?: shown.hearthLook)
    }
    var page by remember { mutableStateOf(start ?: if (settings.setupDone) Page.Main else Page.FirstStart) }
    val readings by TruckData.readings.collectAsState()
    val go: (Page) -> Unit = { page = it }
    val context = androidx.compose.ui.platform.LocalContext.current
    // Back: a page goes back to the page it opens from, and the main screen to the app you came from.
    val back: () -> Unit = {
        when (page) {
            Page.Main -> activity.moveTaskToBack(true)
            Page.FirstStart -> {}
            else -> page = page.tab ?: Page.Main
        }
    }
    BackHandler(enabled = page != Page.Main && page != Page.FirstStart) { back() }
    val vol by dev.hearthos.truck.data.StereoVolume.now.collectAsState()
    val main = remember { android.os.Handler(android.os.Looper.getMainLooper()) }
    val asked by MainActivity.goTo.collectAsState()
    androidx.compose.runtime.LaunchedEffect(asked) { asked?.let { page = it; MainActivity.goTo.value = null } }
    var note by remember { mutableStateOf<dev.hearthos.truck.ui.bar.Note?>(null) }
    // our bar over every app is on but Android hasn't allowed "Display over other apps" yet: one button to allow it
    androidx.compose.runtime.LaunchedEffect(settings.overlayBar, settings.setupDone) {
        if (settings.setupDone && settings.overlayBar && !dev.hearthos.truck.ui.bar.OverlayBar.allowed(context))
            note = dev.hearthos.truck.ui.bar.Note("Our bar over every app needs Android's \"Display over other apps\" for Hearth Truck.", "Allow it", run = {
                runCatching { context.startActivity(android.content.Intent(android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION, android.net.Uri.parse("package:${context.packageName}")).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }
            })
    }
    // Shizuku by itself and the stereo's bars off for good, offered in one tap once each start while Shizuku is running
    // and they aren't set up (the owner, Dec 24); a tap on the words puts it away
    val shizukuNow by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
    var fixOffered by remember { mutableStateOf(false) }
    androidx.compose.runtime.LaunchedEffect(shizukuNow, settings.setupDone, page) {
        if (fixOffered || page != Page.Main) return@LaunchedEffect
        val demo = MainActivity.demoFix
        val words = if (demo) dev.hearthos.truck.data.FixForGood.offer(true, true, dev.hearthos.truck.data.FixForGood.todo(false, false, false, null))
            else kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { dev.hearthos.truck.data.FixForGood.offer(settings.setupDone, shizukuNow == "Ready", dev.hearthos.truck.data.FixForGood.now(app)) }
        if (words == null) return@LaunchedEffect
        // never over another message that's up
        while (note != null) kotlinx.coroutines.delay(500)
        fixOffered = true
        note = dev.hearthos.truck.ui.bar.Note(words, dev.hearthos.truck.data.FixForGood.BUTTON, stay = true, run = {
            main.post { note = dev.hearthos.truck.ui.bar.Note("Setting it up…", stay = true) } // after this message closes
            app.scope.launch(kotlinx.coroutines.Dispatchers.IO) {
                val said = dev.hearthos.truck.data.FixForGood.run(app)
                main.post { note = dev.hearthos.truck.ui.bar.Note(said, "OK", stay = true, run = {}) }
            }
        })
    }
    // Hearth's look just came up over the one he had (once): the way back is right there (red flag 9)
    androidx.compose.runtime.LaunchedEffect(Unit) {
        if (!app.justMoved || settings.styleBefore.isEmpty()) return@LaunchedEffect
        app.justMoved = false
        while (note != null) kotlinx.coroutines.delay(500)
        note = dev.hearthos.truck.ui.bar.Note("Hearth Truck now looks like Hearth on your PC. Change it in Settings › Personalization.", "Go back to how it was", stay = true, run = { app.settings.change { backToBefore() } })
    }
    val climateWhyNot = remember(page) { dev.hearthos.truck.data.ClimateSender.whyNot(context) }
    // the quick switch (Stereo, Maps, Music; data/QuickSwitch.kt): the Drive card is where they go in Hearth Truck
    val qOpts = dev.hearthos.truck.data.QuickSwitch.opts(settings)
    val qCard by dev.hearthos.truck.data.QuickSwitch.card.collectAsState()
    val qCur by app.quick.current.collectAsState()
    val qLast by app.quick.last.collectAsState()
    val qShizukuNow by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
    val qShizuku = remember(qShizukuNow) { dev.hearthos.truck.ui.bar.QuickGo.shizuku() }
    val qHasCard = layout == dev.hearthos.truck.data.Layout.Drive || layout == dev.hearthos.truck.data.Layout.Rugged || layout == dev.hearthos.truck.data.Layout.Hearth
    val qShowing = if (page == Page.Main && qHasCard) qCard else null
    val qPick: (dev.hearthos.truck.data.QApp) -> Unit = { a -> dev.hearthos.truck.ui.bar.QuickGo.inApp(app, a, qHasCard, page == Page.Main) { page = Page.Main } }
    val qSwapTo = dev.hearthos.truck.data.flipTarget(qShowing ?: qCur, qLast)
    val ctl = dev.hearthos.truck.ui.bar.BarCtl(
        climate = readings.climate, climateWhyNot = climateWhyNot, vol = vol,
        moving = (readings.speedMph ?: readings.gpsMph ?: 0.0) > 3.0,
        home = { dev.hearthos.truck.maps.LiveConsole.expanded.value = false; dev.hearthos.truck.data.QuickSwitch.expanded.value = false; if (!dev.hearthos.truck.data.StereoNav.home(context)) page = Page.Main },
        back = back,
        apps = { page = Page.Apps },
        openClimate = { page = Page.Climate },
        press = { k -> note = dev.hearthos.truck.ui.bar.pressClimate(context, k, climateWhyNot, readings.climate) },
        volStep = { d -> dev.hearthos.truck.data.StereoVolume.step(context, d) },
        mute = { dev.hearthos.truck.data.StereoVolume.toggleMute(context) },
        setVol = { v -> dev.hearthos.truck.data.StereoVolume.set(context, v) },
        // all open apps: always Hearth Truck's own Open apps page, never Android's Recents (the stereo shows its stock bars with it)
        recents = { page = Page.OpenApps },
        air = { m ->
            if (climateWhyNot != null) note = dev.hearthos.truck.ui.bar.pressClimate(context, m.key, climateWhyNot, readings.climate)
            else dev.hearthos.truck.data.ClimateDriver.setAir(context, m) { o -> main.post { if (!o.ok || !m.key.tried) note = dev.hearthos.truck.ui.bar.Note(o.words + if (!m.key.tried) " (please try: tell Claude if it did something else)" else "") } }
        },
        sync = settings.syncTemps,
        toggleSync = {
            val on = !settings.syncTemps
            if (app.settings.change { copy(syncTemps = on) } && on) dev.hearthos.truck.data.ClimateDriver.sync(context) { o -> main.post { note = dev.hearthos.truck.ui.bar.Note(o.words) } }
        },
        maps = { dev.hearthos.truck.ui.boards.openMapsApp(app, context) },
        music = { dev.hearthos.truck.ui.boards.openPlayerApp(context) },
        stock = { dev.hearthos.truck.ui.bar.openStockNow(app) },
        outsideF = readings.outsideF,
        here = when (page) { Page.Main -> "home"; Page.Apps, Page.OpenApps -> "apps"; Page.Climate -> "climate"; Page.Quick, Page.Settings, Page.Style -> "quick"; else -> "" },
        openQuick = { page = Page.Quick }, search = { dev.hearthos.truck.data.QuickSearch.ask.value = true; page = Page.Quick },
        quick = qOpts, showing = qShowing, pick = qPick, swapTo = qSwapTo, swap = { qPick(qSwapTo) },
        swapHold = { dev.hearthos.truck.data.QuickSwitch.finger.value = null; dev.hearthos.truck.data.QuickSwitch.wedges.value = true },
        marks = if (qHasCard) dev.hearthos.truck.ui.bar.QuickGo.marks(qShizuku) else emptySet(),
    )
    CompositionLocalProvider(androidx.compose.material3.LocalTextStyle provides androidx.compose.material3.LocalTextStyle.current.copy(fontFamily = look.family()), LocalLook provides look, dev.hearthos.truck.ui.LocalStyle provides dev.hearthos.truck.ui.StyleNow(layout, barStyle, settings.sideBarLeft), dev.hearthos.truck.ui.boards.LocalOpenData provides { page = Page.AllData }) {
        Box((if (look.fx != null) Modifier.fillMaxSize().futureBackground(look.fx) else Modifier.fillMaxSize().background(look.bg)).systemBarsPadding()) {
            if (look.fx != null) dev.hearthos.truck.ui.pages.WallpaperLayer(app, settings)
            dev.hearthos.truck.ui.DesignUnits(dev.hearthos.truck.data.TextSize.of(settings.textSize).scale) {
                // the stock Chevy screen expanded from its card fills the main area (Shrink, Home or another page ends it)
                val consoleBig by dev.hearthos.truck.maps.LiveConsole.expanded.collectAsState()
                var lastPage by remember { mutableStateOf(page) }
                if (lastPage != page) { lastPage = page; dev.hearthos.truck.maps.LiveConsole.expanded.value = false }
                val body: @Composable () -> Unit = {
                    if (consoleBig && page == Page.Main) dev.hearthos.truck.ui.boards.LiveStockCard(Modifier.fillMaxSize(), expandedView = true)
                    else if (page.ownTop) NewPage(app, page, go, ctl)
                    else OldPage(app, page, go, back, settings, readings)
                }
                // Theater's viewer full screen (⤢, or the page's own video full screen): no bar
                val theaterFull by dev.hearthos.truck.ui.theater.TheaterNav.fullScreen.collectAsState()
                if (page == Page.FirstStart || (page == Page.TheaterViewer && theaterFull)) body()
                else dev.hearthos.truck.ui.bar.BarFrame(barStyle, ctl) { body() }
                note?.let { n -> dev.hearthos.truck.ui.bar.NoteBanner(n) { note = null } }
                // a finished fueling (the Fueling up button): its price, or its gallons, over every page
                val fuelSheet by app.fuelSheet.collectAsState()
                fuelSheet?.let { fs -> dev.hearthos.truck.ui.boards.FuelSheetView(app, fs) { dev.hearthos.truck.ui.pages.openSettings({ p -> page = p }, "tank") } }
                // the fueling couldn't be kept on disk: say so (it still runs)
                val fuelProblem by app.fueling.problem.collectAsState()
                fuelProblem?.let { p -> androidx.compose.runtime.LaunchedEffect(p) { note = dev.hearthos.truck.ui.bar.Note(p, "OK", run = { app.fueling.problem.value = null }) } }
            }
            // Darker at night: the whole screen dimmed after sunset where the truck is (7 pm–7 am without a GPS fix)
            val place by app.place.collectAsState()
            val t = dev.hearthos.truck.ui.boards.nowMillis()
            if (!o.noDim && settings.darkerAtNight && dev.hearthos.truck.data.Sun.isNight(place, t, java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY)))
                Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.35f)))
        }
    }
}

/** The new look's pages (drawn in the mockups' units). */
@Composable
private fun NewPage(app: TruckApp, page: Page, go: (Page) -> Unit, ctl: dev.hearthos.truck.ui.bar.BarCtl) {
    when (page) {
        Page.Main -> dev.hearthos.truck.ui.boards.MainBoard(app, go, ctl)
        Page.Climate -> dev.hearthos.truck.ui.pages.ClimatePage(ctl) { go(Page.Main) }
        Page.Quick -> dev.hearthos.truck.ui.pages.QuickPage(app, go, ctl)
        Page.Style -> dev.hearthos.truck.ui.pages.StylePage(app, go)
        Page.Settings -> dev.hearthos.truck.ui.pages.SettingsPage(app, go)
        Page.Apps -> dev.hearthos.truck.ui.pages.AppsPage(go)
        Page.OpenApps -> dev.hearthos.truck.ui.pages.OpenAppsPage(go)
        Page.Truck -> dev.hearthos.truck.ui.boards.TruckNewPage(app, go)
        Page.Trip -> dev.hearthos.truck.ui.boards.TripNewPage(app, go)
        Page.Theater -> dev.hearthos.truck.ui.theater.TheaterHome(app, go)
        Page.TheaterTitle -> dev.hearthos.truck.ui.theater.TheaterTitlePage(app, go)
        Page.TheaterViewer -> dev.hearthos.truck.ui.theater.TheaterViewerPage(app, go)
        Page.TheaterSettings -> dev.hearthos.truck.ui.theater.TheaterSettingsPage(app, go)
        else -> {}
    }
}

/** The pages from before the new look, with their own top (in the screen's own units). */
@Composable
private fun OldPage(app: TruckApp, page: Page, go: (Page) -> Unit, back: () -> Unit, settings: dev.hearthos.truck.data.TruckSettings, readings: dev.hearthos.truck.data.Readings) {
    val look = LocalLook.current
    dev.hearthos.truck.ui.NormalUnits {
        Column(Modifier.fillMaxSize()) {
            // The top: back, the flame, the page's name and what it's about, where the truck's data comes from, the time.
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (page != Page.FirstStart) Text("‹", color = look.text, fontSize = 34.sp, modifier = Modifier.clickable { back() }.padding(end = 14.dp))
                FlameTile(30)
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text(page.title(settings), color = look.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                    Text(page.subtitle(settings), color = look.muted, fontSize = 12.sp)
                }
                if (page in listOf(Page.Gauges, Page.Truck3D, Page.Codes, Page.TripLog, Page.Maps, Page.Towing)) {
                    val src = readings.from.values.firstOrNull()
                    Chip(if (src != null) "● Truck data: ${src.words}" else "● No truck data yet", if (src != null) look.good else look.warn)
                    Spacer(Modifier.width(10.dp))
                }
                Text(SimpleDateFormat("h:mm", Locale.US).format(Date()), color = look.soft, fontSize = 14.sp)
            }
            Box(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 16.dp)) {
                when (page) {
                    Page.Gauges -> GaugesPage(app, go)
                    Page.Truck3D -> TruckPage(app, go)
                    Page.Codes -> CodesPage(app, go)
                    Page.TripLog -> TripPage(app, go)
                    Page.FindData -> FindDataPage(app, go)
                    Page.AllData -> TruckDataPage(app, go)
                    Page.FirstStart -> FirstStartPage(app, go)
                    Page.Towing -> TowingPage(app, go)
                    Page.Upkeep -> UpkeepPage(app, go)
                    Page.Map -> MapPage(app, go)
                    Page.Maps -> dev.hearthos.truck.ui.pages.MapsPage(app, go)
                    Page.Recordings -> RecordingsPage(app, go)
                    Page.Laptop -> LaptopPage(app, go)
                    Page.Xbox -> XboxPage(app, go)
                    Page.Home -> HomePage(app, go)
                    Page.RemoteStart -> RemoteStartPage(app, go)
                    Page.Claude -> dev.hearthos.truck.ui.pages.ClaudePage(app)
                    else -> {}
                }
            }
        }
    }
}

@Composable
fun Dot(color: Color) = Box(Modifier.size(10.dp).clip(RoundedCornerShape(99.dp)).background(color))
