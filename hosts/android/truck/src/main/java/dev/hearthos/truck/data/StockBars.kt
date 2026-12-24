package dev.hearthos.truck.data

import org.json.JSONObject
import java.io.File

/**
 * Hides the stereo's own two bottom bars (its SystemUI navigation bar with the stock buttons and climate) in every app,
 * while Hearth Truck's bar over every app is on and really showing (the owner, Dec 11: "any app that I open uses the
 * stock 2 bottom bars instead of ours"). Only possible because this stereo's shell is root (bridge job root1: Shizuku
 * runs as uid 0, ro.secure=0): the firmware's switch is the system property persist.sys.show_navigationbar (1 shows
 * them). Untested on the stereo.
 *
 * How (only on the owner's tap, since the bottom of the screen flashes):
 *  1. Remember the value (normally 1). Set it to 0 and look (dumpsys window) whether the stereo's bar window goes by
 *     itself: if so the firmware follows it live ("live").
 *  2. If not, restart SystemUI so it reads 0, then put the property straight back to what it was, so a restart of the
 *     stereo, a SystemUI crash, or anything that goes wrong brings the stock bars back ("restart"). If the bars come
 *     back when it's put back, the firmware follows it live after all: 0 again ("live").
 *  3. If even a SystemUI restart doesn't take them away (the firmware decides at power-on), everything is put back
 *     and it says so; Hearth Truck never restarts the stereo.
 *
 * Bringing them back (Restore): the property back to what it was, and SystemUI restarted so it shows its bars again.
 * That happens by itself when the switch goes off, Display over other apps is lost, Hearth Truck's bar doesn't come up,
 * or Hearth Truck crashes or stops: a small root watchdog (a shell loop started through Shizuku, outside Hearth
 * Truck's own process) checks every 5 s that Hearth Truck's bar (window "HearthTruckBar") or Hearth Truck itself is
 * there, and restores after 2 minutes without either while the screen is on (Dec 15: 20 s also counted the truck
 * being turned off and Hearth Truck updating); at power-on Hearth Truck checks again after 20 s.
 *
 * By hand, if it's ever needed (adb or a root shell on the stereo):
 *   setprop persist.sys.show_navigationbar 1; pkill -f com.android.systemui
 */
object StockBars {
    const val PROP = "persist.sys.show_navigationbar"
    const val WINDOW = "HearthTruckBar"
    const val STOP_FILE = "/data/local/tmp/hearth-truck-bars.stop"
    const val PID_FILE = "/data/local/tmp/hearth-truck-bars.pid"
    const val APP_PKG = "dev.hearthos.truck"
    /** How long Hearth Truck must be gone, with the screen on, before the watchdog brings the stock bars back. */
    const val GONE_SECONDS = 120
    /** What dumpsys power says while the screen is on (asleep or dozing: the truck is off, nothing counts). */
    const val AWAKE = "mWakefulness=Awake"
    /** Said under the switch when even a SystemUI restart left the bars (seen on the owner's stereo, test 126). */
    const val STARTS_ONLY = "The stereo only reads this setting when it starts, so Hearth Truck can't hide its bars (it won't restart the stereo). Everything is back as it was."

    /** What to type by hand to bring the stock bars back. */
    const val BY_HAND = "setprop $PROP 1; pkill -f com.android.systemui"

    /** The help line under the bars' choice, so it's never a dead end (red flag 20). */
    const val WONT_OPEN_HELP = "If Hearth Truck won't open: hold the stereo's power key and restart it (Hearth Truck's bar and Home come up with it). " +
        "If that doesn't help, connect a computer with adb and run  adb shell \"$BY_HAND\"  then restart the stereo."

    // ---- Off for good (the owner, Dec 19: "disable the stock bottom bars completely because they just keep coming back") ----
    // Nothing brings the stereo's bars back by itself: no watchdog, no restore when our bar isn't up, none after an update
    // or at start. The setting is put back to 0 whenever Hearth Truck finds it changed (the stereo sets it to 1 while it
    // starts, seen Dec 12), so it's off at every power-on. Only his tap (Bring the stock bars back) turns them on again.

