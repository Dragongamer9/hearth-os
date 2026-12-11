package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.math.abs

/** A fuel level (%) and when it was read (ms since 1970). */
data class FuelLevel(val pct: Double, val at: Long)

/**
 * The last fuel level read, kept on disk (fuel-level.json) so a long stop or the stereo powering off at the pump
 * doesn't lose it: the "Fueling up" button and the fill-up detector start from it after a restart. Written cheaply: at
 * most every 30 s, or sooner (5 s apart) when the level moved a point or more.
 */
class FuelMemory(dir: File) {
    private val file = SafeFile(File(dir, "fuel-level.json"))
    @Volatile var last: FuelLevel? = null
        private set
    private var savedPct = Double.NaN
    private var savedAt = 0L

    init {
        (file.load() as? SafeFile.Loaded.Good)?.json?.let { j ->
            if (j.has("pct") && j.has("at")) runCatching { FuelLevel(j.getDouble("pct"), j.getLong("at")) }.getOrNull()?.let { last = it; savedPct = it.pct; savedAt = it.at }
        }
    }

    /** A new reading: kept in memory always, written to disk when due. True when it was written. */
    @Synchronized
    fun note(pct: Double, at: Long): Boolean {
        last = FuelLevel(pct, at)
        val since = at - savedAt
        val moved = savedPct.isNaN() || abs(pct - savedPct) >= 1.0
        // a clock that went backwards (the stereo's clock set at start) counts as due
        val due = since < 0 || since >= 30_000 || (moved && since >= 5_000)
        if (!due) return false
        return file.save(JSONObject().put("pct", pct).put("at", at)).isSuccess.also { if (it) { savedPct = pct; savedAt = at } }
    }
}

/**
 * A fueling the driver started with the "Fueling up" button: the level when he tapped it (live from the truck, or the
 * last one saved, with its time; null when there's no reading at all), the odometer, the time and where.
 */
data class FuelSession(
    val startedAt: Long,
    val beforePct: Double?,
    val beforeAt: Long?,
    /** The level was read live when he tapped (false: the last level saved, from beforeAt). */
    val beforeLive: Boolean,
    val odometerMi: Double?,
    val place: Pair<Double, Double>? = null,
) {
    fun toJson(): JSONObject = JSONObject().put("startedAt", startedAt).put("beforeLive", beforeLive).apply {
        beforePct?.let { put("beforePct", it) }; beforeAt?.let { put("beforeAt", it) }; odometerMi?.let { put("odometerMi", it) }
        place?.let { (la, lo) -> put("place", JSONArray().put(la).put(lo)) }
    }

    companion object {
        fun from(j: JSONObject): FuelSession = FuelSession(
            j.getLong("startedAt"),
            j.optDouble("beforePct").takeIf { !it.isNaN() },
            j.optLong("beforeAt", 0L).takeIf { it > 0 },
            j.optBoolean("beforeLive"),
            j.optDouble("odometerMi").takeIf { !it.isNaN() },
            j.optJSONArray("place")?.let { q -> q.getDouble(0) to q.getDouble(1) },
        )
    }
}

/** How a fueling ended: when, the level after, the gallons (null when they can't be worked out, with why in plain words). */
data class FuelDone(
    val session: FuelSession,
    val at: Long,
    val afterPct: Double?,
    val gallons: Double?,
    /** "button" (he tapped Done fueling), "drove off", "settled" (the level rose and stayed), "left open" (hours later). */
    val how: String,
    val whyNoGallons: String?,
)

/** Whether the tank size is set (gallons can be worked out from the fuel level). */
fun tankSet(tankGal: Double): Boolean = !tankGal.isNaN() && tankGal > 0

/** The gallons put in, from the level before and after × the tank; or null and why (he types them from the pump). */
fun fuelGallons(beforePct: Double?, afterPct: Double?, tankGal: Double): Pair<Double?, String?> = when {
    !tankSet(tankGal) -> null to "The tank size isn't set, so the gallons can't be worked out from the fuel level. Type them from the pump, and set the tank size in Settings › Your truck."
    beforePct == null -> null to "There was no fuel reading when you started (the OBD adapter wasn't connected), so type the gallons from the pump."
    afterPct == null -> null to "No fuel reading came in after fueling (the OBD adapter isn't connected), so type the gallons from the pump."
    afterPct - beforePct < 2.0 -> null to "The fuel level didn't go up (%.0f%% before, %.0f%% now), so type the gallons from the pump.".format(beforePct, afterPct)
    else -> (afterPct - beforePct) / 100.0 * tankGal to null
}

/**
 * The "Fueling up" button's fueling (the owner, Dec 11: "a button on main screen that I can click that tells it I'm
 * fueling up"). Started with a tap; kept on disk (fueling.json) so the stereo powering off at the pump doesn't lose it.
 * It ends when he taps Done fueling, when the truck drives off (over 3 mph after being stopped), or when the level has
 * risen and stayed put for two minutes; then the gallons are worked out from the level before and after.
 */
