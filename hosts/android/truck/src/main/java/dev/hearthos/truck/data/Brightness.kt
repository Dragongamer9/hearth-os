package dev.hearthos.truck.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import dev.hearthos.truck.bridge.Bridge

/** The stereo's screen brightness (Android's own setting, 0 to 255), read live and changed only by his finger. */
object Brightness {
    fun read(ctx: Context): Int? = runCatching { Settings.System.getInt(ctx.contentResolver, Settings.System.SCREEN_BRIGHTNESS) }.getOrNull()

    /** Android lets Hearth Truck change it (its "Modify system settings"), or Shizuku can. */
    fun allowed(ctx: Context): Boolean = Settings.System.canWrite(ctx)

    /** Sets it (never fully dark); false when it couldn't. Blocking when it goes through Shizuku. */
    fun set(ctx: Context, level: Int): Boolean {
        val v = clamp(level)
        if (allowed(ctx)) return runCatching {
            // by hand means by hand: the automatic brightness would put it back
            Settings.System.putInt(ctx.contentResolver, Settings.System.SCREEN_BRIGHTNESS_MODE, Settings.System.SCREEN_BRIGHTNESS_MODE_MANUAL)
            Settings.System.putInt(ctx.contentResolver, Settings.System.SCREEN_BRIGHTNESS, v)
        }.getOrDefault(false)
        if (Bridge.shizuku() != "Ready") return false
        Bridge.adb("settings put system screen_brightness_mode 0; settings put system screen_brightness $v", 10)
        return read(ctx) == v
    }

    fun clamp(level: Int): Int = level.coerceIn(8, 255)

    fun ask(ctx: Context) { runCatching { ctx.startActivity(Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS, Uri.parse("package:" + ctx.packageName)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
}
