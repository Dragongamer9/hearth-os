package dev.hearthos.truck.data

import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.media.AudioManager
import androidx.core.content.ContextCompat
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** The stereo's media volume, as it really is (read again whenever Android says it changed, the steering wheel too). */
data class Vol(val level: Int, val max: Int, val muted: Boolean)

object StereoVolume {
    private val state = MutableStateFlow<Vol?>(null)
    val now: StateFlow<Vol?> = state
    private var listening = false

    private fun am(ctx: Context) = ctx.getSystemService(Context.AUDIO_SERVICE) as? AudioManager

    fun read(ctx: Context): Vol? = runCatching {
        val a = am(ctx)!!
        Vol(a.getStreamVolume(AudioManager.STREAM_MUSIC), a.getStreamMaxVolume(AudioManager.STREAM_MUSIC), a.isStreamMute(AudioManager.STREAM_MUSIC))
    }.getOrNull().also { state.value = it }

    fun start(ctx: Context) {
        read(ctx)
        if (listening) return
        listening = true
        val f = IntentFilter().apply { addAction("android.media.VOLUME_CHANGED_ACTION"); addAction("android.media.STREAM_MUTE_CHANGED_ACTION") }
        runCatching {
            ContextCompat.registerReceiver(ctx.applicationContext, object : BroadcastReceiver() {
                override fun onReceive(c: Context, i: Intent) { read(c) }
            }, f, ContextCompat.RECEIVER_EXPORTED)
        }
    }

    /** One step quieter (-1) or louder (+1). */
    fun step(ctx: Context, dir: Int) {
        runCatching { am(ctx)?.adjustStreamVolume(AudioManager.STREAM_MUSIC, if (dir > 0) AudioManager.ADJUST_RAISE else AudioManager.ADJUST_LOWER, 0) }
        read(ctx)
    }

    fun set(ctx: Context, level: Int) {
        runCatching { am(ctx)?.setStreamVolume(AudioManager.STREAM_MUSIC, level, 0) }
        read(ctx)
    }

    fun toggleMute(ctx: Context) {
        runCatching { am(ctx)?.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_TOGGLE_MUTE, 0) }
        read(ctx)
    }
}

/** An app on the stereo, for the Apps list. */
data class StereoApp(val label: String, val pkg: String, val activity: String)

object StereoNav {
    /**
     * Home: the stereo's own home screen (Hearth Truck stays open behind it). False when Hearth Truck is itself the home
     * screen (Settings › Use as the home screen), so the app shows its main screen instead.
     */
    fun home(ctx: Context): Boolean {
        val i = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val r = runCatching { ctx.packageManager.resolveActivity(i, PackageManager.MATCH_DEFAULT_ONLY) }.getOrNull()
        if (r?.activityInfo?.packageName == ctx.packageName) return false
        return runCatching { ctx.startActivity(i) }.isSuccess
    }

    /** Every app with an icon on the stereo, by name (not Hearth Truck itself). */
    fun apps(ctx: Context): List<StereoApp> = runCatching {
        val pm = ctx.packageManager
        pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
            .filter { it.activityInfo.packageName != ctx.packageName }
            .map { StereoApp(it.loadLabel(pm).toString(), it.activityInfo.packageName, it.activityInfo.name) }
            .distinctBy { it.pkg + "/" + it.activity }
            .sortedBy { it.label.lowercase() }
    }.getOrDefault(emptyList())

    fun open(ctx: Context, a: StereoApp, beside: Boolean = false): String? = runCatching {
        val i = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setComponent(ComponentName(a.pkg, a.activity)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (beside) i.addFlags(Intent.FLAG_ACTIVITY_LAUNCH_ADJACENT or Intent.FLAG_ACTIVITY_MULTIPLE_TASK)
        ctx.startActivity(i)
    }.exceptionOrNull()?.let { "Couldn't open ${a.label}: ${it.message}" }

    fun icon(ctx: Context, a: StereoApp): android.graphics.drawable.Drawable? =
        runCatching { ctx.packageManager.getActivityIcon(ComponentName(a.pkg, a.activity)) }.getOrNull()
}

/** "72°F", "LO", "HI" as the bar shows a temperature ("72°"), "--" when the climate hasn't been read. */
fun tempWords(t: String?): String {
    val s = t?.trim().orEmpty()
    if (s.isEmpty()) return "--"
    return s.replace("°F", "°").replace("°C", "°").replace(" ", "")
}
