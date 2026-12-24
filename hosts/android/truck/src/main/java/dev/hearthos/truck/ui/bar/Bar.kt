@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)

package dev.hearthos.truck.ui.bar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.Climate
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.data.Vol
import dev.hearthos.truck.data.lit
import dev.hearthos.truck.data.tempWords
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Look
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Everything a bar does (every bar style shares it): Home, Back, Apps, the truck's climate buttons (read live: lit =
 * on in the truck right now, "--" until the stereo sends the climate), the climate page, and the stereo's volume.
 */
class BarCtl(
    val climate: Climate?,
    /** Why the climate buttons can't work on this stereo (no CAN app), or null. */
    val climateWhyNot: String?,
    val vol: Vol?,
    /** The truck is moving (the slim bar slims down). */
    val moving: Boolean,
    val home: () -> Unit,
    val back: () -> Unit,
    val apps: () -> Unit,
    val openClimate: () -> Unit,
    val press: (ClimateKey) -> Unit,
    val volStep: (Int) -> Unit,
    val mute: () -> Unit,
    val setVol: (Int) -> Unit,
    /** Recents: always Hearth Truck's own Open apps page (never Android's Recents: the stereo's stock bars come with it). */
    val recents: () -> Unit = {},
    /** Sets where the air goes (one of the five toggles; see driveAirMode). */
    val air: (dev.hearthos.truck.data.AirMode) -> Unit = {},
    /** Hearth Truck's own SYNC (the truck has none): on, and turning it on or off. */
    val sync: Boolean = false,
    val toggleSync: () -> Unit = {},
    /** The Dec 12 bars' own keys: the maps app full screen, the player, the stock stereo (the truck's factory screen). */
    val maps: () -> Unit = {},
    val music: () -> Unit = {},
    val stock: () -> Unit = {},
    /** The outside temperature (the Tab bar's status line), null until read. */
    val outsideF: Double? = null,
    /** Where Hearth Truck is now ("home", "apps", "climate"; "" in another app), so a bar lights that key. */
    val here: String = "",
    /** Hearth's own bar: Quick settings, and the same page with its search box ready to type in. */
    val openQuick: () -> Unit = {},
    val search: () -> Unit = {},
    /** The quick switch (data/QuickSwitch.kt): which ways are on (A, B, C), the one showing (lit on A), a pick, Swap
     *  (tap: `swap` to `swapTo`; held: `swapHold`), and the ones that open full screen only (no Shizuku: the mark). */
    val quick: dev.hearthos.truck.data.QuickOpts = dev.hearthos.truck.data.QuickOpts.OFF,
    val showing: dev.hearthos.truck.data.QApp? = null,
    val pick: (dev.hearthos.truck.data.QApp) -> Unit = {},
    val swapTo: dev.hearthos.truck.data.QApp = dev.hearthos.truck.data.QApp.Maps,
    val swap: () -> Unit = {},
    val swapHold: () -> Unit = {},
    val marks: Set<dev.hearthos.truck.data.QApp> = emptySet(),
) {
    val airMode: dev.hearthos.truck.data.AirMode? get() = dev.hearthos.truck.data.AirMode.of(climate)
    /** The bar's Air button: the next direction round. */
    fun nextAir() = air(dev.hearthos.truck.data.AirMode.next(airMode))
    /** The bar's Defrost button: the windshield (front defrost). */
    fun defrost() = air(dev.hearthos.truck.data.AirMode.Windshield)
    fun lit(k: ClimateKey): Boolean = k.lit(climate) == true
    val driver: String get() = tempWords(climate?.left)
    val passenger: String get() = tempWords(climate?.right)
    val fan: String get() = climate?.let { if (!it.on) "off" else it.fan.toString() } ?: "--"
    val volume: String get() = vol?.let { if (it.muted) "mute" else it.level.toString() } ?: "--"
}

/** Whether this is drawn small inside Settings › Style (no live parts, nothing to tap). */
val LocalPreview = staticCompositionLocalOf { false }

