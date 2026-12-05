package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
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
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.FlameTile
import dev.hearthos.truck.ui.LOOKS
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words

/** First start: the truck, its paint, where readings come from, a look. Nothing is saved until each choice is made. */
@Composable
fun FirstStartPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val s by app.settings.value.collectAsState()
    val found by app.canFound.collectAsState()
    val link by app.obd.state.collectAsState()
    val r by TruckData.readings.collectAsState()
    var step by remember { mutableStateOf(0) }
    var failed by remember { mutableStateOf<String?>(null) }
    val steps = 4
    fun save(f: dev.hearthos.truck.data.TruckSettings.() -> dev.hearthos.truck.data.TruckSettings) {
        failed = if (app.settings.change(f)) null else "Couldn't save that: ${app.settings.problem ?: "the settings file couldn't be written"}."
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(top = 24.dp), verticalArrangement = Arrangement.spacedBy(14.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        FlameTile(72)
        Words(listOf("Welcome to Hearth Truck", "Your truck", "Truck data", "Pick a look")[step], 26.sp, weight = FontWeight.SemiBold)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            repeat(steps) { i -> Box(Modifier.size(if (i == step) 22.dp else 8.dp, 8.dp).clip(RoundedCornerShape(99.dp)).background(if (i <= step) l.ember else l.panel3)) }
        }
        when (step) {
            0 -> Card(Modifier.fillMaxWidth()) {
                Words("Gauges, doors, tires, trouble codes and trips for your truck, on this screen.", 16.sp)
                Label("It reads the truck through the CAN box that came with the screen, or a Bluetooth OBD-II adapter if the box is locked.", l.soft, 14.sp)
            }
            1 -> Card(Modifier.fillMaxWidth()) {
                Pair2("Truck", s.truck)
                Pair2("Cab and bed", s.cabBed)
                Pair2("Engine", s.engine)
                Label("Paint", modifier = Modifier.padding(top = 8.dp))
                Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    PAINTS.forEach { (_, hex) ->
                        val on = hex.equals(s.paint, true)
                        Box(Modifier.size(38.dp).clip(RoundedCornerShape(99.dp)).background(Color(android.graphics.Color.parseColor(hex)))
                            .border(if (on) 3.dp else 1.dp, if (on) l.ember else l.line, RoundedCornerShape(99.dp)).clickable { save { copy(paint = hex) } })
                    }
                }
                Label(PAINTS.firstOrNull { it.second.equals(s.paint, true) }?.first ?: "", l.soft)
            }
            2 -> Card(Modifier.fillMaxWidth()) {
                Pair2("CAN box", found?.words ?: "Looking…", if (found?.reachable == true) l.good else l.warn)
                Pair2("OBD-II adapter", link.words)
                Pair2("Readings so far", if (r.hasAnything) "Coming in" else "None yet", if (r.hasAnything) l.good else l.muted)
                Label("You can do this later in Settings › Find truck data.", l.soft, 13.sp)
                Pill("Set it up now") { save { copy(setupDone = true) }; go(Page.FindData) }
            }
            else -> Card(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    LOOKS.chunked(3).forEach { row ->
                        Cols(8) {
                            row.forEach { lk ->
                                val on = lk.id == s.look
                                Column(Modifier.weight(1f).clip(RoundedCornerShape(10.dp)).background(lk.panel).border(if (on) 2.dp else 1.dp, if (on) lk.ember else lk.line, RoundedCornerShape(10.dp)).clickable { save { copy(look = lk.id) } }.padding(10.dp)) {
                                    Box(Modifier.fillMaxWidth().height(18.dp).clip(RoundedCornerShape(4.dp)).background(lk.ember))
                                    Words(lk.label, 13.sp, lk.text, modifier = Modifier.padding(top = 6.dp))
                                }
                            }
                            repeat(3 - row.size) { Box(Modifier.weight(1f)) }
                        }
                    }
                }
            }
        }
        failed?.let { Label(it, l.danger, 13.sp) }
        Cols {
            Pill("Back", enabled = step > 0, modifier = Modifier.weight(1f)) { step-- }
            Pill(if (step == steps - 1) "Done" else "Next", ember = true, modifier = Modifier.weight(1f)) {
                if (step < steps - 1) step++ else { save { copy(setupDone = true) }; if (failed == null) go(Page.Gauges) }
            }
        }
    }
}
