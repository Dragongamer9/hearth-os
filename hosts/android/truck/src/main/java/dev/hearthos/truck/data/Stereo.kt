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

    /** The other home screens on the stereo (its own launcher), so it can always be opened. */
    fun otherHomes(ctx: Context): List<StereoApp> = runCatching {
        val pm = ctx.packageManager
        pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME), 0)
            .filter { it.activityInfo.packageName != ctx.packageName && it.activityInfo.packageName != "com.android.settings" }
            .map { StereoApp(it.loadLabel(pm).toString(), it.activityInfo.packageName, it.activityInfo.name) }
    }.getOrDefault(emptyList())

    /** Opens a home screen (the stereo's own launcher). */
    fun openHome(ctx: Context, a: StereoApp): String? = runCatching {
        ctx.startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).setComponent(ComponentName(a.pkg, a.activity)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }.exceptionOrNull()?.let { "Couldn't open ${a.label}: ${it.message}" }

    /**
     * The Stock stereo card's app: the stereo's Console app, which shows the truck's factory Chevy screen (the owner,
     * Dec 12); without it, the stereo's own launcher (com.szchoiceway.customerui), as before. With neither, why not.
     * Checked live each time.
     */
    fun stockHome(ctx: Context): Pair<StereoApp?, String?> {
        val pm = ctx.packageManager
        val factory = pickFactoryScreen { comp ->
            runCatching { pm.getActivityInfo(ComponentName.unflattenFromString(comp)!!, 0).enabled }.getOrDefault(false)
        }
        if (factory != null) {
            val label = runCatching { pm.getActivityInfo(ComponentName.unflattenFromString(factory)!!, 0).loadLabel(pm).toString() }.getOrNull()
            val c = ComponentName.unflattenFromString(factory)!!
            return StereoApp(label?.takeIf { it.isNotBlank() && it != c.packageName } ?: "Console", c.packageName, c.className) to null
        }
        val homes = otherHomes(ctx)
        val system = homes.filter { h ->
            runCatching { (pm.getApplicationInfo(h.pkg, 0).flags and android.content.pm.ApplicationInfo.FLAG_SYSTEM) != 0 }.getOrDefault(false)
        }.map { it.pkg }.toSet()
        val pick = pickStockHome(homes, system)
        return pick to (if (pick != null) null else if (homes.isEmpty()) "The stereo's Console (the truck's factory screen) and its own home screen weren't found on this stereo." else "There's more than one other home screen and none is the stereo's own.")
    }

    /** Opens the Stock stereo card's app: the Console as an app, the launcher as a home screen. */
    fun openStock(ctx: Context, a: StereoApp): String? {
        if (a.pkg + "/" + a.activity !in FACTORY_SCREEN) return openHome(ctx, a)
        val plain = runCatching {
            ctx.startActivity(Intent(Intent.ACTION_MAIN).setComponent(ComponentName(a.pkg, a.activity)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }.exceptionOrNull() ?: return null
        // a system activity Android won't let an app start: through Shizuku's shell instead (am start -n)
        TruckLog.log("stock stereo: ${plain.javaClass.simpleName}: ${plain.message}; trying the shell")
        return stockShellFallback(StereoKeys.shizuku(), { dev.hearthos.truck.bridge.Bridge.adb(it, 15) }, "${a.pkg}/${a.activity}", a.label, plain.message)
    }

    /** Android's App info page for an app (long press in Apps). */
    fun info(ctx: Context, pkg: String) = runCatching {
        ctx.startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, android.net.Uri.parse("package:$pkg")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Which home screen Android uses now ("pkg/activity"), checked live; null when it asks each time. */
    fun currentHome(ctx: Context): String? = runCatching {
        val r = ctx.packageManager.resolveActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME), PackageManager.MATCH_DEFAULT_ONLY)
        r?.activityInfo?.takeIf { it.packageName != "android" }?.let { "${it.packageName}/${it.name}" }
    }.getOrNull()

    /**
     * Makes this home screen the default: with Shizuku (cmd package set-home-activity); otherwise Android's own Home
     * app picker opens (he taps it there). The stereo's launcher is never turned off, so there's always a home.
     */
    fun makeHome(ctx: Context, component: String): String? {
        if (StereoKeys.shizuku()) {
            val out = dev.hearthos.truck.bridge.Bridge.adb("cmd package set-home-activity --user 0 '$component'", 15)
            if (!out.contains("rror") && !out.contains("xception")) return null
            TruckLog.log("set home $component: $out")
        }
        return runCatching { ctx.startActivity(Intent(android.provider.Settings.ACTION_HOME_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); "Pick it in Android's Home app list." }
            .getOrElse { runCatching { ctx.startActivity(Intent(android.provider.Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }; "Android's Home app list didn't open here: Settings › Apps › Default apps › Home app." }
    }

    fun icon(ctx: Context, a: StereoApp): android.graphics.drawable.Drawable? =
        runCatching { ctx.packageManager.getActivityIcon(ComponentName(a.pkg, a.activity)) }.getOrNull()
}

/**
 * The app that shows the truck's factory Chevy stereo screen (its home, music and phone bar, "Which phone would you like
 * to use?"; the owner's photo, Dec 12): the stereo's Console app, com.android.atslcarconsole (seen in front through the
 * bridge, job oem-front2/3). First found wins.
 */
val FACTORY_SCREEN = listOf("com.android.atslcarconsole/com.android.atslcarconsole.MainActivity")

/** Which factory-screen app is on this stereo (`has` checks a "package/activity"), or null. */
fun pickFactoryScreen(has: (String) -> Boolean): String? = FACTORY_SCREEN.firstOrNull(has)

/** The stereo maker's launcher (its stock home screen with the radio, settings and car pages). */
const val STOCK_LAUNCHER = "com.szchoiceway.customerui"

/**
 * Which of the other home screens is the stock stereo's: its own launcher first, then another of the maker's
 * (com.szchoiceway.*), then the only one there is, then a system one; never a 3rd-party launcher when there's a choice.
 */
fun pickStockHome(homes: List<StereoApp>, system: Set<String>): StereoApp? =
    homes.firstOrNull { it.pkg == STOCK_LAUNCHER }
        ?: homes.firstOrNull { it.pkg.startsWith("com.szchoiceway.") }
        ?: homes.singleOrNull()
        ?: homes.firstOrNull { it.pkg in system }

/** A task on the stereo's recents list (Shizuku's dumpsys activity recents). */
data class OpenTask(val id: Int, val pkg: String)

object StereoKeys {
    /** Shizuku is running and lets Hearth Truck use it (checked live). */
    fun shizuku(): Boolean = dev.hearthos.truck.bridge.Bridge.shizuku() == "Ready"

    /** The accessibility service (Settings › Bridge › Screen control) is on. */
    fun screen(): Boolean = dev.hearthos.truck.bridge.ScreenService.running != null

    /**
     * Brings an open app back to the front (its launcher entry, which Android brings to front without restarting it;
     * Shizuku's monkey for apps with no launcher entry). Null when it opened, or why not. Never Android's own Recents:
     * the stereo's SystemUI shows its stock bars with that (the owner, Dec 11), so the bar's Recents is always
     * Hearth Truck's own Open apps page.
     */
    fun bringBack(ctx: Context, pkg: String): String? {
        val pm = ctx.packageManager
        val launch = runCatching { pm.getLaunchIntentForPackage(pkg) ?: pm.getLeanbackLaunchIntentForPackage(pkg) }.getOrNull()
        if (launch != null && runCatching { ctx.startActivity(launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.isSuccess) return null
        if (shizuku()) {
            val out = dev.hearthos.truck.bridge.Bridge.adb("monkey -p '${pkg.replace("'", "")}' 1", 15)
            if (!out.contains("No activities found") && !out.contains("rror")) return null
        }
        return "it has no screen Android can open from here"
    }

    /** Back in whatever app is in front (the bar over other apps). Null when sent, or why not. Off the main thread. */
    fun back(): String? = when {
        dev.hearthos.truck.bridge.ScreenService.running?.key("back") == true -> null
        shizuku() -> dev.hearthos.truck.bridge.Bridge.adb("input keyevent 4", 10).let { if (it.contains("rror")) it else null }
        else -> "Back over other apps needs Shizuku running, or screen control on (Settings › Bridge)."
    }

    /** The stereo's open apps, newest first (Shizuku). */
    fun openTasks(): List<OpenTask> = parseRecents(dev.hearthos.truck.bridge.Bridge.adb("dumpsys activity recents", 15))

    /** Closes an app (stops it; Shizuku). */
    fun close(pkg: String): String? = dev.hearthos.truck.bridge.Bridge.adb("am force-stop '${pkg.replace("'", "")}'", 10).takeIf { it.contains("rror") }
}

/** "* Recent #0: Task{3c1f2a #124 type=standard A=10156:com.google.android.apps.maps U=0 …}" lines as tasks. */
fun parseRecents(out: String): List<OpenTask> = Regex("""Recent #\d+: Task\{\S+ #(\d+) type=(\w+) [AI]=(?:\d+:)?([\w.]+)""").findAll(out)
    .filter { it.groupValues[2] == "standard" }
    .map { OpenTask(it.groupValues[1].toInt(), it.groupValues[3]) }.distinctBy { it.pkg }.toList()

/** "72°F", "LO", "HI" as the bar shows a temperature ("72°"), "--" when the climate hasn't been read. */
fun tempWords(t: String?): String {
    val s = t?.trim().orEmpty()
    if (s.isEmpty()) return "--"
    return s.replace("°F", "°").replace("°C", "°").replace(" ", "")
}

/**
 * Opening the Chevy screen when a plain start was refused: `am start -n` through Shizuku's shell; null when it opened,
 * else the words that say why (and what to do).
 */
fun stockShellFallback(shizuku: Boolean, sh: (String) -> String, component: String, label: String, why: String?): String? {
    if (!shizuku) return "Android wouldn't open $label from Hearth Truck (${why ?: "refused"}), and Shizuku isn't running to open it another way. Start Shizuku, then try again."
    val out = sh("am start -n '$component'")
    return if (out.contains("Error") || out.contains("Exception") || out.startsWith("can't")) "Couldn't open $label: ${out.lines().firstOrNull { it.contains("Error") || it.contains("Exception") || it.startsWith("can't") } ?: out}" else null
}