/** Press-and-hold repeats (fan, temperature, volume steps every 400 ms, like the stereo's own climate page). */
fun Modifier.repeatPress(enabled: Boolean = true, onPress: () -> Unit): Modifier = this.pointerInput(enabled) {
    if (!enabled) return@pointerInput
    kotlinx.coroutines.coroutineScope {
        awaitEachGesture {
            awaitFirstDown()
            onPress()
            val job: Job = launch { delay(500); while (true) { onPress(); delay(ClimateKey.REPEAT_MS) } }
            // wait for every finger to lift
            do { val e = awaitPointerEvent() } while (e.changes.any { it.pressed })
            job.cancel()
        }
    }
}

/**
 * A temperature: tap opens the climate page; hold it and slide up (warmer) or down (cooler) to step it, a step each
 * 40 units ("hold a temperature to step it").
 */
fun Modifier.tempGesture(onTap: () -> Unit, up: () -> Unit, down: () -> Unit): Modifier = this.pointerInput(Unit) {
    awaitEachGesture {
        val first = awaitFirstDown()
        val start = System.currentTimeMillis()
        var held = false
        var y0 = first.position.y
        var lifted = false
        while (!lifted) {
            val e = awaitPointerEvent()
            val c = e.changes.firstOrNull() ?: break
            if (!c.pressed) { lifted = true; break }
            if (!held && System.currentTimeMillis() - start > 400) { held = true; y0 = c.position.y }
            if (held) {
                val dy = c.position.y - y0
                if (dy <= -40f) { up(); y0 = c.position.y }
                if (dy >= 40f) { down(); y0 = c.position.y }
                c.consume()
            }
        }
        if (!held && System.currentTimeMillis() - start < 400) onTap()
    }
}

/** The bar's glass for a look (the mockups' deep blue in Aurora, white in Daylight glass, and so on). */
fun barBrush(l: Look): Brush =
    if (l.cut) Brush.linearGradient(listOf(Color(0xFF0A0812), Color(0xFF0A0812)))
    else if (l.light) Brush.linearGradient(listOf(Color.White.copy(alpha = 0.92f), mix(l.bg, Color.White, 0.5f).copy(alpha = 0.95f)))
    else Brush.linearGradient(listOf(mix(l.bg, l.accent, 0.20f).copy(alpha = 0.88f), mix(l.bg, Color.Black, 0.05f).copy(alpha = 0.94f)))

/** A bar key: an icon over its name; lit (the look's light, a short glowing line under it) when on in the truck. */
@Composable
fun BarKey(icon: String, name: String, lit: Boolean, enabled: Boolean = true, width: Dp = 74.dp, onLong: (() -> Unit)? = null, onClick: () -> Unit) {
    val l = LocalLook.current
    val c = if (lit) l.accent else l.soft
    Column(
        Modifier.width(width).height(118.dp).clip(RoundedCornerShape(22.dp)).combinedClickable(enabled = enabled, onLongClick = onLong, onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Icon(icon, c.copy(alpha = if (enabled) 1f else 0.32f), 44.dp)
        Spacer(Modifier.height(6.dp))
        Text(name, color = c.copy(alpha = if (enabled) 1f else 0.32f), fontSize = 17.sp, maxLines = 1)
        if (lit) { Spacer(Modifier.height(6.dp)); Box(Modifier.size(30.dp, 4.dp).clip(RoundedCornerShape(2.dp)).background(l.accent)) }
    }
}

@Composable
fun BarSep() {
    val l = LocalLook.current
    Box(Modifier.padding(horizontal = 6.dp).size(2.dp, 84.dp).background(l.fx?.edge ?: l.line))
}

/** A temperature in the bar: "82°" over "Driver"; "--" until the climate is read. */
@Composable
fun BarTemp(value: String, name: String, ctl: BarCtl, up: ClimateKey, down: ClimateKey, width: Dp = 112.dp, size: Int = 46) {
    val l = LocalLook.current
    Column(
        Modifier.width(width).height(118.dp).clip(RoundedCornerShape(22.dp)).tempGesture(ctl.openClimate, { ctl.press(up) }, { ctl.press(down) }),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Text(value, color = l.text, fontSize = size.sp, fontWeight = FontWeight.Light, maxLines = 1)
        Spacer(Modifier.height(6.dp))
        Text(name, color = l.soft, fontSize = 17.sp, maxLines = 1)
    }
}

/** ‹ 3 › with a small icon and its name under the number (fan, volume); the arrows repeat while held. */
@Composable
fun BarStep(value: String, icon: String, name: String, down: () -> Unit, up: () -> Unit, onValue: (() -> Unit)? = null) {
    val l = LocalLook.current
    Row(Modifier.height(118.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(38.dp).fillMaxHeight().repeatPress(onPress = down), contentAlignment = Alignment.Center) { Text("‹", color = l.soft, fontSize = 40.sp, fontWeight = FontWeight.ExtraLight) }
        Column(Modifier.width(64.dp).then(if (onValue != null) Modifier.clickable(onClick = onValue) else Modifier), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(value, color = l.text, fontSize = if (value.length > 3) 26.sp else 44.sp, fontWeight = FontWeight.Light, maxLines = 1)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(icon, l.soft, 20.dp, 2f)
                Spacer(Modifier.width(4.dp))
                Text(name, color = l.soft, fontSize = 16.sp)
            }
        }
        Box(Modifier.width(38.dp).fillMaxHeight().repeatPress(onPress = up), contentAlignment = Alignment.Center) { Text("›", color = l.soft, fontSize = 40.sp, fontWeight = FontWeight.ExtraLight) }
    }
}

