package dev.hearthos.truck.data

import android.content.Context
import android.content.pm.PackageManager

/**
 * Shizuku when the stereo powers on (the owner, Dec 12: "If Shizuku isn't running then my maps etc don't show up on
 * first start"). The stereo's Shizuku (13.6.0, the official build) only starts by itself on rooted phones ("Start on
 * boot (root)"), and this stereo has no su for apps; its adb shell is root, but only through Wireless debugging (bridge
 * jobs oem-front2..5, Dec 12). So Hearth Truck turns Wireless debugging on when the stereo starts (with Android's
 * "write secure settings", which his tap in Settings allows once through Shizuku's root shell; never by itself), and
 * Start Shizuku is then one tap in Shizuku, with no trip through Developer options.
 */
object ShizukuBoot {
    const val SHIZUKU = "moe.shizuku.privileged.api"
    const val PERMISSION = "android.permission.WRITE_SECURE_SETTINGS"
    const val ADB_WIFI = "adb_wifi_enabled"

    /** Live: Shizuku installed, Hearth Truck may write secure settings, Wireless debugging is on now. */
    data class Now(val installed: Boolean, val mayWriteSecure: Boolean, val wirelessOn: Boolean)

    fun now(ctx: Context): Now = Now(
        runCatching { ctx.packageManager.getPackageInfo(SHIZUKU, 0); true }.getOrDefault(false),
        ctx.checkSelfPermission(PERMISSION) == PackageManager.PERMISSION_GRANTED,
        runCatching { android.provider.Settings.Global.getInt(ctx.contentResolver, ADB_WIFI, 0) == 1 }.getOrDefault(false),
    )

    /** What the row shows; `button` null means its switch shows instead. */
    sealed class Plan(val words: String, val button: String?, val enabled: Boolean = true) {
        class GetShizuku : Plan("Shizuku isn't on the stereo. Get it, start it once, then come back here.", "Get Shizuku")
        class StartFirst : Plan("Allowing this needs Shizuku running once: start it in Shizuku, then tap Allow it here.", "Allow it", enabled = false)
        class Allow : Plan("This stereo's Shizuku can only start itself on rooted phones. Hearth Truck can turn on Wireless debugging when the truck starts, so starting Shizuku is one tap on Start. One tap here allows that (Android's \"write secure settings\" for Hearth Truck).", "Allow it")
        class Allowed(on: Boolean, wireless: Boolean) : Plan(
            (if (on) "On: when the truck starts and any Wi-Fi is joined (the OBD adapter's counts), Hearth Truck turns on Wireless debugging, then Start in Shizuku is one tap. Used when starting with no Wi-Fi (above) isn't set up or the stereo's adb doesn't answer. " else "Off: the fallback if starting with no Wi-Fi (above) can't. ") +
                "Wireless debugging is ${if (wireless) "on" else "off"} now.",
            null,
        )
    }

    fun plan(n: Now, shizuku: String, on: Boolean): Plan = when {
        !n.installed -> Plan.GetShizuku()
        n.mayWriteSecure -> Plan.Allowed(on, n.wirelessOn)
        shizuku == "Ready" -> Plan.Allow()
        else -> Plan.StartFirst()
    }

    /** His tap on Allow it: Hearth Truck may write secure settings (through Shizuku's root shell). Off the main thread. */
    fun allow(ctx: Context): String {
        if (dev.hearthos.truck.bridge.Bridge.shizuku() != "Ready") return "Shizuku isn't running: start it in Shizuku, then tap Allow it again."
        val out = dev.hearthos.truck.bridge.Bridge.adb("pm grant ${ctx.packageName} $PERMISSION", 15)
        TruckLog.log("shizuku at start: pm grant → ${out.ifBlank { "ok" }}")
        return if (now(ctx).mayWriteSecure) "Allowed." else "Android didn't allow it: ${out.ifBlank { "no answer" }}"
    }

    /** At start-up, when his switch is on and Shizuku isn't running: Wireless debugging on. Null when done, or why not. */
    fun atStart(ctx: Context, on: Boolean, shizukuReady: Boolean): String? {
        if (!on) return "switched off"
        if (shizukuReady) return "Shizuku is already running"
        if (!now(ctx).mayWriteSecure) return "not allowed yet (Settings › Starting)"
        return runCatching {
            android.provider.Settings.Global.putInt(ctx.contentResolver, ADB_WIFI, 1)
            null
        }.getOrElse { "couldn't: ${it.message}" }
    }
}
