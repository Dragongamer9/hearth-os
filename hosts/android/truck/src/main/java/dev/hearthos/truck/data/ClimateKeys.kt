package dev.hearthos.truck.data

import android.content.Context
import android.content.Intent

/**
 * The truck's climate buttons, pressed the way the stereo's own climate bar presses them: the broadcast
 * UI_NUM_CHWY_UI4_NAVI_sendCarAirKey with the GM key code in CAN_KEY_CODE (its CAN app sends E0 02 <code> 01, then 00).
 * Codes decoded from the stereo's CAN app (hearth-workspace hearth-truck/research/2026-12-11-climate-keys).
 * `tried` is false for the two whose code differs between the stereo's two GM climate pages: Hearth Truck sends the
 * newer page's code (front defrost 18, face and feet 33 as the older page; the newer page sends 80) and says
 * "not yet tried on your truck" until the owner has tried it.
 */
enum class ClimateKey(val code: Int, val words: String, val short: String, val tried: Boolean = true, /** held: re-sent every 400 ms */ val repeats: Boolean = false) {
    Power(1, "Power", "Power"),
    DriverDown(2, "Driver temperature down", "Driver −", repeats = true),
    DriverUp(3, "Driver temperature up", "Driver +", repeats = true),
    PassengerDown(4, "Passenger temperature down", "Passenger −", repeats = true),
    PassengerUp(5, "Passenger temperature up", "Passenger +", repeats = true),
    // the air directions: each one's own code is tried once, then MODE steps until the truck shows it (AirMode).
    // 7, 8 and 32 are what both of the stereo's GM climate pages send (checked again Dec 11); the truck's reading is
    // compared by GM's mode code (GmAir), not by words
    Face(7, "Air to face", "Face", tried = false),
    Feet(8, "Air to feet", "Feet", tried = false),
    FanDown(9, "Fan down", "Fan −", repeats = true),
    FanUp(10, "Fan up", "Fan +", repeats = true),
    // front defrost: the stereo's older GM page sends 6 (18 is only for its car types 105/106; 18 did nothing on the truck)
    FrontDefrost(6, "Front defrost (windshield)", "Windshield", tried = false),
    MaxDefrost(19, "MAX defrost", "MAX defrost"),
    RearDefrost(20, "Rear defrost", "Rear defrost"),
    Ac(23, "A/C", "A/C"),
    Recirculate(25, "Recirculate", "Recirc"),
    WindshieldFeet(32, "Air to windshield and feet", "Feet + windshield", tried = false),
    FaceFeet(33, "Air to face and feet", "Face + feet", tried = false),
    ModeUp(37, "MODE", "MODE"),
    ModeDown(38, "MODE back", "MODE −");

    companion object {
        const val ACTION = "UI_NUM_CHWY_UI4_NAVI_sendCarAirKey"
        const val EXTRA = "CAN_KEY_CODE"
        /** The stereo's CAN app (ZXW), which listens for the broadcast. */
        const val CAN_APP = "com.szchoiceway.canbus"
        const val REPEAT_MS = 400L

        fun byCode(code: Int): ClimateKey? = entries.firstOrNull { it.code == code }
    }
}

/**
 * GM's air mode codes, as the CAN box sends them (climate message kind 0x03, data byte 2, low 4 bits) and as the
 * stereo's CAN app turns them into its three direction lights (GMOld/GMCanService and carair/CarAirService
 * refreshBuickAirInfor, the same table in both; read Dec 11 from the CAN app's dex). The lights, from the stereo's
 * own climate page's view ids: bFunDirectHead = the windshield button (btnFWndDefrost), Level = face (btnFanMid),
 * Foot = feet (btnFanDown). The truck's own logged message (Dec 11, can-all1): A5 2E 03 07 C3 06 3C 3C 00 00 04 →
 * mode 6.
 */
