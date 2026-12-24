package dev.hearthos.truck.data

import android.content.Context
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.io.File
import java.net.InetSocketAddress
import java.net.Socket

/**
 * Shizuku starts by itself when the stereo starts, with no Wi-Fi (the owner, Dec 19: "we need to find a way to have
 * Shizuku start automatically or something, but it can't start because there's no Wi-Fi").
 *
 * How: Shizuku normally needs Wireless debugging, and that needs a Wi-Fi network. But the stereo's own adb (adbd, whose
 * shell is root on this stereo) can also listen on a plain port, which Hearth Truck reaches on 127.0.0.1 inside the
 * stereo itself, so no network at all is needed:
 *  1. Set it up (his tap, once, while Shizuku is running): USB debugging on, persist.adb.tcp.port 5555 (adbd reads it
 *     each time it starts), Hearth Truck's own adb key made and added to the stereo's allowed keys (what "Always allow"
 *     does), and port 5555 closed to everything but the stereo itself (a firewall rule, made again at every start).
 *  2. When the stereo starts, Hearth Truck connects to 127.0.0.1:5555 with its key (dadb, Apache-2.0, mobile.dev) and
 *     runs Shizuku's own starter (Shizuku's lib/<abi>/libshizuku.so, the same command Shizuku shows for adb). Shizuku is
 *     up a few seconds later, and everything waiting for it (Maps card, the stereo's bars kept off) carries on.
 *  If the key couldn't be added, the stereo asks once on screen ("Allow USB debugging?"): tick "Always allow" and Allow.
 *  If the stereo doesn't keep the port (its firmware resets some settings at start), the fallback is the older one:
 *  Wireless debugging turned on once any Wi-Fi is joined (ShizukuBoot), the OBD adapter's Wi-Fi counts.
 *
 * Quiet: a few tries after a start (now, 15 s, 45 s, 2 min, 5 min), each logged once, then it stops; Try again in
 * Settings. Nothing runs while Shizuku is up.
 */
object ShizukuStart {
    const val HOST = "127.0.0.1"
    const val PORT = 5555
    const val PORT_PROP = "persist.adb.tcp.port"
    const val SHIZUKU = ShizukuBoot.SHIZUKU
    const val KEYS = "/data/misc/adb/adb_keys"

    /** Only the stereo itself may reach its adb port (made again at every start: the stereo drops these at a restart). */
    val FIREWALL = "for t in iptables ip6tables; do \$t -C INPUT -p tcp --dport $PORT ! -i lo -j DROP 2>/dev/null || \$t -I INPUT -p tcp --dport $PORT ! -i lo -j DROP 2>/dev/null; done; true"

    /** What's true right now (all read live). */
    data class Facts(
        val installed: Boolean,
        /** Shizuku's server answers (it may still be waiting to allow Hearth Truck). */
        val running: Boolean,
        /** Running and Hearth Truck may use it. */
        val ready: Boolean,
        /** His setting: starting with no Wi-Fi is set up. */
        val noWifiOn: Boolean,
        /** Hearth Truck's own adb key exists. */
        val keyMade: Boolean,
        /** The stereo's adb answers on 127.0.0.1:5555 right now. */
        val portOpen: Boolean,
        /** His older switch: Wireless debugging when the truck starts (needs a Wi-Fi network). */
        val wirelessOn: Boolean,
        val mayWriteSecure: Boolean,
        val wifiJoined: Boolean,
        /** USB debugging (adb itself) on; null when it can't be read. */
        val adbEnabled: Boolean?,
    )

    enum class Method(val words: String) { Loopback("the stereo's own adb, no Wi-Fi"), WirelessOnWifi("Wireless debugging on a Wi-Fi network"), None("not set up") }

    fun method(f: Facts): Method = when {
        f.noWifiOn && f.keyMade -> Method.Loopback
        f.wirelessOn && f.mayWriteSecure -> Method.WirelessOnWifi
        else -> Method.None
    }

