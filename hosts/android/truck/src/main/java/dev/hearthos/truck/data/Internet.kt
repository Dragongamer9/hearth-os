package dev.hearthos.truck.data

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch

/** Which way the stereo's internet goes now. */
enum class Way(val words: String) { CloudSim("Cloud SIM"), Wifi("Wi-Fi"), Other("Another connection"), None("No internet") }

/**
 * The stereo's connections, checked live (never a saved guess): which way the internet goes and whether it works,
 * whether the cloud SIM (mobile data) is up, the stereo's own Wi-Fi, and Hearth Truck's own Wi-Fi (the OBD adapter's,
 * joined just for Hearth Truck).
 */
data class NetNow(
    val way: Way,
    /** Android checked that this way reaches the internet. */
    val working: Boolean,
    /** A mobile-data network (the cloud SIM) is connected. */
    val simUp: Boolean,
    /** The stereo's own Wi-Fi it's on ("Wi-Fi" when Android doesn't say the name); null when it's on none. */
    val stereoWifi: String?,
    val stereoWifiInternet: Boolean,
    /** Hearth Truck's own Wi-Fi (the OBD adapter's), when it's joined. */
    val privateWifi: String?,
    val at: Long,
)

sealed class NetAction {
    data object Idle : NetAction()
    data class StartSim(val why: String) : NetAction()
    /** Let go of Hearth Truck's own Wi-Fi (it stopped the cloud SIM), then start the SIM. */
    data class LetGoOfPrivate(val why: String) : NetAction()
}

/** What the Internet card does, as plain rules (tested in InternetTest). */
object InternetRules {
    /** How long the stereo may be without internet while Hearth Truck holds its own Wi-Fi before it lets go. */
    const val GUARD_MS = 60_000L
    /** Time between tries to start the cloud SIM. */
    const val RETRY_MS = 15_000L
    /** How long after a Wi-Fi with internet drops Hearth Truck keeps trying to bring the cloud SIM back. */
    const val AFTER_DROP_MS = 3 * 60_000L

    data class Memory(val wifiLostAt: Long = 0, val noInternetSince: Long = 0, val lastStartAt: Long = 0)

    fun step(prev: NetNow?, cur: NetNow, keep: Boolean, backOnDrop: Boolean, m: Memory): Pair<NetAction, Memory> {
        val noSince = if (cur.working) 0L else if (m.noInternetSince > 0) m.noInternetSince else cur.at
        val wifiWasUp = prev != null && prev.way == Way.Wifi && prev.working
        val wifiUp = cur.way == Way.Wifi && cur.working
        val lostAt = when {
            wifiUp || cur.simUp -> 0L
            wifiWasUp -> cur.at
            else -> m.wifiLostAt
        }
        var mem = Memory(lostAt, noSince, m.lastStartAt)
        // the guard: Hearth Truck's own Wi-Fi must never cost the stereo its internet for more than a minute
        if (keep && cur.privateWifi != null && !cur.working && !cur.simUp && noSince > 0 && cur.at - noSince >= GUARD_MS) {
            mem = mem.copy(lastStartAt = cur.at)
            return NetAction.LetGoOfPrivate("no internet for ${(cur.at - noSince) / 1000} s while Hearth Truck was on ${cur.privateWifi}") to mem
        }
        // Wi-Fi with internet dropped: the cloud SIM again, at once (the service won't start it while the stereo is
        // still on a Wi-Fi, so only once the stereo is off Wi-Fi)
        if (backOnDrop && lostAt > 0 && !cur.working && !cur.simUp && cur.stereoWifi == null &&
            cur.at - lostAt <= AFTER_DROP_MS && (m.lastStartAt == 0L || cur.at - m.lastStartAt >= RETRY_MS)
        ) {
            mem = mem.copy(lastStartAt = cur.at)
            return NetAction.StartSim("the Wi-Fi with internet dropped") to mem
        }
        return NetAction.Idle to mem
    }

    /** What the card says about the internet now, in plain words, and the fix to offer (null: none needed). */
    fun explain(n: NetNow, keep: Boolean, simInstalled: Boolean): Pair<String, String?> = when {
        n.way == Way.CloudSim && n.working && n.privateWifi != null -> "Cloud SIM, with Hearth Truck on ${n.privateWifi} at the same time" to null
        n.way == Way.CloudSim && n.working -> "Cloud SIM" to null
        n.way == Way.Wifi && n.working -> "Wi-Fi (${n.stereoWifi ?: "Wi-Fi"}); the cloud SIM rests while Wi-Fi is on" to null
        n.working -> n.way.words to null
        n.stereoWifi != null && !n.stereoWifiInternet && simInstalled ->
            "No internet: the stereo is on ${n.stereoWifi}, which has none, and the cloud SIM stops whenever the stereo is on Wi-Fi." +
                (if (keep) " Let Hearth Truck join that Wi-Fi on its own instead (Find truck data › Join privately)." else "") to "obd"
        !simInstalled -> "No internet, and this stereo has no cloud SIM" to null
        n.simUp -> "The cloud SIM is connected but isn't reaching the internet yet" to "sim"
        else -> "No internet: the cloud SIM is off" to "sim"
    }
}

