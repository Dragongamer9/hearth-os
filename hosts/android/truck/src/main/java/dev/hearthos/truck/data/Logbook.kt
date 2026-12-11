package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** A drive: when, how far, the fuel it burned, whether it towed, and its path (lat, lon) for the map. */
data class Trip(
    val start: Long,
    val end: Long,
    val miles: Double,
    val gallons: Double,
    val trailer: String = "",
    val name: String = "",
    val path: List<Pair<Double, Double>> = emptyList(),
) {
    val mpg: Double? get() = if (gallons > 0.05) miles / gallons else null
    val minutes: Long get() = (end - start) / 60_000
}

/**
 * A fill-up. `auto`: Hearth Truck saw the fuel level jump while parked and saved it (dollars 0 until he adds the price).
 * `button`: from the main screen's Fueling up button (the level before and after he tapped it).
 */
data class FillUp(val at: Long, val gallons: Double, val dollars: Double, val odometerMi: Double?, val auto: Boolean = false, val place: Pair<Double, Double>? = null, val button: Boolean = false)

/** A reminder by miles (oil, rotation, filters…) and when it was last done. */
data class Upkeep(val name: String, val everyMi: Double, val lastMi: Double?, val lastAt: Long? = null, val note: String = "")

data class Trailer(val name: String, val pounds: Int, val feet: Int, val warnTransF: Double = 220.0, val lastUsed: Long? = null)

/** How far through a reminder: (share used 0..1+, miles left, negative when overdue); null without an odometer. */
fun Upkeep.due(odometerMi: Double?): Pair<Double, Double>? {
    val last = lastMi ?: return null
    val now = odometerMi ?: return null
    val used = now - last
    return (used / everyMi) to (everyMi - used)
}

/** The things the app keeps: trips, fill-ups, reminders, trailers. Each in its own file, the safe way. */
class Logbook(dir: File) {
    private val tripsFile = SafeFile(File(dir, "trips.json"))
    private val fillFile = SafeFile(File(dir, "fillups.json"))
    private val upkeepFile = SafeFile(File(dir, "upkeep.json"))
    private val trailerFile = SafeFile(File(dir, "trailers.json"))

    val trips = MutableStateFlow<List<Trip>>(emptyList())
    val fillUps = MutableStateFlow<List<FillUp>>(emptyList())
    val upkeep = MutableStateFlow(DEFAULT_UPKEEP)
    val trailers = MutableStateFlow<List<Trailer>>(emptyList())
    val activeTrailer = MutableStateFlow("")
    private val _problems = MutableStateFlow<List<String>>(emptyList())
    val problems: StateFlow<List<String>> = _problems

    init {
        load(tripsFile, "trips") { a -> trips.value = (0 until a.length()).map { tripFrom(a.getJSONObject(it)) } }
        load(fillFile, "fillups") { a -> fillUps.value = (0 until a.length()).map { a.getJSONObject(it).let { j -> FillUp(j.getLong("at"), j.getDouble("gallons"), j.getDouble("dollars"), j.optDouble("odometerMi").takeIf { d -> !d.isNaN() }, j.optBoolean("auto"), j.optJSONArray("place")?.let { q -> q.getDouble(0) to q.getDouble(1) }, j.optBoolean("button")) } } }
        load(upkeepFile, "upkeep") { a -> upkeep.value = (0 until a.length()).map { a.getJSONObject(it).let { j -> Upkeep(j.getString("name"), j.getDouble("everyMi"), j.optDouble("lastMi").takeIf { d -> !d.isNaN() }, j.optLong("lastAt").takeIf { t -> t > 0 }, j.optString("note")) } } }
        load(trailerFile, "trailers") { a -> trailers.value = (0 until a.length()).map { a.getJSONObject(it).let { j -> Trailer(j.getString("name"), j.getInt("pounds"), j.getInt("feet"), j.optDouble("warnTransF", 220.0), j.optLong("lastUsed").takeIf { t -> t > 0 }) } } }
        (trailerFile.load() as? SafeFile.Loaded.Good)?.json?.optString("active")?.let { activeTrailer.value = it }
    }

    private fun load(f: SafeFile, key: String, put: (JSONArray) -> Unit) {
        when (val l = f.load()) {
            SafeFile.Loaded.Missing -> {}
            is SafeFile.Loaded.Good -> runCatching { put(l.json.optJSONArray(key) ?: JSONArray()) }.onFailure { _problems.value += "${f.file.name} has something unexpected in it; it's left alone" }
            is SafeFile.Loaded.Broken -> _problems.value += "${l.why}; it's left alone and nothing is saved over it"
        }
    }