    /** What one try does. */
    enum class Step { Nothing, Connect, TurnOnAdb, WirelessOn, WaitWifi, WaitPort }

    /**
     * One try's step: nothing while Shizuku runs or isn't installed; the stereo's own adb when it's set up and answering;
     * adb switched back on when it's off; while the port stays shut (after two tries) the Wi-Fi way when he has it on.
     */
    fun step(f: Facts, triesDone: Int): Step = when {
        !f.installed || f.running -> Step.Nothing
        method(f) == Method.Loopback -> when {
            f.portOpen -> Step.Connect
            f.adbEnabled == false && f.mayWriteSecure -> Step.TurnOnAdb
            triesDone >= 2 && f.wirelessOn && f.mayWriteSecure -> if (f.wifiJoined) Step.WirelessOn else Step.WaitWifi
            else -> Step.WaitPort
        }
        method(f) == Method.WirelessOnWifi -> if (f.wifiJoined) Step.WirelessOn else Step.WaitWifi
        else -> Step.Nothing
    }

    /** How one try ended. `retry`: another try after a while can help. */
    sealed class Outcome(val words: String, val retry: Boolean, val bad: Boolean = false) {
        object Started : Outcome("Shizuku started by itself (no Wi-Fi needed).", false)
        object AlreadyRunning : Outcome("Shizuku is running.", false)
        object NotInstalled : Outcome("Shizuku isn't on the stereo.", false, true)
        object NotSetUp : Outcome("Starting by itself isn't set up.", false)
        object PortClosed : Outcome("The stereo's adb isn't answering on $HOST:$PORT yet.", true, true)
        object NotAllowed : Outcome("The stereo is asking whether to allow Hearth Truck's adb: tick \"Always allow\" and tap Allow.", true, true)
        class StarterFailed(said: String) : Outcome("Shizuku's starter didn't start it: $said", true, true)
        object AdbTurnedOn : Outcome("USB debugging was off; Hearth Truck turned it on.", true)
        object WirelessTurnedOn : Outcome("Wireless debugging is on: Start in Shizuku is one tap.", false)
        object WaitingWifi : Outcome("Waiting for any Wi-Fi network (the OBD adapter's counts) to turn on Wireless debugging.", false)
    }

    /** The waits between tries after a start: then it stops until Try again (never loops, never hammers). */
    val RETRY_MS = listOf(15_000L, 45_000L, 120_000L, 300_000L)

    fun retryAfter(triesDone: Int, o: Outcome): Long? = if (!o.retry) null else RETRY_MS.getOrNull(triesDone - 1)

    /** What his Settings row does. */
    enum class Button(val label: String) { GetShizuku("Get Shizuku"), OpenShizuku("Open Shizuku"), SetUp("Set it up"), TryAgain("Try again"), AllowShizuku("Allow it") }

    data class Status(val words: String, val button: Button?, val bad: Boolean, val canTurnOff: Boolean)

    /** The row, from the live facts and the last try (null: none since start, or one is running when `trying`). */
    fun status(f: Facts, last: Outcome?, trying: Boolean): Status = when {
        !f.installed -> Status("Shizuku isn't on the stereo. Get it, start it once, then come back here.", Button.GetShizuku, true, false)
        f.running && !f.ready -> Status("Shizuku is running but hasn't allowed Hearth Truck yet.", Button.AllowShizuku, true, f.noWifiOn)
        f.ready && f.noWifiOn && f.keyMade -> Status("On: Shizuku is running, and it starts by itself whenever the stereo starts, with no Wi-Fi." +
            (if (last == Outcome.Started) " Hearth Truck started it this time." else ""), null, false, true)
        f.ready -> Status("Shizuku is running now. Set it up once and it starts by itself after every restart, with no Wi-Fi.", Button.SetUp, false, false)
        !f.noWifiOn || !f.keyMade -> Status("Shizuku isn't running. Setting this up needs it running once: start it in Shizuku (with Wireless debugging), then tap Set it up here.", Button.OpenShizuku, true, false)
        trying -> Status("Starting Shizuku…", null, false, true)
        last != null && last != Outcome.AlreadyRunning -> Status("Shizuku isn't running. ${last.words}" + if (last == Outcome.PortClosed) " The stereo may have reset its adb setting at start; Try again, or set it up again with Shizuku running." else "", Button.TryAgain, true, true)
        else -> Status("Shizuku isn't running yet.", Button.TryAgain, true, true)
    }

