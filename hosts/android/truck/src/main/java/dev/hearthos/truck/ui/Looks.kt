package dev.hearthos.truck.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance

/**
 * Hearth OS's looks (Mantel's, from hearth-os hosts/linux/desktop/theme/palettes.json, the dark side of each), so
 * the truck matches the PC. `radius` is a card's corners; `chamfer` cuts the corners (Gaming).
 */
data class Look(
    val id: String,
    val label: String,
    val bg: Color, val bg2: Color, val panel: Color, val panel2: Color, val panel3: Color, val line: Color,
    val text: Color, val muted: Color, val danger: Color, val ember: Color, val flame: Color, val ink: Color,
    val radius: Int = 16,
    val chamfer: Boolean = false,
    /** The futuristic looks (docs/mockups/hearth-truck-future): glow, glass and their own Drive screen. */
    val fx: Fx? = null,
    /** Your own warning color (Settings › Style › Colors), over the look's. */
    val warnOverride: Color? = null,
    /** Hearth's own looks (HearthLooks.kt): cut corners, a second color, the lit edge of a card, Hearth's type. */
    val cut: Boolean = false, val second: Color? = null, val rim: List<Color>? = null, val font: String? = null,
) {
    val soft: Color get() = Color((muted.red + text.red) / 2f, (muted.green + text.green) / 2f, (muted.blue + text.blue) / 2f)
    val good: Color get() = fx?.good ?: Color(0xFF7FD69B)
    val warn: Color get() = warnOverride ?: fx?.warn ?: Color(0xFFF0C06A)
    /** The new look's lit color (lit buttons, the speed arc, the bar's on state). */
    val accent: Color get() = fx?.glow2 ?: ember
    /** Whether it's a light look (dark text on a light page). */
    val light: Boolean get() = fx?.light == true || bg.luminance() > 0.5f
}

/**
 * A futuristic look's extras: the speed ring's light (glow → glow2), the RPM ring (rpmA → rpmB), the dim tracks and
 * ticks, the background (top, middle, bottom and a halo behind the dial), glass cards, and touches of its own: a grid,
 * a synthwave floor, carbon fiber, monospace HUD numbers, italic racing numbers.
 */
data class Fx(
    val glow: Color, val glow2: Color, val rpmA: Color, val rpmB: Color,
    val good: Color, val warn: Color, val track: Color, val tick: Color,
    val bgTop: Color, val bgMid: Color, val bgBot: Color, val halo: Color,
    val glass: Color, val edge: Color, val grid: Color? = null,
    val synthFloor: Boolean = false, val carbon: Boolean = false, val mono: Boolean = false, val italic: Boolean = false,
    val light: Boolean = false,
    /** Hearth's looks behind everything: Arcade's slanted light, Glass's colors. */
    val rays: Boolean = false, val spots: Boolean = false,
)

private fun a(hex: String, alpha: Float) = c(hex).copy(alpha = alpha)

private fun future(id: String, label: String, text: String, muted: String, fx: Fx, radius: Int = 22) = Look(
    id, label, fx.bgBot, fx.bgMid, fx.glass, fx.glass, fx.track, fx.edge, c(text), c(muted), c("#ff5d7a"), fx.glow, fx.glow2,
    if (fx.light) c("#ffffff") else c("#02040c"), radius = radius, fx = fx,
)

