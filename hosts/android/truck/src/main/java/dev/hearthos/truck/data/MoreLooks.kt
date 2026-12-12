package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/*
 * The six more layouts (docs/mockups/hearth-truck-more-layouts; the owner, Dec 12: "that's fine, add them all"):
 * what they show, worked out from real readings only. Plain Kotlin (no Android), so the unit tests check it.
 */

// ---------------------------------------------------------------- the stereo's GPS: heading, altitude, grade

/** One GPS fix: altitude (ft), heading (degrees, 0 = north), how many satellites it used (null: it doesn't say). */
data class GpsFix(val altFt: Double?, val headingDeg: Double?, val satellites: Int?, val at: Long)

/**
 * Grade from GPS altitude: how much the road rises over the last stretch driven (at least [minFt] of road, so the GPS's
 * own wobble doesn't read as a hill). Null until there's that much road with altitudes.
 */
class GradeMeter(private val minFt: Double = 600.0, private val keepFt: Double = 1500.0) {
    private data class P(val along: Double, val alt: Double)
    private val pts = ArrayDeque<P>()
    private var along = 0.0
    /** Feet climbed (rises of 15 ft or more, so the wobble doesn't add up). */
    var climbedFt = 0.0; private set
    private var low: Double? = null

    /** A new fix `movedFt` along the road from the last one, at `altFt`. Returns the grade in % (or null). */
    fun add(movedFt: Double, altFt: Double?): Double? {
        if (altFt == null) return grade()
        along += movedFt.coerceAtLeast(0.0)
        pts.addLast(P(along, altFt))
        while (pts.size > 2 && along - pts.first().along > keepFt) pts.removeFirst()
        val lo = low
        if (lo == null || altFt < lo) low = altFt
        else if (altFt - lo >= 15.0) { climbedFt += altFt - lo; low = altFt }
        return grade()
    }

    fun grade(): Double? {
        if (pts.size < 2) return null
        val a = pts.first(); val b = pts.last()
        val run = b.along - a.along
        if (run < minFt) return null
        return ((b.alt - a.alt) / run * 100.0).coerceIn(-40.0, 40.0)
    }

    fun resetClimb() { climbedFt = 0.0; low = null }
}

/** Feet between two places (lat, lon in degrees). */
fun feetBetween(a: Pair<Double, Double>, b: Pair<Double, Double>): Double {
    val r = 20_902_231.0 // the earth's radius in feet
    val dLat = (b.first - a.first) * PI / 180; val dLon = (b.second - a.second) * PI / 180
    val h = sin(dLat / 2) * sin(dLat / 2) + cos(a.first * PI / 180) * cos(b.first * PI / 180) * sin(dLon / 2) * sin(dLon / 2)
    return 2 * r * atan2(sqrt(h), sqrt(1 - h))
}

/** "N", "NE" … "NW" for a heading. */
fun compassPoint(deg: Double): String {
    val names = listOf("N", "NE", "E", "SE", "S", "SW", "W", "NW")
    return names[(((deg % 360 + 360) % 360 + 22.5) / 45).toInt() % 8]
}

/** The GPS as the Trail layout shows it (fed by TruckApp's location listener; the demo fills it for CI's pictures). */
object Gps {
    val fix = MutableStateFlow<GpsFix?>(null)
    val grade = MutableStateFlow<Double?>(null)
    /** Feet climbed since [climbSince] (ms; 0 until the first fix). */
    val climbed = MutableStateFlow(0.0)
    var climbSince = 0L; private set
    private val meter = GradeMeter()
    private var last: Pair<Double, Double>? = null
    private var lastHeading: Double? = null

    /** A location from the stereo's GPS: altitude in meters (null if none), bearing (null if none), mph, satellites. */
    fun take(place: Pair<Double, Double>, altM: Double?, bearing: Double?, mph: Double?, satellites: Int?, now: Long) {
        val moved = last?.let { feetBetween(it, place) } ?: 0.0
        last = place
        if (climbSince == 0L || !sameDay(climbSince, now)) { meter.resetClimb(); climbSince = now }
        // a heading only means something while moving; parked, the last one stays
        if (bearing != null && (mph ?: 0.0) >= 2.0) lastHeading = bearing
        val altFt = altM?.let { it * 3.28084 }
        grade.value = if ((mph ?: 0.0) < 2.0) grade.value else meter.add(moved, altFt)
        climbed.value = meter.climbedFt
        fix.value = GpsFix(altFt, lastHeading, satellites, now)
    }

