package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.Dot
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkState
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** The 6-digit pairing code as shown: "123 456" (dots while it's coming). */
fun pairCodeWords(code: String): String {
    val c = code.filter { it.isDigit() }
    return if (c.length == 6) c.substring(0, 3) + " " + c.substring(3) else "··· ···"
}

/**
 * Hearth Stream on the truck (docs/HEARTH-STREAM.md, "The truck"): your PCs through this truck's Hearth Link, each
 * with Play (or Wake when it's off), and Pair a PC. Everything here is read live from Hearth Link every few seconds.
 */
@Composable
fun HearthStreamCard(go: (Page) -> Unit) {
    val l = LocalLook.current
    val ctx = LocalContext.current.applicationContext
    val state by HearthLink.state.collectAsState()
    val scope = rememberCoroutineScope()
    var pairing by remember { mutableStateOf(false) }
    var code by remember { mutableStateOf("") }
    var note by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(pairing) {
        while (true) {
            val s = withContext(Dispatchers.IO) { HearthLink.refresh(ctx) }
            if (pairing && s is LinkState.Running) {
                val ev = withContext(Dispatchers.IO) { HearthLink.call(ctx, "status", JSONObject(), 5_000) }
                    .optJSONObject("data")?.let { it.optJSONObject("pairEvent") ?: it.optJSONObject("event") }
                val text = ev?.optString("text").orEmpty()
                if (text.isNotBlank()) note = text
                if (text.contains("Paired")) { pairing = false; withContext(Dispatchers.IO) { HearthLink.call(ctx, "pair.close") } }
            }
            delay(if (pairing) 2000 else 4000)
        }
    }
    Card(Modifier.fillMaxWidth(), border = l.ember) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Dot(when (state) { is LinkState.Running -> l.good; is LinkState.Broken, LinkState.NotHere -> l.danger; else -> l.warn })
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Words("Hearth Stream", 18.sp, weight = FontWeight.Medium)
                Label("Your PCs on this screen, through Hearth Link: no PIN, at home or away", l.soft, 13.sp)
            }
        }
        when (val s = state) {
            LinkState.NotHere -> {
                Label("Hearth Link isn't in this copy of Hearth Truck (it needs Android 9 or newer and the full build). Get the latest in Settings › Updates.", l.warn, 14.sp)
                Pill("Open Updates") { openSettings(go, "updates") }
            }
            LinkState.Starting -> {
                Label("Hearth Link is starting on this screen…", l.soft, 14.sp)
                Pill("Check again") { scope.launch(Dispatchers.IO) { HearthLink.refresh(ctx) } }
            }
            is LinkState.Broken -> {
                Label(s.why, l.warn, 14.sp)
                Pill("Try again", ember = true) { scope.launch(Dispatchers.IO) { HearthLink.start(ctx); HearthLink.refresh(ctx) } }
            }
            is LinkState.Running -> {
                if (s.name.isNotBlank()) Label("This truck is \"${s.name}\" on Hearth Link.", l.muted, 13.sp)
                if (s.pcs.isEmpty()) Label("No PC is paired with this truck yet. Pair one below; then it's here, and PC Remote Play on your PCs shows Your truck.", l.soft, 14.sp)
                s.pcs.forEach { pc ->
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Dot(if (pc.online) l.good else l.muted)
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Words(pc.name, 16.sp, weight = FontWeight.Medium)
                            Label(if (pc.online) "On" else "Off or asleep: Wake sends it a wake-up (it takes about 15 seconds)", l.soft, 12.sp)
                        }
                        if (pc.online) Pill("Play", ember = true) { HearthLink.play(ctx, pc.id, pc.name) }
                        else Pill("Wake") {
                            note = "Waking ${pc.name}…"
                            scope.launch {
                                val r = withContext(Dispatchers.IO) { HearthLink.call(ctx, "peer.wake", JSONObject().put("id", pc.id), 30_000) }
                                note = if (r.optBoolean("ok")) "Wake sent to ${pc.name}: it shows as On in a moment." else r.optString("error").ifBlank { "${pc.name} couldn't be woken" }
                            }
                        }
                    }
                }
                if (pairing) {
                    Card(Modifier.fillMaxWidth(), border = l.ember) {
                        Words(pairCodeWords(code), 44.sp, l.ember, FontWeight.SemiBold)
                        Label("On your PC: Hearth Link › Add a device › type this code. It joins your devices, so every PC of yours can play here.", l.soft, 14.sp)
                        Pill("Stop pairing") { pairing = false; scope.launch(Dispatchers.IO) { HearthLink.call(ctx, "pair.close") } }
                    }
                } else Cols {
                    Pill("Pair a PC", modifier = Modifier.weight(1f)) {
                        code = ""; note = null; pairing = true
                        scope.launch {
                            val r = withContext(Dispatchers.IO) { HearthLink.call(ctx, "pair.open", JSONObject().put("mine", true), 15_000) }
                            val d = r.optJSONObject("data") ?: JSONObject()
                            code = d.optString("code").ifBlank { d.optString("lanCode") }.ifBlank { d.optJSONObject("pairing")?.optString("code").orEmpty() }
                            if (!r.optBoolean("ok")) { pairing = false; note = r.optString("error").ifBlank { "Pairing couldn't start. Try again." } }
                        }
                    }
                    Pill("Check again", modifier = Modifier.weight(1f)) { scope.launch(Dispatchers.IO) { HearthLink.refresh(ctx) } }
                }
            }
        }
        note?.let { Label(it, l.soft, 13.sp) }
        Label("Touch is the PC's mouse: tap to click, hold to right-click, two fingers to scroll; ⋯ at the top for the menu. A controller paired to this screen plays too.", l.muted, 12.sp)
    }
}
