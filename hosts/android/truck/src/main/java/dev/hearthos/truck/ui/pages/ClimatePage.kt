package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.data.ClimateKey
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.bar.repeatPress
import dev.hearthos.truck.ui.boards.GlowDot
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.TopStrip
import dev.hearthos.truck.ui.mix

/** Heat and cool, as the mockups draw the seats. */
val HEAT = Color(0xFFFF7A45)
val COOL = Color(0xFF5AB8FF)

/**
 * A climate button: lit (the look's light, its edge glowing) when it's on in the truck right now; dimmed when this
 * stereo can't press the truck's buttons (tapping it then says why).
 */
@Composable
fun ClimateBtn(name: String, icon: String?, lit: Boolean, works: Boolean, modifier: Modifier = Modifier, tone: Color? = null, size: Int = 22, onClick: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(26.dp)
    val on = tone ?: l.accent
    Column(
        modifier.alpha(if (works) 1f else 0.35f).clip(shape)
            .background(if (lit) Brush.linearGradient(listOf(on.copy(alpha = 0.22f), (l.fx?.rpmA ?: on).copy(alpha = 0.12f))) else androidx.compose.ui.graphics.SolidColor(l.fx?.glass ?: l.panel))
            .border(if (lit) 1.5.dp else 1.dp, if (lit) on.copy(alpha = 0.6f) else (l.fx?.edge ?: l.line), shape)
            .clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        if (icon != null) { Icon(icon, if (lit) on else l.text, 48.dp, 1.8f); Spacer(Modifier.height(8.dp)) }
        Text(name, color = if (lit) on else l.text, fontSize = size.sp, textAlign = TextAlign.Center, maxLines = 1)
    }
}

/** − or + beside a temperature or the fan (held: steps every 400 ms). */
@Composable
fun StepBtn(sign: String, works: Boolean, w: Dp = 100.dp, h: Dp = 100.dp, press: () -> Unit) {
    val l = LocalLook.current
    val shape = RoundedCornerShape(26.dp)
    Box(Modifier.size(w, h).alpha(if (works) 1f else 0.35f).clip(shape).background(l.fx?.glass ?: l.panel).border(1.dp, l.fx?.edge ?: l.line, shape).repeatPress(onPress = press), contentAlignment = Alignment.Center) {
        Text(sign, color = l.text, fontSize = 44.sp, fontWeight = FontWeight.Light)
    }
}

