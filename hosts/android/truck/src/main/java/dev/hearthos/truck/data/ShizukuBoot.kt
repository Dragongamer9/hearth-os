package dev.hearthos.truck.data

import android.content.Context
import android.content.pm.PackageManager

/**
 * Shizuku starting by itself when the stereo powers on (the owner, Dec 12: "If Shizuku isn't running then my maps etc
 * don't show up on first start"). Shizuku 13.6 and newer does it through wireless debugging once it may write secure
 * settings; Settings › Starting › "Start Shizuku by itself when the truck starts" grants that with his tap (never by
 * itself) and says what's left. The stereo had Shizuku 13.6.0 with the permission already granted (bridge job
 * oem-front2, Dec 12).
 */
object ShizukuBoot {
    const val PKG = "moe.shizuku.privileged.api"
    const val PERMISSION = "android.permission.WRITE_SECURE_SETTINGS"

    /** Shizuku on the stereo now, checked live: installed, its version, whether it may write secure settings. */
    data class Now(val installed: Boolean, val version: String?, val mayWriteSecure: Boolean)

    fun now(ctx: Context): Now = runCatching {
        val pm = ctx.packageManager
        val info = pm.getPackageInfo(PKG, 0)
        Now(true, info.versionName, pm.checkPermission(PERMISSION, PKG) == PackageManager.PERMISSION_GRANTED)
    }.getOrElse { Now(false, null, false) }

    /** What the row shows and its one button. */
    sealed class Plan(val words: String, val button: String?, val enabled: Boolean = true) {
        class GetShizuku : Plan("Shizuku isn't on the stereo. Get it, start it once, then come back here.", "Get Shizuku")
        class Update(v: String) : Plan("Shizuku $v can't start by itself; 13.6 or newer can. Update it, then come back here.", "Update Shizuku")
        class Allow : Plan("One tap lets Shizuku turn on wireless debugging by itself when the stereo starts (Android's \"write secure settings\" for Shizuku).", "Allow it")
        class StartFirst : Plan("Shizuku needs to be running once to allow this: start it in Shizuku, then tap Allow it here.", "Allow it", enabled = false)
        class LastStep : Plan("Allowed. Last step, once: in Shizuku's settings switch on \"Start on boot\" (wireless debugging). It needs the stereo on a Wi-Fi network when it starts; without one, start it in Shizuku as before.", "Open Shizuku")
    }

    /** Shizuku 13.6 or newer ("13.6.0.r1086.2650830c"). */
    fun canStartOnBoot(version: String?): Boolean {
        val bits = version?.split('.', '-', ' ')?.mapNotNull { it.toIntOrNull() } ?: return false
        val major = bits.getOrNull(0) ?: return false
        val minor = bits.getOrNull(1) ?: 0
        return major > 13 || (major == 13 && minor >= 6)
    }

    /** The row's state from Shizuku now and whether it's running (Bridge.shizuku()'s words). */
    fun plan(n: Now, shizuku: String): Plan = when {
        !n.installed -> Plan.GetShizuku()
        !canStartOnBoot(n.version) -> Plan.Update(n.version ?: "")
        n.mayWriteSecure -> Plan.LastStep()
        shizuku == "Ready" -> Plan.Allow()
        else -> Plan.StartFirst()
    }

    /** His tap on Allow it: grants Shizuku the permission through its own root shell. Off the main thread. */
    fun allow(ctx: Context): String {
        if (dev.hearthos.truck.bridge.Bridge.shizuku() != "Ready") return "Shizuku isn't running: start it in Shizuku, then tap Allow it again."
        val out = dev.hearthos.truck.bridge.Bridge.adb("pm grant $PKG $PERMISSION", 15)
        TruckLog.log("shizuku boot: pm grant → ${out.ifBlank { "ok" }}")
        return if (now(ctx).mayWriteSecure) "Allowed." else "Android didn't allow it: ${out.ifBlank { "no answer" }}"
    }
}