/** Board 2: the one bar (the stereo's button bar and climate bar folded into one 150-unit bar). */
@Composable
fun OneBar(ctl: BarCtl) {
    val l = LocalLook.current
    val shape = l.shape(36.dp)
    Row(
        Modifier.padding(16.dp).fillMaxWidth().height(150.dp).clip(shape).background(barBrush(l)).rim(l, shape).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        // a long press on Home opens the stock Chevy screen; Stock opens it in one tap (the owner, Dec 12); with the
        // quick switch's A on, Stock moves into the raised tab, and C's Swap key sits right after Home
        // (with Swap, Back and Apps give it room: the board's wider Swap key)
        val nk = if (ctl.quick.swap) 57.dp else 68.dp
        BarKey("home", "Home", false, width = 68.dp, onLong = ctl.stock, onClick = ctl.home)
        if (ctl.quick.swap) SwapKey(ctl, 90.dp, 118.dp, LocalLook.current.accent, radius = 22.dp, icon = 32.dp, size = 15.sp)
        else if (!ctl.quick.bar) BarKey("radio", "Stock", false, width = 68.dp, onClick = ctl.stock)
        BarKey("back", "Back", false, width = nk, onClick = ctl.back)
        BarKey("apps", "Apps", false, width = nk, onClick = ctl.apps)
        BarKey("recents", "Recents", false, width = 68.dp, onClick = ctl.recents)
        BarSep()
        BarTemp(ctl.driver, "Driver", ctl, ClimateKey.DriverUp, ClimateKey.DriverDown)
        BarKey("defrost", "Defrost", ctl.lit(ClimateKey.FrontDefrost)) { ctl.defrost() }
        BarKey(ctl.airMode?.icon ?: "facefeet", "Air", false) { ctl.nextAir() }
        BarStep(ctl.fan, "fan", "fan", { ctl.press(ClimateKey.FanDown) }, { ctl.press(ClimateKey.FanUp) })
        BarKey("snow", "A/C", ctl.lit(ClimateKey.Ac)) { ctl.press(ClimateKey.Ac) }
        BarKey("recirc", "Recirc", ctl.lit(ClimateKey.Recirculate)) { ctl.press(ClimateKey.Recirculate) }
        BarTemp(ctl.passenger, "Passenger", ctl, ClimateKey.PassengerUp, ClimateKey.PassengerDown)
        BarSep()
        BarStep(ctl.volume, "vol", "vol", { ctl.volStep(-1) }, { ctl.volStep(1) }, onValue = ctl.mute)
    }
}

/**
 * Lays the page out with the chosen bar: along the bottom (One, Knobs, Slim), with the raised Home over the page's
 * edge (Curved), up the right edge (Side), or floating with its climate tab (Pill), and each bar's climate panel over
 * the page when it's open. Every bar style ends up here, so a page never has to know which one is in use.
 */