class Fueling(dir: File) {
    private val file = SafeFile(File(dir, "fueling.json"))
    val active = MutableStateFlow<FuelSession?>(null)
    /** Plain words when the fueling couldn't be saved to disk (it still runs; it'd be lost if the stereo turns off). */
    val problem = MutableStateFlow<String?>(null)
    private val recent = ArrayDeque<FuelLevel>()
    private var lastFuelAt = 0L
    private var sawStopped = false
    private var droveOff = false

    init {
        when (val l = file.load()) {
            is SafeFile.Loaded.Good -> l.json.optJSONObject("session")?.let { j -> runCatching { FuelSession.from(j) }.getOrNull()?.let { active.value = it } }
            is SafeFile.Loaded.Broken -> problem.value = "${l.why}; it's left alone"
            SafeFile.Loaded.Missing -> {}
        }
    }

    /** Starts a fueling now: the level read live (fresh, under a minute old) if there is one, else the last one saved. */
    @Synchronized
    fun start(now: Long, live: FuelLevel?, saved: FuelLevel?, odometerMi: Double?, place: Pair<Double, Double>?): FuelSession {
        val use = live ?: saved
        val s = FuelSession(now, use?.pct, use?.at, live != null, odometerMi, place)
        reset()
        live?.let { recent.addLast(it); lastFuelAt = it.at }
        active.value = s
        problem.value = file.save(JSONObject().put("session", s.toJson())).exceptionOrNull()?.let { "Couldn't save the fueling to the stereo's storage (${it.message}); it carries on, but would be lost if the stereo turns off." }
        return s
    }

    /** A reading came in while fueling (speed in mph; fuelAt when the fuel level was read). The finished fueling when it ended by itself. */
    @Synchronized
    fun step(at: Long, fuelPct: Double?, fuelAt: Long, speedMph: Double?, tankGal: Double): FuelDone? {
        val s = active.value ?: return null
        if (fuelPct != null && fuelAt > lastFuelAt && fuelAt >= s.startedAt - 60_000) {
            lastFuelAt = fuelAt
            recent.addLast(FuelLevel(fuelPct, fuelAt))
            while (recent.size > 300) recent.removeFirst()
        }
        if (speedMph != null && speedMph <= 3.0) sawStopped = true
        if (speedMph != null && speedMph > 3.0 && sawStopped) droveOff = true
        if (droveOff) {
            // the level at the pump (the last readings); with none yet (the adapter still connecting) the first one on the road
            if (recent.isNotEmpty()) return finish(at, "drove off", tankGal)
        } else if (s.beforePct != null && recent.any { at - it.at >= 110_000 }) {
            // the level rose and the last two minutes agree within 2 points: the pump's done
            val win = recent.filter { at - it.at <= 120_000 }.map { it.pct }
            if (win.size >= 5 && win.max() - win.min() <= 2.0 && win.average() - s.beforePct >= 5.0) return finish(at, "settled", tankGal)
        }
        // a fueling left open for three hours ends with what's known (he types the rest)
        if (at - s.startedAt > 3 * 3_600_000L) return finish(at, "left open", tankGal)
        return null
    }

    /** He tapped Done fueling: the level now (live if fresh), else the last one read since he started. */
    @Synchronized
    fun done(now: Long, live: FuelLevel?, tankGal: Double): FuelDone? {
        if (active.value == null) return null
        if (live != null && live.at > lastFuelAt) { recent.addLast(live); lastFuelAt = live.at }
        return finish(now, "button", tankGal)
    }

    private fun finish(at: Long, how: String, tankGal: Double): FuelDone {
        val s = active.value!!
        // the middle of the last three readings (the gauge sloshes)
        val after = recent.toList().takeLast(3).map { it.pct }.sorted().let { if (it.isEmpty()) null else it[it.size / 2] }
        val (gal, why) = fuelGallons(s.beforePct, after, tankGal)
        clear()
        return FuelDone(s, at, after, gal, how, why)
    }

    /** Forgets the fueling (finished, or a CI picture's). */
    @Synchronized
    fun clear() {
        active.value = null
        reset()
        file.save(JSONObject().put("session", JSONObject.NULL)).onFailure { problem.value = "Couldn't clear the fueling on disk (${it.message})" }
    }

    /** CI's pictures only (debug builds): a fueling on screen, never saved. */
    fun demo(s: FuelSession?) { active.value = s }

    private fun reset() {
        recent.clear(); lastFuelAt = 0L; sawStopped = false; droveOff = false
    }
}

/**
 * What the Fueling up button says: its main words and the line under it (null: none). `short` for narrow spots.
 * While fueling it says where it started and whether that was read live or the last level saved (and when).
 */
fun fuelButtonWords(s: FuelSession?, short: Boolean, clock: (Long) -> String): Pair<String, String?> {
    if (s == null) return "Fueling up" to "Tap at the pump"
    val pct = s.beforePct?.let { "%.0f%%".format(it) }
    if (short) return (if (pct != null) "Fueling… $pct" else "Fueling…") to "Tap when done"
    val from = when {
        pct == null -> "no fuel reading yet"
        s.beforeLive -> "live"
        else -> "last reading ${s.beforeAt?.let(clock) ?: ""}".trim()
    }
    return (if (pct != null) "Fueling… started at $pct" else "Fueling… (no fuel reading)") to "$from · tap when done"
}
