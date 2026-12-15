package dev.hearthos.truck.data

import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch

/**
 * The OBD adapter's Wi-Fi on Hearth Truck's own link, so the cloud SIM keeps running (the owner, Dec 11: "I just need
 * the Sim on so i can have data while using the obd2"). The SIM's service stops the SIM whenever Android's Wi-Fi is
 * connected to anything, so Android's Wi-Fi is turned off and "Wi-Fi scanning" on (that keeps the chip powered with no
 * Android connection); the stereo's own wpa_supplicant joins the adapter on wlan0 with its own config, the link gets
 * an address on the adapter's subnet, and one routing rule sends only that subnet over wlan0. Everything else (music,
 * maps) stays on the cloud SIM. Proven on his stereo Dec 11 16:23 CT (ATZ "OBDII v1.5", ATRV 13.6 V with the SIM up).
 *
 * The stereo's wpa_supplicant doesn't run as root, so its folder and config must be readable by it (a root-only
 * config failed with Permission denied on his stereo, Dec 11 16:46).
 *
 * Needs the stereo's root shell (through Shizuku). Every change is undone when the switch goes off, when Android's
 * Wi-Fi is turned on by anyone (ours steps aside first), and at app start if the switch is off; the two Android
 * values it changes (Wi-Fi on, Wi-Fi scanning) are kept in its folder and put back. A reboot clears the rest.
 */
object OwnWifiLink {
    const val DIR = "/data/local/tmp/hearth-obdlink"
    const val TABLE = 777
    const val PRIO = 9000

    sealed class State(val words: String) {
        data object Off : State("Off")
        data class Starting(val step: String) : State("Starting: $step")
        data class Up(val ssid: String, val subnet: String) : State("On: Hearth Truck is on $ssid by itself; the cloud SIM carries your internet")
        data class Failed(val why: String) : State(why)
    }

    val state = MutableStateFlow<State>(State.Off)

    /** The adapter's subnet and Hearth Truck's address on it, from where the adapter answers ("192.168.0.10:35000"). */
    fun addressing(hostPort: String): Pair<String, String> {
        val host = hostPort.substringBefore(':').ifBlank { "192.168.0.10" }
        val parts = host.split('.')
        val base = if (parts.size == 4 && parts.all { it.toIntOrNull() in 0..255 }) parts.take(3).joinToString(".") else "192.168.0"
        val mine = if (parts.size == 4 && parts[3] == "77") 78 else 77
        return "$base.0/24" to "$base.$mine/24"
    }

    /** The supplicant's config for the adapter: open, or WPA2 with its password (SSID written as hex, so any name works). */
    fun config(ssid: String, pass: String): String {
        val hex = ssid.toByteArray().joinToString("") { "%02x".format(it) }
        val sec = if (pass.isEmpty()) " key_mgmt=NONE\n" else " key_mgmt=WPA-PSK\n psk=\"" + pass.replace("\\", "\\\\").replace("\"", "\\\"") + "\"\n"
        return "ctrl_interface=$DIR/ctrl\nnetwork={\n ssid=$hex\n scan_ssid=1\n$sec}\n"
    }

    /** The undo, as a shell script: our supplicant first, then the rule, the route, the address, then Android's values. */
    fun stopScript(address: String, putWifiBack: Boolean): String = """
        D=$DIR
        [ -f ${'$'}D/wpa.pid ] && kill ${'$'}(cat ${'$'}D/wpa.pid) 2>/dev/null; rm -f ${'$'}D/wpa.pid
        for i in 1 2 3; do ip rule del lookup $TABLE prio $PRIO 2>/dev/null || break; done
        ip route flush table $TABLE 2>/dev/null
        ip addr del $address dev wlan0 2>/dev/null
        rm -f ${'$'}D/obd.conf
        if [ -f ${'$'}D/scan.old ]; then S=${'$'}(cat ${'$'}D/scan.old); [ "${'$'}S" = null ] && S=0; settings put global wifi_scan_always_enabled ${'$'}S; rm -f ${'$'}D/scan.old; fi
        if [ -f ${'$'}D/wifi_on.old ]; then W=${'$'}(cat ${'$'}D/wifi_on.old); rm -f ${'$'}D/wifi_on.old; ${if (putWifiBack) "[ \"${'$'}W\" = 1 ] && [ \"${'$'}(settings get global wifi_on)\" != 1 ] && svc wifi enable" else "true"}; fi
        echo RESULT stopped
    """.trimIndent()

