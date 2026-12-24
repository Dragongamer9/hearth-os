package dev.hearthos.truck.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.hearthos.truck.data.BarStyle
import dev.hearthos.truck.data.ColorChoice
import dev.hearthos.truck.data.Colors5
import dev.hearthos.truck.data.HearthLook
import dev.hearthos.truck.data.Layout

/** The style in use: the main screen's layout and the bar (Settings › Style). */
data class StyleNow(val layout: Layout, val bar: BarStyle, val sideLeft: Boolean = false)

val LocalStyle = staticCompositionLocalOf { StyleNow(Layout.Drive, BarStyle.One) }

/** Mixes two colors (t = 0 is a, 1 is b), keeping a's alpha. */
fun mix(a: Color, b: Color, t: Float): Color = Color(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t, a.alpha)

private fun opaque(c: Color, under: Color): Color = Color(c.red * c.alpha + under.red * (1 - c.alpha), c.green * c.alpha + under.green * (1 - c.alpha), c.blue * c.alpha + under.blue * (1 - c.alpha), 1f)

/** A look's five colors, as the color editor shows them. */
fun Look.colors5(): Colors5 = Colors5(accent.toArgb(), (fx?.bgMid ?: bg).toArgb(), opaque(fx?.glass ?: panel, fx?.bgMid ?: bg).toArgb(), text.toArgb(), warn.toArgb())

/** The look with your own five colors over it: every page follows (cards, lines, the muted text, the speed light). */
fun Look.withColors(c: Colors5): Look {
    val acc = Color(c.accent); val bg = Color(c.background); val sf = Color(c.surface); val tx = Color(c.text); val wn = Color(c.warning)
    val inkOn = if (acc.red * 0.3f + acc.green * 0.59f + acc.blue * 0.11f > 0.55f) Color(0xFF101010) else Color.White
    return copy(
        bg = bg, bg2 = mix(bg, sf, 0.5f), panel = sf, panel2 = mix(sf, tx, 0.06f), panel3 = mix(sf, tx, 0.12f), line = mix(sf, tx, 0.22f),
        text = tx, muted = mix(tx, bg, 0.45f), ember = acc, flame = mix(acc, Color.White, 0.3f), ink = inkOn, warnOverride = wn,
        fx = fx?.let { f -> f.copy(
            glow = mix(acc, bg, 0.2f), glow2 = acc, warn = wn,
            bgTop = mix(bg, Color.White, 0.04f), bgMid = bg, bgBot = mix(bg, Color.Black, 0.25f), halo = acc.copy(alpha = 0.10f),
            glass = sf.copy(alpha = f.glass.alpha.coerceAtLeast(0.6f)), edge = mix(sf, tx, 0.25f).copy(alpha = 0.8f),
            track = tx.copy(alpha = 0.12f), tick = tx.copy(alpha = 0.35f), grid = f.grid?.let { acc.copy(alpha = 0.05f) },
        ) },
    )
}

/** The look for a color choice on a layout: the layout's own, a preset (any look), or your own colors over one. */
fun styleLook(colors: String, layout: Layout, hearth: String = HearthLook.Own.id): Look {
    // Hearth's look (Arcade, Glass, Solid) on every layout, or each layout's own colors
    val own = HearthLook.of(hearth).palette ?: layout.palette
    return when (val ch = ColorChoice.parse(colors)) {
        ColorChoice.Style -> lookFor(own)
        is ColorChoice.Accent -> lookFor(own).withAccent(Color(ch.argb))
        is ColorChoice.Preset -> lookFor(ch.id)
        is ColorChoice.Custom -> lookFor(ch.base.ifBlank { own }).withColors(ch.colors)
    }
}

/** The look with one of Settings › Look's accents: only the lit color (buttons, lights, needles) changes. */
fun Look.withAccent(acc: Color): Look {
    val inkOn = if (acc.red * 0.3f + acc.green * 0.59f + acc.blue * 0.11f > 0.55f) Color(0xFF101010) else Color.White
    return copy(ember = acc, flame = mix(acc, Color.White, 0.3f), ink = inkOn, rim = if (cut) rim?.dropLast(1)?.plus(acc) else rim,
        fx = fx?.let { f -> f.copy(glow = acc, glow2 = acc, rpmA = if (second != null) f.rpmA else acc, halo = if (f.halo.alpha > 0f) acc.copy(alpha = f.halo.alpha) else f.halo) })
}

