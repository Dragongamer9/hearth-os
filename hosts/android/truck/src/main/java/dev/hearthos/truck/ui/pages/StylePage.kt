package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.relocation.bringIntoViewRequester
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
fun previewCtl(climate: dev.hearthos.truck.data.Climate?, vol: dev.hearthos.truck.data.Vol?, quick: dev.hearthos.truck.data.QuickOpts = dev.hearthos.truck.data.QuickOpts.OFF) =
    BarCtl(climate, null, vol, false, {}, {}, {}, {}, {}, {}, {}, {}, quick = quick, showing = dev.hearthos.truck.data.QApp.Maps)

/**
 * A small live picture of a whole screen: the real board drawn at the head unit's size (1200 × 1920 units), shrunk to
 * `width`, with the real readings and the given look. Nothing in it can be touched (a tap picks it).
 */
@Composable
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
fun Mini(width: Dp, look: Look, style: StyleNow, app: TruckApp, onPick: () -> Unit, onHold: (() -> Unit)? = null) {
    val d = LocalDensity.current
    val k = width.value / 1200f
    val r by TruckData.readings.collectAsState()
    val vol by dev.hearthos.truck.data.StereoVolume.now.collectAsState()
    Box(Modifier.size(width, width * 1.6f).clip(RoundedCornerShape(16.dp)).clipToBounds()) {
        CompositionLocalProvider(LocalDensity provides Density(d.density * k, 1f), LocalPreview provides true, LocalLook provides look, LocalStyle provides style) {
            Box(Modifier.requiredSize(1200.dp, 1920.dp).then(if (look.fx != null) Modifier.futureBackground(look.fx) else Modifier.background(look.bg))) {
                val q = dev.hearthos.truck.data.QuickSwitch.opts(app.settings.value.value)
                BarFrame(style.bar, previewCtl(r.climate, vol, q)) { MainBoard(app, {}, previewCtl(r.climate, vol, q)) }
            }
        }
        Box(Modifier.matchParentSize().then(if (onHold != null) Modifier.combinedClickable(onClick = onPick, onLongClick = onHold) else Modifier.clickable(onClick = onPick)))
    }
}

/** The rest between two small pictures in the picker, so a tap or a scroll always gets through. */
private const val MINI_REST_MS = 24L

/** A small live picture of a bar on its own. */
@Composable
fun MiniBar(width: Dp, bar: BarStyle, look: Look, quick: dev.hearthos.truck.data.QuickOpts = dev.hearthos.truck.data.QuickOpts.OFF, onPick: () -> Unit) {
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
                BarOnly(bar, previewCtl(r.climate, vol, quick))
            }
        }
        Box(Modifier.matchParentSize().clickable(onClick = onPick))
    }
}