object GmAir {
    /** (windshield, face, feet) for each code: 0 nothing, 1 auto direction, 2 MAX defrost (its own light). */
    val lights: Map<Int, Triple<Boolean, Boolean, Boolean>> = mapOf(
        0 to Triple(false, false, false), 1 to Triple(false, false, false), 2 to Triple(false, false, false),
        3 to Triple(false, false, true), 4 to Triple(false, true, true), 5 to Triple(false, true, false),
        6 to Triple(true, true, false), 7 to Triple(true, false, false), 8 to Triple(false, false, true),
        9 to Triple(true, true, true),
    )

    /** The mode code in a climate message's data (byte 2, low 4 bits), or -1. */
    fun ofData(data: ByteArray): Int = if (data.size >= 2) data[1].toInt() and 0x0F else -1

    /** The code back from the stereo's lights (3 for feet: 3 and 8 light the same); -1 when no code lights that way. */
    fun fromFlags(head: Boolean, level: Boolean, foot: Boolean, maxFront: Boolean = false, auto: Boolean = false): Int = when {
        maxFront && !head && !level && !foot -> 2
        auto && !head && !level && !foot -> 1
        else -> lights.entries.firstOrNull { it.key >= 3 && it.value == Triple(head, level, foot) }?.key ?: if (!head && !level && !foot) 0 else -1
    }
}

/**
 * Where the air goes, as one row of toggles (the owner, Dec 11): one lit at a time from the truck's real state.
 * Windshield alone is front defrost. `key` is its own code, tried first. `codes`: the GM mode codes (GmAir) that are
 * this direction on the truck. The 2020 Silverado has five (vent, bi-level, floor, defog, defrost) and no windshield +
 * face, so the codes with the windshield and something else (6, 9) are defog, feet + windshield; windshield alone (7)
 * is defrost; 3 and 8 are both feet. Compared by code, never by the words (the words for 6 used to say "Windshield",
 * so Feet + windshield never matched and Windshield lit instead).
 */
enum class AirMode(val words: String, val blowing: String, val key: ClimateKey, val icon: String, val codes: Set<Int>) {
    Face("Face", "Face", ClimateKey.Face, "face", setOf(5)),
    FaceFeet("Face + feet", "Face and feet", ClimateKey.FaceFeet, "facefeet", setOf(4)),
    Feet("Feet", "Feet", ClimateKey.Feet, "feet", setOf(3, 8)),
    FeetWindshield("Feet + windshield", "Windshield and feet", ClimateKey.WindshieldFeet, "winfeet", setOf(6, 9)),
    Windshield("Windshield", "Windshield", ClimateKey.FrontDefrost, "defrost", setOf(7));

    companion object {
        fun ofCode(code: Int): AirMode? = entries.firstOrNull { code in it.codes }

        /** The mode the truck shows now, or null (off, not read, or a mode it doesn't say): by GM's code when known. */
        fun of(c: Climate?): AirMode? = c?.let { cl -> if (cl.airMode >= 0) ofCode(cl.airMode) else entries.firstOrNull { it.blowing == cl.blowing } }
        /** The next one round (the bar's Air button). */
        fun next(m: AirMode?): AirMode = entries[((m?.ordinal ?: -1) + 1) % entries.size]
    }
}

/** What happened when Hearth Truck set an air direction or matched the temperatures (said and logged). */
data class Outcome(val ok: Boolean, val words: String, val presses: List<Int>)

/** Where the air goes as one comparable value: GM's mode code (3 and 8 are both feet), else the stereo's words. */
fun airKey(c: Climate?): String? = c?.let { if (it.airMode >= 0) "code ${if (it.airMode == 8) 3 else it.airMode}" else it.blowing.ifBlank { null } }

/**
 * Sets the air direction: nothing if it's already that; otherwise its own code once, and if the truck's state
 * doesn't show it, MODE steps, reading the state after each press and stopping when a press changes where the air
 * goes not at all (only the mode counts: a fan or temperature change in between no longer reads as "MODE worked"),
 * when the modes have come all the way round without it, or after `maxSteps`. `press` sends a code and waits for the
 * truck to answer; `read` is the truck's state now. Never blind repeats.
 */
