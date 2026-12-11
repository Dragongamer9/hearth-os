package dev.hearthos.truck.data

import kotlin.math.asin
import kotlin.math.cos
import kotlin.math.sin

/**
 * Whether the sun is down where the truck is (Darker at night): the sun's height from the date, time and place
 * (the usual solar position formula, good to a few minutes). Without a GPS fix, 7 pm to 7 am counts as night.
 */
object Sun {
    /** The sun's height above the horizon in degrees. */
    fun altitude(lat: Double, lon: Double, utcMillis: Long): Double {
        val d = utcMillis / 86_400_000.0 - 10957.5 // days since 2000-01-01 12:00 UTC
        val g = Math.toRadians((357.529 + 0.98560028 * d) % 360)
        val q = (280.459 + 0.98564736 * d) % 360
        val l = Math.toRadians((q + 1.915 * sin(g) + 0.020 * sin(2 * g)) % 360)
        val e = Math.toRadians(23.439 - 0.00000036 * d)
        val dec = asin(sin(e) * sin(l))
        val ra = kotlin.math.atan2(cos(e) * sin(l), cos(l))
        val gmst = (18.697374558 + 24.06570982441908 * d) % 24
        val ha = Math.toRadians(((gmst * 15 + lon) - Math.toDegrees(ra)))
        val la = Math.toRadians(lat)
        return Math.toDegrees(asin(sin(la) * sin(dec) + cos(la) * cos(dec) * cos(ha)))
    }

    /** Night: the sun is below the horizon (a little past sunset, -2°), or 7 pm–7 am local time when there's no fix. */
    fun isNight(place: Pair<Double, Double>?, utcMillis: Long, localHour: Int): Boolean =
        if (place != null) altitude(place.first, place.second, utcMillis) < -2.0 else localHour >= 19 || localHour < 7
}