    /** The choice in Settings (and Quick settings). */
    enum class Mode(val label: String) { Showing("Showing"), WhileOurBar("Off while our bar is up"), ForGood("Off for good") }

    fun mode(offAtRestart: Boolean, forGood: Boolean): Mode = when {
        forGood -> Mode.ForGood
        offAtRestart -> Mode.WhileOurBar
        else -> Mode.Showing
    }

    /** Set from the saved setting (TruckApp) and at his tap; the watchdog and every automatic restore check it. */
    @Volatile var forGood: Boolean = false

    /**
     * Why "Off for good" can't be picked yet, or null when it can: only once Hearth Truck is the home screen and its own
     * bar shows over every app, so there's always a Home and a bar without the stereo's.
     */
    fun forGoodWhyNot(isHome: Boolean, overlayOn: Boolean, overlayAllowed: Boolean): String? = when {
        !overlayAllowed -> "Needs Android's \"Display over other apps\" for Hearth Truck first (Our bar over every app › Allow it)."
        !overlayOn -> "Needs \"Our bar over every app\" on first."
        !isHome -> "Needs Hearth Truck as the home screen first (Starting › Make Hearth Truck the home screen)."
        else -> null
    }

    /** The ways back while the stereo's bars are off for good (never a terminal): the row they're shown on lists them. */
    fun waysBack(mode: Mode): List<String> = if (mode == Mode.Showing) emptyList() else listOf(
        "Hearth Truck's own bar (Home, Back, Open apps) over every app",
        "Home always opens Hearth Truck",
        "Settings › Bring the stock bars back",
        "Quick settings › Stock bars: off for good",
    )

    /** What keeping them off does when the setting is found: never anything that brings them back. */
    enum class Keep { Nothing, SetOff }

    fun keepOff(forGood: Boolean, prop: String?): Keep = when {
        !forGood -> Keep.Nothing
        prop == null || prop.isBlank() -> Keep.Nothing // couldn't read it: touch nothing
        prop.trim() == "0" -> Keep.Nothing
        else -> Keep.SetOff
    }

    /** The watchdog only exists for "Off while our bar is up"; off for good never has one. */
    fun watchdogWanted(forGood: Boolean): Boolean = !forGood

    const val KEEPER_PID = "/data/local/tmp/hearth-truck-keeper.pid"

    /**
     * Off for good: a small loop of its own in the stereo's root shell, started with Shizuku, puts the setting back to 0
     * within 5 seconds whenever the stereo turns it on. It isn't part of Hearth Truck's own process: the stereo closes
     * apps over and over while the truck is being turned off (the owner's log, Dec 22 to 24), which is just when nothing
     * else was left to keep it off for the next start. It ends when Hearth Truck is removed, and at his tap.
     */
    fun keeperScript(): String =
        "echo \$\$ > $KEEPER_PID; while pm path $APP_PKG >/dev/null 2>&1 || pm path $APP_PKG.debug >/dev/null 2>&1; do " +
            "n=0; while [ \$n -lt 120 ]; do [ \"\$(getprop $PROP)\" = 0 ] || setprop $PROP 0; sleep 5; n=\$((n+1)); done; done; rm -f $KEEPER_PID"

    /** Ends the keeper; always before the setting is turned back on, or it would undo his tap. */
    const val KEEPER_STOP = "[ -f $KEEPER_PID ] && kill \$(cat $KEEPER_PID) 2>/dev/null; rm -f $KEEPER_PID"

    /** An automatic restore (not his tap) may only run when the bars aren't off for good. */
    fun mayRestoreByItself(forGood: Boolean): Boolean = !forGood

    /** What Hearth Truck did: the value it found (to put back), and how the bars were hidden (null: not hidden). */
    data class State(val was: String? = null, val mode: String? = null) {
        val hidden get() = mode != null
    }

    enum class Action { None, Restore, HideLive }

    /** The bars may stay hidden only while all of these hold. */
    fun allowed(switchOn: Boolean, permission: Boolean, barShowing: Boolean, truckInFront: Boolean): Boolean =
        switchOn && permission && (barShowing || truckInFront)

