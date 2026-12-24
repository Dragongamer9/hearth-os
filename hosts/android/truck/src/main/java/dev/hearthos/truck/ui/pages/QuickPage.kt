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
import dev.hearthos.truck.ui.hearth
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

/** A small rounded button of the new look ("All settings ›", "Mute", "Play"). */
@Composable
fun ChipButton(text: String, prime: Boolean = false, enabled: Boolean = true, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val l = LocalLook.current
    val shape = if (l.cut) l.shape(12.dp) else RoundedCornerShape(20.dp)
    Box(
        modifier.height(62.dp).clip(shape)
            .background(if (prime && l.hearth) androidx.compose.ui.graphics.SolidColor(if (enabled) l.accent else l.accent.copy(alpha = 0.25f)) else if (prime) Brush.horizontalGradient(listOf(l.accent.copy(alpha = 0.25f), (l.fx?.rpmA ?: l.accent).copy(alpha = 0.25f))) else androidx.compose.ui.graphics.SolidColor(l.fx?.glass ?: l.panel))
            .border(1.dp, if (prime) l.accent.copy(alpha = 0.6f) else (l.fx?.edge ?: l.line), shape)
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 26.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, color = if (!enabled) l.muted else if (prime && l.hearth) l.ink else l.text, fontSize = 23.sp, fontWeight = if (prime && l.hearth) androidx.compose.ui.text.font.FontWeight.SemiBold else null) }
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
