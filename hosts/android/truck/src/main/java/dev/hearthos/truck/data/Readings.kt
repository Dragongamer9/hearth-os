package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** Where a reading came from. */
enum class Source(val words: String) { None("Not read yet"), CanBox("CAN box"), Obd("OBD-II adapter"), Gps("GPS"),
    /** Heard on the truck's CAN bus at the OBD port (the adapter listening), decoded with opendbc's GM file. */
    CanSniff("CAN bus (OBD port)"),
    /** A USB CAN adapter (slcan) on the CAN wires behind the stereo: no OBD port needed. */
    UsbCan("USB CAN adapter"),
    /** The CAN box, answering Hearth Truck's request for a reading (its data request; nothing else is sent). */
    CanBoxAsked("CAN box (asked)"),
    /** GM's own reads (service 22) to a body module over the OBD-II adapter (tire pressures from the BCM). */
    ObdGm("OBD (GM)") }

enum class Wheel(val words: String) { FrontLeft("Front left"), FrontRight("Front right"), RearLeft("Rear left"), RearRight("Rear right") }
enum class Door(val words: String) { FrontLeft("Front left door"), FrontRight("Front right door"), RearLeft("Rear left door"), RearRight("Rear right door") }

data class Tire(val psi: Double, val tempF: Double? = null)

/** The climate control as the stereo shows it (temperatures as it writes them: "72°F", "LO", "HI"). */
data class Climate(
    val on: Boolean,
    val ac: Boolean,
    val auto: Boolean,
    val fan: Int,
    val left: String,
    val right: String,
    val recirculate: Boolean,
    val defrost: Boolean,
    /** Where the air goes: "Face", "Feet", "Face and feet", "Windshield and feet"… or "" when it doesn't say. */
    val blowing: String,
    val maxAc: Boolean = false,
    val maxDefrost: Boolean = false,
    val rearDefrost: Boolean = false,
    /** SYNC / Dual (the same button on GM). */
    val sync: Boolean = false,
    val eco: Boolean = false,
    /** Seat heat and cool levels, 0 off … 3. */
    val seatHeatLeft: Int = 0,
    val seatHeatRight: Int = 0,
    val seatCoolLeft: Int = 0,
    val seatCoolRight: Int = 0,
    /** The fan's top step (the stereo says; 8 when it doesn't). */
    val fanMax: Int = 8,
    /** GM's air mode code (GmAir: 0–9, as the CAN box sends it), worked back from the stereo's flags; -1 not known. */
    val airMode: Int = -1,
)

/**
 * Everything the app knows about the truck right now. Null means it hasn't been read (never a guess: the screens
 * say "not read yet" for it). All in US units: mph, °F, psi, gallons, miles.
 */
