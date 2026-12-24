package dev.hearthos.truck.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import dev.hearthos.truck.data.TruckSettings

/** Every page; `tab` is the page Back goes to (the main screen when it's null); `showsTabs`: the bar shows on it. */
enum class Page(val tabName: String, val tab: Page? = null, val showsTabs: Boolean = true, /** draws its own top (the new look) */ val ownTop: Boolean = false) {
    Main("Home", ownTop = true), Climate("Climate", ownTop = true), Quick("Quick settings", ownTop = true), Style("Style", ownTop = true), Apps("Apps", ownTop = true), OpenApps("Open apps", ownTop = true), Claude("Talk to Claude"),
    Gauges("Gauges"), Truck("Truck", ownTop = true), Codes("Codes"), Trip("Trip", ownTop = true), Maps("Maps"), Settings("Settings", ownTop = true),
    Truck3D("3D truck", Truck), TripLog("Trip log", Trip),
    FindData("Find truck data", Settings), AllData("Truck data", Settings), FirstStart("First start", showsTabs = false),
    Towing("Towing", Truck), Upkeep("Upkeep", Truck), Map("Map", Trip), Recordings("Recordings", Trip),
    Laptop("Laptop", showsTabs = false), Xbox("Xbox", showsTabs = false), Home("Home", showsTabs = false), RemoteStart("Remote start", Settings),
    // Theater (docs/mockups/hearth-truck-theater): home, a title's page, the viewer, Settings › Theater
    Theater("Theater", ownTop = true), TheaterTitle("Theater", Theater, ownTop = true), TheaterViewer("Theater", TheaterTitle, ownTop = true), TheaterSettings("Theater", Settings, ownTop = true);

    fun title(s: TruckSettings): String = when (this) {
        Main, Gauges, FirstStart, Home -> "Hearth Truck"
        Climate -> "Climate"
        Quick -> "Quick settings"
        Style -> "Style"
        Apps -> "Apps"
        OpenApps -> "Open apps"
        Claude -> "Talk to Claude"
        Truck, Truck3D -> "Your truck"
        Codes -> "Trouble codes"
        Trip, TripLog -> "Trip & fuel"
        Settings -> "Settings"
        FindData -> "Find truck data"
        AllData -> "Truck data"
        Towing -> "Towing"
        Upkeep -> "Upkeep"
        Map -> "Trips on the map"
        Maps -> "Maps"
        Recordings -> "Recordings"
        Laptop -> "Laptop"
        Xbox -> "Xbox"
        RemoteStart -> "Remote start"
        Theater, TheaterTitle, TheaterViewer, TheaterSettings -> "Theater"
    }

    fun subtitle(s: TruckSettings): String = when (this) {
        Main -> "${s.truck} · Crew Cab · 8 ft bed"
        Climate -> "The truck's own climate buttons"
        Quick -> "What you change most"
        Style -> "Layout, bar and colors"
        Apps -> "Everything on the stereo"
        OpenApps -> "The apps you have open"
        Claude -> "Ask anything; the bridge"
        Gauges -> "${s.truck} · Crew Cab · 8 ft bed"
        Truck, Truck3D -> "Doors, tires, lights and drive"
        Codes -> "What the check engine light means"
        Trip, TripLog -> "US gallons and miles"
        Settings -> "Hearth Truck"
        FindData -> "Where this screen gets your truck's readings"
        AllData -> "Everything the truck tells, live, and where from"
        FirstStart -> "First start"
        Towing -> "Trailers and how the truck is coping"
        Upkeep -> "Reminders by miles"
        Map -> "Where you went and where you parked"
        Maps -> "Google Maps or Apple Maps, beside your gauges"
        Recordings -> "Any readings, over a drive"
        Laptop -> "Your laptop's screen, from the console"
        Xbox -> "Through the Elgato, from the laptop"
        Home -> "Home screen for the head unit"
        RemoteStart -> "Start the truck from your phone"
        Theater, TheaterTitle, TheaterViewer, TheaterSettings -> "Your video sites"
    }
}

