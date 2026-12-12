package dev.hearthos.truck.data

/**
 * Example readings for CI's pictures only (debug builds, started with --ez demo true), so a picture can be laid beside
 * its mockup with the same numbers. Never in a build the truck runs: MainActivity checks BuildConfig.DEBUG.
 */
object Demo {
    fun fill() {
        TruckData.put(Source.CanBox, {
            copy(
                speedMph = 54.0, gear = "D", rpm = 1640.0, coolantF = 196.0, transF = 172.0, oilPsi = 42.0, batteryV = 14.1, fuelPct = 62.0,
                outsideF = 38.0, oilLifePct = 64.0, lowBeams = true, turnSignal = "right", odometerMi = 48210.0,
                tires = mapOf(Wheel.FrontLeft to Tire(60.0), Wheel.FrontRight to Tire(60.0), Wheel.RearLeft to Tire(80.0), Wheel.RearRight to Tire(79.0)),
                doors = Door.entries.associateWith { false }, tailgateOpen = false, hoodOpen = false, checkEngine = false,
                climate = Climate(on = true, ac = true, auto = false, fan = 3, left = "82°F", right = "82°F", recirculate = false, defrost = true, blowing = "Face and feet", seatHeatLeft = 2, sync = true),
            )
        }, listOf("speed", "rpm", "coolant", "trans", "oil", "battery", "fuel", "doors", "tires", "climate"))
        Gps.demo(System.currentTimeMillis())
    }

    /** Tow & haul's picture: the trailer plugged in and Tow/Haul on (as the truck would say). */
    fun towing() {
        TruckData.put(Source.CanBox, { copy(trailerPlugged = true, towHaul = true) }, listOf("trailer", "towhaul"))
    }
}
