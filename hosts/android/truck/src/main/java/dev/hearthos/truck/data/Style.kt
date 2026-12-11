package dev.hearthos.truck.data

/**
 * The new look's style choices (docs/mockups/hearth-truck-new-look; the owner, Dec 11, 2026: "give me a menu i can
 * switch styles in the setting ... Give me the ability to change the colors as well"): the main screen's Layout, the
 * Bottom bar, and the Colors, each picked on its own in Settings › Style and Quick settings. Plain Kotlin (no Android),
 * so the unit tests check it.
 */
enum class Layout(val id: String, val label: String, val about: String, /** its own colors (a look id) */ val palette: String, /** its own bar */ val bar: String, /** built yet (the menu only offers built ones) */ val built: Boolean = true) {
    Drive("drive", "Drive (classic)", "Live Maps or Music on top, speed, the truck, readings, warnings, tiles", "aurora", "one"),
    MapFirst("map", "Map first", "The map takes two thirds, a slim gauge strip, tiles in a drawer", "aurora", "one"),
    Cockpit("cockpit", "Cockpit", "The truck on the road, a big speed ring, Maps and Music as small cards", "carbon", "one"),
    Cards("cards", "Cards", "Cards you arrange yourself", "daylight", "one"),
    Night("night", "Night", "Next turn, huge speed, only warnings", "hud", "one"),
    Orbit("orbit", "Orbit", "A round watch face with everything around it", "orbit", "curved"),
    Rail("rail", "Rail", "Side rails, graphite and lime", "rail", "side"),
    Lanes("lanes", "Lanes", "Bands like a magazine page, on paper", "lanes", "knobs"),
    Outrun("outrun", "Outrun", "80s synth on a glowing screen", "outrun", "pill"),
    Rugged("rugged", "Rugged", "A brushed-metal panel with needles", "rugged", "slim");

    companion object {
        fun of(id: String?): Layout = entries.firstOrNull { it.id == id } ?: Drive
    }
}

/** The bar along the bottom (the stereo's button bar and climate bar folded into one). */
enum class BarStyle(val id: String, val label: String, val about: String, val built: Boolean = true) {
    One("one", "One bar", "Home, Back, Apps, the climate and volume in one bar"),
    Curved("curved", "Curved", "Icons curving up around a big Home; the climate fans out"),
    Side("side", "Side", "The climate stands up the right edge"),
    Knobs("knobs", "Knobs", "Temperature knobs at each end"),
    Pill("pill", "Pill", "A floating pill with a climate tab you swipe up"),
    Slim("slim", "Slim", "Slim while driving, big when touched");

    companion object {
        /** "auto" (or anything unknown) is the layout's own bar. */
        fun of(id: String?, layout: Layout): BarStyle = entries.firstOrNull { it.id == id } ?: entries.first { it.id == layout.bar }
    }
}

/** The five colors you can change (ARGB ints). */
data class Colors5(val accent: Int, val background: Int, val surface: Int, val text: Int, val warning: Int) {
    fun toList() = listOf(accent, background, surface, text, warning)
    fun with(which: Int, argb: Int): Colors5 = when (which) {
        0 -> copy(accent = argb); 1 -> copy(background = argb); 2 -> copy(surface = argb); 3 -> copy(text = argb); else -> copy(warning = argb)
    }

    companion object {
        val NAMES = listOf("Accent", "Background", "Cards", "Text", "Warning")
        fun of(l: List<Int>) = Colors5(l[0], l[1], l[2], l[3], l[4])
    }
}

/**
 * What the colors are: the layout's own (""), a preset ("preset:aurora", any look id), or your own
 * ("custom:<preset it started from>|#accent|#background|#cards|#text|#warning").
 */
sealed class ColorChoice {
    object Style : ColorChoice()
    data class Preset(val id: String) : ColorChoice()
    data class Custom(val base: String, val colors: Colors5) : ColorChoice()

    fun encode(): String = when (this) {
        Style -> ""
        is Preset -> "preset:$id"
        is Custom -> "custom:$base|" + colors.toList().joinToString("|") { hexOf(it) }
    }

    companion object {
        /** A saved value as a choice; anything it can't read is the layout's own colors (and the file is left alone). */
        fun parse(s: String?): ColorChoice {
            val v = s?.trim().orEmpty()
            if (v.startsWith("preset:") && v.length > 7) return Preset(v.removePrefix("preset:"))
            if (v.startsWith("custom:")) {
                val parts = v.removePrefix("custom:").split("|")
                if (parts.size == 6) {
                    val cs = parts.drop(1).map { parseHex(it) }
                    if (cs.all { it != null }) return Custom(parts[0], Colors5.of(cs.map { it!! }))
                }
            }
            return Style
        }
    }
}

