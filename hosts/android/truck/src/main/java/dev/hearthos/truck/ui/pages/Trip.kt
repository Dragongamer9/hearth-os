package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import dev.hearthos.truck.ui.Words
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.FillUp
import dev.hearthos.truck.data.otherPrice
import dev.hearthos.truck.data.Trip
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.BigValue
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Gap
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import dev.hearthos.truck.data.rangeMiles
import java.util.Locale
import kotlin.math.roundToInt

/** Trips added up: miles, gallons, mpg, time. */
fun sum(trips: List<Trip>): Trip = Trip(trips.minOfOrNull { it.start } ?: 0, trips.maxOfOrNull { it.end } ?: 0, trips.sumOf { it.miles }, trips.sumOf { it.gallons })

@Composable
fun TripPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val trips by app.logbook.trips.collectAsState()
    val fills by app.logbook.fillUps.collectAsState()
    var pricing by remember { mutableStateOf<Long?>(null) }
    var price by remember { mutableStateOf("") }
    var priceEach by remember { mutableStateOf("") }
    val r by TruckData.readings.collectAsState()
    var adding by remember { mutableStateOf(false) }
    val now = app.meter.current()
    val lastFill = fills.maxOfOrNull { it.at } ?: 0L
    dev.hearthos.truck.ui.FitPage(10) {
        val monthStart = Calendar.getInstance().apply { set(Calendar.DAY_OF_MONTH, 1); set(Calendar.HOUR_OF_DAY, 0) }.timeInMillis
        val month = sum(trips.filter { it.start >= monthStart })
        val spent = fills.filter { it.at >= monthStart }.sumOf { it.dollars }
        val tankGal = app.settings.value.value.tankGal
        val tankMpg = sum(trips.filter { it.start >= lastFill } + now).mpg ?: sum(trips).mpg
        // this trip, this month and range in one row (board 4)
        Cols(8) {
            Card(Modifier.weight(1f)) {
                Label("This trip")
                BigValue(n1(now.miles), "mi", 26.sp)
                // the minutes go on the line under it so a narrow card never wraps the number's unit
                Label(listOfNotNull("${now.minutes} min", n1(now.mpg)?.let { "$it mpg" }, n1(now.gallons)?.let { "$it gal" }).joinToString(" · "), l.soft, 13.sp)
            }
            Card(Modifier.weight(1f)) {
                Label("This month")
                BigValue("%,d".format(month.miles.roundToInt()), "mi", 26.sp)
                Label(listOfNotNull(n1(month.mpg)?.let { "$it mpg" }, if (spent > 0) "$%,.0f fuel".format(spent) else null).joinToString(" · ").ifEmpty { "${trips.count { it.start >= monthStart }} trips" }, l.soft, 13.sp)
            }
            Card(Modifier.weight(1f)) {
                Label("Range")
                val range = rangeMiles(r.fuelPct, tankGal, tankMpg)
                BigValue(range?.let { "%,d".format(it) }, "mi", 26.sp)
                Label(r.fuelPct?.let { "${it.roundToInt()} % · ${(it / 100 * tankGal).roundToInt()} gal left" } ?: "Needs the OBD-II adapter", l.soft, 13.sp)
            }
        }
        val last = trips.takeLast(8)
        Card(Modifier.fillMaxWidth()) {
            Label("MPG, last ${last.size} trips · towing in dark orange")
            if (last.isEmpty()) Label("No trips yet: they're kept as you drive.", l.soft) else {
                val top = (last.mapNotNull { it.mpg }.maxOrNull() ?: 20.0).coerceAtLeast(1.0)
                Canvas(Modifier.fillMaxWidth().height(130.dp)) {
                    val w = size.width / last.size
                    last.forEachIndexed { i, t ->
                        val h = ((t.mpg ?: 0.0) / top).toFloat() * (size.height - 6)
                        drawRoundRect(if (i == last.lastIndex) l.ember else if (t.trailer.isNotEmpty()) l.ember.copy(alpha = 0.45f) else l.panel3, Offset(i * w + 4, size.height - h), Size(w - 8, h), CornerRadius(5f, 5f))
                    }
                }
                Pair2("Empty", n1(trips.filter { it.trailer.isEmpty() }.let { sum(it).mpg })?.let { "$it mpg" } ?: "—")
                Pair2("Towing", n1(trips.filter { it.trailer.isNotEmpty() }.let { sum(it).mpg })?.let { "$it mpg" } ?: "—")
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Row { Label("Fill-ups", modifier = Modifier.weight(1f)); Pill("Add a fill-up") { adding = !adding } }
            if (adding) {
                var gal by remember { mutableStateOf("") }
                var dollars by remember { mutableStateOf("") }
                var each by remember { mutableStateOf("") }
                Cols(8) {
                    OutlinedTextField(gal, { gal = it; if (each.isNotBlank()) dollars = otherPrice(each, it.toDoubleOrNull(), false) }, label = { Text("Gallons") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
                    // type either price: the other fills in from the gallons
                    OutlinedTextField(dollars, { dollars = it; each = otherPrice(it, gal.toDoubleOrNull(), true) }, label = { Text("Total $") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
                    OutlinedTextField(each, { each = it; dollars = otherPrice(it, gal.toDoubleOrNull(), false) }, label = { Text("Per gallon $") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
                }
                val ok = gal.toDoubleOrNull() != null && dollars.toDoubleOrNull() != null
                Pill("Save it", ember = true, enabled = ok) { app.logbook.addFillUp(FillUp(System.currentTimeMillis(), gal.toDouble(), dollars.toDouble(), r.odometerMi)); adding = false }
            }
            val fmt = SimpleDateFormat("MMM d", Locale.US)
            if (fills.isEmpty() && !adding) Label("None yet. With the OBD-II adapter connected, a fill-up saves by itself when the fuel jumps while parked; or add one here.", l.soft)
            fills.takeLast(3).reversed().forEach { f ->  // the last three (board 4: fits without scrolling)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Words("${fmt.format(Date(f.at))} · ${n1(f.gallons)} gal" + (f.odometerMi?.let { " · %,d mi".format(it.toInt()) } ?: ""), 14.sp)
                        if (f.auto) Label("Saved by itself (the fuel went up while parked)", l.soft, 12.sp)
                    }
                    if (f.dollars > 0) Words("$%.2f".format(f.dollars), 14.sp)
                    else Pill(if (pricing == f.at) "Close" else "Add price") { pricing = if (pricing == f.at) null else f.at; price = ""; priceEach = "" }
                }
                if (pricing == f.at) Cols(8) {
                    OutlinedTextField(price, { price = it; priceEach = otherPrice(it, f.gallons, true) }, label = { Text("Total $") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
                    OutlinedTextField(priceEach, { priceEach = it; price = otherPrice(it, f.gallons, false) }, label = { Text("Per gallon $") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
                    Pill("Save", ember = true, enabled = price.toDoubleOrNull() != null) { app.logbook.setFillUpPrice(f.at, price.toDouble()); pricing = null }
                }
            }
        }
        Cols {
            Pill("Trips on the map", modifier = Modifier.weight(1f)) { go(Page.Map) }
            Pill("Recordings", modifier = Modifier.weight(1f)) { go(Page.Recordings) }
        }
    }
}
