package dev.hearthos.truck.ui.bar

import androidx.compose.foundation.ExperimentalFoundationApi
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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Look
import dev.hearthos.truck.ui.boards.clock
import dev.hearthos.truck.ui.boards.nowMillis
import dev.hearthos.truck.ui.card
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.mix
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape

/** The bar's places, left to right after the flame (docs/mockups/hearth-match): `here` lights the one you're on. */
enum class HearthPlace(val id: String, val icon: String, val label: String) {
    Home("home", "h-home", "Home"), Back("back", "h-back2", "Back"), Apps("apps", "h-apps", "Apps"), Search("search", "h-search", "Search"), Quick("quick", "h-settings", "Quick")
}

private const val PLACE_W = 142
private const val PLACE_X = 214

/** What's lit when something is on: Glass's warm fade, else the look's light. */
fun Look.onBrush(): Brush = if (id.startsWith("hearthglass")) Brush.linearGradient(listOf(fx?.glow ?: accent, mix(accent, Color(0xFFFF7A45), 0.5f))) else Brush.linearGradient(listOf(accent, accent))

/**
 * Hearth's own bar on the truck (the owner, Dec 24: "make Hearth truck more inline with Hearth its self"): the flame,
 * Home, Back, Apps, Search, Quick and the clock, with the truck's climate under it. In Arcade it's black with a lit line
 * that steps up around the place you're on, and the flame's corner is slanted; in the other looks it's a floating panel.
 * The flame opens Apps (hold it: Recents); holding Home opens the stock Chevy screen; a temperature opens Climate.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun HearthBar(ctl: BarCtl) {
    val l = LocalLook.current
    val act = HearthPlace.entries.indexOfFirst { it.id == ctl.here }
    if (l.cut) Box(Modifier.fillMaxWidth().height(268.dp).drawBehind { arcadeEdge(act, l.accent) }) {
        Row(Modifier.offset(y = 26.dp).fillMaxWidth().height(112.dp).padding(end = 26.dp), verticalAlignment = Alignment.CenterVertically) {
            // the flame's slanted corner (the shape is drawn with the edge), then the places
            Box(
                Modifier.width(PLACE_X.dp).fillMaxHeight().combinedClickable(onLongClick = ctl.recents, onClick = ctl.apps).semantics { contentDescription = "Hearth: your apps" },
                contentAlignment = Alignment.Center,
            ) { Icon("h-flame", l.ink, 58.dp, modifier = Modifier.offset(x = (-12).dp)) }
            Places(ctl, act)
        }
        Climate(ctl, Modifier.align(Alignment.BottomCenter).padding(horizontal = 20.dp).padding(bottom = 20.dp))
    } else Box(Modifier.fillMaxWidth().height(286.dp).padding(horizontal = 18.dp).padding(top = 16.dp, bottom = 18.dp)) {
        val shape = l.shape(34.dp)
        Column(
            Modifier.fillMaxSize().clip(shape).background(barBrush(l)).rim(l, shape).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(Modifier.fillMaxWidth().height(104.dp).padding(start = 6.dp, end = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier.size(98.dp).clip(CircleShape).background(l.onBrush()).border(1.dp, Color.White.copy(alpha = 0.6f), CircleShape)
                        .combinedClickable(onLongClick = ctl.recents, onClick = ctl.apps).semantics { contentDescription = "Hearth: your apps" },
                    contentAlignment = Alignment.Center,
                ) { Icon("h-flame", l.ink, 54.dp) }
                Spacer(Modifier.width(52.dp))
                Places(ctl, act)
            }
            Climate(ctl, Modifier)
        }
    }
}

/** Arcade's bar: black, its top edge a lit line that steps up around place `act`, and the flame's slanted corner. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.arcadeEdge(act: Int, light: Color) {
    val k = size.width / 1200f
    fun line() = Path().apply {
        moveTo(0f, 24f * k)
        if (act >= 0) {
            val s = (PLACE_X + PLACE_W * act + 6) * k
            lineTo(s, 24f * k); lineTo(s + 22f * k, 4f * k); lineTo(s + (22 + PLACE_W - 56) * k, 4f * k); lineTo(s + (44 + PLACE_W - 56) * k, 24f * k)
        }
        lineTo(size.width, 24f * k)
    }
    drawPath(line().apply { lineTo(size.width, size.height); lineTo(0f, size.height); close() }, Color(0xFF0A0812))
    drawPath(Path().apply { moveTo(0f, 26f * k); lineTo(190f * k, 26f * k); lineTo(152f * k, 138f * k); lineTo(0f, 138f * k); close() }, light)
    // the line's glow, then the line
    drawPath(line(), light.copy(alpha = 0.16f), style = Stroke(18f * k)); drawPath(line(), light.copy(alpha = 0.22f), style = Stroke(10f * k)); drawPath(line(), light, style = Stroke(4f * k))
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun androidx.compose.foundation.layout.RowScope.Places(ctl: BarCtl, act: Int) {
    val l = LocalLook.current
    HearthPlace.entries.forEachIndexed { k, p ->
        val c = if (k == act) l.text else l.soft
        val go = when (p) { HearthPlace.Home -> ctl.home; HearthPlace.Back -> ctl.back; HearthPlace.Apps -> ctl.apps; HearthPlace.Search -> ctl.search; HearthPlace.Quick -> ctl.openQuick }
        val hold: (() -> Unit)? = when (p) { HearthPlace.Home -> ctl.stock; HearthPlace.Apps -> ctl.recents; else -> null }
        Column(
            Modifier.width(PLACE_W.dp).fillMaxHeight().combinedClickable(onLongClick = hold, onClick = go),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
        ) {
            Icon(p.icon, c, 42.dp)
            Spacer(Modifier.height(6.dp))
            Text(p.label, color = c, fontSize = 22.sp, fontWeight = if (k == act) FontWeight.Bold else FontWeight.SemiBold, maxLines = 1)
        }
    }
    Spacer(Modifier.weight(1f))
    if (ctl.quick.swap) { SwapKey(ctl, 96.dp, 100.dp, l.accent, radius = 14.dp, icon = 32.dp, size = 15.sp); Spacer(Modifier.width(16.dp)) }
    Text(clock(nowMillis()), color = l.text, fontSize = 44.sp, fontWeight = FontWeight.Bold, maxLines = 1)
}

/** The truck's climate, in the bar: lit = on in the truck right now, "--" until the stereo sends it. */
@Composable
private fun Climate(ctl: BarCtl, modifier: Modifier) {
    Row(modifier.fillMaxWidth().height(96.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Temp(ctl, ctl.driver, "Driver", ClimateKey.DriverDown, ClimateKey.DriverUp)
        Key("h-defrost", "Defrost", ctl.lit(ClimateKey.FrontDefrost)) { ctl.defrost() }
        Key("h-air", "Air", false) { ctl.nextAir() }
        Tray(204.dp) {
            Sign("−", "Fan down") { ctl.press(ClimateKey.FanDown) }
            Column(Modifier.weight(1f).clickable(onClick = ctl.openClimate), horizontalAlignment = Alignment.CenterHorizontally) {
                Icon("h-fan", LocalLook.current.text, 36.dp)
                Text("Fan ${ctl.fan}", color = LocalLook.current.text, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            }
            Sign("+", "Fan up") { ctl.press(ClimateKey.FanUp) }
        }
        Key("h-snow", "A/C", ctl.lit(ClimateKey.Ac)) { ctl.press(ClimateKey.Ac) }
        Temp(ctl, ctl.passenger, "Passenger", ClimateKey.PassengerDown, ClimateKey.PassengerUp)
    }
}

@Composable
private fun Tray(w: Dp, content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(l.radius.dp)
    Row(Modifier.width(w).height(96.dp).clip(shape).background(l.card).border(1.dp, if (l.cut) l.line else l.fx?.edge ?: l.line, shape), verticalAlignment = Alignment.CenterVertically, content = content)
}

/** − or +: a press steps it, holding it repeats (every 400 ms, like the stereo's own climate page). */
@Composable
private fun Sign(sign: String, says: String, press: () -> Unit) =
    Box(Modifier.width(62.dp).fillMaxHeight().repeatPress(onPress = press).semantics { contentDescription = says }, contentAlignment = Alignment.Center) {
        Text(sign, color = LocalLook.current.lit2, fontSize = 44.sp, fontWeight = FontWeight.Bold)
    }

@Composable
private fun Temp(ctl: BarCtl, value: String, name: String, down: ClimateKey, up: ClimateKey) = Tray(248.dp) {
    val l = LocalLook.current
    Sign("−", "$name cooler") { ctl.press(down) }
    Column(Modifier.weight(1f).fillMaxHeight().clickable(onClick = ctl.openClimate), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Text(value, color = l.text, fontSize = 42.sp, lineHeight = 44.sp, fontWeight = FontWeight.Bold, maxLines = 1)
        Text(name, color = l.soft, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
    Sign("+", "$name warmer") { ctl.press(up) }
}

@Composable
private fun Key(icon: String, name: String, on: Boolean, press: () -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(l.radius.dp)
    val c = if (on) l.ink else l.text
    Column(
        Modifier.width(118.dp).height(96.dp).clip(shape).background(if (on) l.onBrush() else Brush.linearGradient(listOf(l.card, l.card)))
            .border(1.dp, if (on) l.accent else if (l.cut) l.line else l.fx?.edge ?: l.line, shape).clickable(onClick = press),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Icon(icon, c, 38.dp)
        Spacer(Modifier.height(3.dp))
        Text(name, color = c, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
}