@Composable
fun BarFrame(style: BarStyle, ctl: BarCtl, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize()) {
        BarFrameIn(style, ctl, content)
        // the quick switch's C held: the wedges over the page and the bar
        if (ctl.quick.swap && !LocalPreview.current) WedgesLayer(ctl)
    }
}

@Composable
private fun BarFrameIn(style: BarStyle, ctl: BarCtl, content: @Composable () -> Unit) {
    var open by androidx.compose.runtime.remember(style) { mutableStateOf(false) }
    var knob by androidx.compose.runtime.remember { mutableStateOf<Pair<String, Int>?>(null) }
    val night = dev.hearthos.truck.ui.LocalStyle.current.layout == dev.hearthos.truck.data.Layout.Night
    val dim = Modifier.alpha(if (night) 0.85f else 1f)
    when (style) {
        // Hearth's own bar, as on the approved pictures: with Hearth's home, Stereo, Maps and Music are on the home's own
        // card, so nothing rides on the bar on any page; with an older home the switch does
        BarStyle.Hearth -> Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) { content() }
            val own = dev.hearthos.truck.ui.LocalStyle.current.layout == dev.hearthos.truck.data.Layout.Hearth
            Box(dim) { if (own) HearthBar(ctl) else WithRaisedSwitch(ctl, lift = 74.dp) { HearthBar(ctl) } }
        }
        BarStyle.One -> Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) { content() }
            // Night keeps the bar, dimmed; the quick switch's A rides on it as a raised tab
            Box(dim) { WithRaisedSwitch(ctl) { OneBar(ctl) } }
        }
        BarStyle.Curved -> Box(Modifier.fillMaxSize()) {
            Box(Modifier.fillMaxSize().padding(bottom = 140.dp)) { content() }
            if (open) CurvedFan(ctl) { open = false }
            Box(Modifier.align(Alignment.BottomCenter).then(dim)) { CurvedBar(ctl, open) { open = it } }
        }
        BarStyle.Side -> Row(Modifier.fillMaxSize()) {
            // on the left or the right edge (Settings › Look; the owner, Dec 12)
            val left = dev.hearthos.truck.ui.LocalStyle.current.sideLeft
            if (left) Box(dim) { SideBar(ctl, sideNav(), open) { open = it } }
            Box(Modifier.weight(1f).fillMaxSize()) {
                content()
                if (open) SidePanel(ctl, Modifier.align(if (left) Alignment.TopStart else Alignment.TopEnd).padding(top = 400.dp, start = if (left) 20.dp else 0.dp, end = if (left) 0.dp else 20.dp).width(850.dp)) { open = false }
            }
            if (!left) Box(dim) { SideBar(ctl, sideNav(), open) { open = it } }
        }
        BarStyle.Knobs -> Box(Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).fillMaxWidth()) { content() }
                Box(dim) { WithRaisedSwitch(ctl, lift = 70.dp) { KnobsBar(ctl) { which, steps -> knob = steps?.let { which to it } } } }
            }
            knob?.let { (which, steps) -> KnobPopup(which, steps, if (which == "Driver") ctl.driver else ctl.passenger, which == "Driver") }
        }
        BarStyle.Pill -> Box(Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).fillMaxWidth()) { content() }
                Spacer(Modifier.height(245.dp))
            }
            if (open) PillSheet(ctl, Modifier.align(Alignment.BottomCenter).padding(bottom = 260.dp).width(1080.dp)) { open = false }
            Box(Modifier.align(Alignment.BottomCenter).then(dim)) { PillBar(ctl, open) { open = it } }
        }
        BarStyle.Slim -> Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) { content() }
            Box(dim) { WithRaisedSwitch(ctl, lift = 70.dp) { SlimBar(ctl) } }
        }
        // the six more (docs/mockups/hearth-truck-more-layouts): the bar along the bottom, its panel over the page
        BarStyle.Keys, BarStyle.Tabs, BarStyle.Corners, BarStyle.Dock, BarStyle.Glass, BarStyle.Hvac -> Box(Modifier.fillMaxSize()) {
            var panel by androidx.compose.runtime.remember(style) { mutableStateOf(demoPanel) }
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).fillMaxWidth()) { content() }
                Box(dim) { NewBar(style, ctl, panel) { panel = it } }
            }
            panel?.let { p -> NewBarPanel(style, ctl, p) { panel = null } }
        }
    }
}

