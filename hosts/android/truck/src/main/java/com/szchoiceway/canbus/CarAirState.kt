package com.szchoiceway.canbus

import android.os.Parcel
import android.os.Parcelable

/**
 * The stereo's A/C packet (ZXW head units): its CAN app sends this as "com.choiceway.canbus.carairstruct" /
 * "…airstate". Read with a class of the same name, in the order the stereo's app writes it (from its code, Dec 6).
 */
class CarAirState() : Parcelable {
    val flags = LinkedHashMap<String, Boolean>()
    val texts = LinkedHashMap<String, String>()
    val numbers = LinkedHashMap<String, Int>()

    constructor(p: Parcel) : this() {
        fun b(n: String) { flags[n] = p.readByte().toInt() != 0 }
        fun s(n: String) { texts[n] = p.readString() ?: "" }
        fun i(n: String) { numbers[n] = p.readInt() }
        b("bAirOn")
        b("bAcOn")
        b("bOutCircleOn")
        b("bBigAutoOn")
        b("bSmallAutoOn")
        b("bDualOn")
        b("bMaxFrontOn")
        b("bRearOn")
        b("bFunDirectHead")
        b("bFunDirectLevel")
        b("bFunDirectFoot")
        b("bAcMax")
        i("byFunStrength")
        s("m_byLeftTemp")
        s("m_byRighTemp")
        i("m_byTempUnit")
        b("bRearLock")
        b("bHuaFenOn")
        i("byLeftColdLevel")
        i("byRightColdLevel")
        b("bAQSInCircle")
        i("bLeftSeatHotLevel")
        i("bRightSeatHotLevel")
        i("byMaxFunStrengthStall")
        b("bFunStrengthAuto")
        b("bSmallAutoHide")
        b("bDualHide")
        b("bFrontHotOn")
        b("bNanoeOn")
        b("bFanAuto")
        b("bFanDirection")
        b("bZone")
        i("byLeftKnobsAdjustMode")
        i("byRightKnobsAdjustMode")
        b("bQuickCooling")
        b("bQuickHeating")
        i("byRearFunStrength")
        s("m_byRearLeftTemp")
        s("m_byRearRighTemp")
        i("bRearMaxFanLevel")
        b("bMaxFrontOnHide")
        b("bSyncIconShow")
        i("m_OutSideTemp")
        b("bShowLeftAQS")
        b("bShowRightAQS")
        i("byLeftAQSLevel")
        i("byRightAQSLevel")
        b("bECOOn")
        i("byAirMode")
        p.createByteArray()
        p.createByteArray()
        b("bRearAutoOn")
        b("bRearAirOn")
        b("bRearFunDirectLevel")
        b("bRearFunDirectFoot")
        b("bFunDirectHeadFoot")
        b("bFunDirectLevelFoot")
        b("bAjustAirSoft")
        b("bAjustAirFast")
        b("bAjustAirAutoInOut")
        b("bTempLevel")
        i("bMaxFanLevel")
        b("bRearFunDirectHead")
        b("bAutoBaiDong")
        b("bRequestShowAirInfo")
        b("bWheelHeat")
        b("bLeftAuto")
        b("bRightAuto")
        b("bLeftFULL")
        b("bRightFULL")
        b("bMONO")
        b("bFunDirectHead_Right")
        b("bFunDirectLevel_Right")
        b("bFunDirectFoot_Right")
        b("bESP")
        b("bDoorLock")
    }

    /** Hearth Truck never sends one. */
    override fun writeToParcel(p: Parcel, f: Int) {
        throw UnsupportedOperationException("Hearth Truck only reads the stereo's A/C packet")
    }

    override fun describeContents() = 0

    override fun toString(): String = "CarAirState{" + (flags.filterValues { it }.keys.toList() + texts.filterValues { it.isNotBlank() }.map { "${it.key}=${it.value}" } + numbers.filterValues { it != 0 }.map { "${it.key}=${it.value}" }).joinToString(", ") + "}"

    companion object {
        @JvmField
        val CREATOR = object : Parcelable.Creator<CarAirState> {
            override fun createFromParcel(p: Parcel) = CarAirState(p)
            override fun newArray(n: Int) = arrayOfNulls<CarAirState>(n)
        }
    }
}
