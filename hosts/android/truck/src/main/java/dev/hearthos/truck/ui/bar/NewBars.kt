@file:OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)

package dev.hearthos.truck.ui.bar

import android.widget.Toast
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import dev.hearthos.truck.data.AirMode
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.data.FACTORY_SCREEN
import dev.hearthos.truck.data.Music
import dev.hearthos.truck.data.OpenTask
import dev.hearthos.truck.data.mmss
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.boards.clock
import dev.hearthos.truck.ui.boards.nowMillis
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.atan2
import kotlin.math.roundToInt

/*
 * The six more bars (docs/mockups/hearth-truck-more-layouts, bars.html; the owner, Dec 12: "add them all"):
 * Hard keys, Tab bar, Split corners, Icon dock, Glass and HVAC strip. Each is drawn in the mockups' units at its own
 * height (BarStyle.height), works on every page and as the bar over other apps, and asks for a panel over the page by
 * name ("climate", "apps", "player", "mode", "vol", "hint:…", "date"); over other apps a panel opens Hearth Truck's
 * page for it instead. Stock stereo sits right before Maps on every bar (the owner, Dec 12).
 */

/** CI's pictures only (debug builds, --es panel climate): the bar's panel shown open from the start. */
var demoPanel: String? = null

/** Opens the stock stereo (the truck's factory Chevy screen, else the stereo's launcher) from a bar; says why when it can't. */
fun openStockNow(app: dev.hearthos.truck.TruckApp) {
    app.scope.launch(Dispatchers.IO) {
        val (a, w) = dev.hearthos.truck.data.StereoNav.stockHome(app)
        val words = if (a != null) dev.hearthos.truck.data.StereoNav.openStock(app, a) else (w ?: "The stereo's own screen wasn't found.")
        if (words != null) android.os.Handler(android.os.Looper.getMainLooper()).post { Toast.makeText(app, words, Toast.LENGTH_LONG).show() }
    }
}

/** The open apps (Shizuku), checked every few seconds while a bar that shows them is up; null when it can't tell. */
object OpenApps {
    val tasks = MutableStateFlow<List<OpenTask>?>(null)
    suspend fun check(ownPkg: String) {
        val ready = runCatching { dev.hearthos.truck.bridge.Bridge.shizuku() == "Ready" }.getOrDefault(false)
        tasks.value = if (!ready) null else runCatching { dev.hearthos.truck.data.StereoKeys.openTasks().filter { it.pkg != ownPkg } }.getOrNull()
    }
}

@Composable
private fun rememberOpenTasks(): List<OpenTask>? {
    val ctx = LocalContext.current
    val preview = LocalPreview.current
    val t by OpenApps.tasks.collectAsState()
    if (!preview) LaunchedEffect(Unit) { while (true) { withContext(Dispatchers.IO) { OpenApps.check(ctx.packageName) }; delay(8000) } }
    return if (preview) null else t
}

/** Whether an app (the maps app, the player, the factory screen) is open now, by its package; false when it can't tell. */
private fun isOpen(tasks: List<OpenTask>?, pkg: String?): Boolean = pkg != null && tasks?.any { it.pkg == pkg } == true

/** A bar asks for a panel; over other apps the panel's page opens instead (the window is only the bar). */
@Composable
private fun asker(ctl: BarCtl, setPanel: (String?) -> Unit): (String?) -> Unit {
    val overlay = LocalOverlay.current
    val ctx = LocalContext.current
    return { p ->
        if (!overlay) setPanel(p)
        else if (p != null) when {
            p == "climate" || p == "mode" -> ctl.openClimate()
            p == "apps" -> ctl.recents()
            p == "player" -> ctl.music()
            p == "date" -> Toast.makeText(ctx, clock(System.currentTimeMillis(), "EEEE, MMMM d · h:mm a"), Toast.LENGTH_SHORT).show()
            p.startsWith("hint:") -> Toast.makeText(ctx, p.removePrefix("hint:"), Toast.LENGTH_SHORT).show()
            else -> {}
        }
    }
}

/** Tap does it; holding says what it does (the Hard keys' "hold a key to see what it does"). */
private fun Modifier.tapHold(tap: () -> Unit, hold: () -> Unit): Modifier = this.pointerInput(tap, hold) { detectTapGestures(onTap = { tap() }, onLongPress = { hold() }) }

/** The bar for a style (one of the six more). */
@Composable
fun NewBar(style: BarStyle, ctl: BarCtl, panel: String?, setPanel: (String?) -> Unit) {
    val ask = asker(ctl, setPanel)
    when (style) {
        BarStyle.Keys -> KeysBar(ctl, panel, ask)
        BarStyle.Tabs -> TabsBar(ctl, panel, ask)
        BarStyle.Corners -> CornersBar(ctl, panel, ask)
        BarStyle.Dock -> DockBar(ctl, panel, ask)
        BarStyle.Glass -> GlassBar(ctl, panel, ask)
        else -> HvacBar(ctl, panel, ask)
    }
}

// ================================================================= bar 1: Hard keys (250)

private val KEY_TOP = Color(0xFF34373C)
private val KEY_BOTTOM = Color(0xFF1C1E21)
private val KEY_TEXT = Color(0xFFD9D6CF)
private val KEY_DIM = Color(0xFF9A978F)

/** A raised factory key with its light (the LED glows in the accent when it's on). */
@Composable
private fun HardKey(x: Int, y: Int, w: Int, lit: Boolean, icon: String, label: String, hint: String, ask: (String?) -> Unit, hold: (() -> Unit)? = null, onClick: () -> Unit) {
    val l = LocalLook.current
    val c = if (lit) l.accent else KEY_TEXT
    Box(
        Modifier.offset(x.dp, y.dp).size(w.dp, 94.dp).clip(RoundedCornerShape(12.dp)).background(Brush.verticalGradient(listOf(KEY_TOP, KEY_BOTTOM)))
            .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(12.dp)).tapHold(onClick) { if (hold != null) hold() else ask("hint:$label: $hint") },
    ) {
        Box(Modifier.align(Alignment.TopCenter).padding(top = 8.dp).size(28.dp, 4.dp).clip(RoundedCornerShape(2.dp)).background(if (lit) l.accent else Color(0xFF4A4D52)))
        Column(Modifier.fillMaxSize().padding(top = 8.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Icon(icon, c, 36.dp)
            Spacer(Modifier.height(4.dp))
            Text(label.uppercase(), color = c, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 1.sp, maxLines = 1)
        }
    }
}

/** A wide key: ‹ value › with its name under it; the arrows step (and repeat while held), the value opens `tap`. */
@Composable
private fun WideKey(x: Int, y: Int, w: Int, value: String, icon: String?, name: String, down: () -> Unit, up: () -> Unit, tap: () -> Unit) {
    Box(Modifier.offset(x.dp, y.dp).size(w.dp, 94.dp).clip(RoundedCornerShape(12.dp)).background(Brush.verticalGradient(listOf(KEY_TOP, KEY_BOTTOM))).border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(12.dp))) {
        Row(Modifier.fillMaxSize().padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.width(48.dp).fillMaxHeight().repeatPress(onPress = down), contentAlignment = Alignment.Center) { Icon("chl", KEY_DIM, 34.dp) }
            Row(Modifier.weight(1f).fillMaxHeight().clickable(onClick = tap).padding(bottom = 18.dp), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                if (icon != null) { Icon(icon, Color.White, 30.dp); Spacer(Modifier.width(4.dp)) }
                Text(value, color = Color.White, fontSize = 40.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            }
            Box(Modifier.width(48.dp).fillMaxHeight().repeatPress(onPress = up), contentAlignment = Alignment.Center) { Icon("chr", KEY_DIM, 34.dp) }
        }
        Text(name.uppercase(), color = KEY_DIM, fontSize = 13.sp, letterSpacing = 1.sp, modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 6.dp))
    }
}