fun driveAirMode(target: AirMode, read: () -> Climate?, press: (Int) -> Unit, maxSteps: Int = 6): Outcome {
    val sent = mutableListOf<Int>()
    val start = read()
    if (AirMode.of(start) == target) return Outcome(true, "${target.words} is already on", sent)
    press(target.key.code); sent += target.key.code
    val afterOwn = read()
    if (AirMode.of(afterOwn) == target) return Outcome(true, "${target.words} on (code ${target.key.code})", sent)
    val seen = mutableListOf<String?>(airKey(afterOwn))
    repeat(maxSteps) {
        val before = airKey(read())
        press(ClimateKey.ModeUp.code); sent += ClimateKey.ModeUp.code
        val now = read()
        val mode = sent.count { it == ClimateKey.ModeUp.code }
        if (AirMode.of(now) == target) return Outcome(true, "${target.words} on (MODE ×$mode)", sent)
        val k = airKey(now)
        if (k == null || k == before) return Outcome(false, "The air direction didn't change when MODE was pressed, so Hearth Truck stopped. ${target.words} isn't on.", sent)
        if (k in seen) return Outcome(false, "MODE went all the way round (${seen.joinToString(" → ") { it ?: "?" }}) without ${target.words}, so Hearth Truck stopped.", sent)
        seen += k
    }
    return Outcome(false, "${target.words} didn't come up after $maxSteps MODE presses, so Hearth Truck stopped.", sent)
}

/** A temperature's number ("82°F" → 82, "LO"/"HI"/"" → null). */
fun tempNumber(t: String?): Int? = t?.filter { it.isDigit() }?.toIntOrNull()

/**
 * Hearth Truck's own SYNC (the truck has none): steps the passenger temperature to the driver's with the passenger
 * up/down buttons, reading the truck after each press; at most `max` presses; stops when the passenger's doesn't move.
 */
fun matchPassenger(read: () -> Climate?, press: (Int) -> Unit, max: Int = 20): Outcome {
    val sent = mutableListOf<Int>()
    repeat(max) {
        val c = read()
        val d = tempNumber(c?.left); val p = tempNumber(c?.right)
        if (d == null || p == null) return Outcome(false, "The temperatures aren't read (or one is LO/HI), so nothing was matched.", sent)
        if (d == p) return Outcome(true, "Passenger matched to the driver ($d°)", sent)
        val k = if (p < d) ClimateKey.PassengerUp else ClimateKey.PassengerDown
        press(k.code); sent += k.code
        if (tempNumber(read()?.right) == p) return Outcome(false, "The passenger temperature didn't move, so Hearth Truck stopped.", sent)
    }
    return Outcome(tempNumber(read()?.left) == tempNumber(read()?.right), "Stopped after $max presses.", sent)
}

/** Whether a key's button is lit: on in the truck right now, from the stereo's climate packet (null: not read yet). */
fun ClimateKey.lit(c: Climate?): Boolean? = c?.let {
    when (this) {
        ClimateKey.Power -> it.on
        ClimateKey.Ac -> it.ac
        ClimateKey.Recirculate -> it.recirculate
        ClimateKey.FrontDefrost -> AirMode.of(it) == AirMode.Windshield || it.defrost
        ClimateKey.MaxDefrost -> it.maxDefrost
        ClimateKey.RearDefrost -> it.rearDefrost
        ClimateKey.Face -> AirMode.of(it) == AirMode.Face
        ClimateKey.Feet -> AirMode.of(it) == AirMode.Feet
        ClimateKey.FaceFeet -> AirMode.of(it) == AirMode.FaceFeet
        ClimateKey.WindshieldFeet -> AirMode.of(it) == AirMode.FeetWindshield
        else -> false
    }
}

/** Presses the truck's climate buttons through the stereo's CAN app. */
object ClimateSender {
    /** Why the buttons can't work on this head unit (no CAN app), or null when they can. Checked live. */
    fun whyNot(context: Context): String? =
        if (runCatching { context.packageManager.getPackageInfo(ClimateKey.CAN_APP, 0) }.isSuccess) null
        else "This stereo doesn't have the CAN app (${ClimateKey.CAN_APP}) that presses the truck's climate buttons. The stereo's own climate page may still have them."

