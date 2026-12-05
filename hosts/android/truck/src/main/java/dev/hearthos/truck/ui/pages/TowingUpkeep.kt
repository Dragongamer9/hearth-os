package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.Trailer
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.Upkeep
import dev.hearthos.truck.data.due
import dev.hearthos.truck.ui.Bar
import dev.hearthos.truck.ui.BigValue
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Row2
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun TowingPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    val trailers by app.logbook.trailers.collectAsState()
    val active by app.logbook.activeTrailer.collectAsState()
    var adding by remember { mutableStateOf(false) }
    var said by remember { mutableStateOf<String?>(null) }
    val t = trailers.firstOrNull { it.name == active }
    val limit = t?.warnTransF ?: s.warnTransF
    fun saved(res: Result<Unit>) { said = res.exceptionOrNull()?.let { "Not saved: ${it.message}. Your trailers are kept as they were." } }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth(), border = if ((r.transF ?: 0.0) >= limit) l.danger else null) {
            Label(if (t != null) "Towing ${t.name}" else "No trailer chosen")
            Cols(8) {
                Column(Modifier.weight(1f)) { Label("Transmission"); BigValue(n0(r.transF), "°F", 22.sp, if ((r.transF ?: 0.0) >= limit) l.danger else null) }
                Column(Modifier.weight(1f)) { Label("Coolant"); BigValue(n0(r.coolantF), "°F", 22.sp) }
                Column(Modifier.weight(1f)) { Label("Gear"); BigValue(r.gear, "", 22.sp) }
            }
            Bar(r.transF?.let { ((it - 100) / (limit + 20 - 100)).toFloat().coerceIn(0f, 1f) }, if ((r.transF ?: 0.0) >= limit - 10) l.warn else null)
            Label("Warns at ${limit.toInt()} °F", l.soft)
            Pair2("Tow/Haul", r.towHaul?.let { if (it) "On" else "Off: press the Tow/Haul button by the shifter" } ?: "Not read yet", if (r.towHaul == false && t != null) l.warn else null)
            Pair2("Trailer plug", r.trailerPlugged?.let { if (it) "Plugged in" else "Not plugged in" } ?: "Not read yet")
        }
        Card(Modifier.fillMaxWidth()) {
            Cols { Label("Trailers", modifier = Modifier.weight(1f)); Pill(if (adding) "Cancel" else "Add a trailer") { adding = !adding } }
            if (adding) {
                var name by remember { mutableStateOf("") }
                var lb by remember { mutableStateOf("") }
                var ft by remember { mutableStateOf("") }
                OutlinedTextField(name, { name = it }, label = { Text("Name, like Camper or Flatbed") }, modifier = Modifier.fillMaxWidth())
                Cols(8) {
                    OutlinedTextField(lb, { lb = it }, label = { Text("Pounds loaded") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = Modifier.weight(1f))
                    OutlinedTextField(ft, { ft = it }, label = { Text("Length, ft") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = Modifier.weight(1f))
                }
                val ok = name.isNotBlank() && lb.toIntOrNull() != null && ft.toIntOrNull() != null && trailers.none { it.name == name.trim() }
                Pill("Save trailer", ember = true, enabled = ok) { saved(app.logbook.setTrailers(trailers + Trailer(name.trim(), lb.toInt(), ft.toInt()), active)); adding = false }
                if (trailers.any { it.name == name.trim() }) Label("There's already a trailer called that.", l.warn)
            }
            if (trailers.isEmpty() && !adding) Label("None yet: add the trailers you pull so towing trips and warnings use them.", l.soft)
            trailers.forEach { tr ->
                Row2(tr.name, "${"%,d".format(tr.pounds)} lb · ${tr.feet} ft") {
                    Pill(if (tr.name == active) "Hooked up" else "Hook up", ember = tr.name == active) { saved(app.logbook.setTrailers(trailers, if (tr.name == active) "" else tr.name)) }
                }
            }
        }
        said?.let { Label(it, l.danger, 13.sp) }
    }
}

@Composable
fun UpkeepPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val list by app.logbook.upkeep.collectAsState()
    var said by remember { mutableStateOf<String?>(null) }
    var adding by remember { mutableStateOf(false) }
    val odo = r.odometerMi
    val fmt = SimpleDateFormat("MMM d, yyyy", Locale.US)
    fun saved(res: Result<Unit>) { said = res.exceptionOrNull()?.let { "Not saved: ${it.message}. The list is kept as it was." } }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth()) {
            Cols(8) {
                Column(Modifier.weight(1f)) { Label("Odometer"); BigValue(odo?.let { "%,d".format(it.toLong()) }, "mi", 22.sp) }
                Column(Modifier.weight(1f)) { Label("Oil life"); BigValue(n0(r.oilLifePct), "%", 22.sp, if ((r.oilLifePct ?: 100.0) <= 15) l.warn else null) }
            }
            if (odo == null) Label("Marking jobs done needs the odometer, which comes from truck data.", l.warn)
        }
        list.sortedBy { it.due(odo)?.second ?: Double.MAX_VALUE }.forEach { u ->
            val d = u.due(odo)
            Card(Modifier.fillMaxWidth(), border = if (d != null && d.second <= 0) l.warn else null) {
                Row2(u.name, "Every ${"%,d".format(u.everyMi.toLong())} mi" + (u.lastAt?.let { " · last done ${fmt.format(Date(it))}" } ?: "")) {
                    Pill("Done today", enabled = odo != null) { saved(app.logbook.done(u.name, odo!!)) }
                }
                if (d == null) Label(if (u.lastMi == null) "Not done here yet: tap Done today after the next one." else "Waiting for the odometer.", l.muted)
                else {
                    Bar(d.first.toFloat().coerceIn(0f, 1f), if (d.second <= 0) l.warn else null)
                    Label(if (d.second <= 0) "Due now: ${"%,d".format((-d.second).toLong())} mi over" else "Due in ${"%,d".format(d.second.toLong())} mi", if (d.second <= 0) l.warn else l.soft)
                }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Cols { Label("Add a reminder", modifier = Modifier.weight(1f)); Pill(if (adding) "Cancel" else "Add") { adding = !adding } }
            if (adding) {
                var name by remember { mutableStateOf("") }
                var every by remember { mutableStateOf("") }
                OutlinedTextField(name, { name = it }, label = { Text("What, like Spark plugs") }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(every, { every = it }, label = { Text("Every how many miles") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = Modifier.fillMaxWidth())
                val ok = name.isNotBlank() && every.toDoubleOrNull()?.let { it > 0 } == true && list.none { it.name == name.trim() }
                Pill("Save", ember = true, enabled = ok) { saved(app.logbook.setUpkeep(list + Upkeep(name.trim(), every.toDouble(), null))); adding = false }
            }
        }
        said?.let { Label(it, l.danger, 13.sp) }
    }
}
