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
 *  - Action_DashboardInfo, a DashboardInfo packet (fuel, temperatures, tires, lights…): opened with Hearth Truck's
 *    own class of that name and written to the log, so its units can be checked before any of it is shown
 * Nothing is asked of the stereo: Hearth Truck only listens, so it can't change anything on it.
 */
object StereoFeed {
    const val CAN_INFO = "com.szchoiceway.eventcenter.EventUtils.MCU_CAR_CAN_INFO"
    const val CAN_DATA = "EventUtils.CAR_CAN_DATA"
    const val DOOR_INFO = "com.szchoiceway.eventcenter.EventUtils.ACCORD_DOOR_INFO"
    const val DOOR_DATA = "EventUtils.CAR_DOOR_DATA"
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
                        }
                        DOOR_INFO -> doorByte(i)?.let { v ->
                            val d = doors(v)
                            TruckData.put(Source.CanBox, { copy(doors = d.doors, tailgateOpen = d.tailgate, hoodOpen = d.hood) }, listOf("doors"))
                        }
                    }
                }.onFailure { if (failures++ < 5) TruckLog.log("stereo feed: couldn't read ${i.action}: ${it.message}") }
            }
        }
        val f = IntentFilter().apply { addAction(CAN_INFO); addAction(DOOR_INFO); addAction(DASHBOARD) }
        runCatching {
            if (android.os.Build.VERSION.SDK_INT >= 33) context.registerReceiver(r, f, Context.RECEIVER_EXPORTED) else context.registerReceiver(r, f)
            receiver = r
            TruckLog.log("stereo feed: listening for the stereo's speed, rpm and doors")
        }.onFailure { TruckLog.log("stereo feed: couldn't listen: ${it.message}") }
    }
}
