package dev.hearthos.truck.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.hearthos.truck.R
import kotlin.random.Random

/**
 * Hearth's own looks, the same as on the PC (docs/mockups/hearth-match; the owner, Dec 24: "make Hearth truck more inline
 * with Hearth its self", "Build both, start on Arcade"): Arcade (black, cut corners, a lit pink and cyan edge), Glass
 * (see-through panels over color) and Solid. Every layout is drawn in the one picked (HearthLook), so they all match.
 */
val HEARTH_LOOKS: List<Look> by lazy {
    listOf(
        Look(
            "arcade", "Arcade", hx(0xFF0D0B16), hx(0xFF120F1E), hx(0xFF1A1628), hx(0xFF1F1A31), hx(0xFF2C2544), hx(0xFF3B3259),
            hx(0xFFF4F1FF), hx(0xFFA19BBE), hx(0xFFFF6B6B), hx(0xFFFF2E88), hx(0xFF5FE6FA), hx(0xFF1B0010), radius = 14,
            fx = Fx(
                hx(0xFFFF2E88), hx(0xFFFF2E88), hx(0xFF23D3EE), hx(0xFFFF2E88), hx(0xFF6FE08A), hx(0xFFFFB14A), hx(0xFF2C2544), hx(0xFF5A4D86),
                hx(0xFF090713), hx(0xFF0D0B16), hx(0xFF170A26), Color.Transparent, hx(0xFF0D0B16), hx(0xFF3B3259), rays = true,
            ),
            cut = true, second = hx(0xFF5FE6FA), rim = listOf(hx(0xFF23D3EE), hx(0xFF5B3A8C), hx(0xFFFF2E88)), font = "chakra",
        ),
        Look(
            "hearthglass", "Glass (Hearth)", hx(0xFF24103F), hx(0xFF2C1650), hx(0xFF33205C), hx(0xFF3D2A68), hx(0xFF4A3778), hx(0xFF7C6BA6),
            hx(0xFFFFFFFF), hx(0xFFD5CCE6), hx(0xFFFF8A8A), hx(0xFFFF8A4C), hx(0xFFFFD9C2), hx(0xFF2A0D02), radius = 22,
            fx = Fx(
                hx(0xFFFFB37A), hx(0xFFFF8A4C), hx(0xFFFFFFFF), hx(0xFFFFD27A), hx(0xFFA5F3B8), hx(0xFFFFD27A), hx(0x38FFFFFF), hx(0x73FFFFFF),
                hx(0xFF24103F), hx(0xFF24103F), hx(0xFF24103F), Color.Transparent, hx(0x6B180C36), hx(0x73FFFFFF), spots = true,
            ),
            second = hx(0xFFFFD9C2), rim = listOf(hx(0x99FFFFFF), hx(0x40FFFFFF), hx(0x59FFFFFF)), font = "inter",
        ),
        Look(
            "hearthsolid", "Solid", hx(0xFF14171D), hx(0xFF1A1E26), hx(0xFF20252F), hx(0xFF282E3A), hx(0xFF343B49), hx(0xFF3C4454),
            hx(0xFFF1F3F7), hx(0xFFA2AABA), hx(0xFFFF6B6B), hx(0xFFFF8A3D), hx(0xFFFFD166), hx(0xFF2A1206), radius = 14,
            fx = Fx(
                hx(0xFFFF8A3D), hx(0xFFFF8A3D), hx(0xFF9FB4D8), hx(0xFFFFD166), hx(0xFF7FD69B), hx(0xFFF0C06A), hx(0xFF343B49), hx(0xFF5B6577),
                hx(0xFF14171D), hx(0xFF14171D), hx(0xFF14171D), Color.Transparent, hx(0xFF20252F), hx(0xFF3C4454),
            ),
            second = hx(0xFFFFD166), font = "inter",
        ),
    )
}

private fun hx(v: Long) = Color(v)