/** The six futuristic looks, in the mockups' order (boards 1 and 6–10). */
val FUTURE_LOOKS: List<Look> by lazy {
    listOf(
        future("aurora", "Aurora", "#eaf2ff", "#7d8ac4", Fx(c("#2fb7ff"), c("#6fe8ff"), c("#9b8cff"), c("#ff5d7a"), c("#5cf2b0"), c("#ff8a3d"),
            a("#6fe8ff", .10f), a("#a0beff", .35f), c("#0a1030"), c("#070b22"), c("#050818"), a("#3c5aff", .30f), a("#8296ff", .09f), a("#8caaff", .22f), a("#6fe8ff", .05f))),
        future("daylight", "Daylight glass", "#0b1b3f", "#6b789c", Fx(c("#00b3c7"), c("#0a7cff"), c("#6a4cff"), c("#ff3b5c"), c("#00a86b"), c("#e0731f"),
            a("#0a3ca0", .10f), a("#142a5a", .30f), c("#e6eefc"), c("#d3e0f6"), c("#b9cbee"), a("#ffffff", .9f), a("#ffffff", .60f), a("#284688", .18f), a("#0a3ca0", .06f), light = true)),
        future("synth", "Synth horizon", "#fff1fb", "#a77fd0", Fx(c("#ff9a3c"), c("#ff4fd8"), c("#7a5cff"), c("#ffe14d"), c("#3dffd0"), c("#ffb000"),
            a("#ff4fd8", .12f), a("#ffb4f0", .30f), c("#1a0633"), c("#3a0a4f"), c("#12031f"), a("#ff50c8", .25f), a("#782aa0", .22f), a("#ff78e6", .28f), synthFloor = true)),
        future("carbon", "Carbon & ember", "#ffffff", "#a8968a", Fx(c("#ffb347"), c("#ff7a1a"), c("#ffd2a1"), c("#ff2d2d"), c("#7dff9a"), c("#ff7a1a"),
            a("#ff7a1a", .12f), a("#ffdcbe", .25f), c("#161616"), c("#121212"), c("#0c0c0c"), a("#ff6e1e", .16f), a("#28201a", .75f), a("#ff9650", .22f), carbon = true, italic = true), radius = 12),
        future("hud", "Night HUD", "#c8ffd9", "#3f8f5c", Fx(c("#21c86a"), c("#39ff8a"), c("#ffb000"), c("#ff4d3d"), c("#39ff8a"), c("#ffb000"),
            a("#39ff8a", .10f), a("#39ff8a", .35f), c("#03100a"), c("#020a05"), c("#010603"), a("#145028", .35f), a("#001e0c", .35f), a("#39ff8a", .35f), mono = true), radius = 4),
        future("chrome", "Liquid chrome", "#f4f7ff", "#9aa3c6", Fx(c("#52e0ff"), c("#7b8cff"), c("#ff8ad8"), c("#ff5d7a"), c("#2bd9a0"), c("#ff9a5c"),
            a("#dce6ff", .14f), a("#e6ebff", .35f), c("#3a3f6e"), c("#4a4f8a"), c("#2a2f55"), a("#b4a0ff", .30f), a("#ffffff", .14f), a("#e6ebff", .35f)), radius = 30),
    )
}

private fun c(hex: String) = Color(android.graphics.Color.parseColor(hex))

private fun black(id: String, label: String, ember: String, flame: String) = Look(id, label, c("#050505"), c("#0b0b0b"), c("#111111"), c("#191919"), c("#232323"), c("#2c2c2c"),
    c("#f2f2f2"), c("#a3a3a3"), c("#ff5d5d"), c(ember), c(flame), c("#000000"), radius = 10)

/**
 * The new look's five styles' own colors (docs/mockups/hearth-truck-new-look, more2.html): Orbit, Rail, Lanes, Outrun,
 * Rugged. Also offered as color presets, beside the 17 looks from before.
 */
