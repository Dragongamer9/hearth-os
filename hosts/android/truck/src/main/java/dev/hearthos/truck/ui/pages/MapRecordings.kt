package dev.hearthos.truck.ui.pages

import android.Manifest
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.RECORDABLE
import dev.hearthos.truck.data.readCsv
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Row2
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.cos

/** Fits lat/lon points into a w×h box (keeping the shape: a degree of longitude is shorter away from the equator). */
fun fit(points: List<Pair<Double, Double>>, w: Float, h: Float, pad: Float = 16f): (Pair<Double, Double>) -> Offset {
    if (points.isEmpty()) return { Offset(w / 2, h / 2) }
    val k = cos(Math.toRadians(points.map { it.first }.average()))
    val xs = points.map { it.second * k }; val ys = points.map { it.first }
    val (x0, x1, y0, y1) = listOf(xs.min(), xs.max(), ys.min(), ys.max())
    val span = maxOf(x1 - x0, y1 - y0, 1e-5)
    val scale = minOf((w - 2 * pad) / span, (h - 2 * pad) / span)
    val cx = (x0 + x1) / 2; val cy = (y0 + y1) / 2
    return { p -> Offset((w / 2 + (p.second * k - cx) * scale).toFloat(), (h / 2 - (p.first - cy) * scale).toFloat()) }
}

