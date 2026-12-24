package dev.hearthos.truck.data

/**
 * The new look's style choices (docs/mockups/hearth-truck-new-look; the owner, Dec 11, 2026: "give me a menu i can
 * switch styles in the setting ... Give me the ability to change the colors as well"): the main screen's Layout, the
 * Bottom bar, and the Colors, each picked on its own in Settings › Style and Quick settings. Plain Kotlin (no Android),
 * so the unit tests check it.
 */
enum class Layout(val id: String, val label: String, val about: String, /** its own colors (a look id) */ val palette: String, /** its own bar */ val bar: String, /** built yet (the menu only offers built ones) */ val built: Boolean = true, /** its name in Settings › Look */ val short: String = label, /** marked NEW in Settings › Look (the Dec 12 six) */ val isNew: Boolean = false) {
    // Hearth's own home (docs/mockups/hearth-match; the owner, Dec 24), the same parts as on the PC
    Hearth("hearth", "Hearth", "Stereo, Maps or Music on top, speed, the truck and its readings, eight tiles", "arcade", "hearth"),
    Drive("drive", "Drive (classic)", "Live Maps or Music on top, speed, the truck, readings, warnings, tiles", "aurora", "one", short = "Drive"),
    MapFirst("map", "Map first", "The map takes two thirds, a slim gauge strip, tiles in a drawer", "aurora", "one"),
    Cockpit("cockpit", "Cockpit", "The truck on the road, a big speed ring, Maps and Music as small cards", "carbon", "one"),
    Cards("cards", "Cards", "Cards you arrange yourself", "daylight", "one"),
    Night("night", "Night", "Next turn, huge speed, only warnings", "hud", "one"),
    Orbit("orbit", "Orbit", "A round watch face with everything around it", "orbit", "curved"),
    Rail("rail", "Rail", "Side rails, graphite and lime", "rail", "side"),
    Lanes("lanes", "Lanes", "Bands like a magazine page, on paper", "lanes", "knobs"),
    Outrun("outrun", "Outrun", "80s synth on a glowing screen", "outrun", "pill"),
    Rugged("rugged", "Rugged", "A brushed-metal panel with needles", "rugged", "slim"),
    // the six more (docs/mockups/hearth-truck-more-layouts; the owner, Dec 12: "that's fine, add them all")
    TowHaul("towhaul", "Tow & haul", "The rig from above with every tire, transmission temperature huge, towing range", "towhaul", "keys", isNew = true),
    Calm("calm", "Calm", "Text first on warm paper: one big speed, seven plain sentences", "calm", "tabs", isNew = true),
    CoPilot("copilot", "Co-pilot", "Split like the cab: the driver's half and the passenger's half", "copilot", "corners", isNew = true),
    Tiles("tiles", "Tiles", "Phone-style widgets and app icons you move and resize", "tiles", "dock", isNew = true),
    Glass("glass", "Glass", "Hearth's glass look with the 3D truck as the hero", "frost", "glass", isNew = true),
    Trail("trail", "Trail", "A topographic map with compass, altitude and grade", "trail", "hvac", isNew = true);

    companion object {
        fun of(id: String?): Layout = entries.firstOrNull { it.id == id } ?: Drive
    }
}

/** Settings › Look's order of the layouts (the mockup's: the ten from Dec 11, then the six new). */
val LOOK_LAYOUTS: List<Layout> = listOf(
    Layout.Hearth,
    Layout.Drive, Layout.MapFirst, Layout.Cockpit, Layout.Night, Layout.Cards, Layout.Orbit, Layout.Rail, Layout.Lanes, Layout.Outrun, Layout.Rugged,
    Layout.TowHaul, Layout.Calm, Layout.CoPilot, Layout.Tiles, Layout.Glass, Layout.Trail,
)

/** Settings › Look's filters over the layouts: All, New, Night-friendly (a dark page of its own). */
enum class LayoutFilter(val words: String) { All("All"), New("New"), Night("Night-friendly") }