    /** CI's pictures only (debug builds): the mockup's numbers. */
    fun demo(now: Long) {
        fix.value = GpsFix(1284.0, 312.0, 9, now); grade.value = 6.0; climbed.value = 1120.0; climbSince = now - 3_600_000
    }

    private fun sameDay(a: Long, b: Long): Boolean {
        val c = java.util.Calendar.getInstance()
        c.timeInMillis = a; val da = c.get(java.util.Calendar.DAY_OF_YEAR) to c.get(java.util.Calendar.YEAR)
        c.timeInMillis = b; return da == (c.get(java.util.Calendar.DAY_OF_YEAR) to c.get(java.util.Calendar.YEAR))
    }
}

// ---------------------------------------------------------------- towing

/** mpg while towing, from the trip log's own trips with a trailer (null until there's one with fuel used). */
fun towingMpg(trips: List<Trip>): Double? {
    val t = trips.filter { it.trailer.isNotEmpty() }
    val miles = t.sumOf { it.miles }; val gal = t.sumOf { it.gallons }
    return if (miles > 0.5 && gal > 0.01) miles / gal else null
}

/** What Hearth Truck can say about the trailer's own parts: there are no trailer sensors, so never a number. */
const val NO_TRAILER_SENSORS = "No trailer sensors"
const val NO_TRAILER_SENSORS_WHY = "Nothing on the truck reads the trailer's tires, its lights or the 7-pin's wiring, so Hearth Truck can't show them. Trailer tire sensors (a TPMS kit for the trailer) would need adding first."
const val BRAKE_GAIN_WHY = "The trailer brake gain lives in the truck's own brake controller, which doesn't share it with the stereo. Set it with the gain buttons on the dash; Hearth Truck won't pretend to."

/** The 7-pin's words: plugged in or not as the truck says, or not read. */
fun sevenPinWords(plugged: Boolean?): Pair<String, Boolean?> = when (plugged) {
    true -> "Connected" to true
    false -> "Not plugged in" to false
    null -> "— (not read)" to null
}

/** A reading only the OBD adapter's GM reads give (transmission temperature, oil pressure): its value, or why not. */
fun needsObd(v: Double?, unit: String): String = v?.let { "${it.roundToInt()} $unit" } ?: "— (needs the OBD adapter)"

// ---------------------------------------------------------------- Calm: plain sentences from real readings

/** Everything Calm says, read live (null: not read). */
data class CalmIn(
    val speedMph: Double?, val gear: String?, val rpm: Double?,
    val fuelPct: Double?, val rangeMi: Int?, val tankSet: Boolean,
    val turnWhat: String?, val turnDetail: String?,
    val title: String?, val artist: String?,
    val doorsKnown: Boolean, val open: List<String>, val tires: List<Double?>, val batteryV: Double?,
    val driverT: String, val passengerT: String, val fan: String, val air: String?, val climateRead: Boolean,
    val milesToday: Double, val minutesToday: Long, val mpgToday: Double?,
    val warnings: List<String>, val outsideF: Double?, val hour: Int, val weekday: String,
)

object Calm {
    fun headline(c: CalmIn): String {
        val part = when (c.hour) { in 5..11 -> "morning"; in 12..16 -> "afternoon"; in 17..20 -> "evening"; else -> "night" }
        val bits = mutableListOf("${c.weekday} $part")
        c.outsideF?.let { bits += "${it.roundToInt()} °F outside" }
        bits += if (c.warnings.isEmpty()) "all quiet" else "${c.warnings.size} thing${if (c.warnings.size == 1) "" else "s"} to see"
        return bits.joinToString(" · ")
    }

    fun speedUnder(c: CalmIn): String = listOfNotNull(c.gear?.let { gearWords(it) }, c.rpm?.let { "%,d rpm".format(it.roundToInt()) }).joinToString(" · ").ifEmpty { "Not read yet" }

    private fun gearWords(g: String): String = when (g.uppercase()) { "D" -> "in Drive"; "R" -> "in Reverse"; "N" -> "in Neutral"; "P" -> "in Park"; else -> "in $g" }

    /** The line under the speed: the first warning (red, at the top), or that nothing needs him. */
    fun status(c: CalmIn): String = c.warnings.firstOrNull() ?: "Nothing needs you right now."

