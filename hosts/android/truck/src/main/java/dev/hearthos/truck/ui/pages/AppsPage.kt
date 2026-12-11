package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import dev.hearthos.truck.bridge.Bridge
import dev.hearthos.truck.data.StereoApp
import dev.hearthos.truck.data.StereoNav
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckLog
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.TopStrip
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** A screenshot of the stereo's screen through Shizuku (saved to Pictures/Screenshots); the path, or why not. */
fun screenshot(): Result<String> = runCatching {
    val name = "/sdcard/Pictures/Screenshots/hearth-truck-${java.text.SimpleDateFormat("yyyyMMdd-HHmmss", java.util.Locale.US).format(java.util.Date())}.png"
    val out = Bridge.adb("mkdir -p /sdcard/Pictures/Screenshots && screencap -p $name && ls $name", 20)
    if (!out.contains(name)) error(out.ifBlank { "the screenshot wasn't saved" })
    name
}

@OptIn(ExperimentalFoundationApi::class)
/** The bar's Apps: every app on the stereo, inside Hearth Truck; Screenshot and Split screen while Shizuku is running. */
@Composable
fun AppsPage(go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val r by TruckData.readings.collectAsState()
    val scope = rememberCoroutineScope()
    val all by produceState<List<StereoApp>?>(null) { value = withContext(Dispatchers.IO) { StereoNav.otherHomes(ctx).map { it.copy(label = "The stereo's own launcher (${it.label})") } + StereoNav.apps(ctx) } }
    var search by remember { mutableStateOf("") }
    val homes = remember(all) { all.orEmpty().filter { it.label.startsWith("The stereo's own launcher") }.map { it.pkg + "/" + it.activity }.toSet() }
    val apps = all?.filter { search.isBlank() || it.label.contains(search.trim(), ignoreCase = true) }
    var shizuku by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { while (true) { shizuku = withContext(Dispatchers.IO) { Bridge.shizuku() } == "Ready"; delay(3000) } }
    var beside by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Quick) }, signals = false, outside = false)
        Column(
            Modifier.padding(horizontal = 16.dp).padding(top = 8.dp).fillMaxWidth().weight(1f).clip(RoundedCornerShape(40.dp)).background(l.fx?.glass ?: l.panel)
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(40.dp)).padding(horizontal = 40.dp, vertical = 34.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Apps", color = l.text, fontSize = 56.sp)
                    Lab(if (beside) "Pick the app to open beside Hearth Truck" else "Everything on the stereo; Hearth Truck stays open behind it", 23.sp)
                }
                // only while Shizuku is running (they need its rights); not shown otherwise
                if (shizuku) {
                    ChipButton("Screenshot") {
                        // back to the main screen first, then the picture (this page is gone by then: the app's own scope)
                        go(Page.Main)
                        val app = ctx.applicationContext as dev.hearthos.truck.TruckApp
                        app.scope.launch(Dispatchers.IO) {
                            delay(900)
                            val res = screenshot()
                            res.onSuccess { TruckLog.log("screenshot: $it") }
                            val words = res.fold({ "Screenshot saved: $it" }, { "Couldn't take the screenshot: ${it.message}" })
                            withContext(Dispatchers.Main) { android.widget.Toast.makeText(app, words, android.widget.Toast.LENGTH_LONG).show() }
                        }
                    }
                    Spacer(Modifier.width(14.dp))
                    ChipButton(if (beside) "Cancel split" else "Split screen", prime = beside) { beside = !beside }
                }
            }
            note?.let { Lab(it, 21.sp, l.good) }
            Spacer(Modifier.height(20.dp))
            androidx.compose.material3.OutlinedTextField(search, { search = it.take(40) }, singleLine = true, placeholder = { Text("Search apps", fontSize = 22.sp) },
                textStyle = androidx.compose.ui.text.TextStyle(fontSize = 24.sp, color = l.text), modifier = Modifier.fillMaxWidth())
            Spacer(Modifier.height(10.dp))
            Lab("Hold an app for its App info.", 19.sp)
            Spacer(Modifier.height(20.dp))
            when (val list = apps) {
                null -> Lab("Looking at the stereo's apps…", 25.sp)
                else -> if (list.isEmpty()) Lab("No apps found on this stereo.", 25.sp) else LazyVerticalGrid(GridCells.Fixed(6), Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(26.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    items(list, key = { it.pkg + "/" + it.activity }) { a ->
                        val icon by produceState<ImageBitmap?>(null, a) { value = withContext(Dispatchers.IO) { runCatching { StereoNav.icon(ctx, a)?.toBitmap(144, 144)?.asImageBitmap() }.getOrNull() } }
                        Column(
                            Modifier.clip(RoundedCornerShape(24.dp)).combinedClickable(onLongClick = { StereoNav.info(ctx, a.pkg) }) {
                                note = if (a.pkg + "/" + a.activity in homes) StereoNav.openHome(ctx, a) else StereoNav.open(ctx, a, beside)
                                beside = false
                            }.padding(vertical = 12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Box(Modifier.size(104.dp), contentAlignment = Alignment.Center) {
                                icon?.let { Image(it, a.label, Modifier.size(104.dp)) }
                            }
                            Spacer(Modifier.height(10.dp))
                            Text(a.label, color = l.text, fontSize = 21.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
                        }
                    }
                }
            }
        }
    }
}