/** The Internet card's work: watches the connections and keeps the cloud SIM going (Settings › Internet). */
object Internet {
    val now = MutableStateFlow<NetNow?>(null)

    /** The last thing it did, or what went wrong and the fix to offer ("sim", "obd", "private"). */
    data class Note(val words: String, val bad: Boolean, val fix: String?, val at: Long = System.currentTimeMillis())
    val note = MutableStateFlow<Note?>(null)

    /** Until when the guard runs even with "Keep the cloud SIM on with Wi-Fi" off (a bridge test). */
    @Volatile var guardUntil = 0L
    /** When a start was asked, to check it came on. */
    @Volatile private var startedAt = 0L
    private var mem = InternetRules.Memory()
    @Volatile private var running = false

    fun look(context: Context, privateNet: Network?, privateName: String?): NetNow {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        var simUp = false
        var wifiOn = false
        var wifiInternet = false
        @Suppress("DEPRECATION")
        for (n in runCatching { cm.allNetworks.toList() }.getOrDefault(emptyList())) {
            if (n == privateNet) continue
            val c = runCatching { cm.getNetworkCapabilities(n) }.getOrNull() ?: continue
            if (c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) && c.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) simUp = true
            if (c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) {
                wifiOn = true
                if (c.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)) wifiInternet = true
            }
        }
        val active = runCatching { cm.activeNetwork }.getOrNull()?.takeIf { it != privateNet }
        val ac = active?.let { runCatching { cm.getNetworkCapabilities(it) }.getOrNull() }
        val way = when {
            ac == null -> Way.None
            ac.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> Way.CloudSim
            ac.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> Way.Wifi
            else -> Way.Other
        }
        val working = ac?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true
        return NetNow(way, working, simUp, if (wifiOn) wifiName(context, privateName) else null, wifiInternet, privateName.takeIf { privateNet != null }, System.currentTimeMillis())
    }

    private fun wifiName(context: Context, privateName: String?): String = runCatching {
        val wm = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as android.net.wifi.WifiManager
        @Suppress("DEPRECATION")
        val s = wm.connectionInfo?.ssid?.trim('"')
        if (s.isNullOrBlank() || s == "<unknown ssid>" || s == privateName) "Wi-Fi" else s
    }.getOrDefault("Wi-Fi")

    /** Starts the cloud SIM through its service (143 + 1001); null when it was asked, else why not. Off the main thread. */
    fun startSim(context: Context, why: String): String? {
        if (!CloudSim.installed(context)) return "this stereo has no cloud SIM service"
        val out = CloudSim.talk(context, CloudSim.startMessages(), 4)
        TruckLog.log("internet: starting the cloud SIM ($why): " + out.replace('\n', ' ').take(600))
        CloudSim.refusal(out)?.let { return it }
        if (!out.contains("sent ")) return out.replaceFirstChar { it.lowercase() }
        startedAt = System.currentTimeMillis()
        return null
    }

    /** Asks for the cloud SIM now (the card's "Turn the cloud SIM on" and "Try again"). */
    fun startSimNow(context: Context, why: String) {
        note.value = Note("Starting the cloud SIM…", false, null)
        val err = startSim(context, why)
        note.value = if (err == null) Note("Asked the cloud SIM to start ($why)", false, null) else Note("Couldn't start the cloud SIM: $err.", true, "sim")
    }

    /** Runs while the app runs: every 2 s looks at the connections and follows the two switches. */
    fun start(context: Context, scope: CoroutineScope, settings: () -> TruckSettings, obd: ObdLink) {
        if (running) return
        running = true
        scope.launch(Dispatchers.IO) {
            while (true) {
                runCatching { tick(context, settings(), obd) }.onFailure { TruckLog.log("internet: ${it.message}") }
                delay(2000)
            }
        }
    }

    private fun tick(context: Context, s: TruckSettings, obd: ObdLink) {
        val prev = now.value
        val cur = look(context, obd.privateNetwork, obd.privateName)
        now.value = cur
        if (prev == null || prev.way != cur.way || prev.simUp != cur.simUp || prev.stereoWifi != cur.stereoWifi || prev.privateWifi != cur.privateWifi)
            TruckLog.log("internet: ${cur.way.words}${if (cur.working) "" else " (not working)"} · cloud SIM ${if (cur.simUp) "up" else "down"} · stereo Wi-Fi ${cur.stereoWifi ?: "none"} · Hearth Truck's Wi-Fi ${cur.privateWifi ?: "none"}")
        // a start that was asked: did it come on?
        if (startedAt > 0) {
            if (cur.simUp) {
                note.value = Note("The cloud SIM is back on (${(cur.at - startedAt) / 1000} s)", false, null); startedAt = 0
            } else if (cur.at - startedAt > 45_000) {
                note.value = Note("The cloud SIM didn't come on within 45 s of being asked.", true, "sim"); startedAt = 0
            }
        }
        val keep = s.keepSimWithWifi || cur.at < guardUntil
        val (act, m2) = InternetRules.step(prev, cur, keep, s.simBackOnWifiDrop, mem)
        mem = m2
        when (act) {
            NetAction.Idle -> {}
            is NetAction.StartSim -> startSimNow(context, act.why)
            is NetAction.LetGoOfPrivate -> {
                val name = cur.privateWifi
                TruckLog.log("internet: letting go of $name: ${act.why}")
                obd.stop()
                Thread.sleep(1500)
                val err = startSim(context, act.why)
                note.value = Note(
                    "The cloud SIM stopped while Hearth Truck was on $name, so Hearth Truck let go of that Wi-Fi to bring your internet back" +
                        (if (err != null) ", but the cloud SIM couldn't start: $err." else ".") + " The OBD adapter is disconnected.",
                    true, "private",
                )
            }
        }
    }
}

