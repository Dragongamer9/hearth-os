package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.ColorChoice
import dev.hearthos.truck.data.Colors5
import dev.hearthos.truck.data.Layout
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.argbToHsv
import dev.hearthos.truck.data.hexOf
import dev.hearthos.truck.data.hsvToArgb
import dev.hearthos.truck.data.parseHex
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.LocalStyle
import dev.hearthos.truck.ui.Look
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.StyleNow
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.bar.BarFrame
import dev.hearthos.truck.ui.bar.BarOnly
import dev.hearthos.truck.ui.bar.LocalPreview
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.MainBoard
import dev.hearthos.truck.ui.boards.TopStrip
import dev.hearthos.truck.ui.colors5
import dev.hearthos.truck.ui.futureBackground
import dev.hearthos.truck.ui.lookFor
import dev.hearthos.truck.ui.styleLook
import dev.hearthos.truck.ui.withColors

/** A bar controller that does nothing (the previews in Settings › Style aren't touchable). */
fun previewCtl(climate: dev.hearthos.truck.data.Climate?, vol: dev.hearthos.truck.data.Vol?) =
    BarCtl(climate, null, vol, false, {}, {}, {}, {}, {}, {}, {}, {})

/**
 * A small live picture of a whole screen: the real board drawn at the head unit's size (1200 × 1920 units), shrunk to
 * `width`, with the real readings and the given look. Nothing in it can be touched (a tap picks it).
 */
@Composable
fun Mini(width: Dp, look: Look, style: StyleNow, app: TruckApp, onPick: () -> Unit) {
    val d = LocalDensity.current
    val k = width.value / 1200f
    val r by TruckData.readings.collectAsState()
    val vol by dev.hearthos.truck.data.StereoVolume.now.collectAsState()
    Box(Modifier.size(width, width * 1.6f).clip(RoundedCornerShape(16.dp)).clipToBounds()) {
        CompositionLocalProvider(LocalDensity provides Density(d.density * k, 1f), LocalPreview provides true, LocalLook provides look, LocalStyle provides style) {
            Box(Modifier.requiredSize(1200.dp, 1920.dp).then(if (look.fx != null) Modifier.futureBackground(look.fx) else Modifier.background(look.bg))) {
                BarFrame(style.bar, previewCtl(r.climate, vol)) { MainBoard(app, {}, previewCtl(r.climate, vol)) }
            }
        }
        Box(Modifier.matchParentSize().clickable(onClick = onPick))
    }
}

/** A small live picture of a bar on its own. */
@Composable
fun MiniBar(width: Dp, bar: BarStyle, look: Look, onPick: () -> Unit) {
    val d = LocalDensity.current
    val r by TruckData.readings.collectAsState()
    val vol by dev.hearthos.truck.data.StereoVolume.now.collectAsState()
    val side = bar == BarStyle.Side
    val dw = if (side) 140 else 1200
    val dh = if (side) 1920 else 300
    val k = width.value / dw
    Box(Modifier.size(width, width * (dh.toFloat() / dw)).clip(RoundedCornerShape(12.dp)).clipToBounds()) {
        CompositionLocalProvider(LocalDensity provides Density(d.density * k, 1f), LocalPreview provides true, LocalLook provides look) {
            Box(Modifier.requiredSize(dw.dp, dh.dp).then(if (look.fx != null) Modifier.futureBackground(look.fx) else Modifier.background(look.bg)), contentAlignment = Alignment.BottomCenter) {
                BarOnly(bar, previewCtl(r.climate, vol))
            }
        }
        Box(Modifier.matchParentSize().clickable(onClick = onPick))
    }
}

