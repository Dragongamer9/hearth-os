package dev.hearthos.truck.data

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter

/**
 * The truck's readings as the stereo's own CAN app passes them around (ZXW head units: com.szchoiceway.canbus, the
 * GM parser BuickCanParase, read from the app's code, Dec 6). It decodes the CAN box and broadcasts:
 *  - MCU_CAR_CAN_INFO, "EventUtils.CAR_CAN_DATA" = [speed km/h, rpm high byte, rpm low byte]
 *    (the owner's truck idling: 00 02 77 = stopped, 631 rpm)
 *  - ACCORD_DOOR_INFO, "EventUtils.CAR_DOOR_DATA" = one byte: bit 7 front left, 6 front right, 5 rear left,
 *    4 rear right, 3 tailgate, 2 hood (the stereo's own door window reads it this way)
 *  - CAN_CAR_OUT_SIDE_TEMP_EVT, "…_EXTRA_STR" = the outside temperature as text ("5°C" or "41°F")
 *  - CAR_RIGHT_SIGH_EVT, an int: 128 right signal, 64 left, 192 hazards
 *  - com.choiceway.canbus.carairstruct, a CarAirState packet (the climate control), opened like DashboardInfo
 *  - MCU_CAR_CAN_RADAR_INFO, "EventUtils.CAR_CAN_DATA": the rear parking sensors in bytes 5–8 while backing up
 *  - Action_DashboardInfo, a DashboardInfo packet (fuel, temperatures, tires, lights…): opened with Hearth Truck's
 *    own class of that name. On the owner's truck it carries coolant ("177 °F"), transmission ("186 °F") and oil
 *    pressure ("23.2 PSI"); fuel, battery and outside are "--" (none) and oil temperature -40 °F (not reported)
 * Nothing is asked of the stereo: Hearth Truck only listens, so it can't change anything on it.
 */
object StereoFeed {
    const val CAN_INFO = "com.szchoiceway.eventcenter.EventUtils.MCU_CAR_CAN_INFO"
    const val CAN_DATA = "EventUtils.CAR_CAN_DATA"
    const val DOOR_INFO = "com.szchoiceway.eventcenter.EventUtils.ACCORD_DOOR_INFO"
    const val DOOR_DATA = "EventUtils.CAR_DOOR_DATA"
    const val OUTSIDE = "com.choiceway.eventcenter.CanUtils.CAN_CAR_OUT_SIDE_TEMP_EVT"
    const val OUTSIDE_TEXT = "com.choiceway.eventcenter.CanUtils.CAN_CAR_OUT_SIDE_TEMP_EVT_EXTRA_STR"
    const val SIGNAL = "com.szchoiceway.eventcenter.EventUtils.CAR_RIGHT_SIGH_EVT"
    const val SIGNAL_EXTRA = "com.szchoiceway.eventcenter.EventUtils.CAR_RIGHT_SIGH_EVT_TRA"
    const val CLIMATE = "com.choiceway.canbus.carairstruct"
    const val CLIMATE_EXTRA = "com.choiceway.canbus.carairstruct.airstate"
    const val RADAR = "com.szchoiceway.eventcenter.EventUtils.MCU_CAR_CAN_RADAR_INFO"
    const val DASHBOARD = "Action_DashboardInfo"
    const val DASHBOARD_EXTRA = "Extra_DashboardInfo"

    /** The stereo's last dashboard packet (what it carries, for the log and Find truck data). */
    @Volatile var dashboard: String = ""
        private set
    private const val MPH_PER_KMH = 0.621371

    /** Speed (mph) and rpm from CAR_CAN_DATA; null when it's too short. */
    fun speedRpm(b: ByteArray?): Pair<Double, Double>? {
        if (b == null || b.size < 3) return null
        val kmh = (b[0].toInt() and 0xFF).toDouble()
        val rpm = (((b[1].toInt() and 0xFF) shl 8) or (b[2].toInt() and 0xFF)).toDouble()
        return kmh * MPH_PER_KMH to rpm
    }

    /**
     * A dashboard value as the stereo writes it ("177 °F", "23.2 PSI", "12.6 V", "--" for none) in US units, or null
     * when it has none. -40 °F (or °C) is what it shows for a sensor that isn't reported (a raw zero), so that's none too.
     */
    fun temperatureF(t: String?): Double? {
        val (n, unit) = numberUnit(t) ?: return null
        if (n == -40.0) return null
        return when {
            unit.contains("C") -> n * 9 / 5 + 32
            unit.contains("F") -> n
            else -> null
        }
    }

    fun pressurePsi(t: String?): Double? {
        val (n, unit) = numberUnit(t) ?: return null
        return when {
            unit.contains("PSI") -> n
            unit.contains("KPA") -> n * 0.145038
            unit.contains("BAR") -> n * 14.5038
            else -> null
        }
    }

