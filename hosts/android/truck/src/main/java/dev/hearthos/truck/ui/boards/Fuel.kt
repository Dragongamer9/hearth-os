package dev.hearthos.truck.ui.boards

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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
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
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.FuelSheet
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.FillUp
import dev.hearthos.truck.data.fuelButtonWords
import dev.hearthos.truck.data.otherPrice
import dev.hearthos.truck.data.tankSet
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.pages.ChipButton

/**
 * The one-tap "Fueling up" button every main screen has (the owner, Dec 11: "Probably needs to be a button on main
 * screen that I can click that tells it I'm fueling up"). Tap it at the pump; while fueling it says where the level
 * started, and a tap says Done fueling. `lines` 2 puts "tap when done" under it; `short` for narrow spots. Colors
 * default to the look's; a layout passes its own (Lanes' ink, Outrun's neon).
 */
@Composable
fun FuelUpButton(
    app: TruckApp,
    modifier: Modifier = Modifier,
    lines: Int = 1,
    short: Boolean = false,
    size: TextUnit = 23.sp,
    height: Dp = 60.dp,
    mono: Boolean = false,
    upper: Boolean = false,
    icon: Boolean = true,
    fg: Color? = null,
    edge: Color? = null,
    fill: Color? = null,
    activeFill: Color? = null,
    activeFg: Color? = null,
    radius: Dp = 20.dp,
) {
    val l = LocalLook.current
    val s by app.fueling.active.collectAsState()
    val on = s != null
    val (main, sub) = fuelButtonWords(s, short, { clock(it, "h:mm a") })
    val text = if (lines == 1 && on) "$main · Done" else main
    val color = if (on) (activeFg ?: fg ?: l.text) else (fg ?: l.text)
    val shape = RoundedCornerShape(radius)
    Row(
        modifier.height(height).clip(shape)
            .background(if (on) (activeFill ?: l.accent.copy(alpha = 0.28f)) else (fill ?: (l.fx?.glass ?: l.panel)))
            .border(if (on) 2.dp else 1.dp, edge ?: if (on) l.accent else (l.fx?.edge ?: l.line), shape)
            .clickable { app.fuelTap() }.padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (icon) Icon("pump", if (on) color else (fg ?: l.accent), (size.value * 1.5f).dp, 1.9f)
        Column {
            val fam = if (mono) FontFamily.Monospace else null
            Text(if (upper) text.uppercase() else text, color = color, fontSize = size, fontFamily = fam, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (lines >= 2 && sub != null) Text(if (upper) sub.uppercase() else sub, color = color.copy(alpha = 0.75f), fontSize = (size.value * 0.68f).sp, fontFamily = fam, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** What ended a fueling, in plain words. */
private fun endedBy(how: String): String = when (how) {
    "button" -> "you tapped Done fueling"
    "drove off" -> "the truck drove off"
    "settled" -> "the fuel level rose and settled"
    else -> "it was left open for hours"
}

/**
 * The sheet a finished fueling opens over every page: the fill-up it saved, with the price to add (the total or per
 * gallon, the other fills in); or, when the gallons couldn't be worked out, why, and a box to type them. Never a dead
 * end: Later / Not a fill-up close it, a failed save says why with Try again, a missing tank size links to Settings.
 */
@Composable
fun FuelSheetView(app: TruckApp, sheet: FuelSheet, openSettings: () -> Unit) { // openSettings opens Settings at the Tank row
    val l = LocalLook.current
    val d = sheet.done
    val s = d.session
    val tank = app.settings.value.collectAsState().value.tankGal
    var gal by remember(d.at) { mutableStateOf(d.gallons?.let { "%.1f".format(it) } ?: "") }
    var total by remember(d.at) { mutableStateOf("") }
    var each by remember(d.at) { mutableStateOf("") }
    var error by remember(d.at) { mutableStateOf(sheet.error) }
    val close = { app.fuelSheet.value = null }
    val gallons = gal.toDoubleOrNull()?.takeIf { it > 0 && it < 500 }
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.55f)).pointerInput(Unit) { detectTapGestures { } }, contentAlignment = Alignment.BottomCenter) {
        Column(
            Modifier.padding(start = 30.dp, end = 30.dp, bottom = 210.dp).fillMaxWidth().clip(RoundedCornerShape(34.dp)).background(l.bg).border(2.dp, l.accent.copy(alpha = 0.6f), RoundedCornerShape(34.dp)).padding(36.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Icon("pump", l.accent, 52.dp)
                Text(
                    when {
                        sheet.saved && d.gallons != null -> "Fill-up saved · %.1f gal".format(d.gallons)
                        d.gallons != null -> "Fill-up not saved yet · %.1f gal".format(d.gallons)
                        else -> "How many gallons?"
                    },
                    color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Medium,
                )
            }
            // where the numbers came from: the level before (live or the last saved, and when) and after
            val before = s.beforePct?.let { "%.0f%%".format(it) + if (s.beforeLive) " (read live)" else " (the last reading, ${s.beforeAt?.let { t -> clock(t, "h:mm a") } ?: "earlier"})" } ?: "no reading"
            val after = d.afterPct?.let { "%.0f%%".format(it) } ?: "no reading"
            Lab("Fuel level $before → $after · ended because ${endedBy(d.how)}", 24.sp)
            d.whyNoGallons?.let { Lab(it, 24.sp, l.warn) }
            // the tank the gallons come from (Settings › Your truck › Tank)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Lab(if (tankSet(tank)) "Worked out with your %.0f gal tank".format(tank) else "The tank size isn't set", 24.sp, if (tankSet(tank)) null else l.warn, Modifier.weight(1f, fill = false))
                ChipButton(if (tankSet(tank)) "Change the tank size" else "Set the tank size") { close(); openSettings() }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                val field = TextStyle(fontSize = 26.sp, color = l.text)
                val num = KeyboardOptions(keyboardType = KeyboardType.Decimal)
                if (!sheet.saved) OutlinedTextField(gal, { gal = it.take(6); if (each.isNotBlank()) total = otherPrice(each, it.toDoubleOrNull(), false) }, label = { Text("Gallons", fontSize = 18.sp) }, singleLine = true, textStyle = field, keyboardOptions = num, modifier = Modifier.width(250.dp))
                OutlinedTextField(total, { total = it.take(7); each = otherPrice(it, gallons, true) }, label = { Text("Total $", fontSize = 18.sp) }, singleLine = true, textStyle = field, keyboardOptions = num, modifier = Modifier.width(250.dp))
                OutlinedTextField(each, { each = it.take(6); total = otherPrice(it, gallons, false) }, label = { Text("Per gallon $", fontSize = 18.sp) }, singleLine = true, textStyle = field, keyboardOptions = num, modifier = Modifier.width(250.dp))
            }
            error?.let { Lab("$it. Nothing else was changed.", 24.sp, l.warn) }
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                val dollars = total.toDoubleOrNull()?.takeIf { it >= 0 }
                if (sheet.saved) {
                    ChipButton("Save the price", prime = true, enabled = dollars != null) {
                        app.logbook.setFillUpPrice(d.at, dollars!!).onSuccess { close() }.onFailure { error = "Couldn't save the price: ${it.message}" }
                    }
                    ChipButton("Later (Trip & fuel)") { close() }
                } else {
                    ChipButton(if (error != null) "Try again" else "Save the fill-up", prime = true, enabled = gallons != null && (total.isBlank() || dollars != null)) {
                        val f = FillUp(d.at, gallons!!, dollars ?: 0.0, s.odometerMi, place = s.place, button = true)
                        app.logbook.addFillUp(f).onSuccess { close() }.onFailure { error = "Couldn't save the fill-up: ${it.message}" }
                    }
                    ChipButton("Not a fill-up") { close() }
                }
            }
            if (!sheet.saved && gallons == null) Lab("Type the gallons the pump shows to save it.", 22.sp)
        }
    }
}