    private fun tripFrom(j: JSONObject): Trip {
        val p = j.optJSONArray("path") ?: JSONArray()
        return Trip(j.getLong("start"), j.getLong("end"), j.getDouble("miles"), j.getDouble("gallons"), j.optString("trailer"), j.optString("name"),
            (0 until p.length()).map { p.getJSONArray(it).let { q -> q.getDouble(0) to q.getDouble(1) } })
    }

    fun addTrip(t: Trip): Result<Unit> {
        val list = (trips.value + t).takeLast(500)
        val a = JSONArray()
        list.forEach { x ->
            a.put(JSONObject().put("start", x.start).put("end", x.end).put("miles", x.miles).put("gallons", x.gallons).put("trailer", x.trailer).put("name", x.name)
                .put("path", JSONArray().apply { x.path.takeLast(2000).forEach { (la, lo) -> put(JSONArray().put(la).put(lo)) } }))
        }
        return tripsFile.save(JSONObject().put("trips", a)).onSuccess { trips.value = list }
    }

    fun addFillUp(f: FillUp): Result<Unit> = saveFillUps(fillUps.value + f)

    /** Adds the price to a fill-up (one Hearth Truck saved by itself). */
    fun setFillUpPrice(at: Long, dollars: Double): Result<Unit> = saveFillUps(fillUps.value.map { if (it.at == at) it.copy(dollars = dollars) else it })

    private fun saveFillUps(list: List<FillUp>): Result<Unit> {
        val a = JSONArray(); list.forEach { x -> a.put(JSONObject().put("at", x.at).put("gallons", x.gallons).put("dollars", x.dollars).put("auto", x.auto).put("button", x.button).apply { x.odometerMi?.let { put("odometerMi", it) }; x.place?.let { (la, lo) -> put("place", JSONArray().put(la).put(lo)) } }) }
        return fillFile.save(JSONObject().put("fillups", a)).onSuccess { fillUps.value = list }
    }

    fun setUpkeep(list: List<Upkeep>): Result<Unit> {
        val a = JSONArray(); list.forEach { x -> a.put(JSONObject().put("name", x.name).put("everyMi", x.everyMi).put("note", x.note).apply { x.lastMi?.let { put("lastMi", it) }; x.lastAt?.let { put("lastAt", it) } }) }
        return upkeepFile.save(JSONObject().put("upkeep", a)).onSuccess { upkeep.value = list }
    }

    /** "I did one": marks a reminder done at these miles. */
    fun done(name: String, odometerMi: Double): Result<Unit> = setUpkeep(upkeep.value.map { if (it.name == name) it.copy(lastMi = odometerMi, lastAt = System.currentTimeMillis()) else it })

    fun setTrailers(list: List<Trailer>, active: String): Result<Unit> {
        val a = JSONArray(); list.forEach { x -> a.put(JSONObject().put("name", x.name).put("pounds", x.pounds).put("feet", x.feet).put("warnTransF", x.warnTransF).apply { x.lastUsed?.let { put("lastUsed", it) } }) }
        return trailerFile.save(JSONObject().put("trailers", a).put("active", active)).onSuccess { trailers.value = list; activeTrailer.value = active }
    }

    companion object {
        /** GM's usual intervals for a gas 2500 HD (heavy use where it matters); the person can change them. */
        val DEFAULT_UPKEEP = listOf(
            Upkeep("Oil change", 7500.0, null, note = "Or when oil life gets low"),
            Upkeep("Tire rotation", 7500.0, null),
            Upkeep("Engine air filter", 22500.0, null),
            Upkeep("Transmission fluid", 45000.0, null, note = "Towing schedule"),
            Upkeep("Brake fluid", 45000.0, null),
        )
    }
}

/**
 * Adds up a drive as readings come in: distance from speed, fuel from the burn rate. A trip ends after five
 * minutes with nothing coming in (the truck switched off).
 */
class TripMeter {
    var miles = 0.0; private set
    var gallons = 0.0; private set
    var start = 0L; private set
    var last = 0L; private set
    val path = mutableListOf<Pair<Double, Double>>()

    /** One reading at time `at` (ms). Gives back the trip just finished, if the gap says the last one ended. */
    fun step(at: Long, speedMph: Double?, gph: Double?, place: Pair<Double, Double>? = null): Trip? {
        var finished: Trip? = null
        if (last > 0 && at - last > 5 * 60_000) {
            finished = current()
            reset()
        }
        if (start == 0L) start = at
        if (last > 0) {
            val hours = ((at - last).coerceIn(0, 10_000)) / 3_600_000.0
            miles += (speedMph ?: 0.0) * hours
            gallons += (gph ?: 0.0) * hours
        }
        place?.let { p -> if (path.isEmpty() || path.last() != p) path += p }
        last = at
        return finished?.takeIf { it.miles > 0.1 }
    }