    /** Joining, as a shell script; ends with "RESULT ok" or "RESULT fail <why>" (and undoes itself on a fail). */
    fun startScript(ssid: String, pass: String, subnet: String, address: String): String {
        val conf = java.util.Base64.getEncoder().encodeToString(config(ssid, pass).toByteArray())
        val undo = stopScript(address, putWifiBack = true)
        return """
            D=$DIR; mkdir -p ${'$'}D; chmod 777 ${'$'}D
            [ -f ${'$'}D/wpa.pid ] && kill ${'$'}(cat ${'$'}D/wpa.pid) 2>/dev/null; rm -f ${'$'}D/wpa.pid
            [ -f ${'$'}D/wifi_on.old ] || settings get global wifi_on > ${'$'}D/wifi_on.old
            [ -f ${'$'}D/scan.old ] || settings get global wifi_scan_always_enabled > ${'$'}D/scan.old
            settings put global wifi_scan_always_enabled 1
            svc wifi disable
            for i in 1 2 3 4 5 6 7 8 9 10; do [ "${'$'}(getprop init.svc.wpa_supplicant)" = running ] || break; sleep 1; done
            ok=0; for i in 1 2 3 4 5 6 7 8 9 10; do sleep 1; ip link set wlan0 up 2>/dev/null && ip link show wlan0 | grep -q ',UP' && { ok=1; break; }; done
            if [ ${'$'}ok != 1 ]; then echo "RESULT fail the Wi-Fi chip didn't come up for Hearth Truck's own link"; ${undo.replace("echo RESULT stopped", "true")}; exit 0; fi
            echo $conf | base64 -d > ${'$'}D/obd.conf; chmod 644 ${'$'}D/obd.conf
            setsid /vendor/bin/hw/wpa_supplicant -i wlan0 -D nl80211 -c ${'$'}D/obd.conf < /dev/null > /dev/null 2>&1 &
            echo ${'$'}! > ${'$'}D/wpa.pid
            sleep 2
            /vendor/bin/wpa_cli -p ${'$'}D/ctrl -i wlan0 select_network 0 > /dev/null 2>&1
            /vendor/bin/wpa_cli -p ${'$'}D/ctrl -i wlan0 reconnect > /dev/null 2>&1
            ok=0; for i in ${'$'}(seq 1 15); do sleep 1; /vendor/bin/wpa_cli -p ${'$'}D/ctrl -i wlan0 status 2>/dev/null | grep -q 'wpa_state=COMPLETED' && { ok=1; break; }; done
            if [ ${'$'}ok != 1 ]; then echo "RESULT fail couldn't join the adapter's Wi-Fi (is the truck on and the adapter plugged in?)"; ${undo.replace("echo RESULT stopped", "true")}; exit 0; fi
            ip addr replace $address dev wlan0
            ip route replace $subnet dev wlan0 table $TABLE
            ip rule del lookup $TABLE prio $PRIO 2>/dev/null
            ip rule add to $subnet lookup $TABLE prio $PRIO
            echo RESULT ok
        """.trimIndent()
    }

    /** "RESULT ok" / "RESULT fail why" from a script's output; null when it said neither (it didn't run). */
    fun result(out: String): Pair<Boolean, String>? {
        val line = out.lines().lastOrNull { it.startsWith("RESULT ") } ?: return null
        return if (line == "RESULT ok") true to "" else false to line.removePrefix("RESULT fail ").trim()
    }

    /** Whether Android's own Wi-Fi is on now (checked live). */
    fun androidWifiOn(context: Context): Boolean =
        runCatching { android.provider.Settings.Global.getInt(context.contentResolver, "wifi_on") != 0 }.getOrDefault(false)

    @Volatile private var address = "192.168.0.77/24"
    @Volatile private var running = false
    private var ticks = 0

