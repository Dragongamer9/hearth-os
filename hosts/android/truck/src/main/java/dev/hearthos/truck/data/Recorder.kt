package dev.hearthos.truck.data

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** What a recording can hold, by name, with how to read it from [Readings]. */
val RECORDABLE: List<Triple<String, String, (Readings) -> Double?>> = listOf(
    Triple("speed", "Speed (mph)", { r: Readings -> r.speedMph }),
    Triple("rpm", "Engine rpm", { r: Readings -> r.rpm }),
    Triple("coolant", "Coolant (°F)", { r: Readings -> r.coolantF }),
    Triple("trans", "Transmission (°F)", { r: Readings -> r.transF }),
    Triple("oil", "Oil pressure (psi)", { r: Readings -> r.oilPsi }),
    Triple("battery", "Battery (V)", { r: Readings -> r.batteryV }),
    Triple("fuel", "Fuel (%)", { r: Readings -> r.fuelPct }),
)

/** One row of a recording as CSV (empty where a reading wasn't there). */
fun csvRow(seconds: Double, values: List<Double?>): String = (listOf("%.1f".format(Locale.US, seconds)) + values.map { v -> v?.let { "%.2f".format(Locale.US, it) } ?: "" }).joinToString(",")

/** Reads a recording back: the header names and each column's numbers (null where empty). */
fun readCsv(text: String): Pair<List<String>, List<List<Double?>>> {
    val lines = text.lines().filter { it.isNotBlank() }
    if (lines.isEmpty()) return emptyList<String>() to emptyList()
    val head = lines.first().split(',')
    val rows = lines.drop(1).map { line -> line.split(',').map { it.toDoubleOrNull() } }
    return head to head.indices.map { i -> rows.map { it.getOrNull(i) } }
}

/**
 * Records chosen readings once a second into `recordings/<date>.csv` while it's on, so it keeps going when the
 * page changes. Each row is appended as it comes, so a crash keeps everything up to it.
 */
class Recorder(private val dir: File) {
    data class Now(val file: File, val names: List<String>, val started: Long, val rows: Int)

    private val _now = MutableStateFlow<Now?>(null)
    val now: StateFlow<Now?> = _now
    private var job: Job? = null

    fun list(): List<File> = (dir.listFiles { f -> f.name.endsWith(".csv") } ?: emptyArray()).sortedByDescending { it.name }

    fun start(scope: CoroutineScope, names: List<String>): Result<Unit> = runCatching {
        stop()
        dir.mkdirs()
        val picked = RECORDABLE.filter { it.first in names }
        require(picked.isNotEmpty()) { "pick at least one reading" }
        val file = File(dir, SimpleDateFormat("yyyy-MM-dd-HHmmss", Locale.US).format(Date()) + ".csv")
        file.writeText((listOf("seconds") + picked.map { it.second }).joinToString(",") + "\n")
        val started = System.currentTimeMillis()
        _now.value = Now(file, picked.map { it.first }, started, 0)
        job = scope.launch {
            var rows = 0
            while (isActive) {
                val r = TruckData.readings.value
                file.appendText(csvRow((System.currentTimeMillis() - started) / 1000.0, picked.map { it.third(r) }) + "\n")
                rows++
                _now.value = _now.value?.copy(rows = rows)
                delay(1000)
            }
        }
    }

    fun stop() {
        job?.cancel(); job = null
        _now.value = null
    }
}