/** Settings › Style: the main screen's layout, the bottom bar and the colors, each picked on its own, with live pictures. */
@Composable
fun StylePage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val r by TruckData.readings.collectAsState()
    val style = LocalStyle.current
    var failed by remember { mutableStateOf<String?>(null) }
    fun set(f: TruckSettings.() -> TruckSettings) { failed = if (app.settings.change(f)) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your earlier settings are kept." }
    Column(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Quick) }, signals = false, outside = false)
        Column(
            Modifier.padding(horizontal = 16.dp).padding(top = 8.dp).fillMaxWidth().weight(1f).clip(RoundedCornerShape(40.dp)).background(l.fx?.glass ?: l.panel)
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(40.dp)).verticalScroll(rememberScrollState()).padding(horizontal = 40.dp, vertical = 34.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Style", color = l.text, fontSize = 56.sp, fontWeight = FontWeight.Light)
                    Lab("The main screen, the bar and the colors, each on its own. Tap a picture to use it.", 23.sp)
                }
                ChipButton("Done") { go(Page.Main) }
            }
            failed?.let { Lab(it, 21.sp, l.warn) }

            Spacer(Modifier.height(36.dp))
            Lab("Layout", 26.sp, l.text)
            Spacer(Modifier.height(16.dp))
            Layout.entries.filter { it.built }.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(24.dp), modifier = Modifier.padding(bottom = 24.dp)) {
                    row.forEach { lay ->
                        val on = lay == style.layout
                        val pick = { set { copy(layout = lay.id) } }
                        Column(Modifier.width(340.dp).clip(RoundedCornerShape(24.dp)).border(if (on) 4.dp else 1.dp, if (on) l.accent else (l.fx?.edge ?: l.line), RoundedCornerShape(24.dp)).clickable(onClick = pick).padding(20.dp)) {
                            Mini(300.dp, styleLook(s.colors, lay), StyleNow(lay, BarStyle.of(s.bar, lay)), app, pick)
                            Spacer(Modifier.height(12.dp))
                            Text(lay.label + if (on) "  ✓" else "", color = if (on) l.accent else l.text, fontSize = 25.sp, fontWeight = FontWeight.Medium)
                            Lab(lay.about, 19.sp)
                        }
                    }
                }
            }

            Spacer(Modifier.height(20.dp))
            Lab("Bottom bar", 26.sp, l.text)
            Spacer(Modifier.height(16.dp))
            val auto = s.bar !in BarStyle.entries.map { it.id }
            val bars = listOf<BarStyle?>(null) + BarStyle.entries.filter { it.built }
            bars.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(24.dp), modifier = Modifier.padding(bottom = 24.dp)) {
                    row.forEach { b ->
                        val shown = b ?: BarStyle.of("auto", style.layout)
                        val on = if (b == null) auto else !auto && s.bar == b.id
                        val pick = { set { copy(bar = b?.id ?: "auto") } }
                        Column(Modifier.width(530.dp).clip(RoundedCornerShape(24.dp)).border(if (on) 4.dp else 1.dp, if (on) l.accent else (l.fx?.edge ?: l.line), RoundedCornerShape(24.dp)).clickable(onClick = pick).padding(20.dp)) {
                            if (shown == BarStyle.Side) Row { MiniBar(28.dp, shown, l, pick); Spacer(Modifier.width(16.dp)); BarWords(b, shown, on) }
                            else { MiniBar(490.dp, shown, l, pick); Spacer(Modifier.height(12.dp)); BarWords(b, shown, on) }
                        }
                    }
                }
            }

            Spacer(Modifier.height(20.dp))
            ColorsEditor(s, style.layout) { set(it) }
            Spacer(Modifier.height(30.dp))
        }
    }
}

@Composable
private fun BarWords(b: BarStyle?, shown: BarStyle, on: Boolean) {
    val l = LocalLook.current
    Column {
        Text((if (b == null) "The layout's own: ${shown.label}" else shown.label) + if (on) "  ✓" else "", color = if (on) l.accent else l.text, fontSize = 25.sp, fontWeight = FontWeight.Medium)
        Lab(shown.about, 19.sp)
    }
}

/**
 * Colors: the presets (each style's own and the looks from before), and your own five colors (accent, background,
 * cards, text, warning) from a color wheel, swatches or a hex code, with a live picture; Reset goes back to the
 * style's own colors. A change is saved when your finger lifts (not on every move).
 */
