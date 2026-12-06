package com.szchoiceway.canbus2.bean

import android.os.Parcel
import android.os.Parcelable

/**
 * The stereo's dashboard packet (ZXW head units): its CAN app sends this as "Action_DashboardInfo" /
 * "Extra_DashboardInfo". Android can only open a Parcelable with a class of the same name, so Hearth Truck carries
 * one, reading the fields in the same order the stereo's app writes them (read from its code, Dec 6). Every value is
 * kept as the stereo gave it; StereoFeed decides what's real.
 */
class DashboardInfo() : Parcelable {
    val flags = LinkedHashMap<String, Boolean>()
    val texts = LinkedHashMap<String, String>()
    val numbers = LinkedHashMap<String, Int>()

    constructor(p: Parcel) : this() {
        fun b(n: String) { flags[n] = p.readByte().toInt() != 0 }
        fun s(n: String) { texts[n] = p.readString() ?: "" }
        fun i(n: String) { numbers[n] = p.readInt() }
        b("driverSafetyBelt"); b("passengerSafetyBelt"); b("handbrake")
        s("batteryVoltage"); s("outsideTemperature"); s("drivingMileage"); s("innage")
        i("oilLevelWarning"); i("batteryVoltageWarning"); i("gearInfo")
        for (n in listOf("highBeam", "lowBeam", "frontFogLamp", "rearFogLamp", "leftSignal", "rightSignal", "cleaningFluidStatus", "widthLamp", "backupLamp", "stopLamp", "warningLamp")) b(n)
        for (n in listOf("frontLeftTyrePressure", "frontRightTyrePressure", "rearLeftTyrePressure", "rearRightTyrePressure", "spareTyrePressure", "mileageA", "mileageB", "rangeMile", "totalMile", "oilTemp", "waterTemp", "tirePressureWarning")) s(n)
        i("hangGrade"); i("driveMode")
        s("speed"); s("averageFuelConsumption")
        for (n in listOf("iDistanceUnit", "iFuelConsumptionUnit", "iAverageFuelConsumption", "iInstFuelConsProgress", "iTrip1Time", "iTrip2Time", "iTrip1Mileage", "iTrip2Mileage", "iTrip1RangeMile", "iTrip2RangeMile", "iTrip1AverageFuelCons", "iTrip2AverageFuelCons", "iFLTyrePressureWarn", "iFRTyrePressureWarn", "iRLTyrePressureWarn", "iRRTyrePressureWarn", "iOilLife")) i(n)
        for (n in listOf("curFuelConsumption", "trip1AverageSpeed", "trip2AverageSpeed", "transTemp", "oilPressure", "trip2AverageFuelCons")) s(n)
        i("iCurFuelConsumption"); i("iTrip1AverageSpeed"); i("iTrip2AverageSpeed"); i("iSpeed")
        b("isAutoParkOn"); b("isRadarOn")
        i("iRemainingPower")
        for (n in listOf("isParkingWarn", "isVehicleSystemAlarm", "isAirbagAlarm", "isSystemFailure", "readyStatus", "bCreep", "bVps")) b(n)
        i("chargingLimit")
        b("bEsp"); b("bAbs"); b("bBrakeSysWarning"); b("bBrakeSys")
        numbers["iDifferentialLock"] = p.readByte().toInt()
        i("iAverageFuelConsumptionUnit"); i("iAutoLight")
        s("batteryTemp"); s("trailerTripDistance"); s("trailerGain")
        i("iTrailerBrakeState"); i("iTrailerPercent")
    }

    /** Hearth Truck never sends one. */
    override fun writeToParcel(p: Parcel, f: Int) {
        throw UnsupportedOperationException("Hearth Truck only reads the stereo's dashboard packet")
    }

    override fun describeContents() = 0

    /** What it carries that isn't empty or zero, for the log and the bridge. */
    override fun toString(): String = buildString {
        append("DashboardInfo{")
        append((flags.filterValues { it }.keys.map { it } + texts.filterValues { it.isNotBlank() }.map { "${it.key}=${it.value}" } + numbers.filterValues { it != 0 }.map { "${it.key}=${it.value}" }).joinToString(", "))
        append("}")
    }

    companion object {
        @JvmField
        val CREATOR = object : Parcelable.Creator<DashboardInfo> {
            override fun createFromParcel(p: Parcel) = DashboardInfo(p)
            override fun newArray(n: Int) = arrayOfNulls<DashboardInfo>(n)
        }
    }
}
