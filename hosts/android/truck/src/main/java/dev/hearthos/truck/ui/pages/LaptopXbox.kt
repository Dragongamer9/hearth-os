package dev.hearthos.truck.ui.pages

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.Dot
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.stream.LaptopState
import dev.hearthos.truck.stream.StreamActivity
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.launch

/** The laptop card both pages share: adding it, pairing it, and whether it's ready, checked live. */
@Composable
private fun LaptopCard(app: TruckApp) {
    val l = LocalLook.current
    val info by app.laptop.info.collectAsState()
    val state by app.laptop.state.collectAsState()
    val scope = rememberCoroutineScope()
    var address by remember { mutableStateOf(info.address) }
    LaunchedEffect(Unit) { if (info.address.isNotBlank()) app.laptop.check() }
    val busy = state is LaptopState.Checking || state is LaptopState.Pairing
    Card(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Dot(when (state) { is LaptopState.Ready -> l.good; is LaptopState.Offline -> l.danger; LaptopState.NotSet -> l.muted; else -> l.warn })
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Words(state.words, 16.sp, weight = FontWeight.Medium)
                Label(info.address.ifBlank { "Your laptop's address on the truck's Wi-Fi" }, l.soft, 13.sp)
            }
        }
        when (val st = state) {
            is LaptopState.Pairing -> Card(Modifier.fillMaxWidth(), border = l.ember) {
                Words(st.pin, 44.sp, l.ember, FontWeight.SemiBold)
                Label("On the laptop: Settings › Remote play › Type Moonlight's PIN. Type these 4 numbers and a name like \"Truck screen\".", l.soft, 14.sp)
            }
            is LaptopState.Offline -> Label(st.why, l.warn, 13.sp)
            else -> {}
        }
        OutlinedTextField(address, { address = it.trim() }, label = { Text("Laptop address (like 192.168.1.20)") }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri), modifier = Modifier.fillMaxWidth(), enabled = !busy)
        Cols {
            Pill("Check", enabled = address.isNotBlank() && !busy, modifier = Modifier.weight(1f)) { scope.launch { app.laptop.check(address) } }
            Pill(if (info.paired && address == info.address) "Pair again" else "Pair", ember = state is LaptopState.NotPaired, enabled = address.isNotBlank() && !busy, modifier = Modifier.weight(1f)) {
                scope.launch { app.laptop.pair(address) }
            }
        }
        if (info.paired) Pill("Forget this laptop", enabled = !busy) { app.laptop.forget() }
        app.laptop.problem?.let { Label(it, l.warn, 13.sp) }
        Label("Find the address on the laptop in Settings › Network & internet. Remote play has to allow the home network, not only Tailscale (or put Tailscale on this screen and use the laptop's Tailscale name).", l.muted, 12.sp)
    }
}

@Composable
fun LaptopPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val state by app.laptop.state.collectAsState()
    val context = LocalContext.current
    val ready = state as? LaptopState.Ready
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // Hearth Stream first (Hearth's own, replacing Sunshine and Moonlight); the Sunshine pairing below until it goes.
        HearthStreamCard(go)
        Label("Sunshine (older): the laptop's Sunshine, until Hearth Stream replaces it", l.muted, 13.sp)
        LaptopCard(app)
        Card(Modifier.fillMaxWidth()) {
            Label("Stream")
            Pair2("Picture", "1080p, 60 frames a second, 20 Mbps")
            Pair2("Sound", "Through the head unit's speakers")
            Pair2("Touch", "Tap to click, hold to right-click, two fingers to scroll")
            Cols {
                listOf("Desktop", "Steam Big Picture").forEach { name ->
                    val has = ready?.apps?.any { it.equals(name, true) } == true
                    Pill(name, ember = name == "Desktop", enabled = has, modifier = Modifier.weight(1f)) {
                        context.startActivity(Intent(context, StreamActivity::class.java).putExtra("app", ready!!.apps.first { it.equals(name, true) }))
                    }
                }
            }
            if (ready == null) Label("Pair the laptop first; then its screen opens here full screen.", l.muted)
            else if (ready.apps.none { it.equals("Steam Big Picture", true) }) Label("Steam Big Picture isn't on the laptop's Remote play list.", l.muted)
        }
        Pill("Xbox through the laptop") { go(Page.Xbox) }
    }
}

@Composable
fun XboxPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val state by app.laptop.state.collectAsState()
    val context = LocalContext.current
    val ready = state as? LaptopState.Ready
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth()) {
            Words("The Xbox, on this screen", 18.sp, weight = FontWeight.Medium)
            Label("The Xbox plays into the Elgato in the console, the laptop shows it full screen, and this screen shows the laptop.", l.soft, 14.sp)
            Pair2("1. On the laptop", "Open Capture Card (the Elgato) full screen")
            Pair2("2. Here", "Play the Xbox: the laptop's screen opens full screen")
            Pair2("Controller", "Pairs to the Xbox as usual")
            Pair2("Sound", "From the laptop, through the head unit's speakers")
            Pill("Play the Xbox", ember = true, enabled = ready != null) {
                context.startActivity(Intent(context, StreamActivity::class.java).putExtra("app", "Desktop"))
            }
            if (ready == null) Label("Needs the laptop paired first (below).", l.warn, 13.sp)
        }
        LaptopCard(app)
    }
}
