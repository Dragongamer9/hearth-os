package dev.hearthos.truck.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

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
) {
    val soft: Color get() = Color((muted.red + text.red) / 2f, (muted.green + text.green) / 2f, (muted.blue + text.blue) / 2f)
    val good: Color get() = Color(0xFF7FD69B)
    val warn: Color get() = Color(0xFFF0C06A)
}

private fun c(hex: String) = Color(android.graphics.Color.parseColor(hex))

private fun black(id: String, label: String, ember: String, flame: String) = Look(id, label, c("#050505"), c("#0b0b0b"), c("#111111"), c("#191919"), c("#232323"), c("#2c2c2c"),
    c("#f2f2f2"), c("#a3a3a3"), c("#ff5d5d"), c(ember), c(flame), c("#000000"), radius = 10)

val LOOKS: List<Look> by lazy {
    listOf(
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

fun lookFor(id: String): Look = LOOKS.firstOrNull { it.id == id } ?: LOOKS.first()

val LocalLook = staticCompositionLocalOf { LOOKS.first() }