    /**
     * Sends one press (the CAN app sends press and release itself). Every send goes in the log with its extras and
     * the stereo's climate packet before it and 1.5 s after, so what each button really did can be read back (the
     * owner, Dec 11: "some aren't working").
     */
    fun press(context: Context, key: ClimateKey): Boolean = runCatching {
        val before = TruckData.readings.value.climate
        context.sendBroadcast(Intent(ClimateKey.ACTION).putExtra(ClimateKey.EXTRA, key.code))
        TruckLog.log("climate send: ${key.words} action=${ClimateKey.ACTION} ${ClimateKey.EXTRA}=${key.code} (int) tried=${key.tried} canApp=${runCatching { context.packageManager.getPackageInfo(ClimateKey.CAN_APP, 0).versionName }.getOrDefault("missing")}; before: ${climateWords(before)}")
        android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({
            val after = TruckData.readings.value.climate
            TruckLog.log("climate after ${key.words} (${key.code}): ${climateWords(after)}${if (after == before) " (no change)" else ""}")
        }, 1500)
    }.isSuccess

    /** The climate as one log line (every field), or "not read yet". */
    fun climateWords(c: Climate?): String = c?.toString() ?: "not read yet"

    /** The stereo's own climate page (for "open the stereo's climate page"). */
    fun openStereoClimate(context: Context): Boolean = runCatching {
        context.sendBroadcast(Intent("com.szchoiceway.eventcenter.EventUtils.SHOW_CAR_AIR_EVT"))
    }.isSuccess
}

/**
 * Runs the air-direction toggles and Hearth Truck's own SYNC on the truck: one at a time, off the main thread, each
 * press followed by waiting (up to 1.5 s) for the stereo's climate packet to change. Everything goes in the log.
 */
object ClimateDriver {
    private val busy = java.util.concurrent.atomic.AtomicBoolean(false)
    private val pool = java.util.concurrent.Executors.newSingleThreadExecutor()

    /** Presses and waits for what `watch` picks out of the climate to change (the air direction for MODE). */
    private fun pressAndWait(ctx: Context, code: Int, watch: (Climate?) -> Any? = { it }) {
        val before = watch(TruckData.readings.value.climate)
        val k = ClimateKey.byCode(code) ?: return
        ClimateSender.press(ctx, k)
        // the truck can take a moment to answer a MODE press: up to 2.5 s
        val until = System.currentTimeMillis() + 2500
        while (System.currentTimeMillis() < until && watch(TruckData.readings.value.climate) == before) Thread.sleep(100)
        Thread.sleep(250)
    }

    /** Sets the air direction; `done` gets what happened (on the worker thread). */
    fun setAir(ctx: Context, target: AirMode, done: (Outcome) -> Unit) {
        if (!busy.compareAndSet(false, true)) return
        pool.execute {
            val o = runCatching { driveAirMode(target, { TruckData.readings.value.climate }, { pressAndWait(ctx, it, ::airKey) }) }.getOrElse { Outcome(false, "Couldn't: ${it.message}", emptyList()) }
            TruckLog.log("climate air ${target.words}: ${o.words}; codes ${o.presses}")
            busy.set(false); done(o)
        }
    }

    /** Matches the passenger temperature to the driver's (Hearth Truck's SYNC). */
    fun sync(ctx: Context, done: (Outcome) -> Unit = {}) {
        if (!busy.compareAndSet(false, true)) return
        pool.execute {
            val o = runCatching { matchPassenger({ TruckData.readings.value.climate }, { pressAndWait(ctx, it) }) }.getOrElse { Outcome(false, "Couldn't: ${it.message}", emptyList()) }
            TruckLog.log("climate sync: ${o.words}; codes ${o.presses}")
            busy.set(false); done(o)
        }
    }
}