    fun current(): Trip = Trip(start, last, miles, gallons, path = path.toList())

    /** Checked every minute: the trip that ended (nothing for five minutes), saved now instead of when the next drive starts. */
    fun idle(now: Long): Trip? {
        if (last == 0L || now - last <= 5 * 60_000) return null
        val done = current()
        reset()
        return done.takeIf { it.miles > 0.1 }
    }

    /** Reset trip (Trip & fuel): the trip so far is given back to be kept (when it went anywhere) and a new one starts. */
    fun restart(): Trip? {
        val done = current()
        reset()
        return done.takeIf { it.miles > 0.1 }
    }

    private fun reset() {
        miles = 0.0; gallons = 0.0; start = 0; last = 0; path.clear()
    }
}


/**
 * Spots a fill-up: the fuel level (OBD-II, %) jumping up by 8 points or more while parked (under 3 mph). The gauge
 * sloshes, so once the last five readings agree it compares their average with the lowest of the last 20 minutes, and saves at
 * most one fill-up every 30 minutes. Gives back the points added.
 *
 * Across a long stop or a stereo restart (the stereo powering off at the pump): the level from before (the last one read
 * before a gap of 20 minutes or more, or the one saved to disk, see [remember]) is compared with the first settled
 * readings after it, parked or already driving off. Feed it new fuel readings only (not the same one again).
 */
class FillUpDetector {
    private val seen = ArrayDeque<Pair<Long, Double>>()
    private var lastFill = 0L
    /** The level from before a long stop or restart, compared once with the first settled readings after it. */
    private var before: Pair<Long, Double>? = null

    /** The last level read before the app started (FuelMemory), so a fill-up made while the stereo was off is spotted. */
    fun remember(last: FuelLevel?) {
        if (last != null && seen.isEmpty()) before = last.at to last.pct
    }

    /** A fill-up was saved another way (the Fueling up button): stays quiet for 30 minutes and starts afresh. */
    fun saved(at: Long) {
        lastFill = at
        seen.clear()
        before = null
    }

    fun step(at: Long, fuelPct: Double?, speedMph: Double?): Double? {
        if (fuelPct == null) return null
        // a long stop with nothing read (the adapter or the truck asleep): the last level before it is kept
        if (seen.isNotEmpty() && at - seen.last().first > 20 * 60_000) before = before ?: seen.last()
        seen.addLast(at to fuelPct)
        while (seen.isNotEmpty() && at - seen.first().first > 20 * 60_000) seen.removeFirst()
        if (lastFill > 0 && at - lastFill >= 0 && at - lastFill < 30 * 60_000) { before = null; return null }
        val last5 = seen.toList().takeLast(5).map { it.second }
        // wait until the gauge has settled (the last five within 3 points), so it's the whole fill-up
        if (last5.size < 5 || last5.max() - last5.min() > 3) return null
        val now = last5.average()
        before?.let { (_, pct) ->
            before = null
            val added = now - pct
            if (added >= 8) { lastFill = at; seen.clear(); return added }
        }
        if ((speedMph ?: 0.0) > 3) return null
        val low = seen.filter { at - it.first > 60_000 }.minOfOrNull { it.second } ?: return null
        val added = now - low
        if (added < 8) return null
        lastFill = at
        seen.clear()
        return added
    }
}


/** The other price box, filled from the one he typed: total = per gallon × gallons, per gallon = total ÷ gallons ("" when it can't tell). */
fun otherPrice(typed: String, gallons: Double?, typedIsTotal: Boolean): String {
    val v = typed.toDoubleOrNull() ?: return ""
    val g = gallons?.takeIf { it > 0.01 } ?: return ""
    return if (typedIsTotal) "%.3f".format(v / g) else "%.2f".format(v * g)
}

/** Miles left in the tank: the gallons left at this tank's mpg (board 4, Range). Null until both are known. */
fun rangeMiles(fuelPct: Double?, tankGal: Double, mpg: Double?): Int? {
    if (fuelPct == null || mpg == null || mpg <= 0.0 || tankGal <= 0.0) return null
    return (fuelPct.coerceIn(0.0, 100.0) / 100 * tankGal * mpg).toInt()
}