    /** The shell line that starts Shizuku: its own starter (what Shizuku shows for adb), or its older start.sh. */
    fun starterCommand(nativeLibraryDir: String?): String {
        val sh = "sh /storage/emulated/0/Android/data/$SHIZUKU/start.sh"
        return if (nativeLibraryDir.isNullOrBlank()) sh else "s='$nativeLibraryDir/libshizuku.so'; if [ -f \"\$s\" ]; then \"\$s\"; else $sh; fi"
    }

    /** The one-time setup, as one root shell line (through Shizuku): adb on, its port, our key allowed, the firewall. */
    fun setupCommand(pubKeyPath: String): String =
        "settings put global adb_enabled 1; setprop $PORT_PROP $PORT; " +
            "touch $KEYS; k=\$(cat '$pubKeyPath'); grep -qF \"\${k%% *}\" $KEYS || printf '\\n%s\\n' \"\$k\" >> $KEYS; " +
            "chown system:shell $KEYS 2>/dev/null; chmod 640 $KEYS; restorecon $KEYS 2>/dev/null; $FIREWALL; " +
            "echo port=\$(getprop $PORT_PROP); grep -cF \"\${k%% *}\" $KEYS | sed 's/^/key=/'"

    /** Turning it off: the port forgotten and our key taken out of the stereo's allowed keys. */
    fun undoCommand(pubKeyPath: String): String =
        "setprop $PORT_PROP ''; k=\$(cat '$pubKeyPath' 2>/dev/null); [ -n \"\$k\" ] && grep -vF \"\${k%% *}\" $KEYS > $KEYS.new && cat $KEYS.new > $KEYS; rm -f $KEYS.new; echo port=\$(getprop $PORT_PROP)"

    /** What the setup printed: the port and whether our key is in the allowed keys. */
    fun setupResult(out: String): Pair<Boolean, Boolean> =
        out.lines().any { it.trim() == "port=$PORT" } to out.lines().any { it.trim().startsWith("key=") && (it.trim().removePrefix("key=").toIntOrNull() ?: 0) > 0 }

    // ---- on the stereo ----

    private val _last = MutableStateFlow<Outcome?>(null)
    val last: StateFlow<Outcome?> = _last
    private val _trying = MutableStateFlow(false)
    val trying: StateFlow<Boolean> = _trying

    private fun keyDir(ctx: Context) = File(ctx.noBackupFilesDir, "adb")
    private fun privKey(ctx: Context) = File(keyDir(ctx), "adbkey")
    private fun pubKey(ctx: Context) = File(keyDir(ctx), "adbkey.pub")

    /** Hearth Truck's own adb key is there (made when this was set up). */
    fun keyMade(ctx: Context): Boolean = privKey(ctx).exists() && pubKey(ctx).exists()

    fun portOpen(): Boolean = runCatching { Socket().use { it.connect(InetSocketAddress(HOST, PORT), 400); true } }.getOrDefault(false)