/** Board 3: the climate page (everything the stereo's climate page has), every button the truck's own. */
@Composable
fun ClimatePage(ctl: BarCtl, close: () -> Unit) {
    val l = LocalLook.current
    val r by TruckData.readings.collectAsState()
    val c = ctl.climate
    val works = ctl.climateWhyNot == null
    fun lit(k: ClimateKey) = ctl.lit(k)
    Column(Modifier.fillMaxSize()) {
        TopStrip(r, null, signals = false, outside = false)
        Column(
            Modifier.padding(horizontal = 16.dp).padding(top = 28.dp).fillMaxWidth().weight(1f).clip(RoundedCornerShape(40.dp)).background(l.fx?.glass ?: l.panel)
                .border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(40.dp)).verticalScroll(rememberScrollState()).padding(horizontal = 40.dp, vertical = 36.dp),
        ) {
            // Climate · live from the truck, the outside temperature; Power and close
            Row(verticalAlignment = Alignment.Top) {
                Column(Modifier.weight(1f)) {
                    Text("Climate", color = l.text, fontSize = 64.sp, fontWeight = FontWeight.Light)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        GlowDot(if (c != null) l.good else l.warn, 18.dp)
                        Spacer(Modifier.width(10.dp))
                        Lab(when {
                            !works -> "Can't press the truck's buttons from this stereo"
                            c == null -> "Waiting for the truck's climate"
                            else -> "Live from the truck" + (r.outsideF?.let { " · ${it.toInt()} °F outside" } ?: "")
                        }, 25.sp)
                    }
                }
                ClimateBtn(if (c == null) "--" else if (c.on) "On" else "Off", "power", lit(ClimateKey.Power), works, Modifier.size(120.dp, 110.dp)) { ctl.press(ClimateKey.Power) }
                Spacer(Modifier.width(16.dp))
                ClimateBtn("✕", null, false, true, Modifier.size(120.dp, 110.dp), size = 40, onClick = close)
            }
            Spacer(Modifier.height(36.dp))
            // the two temperatures with − and +, SYNC between them (Hearth Truck's own: the truck has none)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.SpaceBetween) {
                TempBlock("Driver", ctl.driver, works, { ctl.press(ClimateKey.DriverDown) }, { ctl.press(ClimateKey.DriverUp) })
                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.padding(bottom = 10.dp)) {
                    ClimateBtn("SYNC", "sync", ctl.sync, works, Modifier.size(200.dp, 120.dp), onClick = ctl.toggleSync)
                    Lab(if (ctl.sync) "Hearth Truck keeps them matched" else "Off", 17.sp)
                }
                TempBlock("Passenger", ctl.passenger, works, { ctl.press(ClimateKey.PassengerDown) }, { ctl.press(ClimateKey.PassengerUp) })
            }
            Spacer(Modifier.height(48.dp))
            Row4 {
                ClimateBtn("A/C", "snow", lit(ClimateKey.Ac), works, Modifier.weight(1f).height(140.dp)) { ctl.press(ClimateKey.Ac) }
                ClimateBtn("Recirculate", "recirc", lit(ClimateKey.Recirculate), works, Modifier.weight(1f).height(140.dp)) { ctl.press(ClimateKey.Recirculate) }
            }
            Spacer(Modifier.height(48.dp))
            Lab("Where the air goes · one at a time, as the truck shows it", 22.sp)
            Spacer(Modifier.height(16.dp))
            Row4 {
                dev.hearthos.truck.data.AirMode.entries.forEach { m ->
                    ClimateBtn(m.words, m.icon, ctl.airMode == m, works, Modifier.weight(1f).height(130.dp), size = if (m.words.length > 12) 19 else 22) { ctl.air(m) }
                }
            }
            Spacer(Modifier.height(48.dp))
            Lab("Fan")
            Spacer(Modifier.height(16.dp))
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                StepBtn("−", works, 110.dp, 110.dp) { ctl.press(ClimateKey.FanDown) }
                FanBars(c?.let { if (it.on) it.fan else null }, c?.fanMax ?: 8, Modifier.weight(1f).height(128.dp).padding(horizontal = 70.dp))
                Text(ctl.fan, color = l.text, fontSize = 80.sp, fontWeight = FontWeight.ExtraLight, modifier = Modifier.width(130.dp), textAlign = TextAlign.Center)
                StepBtn("+", works, 110.dp, 110.dp) { ctl.press(ClimateKey.FanUp) }
            }
            Spacer(Modifier.height(48.dp))
            Lab("Defrost")
            Spacer(Modifier.height(16.dp))
            Row4 {
                ClimateBtn("MAX defrost", "defrost", lit(ClimateKey.MaxDefrost), works, Modifier.weight(1f).height(130.dp)) { ctl.press(ClimateKey.MaxDefrost) }
                ClimateBtn("Rear defrost", "rdefrost", lit(ClimateKey.RearDefrost), works, Modifier.weight(1f).height(130.dp)) { ctl.press(ClimateKey.RearDefrost) }
            }
            Spacer(Modifier.height(30.dp))
            Lab(ctl.climateWhyNot ?: "Every button is the stereo's own climate button, sent to the truck the way the stereo sends it. Lit = on in the truck right now. Windshield is front defrost.", 21.sp)
        }
    }
}

@Composable
private fun Row4(content: @Composable RowScope.() -> Unit) =
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(20.dp), content = content)

@Composable
private fun TempBlock(name: String, value: String, works: Boolean, down: () -> Unit, up: () -> Unit) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Lab(name, 24.sp)
        Spacer(Modifier.height(10.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            StepBtn("−", works, press = down)
            Text(value, color = LocalLook.current.text, fontSize = 120.sp, fontWeight = FontWeight.ExtraLight, textAlign = TextAlign.Center, modifier = Modifier.width(220.dp), maxLines = 1)
            StepBtn("+", works, press = up)
        }
    }
}

/** The fan as steps of rising bars, lit up to its speed. */
@Composable
fun FanBars(fan: Int?, max: Int, modifier: Modifier = Modifier) {
    val l = LocalLook.current
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Bottom) {
        for (k in 1..max) {
            val on = fan != null && k <= fan
            Box(
                Modifier.weight(1f).fillMaxHeight(0.22f + 0.78f * k / max).clip(RoundedCornerShape(8.dp))
                    .background(if (on) Brush.verticalGradient(listOf(l.accent, l.fx?.glow ?: l.accent)) else androidx.compose.ui.graphics.SolidColor(l.soft.copy(alpha = 0.18f)))
            )
        }
    }
}
