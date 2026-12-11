package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.CloudSim
import dev.hearthos.truck.data.Internet
import dev.hearthos.truck.data.InternetRules
import dev.hearthos.truck.data.NetNow
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.Way
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Row2
import dev.hearthos.truck.ui.Toggle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** What the card's buttons can do: a fix id ("sim", "obd", "private") to its button's words. */
fun internetFixLabel(fix: String, obdSsid: String): String = when (fix) {
    "sim" -> "Turn the cloud SIM on"
    "obd" -> "Find truck data"
    "private" -> if (obdSsid.isNotEmpty()) "Join $obdSsid again" else "Find truck data"
    else -> "Try again"
}

/** Why "Turn the cloud SIM on" can't work right now, or null when it can (the service refuses while on Wi-Fi). */
fun simButtonWhyNot(n: NetNow?, installed: Boolean): String? = when {
    !installed -> "This stereo has no cloud SIM"
    n == null -> "Looking at the connections…"
    n.simUp -> "The cloud SIM is already on"
    n.stereoWifi != null -> "The cloud SIM can't start while the stereo is on Wi-Fi (${n.stereoWifi})"
    else -> null
}

/** Does a fix: starts the SIM, opens Find truck data, or joins the OBD adapter's Wi-Fi privately again. */
fun runInternetFix(app: TruckApp, fix: String, go: (Page) -> Unit) {
    val s = app.settings.value.value
    when {
        fix == "sim" -> app.scope.launch(Dispatchers.IO) { Internet.startSimNow(app, "the Internet card's button") }
        fix == "private" && s.obdSsid.isNotEmpty() -> { Internet.note.value = null; app.obd.connectWifi(app, "", s.obdSsid, s.obdPass) }
        else -> go(Page.FindData)
    }
}

/** Settings › Internet: which way the internet goes now, the cloud SIM, the stereo's Wi-Fi and Hearth Truck's own. */
@Composable
fun InternetCard(app: TruckApp, s: TruckSettings, set: (TruckSettings.() -> TruckSettings) -> Unit, go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val n by Internet.now.collectAsState()
    val note by Internet.note.collectAsState()
    val installed = CloudSim.installed(ctx)
    Card(Modifier.fillMaxWidth()) {
        Label("Internet")
        val cur = n
        if (cur == null) Pair2("Internet now", "Looking…")
        else {
            val (words, fix) = InternetRules.explain(cur, s.keepSimWithWifi, installed)
            Pair2("Internet now", if (cur.working) "${cur.way.words} · working" else cur.way.words, if (cur.working) l.good else l.warn)
            Label(words, if (cur.working) l.soft else l.warn, 13.sp)
            Pair2("Cloud SIM", if (!installed) "Not on this stereo" else if (cur.simUp) "On" else "Off", if (cur.simUp) l.good else null)
            Pair2("The stereo's Wi-Fi", cur.stereoWifi?.let { it + if (cur.stereoWifiInternet) " · with internet" else " · no internet" } ?: "Not on Wi-Fi")
            Pair2("Hearth Truck's own Wi-Fi", cur.privateWifi?.let { "$it (the OBD adapter, for Hearth Truck only)" } ?: "None")
            if (fix != null && note?.bad != true) Row(Modifier.fillMaxWidth().padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val whyNot = if (fix == "sim") simButtonWhyNot(cur, installed) else null
                Pill(internetFixLabel(fix, s.obdSsid), ember = true, enabled = whyNot == null) { runInternetFix(app, fix, go) }
                whyNot?.let { Label(it, l.soft, 12.sp) }
            }
        }
        note?.let { nt ->
            Label(nt.words, if (nt.bad) l.warn else l.soft, 13.sp)
            if (nt.fix != null) Row(Modifier.fillMaxWidth().padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val whyNot = if (nt.fix == "sim") simButtonWhyNot(n, installed) else null
                Pill(internetFixLabel(nt.fix, s.obdSsid), ember = true, enabled = whyNot == null) { runInternetFix(app, nt.fix, go) }
                if (nt.fix == "private") Pill("Keep the internet, no OBD") { Internet.note.value = null }
                whyNot?.let { Label(it, l.soft, 12.sp) }
            }
        }
        // the OBD adapter's Wi-Fi on Hearth Truck's own link (root): the way that keeps the SIM on (proven Dec 11)
        val own by dev.hearthos.truck.data.OwnWifiLink.state.collectAsState()
        Row2(
            "OBD adapter and cloud SIM together",
            (if (s.obdOwnLink) own.words else "Off") + ". While it's on, Android's Wi-Fi is off and Hearth Truck joins " +
                (s.obdSsid.ifEmpty { "your OBD adapter's Wi-Fi" }) + " on its own link (needs Shizuku with root), so the cloud SIM keeps your music and maps going. Turning it off, or turning Android's Wi-Fi on, puts everything back.",
        ) { Toggle(s.obdOwnLink) { v -> set { copy(obdOwnLink = v) } } }
        val simData by dev.hearthos.truck.data.OwnWifiLink.simData.collectAsState()
        if (s.obdOwnLink && own is dev.hearthos.truck.data.OwnWifiLink.State.Up) Pair2(
            "Cloud SIM data", when (simData) { true -> "Working (1.1.1.1 answers)"; false -> "Not answering yet"; null -> "Checking…" },
            when (simData) { true -> l.good; false -> l.warn; null -> null },
        )
        val ownFailed = own as? dev.hearthos.truck.data.OwnWifiLink.State.Failed
        if (s.obdOwnLink && ownFailed != null) Row(Modifier.fillMaxWidth().padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (s.obdSsid.isEmpty()) Pill("Find truck data", ember = true) { go(Page.FindData) }
            else Pill("Try again", ember = true) { dev.hearthos.truck.data.OwnWifiLink.retry() }
            Pill("Turn it off") { set { copy(obdOwnLink = false) } }
        }
        Row2(
            "Keep the cloud SIM on with Wi-Fi",
            if (s.keepSimWithWifi) "On: Hearth Truck joins your OBD adapter's Wi-Fi for itself and watches the cloud SIM. On this stereo the SIM still stops while Wi-Fi is on (being worked on), so if your internet is gone for a minute Hearth Truck lets go of that Wi-Fi and starts the SIM again."
            else "Off: the OBD adapter's Wi-Fi is used as it is, and the cloud SIM may stop while Hearth Truck is on it",
        ) { Toggle(s.keepSimWithWifi) { v -> set { copy(keepSimWithWifi = v) } } }
        Row2(
            "Switch back to the cloud SIM when Wi-Fi drops",
            if (s.simBackOnWifiDrop) "On: when a Wi-Fi with internet (home, a hotspot) drops, the cloud SIM starts again at once so music keeps going"
            else "Off: the cloud SIM starts again only when you turn it on",
        ) { Toggle(s.simBackOnWifiDrop) { v -> set { copy(simBackOnWifiDrop = v) } } }
        if (n?.way != Way.CloudSim) {
            val whyNot = simButtonWhyNot(n, installed)
            Row2("Turn the cloud SIM on now", whyNot ?: "Starts it through its own service (GlocalMe's Start button would turn the stereo's Wi-Fi off)") {
                Pill("Turn on", enabled = whyNot == null) { runInternetFix(app, "sim", go) }
            }
        }
    }
}
