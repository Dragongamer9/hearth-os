package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Look
import dev.hearthos.truck.ui.boards.BigSwitch
import dev.hearthos.truck.ui.mix

/** The three ways, as Settings › Look names them (the boards' own words). */
data class QuickChoice(val letter: String, val name: String, val about: String)

val QUICK_CHOICES = listOf(
    QuickChoice("A", "A switch on our bar", "Stereo | Maps | Music on every bar, the one showing lit. On the main screen a tap changes the top card; over another app it brings that one up full screen."),
    QuickChoice("B", "Big pages with peeks", "The next and last one peek in at the card's edges, the dots become three named tabs; swipe in from an edge (the map's middle still pans). Expand makes full pages; over a full-screen app, pull tabs on the edges."),
    QuickChoice("C", "One Swap key", "Tap Swap to flip back to the last one (like a channel flip); hold it for three big wedges, slide onto one and let go."),
)

/** Whether A, B or C is on, and the one change that flips it: the one place that writes them (Look and Other apps and our bar both use it). */
fun quickOn(s: TruckSettings, letter: String): Boolean = when (letter) { "A" -> s.quickBar; "B" -> s.quickPages; else -> s.quickSwap }
fun quickChange(letter: String, v: Boolean): TruckSettings.() -> TruckSettings = {
    when (letter) {
        "A" -> copy(quickBar = v)
        "B" -> copy(quickPages = v)
        else -> copy(quickSwap = v)
    }
}

/** What Settings says about them in one line ("A on · B off · C off"). */
fun quickWords(s: TruckSettings): String = "A " + (if (s.quickBar) "on" else "off") + " · B " + (if (s.quickPages) "on" else "off") + " · C " + (if (s.quickSwap) "on" else "off")

/**
 * Settings › Look › Switch between Stereo, Maps and Music (docs/mockups/hearth-truck-quick-switch; the owner, Dec 12:
 * "A, B, and C i like make a switch for them in setting"): three switches, each with a small picture, on together if he
 * likes. Each is saved the moment it's flipped and never changes by itself. Without Shizuku it says what changes, with
 * the button to start it.
 */
@Composable
fun QuickSwitchSection(s: TruckSettings, set: (TruckSettings.() -> TruckSettings) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val dim = l.muted
    val edge = l.fx?.edge ?: l.line
    Column(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Switch between Stereo, Maps and Music", color = l.text, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
            Text("  three ways · on together if you like", color = dim, fontSize = 19.sp)
        }
        Spacer(Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            QUICK_CHOICES.forEach { c ->
                val on = when (c.letter) { "A" -> s.quickBar; "B" -> s.quickPages; else -> s.quickSwap }
                Column(
                    Modifier.width(368.dp).clip(RoundedCornerShape(14.dp)).background(if (on) l.accent.copy(alpha = 0.1f) else Color.Transparent).border(2.dp, if (on) l.accent else edge, RoundedCornerShape(14.dp)).padding(10.dp),
                ) {
                    Box(Modifier.size(348.dp, 150.dp).clip(RoundedCornerShape(9.dp)).background(Color(0xFF111A33))) { QuickPreview(c.letter, l) }
                    Spacer(Modifier.height(10.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(34.dp).clip(CircleShape).background(if (on) l.accent else mix(l.bg, l.text, 0.1f)), contentAlignment = Alignment.Center) {
                            Text(c.letter, color = if (on) Color(0xFF0A1530) else l.text, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                        }
                        Spacer(Modifier.width(10.dp))
                        Text(c.name, color = l.text, fontSize = 19.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f), maxLines = 1)
                        BigSwitch(on) { v ->
                            when (c.letter) {
                                "A" -> set { copy(quickBar = v) }
                                "B" -> set { copy(quickPages = v) }
                                else -> set { copy(quickSwap = v) }
                            }
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(c.about, color = dim, fontSize = 15.sp, lineHeight = 20.sp)
                }
            }
        }
        // without Shizuku: what changes, in plain words, and the button to start it
        val shz by dev.hearthos.truck.bridge.ShizukuWatch.state.collectAsState()
        if (!dev.hearthos.truck.ui.bar.QuickGo.shizuku() && (s.quickBar || s.quickPages || s.quickSwap)) {
            Spacer(Modifier.height(12.dp))
            Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).border(1.dp, l.warn.copy(alpha = 0.6f), RoundedCornerShape(14.dp)).padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Shizuku isn't running, so Stock stereo and Maps can't sit inside the card: picking either opens it full screen, and our bar stays on top (they show a small ↗). Music still plays in the card.",
                    color = l.text, fontSize = 17.sp, modifier = Modifier.weight(1f),
                )
                Spacer(Modifier.width(14.dp))
                when {
                    shz.contains("isn't allowed") -> ChipButton("Allow Shizuku", prime = true) { dev.hearthos.truck.bridge.Bridge.askShizuku(); dev.hearthos.truck.bridge.ShizukuWatch.check("Allow tapped") }
                    shz.contains("isn't installed") -> ChipButton("Get Shizuku", prime = true) { dev.hearthos.truck.ui.boards.openShizuku(ctx) }
                    else -> ChipButton("Start Shizuku", prime = true) { dev.hearthos.truck.ui.boards.openShizuku(ctx) }
                }
            }
        }
    }
}

