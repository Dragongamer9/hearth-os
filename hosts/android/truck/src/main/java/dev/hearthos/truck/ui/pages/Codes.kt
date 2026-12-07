package dev.hearthos.truck.ui.pages

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.Dot
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.LinkState
import dev.hearthos.truck.data.Obd
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Chip
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun CodesPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val codes by app.codes.collectAsState()
    val readAt by app.codesReadAt.collectAsState()
    val link by app.obd.state.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var asking by remember { mutableStateOf(false) }
    var said by remember { mutableStateOf<String?>(null) }
    var extras by remember { mutableStateOf<Triple<Obd.Readiness?, dev.hearthos.truck.data.ObdLink.Freeze?, String?>?>(null) }
    val connected = link is LinkState.Reading
    val read: () -> Unit = {
        scope.launch {
            val got = app.obd.readCodes()
            if (got == null) said = "Couldn't read them: the OBD-II adapter isn't connected." else { app.codes.value = got; app.codesReadAt.value = System.currentTimeMillis(); said = null }
            if (got != null) extras = app.obd.readExtras()
        }
    }
    dev.hearthos.truck.ui.FitPage(10) {
        // the code radar and readiness side by side (docs/mockups/hearth-truck-fit, board 3)
        if (l.fx != null) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            dev.hearthos.truck.ui.CodeRadar(codes?.size, Modifier.weight(1f))
            val rd = extras?.first
            Card(Modifier.weight(1f)) {
                Words("Emissions readiness", 15.sp, weight = FontWeight.Medium)
                if (rd == null) Label(if (connected) "Read the codes to see it" else "Needs the OBD-II adapter", l.soft, 13.sp)
                else {
                    Label(if (rd.notDone.isEmpty()) "Would pass" else "${rd.notDone.size} not done yet", if (rd.notDone.isEmpty()) l.good else l.warn, 13.sp)
                    (rd.done.map { it to true } + rd.notDone.map { it to false }).forEach { (n, ok) -> Words((if (ok) "✓ " else "○ ") + n, 13.sp, color = if (ok) l.good else l.warn) }
                    Label("Check engine light " + if (rd.lightOn) "on" else "off", if (rd.lightOn) l.warn else l.good, 13.sp)
                }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Dot(when { codes == null -> l.muted; codes!!.isEmpty() -> l.good; else -> l.warn })
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Words(when { codes == null -> "Not read yet"; codes!!.isEmpty() -> "No trouble codes"; else -> "${codes!!.size} trouble code${if (codes!!.size == 1) "" else "s"}" }, 15.sp, weight = FontWeight.Medium)
                    Label(if (readAt == 0L) (if (connected) "Read them now" else "Codes need the OBD-II adapter (Settings › Find truck data)") else "Read ${((System.currentTimeMillis() - readAt) / 60000)} min ago")
                }
                // with codes found, Read again sits in the one row with Copy for the shop and Clear codes (board 3)
                if (codes.isNullOrEmpty()) Pill(if (codes == null) "Read codes" else "Read again", enabled = connected, onClick = read)
            }
            if (!connected) Label("Can't read codes yet: pair the OBD-II adapter in Find truck data.", l.warn)
            said?.let { Label(it, l.danger) }
        }
        codes.orEmpty().forEach { code ->
            val m = Obd.meaning(code)
            Card(Modifier.fillMaxWidth()) {
                Row {
                    Chip(code, l.warn)
                    Spacer(Modifier.width(12.dp))
                    Column { Words(m.what, 15.sp, weight = FontWeight.Medium); Label(m.about, l.soft, 13.sp) }
                }
                Pair2("How serious", m.serious, if (m.serious.contains("Serious")) l.danger else l.warn)
                Pair2("Safe to drive", m.safe)
                Pair2("Usual fix", m.fix)
                extras?.second?.takeIf { it.code == code }?.let { fz ->
                    Label("When it set: " + listOfNotNull(fz.values["speed"]?.let { "${it.toInt()} mph" }, fz.values["rpm"]?.let { "%,d rpm".format(it.toInt()) }, fz.values["coolant"]?.let { "coolant ${it.toInt()} °F" }).joinToString(" · "), l.soft, 13.sp)
                }
            }
        }
        extras?.first?.takeIf { l.fx == null }?.let { rd ->
            Card(Modifier.fillMaxWidth()) {
                Words("Emissions readiness", 15.sp, weight = FontWeight.Medium)
                Label(if (rd.notDone.isEmpty()) "All tests done: it would pass an emissions check" else "${rd.notDone.size} test${if (rd.notDone.size == 1) "" else "s"} not done yet: drive normally for a few days (after clearing codes or a battery change)", if (rd.notDone.isEmpty()) l.good else l.warn)
                Pair2("Check engine light", if (rd.lightOn) "On" else "Off", if (rd.lightOn) l.warn else l.good)
                // every test as a two-column checklist: ✓ done, ○ not done yet
                (rd.done.map { it to true } + rd.notDone.map { it to false }).chunked(2).forEach { pair ->
                    Row(Modifier.fillMaxWidth()) {
                        pair.forEach { (n, ok) -> Words((if (ok) "✓ " else "○ ") + n, 14.sp, color = if (ok) l.good else l.warn, modifier = Modifier.weight(1f)) }
                        if (pair.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
            }
        }
        extras?.second?.let { fz ->
            Card(Modifier.fillMaxWidth()) {
                Words("When the light came on", 15.sp, weight = FontWeight.Medium)
                Label("What the truck saved at that moment" + (fz.code?.let { " (for $it)" } ?: ""), l.soft, 13.sp)
                fz.values["speed"]?.let { Pair2("Speed", "${it.toInt()} mph") }
                fz.values["rpm"]?.let { Pair2("Engine", "${it.toInt()} rpm") }
                fz.values["coolant"]?.let { Pair2("Coolant", "${it.toInt()} °F") }
                fz.values["load"]?.let { Pair2("Engine load", "${it.toInt()} %") }
                fz.values["throttle"]?.let { Pair2("Throttle", "${it.toInt()} %") }
            }
        }
        val rr by dev.hearthos.truck.data.TruckData.readings.collectAsState()
        if (extras?.third != null || rr.milesSinceCleared != null || rr.milesWithLight != null) Card(Modifier.fillMaxWidth()) {
            extras?.third?.let { Pair2("VIN", it) }
            rr.milesSinceCleared?.let { Pair2("Miles since codes were cleared", "${it.toInt()}") }
            rr.milesWithLight?.let { Pair2("Miles driven with the light on", "${it.toInt()}") }
        }
        if (!codes.isNullOrEmpty()) {
            Cols {
                Pill("Read again", enabled = connected, modifier = Modifier.weight(1f), onClick = read)
                Pill("Copy for the shop", modifier = Modifier.weight(1f)) {
                    val text = codes!!.joinToString("\n") { c -> val m = Obd.meaning(c); "$c: ${m.what} (${m.fix})" }
                    (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Trouble codes", "2020 Silverado 2500 HD 6.6 gas\n$text"))
                    said = "Copied: paste it in a text or email to the shop."
                }
                Pill(if (asking) "Clear them: tap again" else "Clear codes…", enabled = connected, modifier = Modifier.weight(1f)) {
                    // Asks first: clearing turns the light off, but the fault comes back if it isn't fixed.
                    if (!asking) asking = true else {
                        asking = false
                        scope.launch {
                            val ok = withContext(Dispatchers.IO) { app.obd.clearCodes() }
                            if (ok) { app.codes.value = emptyList(); said = "Cleared. If the fault isn't fixed, the light comes back." } else said = "Couldn't clear them; the adapter didn't confirm."
                        }
                    }
                }
            }
            if (asking) Label("Only clear them after the fault is fixed: the codes are what the shop needs.", l.warn)
        }
    }
}