/** The flame tile (the app's mark). */
@Composable
fun FlameTile(size: Int) {
    val l = LocalLook.current
    Box(Modifier.size(size.dp).clip(RoundedCornerShape((size * 0.3).dp)).background(l.ember), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size((size * 0.5).dp)) {
            val w = this.size.width; val h = this.size.height
            val p = Path().apply {
                moveTo(w * 0.5f, 0f)
                cubicTo(w * 0.57f, h * 0.22f, w * 0.93f, h * 0.33f, w * 0.93f, h * 0.61f)
                cubicTo(w * 0.93f, h * 0.84f, w * 0.72f, h, w * 0.5f, h)
                cubicTo(w * 0.28f, h, w * 0.07f, h * 0.84f, w * 0.07f, h * 0.61f)
                cubicTo(w * 0.07f, h * 0.44f, w * 0.21f, h * 0.33f, w * 0.29f, h * 0.22f)
                cubicTo(w * 0.29f, h * 0.39f, w * 0.36f, h * 0.44f, w * 0.43f, h * 0.44f)
                cubicTo(w * 0.43f, h * 0.28f, w * 0.43f, h * 0.11f, w * 0.5f, 0f)
                close()
            }
            drawPath(p, l.ink)
        }
    }
}

/** The bottom tabs' little pictures. */
@Composable
fun TabIcon(p: Page, color: Color) {
    Canvas(Modifier.size(22.dp)) {
        val s = size.width / 24f
        val st = Stroke(2f * s, cap = StrokeCap.Round)
        fun o(x: Float, y: Float) = Offset(x * s, y * s)
        when (p) {
            Page.Gauges -> {
                drawArc(color, 180f, 180f, false, topLeft = o(4f, 8f), size = androidx.compose.ui.geometry.Size(16f * s, 16f * s), style = st)
                drawLine(color, o(12f, 16f), o(16f, 11f), 2f * s, StrokeCap.Round)
            }
            Page.Truck -> {
                drawPath(Path().apply { moveTo(2f * s, 15f * s); lineTo(22f * s, 15f * s); lineTo(22f * s, 12f * s); lineTo(19f * s, 11f * s); lineTo(16f * s, 6f * s); lineTo(9f * s, 6f * s); lineTo(6f * s, 11f * s); lineTo(3f * s, 12f * s); close() }, color, style = st)
                drawCircle(color, 2f * s, o(7f, 16f), style = st); drawCircle(color, 2f * s, o(17f, 16f), style = st)
            }
            Page.Codes -> {
                drawPath(Path().apply { moveTo(12f * s, 3f * s); lineTo(21f * s, 19f * s); lineTo(3f * s, 19f * s); close() }, color, style = st)
                drawLine(color, o(12f, 10f), o(12f, 14f), 2f * s, StrokeCap.Round); drawCircle(color, 1f * s, o(12f, 17f))
            }
            Page.Trip -> {
                drawPath(Path().apply { moveTo(5f * s, 20f * s); lineTo(5f * s, 6f * s); quadraticTo(5f * s, 4f * s, 7f * s, 4f * s); lineTo(13f * s, 4f * s); quadraticTo(15f * s, 4f * s, 15f * s, 6f * s); lineTo(15f * s, 20f * s) }, color, style = st)
                drawLine(color, o(3f, 20f), o(17f, 20f), 2f * s, StrokeCap.Round)
                drawPath(Path().apply { moveTo(15f * s, 9f * s); lineTo(19f * s, 11f * s); lineTo(19f * s, 16f * s); quadraticTo(20f * s, 17.5f * s, 21f * s, 16f * s); lineTo(21f * s, 8f * s); lineTo(18f * s, 5f * s) }, color, style = st)
            }
            Page.Maps -> {
                drawPath(Path().apply { moveTo(12f * s, 21f * s); quadraticTo(5f * s, 13f * s, 5f * s, 9f * s); quadraticTo(5f * s, 3f * s, 12f * s, 3f * s); quadraticTo(19f * s, 3f * s, 19f * s, 9f * s); quadraticTo(19f * s, 13f * s, 12f * s, 21f * s); close() }, color, style = st)
                drawCircle(color, 2.5f * s, o(12f, 9f), style = st)
            }
            else -> {
                drawCircle(color, 3f * s, o(12f, 12f), style = st)
                for (a in 0 until 8) {
                    val r = Math.toRadians(a * 45.0)
                    drawLine(color, o(12f + 6.5f * Math.cos(r).toFloat(), 12f + 6.5f * Math.sin(r).toFloat()), o(12f + 9.5f * Math.cos(r).toFloat(), 12f + 9.5f * Math.sin(r).toFloat()), 2f * s, StrokeCap.Round)
                }
            }
        }
    }
}