val STYLE_LOOKS: List<Look> by lazy {
    listOf(
        future("orbit", "Orbit", "#dfe6f0", "#8a93a8", Fx(c("#19e3c4"), c("#19e3c4"), c("#ff6b2c"), c("#ff6b2c"), c("#19e3c4"), c("#ff6b2c"),
            a("#c9d1dc", .12f), a("#c9d1dc", .35f), c("#1a2440"), c("#0d1222"), c("#070a14"), a("#19e3c4", .06f), a("#1e2a46", .85f), a("#c9d1dc", .25f)), radius = 40),
        future("rail", "Rail", "#f2f2f0", "#8b8f96", Fx(c("#c6ff3d"), c("#c6ff3d"), c("#c6ff3d"), c("#ff4d3d"), c("#c6ff3d"), c("#ffb000"),
            c("#26282c"), c("#3a3d42"), c("#121315"), c("#121315"), c("#121315"), a("#000000", 0f), c("#1b1d21"), c("#2a2d32")), radius = 8),
        future("lanes", "Lanes", "#111111", "#6b665c", Fx(c("#e63b2e"), c("#e63b2e"), c("#111111"), c("#e63b2e"), c("#1d7a3a"), c("#e63b2e"),
            a("#111111", .12f), a("#111111", .35f), c("#f3efe6"), c("#f3efe6"), c("#f3efe6"), a("#000000", 0f), c("#e9e4d9"), c("#111111"), light = true), radius = 16),
        future("outrun", "Outrun", "#ffd9f4", "#b07fa6", Fx(c("#2de2ff"), c("#ff2ea6"), c("#2de2ff"), c("#ff2ea6"), c("#2de2ff"), c("#ffe14d"),
            a("#2de2ff", .14f), a("#2de2ff", .35f), c("#07010f"), c("#07010f"), c("#07010f"), a("#ff2ea6", .08f), a("#07010f", .75f), c("#2de2ff"), mono = true), radius = 0),
        future("rugged", "Rugged", "#f1e8d0", "#a8a08a", Fx(c("#ff7b00"), c("#ff7b00"), c("#ff7b00"), c("#d42a1e"), c("#1fbf4c"), c("#ff7b00"),
            c("#3b3e43"), c("#55585d"), c("#3b3e43"), c("#2b2d30"), c("#232528"), a("#000000", 0f), c("#1d1f22"), c("#55585d")), radius = 16),
        // the six more (docs/mockups/hearth-truck-more-layouts): Tow & haul, Calm, Co-pilot, Tiles, Glass, Trail
        future("towhaul", "Tow & haul", "#ece8df", "#9a968c", Fx(c("#ffb000"), c("#ffb000"), c("#ffb000"), c("#ff5a36"), c("#8bd450"), c("#ff5a36"),
            c("#34363b"), c("#45484e"), c("#16171a"), c("#16171a"), c("#16171a"), a("#000000", 0f), c("#202226"), c("#2e3035")), radius = 14),
        future("calm", "Calm", "#2a2824", "#8b8478", Fx(c("#3d7a5f"), c("#3d7a5f"), c("#3d7a5f"), c("#c0392b"), c("#3d7a5f"), c("#c0392b"),
            a("#2a2824", .10f), a("#2a2824", .30f), c("#f4f1ea"), c("#f4f1ea"), c("#f4f1ea"), a("#000000", 0f), c("#ebe6db"), c("#d9d3c6"), light = true), radius = 36),
        future("copilot", "Co-pilot", "#eef1f7", "#93a0b8", Fx(c("#7fb2ff"), c("#ff8a3d"), c("#e3a3ff"), c("#ff5d7a"), c("#5cd68a"), c("#ffb000"),
            a("#ffffff", .10f), a("#ffffff", .30f), c("#0f1828"), c("#0d1522"), c("#0b111d"), a("#000000", 0f), a("#ffffff", .06f), a("#ffffff", .09f)), radius = 22),
        future("tiles", "Tiles", "#1d1d2b", "#6b6b80", Fx(c("#0a84ff"), c("#0a84ff"), c("#ff9f0a"), c("#ff375f"), c("#34c759"), c("#ff9500"),
            a("#1d1d2b", .12f), a("#1d1d2b", .30f), c("#7ec8f8"), c("#8f8cf2"), c("#d78bd8"), a("#000000", 0f), a("#ffffff", .62f), a("#ffffff", .45f), light = true), radius = 52),
        future("frost", "Glass", "#ffffff", "#aab4c8", Fx(c("#7fd8ff"), c("#7fd8ff"), c("#ff8a3d"), c("#ff3d7f"), c("#5cf2b0"), c("#ffb000"),
            a("#ffffff", .20f), a("#ffffff", .35f), c("#0e2238"), c("#141a34"), c("#1a1030"), a("#c2547a", .30f), a("#ffffff", .12f), a("#ffffff", .28f)), radius = 36),
        future("trail", "Trail", "#e8e4d0", "#a6a68a", Fx(c("#ff7a1a"), c("#ff7a1a"), c("#ff7a1a"), c("#ff4d3d"), c("#8bd450"), c("#ffb000"),
            a("#e8e4d0", .12f), a("#e8e4d0", .35f), c("#1e2419"), c("#1e2419"), c("#1e2419"), a("#000000", 0f), a("#12160f", .88f), c("#3a4630")), radius = 10),
    )
}