/**
 * Settings › Look (the owner's approved board, Dec 12: docs/mockups/hearth-truck-more-layouts, S): all 16 layouts
 * and all 12 bars as real pictures (NEW on the six more), each picked on its own; then the colors: eight accents and
 * your own, Dark / Light / Day & night, and the text size. A tap changes it right away and it stays (saved the safe way;
 * if it can't be saved it says so and the earlier choice is kept).
 */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun StylePage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val style = LocalStyle.current
    var failed by remember { mutableStateOf<String?>(null) }
    var filter by remember { mutableStateOf(dev.hearthos.truck.data.LayoutFilter.All) }
    var big by remember { mutableStateOf<Layout?>(null) }
    var own by remember { mutableStateOf(ColorChoice.parse(s.colors) is ColorChoice.Custom) }
    fun set(f: TruckSettings.() -> TruckSettings) { failed = if (app.settings.change(f)) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your earlier choice is kept." }
    // Every small picture is a whole screen, drawn live: all 30 at once held the app up for over five seconds and Android
    // closed it (Dec 24). So the page opens at once and they fill in one by one, again after a change of color or look;
    // taps, scrolling and Done work the whole time.
    val drawn = remember(s.colors, s.hearthLook) { mutableIntStateOf(0) }
    androidx.compose.runtime.LaunchedEffect(drawn) {
        while (drawn.intValue < dev.hearthos.truck.data.LOOK_LAYOUTS.size + BarStyle.entries.size) {
            androidx.compose.runtime.withFrameNanos { }
            kotlinx.coroutines.delay(MINI_REST_MS)
            drawn.intValue++
        }
    }
    @Composable fun later(k: Int, look: Look, picture: @Composable () -> Unit) {
        val now by remember(drawn, k) { androidx.compose.runtime.derivedStateOf { drawn.intValue > k } }
        if (now) picture() else Box(Modifier.fillMaxSize().background(look.bg))
    }
    val dim = l.muted
    val edge = l.fx?.edge ?: l.line
    @Composable fun chip(words: String, on: Boolean, click: () -> Unit) = Box(
        Modifier.height(46.dp).clip(RoundedCornerShape(23.dp)).background(if (on) l.accent.copy(alpha = 0.25f) else Color.Transparent).border(1.dp, if (on) l.accent else edge, RoundedCornerShape(23.dp)).clickable(onClick = click).padding(horizontal = 18.dp),
        contentAlignment = Alignment.Center,
    ) { Text(words, color = if (on) l.text else dim, fontSize = 18.sp) }
    @Composable fun seg(items: List<Pair<String, String>>, now: String, pick: (String) -> Unit) = Row(Modifier.clip(RoundedCornerShape(26.dp)).border(1.dp, edge, RoundedCornerShape(26.dp))) {
        items.forEach { (id, words) ->
            val on = id == now
            Box(Modifier.height(52.dp).background(if (on) l.accent.copy(alpha = 0.3f) else Color.Transparent).clickable { pick(id) }.padding(horizontal = 22.dp), contentAlignment = Alignment.Center) {
                Text(words, color = if (on) l.text else dim, fontSize = 19.sp)
            }
        }
    }
    androidx.compose.foundation.layout.Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 36.dp, vertical = 24.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Settings › Look", color = dim, fontSize = 19.sp)
                    Text("Look", color = l.text, fontSize = 50.sp, fontWeight = FontWeight.SemiBold)
                    Text("The main screen, the bar and the colors, each on its own. Tap a picture: it changes right away and stays until you change it.", color = l.soft, fontSize = 21.sp)
                }
                Spacer(Modifier.width(24.dp))
                // back to Settings at this row (the owner, Dec 12: links open Settings at their row)
                Box(Modifier.height(64.dp).clip(RoundedCornerShape(32.dp)).background(l.accent.copy(alpha = 0.3f)).clickable { openSettings(go, "style") }.padding(horizontal = 30.dp), contentAlignment = Alignment.Center) {
                    Text("Done", color = l.text, fontSize = 22.sp)
                }
            }
            failed?.let { Lab(it, 21.sp, l.warn) }

            // ---- Layout: 16, filters, real pictures, NEW on the six more, hold for a bigger preview
            Spacer(Modifier.height(30.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Layout", color = l.text, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
                Text("  ${dev.hearthos.truck.data.LOOK_LAYOUTS.size} · tap to use · hold for a bigger preview", color = dim, fontSize = 19.sp, modifier = Modifier.weight(1f))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    dev.hearthos.truck.data.LayoutFilter.entries.forEach { f -> chip(f.words, filter == f) { filter = f } }
                }
            }
            Spacer(Modifier.height(16.dp))
            val shown = dev.hearthos.truck.data.filterLayouts(filter) { styleLook(s.colors, it, s.hearthLook).light }
            shown.chunked(8).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(bottom = 12.dp)) {
                    row.forEach { lay ->
                        val on = lay == style.layout
                        val pick = { set { copy(layout = lay.id) } }
                        Column(
                            Modifier.width(131.dp).clip(RoundedCornerShape(14.dp)).background(if (on) l.accent.copy(alpha = 0.1f) else Color.Transparent).border(2.dp, if (on) l.accent else Color.Transparent, RoundedCornerShape(14.dp))
                                .combinedClickable(onClick = pick, onLongClick = { big = lay }).padding(6.dp),
                        ) {
                            Box(Modifier.size(115.dp, 184.dp).clip(RoundedCornerShape(9.dp))) {
                                val look = styleLook(s.colors, lay, s.hearthLook)
                                later(dev.hearthos.truck.data.LOOK_LAYOUTS.indexOf(lay), look) { Mini(115.dp, look, StyleNow(lay, BarStyle.of(s.bar, lay)), app, pick, onHold = { big = lay }) }
                                if (lay.isNew) Text("NEW", color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.sp, modifier = Modifier.padding(6.dp).clip(RoundedCornerShape(6.dp)).background(Color(0xFFFF8A3D)).padding(horizontal = 8.dp, vertical = 3.dp))
                            }
                            Text(lay.short + if (on) " ✓" else "", color = if (on) l.accent else l.text, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.padding(top = 6.dp))
                        }
                    }
                }
            }
            if (shown.isEmpty()) Lab("None of the layouts fit that.", 19.sp)

            // ---- Bar: 12, each a real picture; or each layout's own
            Spacer(Modifier.height(24.dp))
            val auto = s.bar !in BarStyle.entries.map { it.id }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Bar", color = l.text, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
                Text("  ${BarStyle.entries.size} · replaces the stereo's own two bars", color = dim, fontSize = 19.sp, modifier = Modifier.weight(1f))
                chip("Each layout's own" + if (auto) " ✓" else "", auto) { set { copy(bar = "auto") } }
            }
            Spacer(Modifier.height(12.dp))
            BarStyle.entries.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(bottom = 8.dp)) {
                    row.forEach { bar ->
                        val on = bar == style.bar
                        val pick = { set { copy(bar = bar.id) } }
                        Column(
                            Modifier.width(368.dp).clip(RoundedCornerShape(14.dp)).background(if (on) l.accent.copy(alpha = 0.1f) else Color.Transparent).border(2.dp, if (on) l.accent else Color.Transparent, RoundedCornerShape(14.dp)).clickable(onClick = pick).padding(6.dp),
                        ) {
                            Box(Modifier.size(352.dp, 74.dp).clip(RoundedCornerShape(9.dp)).background(Color(0xFF1A2244)), contentAlignment = Alignment.BottomCenter) {
                                val at = dev.hearthos.truck.data.LOOK_LAYOUTS.size + bar.ordinal
                                if (bar == BarStyle.Side) later(at, l) { Box(Modifier.size(352.dp, 563.dp)) { Mini(352.dp, styleLook(s.colors, Layout.Rail, s.hearthLook), StyleNow(Layout.Rail, bar, s.sideBarLeft), app, pick) } }
                                else later(at, l) { MiniBar(352.dp, bar, styleLook(s.colors, style.layout, s.hearthLook), dev.hearthos.truck.data.QuickSwitch.opts(s), pick) }
                            }
                            Text(bar.pick + if (on) " ✓" else "", color = if (on) l.accent else l.text, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.padding(top = 6.dp))
                            Text(bar.tag, color = dim, fontSize = 14.sp)
                        }
                    }
                }
            }

            // the Side bar's edge: left or right (the owner, Dec 12); "Apps stop above our bar" moves its cutout with it
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(top = 4.dp)) {
                Text("Side bar on the", color = l.text, fontSize = 19.sp)
                chip("Left" + if (s.sideBarLeft) " ✓" else "", s.sideBarLeft) { set { copy(sideBarLeft = true) } }
                chip("Right" + if (!s.sideBarLeft) " ✓" else "", !s.sideBarLeft) { set { copy(sideBarLeft = false) } }
                Text(sideEdgeWords(s.appsUnderBar == "above"), color = dim, fontSize = 15.sp, modifier = Modifier.weight(1f))
            }

            // ---- Switch between Stereo, Maps and Music: A, B and C, each its own switch (the owner, Dec 12)
            Spacer(Modifier.height(28.dp))
            // Settings' "Switch between Stereo, Maps and Music" › Change opens Look right here
            val qReq = remember { androidx.compose.foundation.relocation.BringIntoViewRequester() }
            val qAt by dev.hearthos.truck.data.QuickSwitch.lookAt.collectAsState()
            androidx.compose.runtime.LaunchedEffect(qAt) { if (qAt) { kotlinx.coroutines.delay(400); qReq.bringIntoView(); dev.hearthos.truck.data.QuickSwitch.lookAt.value = false } }
            Box(Modifier.bringIntoViewRequester(qReq)) { QuickSwitchSection(s) { set(it) } }

            // ---- Colors: eight accents and your own; the background; the text size
            Spacer(Modifier.height(28.dp))
            Text("Colors", color = l.text, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(16.dp))
            val choice = ColorChoice.parse(s.colors)
            val ownAccent = styleLook("", style.layout, s.hearthLook).accent
            val ownName = dev.hearthos.truck.data.ACCENTS.firstOrNull { (_, c) -> Color(c) == ownAccent }?.first
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                dev.hearthos.truck.data.ACCENTS.forEach { (name, c) ->
                    val isOwn = name == ownName
                    val on = (choice is ColorChoice.Accent && choice.argb == c) || (choice is ColorChoice.Style && isOwn)
                    Box(
                        Modifier.size(76.dp).clip(androidx.compose.foundation.shape.CircleShape).background(Color(c))
                            .border(if (on) 4.dp else 3.dp, if (on) Color.White else Color.White.copy(alpha = 0.15f), androidx.compose.foundation.shape.CircleShape)
                            .clickable { own = false; set { copy(colors = if (isOwn) "" else ColorChoice.Accent(c).encode()) } },
                    )
                }
                Row(
                    Modifier.height(76.dp).clip(RoundedCornerShape(38.dp)).border(if (own || choice is ColorChoice.Custom) 2.dp else 1.dp, if (own || choice is ColorChoice.Custom) l.accent else edge, RoundedCornerShape(38.dp)).clickable { own = !own }.padding(start = 10.dp, end = 24.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Box(Modifier.size(56.dp).clip(androidx.compose.foundation.shape.CircleShape).background(Brush.sweepGradient(listOf(Color.Red, Color.Yellow, Color.Green, Color.Cyan, Color.Blue, Color.Magenta, Color.Red))))
                    Text("Your own…", color = l.text, fontSize = 20.sp)
                }
            }
            Spacer(Modifier.height(14.dp))
            Text(
                when (choice) {
                    ColorChoice.Style -> (ownName ?: "The layout's own color") + (if (ownName != null) " (the layout's own)" else "")
                    is ColorChoice.Accent -> (dev.hearthos.truck.data.ACCENTS.firstOrNull { it.second == choice.argb }?.first ?: "Your accent")
                    is ColorChoice.Preset -> dev.hearthos.truck.ui.lookFor(choice.id).label + " colors"
                    is ColorChoice.Custom -> "Your own colors"
                } + " · the accent colors buttons, lights and needles; your own color is kept with the layout you pick",
                color = dim, fontSize = 18.sp,
            )
            Spacer(Modifier.height(20.dp))
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                Text("Background", color = l.text, fontSize = 20.sp)
                seg(dev.hearthos.truck.data.BgMode.entries.map { it.id to it.words }, dev.hearthos.truck.data.BgMode.of(s.background).id) { v -> set { copy(background = v) } }
                Spacer(Modifier.width(16.dp))
                Text("Text", color = l.text, fontSize = 20.sp)
                seg(dev.hearthos.truck.data.TextSize.entries.map { it.id to it.words }, dev.hearthos.truck.data.TextSize.of(s.textSize).id) { v -> set { copy(textSize = v) } }
            }
            if (own) {
                Spacer(Modifier.height(30.dp))
                ColorsEditor(s, style.layout) { set(it) }
            }
            Spacer(Modifier.height(30.dp))
        }
        // hold a picture: the layout bigger, with Use it
        big?.let { lay ->
            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.6f)).clickable { big = null }, contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Mini(620.dp, styleLook(s.colors, lay, s.hearthLook), StyleNow(lay, BarStyle.of(s.bar, lay)), app, onPick = { set { copy(layout = lay.id) }; big = null })
                    Spacer(Modifier.height(20.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        ChipButton("Use ${lay.short}", prime = true) { set { copy(layout = lay.id) }; big = null }
                        ChipButton("Close") { big = null }
                    }
                }
            }
        }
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
    val baseId = when (choice) { is ColorChoice.Custom -> choice.base; is ColorChoice.Preset -> choice.id; ColorChoice.Style, is ColorChoice.Accent -> layout.palette }
    val saved = (choice as? ColorChoice.Custom)?.colors ?: styleLook(s.colors, layout, s.hearthLook).colors5()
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
                    if (p == null) Swatch(styleLook("", layout, s.hearthLook), choice is ColorChoice.Style) { set { copy(colors = "") } }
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
            Mini(300.dp, previewLook, StyleNow(layout, BarStyle.of(s.bar, layout)), app, onPick = { save(draft) })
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

/** What the Side bar's Left / Right choice says (the picture above it shows the side). */
fun sideEdgeWords(above: Boolean): String =
    if (above) "Other apps stay beside it: their edge moves with it (straight away on this stereo)." else "The picture above shows it."
