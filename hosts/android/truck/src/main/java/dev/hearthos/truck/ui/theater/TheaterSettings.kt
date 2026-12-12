package dev.hearthos.truck.ui.theater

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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.theater.AdBlock
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TheaterSite
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.boards.BigSwitch
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.StripPill
import dev.hearthos.truck.ui.boards.TopStrip
import dev.hearthos.truck.ui.pages.ChipButton
import kotlinx.coroutines.delay

/** What turning Pause video while driving off does: the note first, once; after that, just off. Plain (tested). */
object DrivingSwitch {
    sealed class Step { data object TurnOn : Step(); data object AskFirst : Step(); data object TurnOff : Step() }
    fun tap(nowOn: Boolean, noteShown: Boolean): Step = when { !nowOn -> Step.TurnOn; !noteShown -> Step.AskFirst; else -> Step.TurnOff }
}

/**
 * Board 3b · Settings › Theater (its own section): Pause video while driving (on when it comes; the first time it's
 * turned off a plain note shows once, Turn off / Keep on, and his choice stands), the ad and pop-up blocker, your sites,
 * reading the sites again, Clear Continue, and your other devices (sites stay on this screen for now).
 */
@Composable
fun TheaterSettingsPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val data by app.theater.data.collectAsState()
    val catalogs by app.theater.catalogs.collectAsState()
    val reading by TheaterReads.reading.collectAsState()
    val r by dev.hearthos.truck.data.TruckData.readings.collectAsState()
    val note by TheaterNav.note.collectAsState()
    val problem by app.theater.problem.collectAsState()
    var failed by remember { mutableStateOf<String?>(null) }
    var sites by remember { mutableStateOf(false) }
    var site by remember { mutableStateOf<TheaterSite?>(null) }
    var clearing by remember { mutableStateOf(false) }
    var stopped by remember { mutableIntStateOf(AdBlock.todayCount()) }
    LaunchedEffect(Unit) { while (true) { stopped = AdBlock.todayCount(); delay(2000) } }
    fun set(f: TruckSettings.() -> TruckSettings) { failed = if (app.settings.change(f)) null else "Not saved: ${app.settings.problem ?: "the settings file couldn't be written"}. Your earlier settings are kept." }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize()) {
            TopStrip(r, { go(Page.Quick) }, signals = false, outside = false)
            Row(Modifier.padding(horizontal = 40.dp, vertical = 20.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
                StripPill(onClick = { dev.hearthos.truck.ui.pages.openSettings(go, "theater") }) { Icon("back", l.soft, 30.dp); Text("Settings", color = l.text, fontSize = 24.sp) }
                Text("Theater", color = l.text, fontSize = 64.sp, fontWeight = FontWeight.Light, modifier = Modifier.weight(1f))
                ChipButton("Open Theater ›", prime = true) { go(Page.Theater) }
            }
            Column(
                Modifier.padding(horizontal = 30.dp).fillMaxWidth().weight(1f).clip(RoundedCornerShape(40.dp)).background(l.fx?.glass ?: l.panel)
                    .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(40.dp)).verticalScroll(rememberScrollState()).padding(vertical = 10.dp),
            ) {
                (failed ?: problem)?.let { Lab(it, 22.sp, l.warn, Modifier.padding(horizontal = 34.dp, vertical = 16.dp)) }
                SRow("truck", "Pause video while driving", "Covers the picture while the truck moves; sound keeps playing. Uses the speed (CAN box, OBD or GPS) and the gear." + if (!s.theaterPauseWhileDriving) " Off: video plays while you drive." else "") {
                    BigSwitch(s.theaterPauseWhileDriving) {
                        when (DrivingSwitch.tap(s.theaterPauseWhileDriving, s.theaterDrivingNoteShown)) {
                            DrivingSwitch.Step.TurnOn -> set { copy(theaterPauseWhileDriving = true) }
                            DrivingSwitch.Step.AskFirst -> TheaterNav.note.value = true
                            DrivingSwitch.Step.TurnOff -> set { copy(theaterPauseWhileDriving = false) }
                        }
                    }
                }
                SRow("shield", "Ad and pop-up blocker", if (s.theaterAdBlock) "$stopped stopped today · ${if (AdBlock.ready) "the same list as Hearth TV" else "its list loads when a site opens"}" else "Off: websites show their ads and pop-ups (new windows are still never opened)") {
                    BigSwitch(s.theaterAdBlock) { v -> set { copy(theaterAdBlock = v) } }
                }
                SRow("apps", "Your sites", if (data.sites.isEmpty()) "None yet" else data.sites.joinToString(", ") { it.name }.take(90) + " · Refresh, edit, remove", tap = { sites = true }) {
                    Text("›", color = l.soft, fontSize = 34.sp)
                }
                val last = catalogs.values.maxOfOrNull { it.updated }
                SRow("update", "Read sites again", if (reading.isNotEmpty()) "Reading ${reading.size} site${if (reading.size == 1) "" else "s"}…" else "By itself every 6 hours when Theater opens" + (last?.takeIf { it > 0 }?.let { " · last ${whenWords(it)}" } ?: "")) {
                    ChipButton("Now", enabled = data.sites.isNotEmpty() && reading.isEmpty()) { data.sites.forEach { TheaterReads.refresh(app, it.id) } }
                }
                SRow("recents", "Clear Continue", if (data.continueList().isEmpty()) "Continue is empty" else "Takes ${data.continueList().size} titles out of Continue; Favorites stay") {
                    ChipButton("Clear…", enabled = data.continueList().isNotEmpty()) { clearing = true }
                }
                SRow("sync", "Your other devices", "Sites added here stay on this screen for now; sharing them with your PC and TV is a later idea.", last = true) {}
            }
            Spacer(Modifier.height(20.dp))
        }
        if (note) DrivingNote(
            keepOn = { TheaterNav.note.value = false; set { copy(theaterDrivingNoteShown = true) } },
            turnOff = { TheaterNav.note.value = false; set { copy(theaterDrivingNoteShown = true, theaterPauseWhileDriving = false) } },
        )
        if (clearing) Sheet({ clearing = false }, top = 600.dp) {
            Text("Clear Continue?", color = l.text, fontSize = 40.sp)
            Lab("Every title goes out of Continue. Your favorites stay.", 24.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                ActButton("Keep them", Modifier.weight(1f)) { clearing = false }
                ActButton("Clear", Modifier.weight(1f), prime = true) { app.theater.change { clearContinue() }; clearing = false }
            }
        }
        if (sites) Sheet({ sites = false }, top = 200.dp) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Your sites", color = l.text, fontSize = 40.sp, modifier = Modifier.weight(1f))
                ActButton("＋ Add a site", height = 64.dp, size = 22.sp) { sites = false; go(Page.Theater) }
            }
            if (data.sites.isEmpty()) Lab("No sites yet. Add one in Theater.", 24.sp)
            data.sites.forEach { x ->
                Row(Modifier.fillMaxWidth().clickable { site = x }.padding(vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) { Text(x.name, color = l.text, fontSize = 27.sp); Lab(listOfNotNull(x.shelf, catalogs[x.id]?.let { "${it.count} titles" }, if (x.hidden) "rows hidden" else null).joinToString(" · "), 21.sp) }
                    Text("›", color = l.soft, fontSize = 34.sp)
                }
            }
        }
        site?.let { x -> SiteOptionsSheet(app, go, x) { site = null } }
    }
}