/** The corners of a card in this look: Arcade cuts two of them (top right and bottom left are round, the others square). */
fun Look.shape(r: Dp): Shape = if (cut) RoundedCornerShape(topStart = 4.dp, topEnd = minOf(r, 26.dp), bottomEnd = 4.dp, bottomStart = minOf(r, 26.dp)) else RoundedCornerShape(r)

/** A card's edge: Arcade's lit line from cyan to pink, Glass's light on the rim, else the look's own line. */
fun Look.rimBrush(): Brush = rim?.let { Brush.linearGradient(it) } ?: SolidColor(fx?.edge ?: line)

/** The edge drawn on a card (`lit`: in the look's light, for the one that's on). */
fun Modifier.rim(l: Look, shape: Shape, lit: Boolean = false): Modifier =
    if (lit) border(2.dp, l.accent, shape) else border(if (l.rim != null) 2.dp else 1.dp, l.rimBrush(), shape)

/** The second color (icons, plus and minus): Arcade's cyan, Glass's peach. */
val Look.lit2: Color get() = second ?: accent

/** One of Hearth's own looks (Arcade, Glass, Solid), not a layout's own colors. Their type also stands a little taller. */
val Look.hearth: Boolean get() = font != null

/** What's inside a panel (a tile on it): a step up from the panel itself. */
val Look.card: Color get() = if (cut) panel else fx?.glass ?: panel

/** Hearth's own type, the same as on the PC (null: the stereo's). */
fun Look.family(): FontFamily? = when (font) { "chakra" -> CHAKRA; "inter" -> INTER; else -> null }

private val CHAKRA by lazy { FontFamily(Font(R.font.chakra_petch_regular, FontWeight.Normal), Font(R.font.chakra_petch_medium, FontWeight.Medium), Font(R.font.chakra_petch_semibold, FontWeight.SemiBold), Font(R.font.chakra_petch_bold, FontWeight.Bold)) }
private val INTER by lazy { FontFamily(Font(R.font.inter_regular, FontWeight.Normal), Font(R.font.inter_medium, FontWeight.Medium), Font(R.font.inter_semibold, FontWeight.SemiBold), Font(R.font.inter_bold, FontWeight.Bold)) }

/** Arcade's slanted light behind everything: the same streaks every time (nothing moves, nothing busy at rest). */
fun DrawScope.arcadeRays(pink: Color, cyan: Color) {
    val r = Random(4); val w = size.width; val h = size.height; val k = w / 1200f
    repeat(22) {
        val x = r.nextFloat() * (w + 800f * k) - 300f * k
        val q = listOf(10f, 10f, 16f, 60f, 110f)[r.nextInt(5)] * k
        val c = if (r.nextInt(3) < 2) pink else cyan
        val p = Path().apply { moveTo(x, 0f); lineTo(x - h * 0.8f, h); lineTo(x - h * 0.8f + q, h); lineTo(x + q, 0f); close() }
        drawPath(p, c.copy(alpha = if (q < 20f * k) 0.6f else 0.18f))
    }
    drawRect(Brush.verticalGradient(listOf(Color(0xFF090713), Color(0xCC0B0816), Color(0x400B0816))), Offset.Zero, Size(w, h))
}

/** Glass's four soft colors behind everything (what the see-through panels are over). */
fun DrawScope.glassSpots() {
    val w = size.width; val h = size.height
    fun spot(x: Float, y: Float, r: Float, c: Long) = drawRect(Brush.radialGradient(listOf(Color(c), Color(c).copy(alpha = 0f)), Offset(w * x, h * y), maxOf(w, h) * r))
    spot(0.24f, 0.10f, 0.42f, 0xFF2D7BF0); spot(0.88f, 0.14f, 0.38f, 0xFFD9822E); spot(0.12f, 0.74f, 0.44f, 0xFFD8325F); spot(0.76f, 0.84f, 0.48f, 0xFF5A34D8)
}