/** Bar 1: two rows of raised keys and a turning volume knob with the clock in it. */
@Composable
fun KeysBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    Box(Modifier.fillMaxWidth().height(250.dp).background(Brush.verticalGradient(listOf(Color(0xFF2A2C30), Color(0xFF141517))))) {
        Box(Modifier.fillMaxWidth().height(2.dp).background(Color(0xFF45484E)))
        // Stock stereo right before Maps (the owner, Dec 12); as before while the quick switch's A and C are off
        if (!ctl.quick.bar && !ctl.quick.swap) {
            HardKey(20, 20, 140, ctl.here == "home", "home", "Home", "Hearth Truck's main screen", ask, hold = ctl.stock, onClick = ctl.home)
            HardKey(170, 20, 140, false, "back", "Back", "Back one step", ask, onClick = ctl.back)
            HardKey(320, 20, 140, ctl.here == "apps", "recents", "Open apps", "Every app that's open; switch or close one", ask, onClick = ctl.recents)
            HardKey(730, 20, 140, false, "radio", "Stock", "The truck's own Chevy screen", ask, onClick = ctl.stock)
            HardKey(880, 20, 140, false, "map", "Maps", "Your maps app, full screen", ask, onClick = ctl.maps)
            HardKey(1030, 20, 140, false, "music", "Music", "The player that's playing", ask, onClick = ctl.music)
        } else QuickHardKeys(ctl, ask)
        WideKey(20, 132, 250, ctl.driver, null, "Driver", { ctl.press(ClimateKey.DriverDown) }, { ctl.press(ClimateKey.DriverUp) }) { ask("climate") }
        WideKey(280, 132, 180, ctl.fan, "fan", "Fan", { ctl.press(ClimateKey.FanDown) }, { ctl.press(ClimateKey.FanUp) }) { ask("climate") }
        HardKey(740, 132, 86, false, ctl.airMode?.icon ?: "facefeet", "Mode", "Where the air goes, next one round", ask) { ctl.nextAir() }
        HardKey(834, 132, 86, ctl.lit(ClimateKey.FrontDefrost), "defrost", "Defrost", "Windshield defrost", ask) { ctl.defrost() }
        WideKey(930, 132, 250, ctl.passenger, null, "Passenger", { ctl.press(ClimateKey.PassengerDown) }, { ctl.press(ClimateKey.PassengerUp) }) { ask("climate") }
        // the knob: drag around it to turn the volume (a step every 18°), the clock in its cap
        var acc by remember { mutableFloatStateOf(0f) }
        Box(
            Modifier.offset(490.dp, 16.dp).size(220.dp).clip(CircleShape)
                .background(Brush.sweepGradient(listOf(Color(0xFF5B5F66), Color(0xFF2A2C30), Color(0xFF6A6E75), Color(0xFF2A2C30), Color(0xFF5B5F66), Color(0xFF2A2C30), Color(0xFF6A6E75), Color(0xFF2A2C30), Color(0xFF5B5F66))))
                .pointerInput(Unit) {
                    val c = Offset(size.width / 2f, size.height / 2f)
                    var last = 0f
                    detectDragGestures(onDragStart = { p -> last = Math.toDegrees(atan2((p.y - c.y).toDouble(), (p.x - c.x).toDouble())).toFloat(); ask("vol") }) { ch, _ ->
                        val a = Math.toDegrees(atan2((ch.position.y - c.y).toDouble(), (ch.position.x - c.x).toDouble())).toFloat()
                        var d = a - last; if (d > 180) d -= 360; if (d < -180) d += 360
                        last = a; acc += d
                        while (acc >= 18f) { ctl.volStep(1); acc -= 18f }
                        while (acc <= -18f) { ctl.volStep(-1); acc += 18f }
                    }
                },
        ) {
            Canvas(Modifier.fillMaxSize().padding(10.dp)) {
                val r = size.width / 2; val cc = Offset(r, r)
                drawCircle(Color(0xFF1D1F22), r, cc)
                for (i in 0 until 90) {
                    val a = Math.toRadians(i * 4.0)
                    drawLine(Color(0xFF3A3D42), Offset(cc.x + (r - 16f) * kotlin.math.cos(a).toFloat(), cc.y + (r - 16f) * kotlin.math.sin(a).toFloat()), Offset(cc.x + r * kotlin.math.cos(a).toFloat(), cc.y + r * kotlin.math.sin(a).toFloat()), 3f)
                }
            }
            Column(
                Modifier.align(Alignment.Center).size(164.dp).clip(CircleShape).background(Brush.radialGradient(listOf(Color(0xFF3C3F45), Color(0xFF151618)))),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
            ) {
                Text(clock(t), color = l.accent, fontSize = 34.sp, fontFamily = FontFamily.Monospace, modifier = Modifier.clip(RoundedCornerShape(6.dp)).background(Color(0xFF0B0C0D)).clickable { ask("date") }.padding(horizontal = 12.dp, vertical = 2.dp))
                Spacer(Modifier.height(6.dp))
                Text("VOL ${ctl.volume}", color = Color(0xFFBDB9B0), fontSize = 18.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 2.sp, modifier = Modifier.clickable(onClick = ctl.mute))
            }
        }
    }
}

/** Hard keys with the quick switch: A's Stereo, Maps and Music as the first three keys, C's Swap beside them. */
@Composable
private fun QuickHardKeys(ctl: BarCtl, ask: (String?) -> Unit) {
    val l = LocalLook.current
    // The quick switch: with A on, Stereo, Maps and Music are the
    // first three keys (a light under the one showing; the board), Home, Back and Open apps after the knob; C's Swap
    // joins the switch's side (four narrower keys there).
    val sw = ctl.quick.bar
    val swapSide = if (ctl.quick.swap) (if (sw) 0 else 1) else -1
    fun x(side: Int, i: Int) = if (side == swapSide) (if (side == 0) 20 else 734) + i * 111 else (if (side == 0) 20 else 730) + i * 150
    fun w(side: Int) = if (side == swapSide) 103 else 140
    val navSide = if (sw) 1 else 0
    val appSide = 1 - navSide
    HardKey(x(navSide, 0), 20, w(navSide), ctl.here == "home", "home", "Home", "Hearth Truck's main screen", ask, hold = ctl.stock, onClick = ctl.home)
    HardKey(x(navSide, 1), 20, w(navSide), false, "back", "Back", "Back one step", ask, onClick = ctl.back)
    HardKey(x(navSide, 2), 20, w(navSide), ctl.here == "apps", "recents", "Open apps", "Every app that's open; switch or close one", ask, onClick = ctl.recents)
    val three = listOf(
        Triple(dev.hearthos.truck.data.QApp.Stereo, "The truck's own Chevy screen", ctl.stock),
        Triple(dev.hearthos.truck.data.QApp.Maps, "Your maps app, full screen", ctl.maps),
        Triple(dev.hearthos.truck.data.QApp.Music, "The player that's playing", ctl.music),
    )
    three.forEachIndexed { i, (a, hint, old) ->
        val on = sw && ctl.showing == a
        HardKey(x(appSide, i), 20, w(appSide), on, a.icon, if (a == dev.hearthos.truck.data.QApp.Stereo) stereoName(ctl) else a.label, hint + if (a in ctl.marks) " (opens full screen)" else "", ask, onClick = quickTap(ctl, a, old))
        if (sw) Box(Modifier.offset((x(appSide, i) + w(appSide) / 2 - 22).dp, 118.dp).size(44.dp, 5.dp).clip(RoundedCornerShape(3.dp)).background(if (on) l.accent else Color(0xFF3A3D42)))
        if (sw && a in ctl.marks) FullMark(KEY_DIM, 18.dp, Modifier.offset((x(appSide, i) + w(appSide) - 26).dp, 26.dp))
    }
    if (swapSide >= 0) SwapKey(ctl, w(swapSide).dp, 94.dp, KEY_TEXT, radius = 12.dp, icon = 30.dp, size = 14.sp, modifier = Modifier.offset(x(swapSide, 3).dp, 20.dp).background(Brush.verticalGradient(listOf(KEY_TOP, KEY_BOTTOM)), RoundedCornerShape(12.dp)))
}