/** The look drawn dark (a light layout at night, or Background › Dark): its accent kept, the page dark. */
fun Look.asDark(): Look {
    if (!light) return this
    val bg = mix(fx?.bgMid ?: bg, Color(0xFF141414), 0.9f)
    val acc = if (accent.luminance() < 0.35f) mix(accent, Color.White, 0.35f) else accent
    return withColors(Colors5(acc.toArgb(), bg.toArgb(), mix(bg, Color.White, 0.07f).toArgb(), mix(text, Color.White, 0.94f).toArgb(), warn.toArgb()))
        .let { l -> l.copy(fx = l.fx?.copy(light = false, glass = mix(bg, Color.White, 0.07f).copy(alpha = 0.92f))) }
}

/** The look drawn light (Background › Light on a dark layout): its accent kept, the page paper-light. */
fun Look.asLight(): Look {
    if (light) return this
    val bg = mix(Color(0xFFF4F2EC), fx?.bgMid ?: this.bg, 0.06f)
    val acc = if (accent.luminance() > 0.6f) mix(accent, Color.Black, 0.35f) else accent
    return withColors(Colors5(acc.toArgb(), bg.toArgb(), mix(bg, Color.White, 0.6f).toArgb(), Color(0xFF1D1D22).toArgb(), warn.toArgb()))
        .let { l -> l.copy(fx = l.fx?.copy(light = true, glass = Color.White.copy(alpha = 0.75f), edge = Color(0x22000000))) }
}

/**
 * The look a page is drawn in: the colors chosen, then Settings › Look › Background (Dark, Light, or Day & night: the
 * layout's own by day and dark after sunset).
 */
fun pageLook(colors: String, layout: Layout, bg: dev.hearthos.truck.data.BgMode, night: Boolean, hearth: String = HearthLook.Own.id): Look {
    val l = styleLook(colors, layout, hearth)
    val dark = dev.hearthos.truck.data.drawDark(bg, l.light, night)
    return if (dark) l.asDark() else l.asLight()
}

/**
 * The new look is drawn in the mockups' own units: the head unit's portrait screen is 1200 × 1920, so 1 unit here is
 * 1/1200 of the width (fitted to the height too, so nothing is cut off on a shorter screen; red flag 16). Inside,
 * every size is the mockup's pixel size (`120.dp` is 120 mockup pixels).
 */
@Composable
fun DesignUnits(textScale: Float = 1f, content: @Composable () -> Unit) {
    val base = LocalDensity.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val w = constraints.maxWidth.toFloat(); val h = constraints.maxHeight.toFloat()
        val d = minOf(w / 1200f, h / 1920f).coerceAtLeast(0.3f)
        // Settings › Look › Text (A, A+, A++): every page's words that much bigger
        CompositionLocalProvider(LocalDensity provides Density(d, textScale), LocalBaseDensity provides Density(base.density, base.fontScale * textScale)) { content() }
    }
}

/** The screen's own density (for the older pages inside the new look). */
val LocalBaseDensity = staticCompositionLocalOf<Density?> { null }

/** Back to the screen's own density (the older pages, inside DesignUnits). */
@Composable
fun NormalUnits(content: @Composable () -> Unit) {
    val base = LocalBaseDensity.current
    if (base == null) content() else CompositionLocalProvider(LocalDensity provides base) { content() }
}

private val parsed = HashMap<String, List<androidx.compose.ui.graphics.Path>>()

/** One of the mockups' icons (ICONS), drawn in lines like theirs. */
@Composable
fun Icon(name: String, color: Color, size: Dp = 44.dp, stroke: Float = 1.9f, modifier: Modifier = Modifier) {
    val paths = remember(name) { parsed.getOrPut(name) { ICONS[name].orEmpty().map { PathParser().parsePathString(it.removePrefix("!")).toPath() } } }
    val solid = remember(name) { ICONS[name].orEmpty().map { it.startsWith("!") } }
    Canvas(modifier.size(size)) {
        val k = this.size.width / 24f
        scale(k, k, pivot = androidx.compose.ui.geometry.Offset.Zero) {
            paths.forEachIndexed { i, p -> if (solid[i]) drawPath(p, color) else drawPath(p, color, style = Stroke(stroke, cap = StrokeCap.Round, join = StrokeJoin.Round)) }
        }
    }
}

/**
 * A main screen drawn at its mockup size (w × h units) and fitted into the room the chosen bar leaves (smaller, and
 * centered, when the bar takes more room than the board was drawn for), so a board works with every bar.
 */
@Composable
fun BoardFit(w: Int, h: Int, content: @Composable () -> Unit) {
    val d = LocalDensity.current
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = androidx.compose.ui.Alignment.TopCenter) {
        val k = minOf(constraints.maxWidth / (w * d.density), constraints.maxHeight / (h * d.density), 1f).coerceAtLeast(0.3f)
        CompositionLocalProvider(LocalDensity provides Density(d.density * k, d.fontScale)) {
            androidx.compose.foundation.layout.Box(Modifier.size(w.dp, h.dp)) { content() }
        }
    }
}