/** The layouts a filter shows; `light` tells whether a layout's own colors are a light page. */
fun filterLayouts(f: LayoutFilter, light: (Layout) -> Boolean): List<Layout> = when (f) {
    LayoutFilter.All -> LOOK_LAYOUTS
    LayoutFilter.New -> LOOK_LAYOUTS.filter { it.isNew }
    LayoutFilter.Night -> LOOK_LAYOUTS.filter { !light(it) }
}

/**
 * The bar along the bottom (the stereo's button bar and climate bar folded into one). `pick` and `tag` are its name and
 * line in Settings › Look; `height` is how tall it is in the mockups' units (the bar over other apps is that tall).
 */
enum class BarStyle(val id: String, val label: String, val about: String, val built: Boolean = true, val pick: String = label, val tag: String = "", val height: Int = 0, val isNew: Boolean = false) {
    Hearth("hearth", "Hearth", "Hearth's own bar: the flame, Home, Back, Apps, Search, Quick and the clock, with the climate under it", tag = "like your PC", height = 286),
    One("one", "One bar", "Home, Back, Apps, the climate and volume in one bar", tag = "Dec 11"),
    Curved("curved", "Curved", "Icons curving up around a big Home; the climate fans out", tag = "raised Home"),
    Side("side", "Side", "The climate stands up the right edge", pick = "Side rails", tag = "climate on the side"),
    Knobs("knobs", "Knobs", "Temperature knobs at each end", tag = "temperature dials"),
    Pill("pill", "Pill", "A floating pill with a climate tab you swipe up", pick = "Pill + climate tab", tag = "floating"),
    Slim("slim", "Slim", "Slim while driving, big when touched", tag = "thin while driving"),
    // the six more (docs/mockups/hearth-truck-more-layouts)
    Keys("keys", "Hard keys", "Raised keys with lights and a volume knob with the clock", tag = "new · keys and a knob", height = 250, isNew = true),
    Tabs("tabs", "Tab bar", "Seven tabs under a thin status line; Climate slides the climate up", tag = "new · seven tabs", height = 180, isNew = true),
    Corners("corners", "Split corners", "Two floating pieces: going places on the left, climate on the right", tag = "new · map between", height = 150, isNew = true),
    Dock("dock", "Icon dock", "A floating dock of app icons, a dot under the open ones", tag = "new · app icons", height = 170, isNew = true),
    Glass("glass", "Glass", "Frosted glass with what's playing built in", tag = "new · player inside", height = 170, isNew = true),
    Hvac("hvac", "HVAC strip", "Climate first: the temperatures big at each end", tag = "new · climate first", height = 230, isNew = true);

    companion object {
        /** "auto" (or anything unknown) is the layout's own bar. */
        fun of(id: String?, layout: Layout): BarStyle = entries.firstOrNull { it.id == id } ?: entries.first { it.id == layout.bar }
    }
}

/** What every bar has one tap away (each bar's own test checks its keys against this). */
val BAR_KEYS: Map<BarStyle, List<String>> = mapOf(
    // the stock Chevy screen: hold Home, or Stereo in the switch right before Maps
    BarStyle.Hearth to listOf("apps", "home", "back", "stock", "maps", "search", "quick", "clock", "driver", "defrost", "mode", "fan", "ac", "passenger"),
    BarStyle.Keys to listOf("home", "back", "apps", "stock", "maps", "music", "driver", "fan", "mode", "defrost", "passenger", "volume", "clock"),
    BarStyle.Tabs to listOf("back", "home", "stock", "maps", "music", "climate", "apps", "volume", "clock"),
    BarStyle.Corners to listOf("back", "home", "apps", "stock", "maps", "music", "climate", "volume", "clock"),
    BarStyle.Dock to listOf("back", "home", "apps", "stock", "maps", "music", "climate", "volume", "clock"),
    BarStyle.Glass to listOf("back", "home", "apps", "music", "stock", "maps", "climate", "volume", "clock"),
    BarStyle.Hvac to listOf("driver", "home", "back", "apps", "stock", "maps", "music", "clock", "fan", "mode", "ac", "recirc", "rdefrost", "defrost", "volume", "passenger"),
)