/**
 * Open apps (the bar's Recents, when Android's own can't be shown): the stereo's open apps from Shizuku, tap to go
 * back to one, × to close it (stops the app). Without Shizuku it says why, with the button to turn it on.
 */
@Composable
fun OpenAppsPage(go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val r by TruckData.readings.collectAsState()
    var tick by remember { mutableStateOf(0) }
    var shizuku by remember { mutableStateOf<Boolean?>(null) }
    var tasks by remember { mutableStateOf<List<dev.hearthos.truck.data.OpenTask>>(emptyList()) }
    var note by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(tick) {
        shizuku = withContext(Dispatchers.IO) { dev.hearthos.truck.data.StereoKeys.shizuku() }
        if (shizuku == true) tasks = withContext(Dispatchers.IO) { dev.hearthos.truck.data.StereoKeys.openTasks() }.filter { it.pkg != ctx.packageName }
    }
    val pm = ctx.packageManager
    Column(Modifier.fillMaxSize()) {
        TopStrip(r, { go(Page.Quick) }, signals = false, outside = false)
        Column(
            Modifier.padding(horizontal = 16.dp).padding(top = 8.dp).fillMaxWidth().weight(1f).clip(RoundedCornerShape(40.dp)).background(l.fx?.glass ?: l.panel)
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(40.dp)).padding(horizontal = 40.dp, vertical = 34.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Text("Open apps", color = l.text, fontSize = 56.sp); Lab("Tap one to go back to it; × closes it", 23.sp) }
                ChipButton("Refresh") { tick++ }
            }
            note?.let { Lab(it, 21.sp, l.warn) }
            Spacer(Modifier.height(24.dp))
            when {
                shizuku == null -> Lab("Looking…", 25.sp)
                shizuku == false -> {
                    Lab("Seeing and closing your open apps needs Shizuku running on the stereo (or turn on screen control in Settings › Bridge for Android's own Recents).", 25.sp)
                    Spacer(Modifier.height(16.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        ChipButton("Open Shizuku", prime = true) {
                            val open = pm.getLaunchIntentForPackage("moe.shizuku.privileged.api")
                            runCatching { ctx.startActivity((open ?: android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/RikkaApps/Shizuku/releases/latest"))).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }
                        }
                        ChipButton("Screen control settings") { runCatching { ctx.startActivity(android.content.Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                    }
                }
                tasks.isEmpty() -> Lab("No other apps are open.", 25.sp)
                else -> tasks.forEach { t ->
                    val label = remember(t.pkg) { runCatching { pm.getApplicationLabel(pm.getApplicationInfo(t.pkg, 0)).toString() }.getOrDefault(t.pkg) }
                    Row(Modifier.fillMaxWidth().padding(vertical = 10.dp).clip(RoundedCornerShape(20.dp)).background(mix(l.bg, l.text, 0.05f)).clickable {
                        runCatching { ctx.startActivity(pm.getLaunchIntentForPackage(t.pkg)!!.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { note = "Couldn't open $label" }
                    }.padding(horizontal = 26.dp, vertical = 22.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(label, color = l.text, fontSize = 28.sp, modifier = Modifier.weight(1f))
                        Text("✕", color = l.soft, fontSize = 34.sp, modifier = Modifier.clickable {
                            kotlinx.coroutines.CoroutineScope(Dispatchers.IO).launch { val e = dev.hearthos.truck.data.StereoKeys.close(t.pkg); withContext(Dispatchers.Main) { note = e?.let { "Couldn't close $label: $it" }; tick++ } }
                        }.padding(10.dp))
                    }
                }
            }
        }
    }
}