    /**
     * What to do now. Hidden but not allowed any more: Restore. Allowed, not hidden, and the firmware follows the
     * property live (learned on an earlier tap): hide again without a flash. A first hide (or a "restart" one) always
     * waits for his tap.
     */
    fun decide(s: State, ok: Boolean, learnedLive: Boolean): Action = when {
        s.hidden && !ok -> Action.Restore
        !s.hidden && ok && learnedLive -> Action.HideLive
        else -> Action.None
    }

    /** The value to put back: what it was, or the stereo's normal 1 (never 0: that would leave no stock bars). */
    fun putBack(was: String?): String = was?.trim()?.takeIf { it.isNotEmpty() && it != "0" } ?: "1"

    /** The restore, as one shell line (also what the watchdog runs). */
    fun restoreCommand(was: String?): String = "setprop $PROP ${putBack(was)}; pkill -f com.android.systemui"

    /**
     * The root watchdog: every 5 s it looks for Hearth Truck's bar window or Hearth Truck in front; 20 s without
     * either restores and ends. The stop file means Hearth Truck stopped it on purpose (after its own restore).
     */
    fun watchdogScript(was: String?): String =
        // fine while our bar's window is up or Hearth Truck is running at all (its bar service brings the bar back);
        // only Hearth Truck gone for GONE_SECONDS while the screen is on restores (Dec 12: looking only at the focus put
        // the bars back while the screen was off or a live map had the focus, though nothing was wrong). Dec 15: the bars
        // came back on their own; the stereo closes apps when the truck is turned off and a Hearth Truck update closes it
        // too, and 20 s of that was enough to switch the stereo's bars back on for the next start. Now the time only
        // counts while the screen is on, and it's 2 minutes.
        "echo \$\$ > $PID_FILE; rm -f $STOP_FILE; n=0; while true; do sleep 5; " +
            "[ -f $STOP_FILE ] && { rm -f $STOP_FILE $PID_FILE; exit 0; }; " +
            "if pidof $APP_PKG >/dev/null || pidof $APP_PKG.debug >/dev/null || dumpsys window windows | grep -q -e '$WINDOW'; then n=0; " +
            "elif dumpsys power | grep -q '$AWAKE'; then n=\$((n+5)); else n=0; fi; " +
            "if [ \$n -ge $GONE_SECONDS ]; then ${restoreCommand(was)}; rm -f $PID_FILE; exit 0; fi; done"

    /** The stereo's bar window is there (dumpsys window windows output). */
    fun barWindowShown(dump: String): Boolean = dump.contains("NavigationBar0")

    // ---- on the stereo (Shizuku; root on the owner's stereo) ----

    private fun file(dir: File) = SafeFile(File(dir, "stock-bars.json"))

    fun load(dir: File): State = (file(dir).load() as? SafeFile.Loaded.Good)?.json?.let {
        State(it.optString("was").ifBlank { null }, it.optString("mode").ifBlank { null })
    } ?: State()

    private fun save(dir: File, s: State) {
        file(dir).save(JSONObject().put("was", s.was ?: JSONObject.NULL).put("mode", s.mode ?: JSONObject.NULL))
    }

    /** The firmware followed the property live last time (so it can hide again without a flash). */
    fun learnedLive(dir: File): Boolean = (file(dir).load() as? SafeFile.Loaded.Good)?.json?.optBoolean("live", false) ?: false

    private fun sh(cmd: String, t: Long = 20) = dev.hearthos.truck.bridge.Bridge.adb(cmd, t)

    /** Whether Hearth Truck's shell on this stereo is root (checked live), or why not. */
    fun root(): String? {
        if (!StereoKeys.shizuku()) return "needs Shizuku running"
        return if (sh("id", 10).contains("uid=0")) null else "this stereo's shell isn't root, so its bars can only be hidden while Hearth Truck is in front"
    }

    private fun prop(): String = sh("getprop $PROP", 10).lines().drop(1).joinToString("").trim()
    private fun barThere(): Boolean = barWindowShown(sh("dumpsys window windows | grep -c NavigationBar0; dumpsys window windows | grep NavigationBar0 | head -2", 15))
    private fun systemUiUp(): Boolean = sh("pidof com.android.systemui", 10).lines().drop(1).any { it.trim().isNotEmpty() && it.trim().first().isDigit() }

