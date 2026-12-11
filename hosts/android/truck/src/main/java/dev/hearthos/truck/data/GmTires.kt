package dev.hearthos.truck.data

/**
 * Tire pressures over the OBD-II adapter (the owner, Dec 11: "tire pressures don't show with OBD2 either"). Standard
 * OBD-II has no tire readings; on GM trucks the tire pressure system lives in the body control module (BCM, K9),
 * which answers diagnostic reads (service 22, ReadDataByIdentifier) at request id 0x241 / response id 0x641 on the
 * high-speed bus at the OBD port.
 *
 * Which identifiers hold the pressures on a 2020 Silverado HD isn't published. GM's older trucks (Class 2 bus) used
 * 0x248E–0x2491 (left front, right front, right rear, left rear, one byte, psi); owners report those don't answer on
 * newer CAN trucks. So Hearth Truck asks those four, and on request (Truck data › Look for tire pressures) reads every
 * identifier 0x2480–0x24FF once and lists what answers (raw), so the right ones can be found on his truck. Only
 * reads (22) are ever sent: no writes, routines, security or sessions.
 *
 * UNTESTED on the truck (the Wi-Fi adapter isn't working on the stereo yet).
 */
object GmTires {
    const val BCM_REQUEST = "241"
    const val BCM_RESPONSE = "641"

    data class Did(val id: Int, val wheel: Wheel)

    /** GM's Class 2 tire pressure identifiers (one byte each, psi); unproven on this truck. */
    val CANDIDATES = listOf(Did(0x248E, Wheel.FrontLeft), Did(0x248F, Wheel.FrontRight), Did(0x2490, Wheel.RearRight), Did(0x2491, Wheel.RearLeft))

    /** The identifiers the look-up reads once (on request). */
    val SCAN: List<Int> = (0x2480..0x24FF).toList()

    fun command(did: Int): String = "22%04X".format(did)

    /** The answer's data bytes (62 hi lo data…) for `did`, or null (no answer, a refusal 7F 22 xx, another id). */
    fun data(did: Int, answer: List<Int>?): List<Int>? {
        if (answer == null || answer.size < 4 || answer[0] != 0x62) return null
        if (answer[1] != (did shr 8) and 0xFF || answer[2] != did and 0xFF) return null
        return answer.drop(3)
    }

    /** One byte as psi (the Class 2 layout); 0 and 255 mean no reading. Null when it isn't a real pressure. */
    fun psi(data: List<Int>?): Double? {
        val a = data?.firstOrNull() ?: return null
        if (a == 0 || a == 255) return null
        return a.toDouble().takeIf { it in 5.0..120.0 }
    }

    /** The adapter commands that ask the BCM (in order), and the ones that put the adapter back (all reads/setup). */
    val TO_BCM = listOf("ATSH$BCM_REQUEST", "ATCRA$BCM_RESPONSE")
    val BACK = listOf("ATCRA", "ATAR", "ATSH7DF")
}
