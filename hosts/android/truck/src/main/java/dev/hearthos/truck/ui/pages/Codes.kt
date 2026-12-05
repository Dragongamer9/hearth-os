package dev.hearthos.truck.ui.pages

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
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
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.LinkState
import dev.hearthos.truck.data.Obd
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Chip
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pair2
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun CodesPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val codes by app.codes.collectAsState()
    val readAt by app.codesReadAt.collectAsState()
    val link by app.obd.state.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var asking by remember { mutableStateOf(false) }
    var said by remember { mutableStateOf<String?>(null) }
    val connected = link is LinkState.Reading
    val read: () -> Unit = {
        scope.launch {
            val got = app.obd.readCodes()
            if (got == null) said = "Couldn't read them: the OBD-II adapter isn't connected." else { app.codes.value = got; app.codesReadAt.value = System.currentTimeMillis(); said = null }
        }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Card(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Dot(when { codes == null -> l.muted; codes!!.isEmpty() -> l.good; else -> l.warn })
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Words(when { codes == null -> "Not read yet"; codes!!.isEmpty() -> "No trouble codes"; else -> "${codes!!.size} trouble code${if (codes!!.size == 1) "" else "s"}" }, 15.sp, weight = FontWeight.Medium)
                    Label(if (readAt == 0L) (if (connected) "Read them now" else "Codes need the OBD-II adapter (Settings › Find truck data)") else "Read ${((System.currentTimeMillis() - readAt) / 60000)} min ago")
                }
                Pill(if (codes == null) "Read codes" else "Read again", enabled = connected, onClick = read)
            }
            if (!connected) Label("Can't read codes yet: pair the OBD-II adapter in Find truck data.", l.warn)
            said?.let { Label(it, l.danger) }
        }
        codes.orEmpty().forEach { code ->
            val m = Obd.meaning(code)
            Card(Modifier.fillMaxWidth()) {
                Row {
                    Chip(code, l.warn)
                    Spacer(Modifier.width(12.dp))
                    Column { Words(m.what, 15.sp, weight = FontWeight.Medium); Label(m.about, l.soft, 13.sp) }
                }
                Pair2("How serious", m.serious, if (m.serious.contains("Serious")) l.danger else l.warn)
                Pair2("Safe to drive", m.safe)
                Pair2("Usual fix", m.fix)
            }
        }
        if (!codes.isNullOrEmpty()) {
            Cols {
                Pill("Copy for the shop", modifier = Modifier.weight(1f)) {
                    val text = codes!!.joinToString("\n") { c -> val m = Obd.meaning(c); "$c: ${m.what} (${m.fix})" }
                    (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Trouble codes", "2020 Silverado 2500 HD 6.6 gas\n$text"))
                    said = "Copied: paste it in a text or email to the shop."
                }
                Pill(if (asking) "Clear them: tap again" else "Clear codes…", enabled = connected, modifier = Modifier.weight(1f)) {
                    // Asks first: clearing turns the light off, but the fault comes back if it isn't fixed.
                    if (!asking) asking = true else {
                        asking = false
                        scope.launch {
                            val ok = withContext(Dispatchers.IO) { app.obd.clearCodes() }
                            if (ok) { app.codes.value = emptyList(); said = "Cleared. If the fault isn't fixed, the light comes back." } else said = "Couldn't clear them; the adapter didn't confirm."
                        }
                    }
                }
            }
            if (asking) Label("Only clear them after the fault is fixed: the codes are what the shop needs.", l.warn)
        }
    }
}
