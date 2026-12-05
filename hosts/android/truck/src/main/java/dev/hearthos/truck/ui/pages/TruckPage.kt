package dev.hearthos.truck.ui.pages

import android.annotation.SuppressLint
import android.graphics.Color as AColor
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth(), pad = 4) { Truck3D(r, s.paint, hex(l.ember), Modifier.fillMaxWidth().height(460.dp)) }
        Card(Modifier.fillMaxWidth(), pad = 14) {
            fun open(b: Boolean?) = when (b) { null -> "Not read yet"; true -> "Open"; false -> "Shut" }
            for (d in Door.entries) Pair2(d.words, open(r.doors[d]), if (r.doors[d] == true) l.warn else null)
            Pair2("Tailgate", open(r.tailgateOpen), if (r.tailgateOpen == true) l.warn else null)
            Pair2("Hood", open(r.hoodOpen), if (r.hoodOpen == true) l.warn else null)
            for (w in Wheel.entries) {
                val t = r.tires[w]
                val want = if (w == Wheel.FrontLeft || w == Wheel.FrontRight) s.tireFrontPsi else s.tireRearPsi
                val low = t != null && t.psi <= want - s.warnTireLowPsi
                Pair2("${w.words} tire", t?.let { "${it.psi.roundToInt()} psi" + (it.tempF?.let { f -> " · ${f.roundToInt()} °F" } ?: "") + if (low) " · ${(want - it.psi).roundToInt()} below" else "" } ?: "Not read yet", if (low) l.warn else null)
            }
            Pair2("Drive", listOfNotNull(r.driveMode, r.towHaul?.let { if (it) "Tow/Haul on" else "Tow/Haul off" }).joinToString(" · ").ifEmpty { "Not read yet" })
            Pair2("Lights", listOfNotNull(r.lowBeams?.let { if (it) "Low beams on" else "Lights off" }, r.parkingBrake?.let { if (it) "parking brake on" else "parking brake off" }).joinToString(" · ").ifEmpty { "Not read yet" })
            Pair2("Trailer", if (trailer.isNotEmpty()) trailer + (r.trailerPlugged?.let { if (it) " · plugged in" else " · not plugged in" } ?: "") else r.trailerPlugged?.let { if (it) "Plugged in" else "Not hooked up" } ?: "None chosen")
        }
        Cols {
            Pill("Towing", modifier = Modifier.weight(1f)) { go(Page.Towing) }
            Pill("Upkeep", modifier = Modifier.weight(1f)) { go(Page.Upkeep) }
        }
    }
}