    fun fuel(c: CalmIn): String = when {
        c.fuelPct == null -> "The fuel level isn't read yet."
        c.rangeMi != null -> "${c.fuelPct.roundToInt()} %, about ${"%,d".format(c.rangeMi)} miles left."
        !c.tankSet -> "${c.fuelPct.roundToInt()} %. Set the tank size for miles left."
        else -> "${c.fuelPct.roundToInt()} %. Miles left shows after a few miles of driving."
    }

    fun road(c: CalmIn): String = if (c.turnWhat.isNullOrBlank()) "No directions running." else listOfNotNull(c.turnWhat, c.turnDetail?.takeIf { it.isNotBlank() }).joinToString(". ").trimEnd('.') + "."

    fun music(c: CalmIn): String = if (c.title.isNullOrBlank()) "Nothing playing." else c.title + (c.artist?.takeIf { it.isNotBlank() }?.let { " — $it" } ?: "")

    fun truck(c: CalmIn): String {
        val bits = mutableListOf<String>()
        val tiresKnown = c.tires.any { it != null }
        val allGood = c.doorsKnown && c.open.isEmpty() && c.warnings.isEmpty()
        if (allGood) bits += "All good."
        bits += when { !c.doorsKnown -> "Doors not read yet."; c.open.isEmpty() -> "Doors shut."; else -> "Open: ${c.open.joinToString(", ")}." }
        if (tiresKnown) bits += "Tires " + c.tires.joinToString(", ") { it?.roundToInt()?.toString() ?: "--" } + " psi."
        c.batteryV?.let { bits += "Battery %.1f V.".format(it) }
        return bits.joinToString(" ")
    }

    fun cabin(c: CalmIn): String {
        if (!c.climateRead) return "The climate isn't read yet."
        val air = c.air?.lowercase()?.replace(" + ", " and ")
        return "${c.driverT} for you, ${c.passengerT} passenger. " + (if (c.fan == "off") "Fan off." else "Fan ${c.fan}" + (air?.let { ", $it." } ?: "."))
    }

    fun today(c: CalmIn): String {
        if (c.milesToday < 0.05) return "No miles yet today."
        val h = c.minutesToday / 60; val m = c.minutesToday % 60
        val time = if (h > 0) "$h h $m min" else "$m min"
        return "%.1f miles in %s".format(c.milesToday, time) + (c.mpgToday?.let { ", %.1f mpg.".format(it) } ?: ".")
    }

    /** The seven lines in order, the stock stereo right before the road (the owner, Dec 12: Stock stereo before Maps). */
    val LINES = listOf("Fuel", "Stereo", "Road", "Music", "Truck", "Cabin", "Today")
}

// ---------------------------------------------------------------- Tiles: widgets and icons you arrange

/** A tile on the Tiles layout: which one and its size (s 1 × 1, m 2 × 1, l 2 × 2, i an app icon). */
data class TileSpot(val id: String, val size: String) {
    /** Its width in quarters of the screen. */
    val units: Int get() = if (size == "m" || size == "l") 2 else 1
    fun encode() = "$id:$size"
}

/** Every tile and the sizes it comes in (the first is the size it's added at). */
val TILE_SIZES: Map<String, List<String>> = linkedMapOf(
    "speed" to listOf("m", "s"), "fuel" to listOf("m", "l"), "maps" to listOf("l", "m"), "music" to listOf("l", "m"),
    "climate" to listOf("s", "m"), "tires" to listOf("s", "m"), "doors" to listOf("s"), "battery" to listOf("s"),
    "engine" to listOf("m"), "outside" to listOf("s"), "oil" to listOf("s"), "clock" to listOf("s", "m"),
    "trip" to listOf("i"), "stock" to listOf("i"), "codes" to listOf("i"), "settings" to listOf("i"),
    "truck" to listOf("i"), "towing" to listOf("i"), "pc" to listOf("i"), "laptop" to listOf("i"),
    "claude" to listOf("i"), "quick" to listOf("i"), "look" to listOf("i"), "apps" to listOf("i"),
    "theater" to listOf("i"),
)

/** The tiles as the mockup lays them out (and Reset puts them back): page 1 as drawn, then two more pages. */
const val DEFAULT_TILES = "speed:m,fuel:m,maps:l,music:l,climate:s,tires:s,doors:s,battery:s,trip:i,stock:i,codes:i,settings:i,|," +
    "engine:m,clock:m,outside:s,oil:s,truck:i,towing:i,pc:i,laptop:i,|,claude:i,quick:i,look:i,apps:i,theater:i"

