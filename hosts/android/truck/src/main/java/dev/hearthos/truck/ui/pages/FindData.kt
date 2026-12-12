package dev.hearthos.truck.ui.pages

import android.Manifest
import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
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
import androidx.core.content.ContextCompat
import dev.hearthos.truck.Dot
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.CanListen
import dev.hearthos.truck.data.CanProbe
import dev.hearthos.truck.data.LinkState
import dev.hearthos.truck.data.READING_NAMES
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.Bar
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Mono
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Row2
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

fun btAllowed(context: Context): Boolean = Build.VERSION.SDK_INT < 31 ||
    ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

@SuppressLint("MissingPermission")
@Composable
fun FindDataPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val found by app.canFound.collectAsState()
    val link by app.obd.state.collectAsState()
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var looking by remember { mutableStateOf(false) }
    var allowed by remember { mutableStateOf(btAllowed(context)) }
    var said by remember { mutableStateOf<String?>(null) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> allowed = ok; if (!ok) said = "Bluetooth wasn't allowed, so the adapter can't be used. Tap Allow Bluetooth to ask again." }
    val carApps = remember { CanProbe.carApps(context.packageManager) }
    val report = found?.let { CanProbe.report(it, r, "${Build.MANUFACTURER} ${Build.MODEL}", Build.VERSION.RELEASE, carApps) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth()) {
            Label("1 · The screen's CAN box (first choice)")
            Row(verticalAlignment = Alignment.CenterVertically) {
                Dot(when { found == null -> l.muted; found!!.reachable -> l.good; found!!.properties.isNotEmpty() -> l.warn; else -> l.danger })
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Words(if (looking) "Looking…" else found?.words ?: "Not looked yet", 15.sp, weight = FontWeight.Medium)
                    Label(when {
                        found == null -> "Looks for the box that came with the screen, behind the radio."
                        found!!.reachable -> "A serial line can be read. Send the report so its messages can be decoded into readings."
                        found!!.properties.isNotEmpty() -> "The head unit knows about a CAN box but doesn't let apps read it. The OBD-II adapter works instead."
                        else -> "No CAN box line was found. The OBD-II adapter works instead."
                    }, l.soft, 13.sp)
                }
                Pill("Look again", enabled = !looking) {
                    looking = true
                    scope.launch { app.canFound.value = withContext(Dispatchers.IO) { runCatching { CanProbe.look() }.getOrNull() }; looking = false }
                }
            }
            found?.let { f ->
                Pair2("Serial lines", if (f.ports.isEmpty()) "None" else "${f.ports.count { it.readable }} readable of ${f.ports.size}")
                Pair2("Box settings", if (f.properties.isEmpty()) "None" else "${f.properties.size} found")
            }
            Pill("Truck data: every reading live, and where it comes from", modifier = Modifier.fillMaxWidth()) { go(Page.AllData) }
            Cols {
                Pill("Copy the report", enabled = report != null, modifier = Modifier.weight(1f)) {
                    (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Hearth Truck report", report))
                    said = "Report copied. Paste it to Claude so the CAN box can be decoded."
                }
                Pill("Share the report", enabled = report != null, modifier = Modifier.weight(1f)) {
                    context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, report), "Send the report").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
            }
            if (report == null) Label("The report is ready after the first look.", l.muted)
        }

        // Listen while driving: a minute of the box's messages, cut up and listed for decoding.
        var listening by remember { mutableStateOf<Float?>(null) }
        var heard by remember { mutableStateOf<String?>(null) }
        var heardFile by remember { mutableStateOf<java.io.File?>(null) }
        var heardWords by remember { mutableStateOf<String?>(null) }
        val line = found?.ports?.firstOrNull { it.readable }?.path
        Card(Modifier.fillMaxWidth()) {
            Label("Listen to the CAN box while driving")
            Words(heardWords ?: "Records a minute of what the box says, so its messages can be turned into gauges.", 14.sp)
            Label(when {
                line == null && found == null -> "Look first (above) so it knows which line the box is on."
                line == null -> "No line it may read was found, so it can't listen. The report above says what the head unit allows."
                listening != null -> "Listening on $line… drive, brake, open a door and turn the wheel while it runs."
                heard != null -> "Done. Send the recording so the box can be decoded."
                else -> "Start it as you pull out; it stops by itself after a minute."
            }, l.soft, 13.sp)
            listening?.let { Bar(it) }
            Cols {
                Pill(if (listening != null) "Listening…" else "Listen for a minute", ember = true, enabled = line != null && listening == null, modifier = Modifier.weight(1f)) {
                    val path = line ?: return@Pill
                    listening = 0f
                    scope.launch {
                        val (text, words, file) = withContext(Dispatchers.IO) {
                            val speed = CanListen.SPEEDS.first()
                            val set = CanListen.setSpeed(path, speed)
                            val rec = CanListen.record(path, 60) { p -> listening = p }
                            val g = CanListen.guess(rec)
                            val text = CanListen.report(path, speed, set, rec, g, "${Build.MANUFACTURER} ${Build.MODEL}")
                            val dir = java.io.File(context.filesDir, "reports").apply { mkdirs() }
                            val f = java.io.File(dir, "can-listen-${System.currentTimeMillis() / 1000}.txt")
                            val saved = runCatching { f.writeText(text); f }.getOrNull()
                            Triple(text, g.words, saved)
                        }
                        heard = text; heardWords = words; heardFile = file; listening = null
                        app.lastListen.value = text
                        dev.hearthos.truck.data.TruckLog.log("listened to the CAN box on $path: $words")
                    }
                }
                Pill("Send the recording", enabled = heard != null && listening == null, modifier = Modifier.weight(1f)) {
                    val f = heardFile
                    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_SUBJECT, "Hearth Truck CAN box recording")
                    if (f != null) {
                        val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", f)
                        send.putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    } else send.putExtra(Intent.EXTRA_TEXT, heard)
                    context.startActivity(Intent.createChooser(send, "Send the recording").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
            }
            if (heard != null) Pill("Copy it", enabled = listening == null, modifier = Modifier.fillMaxWidth()) {
                (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Hearth Truck CAN recording", heard!!.take(200_000)))
                said = "Recording copied. Paste it to Claude so the box can be decoded."
            }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("2 · OBD-II adapter: codes, fuel, coolant, oil, transmission")
            Row(verticalAlignment = Alignment.CenterVertically) {
                Dot(when (link) { is LinkState.Reading -> l.good; is LinkState.Connecting -> l.warn; is LinkState.Failed -> l.danger; LinkState.Off -> l.muted })
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Words(link.words, 15.sp, weight = FontWeight.Medium)
                    Label("Plug it in under the dash, left of the steering column, and pair it in the head unit's Bluetooth settings first.", l.soft, 13.sp)
                }
                if (link !is LinkState.Off) Pill("Disconnect") { app.obd.stop(); app.settings.change { copy(obdAddress = "", obdWifi = "", obdSsid = "") } }
            }
            // A Wi-Fi adapter: the head unit joins its Wi-Fi, then Connect finds it.
            Row2("Wi-Fi adapter", "Join its Wi-Fi in the head unit's Wi-Fi settings (often WiFi_OBDII or V-LINK), then Connect. While on its Wi-Fi the head unit has no internet: updates, the Bridge and streaming wait until it's back on your phone's hotspot.") {
                Pill("Open Wi-Fi") { context.startActivity(Intent(android.provider.Settings.ACTION_WIFI_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                Spacer(Modifier.width(8.dp))
                Pill(if (s.obdWifi.isNotEmpty() && link is LinkState.Reading) "Using it" else "Connect", ember = s.obdWifi.isNotEmpty(), enabled = link !is LinkState.Connecting) {
                    app.settings.change { copy(obdAddress = "", obdWifi = "", obdSsid = "") }
                    dev.hearthos.truck.data.OwnWifiLink.resetBackoff()
                    app.obd.connectWifi(context, s.obdWifi)
                }
            }
            // Privately: Hearth Truck joins the adapter's Wi-Fi for itself, so the stereo stays off Wi-Fi and the cloud SIM
            // keeps the internet on (the SIM service stops whenever the stereo is on Wi-Fi).
            var ssid by remember(s.obdSsid) { mutableStateOf(s.obdSsid) }
            var pass by remember(s.obdPass) { mutableStateOf(s.obdPass) }
            Label("Or join it privately: the stereo stays off Wi-Fi, so the cloud SIM keeps your internet on. Forget the adapter in the stereo's Wi-Fi settings first, so the stereo doesn't join it by itself.", l.soft, 13.sp)
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(ssid, { ssid = it }, label = { Text("Adapter's Wi-Fi name") }, singleLine = true, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                OutlinedTextField(pass, { pass = it }, label = { Text("Password (if any)") }, singleLine = true, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                val usingPrivately = s.obdSsid.isNotEmpty() && link is LinkState.Reading
                Pill(if (usingPrivately) "Using it" else "Join privately", ember = s.obdSsid.isNotEmpty(), enabled = ssid.isNotBlank() && link !is LinkState.Connecting && android.os.Build.VERSION.SDK_INT >= 29) {
                    val name = ssid.trim()
                    app.settings.change { copy(obdAddress = "", obdWifi = "", obdSsid = name, obdPass = pass) }
                    dev.hearthos.truck.data.OwnWifiLink.resetBackoff()
                    app.obd.connectWifi(context, "", name, pass)
                }
            }
            if (android.os.Build.VERSION.SDK_INT < 29) Label("Joining privately needs Android 10 or newer.", l.warn, 13.sp)
            if (!allowed) {
                Row2("Bluetooth isn't allowed yet", "Needed to talk to the adapter") { Pill("Allow Bluetooth", ember = true) { ask.launch(Manifest.permission.BLUETOOTH_CONNECT) } }
            } else {
                val paired = remember(link, allowed) { app.obd.paired() }
                if (paired.isEmpty()) Row2("No paired devices", "Pair the adapter in the head unit's Bluetooth settings") {
                    Pill("Open Bluetooth") { context.startActivity(Intent(android.provider.Settings.ACTION_BLUETOOTH_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                }
                paired.take(8).forEach { d ->
                    val name = runCatching { d.name }.getOrNull() ?: d.address
                    val using = d.address == s.obdAddress
                    Row2(name, d.address) {
                        Pill(if (using) "Using it" else "Use this", ember = using, enabled = !using) {
                            app.settings.change { copy(obdAddress = d.address, obdWifi = "") }
                            dev.hearthos.truck.data.OwnWifiLink.resetBackoff()
                            app.obd.connect(d)
                        }
                    }
                }
            }
        }

        Card(Modifier.fillMaxWidth()) {
            Label("Where each reading comes from")
            READING_NAMES.forEach { (k, words) ->
                val src = r.from[k] ?: Source.None
                Pair2(words, src.words, if (src == Source.None) l.muted else l.good)
            }
        }
        said?.let { Label(it, l.warn, 13.sp) }
        found?.sample?.entries?.firstOrNull()?.let { (p, hex) ->
            Card(Modifier.fillMaxWidth()) { Label("Raw bytes from $p"); Mono(hex.take(400).ifEmpty { "(quiet: nothing came in)" }, 12.sp, l.soft) }
        }
    }
}