    fun startWatchdog(was: String?) {
        if (!watchdogWanted(forGood)) { stopWatchdog(); startKeeper(); return }
        sh(KEEPER_STOP, 10)
        sh("[ -f $PID_FILE ] && kill \$(cat $PID_FILE) 2>/dev/null; rm -f $STOP_FILE; setsid sh -c '${watchdogScript(was).replace("'", "'\\''")}' </dev/null >/dev/null 2>&1 &", 10)
    }

    private fun startKeeper() { sh("$KEEPER_STOP; setsid sh -c '${keeperScript().replace("'", "'\\''")}' </dev/null >/dev/null 2>&1 &", 10) }

    private fun stopWatchdog() { sh("touch $STOP_FILE; [ -f $PID_FILE ] && kill \$(cat $PID_FILE) 2>/dev/null; rm -f $PID_FILE", 10) }

    private fun waitFor(ms: Long, check: () -> Boolean): Boolean {
        val until = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < until) { if (check()) return true; Thread.sleep(700) }
        return check()
    }

    /** His tap: hides the stock bars everywhere (steps above). The words say what happened. Off the main thread. */
    @Synchronized
    fun hide(dir: File): String {
        root()?.let { return "Couldn't: $it." }
        val was = prop().ifBlank { "1" }
        if (was == "0" && !load(dir).hidden) return "The stereo's bars are already switched off by its own setting."
        TruckLog.log("stock bars: hiding (was $PROP=$was)")
        sh("setprop $PROP 0", 10)
        if (waitFor(2500) { !barThere() }) {
            save(dir, State(was, "live")); file(dir).save(JSONObject().put("live", true)); startWatchdog(was)
            TruckLog.log("stock bars: hidden live")
            return "Hidden. The stereo follows its setting straight away; they come back by themselves if Hearth Truck's bar goes away."
        }
        sh("pkill -f com.android.systemui", 10)
        Thread.sleep(1500)
        waitFor(15_000) { systemUiUp() }
        Thread.sleep(2000)
        if (barThere()) {
            sh("setprop $PROP ${putBack(was)}", 10)
            TruckLog.log("stock bars: still there after a SystemUI restart; put back")
            return STARTS_ONLY
        }
        // hidden: the property goes straight back, so anything that restarts SystemUI brings the stock bars back
        sh("setprop $PROP ${putBack(was)}", 10)
        if (waitFor(2500) { barThere() }) {
            sh("setprop $PROP 0", 10)
            save(dir, State(was, "live")); file(dir).save(JSONObject().put("live", true)); startWatchdog(was)
            TruckLog.log("stock bars: hidden (follows the setting live)")
            return "Hidden. They come back by themselves if Hearth Truck's bar goes away."
        }
        save(dir, State(was, "restart")); startWatchdog(was)
        TruckLog.log("stock bars: hidden until SystemUI restarts ($PROP back to ${putBack(was)})")
        return "Hidden. The stereo's own setting is back as it was, so restarting the stereo always brings its bars back."
    }

    // ---- Off from the next restart (the owner, Dec 11, 15:39: yes to restarting the stereo once) ----
    // On this stereo SystemUI only reads the setting at power-on (test 126: a SystemUI restart brought them back). So
    // his tap sets persist.sys.show_navigationbar 0 and he restarts the stereo himself; Hearth Truck never restarts it.

    /** What to do at start-up with "Turn off the stereo's bars" on. */
    enum class Startup { None, Keep, PutBack, Noted, Reapply }

    /**
     * At start-up (once Shizuku answers): switch off: nothing. On and the stereo's setting is 0: keep it while Hearth
     * Truck's own bar can come up (watchdog started), else put it back to 1 and say so. On but the setting isn't 0
     * (the watchdog or someone put it back): the switch goes off and says so.
     */
    fun startup(switchOn: Boolean, prop: String?, ourBarCan: Boolean, forGood: Boolean = false): Startup = when {
        !switchOn && !forGood -> Startup.None
        prop == null || prop.isBlank() -> Startup.None // couldn't read it: touch nothing
        // off for good: kept off at every start and after every update, whether our bar is up or not (only his tap)
        forGood -> if (prop.trim() == "0") Startup.Keep else Startup.Reapply
        !ourBarCan -> if (prop.trim() == "0") Startup.PutBack else Startup.None
        prop.trim() == "0" -> Startup.Keep
        // the switch is on but something put the setting back (seen Dec 12 at 8:23–8:36): off again, his switch stays on
        else -> Startup.Reapply
    }

    fun bootWas(dir: File): String? = (file(dir).load() as? SafeFile.Loaded.Good)?.json?.optString("bootWas")?.ifBlank { null }

    /** His tap: the stereo's bar setting off from the next restart. Off the main thread. */
    @Synchronized
    fun offAtRestart(dir: File): String {
        root()?.let { return "Couldn't: $it." }
        val was = prop().ifBlank { "1" }
        if (bootWas(dir) == null) file(dir).save(JSONObject().put("bootWas", putBack(was)))
        sh("setprop $PROP 0", 10)
        val now = prop()
        TruckLog.log("stock bars: $PROP $was → 0 for the next restart (read back $now)")
        if (now != "0") return "The stereo didn't take the change (it reads ${now.ifBlank { "nothing" }})."
        startWatchdog(putBack(was))
        return OFF_WORDS
    }

    /** His tap off: the setting back to what it was; the bars come back after a restart. Off the main thread. */
    @Synchronized
    fun onAtRestart(dir: File): String {
        root()?.let { return "Couldn't put them back: $it. Start Shizuku, then tap Bring the stock bars back again." }
        val back = putBack(bootWas(dir))
        sh(KEEPER_STOP, 10)
        sh("setprop $PROP $back", 10)
        stopWatchdog()
        file(dir).save(JSONObject().put("bootWas", JSONObject.NULL))
        TruckLog.log("stock bars: $PROP back to $back (read back ${prop()})")
        return ON_WORDS
    }

    /** Start-up check (TruckApp): the words to show, or null. Off the main thread. */
    @Synchronized
    fun startupCheck(dir: File, switchOn: Boolean, ourBarCan: Boolean, forGood: Boolean = false): Pair<Startup, String?> {
        if (!switchOn && !forGood) return Startup.None to null
        if (root() != null) return Startup.None to null
        return when (val d = startup(true, prop(), ourBarCan, forGood)) {
            Startup.Keep -> { startWatchdog(putBack(bootWas(dir))); d to null }
            Startup.PutBack -> { sh("setprop $PROP ${putBack(bootWas(dir))}", 10); file(dir).save(JSONObject().put("bootWas", JSONObject.NULL)); TruckLog.log("stock bars: put back at start (our bar can't come up)")
                d to "Hearth Truck's own bar can't come up (Display over other apps isn't allowed), so the stereo's bars are switched back on. Restart the stereo to see them." }
            Startup.Noted -> { file(dir).save(JSONObject().put("bootWas", JSONObject.NULL)); d to "The stereo's bars were switched back on (Hearth Truck's bar was gone for a while), so this is off. Turn it on again if you like." }
            Startup.Reapply -> d to reapply(dir, "at start")
            Startup.None -> d to null
        }
    }

    /**
     * Before our bar may go (the owner, Dec 12: he can never end up with no bar): the stereo's bars back on, both ways
     * (the setting for the next restart and the live hide). Null when done, else why not. Off the main thread.
     */
    @Synchronized
    fun allBack(dir: File): String? {
        root()?.let { return "the stereo's bars can't be turned back on ($it)." }
        // his tap (turning our bar off, confirmed): the one time off for good ends without Bring them back
        forGood = false
        onAtRestart(dir)
        if (load(dir).hidden) restore(dir, "our bar turned off", byPerson = true)
        return if (prop() == "0") "the stereo's bar setting stayed off." else null
    }

    /**
     * With the switch on and the setting found back on (by the stereo or anything else): it goes off again, logged
     * with when and where it was found, and the watchdog runs. Words for Settings. Off the main thread.
     */
    @Synchronized
    fun reapply(dir: File, where: String): String? {
        if (root() != null) return null
        val now = prop()
        if (now == "0") return null
        sh("setprop $PROP 0", 10)
        TruckLog.log("stock bars: found $PROP=$now $where with the switch on; set to 0 again (read back ${prop()})")
        startWatchdog(putBack(bootWas(dir)))
        return "Something turned the stereo's bar setting back on; Hearth Truck turned it off again. If the stereo's bars are showing, restart the stereo once more."
    }

    const val OFF_WORDS = "Off from the next restart: restart the stereo to make the stereo's bars go away (Hearth Truck never restarts it). They come back by themselves if Hearth Truck is gone for 2 minutes while the screen is on (not when you turn the truck off or Hearth Truck updates), and Bring the stock bars back brings them back at the next restart."
    const val ON_WORDS = "The stereo's bars are switched back on: restart the stereo to see them again."

    /** Brings the stock bars back (property as it was, SystemUI restarted). Off the main thread. */
    @Synchronized
    fun restore(dir: File, why: String, byPerson: Boolean = false): String {
        if (!byPerson && !mayRestoreByItself(forGood)) { TruckLog.log("stock bars: not brought back ($why): they're off for good"); return "The stereo's bars stay off for good." }
        val s = load(dir)
        if (!s.hidden) return "The stereo's bars are showing."
        stopWatchdog()
        sh(restoreCommand(s.was), 15)
        save(dir, State())
        TruckLog.log("stock bars: back ($why)")
        return "The stereo's bars are back ($why)."
    }

    /**
     * His pick "Off for good": any watchdog stopped, the live hide forgotten without bringing anything back, the
     * setting 0 (read back). Words for Settings. Off the main thread.
     */
    @Synchronized
    fun chooseForGood(dir: File): String {
        root()?.let { return "Couldn't: $it." }
        forGood = true
        stopWatchdog()
        if (load(dir).hidden) save(dir, State())
        val was = prop().ifBlank { "1" }
        if (bootWas(dir) == null) file(dir).save(JSONObject().put("bootWas", putBack(was)))
        sh("setprop $PROP 0", 10)
        val now = prop()
        TruckLog.log("stock bars: off for good ($PROP $was → 0, read back $now)")
        if (now != "0") return "The stereo didn't take the change (it reads ${now.ifBlank { "nothing" }})."
        startKeeper()
        return FOR_GOOD_WORDS
    }

    /** Kept off for good: the setting found changed goes back to 0, logged once per change. Never restores. Off the main thread. */
    @Synchronized
    fun keepOffNow(where: String): String? {
        if (!forGood || root() != null) return null
        val now = prop()
        if (keepOff(forGood, now) != Keep.SetOff) return null
        sh("setprop $PROP 0", 10)
        TruckLog.log("stock bars: found $PROP=$now $where; off for good, so set to 0 again (read back ${prop()})")
        return null
    }

    /** His tap: Bring the stock bars back (the only way out of off for good). Off the main thread. */
    @Synchronized
    fun bringBack(dir: File): String {
        root()?.let { return "Couldn't bring them back: $it. Start Shizuku, then tap Bring the stock bars back again." }
        forGood = false
        val words = onAtRestart(dir)
        if (load(dir).hidden) restore(dir, "his tap", byPerson = true)
        return words
    }

    const val FOR_GOOD_WORDS = "Off for good: restart the stereo once to make its bars go away. Nothing brings them back by itself (not an update, not Hearth Truck closing); only Bring the stock bars back does."

    /** Hides again without a flash, when the firmware follows the property live (learned on his tap). */
    @Synchronized
    fun hideLive(dir: File): String? {
        if (root() != null) return null
        val was = prop().ifBlank { "1" }
        sh("setprop $PROP 0", 10)
        save(dir, State(was, "live")); startWatchdog(was)
        TruckLog.log("stock bars: hidden again (live)")
        return null
    }
}

/** Turning our bar off needs the stereo's bars back first when they're off (either switch). */
fun ourBarOffNeedsStockBack(offAtRestart: Boolean, hiddenEverywhere: Boolean): Boolean = offAtRestart || hiddenEverywhere
