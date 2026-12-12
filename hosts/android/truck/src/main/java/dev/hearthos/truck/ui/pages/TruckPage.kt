package dev.hearthos.truck.ui.pages

import android.annotation.SuppressLint
import android.graphics.Color as AColor
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.BigValue
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.WebViewAssetLoader
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.Door
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import kotlin.math.roundToInt

/** What's open and what's lit, as the 3D truck wants it (the owner's model: lamps lit from the truck's real data). */
fun openState(r: Readings, paint: String? = null): String =
    """{"fl":${r.doors[Door.FrontLeft] == true},"fr":${r.doors[Door.FrontRight] == true},"rl":${r.doors[Door.RearLeft] == true},"rr":${r.doors[Door.RearRight] == true},"tail":${r.tailgateOpen == true},"hood":${r.hoodOpen == true},""" +
        """"low":${r.lowBeams == true},"brake":false,"signal":"${r.turnSignal.orEmpty()}"""" + (paint?.let { ""","paint":"$it"""" } ?: "") + "}"

/** What truck.html tells the app: which model it drew ("stereo" or "own") and why not the stereo's. */
class Truck3DBridge {
    @android.webkit.JavascriptInterface
    fun model(which: String, why: String?) = dev.hearthos.truck.data.StereoModel.report(which, why)
}

/** The 3D truck (assets/truck/truck.html, three.js): painted the person's colour, doors swinging as they open. */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun Truck3D(r: Readings, paint: String, accent: String, modifier: Modifier = Modifier, view: String = "front3q") {
    val context = LocalContext.current
    val loader = remember {
        WebViewAssetLoader.Builder().addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(context))
            // the stereo's own Silverado, straight from its launcher (never copied into the app)
            .addPathHandler("/stereo/") { path ->
                if (path != "Chevrolet.glb") null else dev.hearthos.truck.data.StereoModel.bytes(context)?.let { WebResourceResponse("model/gltf-binary", null, java.io.ByteArrayInputStream(it)) }
            }.build()
    }
    val stereo = remember { dev.hearthos.truck.data.StereoModel.available(context) }
    val view = remember {
        WebView(context).apply {
            setBackgroundColor(AColor.TRANSPARENT)
            settings.javaScriptEnabled = true
            settings.allowFileAccess = false
            // the page says which model it drew (the stereo's, or his own and why), for Your truck's line
            addJavascriptInterface(Truck3DBridge(), "HearthTruck3D")
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? = loader.shouldInterceptRequest(request.url)
            }
            val q = (if (!stereo) "why=${java.net.URLEncoder.encode(dev.hearthos.truck.data.StereoModel.why().orEmpty(), "UTF-8")}&" else "") + "live=1&paint=${java.net.URLEncoder.encode(paint, "UTF-8")}&accent=${java.net.URLEncoder.encode(accent, "UTF-8")}&view=$view&w=900&h=520&dpr=1&stereo=${if (stereo) 1 else 0}"
            loadUrl("https://appassets.androidplatform.net/assets/truck/truck.html?$q")
        }
    }
    val state = openState(r, paint)
    LaunchedEffect(state) { view.evaluateJavascript("window.setTruck && window.setTruck($state)", null) }
    // let go of the page when the card goes: a page left alive kept the app's one web page process busy (Theater's
    // pages share it) and loaded the stereo's model again beside it (the owner, Dec 12)
    DisposableEffect(view) { onDispose { (view.parent as? android.view.ViewGroup)?.removeView(view); runCatching { view.stopLoading(); view.destroy() } } }
    AndroidView({ (view.parent as? android.view.ViewGroup)?.removeView(view); view }, modifier)
}

@Composable
fun TruckPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    val trailer by app.logbook.activeTrailer.collectAsState()
    fun hex(c: androidx.compose.ui.graphics.Color) = "#%06X".format(0xFFFFFF and c.toArgb())
    dev.hearthos.truck.ui.FitPage(10) {
        // futuristic looks: the glowing side outline with callouts at the top (fit board 2, future board 2); others: the 3D truck
        val codes by app.codes.collectAsState()
        // the picture takes at most about two fifths of the screen's height, so the rows under it still fit when it's wide and short
        val picH = (androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp * 0.42f).coerceIn(160f, 380f).dp
        if (l.fx != null) Card(Modifier.fillMaxWidth(), pad = 4) { TruckOutline(r, codes.orEmpty(), Modifier.fillMaxWidth().height(picH)) }
        else Card(Modifier.fillMaxWidth(), pad = 4) {
            Truck3D(r, s.paint, hex(l.ember), Modifier.fillMaxWidth().height(picH))
            // which model it is (the stereo's own, or his own and why)
            val shown by dev.hearthos.truck.data.StereoModel.shown.collectAsState()
            shown?.let { (_, words) -> Label(words) }
        }
        // battery, oil life and odometer in one row (docs/mockups/hearth-truck-fit, board 2)
        Cols {
            Card(Modifier.weight(1f)) { Label("Battery"); BigValue(r.batteryV?.let { "%.1f".format(it) }, "V", 24.sp); Label(r.batteryV?.let { if (it >= 13.2) "Charging" else "Not charging" } ?: "Not read yet", r.batteryV?.let { if (it >= 13.2) l.good else l.warn }) }
            Card(Modifier.weight(1f)) { Label("Oil life"); BigValue(r.oilLifePct?.roundToInt()?.toString(), "%", 24.sp); Label(r.oilLifePct?.let { if (it < 40) "Change soon" else "Good" } ?: "Not read yet", r.oilLifePct?.let { if (it < 40) l.warn else l.good }) }
            Card(Modifier.weight(1f)) { Label("Odometer"); BigValue(r.odometerMi?.let { "%,d".format(it.roundToInt()) }, "mi", 24.sp); Label(" ") }
        }
        // every status in two columns
        Card(Modifier.fillMaxWidth(), pad = 14) {
            fun open(b: Boolean?) = when (b) { null -> "Not read yet"; true -> "Open"; false -> "Shut" }
            val items = mutableListOf<Triple<String, String, androidx.compose.ui.graphics.Color?>>()
            for (d in Door.entries) items += Triple(d.words, open(r.doors[d]), if (r.doors[d] == true) l.warn else null)
            items += Triple("Tailgate", open(r.tailgateOpen), if (r.tailgateOpen == true) l.warn else null)
            items += Triple("Hood", open(r.hoodOpen), if (r.hoodOpen == true) l.warn else null)
            for (w in Wheel.entries) {
                val t = r.tires[w]
                val want = if (w == Wheel.FrontLeft || w == Wheel.FrontRight) s.tireFrontPsi else s.tireRearPsi
                val low = t != null && t.psi <= want - s.warnTireLowPsi
                items += Triple("${w.words} tire", t?.let { "${it.psi.roundToInt()} psi" + if (low) " · low" else "" } ?: "Not read yet", if (low) l.warn else null)
            }
            items += Triple("Drive", listOfNotNull(r.driveMode, r.towHaul?.let { if (it) "Tow/Haul on" else "Tow/Haul off" }).joinToString(" · ").ifEmpty { "Not read yet" }, null)
            items += Triple("Lights", r.lowBeams?.let { if (it) "Low beams on" else "Off" } ?: "Not read yet", null)
            items += Triple("Parking brake", r.parkingBrake?.let { if (it) "On" else "Off" } ?: "Not read yet", null)
            items += Triple("Trailer", if (trailer.isNotEmpty()) trailer else r.trailerPlugged?.let { if (it) "Plugged in" else "Not hooked up" } ?: "None chosen", null)
            items.chunked(2).forEach { pair ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    pair.forEach { (n, v, c) -> Column(Modifier.weight(1f)) { Pair2(n, v, c) } }
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        Cols {
            Pill("Towing", modifier = Modifier.weight(1f)) { go(Page.Towing) }
            Pill("Upkeep", modifier = Modifier.weight(1f)) { go(Page.Upkeep) }
        }
    }
}

/** What each callout on the outline says, from live readings (red flag 18: nothing guessed). */
data class Callouts(val doors: String, val doorsOk: Boolean?, val front: String?, val rear: String?, val code: String?)

fun callouts(r: Readings, codes: List<String>): Callouts {
    val psi = { a: Wheel, b: Wheel -> listOf(a, b).map { r.tires[it]?.psi?.roundToInt() }.takeIf { l -> l.any { it != null } }?.joinToString(" / ") { it?.toString() ?: "—" }?.plus(" psi") }
    val open = buildList {
        if (r.doors.values.any { it }) add("a door")
        if (r.tailgateOpen == true) add("tailgate")
        if (r.hoodOpen == true) add("hood")
    }
    return Callouts(
        doors = when { r.doors.isEmpty() && r.tailgateOpen == null && r.hoodOpen == null -> "Doors not read yet"; open.isNotEmpty() -> "Open: " + open.joinToString(", "); else -> "Doors shut" },
        doorsOk = if (r.doors.isEmpty() && r.tailgateOpen == null && r.hoodOpen == null) null else open.isEmpty(),
        front = psi(Wheel.FrontLeft, Wheel.FrontRight)?.let { "Front $it" },
        rear = psi(Wheel.RearLeft, Wheel.RearRight)?.let { "Rear $it" },
        code = codes.firstOrNull()?.let { c -> dev.hearthos.truck.data.Obd.meaning(c).what.substringBefore(" not ").substringBefore(" too ") + " · " + c + if (codes.size > 1) " +${codes.size - 1}" else "" },
    )
}

/** The side outline of the truck, glowing in the look's light, with callouts pinned to the parts that have something to say. */
@Composable
fun TruckOutline(r: Readings, codes: List<String>, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val fx = l.fx
    val glow = fx?.glow ?: l.ember
    val c = callouts(r, codes)
    androidx.compose.foundation.layout.BoxWithConstraints(modifier) {
        // the truck keeps its shape on any screen: drawn in a box about 3.4 times as wide as it is tall, centered
        val h = constraints.maxHeight.toFloat(); val w = minOf(constraints.maxWidth.toFloat(), h * 3.4f); val x0 = (constraints.maxWidth - w) / 2
        androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
            val bw = minOf(size.width, size.height * 3.4f); val bx = (size.width - bw) / 2
            val body = listOf(0.2105f to 0.771f, 0.2105f to 0.5958f, 0.2211f to 0.5678f, 0.2368f to 0.5537f, 0.3263f to 0.5187f, 0.393f to 0.3668f, 0.4211f to 0.3458f, 0.5658f to 0.3458f, 0.5877f to 0.3738f, 0.6079f to 0.5327f, 0.7895f to 0.5374f, 0.8026f to 0.5654f, 0.8026f to 0.771f)
            val path = androidx.compose.ui.graphics.Path().apply {
                body.forEachIndexed { i, (x, y) -> if (i == 0) moveTo((bx + x * bw), y * size.height) else lineTo((bx + x * bw), y * size.height) }
                close()
            }
            val stroke = androidx.compose.ui.graphics.drawscope.Stroke(width = 3.dp.toPx())
            drawPath(path, glow.copy(alpha = 0.25f), style = androidx.compose.ui.graphics.drawscope.Stroke(width = 9.dp.toPx()))
            drawPath(path, glow, style = stroke)
            listOf(0.3579f to 0.5304f, 0.4982f to 0.3832f).forEach { (x, y) -> drawLine(glow, androidx.compose.ui.geometry.Offset((bx + x * bw), y * size.height), androidx.compose.ui.geometry.Offset((bx + x * bw), 0.771f * size.height), 3.dp.toPx()) }
            listOf(0.307f, 0.7079f).forEach { x ->
                val ctr = androidx.compose.ui.geometry.Offset((bx + x * bw), 0.7897f * size.height)
                drawCircle(glow, 0.05f * bw, ctr, style = stroke)
            }
        }
        val density = androidx.compose.ui.platform.LocalDensity.current
        @Composable fun Callout(text: String, x: Float, y: Float, color: androidx.compose.ui.graphics.Color) {
            androidx.compose.material3.Text(text, color = color, fontSize = 15.sp,
                modifier = Modifier.offset(with(density) { (x0 + x * w).toDp() }, with(density) { (y * h).toDp() }))
        }
        Callout(c.doors, 0.39f, 0.23f, when (c.doorsOk) { true -> l.good; false -> fx?.warn ?: l.warn; null -> l.soft })
        c.rear?.let { Callout(it, 0.67f, 0.23f, glow) }
        c.code?.let { Callout(it, 0.12f, 0.43f, fx?.warn ?: l.warn) }
        c.front?.let { Callout(it, 0.24f, 0.88f, glow) }
    }
}