/** "#RGB", "#RRGGBB" or "#AARRGGBB" (the # is optional, any case) as an opaque or given-alpha ARGB int; null if it isn't one. */
fun parseHex(s: String?): Int? {
    val h = s?.trim()?.removePrefix("#") ?: return null
    if (h.isEmpty() || h.any { it !in "0123456789abcdefABCDEF" }) return null
    return when (h.length) {
        3 -> (0xFF shl 24) or h.map { c -> c.toString().repeat(2) }.joinToString("").toLong(16).toInt()
        6 -> (0xFF000000L or h.toLong(16)).toInt()
        8 -> h.toLong(16).toInt()
        else -> null
    }
}

/** An ARGB int as "#RRGGBB" (upper case). */
fun hexOf(argb: Int): String = "#%06X".format(argb and 0xFFFFFF)

/** Hue (0–360), saturation and value (0–1) to an opaque ARGB int (the color wheel). */
fun hsvToArgb(h: Float, s: Float, v: Float): Int {
    val hh = ((h % 360f) + 360f) % 360f / 60f
    val i = hh.toInt()
    val f = hh - i
    val p = v * (1 - s); val q = v * (1 - s * f); val t = v * (1 - s * (1 - f))
    val (r, g, b) = when (i) { 0 -> Triple(v, t, p); 1 -> Triple(q, v, p); 2 -> Triple(p, v, t); 3 -> Triple(p, q, v); 4 -> Triple(t, p, v); else -> Triple(v, p, q) }
    fun c(x: Float) = (x * 255f + 0.5f).toInt().coerceIn(0, 255)
    return (0xFF shl 24) or (c(r) shl 16) or (c(g) shl 8) or c(b)
}

/** An ARGB int's hue, saturation and value. */
fun argbToHsv(argb: Int): FloatArray {
    val r = (argb shr 16 and 0xFF) / 255f; val g = (argb shr 8 and 0xFF) / 255f; val b = (argb and 0xFF) / 255f
    val max = maxOf(r, g, b); val min = minOf(r, g, b); val d = max - min
    val h = when {
        d == 0f -> 0f
        max == r -> 60f * (((g - b) / d) % 6f)
        max == g -> 60f * ((b - r) / d + 2f)
        else -> 60f * ((r - g) / d + 4f)
    }.let { if (it < 0) it + 360f else it }
    return floatArrayOf(h, if (max == 0f) 0f else d / max, max)
}

/** One card on the Cards layout: which card, how wide (a third, half or the whole width), and whether it's tall. */
data class CardSpot(val id: String, val size: String = "half", val tall: Boolean = false) {
    /** Its width in sixths of the screen. */
    val units: Int get() = when (size) { "third" -> 2; "wide" -> 6; else -> 3 }
    fun encode(): String = "$id:$size" + if (tall) ":tall" else ""
}

/** Every card the Cards layout can hold (Add a card), in the mockup's order. */
val CARD_IDS = listOf("maps", "speed", "music", "truck", "engine", "fuel", "warnings", "pc", "trip", "codes", "towing", "laptop", "claude", "switches", "climate", "tires", "battery", "clock", "upkeep")

/** The cards as the mockup lays them out (and Reset puts them back). */
const val DEFAULT_CARDS = "maps:wide,speed:half,music:half,truck:half,engine:half,fuel:third,warnings:third,pc:third"

/** A saved card layout ("maps:wide,speed:half,…"; "" the usual one): unknown cards and repeats dropped, a bad size is half. */
fun parseCards(saved: String): List<CardSpot> {
    val src = saved.ifBlank { DEFAULT_CARDS }
    return src.split(",").mapNotNull { part ->
        val bits = part.trim().split(":")
        val id = bits[0]
        if (id !in CARD_IDS) null
        else CardSpot(id, bits.getOrNull(1)?.takeIf { it in listOf("third", "half", "wide") } ?: "half", bits.getOrNull(2) == "tall")
    }.distinctBy { it.id }
}

fun encodeCards(list: List<CardSpot>): String = list.joinToString(",") { it.encode() }

/** The cards packed into rows of six sixths, in order (a card that doesn't fit starts the next row). */
fun cardRows(list: List<CardSpot>): List<List<CardSpot>> {
    val rows = mutableListOf<MutableList<CardSpot>>()
    var used = 6
    for (c in list) {
        if (used + c.units > 6) { rows += mutableListOf<CardSpot>(); used = 0 }
        rows.last() += c; used += c.units
    }
    return rows
}