data class Readings(
    val speedMph: Double? = null,
    /** The GPS's own speed (mph), kept apart so the speed can be shown from the truck or the GPS. */
    val gpsMph: Double? = null,
    val gear: String? = null,
    val rpm: Double? = null,
    val fuelPct: Double? = null,
    val coolantF: Double? = null,
    val transF: Double? = null,
    val oilPsi: Double? = null,
    val batteryV: Double? = null,
    val oilLifePct: Double? = null,
    val outsideF: Double? = null,
    val odometerMi: Double? = null,
    /** Gallons an hour the engine is burning (for mpg). */
    val fuelGph: Double? = null,
    val tires: Map<Wheel, Tire> = emptyMap(),
    val doors: Map<Door, Boolean> = emptyMap(),
    val tailgateOpen: Boolean? = null,
    val hoodOpen: Boolean? = null,
    val lowBeams: Boolean? = null,
    val parkingBrake: Boolean? = null,
    val driveMode: String? = null,
    val towHaul: Boolean? = null,
    val trailerPlugged: Boolean? = null,
    val checkEngine: Boolean? = null,
    val loadPct: Double? = null,
    val throttlePct: Double? = null,
    val intakeF: Double? = null,
    val oilTempF: Double? = null,
    val runMinutes: Double? = null,
    val milesSinceCleared: Double? = null,
    val milesWithLight: Double? = null,
    /** "left", "right", "hazards" or "" (off); null when not read. */
    val turnSignal: String? = null,
    val climate: Climate? = null,
    /** The rear parking sensors while backing up: how close each of the four sees something (0 nothing … 7 closest). */
    val parkRear: List<Int>? = null,
    /** The steering wheel's angle (degrees, left negative as GM sends it); heard on the CAN bus. */
    val steeringDeg: Double? = null,
    val brakePressed: Boolean? = null,
    /** The accelerator pedal (%). */
    val pedalPct: Double? = null,
    /** Each wheel's own speed (mph). */
    val wheelMph: Map<Wheel, Double> = emptyMap(),
    val driverBelt: Boolean? = null,
    val passengerBelt: Boolean? = null,
    val highBeams: Boolean? = null,
    val cruiseOn: Boolean? = null,
    val cruiseSetMph: Double? = null,
    /** "Off", "Accessory", "Run", "Crank Request" (the body computer's power mode). */
    val powerMode: String? = null,
    /** Sideways pull (g). */
    val lateralG: Double? = null,
    /** The transmission's gear number (1–6 on the 6L90), from GM's own reading. */
    val gearNumber: Int? = null,
    /** Where each reading came from (by name), for Find truck data. */
    val from: Map<String, Source> = emptyMap(),
    /** When anything last came in (ms since 1970), 0 for never. */
    val updatedAt: Long = 0,
    /** When each reading last came in, by name ("speed", "gpsspeed", "gear"…; ms since 1970): Theater's Pause video
     *  while driving trusts only fresh ones (DriveGate). */
    val seenAt: Map<String, Long> = emptyMap(),
    /** When the fuel level was last read (ms since 1970), 0 for never: the Fueling up button tells live from old by it. */
    val fuelAt: Long = 0,
) {
    val anyDoorOpen: Boolean get() = doors.values.any { it } || tailgateOpen == true || hoodOpen == true
    val hasAnything: Boolean get() = updatedAt > 0
}

/** The readings as they come in, from whichever source has them (a process-wide resource). */
object TruckData {
    private val state = MutableStateFlow(Readings())
    val readings: StateFlow<Readings> = state.asStateFlow()

    /** A source tells what it read; the rest stays as it was. */
    fun put(source: Source, change: Readings.() -> Readings, names: List<String>) {
        state.update { r ->
            val next = r.change()
            val now = System.currentTimeMillis()
            next.copy(from = r.from + names.associateWith { source }, updatedAt = now, fuelAt = if ("fuel" in names) now else r.fuelAt, seenAt = r.seenAt + names.associateWith { now })
        }
    }

    /** Forgets everything (a source went away and nothing else has it). */
    fun clear() {
        state.value = Readings()
    }
}

/** The names Find truck data lists, in its order, with how each is said. */
val READING_NAMES = listOf(
    "speed" to "Speed", "rpm" to "Engine rpm", "coolant" to "Coolant", "trans" to "Transmission temp",
    "oil" to "Oil pressure", "battery" to "Battery", "fuel" to "Fuel", "doors" to "Doors", "tires" to "Tires",
)

/** The last few minutes of the readings the Drive screen draws lines for (a sample every 5 s, the last 60). */
object TruckHistory {
    private val state = MutableStateFlow<Map<String, List<Double>>>(emptyMap())
    val points: StateFlow<Map<String, List<Double>>> = state.asStateFlow()
    private var lastAt = 0L

    fun sample(r: Readings, now: Long = System.currentTimeMillis()) {
        if (now - lastAt < 5_000) return
        lastAt = now
        val add = mapOf("coolant" to r.coolantF, "trans" to r.transF, "oil" to r.oilPsi)
        state.update { m -> m + add.mapNotNull { (k, v) -> v?.let { k to ((m[k].orEmpty() + it).takeLast(60)) } } }
    }
}


/** The speed to show: the truck's own, or the GPS's when he picked GPS (or the truck's isn't there). */
fun Readings.shownMph(from: String): Double? = if (from == "gps") gpsMph ?: speedMph else speedMph ?: gpsMph
