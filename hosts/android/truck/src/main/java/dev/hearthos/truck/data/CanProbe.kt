package dev.hearthos.truck.data

import java.io.File

/**
 * Find truck data: what this head unit lets an app see of its CAN box. These screens' CAN boxes talk to the radio's
 * chip over a serial line, and which one (and whether an app may read it) differs from one model to the next. This
 * looks at the serial lines and the system's settings that name the box, and records a few seconds of raw bytes
 * from any line it may read, for the report the owner sends so the box can be decoded.
 */
object CanProbe {
    data class Port(val path: String, val readable: Boolean)

    data class Found(val ports: List<Port>, val properties: List<String>, val sample: Map<String, String>) {
        /** The CAN box is reachable when a serial line can be read. */
        val reachable: Boolean get() = ports.any { it.readable }
        val words: String get() = when {
            reachable -> "Found · decoding"
            properties.isNotEmpty() -> "There, but locked"
            else -> "Not found"
        }
    }

    private val PORT_NAMES = listOf("ttyS", "ttyMT", "ttyHS", "ttyUSB", "ttyACM", "ttyGS", "ttyMSM")

    fun ports(dev: File = File("/dev")): List<Port> =
        (dev.listFiles() ?: emptyArray()).filter { f -> PORT_NAMES.any { f.name.startsWith(it) } }.sortedBy { it.name }.map { Port(it.path, it.canRead()) }

    /** System settings that mention the CAN box (canbus type, protocol, car model). */
    fun properties(): List<String> = runCatching {
        Runtime.getRuntime().exec(arrayOf("getprop")).inputStream.bufferedReader().readLines()
    }.getOrDefault(emptyList()).filter { line -> listOf("can", "car", "mcu").any { line.lowercase().contains(it) } }.take(60)

    /** Up to `seconds` of bytes from each readable line, as hex. */
    fun sample(ports: List<Port>, seconds: Int = 3): Map<String, String> = ports.filter { it.readable }.take(4).associate { p ->
        p.path to runCatching {
            File(p.path).inputStream().use { input ->
                val until = System.currentTimeMillis() + seconds * 1000
                val out = StringBuilder()
                val buf = ByteArray(256)
                while (System.currentTimeMillis() < until && out.length < 8000) {
                    if (input.available() > 0) {
                        val n = input.read(buf)
                        for (i in 0 until n) out.append("%02X ".format(buf[i]))
                    } else Thread.sleep(20)
                }
                out.toString().trim()
            }
        }.getOrElse { "couldn't read: ${it.message}" }
    }

    fun look(): Found {
        val ports = ports()
        return Found(ports, properties(), sample(ports))
    }

    /** The report the owner sends: what was found and the raw bytes, nothing personal. */
    /**
     * The car-data apps head units ship (FYT/SYU, Topway TS, Microntek, Hiworld and Raise CAN boxes): which of them
     * this screen has says which platform it is and where its CAN box readings can be asked for.
     */
    val CAR_APPS = listOf(
        "com.syu.ms", "com.syu.canbus", "com.syu.carinfo", "com.syu.bt", "com.fyt.car", "com.fyt.boot",
        "com.ts.MainUI", "com.ts.can", "com.tw.service", "com.tw.canbus", "com.microntek.canbusdisplay", "com.microntek.service",
        "com.hiworld.canbus", "com.raise.canbus", "com.android.canbus", "com.nwd.can.setting", "com.zjinnova.zlink",
    )

    /** Which of [CAR_APPS] are on this screen, with their versions. */
    fun carApps(pm: android.content.pm.PackageManager): List<String> = CAR_APPS.mapNotNull { p ->
        runCatching { pm.getPackageInfo(p, 0).let { "$p ${it.versionName ?: ""}".trim() } }.getOrNull()
    }

    fun report(found: Found, readings: Readings, model: String, android: String, apps: List<String> = emptyList()): String = buildString {
        appendLine("Hearth Truck · Find truck data report")
        appendLine("Head unit: $model · Android $android")
        appendLine("Board: ${android.os.Build.BOARD} · ${android.os.Build.HARDWARE} · ${android.os.Build.DISPLAY}")
        appendLine()
        appendLine("Car-data apps on this screen:")
        apps.forEach { appendLine("  $it") }
        if (apps.isEmpty()) appendLine("  none of the known ones")
        appendLine()
        appendLine("Serial lines:")
        found.ports.forEach { appendLine("  ${it.path} ${if (it.readable) "readable" else "locked"}") }
        if (found.ports.isEmpty()) appendLine("  none")
        appendLine()
        appendLine("System settings that mention the box:")
        found.properties.forEach { appendLine("  $it") }
        if (found.properties.isEmpty()) appendLine("  none")
        appendLine()
        appendLine("Raw bytes:")
        found.sample.forEach { (p, hex) -> appendLine("  $p: $hex") }
        if (found.sample.isEmpty()) appendLine("  none readable")
        appendLine()
        appendLine("Readings now:")
        READING_NAMES.forEach { (k, words) -> appendLine("  $words: ${readings.from[k]?.words ?: "not read yet"}") }
    }
}