/** The bridge's look at the internet and its test of joining the OBD adapter's Wi-Fi privately (with the guard on). */
object InternetTest {
    fun report(context: Context, obd: ObdLink): String {
        val n = Internet.look(context, obd.privateNetwork, obd.privateName)
        return "now: $n\nnote: ${Internet.note.value}\nOBD: ${obd.state.value.words}\ncloud SIM service: ${if (CloudSim.installed(context)) "on this stereo" else "not here"}"
    }

    /**
     * Joins [ssid] for Hearth Truck alone and writes down every 5 s whether the cloud SIM stays up. The guard (let go
     * of that Wi-Fi and start the SIM after 60 s without internet) runs throughout, so the stereo's internet comes back
     * by itself; at the end Hearth Truck lets go of the Wi-Fi unless [stay].
     */
    fun privateJoin(context: Context, obd: ObdLink, ssid: String, pass: String, seconds: Long, stay: Boolean, adb: (String) -> String): String {
        val out = StringBuilder()
        fun line(s: String) { out.appendLine(s) }
        val t0 = System.currentTimeMillis()
        val before = Internet.look(context, obd.privateNetwork, obd.privateName)
        line("before: $before")
        if (ssid.isBlank()) return out.append("not tested: no OBD Wi-Fi name saved (Find truck data › Join privately) and none given").toString()
        if (!before.working) return out.append("not tested: the stereo has no internet right now").toString()
        Internet.guardUntil = t0 + (seconds + 120) * 1000
        obd.connectWifi(context, "", ssid, pass)
        var looked = false
        val end = t0 + seconds.coerceIn(10, 150) * 1000
        while (System.currentTimeMillis() < end) {
            Thread.sleep(5000)
            val n = Internet.look(context, obd.privateNetwork, obd.privateName)
            line("+${(System.currentTimeMillis() - t0) / 1000} s: ${n.way.words}${if (n.working) "" else " (not working)"} · SIM ${if (n.simUp) "up" else "DOWN"} · stereo Wi-Fi ${n.stereoWifi ?: "none"} · ours ${n.privateWifi ?: "none"} · OBD ${obd.state.value.words}")
            if (!looked && n.privateWifi != null) {
                looked = true
                line("-- the networks as Android lists them (who may see each):")
                line(adb("dumpsys connectivity | grep -E 'NetworkAgentInfo\\{' | cut -c1-900"))
            }
        }
        line("-- the cloud SIM service's log while joined:")
        line(adb("logcat -d -b main,system -t 4000 | grep -i -E 'SmartCloud|needStop|isWifi|CardSelect|QCCloudSim|wifi connected' | tail -30 | cut -c1-300"))
        if (!stay) {
            obd.stop()
            line("let go of $ssid")
            var back = false
            for (k in 0 until 9) {
                Thread.sleep(5000)
                val n = Internet.look(context, null, null)
                if (n.working) { back = true; line("internet back: ${n.way.words} after ${(k + 1) * 5} s"); break }
                if (k == 2 && !n.simUp) line("start the cloud SIM: ${Internet.startSim(context, "after the private Wi-Fi test") ?: "asked"}")
            }
            if (!back) line("internet still not back after 45 s; the guard keeps trying")
        }
        line("note: ${Internet.note.value}")
        return out.toString()
    }
}
