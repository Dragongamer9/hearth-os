package dev.hearthos.truck

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.border
import dev.hearthos.truck.ui.futureBackground
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.Chip
import dev.hearthos.truck.ui.FlameTile
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.TabIcon
import dev.hearthos.truck.ui.lookFor
import dev.hearthos.truck.ui.pages.CodesPage
import dev.hearthos.truck.ui.pages.FindDataPage
import dev.hearthos.truck.ui.pages.FirstStartPage
import dev.hearthos.truck.ui.pages.GaugesPage
import dev.hearthos.truck.ui.pages.HomePage
import dev.hearthos.truck.ui.pages.LaptopPage
import dev.hearthos.truck.ui.pages.MapPage
import dev.hearthos.truck.ui.pages.RecordingsPage
import dev.hearthos.truck.ui.pages.RemoteStartPage
import dev.hearthos.truck.ui.pages.SettingsPage
import dev.hearthos.truck.ui.pages.TowingPage
import dev.hearthos.truck.ui.pages.TripPage
import dev.hearthos.truck.ui.pages.TruckPage
import dev.hearthos.truck.ui.pages.UpkeepPage
import dev.hearthos.truck.ui.pages.XboxPage
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val app = application as TruckApp
        // A page to open on (CI's pictures, the home screen's tiles): ?screen=gauges, &look=cabin.
        val start = intent.getStringExtra("screen")?.let { s -> Page.entries.firstOrNull { it.name.equals(s, true) } }
        val lookOverride = intent.getStringExtra("look")
        setContent { HearthTruck(app, start, lookOverride) }
    }
}

/** The pages along the bottom (the rest open from them). */
val TABS = listOf(Page.Gauges, Page.Truck, Page.Codes, Page.Trip, Page.Maps, Page.Settings)

@Composable
fun HearthTruck(app: TruckApp, start: Page?, lookOverride: String?) {
    val settings by app.settings.value.collectAsState()
    val look = lookFor(lookOverride ?: settings.look)
    var page by remember { mutableStateOf(start ?: if (settings.setupDone) Page.Gauges else Page.FirstStart) }
    val readings by TruckData.readings.collectAsState()
    val go: (Page) -> Unit = { page = it }
    // A page under a tab goes back to it (Back, or the arrow at the top); the tabs themselves leave the app as usual.
    val back: Page? = if (page in TABS || page == Page.FirstStart || page == Page.Home) null else page.tab ?: Page.Settings
    BackHandler(enabled = back != null) { back?.let { page = it } }
    CompositionLocalProvider(LocalLook provides look) {
        Column((if (look.fx != null) Modifier.fillMaxSize().futureBackground(look.fx) else Modifier.fillMaxSize().background(look.bg)).systemBarsPadding()) {
            // The top: the flame, the page's name and what it's about, where the truck's data comes from, the time.
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (back != null) {
                    Text("‹", color = look.text, fontSize = 34.sp, modifier = Modifier.clickable { page = back }.padding(end = 14.dp))
                }
                FlameTile(30)
                Spacer(Modifier.width(10.dp))
                Column(Modifier.weight(1f)) {
                    Text(page.title(settings), color = look.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                    Text(page.subtitle(settings), color = look.muted, fontSize = 12.sp)
                }
                if (page in TABS || page == Page.Towing) {
                    val src = readings.from.values.firstOrNull()
                    Chip(if (src != null) "● Truck data: ${src.words}" else "● No truck data yet", if (src != null) look.good else look.warn)
                    Spacer(Modifier.width(10.dp))
                }
                Text(SimpleDateFormat("h:mm", Locale.US).format(Date()), color = look.soft, fontSize = 14.sp)
            }
            Box(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 16.dp)) {
                when (page) {
                    Page.Gauges -> GaugesPage(app, go)
                    Page.Truck -> TruckPage(app, go)
                    Page.Codes -> CodesPage(app, go)
                    Page.Trip -> TripPage(app, go)
                    Page.Settings -> SettingsPage(app, go)
                    Page.FindData -> FindDataPage(app, go)
                    Page.FirstStart -> FirstStartPage(app, go)
                    Page.Towing -> TowingPage(app, go)
                    Page.Upkeep -> UpkeepPage(app, go)
                    Page.Map -> MapPage(app, go)
                    Page.Maps -> dev.hearthos.truck.ui.pages.MapsPage(app, go)
                    Page.Recordings -> RecordingsPage(app, go)
                    Page.Laptop -> LaptopPage(app, go)
                    Page.Xbox -> XboxPage(app, go)
                    Page.Home -> HomePage(app, go)
                    Page.RemoteStart -> RemoteStartPage(app, go)
                }
            }
            if (page.showsTabs) {
                val dock = if (look.fx != null) Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp).clip(RoundedCornerShape(look.radius.dp)).background(look.fx.glass).border(1.dp, look.fx.edge, RoundedCornerShape(look.radius.dp)).padding(horizontal = 12.dp, vertical = 10.dp)
                    else Modifier.fillMaxWidth().background(look.bg2).padding(horizontal = 12.dp, vertical = 10.dp)
                Row(dock, horizontalArrangement = Arrangement.SpaceAround) {
                    for (t in TABS) {
                        val on = t == page || t == page.tab
                        Column(
                            // every tab gets an equal share of the bar, so all six fit a narrow screen too (red flag 16)
                            Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(if (on) look.ember.copy(alpha = 0.14f) else Color.Transparent).clickable { page = t }.padding(horizontal = 4.dp, vertical = 6.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            TabIcon(t, if (on) look.flame else look.muted)
                            Spacer(Modifier.height(4.dp))
                            Text(t.tabName, color = if (on) look.flame else look.muted, fontSize = 12.sp, maxLines = 1, softWrap = false, overflow = androidx.compose.ui.text.style.TextOverflow.Visible)
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun Dot(color: Color) = Box(Modifier.size(10.dp).clip(RoundedCornerShape(99.dp)).background(color))