    private fun wifiJoined(ctx: Context): Boolean = runCatching {
        val cm = ctx.getSystemService(android.net.ConnectivityManager::class.java)
        cm.allNetworks.any { cm.getNetworkCapabilities(it)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) == true }
    }.getOrDefault(false)

    fun facts(ctx: Context, s: TruckSettings): Facts {
        val b = ShizukuBoot.now(ctx)
        val ping = runCatching { rikka.shizuku.Shizuku.pingBinder() }.getOrDefault(false)
        return Facts(
            installed = b.installed,
            running = ping,
            ready = ping && dev.hearthos.truck.bridge.Bridge.shizuku() == "Ready",
            noWifiOn = s.shizukuNoWifi,
            keyMade = keyMade(ctx),
            portOpen = portOpen(),
            wirelessOn = s.wirelessDebugAtStart,
            mayWriteSecure = b.mayWriteSecure,
            wifiJoined = wifiJoined(ctx),
            adbEnabled = runCatching { android.provider.Settings.Global.getInt(ctx.contentResolver, android.provider.Settings.Global.ADB_ENABLED) == 1 }.getOrNull(),
        )
    }

    /** His tap: set it up once (Shizuku must be running). Words for Settings, and whether it's set up. Off the main thread. */
    @Synchronized
    fun setUp(ctx: Context): Pair<String, Boolean> {
        if (dev.hearthos.truck.bridge.Bridge.shizuku() != "Ready") return "Shizuku isn't running: start it in Shizuku, then tap Set it up again." to false
        val made = runCatching {
            if (!privKey(ctx).exists() || !pubKey(ctx).exists()) dadb.AdbKeyPair.generate(privKey(ctx), pubKey(ctx))
        }
        if (made.isFailure) return "Hearth Truck couldn't make its adb key: ${made.exceptionOrNull()?.message}. Try again." to false
        // the key file is Hearth Truck's own; the root shell reads it where it is (nothing of it goes in the log)
        val out = dev.hearthos.truck.bridge.Bridge.adb(setupCommand(pubKey(ctx).absolutePath), 20)
        val (port, key) = setupResult(out)
        TruckLog.log("shizuku without wi-fi: set up (port ${if (port) "set" else "not set"}, key ${if (key) "allowed" else "not added"})")
        if (!port) return "The stereo didn't take its adb port setting (${out.lines().lastOrNull { it.isNotBlank() }?.take(80) ?: "no answer"}). Try again." to false
        return (if (key) "Set up. From the next start of the stereo, Shizuku starts by itself with no Wi-Fi. Restart the stereo once to try it."
        else "Set up. The first time the stereo starts, it asks whether to allow Hearth Truck's adb: tick \"Always allow\" and tap Allow (once). After that Shizuku starts by itself with no Wi-Fi.") to true
    }

    /** His tap: turned off (port forgotten, our key out of the stereo's allowed keys, our key deleted). Off the main thread. */
    @Synchronized
    fun turnOff(ctx: Context): String {
        val out = if (dev.hearthos.truck.bridge.Bridge.shizuku() == "Ready") dev.hearthos.truck.bridge.Bridge.adb(undoCommand(pubKey(ctx).absolutePath), 20)
        else "can't: Shizuku isn't running"
        privKey(ctx).delete(); pubKey(ctx).delete()
        TruckLog.log("shizuku without wi-fi: turned off (${out.lines().lastOrNull { it.isNotBlank() } ?: ""})")
        return if (out.startsWith("can't")) "Off. The stereo still has its adb port set until Shizuku runs and you set it up and turn it off again (Hearth Truck's key is gone, so nothing can use it)."
        else "Off. The stereo's adb port is forgotten and Hearth Truck's key is removed."
    }

    /** Connects to the stereo's own adb and runs Shizuku's starter. Off the main thread. */
    private fun connectAndStart(ctx: Context): Outcome {
        if (!portOpen()) return Outcome.PortClosed
        val kp = runCatching { dadb.AdbKeyPair.read(privKey(ctx), pubKey(ctx)) }.getOrElse { return Outcome.StarterFailed("Hearth Truck's adb key couldn't be read (${it.message}); set it up again") }
        val lib = runCatching { ctx.packageManager.getApplicationInfo(SHIZUKU, 0).nativeLibraryDir }.getOrNull()
        return try {
            // 45 s to read: the first time, the stereo may be waiting for "Allow" on its screen
            dadb.Dadb.create(HOST, PORT, kp, 3_000, 45_000).use { d ->
                fun run(cmd: String): String = d.open("shell:$cmd").use { it.source.readUtf8() }
                run(FIREWALL)
                val said = run(starterCommand(lib))
                val until = System.currentTimeMillis() + 15_000
                while (System.currentTimeMillis() < until) {
                    if (runCatching { rikka.shizuku.Shizuku.pingBinder() }.getOrDefault(false)) return Outcome.Started
                    Thread.sleep(1000)
                }
                Outcome.StarterFailed(said.lines().lastOrNull { it.isNotBlank() }?.take(120) ?: "no answer")
            }
        } catch (e: java.net.SocketTimeoutException) {
            Outcome.NotAllowed
        } catch (e: java.io.IOException) {
            if (portOpen()) Outcome.NotAllowed else Outcome.PortClosed
        } catch (e: Exception) {
            Outcome.StarterFailed(e.message ?: e.javaClass.simpleName)
        }
    }

    /** One try (at start or his Try again): what it did, logged once. Off the main thread. */
    @Synchronized
    fun tryOnce(ctx: Context, s: TruckSettings, triesDone: Int, why: String): Outcome {
        _trying.value = true
        try {
            val f = facts(ctx, s)
            val o = when (step(f, triesDone)) {
                Step.Nothing -> when { !f.installed -> Outcome.NotInstalled; f.running -> Outcome.AlreadyRunning; else -> Outcome.NotSetUp }
                Step.Connect -> connectAndStart(ctx)
                Step.TurnOnAdb -> runCatching { android.provider.Settings.Global.putInt(ctx.contentResolver, android.provider.Settings.Global.ADB_ENABLED, 1); Outcome.AdbTurnedOn }
                    .getOrElse { Outcome.StarterFailed("USB debugging couldn't be turned on (${it.message})") }
                Step.WirelessOn -> ShizukuBoot.atStart(ctx, true, false)?.let { Outcome.StarterFailed(it) } ?: Outcome.WirelessTurnedOn
                Step.WaitWifi -> Outcome.WaitingWifi
                Step.WaitPort -> Outcome.PortClosed
            }
            TruckLog.log("shizuku start ($why, try ${triesDone + 1}, ${method(f).words}): ${o.words}")
            _last.value = o
            if (o == Outcome.Started) dev.hearthos.truck.bridge.ShizukuWatch.check("started by Hearth Truck")
            return o
        } finally {
            _trying.value = false
        }
    }

    /** When the stereo starts (or Hearth Truck restarts): a few tries, then it stops. */
    suspend fun atBoot(ctx: Context, settings: () -> TruckSettings) {
        delay(8_000)
        var tries = 0
        while (true) {
            val o = tryOnce(ctx, settings(), tries, "at start")
            tries++
            if (o == Outcome.WaitingWifi) { whenWifi(ctx) { tryOnce(ctx, settings(), tries, "Wi-Fi joined") }; return }
            val wait = retryAfter(tries, o) ?: return
            delay(wait)
        }
    }

    /** Once, when a Wi-Fi network comes (the Wireless debugging fallback): one try, then the listener goes. */
    private fun whenWifi(ctx: Context, then: () -> Unit) {
        runCatching {
            val cm = ctx.getSystemService(android.net.ConnectivityManager::class.java)
            val req = android.net.NetworkRequest.Builder().addTransportType(android.net.NetworkCapabilities.TRANSPORT_WIFI).build()
            cm.registerNetworkCallback(req, object : android.net.ConnectivityManager.NetworkCallback() {
                @Volatile var done = false
                override fun onAvailable(network: android.net.Network) {
                    if (done) return
                    done = true
                    runCatching { cm.unregisterNetworkCallback(this) }
                    Thread { runCatching { then() } }.start()
                }
            })
        }.onFailure { TruckLog.log("shizuku start: couldn't wait for Wi-Fi (${it.message})") }
    }
}
