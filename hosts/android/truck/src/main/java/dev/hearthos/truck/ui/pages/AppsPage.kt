package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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

/** The bar's Apps: every app on the stereo, inside Hearth Truck; Screenshot and Split screen while Shizuku is running. */
@Composable
fun AppsPage(go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val r by TruckData.readings.collectAsState()
    val scope = rememberCoroutineScope()
    val apps by produceState<List<StereoApp>?>(null) { value = withContext(Dispatchers.IO) { StereoNav.apps(ctx) } }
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
            Spacer(Modifier.height(30.dp))
            when (val list = apps) {
                null -> Lab("Looking at the stereo's apps…", 25.sp)
                else -> if (list.isEmpty()) Lab("No apps found on this stereo.", 25.sp) else LazyVerticalGrid(GridCells.Fixed(6), Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(26.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    items(list, key = { it.pkg + "/" + it.activity }) { a ->
                        val icon by produceState<ImageBitmap?>(null, a) { value = withContext(Dispatchers.IO) { runCatching { StereoNav.icon(ctx, a)?.toBitmap(144, 144)?.asImageBitmap() }.getOrNull() } }
                        Column(
                            Modifier.clip(RoundedCornerShape(24.dp)).clickable {
                                note = StereoNav.open(ctx, a, beside)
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
