package dev.hearthos.truck.data

/**
 * Theater's Pause video while driving (Settings › Theater; the owner, Dec 12: on when it comes, his to turn off, "if
 * someone wants to watch while they drive they should be able to"). With it on, a website's picture shows only while
 * the truck is parked, and its sound keeps playing:
 *
 * - **Parked** is a fresh speed of [STILL_MPH] or less and the gear in Park; when the gear isn't read, the speed held
 *   that low for [HOLD_MS].
 * - The speed is the truck's own (the CAN box or the OBD adapter) when it's fresh, else the GPS's; a reading older than
 *   [FRESH_MS] counts as not read, and **a speed that isn't read counts as moving**.
 * - Stopped in Drive (a red light) isn't parked.
 *
 * With it off, the picture always shows. Plain Kotlin, so the unit tests check it.
 */
object DriveGate {
    /** A speed reading older than this isn't trusted (the GPS answers every second while Theater is open). */
    const val FRESH_MS = 5_000L
    /** A gear reading older than this counts as not read. */
    const val GEAR_FRESH_MS = 10_000L
    /** At or under this, the truck is standing still (a GPS never reads exactly 0 standing still). */
    const val STILL_MPH = 1.5
    /** Without the gear, standing still this long counts as parked. */
    const val HOLD_MS = 3_000L
    /** When the viewer opens with no speed yet: this long to hear from the CAN box, the OBD adapter or the GPS (the GPS
     *  is asked every second then) before the card says the speed isn't read. */
    const val CHECK_MS = 10_000L

    enum class Why(val words: String) {
        Off("Pause video while driving is off"),
        Parked("Parked"),
        Moving("Moving"),
        InGear("Stopped, not in Park"),
        Settling("Stopped"),
        Checking("Checking the speed"),
        NoSpeed("Speed not read"),
    }

    /** What the viewer shows now: [video] the picture or the card; [mph], [gear] and [from] say why (for the card). */
    data class State(val video: Boolean, val why: Why, val mph: Double?, val gear: String?, val from: String?)

    /** The readings DriveGate looks at, with when each came in (ms since 1970; 0 never). */
    data class Input(
        val truckMph: Double?, val truckAt: Long, val truckFrom: String?,
        val gpsMph: Double?, val gpsAt: Long,
        val gear: String?, val gearAt: Long,
    )

    fun isPark(gear: String?): Boolean { val g = gear?.trim()?.lowercase() ?: return false; return g == "p" || g == "park" }

    /** The trusted speed now and where it came from, or null when none is fresh. */
    fun speed(i: Input, now: Long): Pair<Double, String>? = when {
        i.truckMph != null && now - i.truckAt <= FRESH_MS -> i.truckMph to (i.truckFrom ?: "truck")
        i.gpsMph != null && now - i.gpsAt <= FRESH_MS -> i.gpsMph to "GPS"
        else -> null
    }

    /**
     * The state now. [stillSince]: when the truck was first seen standing still with no gear read (null: it wasn't);
     * gives back the state and the new stillSince.
     */
    fun decide(on: Boolean, i: Input, now: Long, stillSince: Long?, openedAt: Long? = null): Pair<State, Long?> {
        val sp = speed(i, now)
        val gear = i.gear?.takeIf { now - i.gearAt <= GEAR_FRESH_MS }
        if (!on) return State(true, Why.Off, sp?.first, gear, sp?.second) to null
        if (sp == null) return State(false, if (openedAt != null && now - openedAt < CHECK_MS) Why.Checking else Why.NoSpeed, null, gear, null) to null
        val (mph, from) = sp
        if (mph > STILL_MPH) return State(false, Why.Moving, mph, gear, from) to null
        if (gear != null) return (if (isPark(gear)) State(true, Why.Parked, mph, gear, from) else State(false, Why.InGear, mph, gear, from)) to null
        val since = stillSince ?: now
        return (if (now - since >= HOLD_MS) State(true, Why.Parked, mph, null, from) else State(false, Why.Settling, mph, null, from)) to since
    }

    /** The readings as DriveGate wants them. */
    fun input(r: Readings): Input = Input(
        truckMph = if (r.from["speed"] != Source.Gps) r.speedMph else null, truckAt = r.seenAt["speed"] ?: 0L, truckFrom = r.from["speed"]?.words,
        gpsMph = r.gpsMph, gpsAt = r.seenAt["gpsspeed"] ?: 0L,
        gear = r.gear, gearAt = r.seenAt["gear"] ?: 0L,
    )

    /** Keeps the standing-still clock between looks (one per viewer). */
    class Gate(private val openedAt: Long = System.currentTimeMillis()) {
        private var stillSince: Long? = null
        fun now(on: Boolean, r: Readings, now: Long = System.currentTimeMillis()): State {
            val (s, since) = decide(on, input(r), now, stillSince, openedAt)
            stillSince = since
            return s
        }
    }

    /** The card's line: "Moving · 38 mph · D · from the CAN box", "Speed not read · …". */
    fun line(s: State): String = when (s.why) {
        Why.Checking -> "Checking the speed · CAN box, OBD, then GPS"
        Why.NoSpeed -> "Speed not read · CAN box, OBD and GPS quiet"
        else -> listOfNotNull(s.why.words, s.mph?.let { "${Math.round(it)} mph" }, s.gear, s.from?.let { if (it == "GPS") "from GPS" else "from the $it" }).joinToString(" · ")
    }
}