/**
 * Hearth's look, on every layout (Settings › Personalization › Look), the same choices as on the PC. `palette`: the look
 * it's drawn in (null: each layout keeps its own colors, as before Dec 24).
 */
enum class HearthLook(val id: String, val label: String, val palette: String?) {
    Arcade("arcade", "Arcade", "arcade"), Glass("glass", "Glass", "hearthglass"), Solid("solid", "Solid", "hearthsolid"), Own("own", "Each layout's own", null);
    companion object { fun of(id: String?): HearthLook = entries.firstOrNull { it.id == id } ?: Arcade }
}

/** The style he had before Hearth's look came (Dec 24), kept so one tap brings it back: layout, bar, colors. */
data class StyleBefore(val layout: String, val bar: String, val colors: String) {
    fun encode() = listOf(layout, bar, colors).joinToString("\n")
    companion object { fun parse(s: String): StyleBefore? = s.split("\n").takeIf { it.size == 3 && it[0].isNotBlank() }?.let { StyleBefore(it[0], it[1], it[2]) } }
}

/** Search asked for from the bar (also over other apps): Quick opens with its search box ready to type in. */
object QuickSearch { val ask = kotlinx.coroutines.flow.MutableStateFlow(false) }

/** The eight ready-made accents in Settings › Look (the mockup's), then Your own…. */
val ACCENTS: List<Pair<String, Int>> = listOf(
    "Ember" to 0xFFFF8A3D.toInt(), "Ice blue" to 0xFF5FD0FF.toInt(), "Amber" to 0xFFFFB000.toInt(), "Red" to 0xFFE0322B.toInt(),
    "Lime" to 0xFF7CC22E.toInt(), "Violet" to 0xFF9B7BFF.toInt(), "Butter" to 0xFFFFD166.toInt(), "Bone" to 0xFFE8E4D0.toInt(),
)

/** Settings › Look › Background: always dark, always light, or the layout's own by day and dark at night. */
enum class BgMode(val id: String, val words: String) {
    Dark("dark", "Dark"), Light("light", "Light"), DayNight("daynight", "Day & night");
    companion object { fun of(id: String?) = entries.firstOrNull { it.id == id } ?: DayNight }
}

/** Settings › Look › Text: A, A+, A++ (how much bigger every page's words are). */
enum class TextSize(val id: String, val words: String, val scale: Float) {
    Normal("a", "A", 1f), Bigger("a+", "A+", 1.12f), Biggest("a++", "A++", 1.25f);
    companion object { fun of(id: String?) = entries.firstOrNull { it.id == id } ?: Normal }
}

/** Whether the page is drawn dark: Dark always, Light never, Day & night the layout's own by day and dark after sunset. */
fun drawDark(mode: BgMode, ownIsLight: Boolean, night: Boolean): Boolean = when (mode) {
    BgMode.Dark -> true
    BgMode.Light -> false
    BgMode.DayNight -> !ownIsLight || night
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
    /** One of Settings › Look's accents over the layout's own colors (only the lit color changes). */
    data class Accent(val argb: Int) : ColorChoice()

    fun encode(): String = when (this) {
        Style -> ""
        is Accent -> "accent:" + hexOf(argb)
        is Preset -> "preset:$id"
        is Custom -> "custom:$base|" + colors.toList().joinToString("|") { hexOf(it) }
    }

    companion object {
        /** A saved value as a choice; anything it can't read is the layout's own colors (and the file is left alone). */
        fun parse(s: String?): ColorChoice {
            val v = s?.trim().orEmpty()
            if (v.startsWith("preset:") && v.length > 7) return Preset(v.removePrefix("preset:"))
            if (v.startsWith("accent:")) parseHex(v.removePrefix("accent:"))?.let { return Accent(it or (0xFF shl 24)) }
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
val CARD_IDS = listOf("maps", "speed", "music", "truck", "engine", "fuel", "warnings", "pc", "trip", "codes", "towing", "laptop", "claude", "switches", "climate", "tires", "battery", "clock", "upkeep", "theater")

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