// ================================================================= bar 2: Tab bar (180)

/** Bar 2: a thin status line (clock, outside, the air, volume − / +) over seven tabs. */
@Composable
fun TabsBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    val tasks = rememberOpenTasks()
    val bg = mix(l.bg, l.text, 0.05f)
    val mut = l.muted
    Column(Modifier.fillMaxWidth().height(180.dp).background(bg)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(l.text.copy(alpha = 0.12f)))
        Row(Modifier.fillMaxWidth().height(43.dp).padding(horizontal = 30.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(clock(t), color = l.text, fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
            Text(" " + clock(t, "a") + " · " + (ctl.outsideF?.let { "${it.roundToInt()} °F" } ?: "-- °F"), color = mut, fontSize = 19.sp)
            Spacer(Modifier.weight(1f))
            Icon("fan", mut, 22.dp); Text(" ${ctl.fan} · ", color = mut, fontSize = 19.sp)
            Icon(ctl.airMode?.icon ?: "facefeet", mut, 22.dp)
            Text(" " + (ctl.airMode?.words?.lowercase() ?: "air --") + " · A/C " + when (ctl.climate?.ac) { true -> "on"; false -> "off"; null -> "--" }, color = mut, fontSize = 19.sp)
            Spacer(Modifier.weight(1f))
            Box(Modifier.size(40.dp).repeatPress { ctl.volStep(-1) }, contentAlignment = Alignment.Center) { Icon("minus", l.text, 22.dp) }
            Icon("vol", l.text, 22.dp)
            Text(" ${ctl.volume} ", color = l.text, fontSize = 19.sp, modifier = Modifier.clickable(onClick = ctl.mute))
            Box(Modifier.size(40.dp).repeatPress { ctl.volStep(1) }, contentAlignment = Alignment.Center) { Icon("plus", l.text, 22.dp) }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(l.text.copy(alpha = 0.08f)))
        Row(Modifier.fillMaxWidth().height(135.dp)) {
            @Composable fun RowScope.tab(on: Boolean, label: String, click: () -> Unit, long: (() -> Unit)? = null, body: @Composable () -> Unit) =
                Column(Modifier.weight(1f).fillMaxHeight().combinedClickable(onLongClick = long, onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                    Box(Modifier.height(58.dp).width(if (label == "Climate") 140.dp else 96.dp).clip(RoundedCornerShape(29.dp)).background(if (on) l.accent.copy(alpha = 0.22f) else Color.Transparent), contentAlignment = Alignment.Center) { body() }
                    Spacer(Modifier.height(8.dp))
                    Text(label, color = if (on) l.text else mut, fontSize = 18.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal)
                }
            @Composable fun ic(name: String, on: Boolean) = Icon(name, if (on) l.accent else mut, 38.dp)
            tab(false, "Back", ctl.back) { ic("back", false) }
            tab(ctl.here == "home", "Home", ctl.home, ctl.stock) { ic("home", ctl.here == "home") }
            // Stock stereo right before Maps (the owner, Dec 12)
            // the quick switch: A lights the one showing (Stock named Stereo, the mark without Shizuku); C's Swap tab
            listOf(dev.hearthos.truck.data.QApp.Stereo to ctl.stock, dev.hearthos.truck.data.QApp.Maps to ctl.maps, dev.hearthos.truck.data.QApp.Music to ctl.music).forEach { (a, old) ->
                val on = ctl.quick.bar && ctl.showing == a
                tab(on, if (a == dev.hearthos.truck.data.QApp.Stereo) stereoName(ctl) else a.label, quickTap(ctl, a, old)) {
                    Row(verticalAlignment = Alignment.CenterVertically) { ic(a.icon, on); if (ctl.quick.bar && a in ctl.marks) FullMark(mut, 16.dp) }
                }
            }
            if (ctl.quick.swap) Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.Center) { SwapKey(ctl, 120.dp, 120.dp, mut, radius = 29.dp, icon = 34.dp, size = 15.sp) }
            val cl = panel == "climate" || ctl.here == "climate"
            tab(cl, "Climate", { ask(if (panel == "climate") null else "climate") }) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(ctl.driver, color = l.text, fontSize = 28.sp, fontWeight = FontWeight.SemiBold)
                    Text(" | ", color = mut, fontSize = 28.sp, fontWeight = FontWeight.Light)
                    Text(ctl.passenger, color = l.text, fontSize = 28.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            tab(ctl.here == "apps", "Open apps", ctl.recents) {
                Box {
                    ic("recents", ctl.here == "apps")
                    // how many are open, when Shizuku can tell
                    tasks?.size?.takeIf { it > 0 }?.let { n ->
                        Box(Modifier.align(Alignment.TopEnd).offset(16.dp, (-10).dp).size(26.dp).clip(CircleShape).background(l.accent), contentAlignment = Alignment.Center) { Text("$n", color = Color.White, fontSize = 14.sp) }
                    }
                }
            }
        }
    }
}

// ================================================================= bar 3: Split corners (150)

/** Bar 3: two floating pieces, going places on the left (the driver's reach), the climate, volume and clock on the right. */
@Composable
fun CornersBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    val piece = Color(0xDB0E121C)
    val dim = Color(0xFFAAB3C4)
    val tx = Color(0xFFE8ECF4)
    Box(Modifier.fillMaxWidth().height(150.dp)) {
        Row(
            Modifier.align(Alignment.BottomStart).padding(start = 18.dp, bottom = 18.dp).size(if (ctl.quick.swap) 676.dp else 620.dp, 116.dp).clip(RoundedCornerShape(58.dp)).background(piece)
                .border(1.dp, Color.White.copy(alpha = 0.12f), RoundedCornerShape(58.dp)).padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            val cw = if (ctl.quick.swap) 72.dp else 84.dp
            @Composable fun cb(icon: String, label: String, on: Boolean, click: () -> Unit) =
                Column(Modifier.size(cw, 92.dp).clip(RoundedCornerShape(46.dp)).clickable(onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                    Icon(icon, if (on) l.accent else dim, 38.dp); Text(label, color = if (on) l.accent else dim, fontSize = 15.sp)
                }
            cb("back", "Back", false, ctl.back)
            val home = ctl.here == "home"
            Box(
                Modifier.size(92.dp).clip(CircleShape).background(if (home) l.accent else Color(0xFF2A3142)).combinedClickable(onLongClick = ctl.stock, onClick = ctl.home),
                contentAlignment = Alignment.Center,
            ) { Icon("home", Color.White, 38.dp) }
            cb("recents", "Apps", panel == "apps" || ctl.here == "apps") { ask(if (panel == "apps") null else "apps") }
            Box(Modifier.padding(horizontal = 6.dp).size(1.dp, 60.dp).background(Color.White.copy(alpha = 0.15f)))
            // Stock stereo right before Maps (the owner, Dec 12)
            // the quick switch: A lights the one showing (Stock named Stereo); C's Swap after them
            listOf(dev.hearthos.truck.data.QApp.Stereo to ctl.stock, dev.hearthos.truck.data.QApp.Maps to ctl.maps, dev.hearthos.truck.data.QApp.Music to ctl.music).forEach { (a, old) ->
                Box {
                    cb(a.icon, if (a == dev.hearthos.truck.data.QApp.Stereo) stereoName(ctl) else a.label, ctl.quick.bar && ctl.showing == a, quickTap(ctl, a, old))
                    if (ctl.quick.bar && a in ctl.marks) FullMark(dim, 16.dp, Modifier.align(Alignment.TopEnd).padding(top = 8.dp, end = 6.dp))
                }
            }
            if (ctl.quick.swap) SwapKey(ctl, cw, 92.dp, dim, radius = 46.dp, icon = 30.dp, size = 13.sp)
        }
        Row(
            Modifier.align(Alignment.BottomEnd).padding(end = 18.dp, bottom = 18.dp).size(if (ctl.quick.swap) 476.dp else 506.dp, 116.dp).clip(RoundedCornerShape(58.dp)).background(piece)
                .border(1.dp, Color.White.copy(alpha = 0.12f), RoundedCornerShape(58.dp)).padding(start = 10.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            val on = panel == "climate" || ctl.here == "climate"
            Row(
                Modifier.height(92.dp).clip(RoundedCornerShape(46.dp)).background(if (on) l.accent else Color(0xFF22293A)).clickable { ask(if (panel == "climate") null else "climate") }.padding(horizontal = 22.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text(ctl.driver, color = if (on) Color.White else tx, fontSize = 38.sp, fontWeight = FontWeight.Bold)
                Row(verticalAlignment = Alignment.CenterVertically) { Icon("fan", if (on) Color.White else dim, 22.dp); Text(ctl.fan, color = if (on) Color.White else dim, fontSize = 22.sp) }
                Text(ctl.passenger, color = if (on) Color.White else tx, fontSize = 38.sp, fontWeight = FontWeight.Bold)
            }
            Column(Modifier.size(84.dp, 92.dp).clip(RoundedCornerShape(46.dp)).clickable { ask(if (panel == "vol") null else "vol") }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon("vol", dim, 38.dp); Text(ctl.volume, color = dim, fontSize = 15.sp)
            }
            Column(Modifier.clickable { ask("date") }.padding(end = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(clock(t), color = tx, fontSize = 34.sp, fontWeight = FontWeight.Bold)
                Text(clock(t, "EEE"), color = dim, fontSize = 15.sp)
            }
        }
    }
}

// ================================================================= bar 4: Icon dock (170)

/** An app's icon, read from the stereo (null while loading or when it isn't there). */
@Composable
private fun appIcon(pkg: String?): ImageBitmap? {
    val ctx = LocalContext.current
    val b by produceState<ImageBitmap?>(null, pkg) {
        value = pkg?.let { p -> withContext(Dispatchers.IO) { runCatching { ctx.packageManager.getApplicationIcon(p).toBitmap(128, 128).asImageBitmap() }.getOrNull() } }
    }
    return b
}

/** Bar 4: a floating dock of icons; a dot under an app that's open; press and it grows and says its name. */
@Composable
fun DockBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    val tasks = rememberOpenTasks()
    val ctx = LocalContext.current
    val fg = if (l.light) Color(0xFF1D1D2B) else Color.White
    val glass = if (l.light) Color.White.copy(alpha = 0.28f) else Color(0x8C0A0A14)
    val mapsPkg = remember { (ctx.applicationContext as? dev.hearthos.truck.TruckApp)?.settings?.value?.value?.mapsApp }
    val musicPkg by Music.now.collectAsState()
    var pressed by remember { mutableStateOf<String?>(null) }
    Box(Modifier.fillMaxWidth().height(170.dp)) {
        Row(
            Modifier.align(Alignment.BottomCenter).padding(start = 30.dp, end = 30.dp, bottom = 18.dp).fillMaxWidth().height(136.dp).clip(RoundedCornerShape(44.dp)).background(glass)
                .border(1.dp, Color.White.copy(alpha = 0.45f), RoundedCornerShape(44.dp)).padding(horizontal = 22.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            @Composable fun plain(id: String, icon: String, name: String, long: (() -> Unit)? = null, click: () -> Unit) =
                Box(Modifier.size(72.dp, 96.dp).pointerInput(click) { detectTapGestures(onPress = { pressed = id; tryAwaitRelease(); pressed = null }, onLongPress = { long?.invoke() }, onTap = { click() }) }, contentAlignment = Alignment.Center) {
                    Icon(icon, fg, 42.dp, 2.1f, Modifier.scale(if (pressed == id) 1.22f else 1f))
                }
            @Composable fun tile(id: String, name: String, colors: List<Color>, open: Boolean, click: () -> Unit, hold: (() -> Unit)? = null, body: @Composable BoxScope.() -> Unit) =
                Box(Modifier.size(100.dp), contentAlignment = Alignment.Center) {
                    val big = pressed == id || (id == "music" && panel == "player")
                    Box(
                        Modifier.offset(y = if (big) (-14).dp else 0.dp).scale(if (big) 1.22f else 1f).size(100.dp).clip(RoundedCornerShape(26.dp)).background(Brush.linearGradient(colors))
                            .pointerInput(click, hold) { detectTapGestures(onPress = { pressed = id; tryAwaitRelease(); pressed = null }, onTap = { click() }, onLongPress = { hold?.invoke() ?: ask("hint:$name") }) },
                        contentAlignment = Alignment.Center, content = body,
                    )
                    if (open) Box(Modifier.align(Alignment.BottomCenter).offset(y = 11.dp).size(8.dp).clip(CircleShape).background(fg))
                }
            plain("back", "back", "Back", click = ctl.back)
            plain("home", "home", "Home", ctl.stock, ctl.home)
            if (!ctl.quick.bar) plain("apps", "recents", "Open apps", click = ctl.recents)
            Box(Modifier.size(2.dp, 70.dp).background(fg.copy(alpha = 0.2f)))
            // Stock stereo right before Maps (the owner, Dec 12). The quick switch's A: the three right after Home, the one
            // showing lit, Open apps after them (the board); dots still mark the open ones
            val qa = ctl.quick.bar
            fun lit(a: dev.hearthos.truck.data.QApp, own: List<Color>): List<Color> = if (!qa) own else if (ctl.showing == a) listOf(l.accent, l.accent) else listOf(Color(0xFF2C3040), Color(0xFF1C1F2A))
            @Composable fun qi(a: dev.hearthos.truck.data.QApp) = Box(contentAlignment = Alignment.Center) {
                Icon(a.icon, if (qa && ctl.showing == a) Color(0xFF0A1530) else Color.White, 54.dp, 2f)
                if (qa && a in ctl.marks) FullMark(Color.White, 18.dp, Modifier.align(Alignment.TopEnd).offset(18.dp, (-18).dp))
            }
            tile("stock", "Stock stereo", lit(dev.hearthos.truck.data.QApp.Stereo, listOf(Color(0xFF8E8E93), Color(0xFF3A3A3C))), tasks?.any { t -> FACTORY_SCREEN.any { it.substringBefore("/") == t.pkg } } == true, quickTap(ctl, dev.hearthos.truck.data.QApp.Stereo, ctl.stock)) { qi(dev.hearthos.truck.data.QApp.Stereo) }
            tile("maps", "Google Maps", lit(dev.hearthos.truck.data.QApp.Maps, listOf(Color(0xFF34C759), Color(0xFF0A84FF))), isOpen(tasks, mapsPkg), quickTap(ctl, dev.hearthos.truck.data.QApp.Maps, ctl.maps)) { qi(dev.hearthos.truck.data.QApp.Maps) }
            tile("music", "Music", lit(dev.hearthos.truck.data.QApp.Music, listOf(Color(0xFFFF9F0A), Color(0xFFFF375F))), isOpen(tasks, musicPkg?.pkg), quickTap(ctl, dev.hearthos.truck.data.QApp.Music, ctl.music), hold = { ask("player") }) { qi(dev.hearthos.truck.data.QApp.Music) }
            if (qa) plain("apps", "recents", "Open apps", click = ctl.recents)
            if (ctl.quick.swap) Box(Modifier.size(84.dp, 96.dp), contentAlignment = Alignment.Center) { SwapKey(ctl, 84.dp, 96.dp, fg, radius = 26.dp, icon = 32.dp, size = 13.sp) }
            tile("climate", "Climate", listOf(Color(0xFF64D2FF), Color(0xFF5E5CE6)), false, ctl.openClimate) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(ctl.driver, color = Color.White, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
                    Text(ctl.passenger, color = Color.White, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            Box(Modifier.size(2.dp, 70.dp).background(fg.copy(alpha = 0.2f)))
            Column(Modifier.width(64.dp).clickable { ask(if (panel == "vol") null else "vol") }, horizontalAlignment = Alignment.CenterHorizontally) {
                Icon("vol", fg, 38.dp); Text(ctl.volume, color = fg, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
            }
            Spacer(Modifier.weight(1f))
            Text(clock(t), color = fg, fontSize = 34.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.clickable { ask("date") }.padding(end = 6.dp))
        }
        // the pressed app's name over it
        pressed?.takeIf { it in listOf("stock", "maps", "music", "climate") }?.let { id ->
            val shift = if (ctl.quick.bar) -86 else 0
            val x = when (id) { "stock" -> 358; "maps" -> 472; "music" -> 586; else -> 700 + 86 } + shift
            Text(
                when (id) { "stock" -> "Stock stereo"; "maps" -> "Google Maps"; "music" -> "Music"; else -> "Climate" }, color = Color.White, fontSize = 17.sp,
                modifier = Modifier.offset(x.dp, (-30).dp).clip(RoundedCornerShape(12.dp)).background(Color(0xE01D1D2B)).padding(horizontal = 14.dp, vertical = 6.dp),
            )
        }
    }
}

// ================================================================= bar 5: Glass (170)

/** Bar 5: frosted glass, floating, with what's playing in it (tap it for the player; its button pauses). */
@Composable
fun GlassBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    val n by Music.now.collectAsState()
    val fg = if (l.light) l.text else Color.White
    Box(Modifier.fillMaxWidth().height(170.dp)) {
        Row(
            Modifier.align(Alignment.BottomCenter).padding(start = 20.dp, end = 20.dp, bottom = 20.dp).fillMaxWidth().height(132.dp).clip(RoundedCornerShape(66.dp))
                .background(if (l.light) Color.White.copy(alpha = 0.55f) else Color.White.copy(alpha = 0.14f)).border(1.dp, Color.White.copy(alpha = 0.35f), RoundedCornerShape(66.dp)).padding(horizontal = 18.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            @Composable fun gb(icon: String, on: Boolean, long: (() -> Unit)? = null, click: () -> Unit) =
                Box(Modifier.size(74.dp, 96.dp).clip(RoundedCornerShape(48.dp)).background(if (on) Color.White.copy(alpha = 0.22f) else Color.Transparent).combinedClickable(onLongClick = long, onClick = click), contentAlignment = Alignment.Center) {
                    Icon(icon, if (on) l.accent else fg, 40.dp)
                }
            gb("back", false, click = ctl.back)
            gb("home", ctl.here == "home", ctl.stock, ctl.home)
            gb("recents", ctl.here == "apps", click = ctl.recents)
            // the quick switch's A: Stereo | Maps | Music beside what's playing (the board); C's Swap after it
            if (ctl.quick.bar) Row(Modifier.height(96.dp).clip(RoundedCornerShape(48.dp)).background(Color.Black.copy(alpha = 0.18f)).padding(5.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                dev.hearthos.truck.data.QApp.entries.forEach { a ->
                    val on = ctl.showing == a
                    Column(Modifier.size(80.dp, 86.dp).clip(RoundedCornerShape(43.dp)).background(if (on) l.accent else Color.Transparent).clickable { ctl.pick(a) }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                        val c = if (on) Color(0xFF0A1530) else fg
                        Row(verticalAlignment = Alignment.CenterVertically) { Icon(a.icon, c, 30.dp); if (a in ctl.marks) FullMark(c, 14.dp) }
                        Text(a.label, color = c, fontSize = 15.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
                    }
                }
            }
            if (ctl.quick.swap) SwapKey(ctl, 74.dp, 96.dp, fg, radius = 48.dp, icon = 30.dp, size = 12.sp)
            // what's playing, in the bar (it gives up room to the switch and Swap)
            Row(
                (if (ctl.quick.bar || ctl.quick.swap) Modifier.weight(1f) else Modifier.width(270.dp)).height(96.dp).clip(RoundedCornerShape(48.dp)).background(if (panel == "player") Color.White.copy(alpha = 0.25f) else Color.Black.copy(alpha = 0.18f))
                    .clickable { ask(if (panel == "player") null else "player") }.padding(start = 12.dp, end = 12.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                dev.hearthos.truck.ui.boards.Art(n, Modifier.size(72.dp), 36.dp, 0.sp)
                Column(Modifier.weight(1f)) {
                    Text(n?.title?.ifBlank { null } ?: "Nothing playing", color = fg, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(n?.artist ?: "Tap for the player", color = fg.copy(alpha = 0.75f), fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Box(Modifier.size(48.dp).clip(CircleShape).clickable(enabled = n != null) { Music.playPause() }, contentAlignment = Alignment.Center) {
                    dev.hearthos.truck.ui.boards.MediaIcon(if (n?.playing == true) "pause" else "play", if (n != null) fg else fg.copy(alpha = 0.35f), 30.dp)
                }
            }
            // Stock stereo right before Maps (the owner, Dec 12); with A on they're in the switch
            if (!ctl.quick.bar) { gb("radio", false, click = ctl.stock); gb("map", false, click = ctl.maps) }
            val on = ctl.here == "climate"
            Row(
                Modifier.height(96.dp).clip(RoundedCornerShape(48.dp)).background(if (on) Color.White.copy(alpha = 0.28f) else Color.Black.copy(alpha = 0.18f)).clickable(onClick = ctl.openClimate).padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(ctl.driver, color = fg, fontSize = 34.sp, fontWeight = FontWeight.SemiBold)
                Row(verticalAlignment = Alignment.CenterVertically) { Icon("fan", fg.copy(alpha = 0.85f), 22.dp); Text(ctl.fan, color = fg.copy(alpha = 0.85f), fontSize = 20.sp) }
                Text(ctl.passenger, color = fg, fontSize = 34.sp, fontWeight = FontWeight.SemiBold)
            }
            Column(Modifier.size(74.dp, 96.dp).clickable { ask(if (panel == "vol") null else "vol") }, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Icon("vol", fg, 40.dp); Text(ctl.volume, color = fg.copy(alpha = 0.8f), fontSize = 15.sp)
            }
            if (!(ctl.quick.bar || ctl.quick.swap)) Spacer(Modifier.weight(1f))
            Text(clock(t), color = fg, fontSize = 30.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.clickable { ask("date") }.padding(end = 10.dp))
        }
    }
}

// ================================================================= bar 6: HVAC strip (230)

/** Bar 6: climate first, the two temperatures big at each end (▲ ▼, or swipe them), two rows between. */
@Composable
fun HvacBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit) {
    val l = LocalLook.current
    val t = nowMillis()
    val tx = Color(0xFFE8E4D0)
    val dim = Color(0xFFA39F8C)
    val line = Color(0xFF2C2F27)
    Box(Modifier.fillMaxWidth().height(230.dp).background(Color(0xFF0C0D0B))) {
        Box(Modifier.fillMaxWidth().height(3.dp).background(line))
        @Composable fun temp(left: Boolean) {
            val up = if (left) ClimateKey.DriverUp else ClimateKey.PassengerUp
            val down = if (left) ClimateKey.DriverDown else ClimateKey.PassengerDown
            Column(
                Modifier.align(if (left) Alignment.CenterStart else Alignment.CenterEnd).width(200.dp).fillMaxHeight()
                    .background(Brush.horizontalGradient(if (left) listOf(Color(0x38FF5A3C), Color.Transparent) else listOf(Color.Transparent, Color(0x38FF5A3C)))),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
            ) {
                Box(Modifier.size(120.dp, 44.dp).repeatPress { ctl.press(up) }, contentAlignment = Alignment.Center) { Icon("chu", dim, 34.dp) }
                // swipe up or down on the number too; a tap opens the climate
                Text(
                    if (left) ctl.driver else ctl.passenger, color = tx, fontSize = 66.sp, fontWeight = FontWeight.Bold,
                    modifier = Modifier.tempGesture({ ask("climate") }, { ctl.press(up) }, { ctl.press(down) }),
                )
                Text(if (left) "DRIVER" else "PASSENGER", color = dim, fontSize = 15.sp, letterSpacing = 2.sp)
                Box(Modifier.size(120.dp, 44.dp).repeatPress { ctl.press(down) }, contentAlignment = Alignment.Center) { Icon("chd", dim, 34.dp) }
            }
        }
        temp(true)
        temp(false)
        Column(Modifier.align(Alignment.Center).width(800.dp).fillMaxHeight().border(1.dp, line)) {
            Row(Modifier.fillMaxWidth().height(112.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                @Composable fun hn(icon: String, label: String, on: Boolean, long: (() -> Unit)? = null, click: () -> Unit) =
                    Column(Modifier.size(86.dp, 92.dp).clip(RoundedCornerShape(14.dp)).background(if (on) l.accent.copy(alpha = 0.12f) else Color.Transparent).combinedClickable(onLongClick = long, onClick = click), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                        Icon(icon, if (on) l.accent else dim, 38.dp); Spacer(Modifier.height(4.dp)); Text(label, color = if (on) l.accent else dim, fontSize = 15.sp)
                    }
                hn("home", "Home", ctl.here == "home", ctl.stock, ctl.home)
                hn("back", "Back", false, click = ctl.back)
                hn("recents", "Apps", ctl.here == "apps", click = ctl.recents)
                Box(Modifier.padding(horizontal = 4.dp).size(1.dp, 56.dp).background(line))
                // Stock stereo right before Maps (the owner, Dec 12)
                if (!ctl.quick.bar && !ctl.quick.swap) {
                    hn("radio", "Stock", false, click = ctl.stock)
                    hn("map", "Maps", false, click = ctl.maps)
                    hn("music", "Music", false, click = ctl.music)
                }
                // the quick switch: A lights the one showing (Stock named Stereo); C's Swap after them
                else listOf(dev.hearthos.truck.data.QApp.Stereo to ctl.stock, dev.hearthos.truck.data.QApp.Maps to ctl.maps, dev.hearthos.truck.data.QApp.Music to ctl.music).forEach { (a, old) ->
                    Box {
                        hn(a.icon, if (a == dev.hearthos.truck.data.QApp.Stereo) stereoName(ctl) else a.label, ctl.quick.bar && ctl.showing == a, click = quickTap(ctl, a, old))
                        if (ctl.quick.bar && a in ctl.marks) FullMark(dim, 16.dp, Modifier.align(Alignment.TopEnd).padding(top = 6.dp, end = 6.dp))
                    }
                }
                if (ctl.quick.swap) SwapKey(ctl, 86.dp, 92.dp, dim, radius = 14.dp, icon = 30.dp, size = 13.sp)
                Spacer(Modifier.weight(1f))
                Column(Modifier.clickable { ask("date") }, horizontalAlignment = Alignment.End) {
                    Text(clock(t), color = tx, fontSize = 38.sp, fontWeight = FontWeight.Bold)
                    Text(clock(t, "a"), color = dim, fontSize = 14.sp)
                }
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(Color(0xFF22251E)))
            Row(Modifier.fillMaxWidth().height(115.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(Modifier.height(84.dp).clip(RoundedCornerShape(14.dp)).background(Color(0xFF1A1C17)).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(40.dp, 84.dp).repeatPress { ctl.press(ClimateKey.FanDown) }, contentAlignment = Alignment.Center) { Icon("minus", dim, 30.dp) }
                    Icon("fan", tx, 30.dp); Text(ctl.fan, color = tx, fontSize = 32.sp, fontWeight = FontWeight.Bold)
                    Box(Modifier.size(40.dp, 84.dp).repeatPress { ctl.press(ClimateKey.FanUp) }, contentAlignment = Alignment.Center) { Icon("plus", dim, 30.dp) }
                }
                @Composable fun hc(icon: String, label: String, lit: Boolean, filled: Boolean, click: () -> Unit) =
                    Column(
                        Modifier.size(84.dp).clip(RoundedCornerShape(14.dp)).background(if (filled) l.accent else Color.Transparent).border(1.dp, if (lit || filled) l.accent else line, RoundedCornerShape(14.dp)).clickable(onClick = click),
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                    ) {
                        val c = if (filled) Color(0xFF111111) else if (lit) l.accent else dim
                        Icon(icon, c, 34.dp); Text(label, color = c, fontSize = 14.sp)
                    }
                hc(ctl.airMode?.icon ?: "facefeet", "Mode", true, panel == "mode") { ask(if (panel == "mode") null else "mode") }
                hc("snow", "A/C", ctl.lit(ClimateKey.Ac), false) { ctl.press(ClimateKey.Ac) }
                hc("recirc", "Recirc", ctl.lit(ClimateKey.Recirculate), false) { ctl.press(ClimateKey.Recirculate) }
                hc("rdefrost", "Rear", ctl.lit(ClimateKey.RearDefrost), false) { ctl.press(ClimateKey.RearDefrost) }
                hc("defrost", "Front", ctl.lit(ClimateKey.FrontDefrost), false) { ctl.defrost() }
                Spacer(Modifier.weight(1f))
                Column(Modifier.clickable { ask(if (panel == "vol") null else "vol") }.padding(end = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Icon("vol", dim, 30.dp); Text(ctl.volume, color = tx, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

// ================================================================= the panels over the page

/**
 * A bar's panel, just above it: the climate (Tab bar, Split corners, Hard keys' values), Open apps (Split corners),
 * the player (Icon dock's held Music, Glass's player), where the air goes (HVAC strip's Mode), the volume, the date,
 * or what a key does. Tapping outside closes it.
 */
@Composable
fun NewBarPanel(style: BarStyle, ctl: BarCtl, panel: String, close: () -> Unit) {
    val l = LocalLook.current
    Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { close() } }) {
        val m = Modifier.align(Alignment.BottomCenter).padding(bottom = (style.height + 16).dp)
        when {
            panel == "climate" -> ClimatePanel(ctl, style, m.padding(horizontal = if (style == BarStyle.Tabs) 0.dp else 24.dp).fillMaxWidth())
            panel == "apps" -> OpenAppsPanel(ctl, m.padding(horizontal = 24.dp).fillMaxWidth(), close)
            // Glass's player opens from the bar on the left (its board); Icon dock's over Music
            panel == "player" -> PlayerPanel(style, if (style == BarStyle.Glass) Modifier.align(Alignment.BottomStart).padding(start = 20.dp, bottom = (style.height + 16).dp) else m.padding(horizontal = 20.dp))
            panel == "mode" -> ModePanel(ctl, m.width(800.dp), close)
            panel == "vol" -> VolPanel(ctl, m)
            panel == "date" -> { LaunchedEffect(panel) { delay(3000); close() }; Hint(clock(System.currentTimeMillis(), "EEEE, MMMM d · h:mm a"), m) }
            panel.startsWith("hint:") -> { LaunchedEffect(panel) { delay(3000); close() }; Hint(panel.removePrefix("hint:"), m) }
        }
    }
}

/** Swallows taps so a tap on the panel doesn't close it. */
private fun Modifier.keep(): Modifier = this.pointerInput(Unit) { detectTapGestures { } }

@Composable
private fun Hint(words: String, m: Modifier) {
    Text(words, color = Color.White, fontSize = 24.sp, modifier = m.keep().clip(RoundedCornerShape(14.dp)).background(Color(0xF00B0C0D)).border(1.dp, Color(0xFF45484E), RoundedCornerShape(14.dp)).padding(horizontal = 26.dp, vertical = 20.dp))
}

/** The volume: − the level as segments + (and the Hard keys' "VOL 22" look); tap the number to mute. */
@Composable
private fun VolPanel(ctl: BarCtl, m: Modifier) {
    val l = LocalLook.current
    val v = ctl.vol
    Row(
        m.keep().width(460.dp).height(96.dp).clip(RoundedCornerShape(14.dp)).background(Color(0xFF0B0C0D)).border(1.dp, Color(0xFF45484E), RoundedCornerShape(14.dp)).padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Box(Modifier.size(48.dp).repeatPress { ctl.volStep(-1) }, contentAlignment = Alignment.Center) { Icon("minus", l.accent, 30.dp) }
        Icon("vol", l.accent, 36.dp)
        Text("VOL ${ctl.volume}", color = l.accent, fontSize = 26.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.clickable(onClick = ctl.mute))
        val lit = if (v == null || v.max <= 0) 0 else ((v.level.toFloat() / v.max) * 10).roundToInt()
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { repeat(10) { i -> Box(Modifier.size(10.dp, 30.dp).clip(RoundedCornerShape(2.dp)).background(if (i < lit) l.accent else Color(0xFF3A3D42))) } }
        Box(Modifier.size(48.dp).repeatPress { ctl.volStep(1) }, contentAlignment = Alignment.Center) { Icon("plus", l.accent, 30.dp) }
    }
}

/** The whole climate, sliding up from the bar: both temperatures with − / +, the fan, then every button the truck has. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun ClimatePanel(ctl: BarCtl, style: BarStyle, m: Modifier) {
    val l = LocalLook.current
    val paper = style == BarStyle.Tabs
    val bg = if (paper) l.bg else Color(0xF00E121C)
    val tx = if (paper) l.text else Color(0xFFE8ECF4)
    val mut = if (paper) l.muted else Color(0xFFAAB3C4)
    val shape = if (paper) RoundedCornerShape(topStart = 30.dp, topEnd = 30.dp) else RoundedCornerShape(30.dp)
    Column(m.keep().clip(shape).background(bg).border(1.dp, tx.copy(alpha = 0.12f), shape).padding(horizontal = 40.dp, vertical = 26.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            @Composable fun rd(icon: String, click: () -> Unit) = Box(Modifier.size(64.dp).clip(CircleShape).border(2.dp, tx, CircleShape).repeatPress(onPress = click), contentAlignment = Alignment.Center) { Icon(icon, tx, 30.dp) }
            Column {
                Text("DRIVER", color = mut, fontSize = 17.sp, letterSpacing = 2.sp)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    rd("minus") { ctl.press(ClimateKey.DriverDown) }; Text(ctl.driver, color = tx, fontSize = 80.sp, fontWeight = FontWeight.Light); rd("plus") { ctl.press(ClimateKey.DriverUp) }
                }
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text("FAN", color = mut, fontSize = 17.sp, letterSpacing = 2.sp)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Box(Modifier.size(56.dp).repeatPress { ctl.press(ClimateKey.FanDown) }, contentAlignment = Alignment.Center) { Icon("minus", tx, 30.dp) }
                    Text(ctl.fan, color = tx, fontSize = 56.sp, fontWeight = FontWeight.Light)
                    Box(Modifier.size(56.dp).repeatPress { ctl.press(ClimateKey.FanUp) }, contentAlignment = Alignment.Center) { Icon("plus", tx, 30.dp) }
                }
            }
            Column(horizontalAlignment = Alignment.End) {
                Text("PASSENGER", color = mut, fontSize = 17.sp, letterSpacing = 2.sp)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    rd("minus") { ctl.press(ClimateKey.PassengerDown) }; Text(ctl.passenger, color = tx, fontSize = 80.sp, fontWeight = FontWeight.Light); rd("plus") { ctl.press(ClimateKey.PassengerUp) }
                }
            }
        }
        Spacer(Modifier.height(30.dp))
        // every button this truck has (the owner, Dec 11: no AUTO, MAX A/C, seats or ECO), lit from the truck
        val chips: List<Triple<String, String, Pair<Boolean, () -> Unit>>> = AirMode.entries.map { a -> Triple(a.icon, if (a == AirMode.Windshield) "Defrost" else a.words, (ctl.airMode == a) to { ctl.air(a) }) } + listOf(
            Triple("rdefrost", "Rear defrost", ctl.lit(ClimateKey.RearDefrost) to { ctl.press(ClimateKey.RearDefrost) }),
            Triple("snow", "A/C", ctl.lit(ClimateKey.Ac) to { ctl.press(ClimateKey.Ac) }),
            Triple("recirc", "Recirculate", ctl.lit(ClimateKey.Recirculate) to { ctl.press(ClimateKey.Recirculate) }),
            Triple("sync", "Sync", ctl.sync to ctl.toggleSync),
        )
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            chips.forEach { (icon, name, st) ->
                val (on, act) = st
                Row(
                    Modifier.height(66.dp).clip(RoundedCornerShape(33.dp)).background(if (on) l.accent else Color.Transparent).border(2.dp, if (on) l.accent else tx, RoundedCornerShape(33.dp)).clickable(onClick = act).padding(horizontal = 20.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val c = if (on) Color.White else tx
                    Icon(icon, c, 30.dp); Text(name, color = c, fontSize = 19.sp)
                }
            }
        }
        if (ctl.climateWhyNot != null) { Spacer(Modifier.height(14.dp)); Text(ctl.climateWhyNot, color = l.warn, fontSize = 19.sp) }
        else if (ctl.climate == null) { Spacer(Modifier.height(14.dp)); Text("Waiting for the truck's climate: the buttons work, the numbers show once it's read.", color = mut, fontSize = 19.sp) }
    }
}

/** Open apps · N (Split corners): tap one to switch to it, Close all; says why with a button when Shizuku can't tell. */
@Composable
private fun OpenAppsPanel(ctl: BarCtl, m: Modifier, close: () -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val tasks by OpenApps.tasks.collectAsState()
    var said by remember { mutableStateOf<String?>(null) }
    val tx = Color(0xFFE8ECF4)
    Column(m.keep().height(380.dp).clip(RoundedCornerShape(30.dp)).background(Color(0xF00E121C)).border(1.dp, Color.White.copy(alpha = 0.12f), RoundedCornerShape(30.dp)).padding(horizontal = 26.dp, vertical = 22.dp)) {
        val list = tasks
        Row(Modifier.fillMaxWidth()) {
            Text("Open apps" + (list?.let { " · ${it.size}" } ?: ""), color = tx, fontSize = 22.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
            if (!list.isNullOrEmpty()) Text("Close all", color = l.accent, fontSize = 22.sp, modifier = Modifier.clickable {
                scope.launch {
                    val failed = withContext(Dispatchers.IO) { list.mapNotNull { t -> dev.hearthos.truck.data.StereoKeys.close(t.pkg)?.let { t.pkg } } }
                    said = if (failed.isEmpty()) null else "Couldn't close ${failed.size} of them."
                    withContext(Dispatchers.IO) { OpenApps.check(ctx.packageName) }
                }
            })
        }
        Spacer(Modifier.height(18.dp))
        when {
            list == null -> Column {
                Text("Hearth Truck can see the open apps only while Shizuku is running.", color = tx, fontSize = 22.sp)
                Spacer(Modifier.height(14.dp))
                Text("Open apps page ›", color = l.accent, fontSize = 22.sp, modifier = Modifier.clip(RoundedCornerShape(18.dp)).border(1.dp, l.accent, RoundedCornerShape(18.dp)).clickable { close(); ctl.recents() }.padding(horizontal = 18.dp, vertical = 10.dp))
            }
            list.isEmpty() -> Text("No other apps are open.", color = tx, fontSize = 22.sp)
            else -> Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                list.take(4).forEach { t ->
                    val label = remember(t.pkg) { runCatching { ctx.packageManager.getApplicationLabel(ctx.packageManager.getApplicationInfo(t.pkg, 0)).toString() }.getOrDefault(t.pkg) }
                    val icon = appIcon(t.pkg)
                    Column(Modifier.width(250.dp).clickable {
                        scope.launch { val e = withContext(Dispatchers.IO) { dev.hearthos.truck.data.StereoKeys.bringBack(ctx, t.pkg) }; if (e == null) close() else said = "Couldn't switch to $label: $e" }
                    }) {
                        Box(Modifier.size(250.dp).clip(RoundedCornerShape(20.dp)).background(Color(0xFF1D2A40)), contentAlignment = Alignment.Center) {
                            icon?.let { Image(it, label, Modifier.size(110.dp), contentScale = ContentScale.Fit) } ?: Icon("apps", Color(0xFF8A93A6), 90.dp)
                        }
                        Spacer(Modifier.height(8.dp))
                        Text(label, color = tx, fontSize = 19.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
        said?.let { Text(it, color = l.warn, fontSize = 19.sp) }
    }
}

/** The player (Glass's from the bar, Icon dock's held Music): art, the song, the players to switch between, progress, controls. */
@Composable
private fun PlayerPanel(style: BarStyle, m: Modifier) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val (n, pos) = dev.hearthos.truck.ui.boards.nowPlaying()
    val why = dev.hearthos.truck.ui.boards.musicWhyNot()
    val players by Music.players.collectAsState()
    val glass = style == BarStyle.Glass
    val shape = RoundedCornerShape(if (glass) 40.dp else 36.dp)
    Column(
        m.keep().width(if (glass) 640.dp else 520.dp).clip(shape).background(if (glass) Color(0xEB2A3550) else Color(0xE61D1D2B)).border(1.dp, Color.White.copy(alpha = if (glass) 0.35f else 0f), shape).padding(if (glass) 28.dp else 24.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            dev.hearthos.truck.ui.boards.Art(n, Modifier.size(if (glass) 180.dp else 160.dp), if (glass) 30.dp else 24.dp, 0.sp)
            Column(Modifier.weight(1f)) {
                Text(n?.title?.ifBlank { null } ?: if (why != null) "Allow Music" else "Nothing playing", color = Color.White, fontSize = if (glass) 32.sp else 25.sp, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(why ?: n?.artist ?: "Start a song in any player", color = Color.White.copy(alpha = 0.75f), fontSize = if (why != null) 17.sp else 21.sp, maxLines = 3)
                if (why != null) {
                    Spacer(Modifier.height(10.dp))
                    Text("Allow it", color = l.accent, fontSize = 20.sp, modifier = Modifier.clip(RoundedCornerShape(18.dp)).border(1.dp, l.accent, RoundedCornerShape(18.dp)).clickable { dev.hearthos.truck.ui.boards.openNotificationAccess(ctx) }.padding(horizontal = 16.dp, vertical = 8.dp))
                } else if (glass) {
                    // the players with a session now: tap one to show and control it
                    Spacer(Modifier.height(20.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        (players.ifEmpty { Music.choices(ctx).take(3) }).take(3).forEach { (pkg, name) ->
                            val on = n?.pkg == pkg
                            Text(name, color = Color.White, fontSize = 18.sp, maxLines = 1, modifier = Modifier.clip(RoundedCornerShape(20.dp)).background(Color.White.copy(alpha = if (on) 0.28f else 0.1f))
                                .clickable { if (players.any { it.first == pkg }) Music.pick(pkg) else Music.open(ctx, pkg) }.padding(horizontal = 16.dp, vertical = 8.dp))
                        }
                    }
                }
            }
        }
        if (why == null) {
            val share = if (n != null && n.durationMs > 0) (pos.toFloat() / n.durationMs).coerceIn(0f, 1f) else 0f
            Spacer(Modifier.height(if (glass) 28.dp else 16.dp))
            Box(Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)).background(Color.White.copy(alpha = 0.2f))) {
                Box(Modifier.fillMaxWidth(share).fillMaxHeight().background(Color.White))
            }
            if (glass) Row(Modifier.fillMaxWidth().padding(top = 8.dp)) {
                Text(if (n != null) mmss(pos) else "--:--", color = Color.White.copy(alpha = 0.75f), fontSize = 17.sp, modifier = Modifier.weight(1f))
                Text(if (n != null && n.durationMs > 0) mmss(n.durationMs) else "--:--", color = Color.White.copy(alpha = 0.75f), fontSize = 17.sp)
            }
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(60.dp, Alignment.CenterHorizontally)) {
                Box(Modifier.size(56.dp).clickable(enabled = n != null) { Music.previous() }, contentAlignment = Alignment.Center) { dev.hearthos.truck.ui.boards.MediaIcon("prev", Color.White, 40.dp) }
                Box(Modifier.size(56.dp).clickable(enabled = n != null) { Music.playPause() }, contentAlignment = Alignment.Center) { dev.hearthos.truck.ui.boards.MediaIcon(if (n?.playing == true) "pause" else "play", Color.White, 40.dp) }
                Box(Modifier.size(56.dp).clickable(enabled = n != null) { Music.next() }, contentAlignment = Alignment.Center) { dev.hearthos.truck.ui.boards.MediaIcon("next", Color.White, 40.dp) }
            }
        }
    }
}

/** Where the air goes (HVAC strip's Mode): the five, the one the truck shows lit; a tap sets it. */
@Composable
private fun ModePanel(ctl: BarCtl, m: Modifier, close: () -> Unit) {
    val l = LocalLook.current
    Row(
        m.keep().height(170.dp).clip(RoundedCornerShape(16.dp)).background(Color(0xFF12150F)).border(1.dp, l.accent, RoundedCornerShape(16.dp)),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceAround,
    ) {
        AirMode.entries.forEach { a ->
            val on = ctl.airMode == a
            Column(Modifier.clip(RoundedCornerShape(12.dp)).clickable { ctl.air(a); close() }.padding(horizontal = 12.dp, vertical = 10.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Icon(a.icon, if (on) l.accent else Color(0xFFE8E4D0), 44.dp)
                Spacer(Modifier.height(8.dp))
                Text(a.words, color = if (on) l.accent else Color(0xFFE8E4D0), fontSize = 17.sp)
            }
        }
    }
}