/** A short message over the bar (why a button can't work, a button not tried on the truck yet), with a button when there's something to do. */
data class Note(val text: String, val action: String? = null, val run: (() -> Unit)? = null, val at: Long = System.currentTimeMillis(), /** stays until it's tapped */ val stay: Boolean = false)

/** Presses a climate button: says why when it can't, and says so when its code hasn't been tried on the truck yet. */
fun pressClimate(ctx: android.content.Context, k: ClimateKey, whyNot: String?, climate: Climate?): Note? {
    val openStereo: () -> Unit = { dev.hearthos.truck.data.ClimateSender.openStereoClimate(ctx) }
    if (whyNot != null) return Note(whyNot, "Open the stereo's climate page", run = openStereo)
    if (!dev.hearthos.truck.data.ClimateSender.press(ctx, k)) return Note("Couldn't send ${k.words} to the stereo. Try again, or use the stereo's own climate page.", "Open the stereo's climate page", run = openStereo)
    return when {
        !k.tried -> Note("${k.words} sent (code ${k.code}). This code isn't tried on your truck yet: if it did something else, tell Claude.")
        climate == null -> Note("${k.words} sent. Waiting for the truck's climate to show what it did.")
        else -> null
    }
}

/** The message over the bar; it goes away by itself after 6 seconds, or when tapped. */
@Composable
fun NoteBanner(n: Note, close: () -> Unit) {
    val l = LocalLook.current
    androidx.compose.runtime.LaunchedEffect(n.at) { if (!n.stay) { delay(6000); close() } }
    Box(Modifier.fillMaxSize().padding(bottom = 190.dp, start = 40.dp, end = 40.dp), contentAlignment = Alignment.BottomCenter) {
        Row(
            Modifier.clip(RoundedCornerShape(26.dp)).background(mix(l.bg, l.text, 0.08f).copy(alpha = 0.97f)).border(1.dp, l.warn.copy(alpha = 0.6f), RoundedCornerShape(26.dp)).clickable(onClick = close).padding(horizontal = 28.dp, vertical = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(n.text, color = l.text, fontSize = 22.sp, modifier = Modifier.weight(1f, fill = false))
            if (n.action != null && n.run != null) {
                Spacer(Modifier.width(18.dp))
                Text(n.action, color = l.accent, fontSize = 22.sp, fontWeight = FontWeight.Medium, modifier = Modifier.clip(RoundedCornerShape(18.dp)).border(1.dp, l.accent, RoundedCornerShape(18.dp)).clickable { n.run?.invoke(); close() }.padding(horizontal = 18.dp, vertical = 10.dp))
            }
        }
    }
}

/** A bar on its own (Settings › Style's pictures of each bar). */
@Composable
fun BarOnly(style: BarStyle, ctl: BarCtl) {
    when (style) {
        BarStyle.Hearth -> WithRaisedSwitch(ctl, lift = 74.dp) { HearthBar(ctl) }
        BarStyle.One -> WithRaisedSwitch(ctl) { OneBar(ctl) }
        BarStyle.Curved -> CurvedBar(ctl, false) {}
        BarStyle.Side -> Box(Modifier.fillMaxHeight()) { SideBar(ctl, true, false) {} }
        BarStyle.Knobs -> WithRaisedSwitch(ctl, lift = 70.dp) { KnobsBar(ctl) { _, _ -> } }
        BarStyle.Pill -> PillBar(ctl, false) {}
        BarStyle.Slim -> WithRaisedSwitch(ctl, lift = 70.dp) { SlimBar(ctl) }
        // over other apps a panel can't open above the bar: its key opens Hearth Truck's page for it instead
        BarStyle.Keys, BarStyle.Tabs, BarStyle.Corners, BarStyle.Dock, BarStyle.Glass, BarStyle.Hvac -> NewBar(style, ctl, null) {}
    }
}
