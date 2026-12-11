package dev.hearthos.truck.ui.pages

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.CanBox
import dev.hearthos.truck.data.CanBus
import dev.hearthos.truck.data.LinkState
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckLog
import dev.hearthos.truck.data.TruckSignals
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Chip
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Mono
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.launch

/**
 * Truck data (the owner, Dec 11: "the Truck app needs to read Everything thru the can bus", "i want to be able not to
 * use the obd 2 port", "I want everything to work and read through the stereo one"): every reading live with where
 * it came from. The stereo's CAN box is the source (what it sends, and what it answers when asked); the OBD-II adapter
 * is an optional extra. (The USB CAN reader, data/Slcan.kt, stays in the code but isn't offered here.)
 */
@Composable
fun TruckDataPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val context = LocalContext.current
    val r by TruckData.readings.collectAsState()
    val st by CanBus.status.collectAsState()
    val frames by CanBus.frames.collectAsState()
    val values by CanBus.values.collectAsState()
    val pids by CanBus.pids.collectAsState()
    val link by app.obd.state.collectAsState()
    var said by remember { mutableStateOf<String?>(null) }
    var showAllSignals by remember { mutableStateOf(false) }
    val box by CanBox.kinds.collectAsState()
    val boxHeard by CanBox.heard.collectAsState()
    val boxVersion by CanBox.version.collectAsState()
    val ask by dev.hearthos.truck.data.BoxAsk.status.collectAsState()
    val tireState by CanBus.tires.collectAsState()
    val tireScan by CanBus.tireScan.collectAsState()
    var looking by remember { mutableStateOf(false) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth()) {
            Label("1 · The stereo's CAN box (no OBD port needed)")
            Words(
                if (boxHeard) "Hearing the box's own messages${if (boxVersion.isNotEmpty()) " · $boxVersion" else ""}"
                else "Reading what the stereo passes on (speed, rpm, doors, temperatures, oil pressure, climate)",
                15.sp, weight = FontWeight.Medium,
            )
            Label(
                if (boxHeard) "Every kind of message the box sends is listed below, decoded where it's known."
                else "The box's own message stream hasn't come in yet: it comes when the truck is on, if the stereo shares it with other apps.",
                l.soft, 12.sp,
            )
            Pair2("Asking the box", "${ask.state}${if (ask.asked > 0) " · ${ask.asked} asked" else ""}")
            if (ask.answered.isNotEmpty()) Pair2("It answers", ask.answered.sorted().joinToString(" ") { "%02X".format(it) })
            if (ask.silent.isNotEmpty()) Pair2("No answer to", ask.silent.sorted().joinToString(" ") { "%02X".format(it) }, l.muted)
            box.values.sortedBy { it.kind }.forEach { k ->
                Mono("%02X %-26s %s".format(k.kind, k.words.take(26), k.hex), 12.sp)
            }
            Label("The box sends what its maker decoded for GM: speed, rpm, turn signals, doors, hood and tailgate, steering angle, outside temperature, oil pressure, oil, transmission and coolant temperatures, climate, parking sensors and buttons. Hearth Truck also asks it (its data request only, one every 3 s) for the GM kinds it might have: fuel use, tire pressures, seatbelts; what it answers shows above.", l.muted, 12.sp)
            Cols {
                Pill("Copy the box's messages", enabled = box.isNotEmpty(), modifier = Modifier.weight(1f)) {
                    (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Hearth Truck CAN box", CanBox.report()))
                    said = "Copied: paste it to Claude."
                }
                Pill("Put them in the log", enabled = box.isNotEmpty(), modifier = Modifier.weight(1f)) { TruckLog.log(CanBox.report()); said = "In the log: Send logs sends it with the rest." }
            }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("2 · Optional: the OBD-II adapter (the CAN bus at the OBD port, and readings asked by number)")
            Words(
                when {
                    link !is LinkState.Reading -> "Not in use (${link.words}). Nothing here is needed: the CAN box above works without it."
                    else -> st.state
                }, 15.sp, weight = FontWeight.Medium,
            )
            Pair2("Adapter", st.adapter.ifEmpty { "not known yet" })
            Pair2("Protocol", st.protocol.ifEmpty { "not known yet" })
            Pair2("Listening to", st.sampling.ifEmpty { "nothing yet" })
            Pair2("Heard", "${frames.size} ids · ${st.frames} frames in ${st.windows} windows")
            Pair2("Buffer full", if (st.bufferFulls == 0) "never" else "${st.bufferFulls}× (the bus is faster than the adapter; it listens to a few ids at a time in turn)", if (st.bufferFulls > 0) l.warn else null)
            if (st.canErrors > 0) Pair2("Bus errors", "${st.canErrors}", l.warn)
            Label("Hearth Truck only listens and reads: it never clears codes by itself, writes, unlocks or works anything on the truck.", l.soft, 12.sp)
            Label("Not reachable with a Wi-Fi ELM327: GM's single-wire body bus (OBD pin 1: tire pressures, locks, some lights). That needs an adapter with single-wire CAN, like the OBDLink MX+.", l.muted, 12.sp)
            if (link !is LinkState.Reading) Pill("Set up an OBD-II adapter (optional)") { go(Page.FindData) }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Readings the app uses")
            var group = ""
            TruckSignals.rows(r).forEach { row ->
                if (row.group != group) { group = row.group; Words(group, 14.sp, l.accent, FontWeight.Medium) }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Words(row.words, 14.sp, modifier = Modifier.weight(1f))
                    Words(row.value, 14.sp, if (row.source == "—") l.muted else null, FontWeight.Medium)
                    androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp))
                    Chip(row.source, when (row.source) { "OBD sniff" -> l.accent; "CAN box", "CAN box (asked)" -> l.good; "OBD PID", "OBD (GM)" -> l.warn; else -> l.muted })
                }
            }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Tire pressures over the OBD-II adapter (OBD (GM): the body module; not tested on the truck yet)")
            Words(tireState, 14.sp)
            r.tires.takeIf { it.isNotEmpty() && r.from["tires"] == dev.hearthos.truck.data.Source.ObdGm }?.forEach { (w, t) -> Pair2(w.words, "%.0f psi".format(t.psi)) }
            Pill(if (looking) "Looking…" else "Look for tire pressures (reads only)", enabled = link is LinkState.Reading && !looking) {
                looking = true
                scope.launch { said = app.obd.lookForTires(); looking = false }
            }
            if (link !is LinkState.Reading) Label("Needs the OBD-II adapter linked.", l.muted)
            tireScan.forEach { (did, hex) -> Mono("%04X  %s".format(did, hex), 12.sp) }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Asked by number (OBD PID: standard and GM's own)")
            if (pids.isEmpty()) Label("Nothing yet: these come in while the adapter is linked.", l.muted)
            pids.values.sortedBy { it.key }.forEach { v -> Pair2("${v.words} (${v.key})", "${v.text} ${v.unit}".trim()) }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Heard on the bus, decoded (opendbc's GM file)")
            if (values.isEmpty()) Label("Nothing decoded yet.", l.muted)
            val list = values.values.sortedBy { it.key }
            (if (showAllSignals) list else list.take(40)).forEach { v -> Pair2(v.key, "${v.text} ${v.unit}".trim()) }
            if (list.size > 40) Pill(if (showAllSignals) "Show fewer" else "Show all ${list.size}") { showAllSignals = !showAllSignals }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Raw CAN frames (OBD sniff), for Find truck data")
            if (frames.isEmpty()) Label("No frames yet.", l.muted)
            frames.values.sortedBy { it.id }.forEach { f ->
                Mono("${f.idText} ${"%5.1f".format(f.perSecond)}/s ${f.hex}  ${f.name.ifEmpty { "?" }}", 12.sp)
            }
            Cols {
                Pill("Copy the frames", enabled = frames.isNotEmpty(), modifier = Modifier.weight(1f)) {
                    (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Hearth Truck CAN bus", CanBus.report()))
                    said = "Copied: paste it to Claude to decode the ids opendbc doesn't name."
                }
                Pill("Put them in the log", enabled = frames.isNotEmpty(), modifier = Modifier.weight(1f)) {
                    TruckLog.log(CanBus.report())
                    said = "In the log: Send logs sends it with the rest."
                }
            }
            said?.let { Label(it, l.good) }
        }
    }
}