    fun volts(t: String?): Double? = numberUnit(t)?.takeIf { it.second.startsWith("V") && it.first in 5.0..20.0 }?.first

    fun percent(t: String?): Double? = numberUnit(t)?.takeIf { it.second.startsWith("%") && it.first in 0.0..100.0 }?.first

    private fun numberUnit(t: String?): Pair<Double, String>? {
        val m = Regex("""^\s*(-?\d+(?:\.\d+)?)\s*(.*)$""").find(t ?: return null) ?: return null
        val n = m.groupValues[1].toDoubleOrNull() ?: return null
        return n to m.groupValues[2].trim().uppercase()
    }

    /** What the dashboard packet tells, as a change to the readings and the names it filled (only real values). */
    fun fromDashboard(texts: Map<String, String>, numbers: Map<String, Int>): Pair<Readings.() -> Readings, List<String>> {
        val coolant = temperatureF(texts["waterTemp"])
        val trans = temperatureF(texts["transTemp"])
        val oil = pressurePsi(texts["oilPressure"])
        val battery = volts(texts["batteryVoltage"])
        val outside = temperatureF(texts["outsideTemperature"])
        val fuel = percent(texts["innage"])
        val oilLife = numbers["iOilLife"]?.takeIf { it in 1..100 }?.toDouble()
        val names = buildList {
            if (coolant != null) add("coolant"); if (trans != null) add("trans"); if (oil != null) add("oil")
            if (battery != null) add("battery"); if (outside != null) add("outside"); if (fuel != null) add("fuel")
            if (oilLife != null) add("oillife")
        }
        val change: Readings.() -> Readings = {
            copy(
                coolantF = coolant ?: coolantF, transF = trans ?: transF, oilPsi = oil ?: oilPsi, batteryV = battery ?: batteryV,
                outsideF = outside ?: outsideF, fuelPct = fuel ?: fuelPct, oilLifePct = oilLife ?: oilLifePct,
            )
        }
        return change to names
    }

    /** The turn signal value: 128 right, 64 left, 192 both (hazards). */
    fun signal(v: Int): String = when (v and 0xC0) { 0xC0 -> "hazards"; 0x80 -> "right"; 0x40 -> "left"; else -> "" }

    /** The stereo's A/C packet as a Climate. */
    fun climate(flags: Map<String, Boolean>, texts: Map<String, String>, numbers: Map<String, Int>): Climate {
        val head = flags["bFunDirectHead"] == true
        val level = flags["bFunDirectLevel"] == true
        val feet = flags["bFunDirectFoot"] == true
        // GM's mode code, worked back from the flags exactly as the stereo's CAN app set them (GmAir); the air
        // directions compare this code, not the words
        val airMode = GmAir.fromFlags(head, level, feet, maxFront = flags["bMaxFrontOn"] == true, auto = flags["bFanDirection"] == true)
        val blowing = AirMode.ofCode(airMode)?.blowing ?: when {
            head && feet -> "Windshield and feet"
            head -> "Windshield"
            level && feet -> "Face and feet"
            level -> "Face"
            feet -> "Feet"
            else -> ""
        }
        return Climate(
            on = flags["bAirOn"] == true, ac = flags["bAcOn"] == true, auto = flags["bBigAutoOn"] == true || flags["bSmallAutoOn"] == true,
            fan = numbers["byFunStrength"] ?: 0, left = texts["m_byLeftTemp"].orEmpty(), right = texts["m_byRighTemp"].orEmpty(),
            recirculate = flags["bOutCircleOn"] == false && flags["bAirOn"] == true, defrost = flags["bFrontHotOn"] == true, blowing = blowing,
            // MAX defrost (19) works on the truck (the owner, Dec 11); bMaxFrontOn is its light; bFrontHotOn front defrost
            maxAc = flags["bAcMax"] == true, maxDefrost = flags["bMaxFrontOn"] == true, rearDefrost = flags["bRearOn"] == true,
            sync = flags["bDualOn"] == true, eco = flags["bECOOn"] == true,
            seatHeatLeft = numbers["bLeftSeatHotLevel"] ?: 0, seatHeatRight = numbers["bRightSeatHotLevel"] ?: 0,
            seatCoolLeft = numbers["byLeftColdLevel"] ?: 0, seatCoolRight = numbers["byRightColdLevel"] ?: 0,
            airMode = airMode,
            fanMax = (numbers["bMaxFanLevel"] ?: 0).takeIf { it in 1..12 } ?: (numbers["byMaxFunStrengthStall"] ?: 0).takeIf { it in 1..12 } ?: 8,
        )
    }

    /** The rear parking sensors from the stereo's radar message (bytes 5–8: -1 nothing, else 11, 31, 41… by closeness). */
    fun parkRear(b: ByteArray?): List<Int>? {
        if (b == null || b.size < 9) return null
        val steps = listOf(-1, 11, 31, 41, 51, 61, 81, 111)
        return (5..8).map { k -> steps.indexOf(b[k].toInt()).coerceAtLeast(0) }
    }