/** A row of Settings › Theater: its icon, name, what it's doing now, and its control. */
@Composable
private fun SRow(icon: String, name: String, now: String, last: Boolean = false, tap: (() -> Unit)? = null, control: @Composable () -> Unit) {
    val l = LocalLook.current
    Column {
        Row(Modifier.fillMaxWidth().then(if (tap != null) Modifier.clickable(onClick = tap) else Modifier).padding(horizontal = 34.dp, vertical = 30.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, l.accent, 44.dp)
            Spacer(Modifier.width(26.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(name, color = l.text, fontSize = 29.sp, fontWeight = FontWeight.Medium)
                Lab(now, 21.sp)
            }
            Spacer(Modifier.width(20.dp))
            control()
        }
        if (!last) Box(Modifier.fillMaxWidth().height(1.dp).background(l.soft.copy(alpha = 0.12f)))
    }
}

/** The one-time note before Pause video while driving goes off (the owner, Dec 12: his choice stands). */
@Composable
fun DrivingNote(keepOn: () -> Unit, turnOff: () -> Unit) {
    val l = LocalLook.current
    Sheet(keepOn, top = 560.dp) {
        Text("Turn off Pause video while driving?", color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Medium)
        Text("Video on a screen the driver can see while the truck is moving is distracting, and it's against the law in most states. With this off, video will play while you drive.", color = l.soft, fontSize = 26.sp, lineHeight = 39.sp)
        Lab("This note shows once. Your choice is kept until you change it.", 22.sp, l.muted)
        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            ActButton("Turn off", Modifier.weight(1f), onClick = turnOff)
            ActButton("Keep on", Modifier.weight(1f), prime = true, onClick = keepOn)
        }
    }
}