    /** Joins the adapter on our own link, then starts the SIM if it's down and connects the OBD link. Off the main thread. */
    fun start(context: Context, obd: ObdLink, ssid: String, pass: String, hostPort: String) {
        if (ssid.isBlank()) { state.value = State.Failed("Set the OBD adapter's Wi-Fi name first (Find truck data › Join privately)"); return }
        val shell = dev.hearthos.truck.bridge.Bridge.shizuku()
        if (shell != "Ready") { state.value = State.Failed("Needs the stereo's root shell through Shizuku: $shell"); return }
        if (!dev.hearthos.truck.bridge.Bridge.adb("id -u", 10).lines().any { it.trim() == "0" }) { state.value = State.Failed("Shizuku runs without root on this stereo, so Hearth Truck can't make its own Wi-Fi link"); return }
        val (subnet, addr) = addressing(hostPort)
        address = addr
        state.value = State.Starting("joining $ssid")
        obd.stop()
        val out = dev.hearthos.truck.bridge.Bridge.adb(startScript(ssid, pass, subnet, addr), 60)
        TruckLog.log("own wifi link: " + out.replace('\n', ' ').take(400))
        val r = result(out)
        if (r == null || !r.first) { state.value = State.Failed("Couldn't make the OBD link: ${r?.second ?: out.take(200)}"); return }
        state.value = State.Up(ssid, subnet)
        if (Internet.now.value?.simUp != true) Internet.startSim(context, "the OBD adapter's own link is up")
        obd.connectWifi(context, hostPort.ifBlank { subnet.substringBeforeLast('.') + ".10:35000" })
    }

    /** Undoes everything; puts Android's Wi-Fi back on only when [putWifiBack] (not when someone else just turned it on). */
    fun stop(obd: ObdLink?, putWifiBack: Boolean, why: State = State.Off) {
        obd?.stop()
        val out = dev.hearthos.truck.bridge.Bridge.adb(stopScript(address, putWifiBack), 30)
        TruckLog.log("own wifi link stopped: " + out.replace('\n', ' ').take(200))
        state.value = why
    }

    /** At app start and every few seconds: follows the switch, and steps aside the moment Android's Wi-Fi comes on. */
    fun watch(context: Context, scope: CoroutineScope, settings: () -> TruckSettings, obd: ObdLink) {
        if (running) return
        running = true
        scope.launch(Dispatchers.IO) {
            // a link left from before (the app was stopped): undo it unless the switch is on
            delay(5000)
            if (!settings().obdOwnLink && dev.hearthos.truck.bridge.Bridge.shizuku() == "Ready" &&
                dev.hearthos.truck.bridge.Bridge.adb("[ -f $DIR/wifi_on.old ] && echo left", 10).contains("left")
            ) stop(null, putWifiBack = true)
            while (true) {
                val s0 = settings()
                // Pause OBD counts as the switch off for the OBD side: nothing goes to the adapter (Dec 12)
                val s = if (s0.obdPaused) s0.copy(obdOwnLink = false) else s0
                val st = state.value
                when {
                    s.obdOwnLink && st is State.Up && androidWifiOn(context) ->
                        stop(obd, putWifiBack = false, why = State.Failed("Android's Wi-Fi was turned on, so Hearth Truck let go of its own OBD link (the cloud SIM stops while the stereo is on Wi-Fi)"))
                    s.obdOwnLink && st is State.Off -> start(context, obd, s.obdSsid.ifEmpty { s.obdLinkSsid }, if (s.obdSsid.isEmpty()) "" else s.obdPass, s.obdWifi)
                    !s.obdOwnLink && (st is State.Up || st is State.Starting) -> stop(obd, putWifiBack = true)
                    !s.obdOwnLink && st is State.Failed -> state.value = State.Off
                    // it couldn't start because Shizuku wasn't running yet after the stereo started (Dec 12: fuel and battery stayed
                    // blank all morning): try again every 30 s, and at once when Shizuku comes up. Never after Android's
                    // Wi-Fi was turned on (that's his choice). This joins the Wi-Fi only; the adapter sees nothing until then
                    s.obdOwnLink && st is State.Failed && ownLinkWaitsForShizuku(st.words) -> {
                        val now = System.currentTimeMillis()
                        if (failedAt == 0L) failedAt = now
                        val shz = dev.hearthos.truck.bridge.ShizukuWatch.ready
                        if (ownLinkRetryDue(failedAt, now, shz && !shzWas)) {
                            failedAt = 0L
                            // logged once per reason (Dec 15: every 36 s filled the log and pushed out the stock bars lines)
                            val why = st.words.take(80)
                            if (why != retryLogged) { TruckLog.log("own wifi link: trying again every 30 s ($why)"); retryLogged = why }
                            state.value = State.Off
                        }
                        shzWas = shz
                    }
                }
                if (state.value !is State.Failed) failedAt = 0L
                if (state.value is State.Up) retryLogged = null
                // the OBD link dropped while our Wi-Fi link is still up: connect it again after 15 s, 1 min, 5 min, then not
                // again until Hearth Truck starts again or he taps Connect (the owner's lights, Dec 12; was every 15 s)
                if (obd.state.value is LinkState.Reading) obdFailures = 0
                if (s.obdOwnLink && state.value is State.Up && obd.state.value is LinkState.Failed) {
                    val now = System.currentTimeMillis()
                    if (obdFailedSeen == 0L) obdFailedSeen = now
                    val wait = ObdBackoff.next(obdFailures)
                    if (wait == null) { if (!gaveUp) { gaveUp = true; TruckLog.log("own wifi link: the OBD link dropped $obdFailures times; not connecting again until Hearth Truck starts again or Connect is tapped") } }
                    else if (now - obdFailedSeen >= wait) {
                        obdFailures++; obdFailedSeen = 0L
                        TruckLog.log("own wifi link: the OBD link dropped (${obd.state.value.words}); connecting again (try $obdFailures)")
                        obd.connectWifi(context, s.obdWifi.ifBlank { currentSubnet().substringBeforeLast('.') + ".10:35000" })
                    }
                } else obdFailedSeen = 0L
                // every 30 s while the link is up: does the SIM really carry data?
                if (state.value is State.Up && ++ticks % 10 == 0) simData.value = pingSim() else if (state.value !is State.Up) simData.value = null
                delay(3000)
            }
        }
    }

