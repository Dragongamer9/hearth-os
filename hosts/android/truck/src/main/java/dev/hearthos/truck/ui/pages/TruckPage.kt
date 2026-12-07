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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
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

/** What's open, as the 3D truck wants it. */
fun openState(r: Readings): String =
    """{"fl":${r.doors[Door.FrontLeft] == true},"fr":${r.doors[Door.FrontRight] == true},"rl":${r.doors[Door.RearLeft] == true},"rr":${r.doors[Door.RearRight] == true},"tail":${r.tailgateOpen == true},"hood":${r.hoodOpen == true}}"""

/** The 3D truck (assets/truck/truck.html, three.js): painted the person's colour, doors swinging as they open. */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun Truck3D(r: Readings, paint: String, accent: String, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val loader = remember { WebViewAssetLoader.Builder().addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(context)).build() }
    val view = remember {
        WebView(context).apply {
            setBackgroundColor(AColor.TRANSPARENT)
            settings.javaScriptEnabled = true
            settings.allowFileAccess = false
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? = loader.shouldInterceptRequest(request.url)
            }
            val q = "live=1&paint=${java.net.URLEncoder.encode(paint, "UTF-8")}&accent=${java.net.URLEncoder.encode(accent, "UTF-8")}&view=front3q&w=900&h=520&dpr=1"
            loadUrl("https://appassets.androidplatform.net/assets/truck/truck.html?$q")
        }
    }
    val state = openState(r)
    LaunchedEffect(state) { view.evaluateJavascript("window.setTruck && window.setTruck($state)", null) }
    AndroidView({ view }, modifier)
}

@Composable
fun TruckPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    val trailer by app.logbook.activeTrailer.collectAsState()
    fun hex(c: androidx.compose.ui.graphics.Color) = "#%06X".format(0xFFFFFF and c.toArgb())
    dev.hearthos.truck.ui.FitPage(10) {
        Card(Modifier.fillMaxWidth(), pad = 4) { Truck3D(r, s.paint, hex(l.ember), Modifier.fillMaxWidth().height(380.dp)) }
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
