package dev.hearthos.truck.data

/**
 * The Truck data page's list: every reading the app has, live, with where it came from (the CAN box, the CAN bus at
 * the OBD port, or an OBD-II reading asked by number), in US units. Readings not read yet aren't listed as numbers:
 * they say "not read yet" (never a guess).
 */
object TruckSignals {
    data class Row(val group: String, val words: String, val value: String, val source: String)

    fun sourceWords(s: Source?): String = when (s) {
        Source.CanBox -> "CAN box"
        Source.CanBoxAsked -> "CAN box (asked)"
        Source.CanSniff -> "OBD sniff"
        Source.Obd -> "OBD PID"
        Source.ObdGm -> "OBD (GM)"
        Source.UsbCan -> "USB CAN"
        Source.Gps -> "GPS"
        else -> "not read yet"
    }

    private fun n(v: Double?, unit: String, digits: Int = 0): String? = v?.let { "%.${digits}f".format(it) + if (unit.isEmpty()) "" else " $unit" }
    private fun yes(b: Boolean?, on: String, off: String): String? = b?.let { if (it) on else off }

    /** The screens' readings (what gauges and pages use), each with its source. */
    fun rows(r: Readings): List<Row> {
        fun row(group: String, key: String, words: String, value: String?) = Row(group, words, value ?: "not read yet", if (value == null) "—" else sourceWords(r.from[key]))
        return listOf(
            row("Drive", "speed", "Speed", n(r.speedMph, "mph")),
            row("Drive", "rpm", "Engine rpm", n(r.rpm, "rpm")),
            row("Drive", "gear", "Gear", r.gear),
            row("Drive", "gearnum", "Transmission gear", r.gearNumber?.toString()),
            row("Drive", "throttle", "Throttle", n(r.throttlePct, "%")),
            row("Drive", "pedal", "Accelerator pedal", n(r.pedalPct, "%")),
            row("Drive", "brake", "Brake pedal", yes(r.brakePressed, "Pressed", "Off")),
            row("Drive", "steering", "Steering wheel", r.steeringDeg?.let { "%.1f°".format(it) }),
            row("Drive", "lateral", "Sideways pull", n(r.lateralG, "g", 2)),
            row("Drive", "cruise", "Cruise", r.cruiseOn?.let { on -> if (on) "On" + (r.cruiseSetMph?.let { " · set %.0f mph".format(it) } ?: "") else "Off" }),
            row("Drive", "parkbrake", "Parking brake", yes(r.parkingBrake, "On", "Off")),
            row("Drive", "power", "Power mode", r.powerMode),
            row("Wheels", "wheels", "Front left wheel", n(r.wheelMph[Wheel.FrontLeft], "mph", 1)),
            row("Wheels", "wheels", "Front right wheel", n(r.wheelMph[Wheel.FrontRight], "mph", 1)),
            row("Wheels", "wheels", "Rear left wheel", n(r.wheelMph[Wheel.RearLeft], "mph", 1)),
            row("Wheels", "wheels", "Rear right wheel", n(r.wheelMph[Wheel.RearRight], "mph", 1)),
            row("Wheels", "tires", "Tire pressures", r.tires.takeIf { it.isNotEmpty() }?.entries?.joinToString(" · ") { "${it.key.words} %.0f psi".format(it.value.psi) }),
            row("Engine", "coolant", "Coolant", n(r.coolantF, "°F")),
            row("Engine", "trans", "Transmission fluid", n(r.transF, "°F")),
            row("Engine", "oil", "Oil pressure", n(r.oilPsi, "psi", 1)),
            row("Engine", "oiltemp", "Oil temp", n(r.oilTempF, "°F")),
            row("Engine", "oillife", "Oil life", n(r.oilLifePct, "%")),
            row("Engine", "intake", "Intake air", n(r.intakeF, "°F")),
            row("Engine", "load", "Engine load", n(r.loadPct, "%")),
            row("Engine", "battery", "Battery", n(r.batteryV, "V", 1)),
            row("Engine", "light", "Check engine light", yes(r.checkEngine, "On", "Off")),
            row("Fuel & trip", "fuel", "Fuel", n(r.fuelPct, "%")),
            row("Fuel & trip", "fuelrate", "Fuel burn", n(r.fuelGph, "gal/h", 1)),
            row("Fuel & trip", "odometer", "Odometer", n(r.odometerMi, "mi")),
            row("Fuel & trip", "runtime", "Running for", n(r.runMinutes, "min")),
            row("Fuel & trip", "sincecleared", "Miles since codes cleared", n(r.milesSinceCleared, "mi")),
            row("Fuel & trip", "outside", "Outside", n(r.outsideF, "°F")),
            row("Body", "doors", "Doors open", if (r.doors.isEmpty() && r.tailgateOpen == null) null else (r.doors.filterValues { it }.keys.map { it.words } + listOfNotNull(if (r.tailgateOpen == true) "Tailgate" else null, if (r.hoodOpen == true) "Hood" else null)).joinToString(", ").ifEmpty { "All shut" }),
            row("Body", "belts", "Seatbelts", if (r.driverBelt == null && r.passengerBelt == null) null else "Driver ${if (r.driverBelt == true) "buckled" else "not buckled"} · passenger ${if (r.passengerBelt == true) "buckled" else "not buckled"}"),
            row("Body", "signal", "Turn signal", r.turnSignal?.ifEmpty { "Off" }),
            row("Body", "highbeams", "High beams", yes(r.highBeams, "On", "Off")),
            row("Body", "park", "Rear parking sensors", r.parkRear?.joinToString(" ")),
            row("Body", "climate", "Climate", r.climate?.let { c -> if (!c.on) "Off" else "${c.left} / ${c.right} · fan ${c.fan}${if (c.ac) " · A/C" else ""}" }),
        )
    }
}