@Composable
fun ColorsEditor(s: TruckSettings, layout: Layout, set: (TruckSettings.() -> TruckSettings) -> Unit) {
    val l = LocalLook.current
    val choice = ColorChoice.parse(s.colors)
    val app = androidx.compose.ui.platform.LocalContext.current.applicationContext as TruckApp
    // where your own colors start from: your saved ones, or the colors in use now
    val baseId = when (choice) { is ColorChoice.Custom -> choice.base; is ColorChoice.Preset -> choice.id; ColorChoice.Style -> layout.palette }
    val saved = (choice as? ColorChoice.Custom)?.colors ?: styleLook(s.colors, layout).colors5()
    var draft by remember(s.colors, layout) { mutableStateOf(saved) }
    var slot by remember { mutableIntStateOf(0) }
    fun save(c: Colors5) { set { copy(colors = ColorChoice.Custom(baseId, c).encode()) } }

    Lab("Colors", 26.sp, l.text)
    Spacer(Modifier.height(16.dp))
    Lab("Presets: each style's own colors, then the looks from before", 21.sp)
    Spacer(Modifier.height(12.dp))
    (listOf<Look?>(null) + COLOR_PRESETS).chunked(11).forEach { row ->
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), modifier = Modifier.padding(bottom = 16.dp)) {
            row.forEach { p ->
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.width(80.dp)) {
                    if (p == null) Swatch(styleLook("", layout), choice is ColorChoice.Style) { set { copy(colors = "") } }
                    else Swatch(p, (choice as? ColorChoice.Preset)?.id == p.id) { set { copy(colors = ColorChoice.Preset(p.id).encode()) } }
                    Lab(p?.label ?: "Style's own", 14.sp)
                }
            }
        }
    }

    Spacer(Modifier.height(20.dp))
    Row(verticalAlignment = Alignment.CenterVertically) {
        Lab("Your own colors" + if (choice is ColorChoice.Custom) "  ✓ in use" else "", 23.sp, if (choice is ColorChoice.Custom) l.accent else l.text, Modifier.weight(1f))
        ChipButton("Reset to the style's colors", enabled = choice !is ColorChoice.Style) { set { copy(colors = "") } }
    }
    Spacer(Modifier.height(16.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Colors5.NAMES.forEachIndexed { k, name ->
            val on = k == slot
            Column(
                Modifier.weight(1f).clip(RoundedCornerShape(20.dp)).border(if (on) 3.dp else 1.dp, if (on) l.accent else (l.fx?.edge ?: l.line), RoundedCornerShape(20.dp)).clickable { slot = k }.padding(14.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box(Modifier.size(70.dp).clip(RoundedCornerShape(16.dp)).background(Color(draft.toList()[k])).border(1.dp, Color.White.copy(alpha = 0.3f), RoundedCornerShape(16.dp)))
                Spacer(Modifier.height(8.dp))
                Text(name, color = l.text, fontSize = 21.sp)
                Lab(hexOf(draft.toList()[k]), 18.sp)
            }
        }
    }
    Spacer(Modifier.height(24.dp))
    Row {
        Column(Modifier.weight(1f)) {
            val cur = draft.toList()[slot]
            ColorWheel(cur, { draft = draft.with(slot, it) }, { save(draft) })
            Spacer(Modifier.height(20.dp))
            // common swatches
            val quick = listOf("#FF7A1A", "#FFB347", "#FFD166", "#C6FF3D", "#39FF8A", "#19E3C4", "#6FE8FF", "#2FB7FF", "#0A7CFF", "#9B8CFF", "#FF2EA6", "#E63B2E", "#FFFFFF", "#F3EFE6", "#9AA3C6", "#2B2D30", "#121315", "#070B22", "#000000")
            quick.chunked(10).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(bottom = 10.dp)) {
                    row.forEach { h -> val c = parseHex(h)!!; Box(Modifier.size(52.dp).clip(RoundedCornerShape(12.dp)).background(Color(c)).border(if (c == cur) 3.dp else 1.dp, if (c == cur) l.accent else Color.White.copy(alpha = 0.2f), RoundedCornerShape(12.dp)).clickable { draft = draft.with(slot, c); save(draft) }) }
                }
            }
            Spacer(Modifier.height(10.dp))
            var hex by remember(slot, cur) { mutableStateOf(hexOf(cur)) }
            val ok = parseHex(hex) != null
            OutlinedTextField(
                hex, { v -> hex = v.take(9); parseHex(hex)?.let { c -> draft = draft.with(slot, c or (0xFF shl 24)); save(draft) } },
                label = { Text("Hex, like #6FE8FF", fontSize = 18.sp) }, singleLine = true, isError = !ok,
                textStyle = TextStyle(fontSize = 26.sp, color = l.text),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Characters),
                supportingText = { if (!ok) Text("Not a color yet: # and 6 letters or numbers (0–9, A–F)", fontSize = 16.sp) },
                modifier = Modifier.width(520.dp),
            )
        }
        Spacer(Modifier.width(24.dp))
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Lab("How it looks", 19.sp)
            Spacer(Modifier.height(8.dp))
            val previewLook = lookFor(baseId.ifBlank { layout.palette }).withColors(draft)
            Mini(300.dp, previewLook, StyleNow(layout, BarStyle.of(s.bar, layout)), app) { save(draft) }
            Spacer(Modifier.height(12.dp))
            ChipButton("Use these colors", prime = true) { save(draft) }
        }
    }
}

