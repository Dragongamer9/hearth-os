package dev.hearthos.truck.data

import android.content.Context
import android.os.IBinder
import android.os.Parcel
import org.json.JSONObject

/**
 * The head unit's own car service. The owner's screen (Dec 5 logs) is a ZXW GT7 Pro (Qualcomm 685, board
 * FIB-ZXW-002): its CAN box lines are locked to apps, as on most of these. ZXW and KSW firmware keep the CAN box's
 * readings in a system service the radio's own apps ask (on KSW units "wits_pms", whose "mcuJson" status holds
 * carData: speed, rpm, doors, fuel...; Jellepepe/KswCarData reads it the same way). This finds which car services,
 * apps and settings the screen has, asks the KSW-style service when it's there, and turns its carData into readings.
 */
object HeadUnit {
    /** Names of system services that might hold the car's data. */
    private val CAR_WORDS = listOf("wits", "pms", "mcu", "can", "car", "zxw", "ksw", "vehicle", "ivi", "zj")

    /** Every system service's name (reflection on ServiceManager, else the `service list` command). */
    fun services(): List<String> {
        val viaReflection = runCatching {
            val sm = Class.forName("android.os.ServiceManager")
            @Suppress("UNCHECKED_CAST")
            (sm.getMethod("listServices").invoke(null) as Array<String>).toList()
        }.getOrNull()
        if (!viaReflection.isNullOrEmpty()) return viaReflection
        return runCatching {
            Runtime.getRuntime().exec(arrayOf("service", "list")).inputStream.bufferedReader().readLines()
                .mapNotNull { line -> line.substringAfter('\t', "").substringBefore(':').trim().ifEmpty { null } }
        }.getOrDefault(emptyList())
    }

    fun carServices(all: List<String> = services()): List<String> = all.filter { s -> CAR_WORDS.any { s.lowercase().contains(it) } }

    private fun binder(name: String): IBinder? = runCatching {
        val sm = Class.forName("android.os.ServiceManager")
        sm.getMethod("getService", String::class.java).invoke(null, name) as IBinder?
    }.getOrNull()

    /** KSW's service: getStatusString(key) (its 9th call), asked without its AIDL file. */
    fun witsStatus(key: String, service: String = "wits_pms"): String? {
        val b = binder(service) ?: return null
        val data = Parcel.obtain()
        val reply = Parcel.obtain()
        return try {
            data.writeInterfaceToken("com.wits.pms.IPowerManagerAppService")
            data.writeString(key)
            if (!b.transact(IBinder.FIRST_CALL_TRANSACTION + 8, data, reply, 0)) return null
            reply.readException()
            reply.readString()
        } catch (e: Exception) {
            null
        } finally {
            data.recycle()
            reply.recycle()
        }
    }

    /** The car's data as the head unit's service has it (KSW's "mcuJson"), or null. */
    fun mcuJson(): String? = witsStatus("mcuJson")?.replace("\u0000", "")?.takeIf { it.contains("carData") }

    /** Installed apps whose names say they're about the car or its CAN box. */
    fun carApps(context: Context): List<String> = runCatching {
        context.packageManager.getInstalledPackages(0).map { it.packageName }
            .filter { p -> listOf("can", "car", "mcu", "zxw", "ksw", "wits", "ivi", "zj", "vehicle", "launcher").any { p.lowercase().contains(it) } }.sorted()
    }.getOrDefault(emptyList())

    /** System settings whose names mention the car (the radio's apps keep the CAN box's state there on some). */
    fun carSettings(context: Context): List<String> = listOf("system", "global", "secure").flatMap { table ->
        runCatching {
            context.contentResolver.query(android.net.Uri.parse("content://settings/$table"), arrayOf("name", "value"), null, null, null)?.use { c ->
                buildList {
                    while (c.moveToNext()) {
                        val name = c.getString(0) ?: continue
                        if (listOf("ksw", "zxw", "can", "car", "mcu", "wits", "zj").any { name.lowercase().contains(it) }) add("$table/$name = ${c.getString(1)?.take(120)}")
                    }
                }
            } ?: emptyList()
        }.getOrDefault(emptyList())
    }.take(150)

    /** KSW's carData as readings (US units: its speed and distances come in km unless it says miles). */
    fun readings(json: String): Pair<Readings.() -> Readings, List<String>>? {
        val car = runCatching { JSONObject(json).getJSONObject("carData") }.getOrNull() ?: return null
        val miles = car.optInt("distanceUnitType", 0) == 1
        val fahrenheit = car.optInt("temperatureUnitType", 0) == 1
        val names = mutableListOf<String>()
        val speed = if (car.has("speed")) car.optDouble("speed").let { if (miles) it else it * 0.621371 }.also { names.add("speed") } else null
        val rpm = if (car.has("engineTurnS")) car.optDouble("engineTurnS").also { names.add("rpm") } else null
        val outside = if (car.has("airTemperature")) car.optDouble("airTemperature").let { if (fahrenheit) it else it * 9 / 5 + 32 } else null
        val brake = if (car.has("handbrake")) car.optBoolean("handbrake") else null
        // carDoor: a bit for each door (KSW: 0x10 front left, 0x20 front right, 0x40 rear left, 0x80 rear right, 0x08 back)
        val doorBits = if (car.has("carDoor")) car.optInt("carDoor").also { names.add("doors") } else null
        val doors = doorBits?.let { b -> mapOf(Door.FrontLeft to (b and 0x10 != 0), Door.FrontRight to (b and 0x20 != 0), Door.RearLeft to (b and 0x40 != 0), Door.RearRight to (b and 0x80 != 0)) }
        val change: Readings.() -> Readings = {
            copy(
                speedMph = speed ?: speedMph,
                rpm = rpm ?: this.rpm,
                outsideF = outside ?: outsideF,
                parkingBrake = brake ?: parkingBrake,
                doors = doors ?: this.doors,
                tailgateOpen = doorBits?.let { it and 0x08 != 0 } ?: tailgateOpen,
            )
        }
        return change to names
    }

    /** The report's part about the head unit's car service. */
    fun report(context: Context): String = buildString {
        val all = services()
        appendLine("System services: ${all.size} listed")
        appendLine("Car-looking services: ${carServices(all).joinToString().ifEmpty { "none" }}")
        appendLine("KSW service (wits_pms): ${if (binder("wits_pms") != null) "there" else "not there"}")
        appendLine("Its carData: ${mcuJson()?.take(1500) ?: "none"}")
        appendLine()
        appendLine("Car apps:")
        carApps(context).forEach { appendLine("  $it") }
        appendLine()
        appendLine("Car settings:")
        carSettings(context).forEach { appendLine("  $it") }
    }
}