/** Each way's small picture: A the bar with its raised switch, B a card with peeks and tabs, C a Swap key and wedges. */
@Composable
private fun QuickPreview(letter: String, l: Look) {
    Canvas(Modifier.fillMaxSize()) {
        val w = size.width; val h = size.height
        val bar = mix(l.bg, l.accent, 0.2f)
        val soft = l.soft.copy(alpha = 0.5f)
        fun rr(x: Float, y: Float, ww: Float, hh: Float, c: Color, r: Float = 8f, stroke: Boolean = false) =
            if (stroke) drawRoundRect(c, Offset(x, y), Size(ww, hh), CornerRadius(r), style = Stroke(2f)) else drawRoundRect(c, Offset(x, y), Size(ww, hh), CornerRadius(r))
        // the screen's card and its bar
        when (letter) {
            "A" -> {
                rr(w * 0.06f, h * 0.08f, w * 0.88f, h * 0.42f, Color(0xFF1D2533), 10f)
                rr(w * 0.04f, h * 0.74f, w * 0.92f, h * 0.2f, bar, 12f)
                for (i in 0 until 7) rr(w * (0.08f + i * 0.12f), h * 0.79f, w * 0.06f, h * 0.1f, soft, 4f)
                rr(w * 0.24f, h * 0.56f, w * 0.52f, h * 0.17f, bar, 14f)
                for (i in 0 until 3) rr(w * (0.26f + i * 0.165f), h * 0.58f, w * 0.15f, h * 0.13f, if (i == 1) l.accent else soft.copy(alpha = 0.25f), 12f)
            }
            "B" -> {
                rr(w * 0.06f, h * 0.08f, w * 0.88f, h * 0.6f, Color(0xFF1D2533), 10f)
                rr(w * 0.06f, h * 0.14f, w * 0.06f, h * 0.48f, mix(l.bg, Color.Black, 0.2f), 6f)
                rr(w * 0.88f, h * 0.14f, w * 0.06f, h * 0.48f, mix(l.bg, Color.Black, 0.2f), 6f)
                drawLine(l.accent, Offset(w * 0.2f, h * 0.6f), Offset(w * 0.75f, h * 0.18f), 4f)
                for (i in 0 until 3) rr(w * (0.08f + i * 0.29f), h * 0.74f, w * 0.26f, h * 0.12f, if (i == 1) l.accent else soft.copy(alpha = 0.3f), 12f)
            }
            else -> {
                rr(w * 0.04f, h * 0.78f, w * 0.92f, h * 0.18f, bar, 12f)
                rr(w * 0.16f, h * 0.8f, w * 0.12f, h * 0.14f, l.accent.copy(alpha = 0.5f), 6f, stroke = true)
                val c = Offset(w * 0.5f, h * 0.7f)
                val r = h * 0.6f
                for (i in 0 until 3) {
                    drawArc(if (i == 0) l.accent else mix(l.bg, l.accent, 0.25f), 180f + 60f * i, 58f, true, c - Offset(r, r), Size(r * 2, r * 2))
                }
                drawCircle(Color(0xFF111A33), r * 0.32f, c)
                drawCircle(l.accent, r * 0.3f, c, style = Stroke(3f))
            }
        }
    }
}