    @Volatile private var failedAt = 0L
    @Volatile private var shzWas = false
    /** The reason last written to the log for "trying again" (each reason once, until the link comes up). */
    @Volatile private var retryLogged: String? = null
    @Volatile private var obdFailedSeen = 0L
    @Volatile private var obdFailures = 0
    @Volatile private var gaveUp = false

    /** He tapped Connect (or Hearth Truck started): the backoff starts over. */
    fun resetBackoff() { obdFailures = 0; obdFailedSeen = 0L; gaveUp = false }
    private fun currentSubnet(): String = (state.value as? State.Up)?.subnet ?: "192.168.0.0"

        /** Whether the cloud SIM really has data while the link is up: 1.1.1.1 answered over the mobile interface (live). */
    val simData = MutableStateFlow<Boolean?>(null)

    /** The ping, through the root shell: "ok", "no" or why it couldn't look. */
    fun pingSim(): Boolean? {
        val out = dev.hearthos.truck.bridge.Bridge.adb("IF=${'$'}(ip -4 addr | grep -oE 'scope global rmnet[_a-z0-9]*' | awk '{print ${'$'}3}' | head -1); [ -z \"${'$'}IF\" ] && { echo PING none; exit 0; }; ping -I ${'$'}IF -c 1 -W 3 1.1.1.1 > /dev/null 2>&1 && echo PING ok || echo PING no", 10)
        return when { out.contains("PING ok") -> true; out.contains("PING no") || out.contains("PING none") -> false; else -> null }
    }

    /** "Try again" after a failure: back to Off, so the watcher starts it again while the switch is on. */
    fun retry() { if (state.value is State.Failed) state.value = State.Off }
}


/** Whether our own OBD link that couldn't start should try again now: 30 s after, or at once when Shizuku just came up. */
fun ownLinkRetryDue(failedAt: Long, now: Long, shizukuJustUp: Boolean): Boolean = shizukuJustUp || now - failedAt >= 30_000

/** The own link failed only for want of Shizuku (or its root shell), so it may try again by itself. */
fun ownLinkWaitsForShizuku(why: String): Boolean = why.contains("Shizuku") && !why.contains("Wi-Fi was turned on")