    data class Doors(val doors: Map<Door, Boolean>, val tailgate: Boolean, val hood: Boolean)

    /** The door byte, opened up. */
    fun doors(v: Int): Doors {
        fun on(bit: Int) = (v shr bit) and 1 == 1
        return Doors(
            mapOf(Door.FrontLeft to on(7), Door.FrontRight to on(6), Door.RearLeft to on(5), Door.RearRight to on(4)),
            tailgate = on(3),
            hood = on(2),
        )
    }

    private fun doorByte(i: Intent): Int? {
        val e = i.extras ?: return null
        @Suppress("DEPRECATION")
        return when (val v = runCatching { e.get(DOOR_DATA) }.getOrNull()) {
            is Byte -> v.toInt() and 0xFF
            is Int -> v and 0xFF
            else -> null
        }
    }

    private var receiver: BroadcastReceiver? = null
    private var loggedAt = 0L
    private var failures = 0

    /** Starts listening (once, for as long as the app runs). */
    fun start(context: Context) {
        // the box's own messages too (every kind it sends, not only the ones the stereo passes on)
        CanBox.start(context)
        if (receiver != null) return
        val r = object : BroadcastReceiver() {
            override fun onReceive(c: Context?, i: Intent?) {
                i ?: return
                runCatching {
                    when (i.action) {
                        CAN_INFO -> speedRpm(i.getByteArrayExtra(CAN_DATA))?.let { (mph, rpm) ->
                            TruckData.put(Source.CanBox, { copy(speedMph = mph, rpm = rpm) }, listOf("speed", "rpm"))
                        }
                        DASHBOARD -> {
                            i.setExtrasClassLoader(StereoFeed::class.java.classLoader)
                            @Suppress("DEPRECATION")
                            val d = i.getParcelableExtra<com.szchoiceway.canbus2.bean.DashboardInfo>(DASHBOARD_EXTRA)
                            val now = d?.toString() ?: ""
                            if (now.isNotEmpty() && now != dashboard) {
                                dashboard = now
                                // into the log at most twice a minute (it changes with every mph)
                                val t = System.currentTimeMillis()
                                if (t - loggedAt > 30_000) { loggedAt = t; TruckLog.log("stereo dashboard: $now") }
                            }
                            d?.let { fromDashboard(it.texts, it.numbers) }?.let { (change, names) -> if (names.isNotEmpty()) TruckData.put(Source.CanBox, change, names) }
                        }
                        OUTSIDE -> temperatureF(i.getStringExtra(OUTSIDE_TEXT))?.let { f ->
                            TruckData.put(Source.CanBox, { copy(outsideF = f) }, listOf("outside"))
                        }
                        SIGNAL -> {
                            val v = i.getIntExtra(SIGNAL_EXTRA, -1)
                            if (v >= 0) TruckData.put(Source.CanBox, { copy(turnSignal = signal(v)) }, listOf("signal"))
                        }
                        CLIMATE -> {
                            i.setExtrasClassLoader(StereoFeed::class.java.classLoader)
                            @Suppress("DEPRECATION")
                            i.getParcelableExtra<com.szchoiceway.canbus.CarAirState>(CLIMATE_EXTRA)?.let { a ->
                                val c = climate(a.flags, a.texts, a.numbers)
                                // the raw packet in the log whenever it changes (to check what each climate button did)
                                if (c != TruckData.readings.value.climate) TruckLog.log("stereo climate packet: $a")
                                TruckData.put(Source.CanBox, { copy(climate = c) }, listOf("climate"))
                            }
                        }
                        RADAR -> parkRear(i.getByteArrayExtra(CAN_DATA))?.let { p -> TruckData.put(Source.CanBox, { copy(parkRear = p) }, listOf("park")) }
                        DOOR_INFO -> doorByte(i)?.let { v ->
                            val d = doors(v)
                            TruckData.put(Source.CanBox, { copy(doors = d.doors, tailgateOpen = d.tailgate, hoodOpen = d.hood) }, listOf("doors"))
                        }
                    }
                }.onFailure { if (failures++ < 5) TruckLog.log("stereo feed: couldn't read ${i.action}: ${it.message}") }
            }
        }
        val f = IntentFilter().apply { addAction(CAN_INFO); addAction(DOOR_INFO); addAction(DASHBOARD); addAction(OUTSIDE); addAction(SIGNAL); addAction(CLIMATE); addAction(RADAR) }
        runCatching {
            if (android.os.Build.VERSION.SDK_INT >= 33) context.registerReceiver(r, f, Context.RECEIVER_EXPORTED) else context.registerReceiver(r, f)
            receiver = r
            TruckLog.log("stereo feed: listening for the stereo's speed, rpm and doors")
        }.onFailure { TruckLog.log("stereo feed: couldn't listen: ${it.message}") }
    }
}