/** A saved tile layout as pages of tiles: unknown tiles and repeats dropped, a size it doesn't come in is its first, no empty pages. */
fun parseTiles(saved: String): List<List<TileSpot>> {
    val pages = mutableListOf(mutableListOf<TileSpot>())
    val seen = mutableSetOf<String>()
    for (part in saved.ifBlank { DEFAULT_TILES }.split(",")) {
        val t = part.trim()
        if (t == "|") { pages += mutableListOf<TileSpot>(); continue }
        val bits = t.split(":")
        val sizes = TILE_SIZES[bits[0]] ?: continue
        if (!seen.add(bits[0])) continue
        pages.last() += TileSpot(bits[0], bits.getOrNull(1)?.takeIf { it in sizes } ?: sizes[0])
    }
    return pages.filter { it.isNotEmpty() }.ifEmpty { parseTiles(DEFAULT_TILES) }
}

fun encodeTiles(pages: List<List<TileSpot>>): String = pages.filter { it.isNotEmpty() }.joinToString(",|,") { p -> p.joinToString(",") { it.encode() } }

/** A page's tiles in rows of four quarters (an icon row is its own row; a tile that doesn't fit starts the next). */
fun tileRows(page: List<TileSpot>): List<List<TileSpot>> {
    val rows = mutableListOf<MutableList<TileSpot>>()
    var used = 4
    var icons = false
    for (t in page) {
        val icon = t.size == "i"
        if (used + t.units > 4 || (rows.isNotEmpty() && icon != icons)) { rows += mutableListOf<TileSpot>(); used = 0; icons = icon }
        rows.last() += t; used += t.units
    }
    return rows
}

/** Editing the tiles (hold one): move it, resize it, take it off, add one; every step gives the new pages. */
object TileEdit {
    fun move(p: List<List<TileSpot>>, page: Int, i: Int, by: Int): List<List<TileSpot>> {
        val l = p[page].toMutableList(); val j = (i + by).coerceIn(0, l.lastIndex)
        if (j == i) return p
        val t = l.removeAt(i); l.add(j, t)
        return p.mapIndexed { k, x -> if (k == page) l else x }
    }

    fun resize(p: List<List<TileSpot>>, page: Int, i: Int): List<List<TileSpot>> {
        val t = p[page][i]; val sizes = TILE_SIZES[t.id] ?: return p
        val next = sizes[(sizes.indexOf(t.size) + 1) % sizes.size]
        return p.mapIndexed { k, x -> if (k == page) x.mapIndexed { n, y -> if (n == i) y.copy(size = next) else y } else x }
    }

    fun remove(p: List<List<TileSpot>>, page: Int, i: Int): List<List<TileSpot>> = p.mapIndexed { k, x -> if (k == page) x.filterIndexed { n, _ -> n != i } else x }

    fun add(p: List<List<TileSpot>>, page: Int, id: String): List<List<TileSpot>> {
        if (p.any { pg -> pg.any { it.id == id } }) return p
        val sizes = TILE_SIZES[id] ?: return p
        return p.mapIndexed { k, x -> if (k == page) x + TileSpot(id, sizes[0]) else x }
    }

    /** The tiles not on any page (Add a tile offers these). */
    fun missing(p: List<List<TileSpot>>): List<String> = TILE_SIZES.keys.filter { id -> p.none { pg -> pg.any { it.id == id } } }
}

// ---------------------------------------------------------------- Co-pilot: find on the way

/** The passenger's "Find on the way" chips and what each asks Google Maps for. */
val FIND_ON_THE_WAY: List<Pair<String, String>> = listOf("Gas" to "gas station", "Food" to "restaurants", "Truck stops" to "truck stop", "Rest areas" to "rest area")

/** The Google Maps link that searches for `what` (it opens in Google Maps, which searches around where the truck is). */
fun mapsSearchUri(what: String): String = "geo:0,0?q=" + java.net.URLEncoder.encode(what.trim(), "UTF-8")

/** Clamps a share (0–1) for a bar or a ring; null stays null (nothing drawn). */
fun share(v: Double?, max: Double): Float? = v?.let { (it / max).toFloat().coerceIn(0f, 1f) }

/** "+6 %" / "−3 %" / "0 %" for a grade. */
fun gradeWords(g: Double?): String = g?.let { val r = it.roundToInt(); (if (r > 0) "+" else if (r < 0) "−" else "") + "${abs(r)} %" } ?: "-- %"