val LOOKS: List<Look> by lazy {
    HEARTH_LOOKS + FUTURE_LOOKS + STYLE_LOOKS + listOf(
        Look("hearth", "Hearth", c("#0f0b09"), c("#17110e"), c("#1c1512"), c("#261d18"), c("#33271f"), c("#3b2e26"), c("#f4ece3"), c("#a69484"), c("#ff5d5d"), c("#ff8a3d"), c("#ffd166"), c("#2a1206"), radius = 16),
        Look("cabin", "Cabin", c("#130c08"), c("#1b120c"), c("#24170f"), c("#2f1f14"), c("#3d2819"), c("#4a321f"), c("#f6e8d6"), c("#b49a7e"), c("#ff6a5a"), c("#ff9440"), c("#ffc46b"), c("#2a1206"), radius = 12),
        Look("steam", "Steam-style", c("#171a21"), c("#1b2838"), c("#1e2633"), c("#24303f"), c("#2a475e"), c("#32404f"), c("#dce5ed"), c("#8f98a0"), c("#e5484d"), c("#1a9fff"), c("#66c0f4"), c("#06121d"), radius = 4),
        Look("gaming", "Gaming", c("#07090d"), c("#0b0f16"), c("#0d131c"), c("#121a26"), c("#1a2433"), c("#1f3a4a"), c("#e8fbff"), c("#7f97a8"), c("#ff4d6d"), c("#22e4ff"), c("#ff3dc8"), c("#021014"), radius = 3, chamfer = true),
        Look("glass", "Glass", c("#0a1020"), c("#0e1630"), c("#1b2440"), c("#232e50"), c("#2e3a60"), c("#3c4a72"), c("#f2f6ff"), c("#a6b1cc"), c("#ff6b81"), c("#5cf2c0"), c("#b8f7e4"), c("#04261c"), radius = 18),
        Look("synthwave", "Synthwave", c("#120621"), c("#1a0a2e"), c("#1d0b33"), c("#27103f"), c("#36175a"), c("#4b1f73"), c("#ffe9fb"), c("#b593c4"), c("#ff4f6d"), c("#ff3fa4"), c("#29e3ff"), c("#2a0418"), radius = 8),
        Look("zen", "Zen", c("#1b1a18"), c("#22211e"), c("#262522"), c("#2e2d29"), c("#3a3833"), c("#3f3d37"), c("#ebe7df"), c("#9c978c"), c("#e06c5a"), c("#8fb39a"), c("#c9d8b6"), c("#18211b"), radius = 10),
        black("black-red", "Black & Red", "#ff2a2a", "#ff8080"),
        black("black-green", "Black & Green", "#2bd94a", "#a6ff8f"),
        black("black-yellow", "Black & Yellow", "#ffd400", "#fff27a"),
        black("hazard", "Hazard", "#ff2a2a", "#ffd400"),
    )
}

fun lookFor(id: String): Look = LOOKS.firstOrNull { it.id == id } ?: LOOKS.first { it.id == "hearth" }

val LocalLook = staticCompositionLocalOf { lookFor("hearth") }