@Composable
fun MapPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val trips by app.logbook.trips.collectAsState()
    val place by app.place.collectAsState()
    val parked by app.parked.collectAsState()
    val gpsOn by app.gpsOn.collectAsState()
    val context = LocalContext.current
    var pick by remember { mutableStateOf(-1) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> if (ok) app.startGps() }
    val drawn = trips.filter { it.path.size >= 2 }.takeLast(20)
    val shown = if (pick in drawn.indices) listOf(drawn[pick]) else drawn
    val fmt = SimpleDateFormat("MMM d, h:mm a", Locale.US)

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (!gpsOn) Card(Modifier.fillMaxWidth(), border = l.warn) {
            Row2("Location is off", "Trips are drawn from the screen's GPS") { Pill("Allow location", ember = true) { ask.launch(Manifest.permission.ACCESS_FINE_LOCATION) } }
        }
        Card(Modifier.fillMaxWidth(), pad = 6) {
            val all = shown.flatMap { it.path } + listOfNotNull(place, parked)
            Canvas(Modifier.fillMaxWidth().height(420.dp)) {
                val at = fit(all, size.width, size.height)
                shown.forEachIndexed { i, t ->
                    val p = Path().apply { t.path.forEachIndexed { j, q -> val o = at(q); if (j == 0) moveTo(o.x, o.y) else lineTo(o.x, o.y) } }
                    drawPath(p, if (i == shown.lastIndex) l.ember else l.ember.copy(alpha = 0.35f), style = Stroke(5f, cap = StrokeCap.Round))
                }
                parked?.let { drawCircle(l.flame, 11f, at(it)); drawCircle(l.ink, 4f, at(it)) }
                place?.let { drawCircle(l.text, 9f, at(it)); drawCircle(l.ember, 5f, at(it)) }
            }
            if (all.isEmpty()) Label(if (gpsOn) "Waiting for a GPS fix; trips show here as you drive." else "Nothing to draw yet.", l.soft, modifier = Modifier.fillMaxWidth())
        }
        Card(Modifier.fillMaxWidth()) {
            Row2("Parked", parked?.let { "%.5f, %.5f".format(it.first, it.second) } ?: "Not known yet") {
                Pill("Open in maps", enabled = parked != null) {
                    parked?.let { p -> runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("geo:${p.first},${p.second}?q=${p.first},${p.second}(Truck)")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                }
            }
            if (parked != null && runCatching { context.packageManager.queryIntentActivities(Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0")), 0).isEmpty() }.getOrDefault(true))
                Label("No maps app is installed to open it in.", l.muted)
        }
        Card(Modifier.fillMaxWidth()) {
            Label("Trips (${drawn.size} drawn)")
            if (drawn.isEmpty()) Label("Trips with a GPS path show here.", l.soft)
            drawn.reversed().forEachIndexed { ri, t ->
                val i = drawn.lastIndex - ri
                Row2(fmt.format(Date(t.start)), "${n1(t.miles)} mi" + (t.mpg?.let { " · ${n1(it)} mpg" } ?: "") + if (t.trailer.isNotEmpty()) " · ${t.trailer}" else "") {
                    Pill(if (pick == i) "Showing" else "Show", ember = pick == i) { pick = if (pick == i) -1 else i }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RecordingsPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val now by app.recorder.now.collectAsState()
    val context = LocalContext.current
    val chosen = remember { mutableStateListOf("speed", "rpm", "trans") }
    var files by remember { mutableStateOf(app.recorder.list()) }
    var open by remember { mutableStateOf<File?>(null) }
    var said by remember { mutableStateOf<String?>(null) }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth(), border = if (now != null) l.ember else null) {
            Label(if (now != null) "Recording: ${now!!.rows} s" else "Pick what to record")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                RECORDABLE.forEach { (k, words, _) ->
                    Pill(words, ember = k in chosen, enabled = now == null) { if (k in chosen) chosen.remove(k) else chosen.add(k) }
                }
            }
            if (now == null) Pill("Start recording", ember = true, enabled = chosen.isNotEmpty()) {
                said = app.recorder.start(app.scope, chosen.toList()).exceptionOrNull()?.let { "Couldn't start: ${it.message}" }
            } else Pill("Stop and keep it", ember = true) { app.recorder.stop(); files = app.recorder.list(); open = files.firstOrNull() }
            Label("It keeps recording when you change pages.", l.muted)
        }
        open?.let { f ->
            val (head, cols) = remember(f) { runCatching { readCsv(f.readText()) }.getOrDefault(emptyList<String>() to emptyList()) }
            Card(Modifier.fillMaxWidth()) {
                Label(f.nameWithoutExtension)
                if (cols.size < 2 || cols[0].isEmpty()) Label("This recording is empty or couldn't be read.", l.warn)
                else head.drop(1).forEachIndexed { i, name ->
                    val v = cols[i + 1]
                    val nums = v.filterNotNull()
                    Pair2(name, if (nums.isEmpty()) "Not read" else "${n1(nums.min())} to ${n1(nums.max())}")
                    if (nums.size >= 2) Canvas(Modifier.fillMaxWidth().height(60.dp)) {
                        val lo = nums.min(); val hi = maxOf(nums.max(), lo + 1e-6)
                        val p = Path(); var first = true
                        v.forEachIndexed { j, y -> if (y != null) { val o = Offset(j * size.width / (v.size - 1).coerceAtLeast(1), (size.height - (y - lo) / (hi - lo) * size.height).toFloat()); if (first) p.moveTo(o.x, o.y) else p.lineTo(o.x, o.y); first = false } }
                        drawPath(p, l.ember, style = Stroke(3f, cap = StrokeCap.Round))
                    }
                }
                Cols {
                    Pill("Share as a spreadsheet", modifier = Modifier.weight(1f)) {
                        runCatching {
                            val uri = FileProvider.getUriForFile(context, context.packageName + ".files", f)
                            context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/csv").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "Share the recording").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                        }.onFailure { said = "Couldn't share it: ${it.message}" }
                    }
                    Pill("Close", modifier = Modifier.weight(1f)) { open = null }
                }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Label("Kept recordings")
            if (files.isEmpty()) Label("None yet.", l.soft)
            files.take(30).forEach { f ->
                Row2(f.nameWithoutExtension, "${(f.length() / 1024).coerceAtLeast(1)} KB") { Pill(if (open == f) "Open" else "View", ember = open == f) { open = f } }
            }
        }
        said?.let { Label(it, l.danger, 13.sp) }
    }
}
