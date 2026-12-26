package dev.hearthos.tv

import android.app.UiModeManager
import android.content.Context
import android.content.res.Configuration
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import org.json.JSONObject
import kotlin.concurrent.thread

/** Quick settings' real states (red flag 18: read from Android each time, never a saved guess). */
object Quick {
    /** The internet: {way: wifi | cable | other | none, name, ghz, works}. A Wi-Fi's name is "" when Android keeps it from apps. */
    fun net(ctx: Context): JSONObject {
        val cm = ctx.getSystemService(ConnectivityManager::class.java)
        val caps = cm.activeNetwork?.let { cm.getNetworkCapabilities(it) }
        val out = JSONObject().put("name", "").put("ghz", "").put("works", caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true)
        val wm = ctx.applicationContext.getSystemService(WifiManager::class.java)
        @Suppress("DEPRECATION") val info = try { wm?.connectionInfo } catch (_: Exception) { null }
        // under a VPN (Tailscale) the active network is the VPN: Wi-Fi shows as one of the ways it goes, or as its own link
        val wifi = caps != null && (caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || (!caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) && caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) && (info?.linkSpeed ?: -1) > 0))
        out.put("way", when { caps == null -> "none"; caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> "cable"; wifi -> "wifi"; else -> "other" })
        if (wifi && info != null) out.put("name", ssid(info.ssid)).put("ghz", band(info.frequency))
        return out
    }

    fun ssid(raw: String?): String = raw?.takeIf { it != "<unknown ssid>" && it != "0x" }?.removeSurrounding("\"").orEmpty()
    fun band(mhz: Int): String = when (mhz) { in 2400..2500 -> "2.4 GHz"; in 4900..5900 -> "5 GHz"; in 5925..7125 -> "6 GHz"; else -> "" }

    /** The Wi-Fi's name from the TV's own shell (`cmd wifi status`: Wifi is connected to "Home 5G"); "" when it can't say. */
    fun wifiName(): String = nameIn(TvApp.app.adb.shell("cmd wifi status").let { if (it.ok) it.out else "" })
    fun nameIn(status: String): String = Regex("Wifi is connected to \"([^\"]+)\"").find(status)?.groupValues?.get(1).orEmpty()

    fun bluetoothOn(ctx: Context): Boolean = Settings.Global.getInt(ctx.contentResolver, Settings.Global.BLUETOOTH_ON, 0) != 0

    /** {level, max, muted, fixed}: fixed when the TV leaves the volume to what's plugged in. */
    fun volume(ctx: Context): JSONObject {
        val am = ctx.getSystemService(AudioManager::class.java)
        return JSONObject().put("level", am.getStreamVolume(AudioManager.STREAM_MUSIC)).put("max", am.getStreamMaxVolume(AudioManager.STREAM_MUSIC))
            .put("muted", am.isStreamMute(AudioManager.STREAM_MUSIC)).put("fixed", am.isVolumeFixed)
    }

    fun setVolume(ctx: Context, level: Int): JSONObject {
        val am = ctx.getSystemService(AudioManager::class.java)
        try {
            if (level > 0 && am.isStreamMute(AudioManager.STREAM_MUSIC)) am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_UNMUTE, 0)
            am.setStreamVolume(AudioManager.STREAM_MUSIC, level.coerceIn(0, am.getStreamMaxVolume(AudioManager.STREAM_MUSIC)), 0)
        } catch (e: SecurityException) { Logs.add("volume: ${e.message}") }
        return volume(ctx)
    }

    /** Android gives apps no way to change a TV set's backlight: the TV's own picture settings do that. */
    fun isTvSet(ctx: Context): Boolean = ctx.getSystemService(UiModeManager::class.java).currentModeType == Configuration.UI_MODE_TYPE_TELEVISION
}

/** The sleep timer: turns the TV off after a while. Kept by HearthService's process, so it runs behind other apps too. */
object SleepTimer {
    private val main by lazy { Handler(Looper.getMainLooper()) }
    @Volatile private var endsAt = 0L
    private val soon = Runnable { MainActivity.emit(JSONObject().put("type", "toast").put("text", "The sleep timer turns the TV off in 1 minute")) }
    private val end = Runnable { endsAt = 0; thread(isDaemon = true) { sleep() } }

    /** Minutes left, rounded up; 0 when it's off. */
    fun left(now: Long = System.currentTimeMillis()): Int = minutes(endsAt, now)
    fun minutes(ends: Long, now: Long): Int = if (ends <= now) 0 else ((ends - now + 59_999) / 60_000).toInt()

    fun set(min: Int): Int {
        main.removeCallbacks(soon); main.removeCallbacks(end)
        endsAt = if (min <= 0) 0 else System.currentTimeMillis() + min * 60_000L
        if (min > 0) { main.postDelayed(end, min * 60_000L); if (min > 1) main.postDelayed(soon, (min - 1) * 60_000L) }
        return left()
    }

    /** Can this TV be turned off from here? Through the Home-button helper (Android 9 on) or the TV's own adb. */
    fun can(): Boolean = HomeButtonService.canSleep() || TvApp.app.adb.reachable()

    private fun sleep() {
        val ok = HomeButtonService.sleep() || TvApp.app.adb.shell("input keyevent 223").ok
        Logs.add("sleep timer: " + if (ok) "turned the TV off" else "the TV couldn't be turned off")
        MainActivity.emit(JSONObject().put("type", "slept").put("ok", ok))
    }
}