/** A color wheel: hue round the edge, strength towards it, brightness on the bar under it. */
@Composable
fun ColorWheel(argb: Int, change: (Int) -> Unit, done: () -> Unit) {
    val l = LocalLook.current
    val hsv = argbToHsv(argb)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Canvas(
            Modifier.size(340.dp).pointerInput(hsv[2]) {
                awaitEachGesture {
                    fun pick(p: Offset) {
                        val c = Offset(size.width / 2f, size.height / 2f); val v = p - c
                        val h = (Math.toDegrees(kotlin.math.atan2(v.y.toDouble(), v.x.toDouble())).toFloat() + 360f) % 360f
                        val sat = (v.getDistance() / (size.width / 2f)).coerceIn(0f, 1f)
                        change(hsvToArgb(h, sat, hsv[2].coerceAtLeast(0.05f)))
                    }
                    pick(awaitFirstDown().position)
                    do { val e = awaitPointerEvent(); e.changes.firstOrNull()?.let { if (it.pressed) pick(it.position) } } while (e.changes.any { it.pressed })
                    done()
                }
            },
        ) {
            val r = size.minDimension / 2f
            drawCircle(Brush.sweepGradient(listOf(Color.Red, Color.Yellow, Color.Green, Color.Cyan, Color.Blue, Color.Magenta, Color.Red)), r)
            drawCircle(Brush.radialGradient(listOf(Color.White, Color.White.copy(alpha = 0f)), radius = r), r)
            drawCircle(Color.Black.copy(alpha = 1f - hsv[2]), r)
            val a = Math.toRadians(hsv[0].toDouble()); val d = hsv[1] * r
            val p = Offset(center.x + (d * kotlin.math.cos(a)).toFloat(), center.y + (d * kotlin.math.sin(a)).toFloat())
            drawCircle(Color.White, 16f, p, style = Stroke(5f))
            drawCircle(Color.Black, 20f, p, style = Stroke(2f))
        }
        Spacer(Modifier.width(30.dp))
        // brightness, top bright to bottom dark
        Box(
            Modifier.size(56.dp, 340.dp).clip(RoundedCornerShape(16.dp)).background(Brush.verticalGradient(listOf(Color(hsvToArgb(hsv[0], hsv[1], 1f)), Color.Black)))
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(16.dp))
                .pointerInput(hsv[0], hsv[1]) {
                    awaitEachGesture {
                        fun pick(y: Float) = change(hsvToArgb(hsv[0], hsv[1], (1f - y / size.height).coerceIn(0f, 1f)))
                        pick(awaitFirstDown().position.y)
                        do { val e = awaitPointerEvent(); e.changes.firstOrNull()?.let { if (it.pressed) pick(it.position.y) } } while (e.changes.any { it.pressed })
                        done()
                    }
                },
        ) {
            Box(Modifier.fillMaxWidth().padding(top = (340f * (1f - hsv[2]) - 4f).coerceIn(0f, 332f).dp).height(8.dp).background(Color.White))
        }
    }
}
