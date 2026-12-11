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
    // the air directions: each one's own code is tried once, then MODE steps until the truck shows it (AirMode)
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
 * Where the air goes, as one row of toggles (the owner, Dec 11): one lit at a time from the truck's real state.
 * Windshield alone is front defrost. `key` is its own code, tried first.
 */
enum class AirMode(val words: String, val blowing: String, val key: ClimateKey, val icon: String) {
    Face("Face", "Face", ClimateKey.Face, "face"),
    FaceFeet("Face + feet", "Face and feet", ClimateKey.FaceFeet, "facefeet"),
    Feet("Feet", "Feet", ClimateKey.Feet, "feet"),
    FeetWindshield("Feet + windshield", "Windshield and feet", ClimateKey.WindshieldFeet, "winfeet"),
    Windshield("Windshield", "Windshield", ClimateKey.FrontDefrost, "defrost");

    companion object {
        /** The mode the truck shows now, or null (off, not read, or a mode it doesn't say). */
        fun of(c: Climate?): AirMode? = c?.let { cl -> entries.firstOrNull { it.blowing == cl.blowing } }
        /** The next one round (the bar's Air button). */
        fun next(m: AirMode?): AirMode = entries[((m?.ordinal ?: -1) + 1) % entries.size]
    }
}

/** What happened when Hearth Truck set an air direction or matched the temperatures (said and logged). */
data class Outcome(val ok: Boolean, val words: String, val presses: List<Int>)

/**
 * Sets the air direction: nothing if it's already that; otherwise its own code once, and if the truck's state
 * doesn't show it, MODE steps (at most 6), reading the state after each press and stopping when a press changes
 * nothing. `press` sends a code and waits for the truck to answer; `read` is the truck's state now. Never blind repeats.
 */
fun driveAirMode(target: AirMode, read: () -> Climate?, press: (Int) -> Unit, maxSteps: Int = 6): Outcome {
    val sent = mutableListOf<Int>()
    if (AirMode.of(read()) == target) return Outcome(true, "${target.words} is already on", sent)
    press(target.key.code); sent += target.key.code
    if (AirMode.of(read()) == target) return Outcome(true, "${target.words} on (code ${target.key.code})", sent)
    repeat(maxSteps) {
        val before = read()
        press(ClimateKey.ModeUp.code); sent += ClimateKey.ModeUp.code
        val now = read()
        if (AirMode.of(now) == target) return Outcome(true, "${target.words} on (MODE ×${sent.count { it == ClimateKey.ModeUp.code }})", sent)
        if (now == before) return Outcome(false, "The truck didn't change when MODE was pressed, so Hearth Truck stopped. ${target.words} isn't on.", sent)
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
        ClimateKey.FrontDefrost -> it.blowing == "Windshield" || it.defrost
        ClimateKey.MaxDefrost -> it.maxDefrost
        ClimateKey.RearDefrost -> it.rearDefrost
        ClimateKey.Face -> it.blowing == "Face"
        ClimateKey.Feet -> it.blowing == "Feet"
        ClimateKey.FaceFeet -> it.blowing == "Face and feet"
        ClimateKey.WindshieldFeet -> it.blowing == "Windshield and feet"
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

    private fun pressAndWait(ctx: Context, code: Int) {
        val before = TruckData.readings.value.climate
        val k = ClimateKey.byCode(code) ?: return
        ClimateSender.press(ctx, k)
        val until = System.currentTimeMillis() + 1500
        while (System.currentTimeMillis() < until && TruckData.readings.value.climate == before) Thread.sleep(100)
        Thread.sleep(250)
    }

    /** Sets the air direction; `done` gets what happened (on the worker thread). */
    fun setAir(ctx: Context, target: AirMode, done: (Outcome) -> Unit) {
        if (!busy.compareAndSet(false, true)) return
        pool.execute {
            val o = runCatching { driveAirMode(target, { TruckData.readings.value.climate }, { pressAndWait(ctx, it) }) }.getOrElse { Outcome(false, "Couldn't: ${it.message}", emptyList()) }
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
