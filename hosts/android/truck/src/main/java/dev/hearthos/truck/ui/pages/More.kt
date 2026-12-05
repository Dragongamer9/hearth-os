package dev.hearthos.truck.ui.pages

import android.content.Intent
import android.content.pm.ResolveInfo
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import androidx.compose.material3.Text
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.BigValue
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.delay
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** The head unit as a home screen: clock, the main readings, and every app on the screen. */
@Composable
fun HomePage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val context = LocalContext.current
    var now by remember { mutableStateOf(Date()) }
    LaunchedEffect(Unit) { while (true) { now = Date(); delay(15_000) } }
    val apps: List<ResolveInfo> = remember {
        runCatching {
            context.packageManager.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
                .filter { it.activityInfo.packageName != context.packageName }
                .sortedBy { it.loadLabel(context.packageManager).toString().lowercase() }
        }.getOrDefault(emptyList())
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth()) {
            Words(SimpleDateFormat("h:mm", Locale.US).format(now), 64.sp, weight = FontWeight.Light)
            Label(SimpleDateFormat("EEEE, MMMM d", Locale.US).format(now), l.soft, 15.sp)
        }
        Card(Modifier.fillMaxWidth().clickable { go(Page.Gauges) }) {
            Cols(8) {
                Column(Modifier.weight(1f)) { Label("Fuel"); BigValue(n0(r.fuelPct), "%", 22.sp) }
                Column(Modifier.weight(1f)) { Label("Coolant"); BigValue(n0(r.coolantF), "°F", 22.sp) }
                Column(Modifier.weight(1f)) { Label("Battery"); BigValue(n1(r.batteryV), "V", 22.sp) }
                Column(Modifier.weight(1f)) { Label("Outside"); BigValue(n0(r.outsideF), "°F", 22.sp) }
            }
            Label(if (r.hasAnything) "Tap for the gauges" else "No truck data yet: tap to set it up", l.muted)
        }
        Cols {
            listOf(Page.Gauges, Page.Truck, Page.Codes, Page.Trip).forEach { p -> Pill(p.tabName, modifier = Modifier.weight(1f)) { go(p) } }
        }
        Card(Modifier.fillMaxWidth()) {
            Label("Apps")
            if (apps.isEmpty()) Label("No other apps found on this screen.", l.soft)
            apps.chunked(5).forEach { row ->
                Cols(8) {
                    row.forEach { a ->
                        Column(Modifier.weight(1f).clickable {
                            runCatching { context.startActivity(context.packageManager.getLaunchIntentForPackage(a.activityInfo.packageName)!!.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                        }.padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            val icon = remember(a) { runCatching { a.loadIcon(context.packageManager).toBitmap(96, 96).asImageBitmap() }.getOrNull() }
                            if (icon != null) Image(icon, null, Modifier.size(52.dp)) else Box(Modifier.size(52.dp))
                            Text(a.loadLabel(context.packageManager).toString(), color = l.soft, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                    repeat(5 - row.size) { Box(Modifier.weight(1f)) }
                }
            }
        }
        Pill("Settings") { go(Page.Settings) }
    }
}

/** A page for something that isn't working yet: says so plainly, and why, with the controls greyed. */
@Composable
private fun NotYet(what: String, why: String, needs: List<Pair<String, String>>, controls: List<String>, go: (Page) -> Unit) {
    val l = LocalLook.current
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth(), border = l.warn) {
            Words(what, 18.sp, weight = FontWeight.Medium)
            Label(why, l.soft, 14.sp)
        }
        Card(Modifier.fillMaxWidth()) {
            Label("What it needs")
            needs.forEach { (a, b) -> Pair2(a, b, if (b.startsWith("Ready")) l.good else l.warn) }
        }
        Cols { controls.forEach { c -> Pill(c, enabled = false, modifier = Modifier.weight(1f)) {} } }
        Label("These stay greyed until it works.", l.muted)
        Pill("Back to Settings") { go(Page.Settings) }
    }
}

@Composable
fun LaptopPage(app: TruckApp, go: (Page) -> Unit) = NotYet(
    "Not built yet",
    "Showing your laptop's screen here needs Hearth Remote Play on the laptop sending to this screen over the truck's Wi-Fi. That part of Hearth Truck comes in a later update.",
    listOf("Laptop on the same Wi-Fi as this screen" to "Not checked yet", "Hearth Remote Play on the laptop" to "Not built for this yet", "This screen receiving the stream" to "Not built yet"),
    listOf("Connect", "Full screen", "Sound here"),
    go,
)

@Composable
fun XboxPage(app: TruckApp, go: (Page) -> Unit) = NotYet(
    "Not built yet",
    "The Xbox plays through the Elgato into the laptop, and the laptop sends it here. It works once the Laptop page works.",
    listOf("Elgato on the laptop" to "Not checked yet", "Laptop streaming to this screen" to "Not built yet", "Controller" to "Pairs to the Xbox as usual"),
    listOf("Connect", "Full screen", "Sound here"),
    go,
)

@Composable
fun RemoteStartPage(app: TruckApp, go: (Page) -> Unit) = NotYet(
    "Needs a remote start module",
    "Starting the truck from your phone needs a remote start module wired into the truck (for example a Fortin or iDatalink unit with its phone add-on). Nothing in the truck can do it yet, so nothing here can start it.",
    listOf("Remote start module in the truck" to "Not found", "Its phone add-on" to "Not found", "Hearth Truck talking to it" to "Comes once a module is in"),
    listOf("Start", "Lock", "Unlock"),
    go,
)
