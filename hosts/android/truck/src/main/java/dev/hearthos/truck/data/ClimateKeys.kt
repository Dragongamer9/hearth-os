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
    Face(7, "Air to face", "Face"),
    Feet(8, "Air to feet", "Feet"),
    FanDown(9, "Fan down", "Fan −", repeats = true),
    FanUp(10, "Fan up", "Fan +", repeats = true),
    DriverSeatHeat(11, "Driver seat heat", "Seat heat L"),
    DriverSeatCool(12, "Driver seat cool", "Seat cool L"),
    PassengerSeatHeat(13, "Passenger seat heat", "Seat heat R"),
    PassengerSeatCool(14, "Passenger seat cool", "Seat cool R"),
    Sync(16, "SYNC", "SYNC"),
    FrontDefrost(18, "Front defrost", "Front defrost", tried = false),
    MaxDefrost(19, "MAX defrost", "MAX defrost"),
    RearDefrost(20, "Rear defrost", "Rear defrost"),
    Auto(21, "AUTO", "AUTO"),
    Ac(23, "A/C", "A/C"),
    MaxAc(24, "MAX A/C", "MAX A/C"),
    Recirculate(25, "Recirculate", "Recirc"),
    Eco(28, "ECO", "ECO"),
    WindshieldFeet(32, "Air to windshield and feet", "Windshield + feet"),
    FaceFeet(33, "Air to face and feet", "Face + feet", tried = false),
    OutsideAir(35, "Outside air", "Outside air"),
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

/** Whether a key's button is lit: on in the truck right now, from the stereo's climate packet (null: not read yet). */
fun ClimateKey.lit(c: Climate?): Boolean? = c?.let {
    when (this) {
        ClimateKey.Power -> it.on
        ClimateKey.Ac -> it.ac && !it.maxAc
        ClimateKey.MaxAc -> it.maxAc
        ClimateKey.Auto -> it.auto
        ClimateKey.Recirculate -> it.recirculate
        ClimateKey.OutsideAir -> it.on && !it.recirculate
        ClimateKey.FrontDefrost -> it.defrost
        ClimateKey.MaxDefrost -> it.maxDefrost
        ClimateKey.RearDefrost -> it.rearDefrost
        ClimateKey.Sync -> it.sync
        ClimateKey.Eco -> it.eco
        ClimateKey.Face -> it.blowing == "Face"
        ClimateKey.Feet -> it.blowing == "Feet"
        ClimateKey.FaceFeet -> it.blowing == "Face and feet"
        ClimateKey.WindshieldFeet -> it.blowing == "Windshield and feet"
        ClimateKey.DriverSeatHeat -> it.seatHeatLeft > 0
        ClimateKey.PassengerSeatHeat -> it.seatHeatRight > 0
        ClimateKey.DriverSeatCool -> it.seatCoolLeft > 0
        ClimateKey.PassengerSeatCool -> it.seatCoolRight > 0
        else -> false
    }
}

/** Presses the truck's climate buttons through the stereo's CAN app. */
object ClimateSender {
    /** Why the buttons can't work on this head unit (no CAN app), or null when they can. Checked live. */
    fun whyNot(context: Context): String? =
        if (runCatching { context.packageManager.getPackageInfo(ClimateKey.CAN_APP, 0) }.isSuccess) null
        else "This stereo doesn't have the CAN app (${ClimateKey.CAN_APP}) that presses the truck's climate buttons. The stereo's own climate page may still have them."

    /** Sends one press (the CAN app sends press and release itself). */
    fun press(context: Context, key: ClimateKey): Boolean = runCatching {
        context.sendBroadcast(Intent(ClimateKey.ACTION).putExtra(ClimateKey.EXTRA, key.code))
        TruckLog.log("climate: ${key.words} (${key.code})")
    }.isSuccess

    /** The stereo's own climate page (for "open the stereo's climate page"). */
    fun openStereoClimate(context: Context): Boolean = runCatching {
        context.sendBroadcast(Intent("com.szchoiceway.eventcenter.EventUtils.SHOW_CAR_AIR_EVT"))
    }.isSuccess
}
