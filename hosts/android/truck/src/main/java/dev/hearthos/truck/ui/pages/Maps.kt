package dev.hearthos.truck.ui.pages

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.MapsOverlay
import dev.hearthos.truck.ui.Card
import dev.hearthos.truck.ui.Cols
import dev.hearthos.truck.ui.Label
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.Pill
import dev.hearthos.truck.ui.Words
import kotlinx.coroutines.delay

/** The maps apps Hearth Truck can open beside itself. Apple Maps only runs on an iPhone, so it comes through CarPlay. */
object MapsApps {
    const val GOOGLE = "com.google.android.apps.maps"
    const val WAZE = "com.waze"
    /** The stereo's own CarPlay app (ZXW). */
    const val CARPLAY = "com.szchoiceway.zxwcarplayer"

    fun installed(context: Context, pkg: String): Boolean = context.packageManager.getLaunchIntentForPackage(pkg) != null

    /** Opens it in split screen beside Hearth Truck (the stereo's split screen), or full screen if it won't split. */
    fun open(context: Context, pkg: String, beside: Boolean): String? {
        val i = context.packageManager.getLaunchIntentForPackage(pkg) ?: return "It isn't on this stereo"
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (beside) i.addFlags(Intent.FLAG_ACTIVITY_LAUNCH_ADJACENT or Intent.FLAG_ACTIVITY_MULTIPLE_TASK)
        return try { context.startActivity(i); null } catch (e: ActivityNotFoundException) { "Couldn't open it: ${e.message}" }
    }

    fun store(context: Context, pkg: String) = runCatching {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=$pkg")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }.recoverCatching {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://play.google.com/store/apps/details?id=$pkg")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}

/** The Maps tab: Google Maps, Waze, or Apple Maps through CarPlay, beside the gauges; and the gauge strip over them. */
@Composable
fun MapsPage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val context = LocalContext.current
    var said by remember { mutableStateOf<String?>(null) }
    // checked live each time the page shows (installed, overlay allowed)
    var tick by remember { mutableStateOf(0) }
    LaunchedEffect(Unit) { while (true) { delay(3000); tick++ } }
    val strip by MapsOverlay.on.collectAsState()
    val canDraw = remember(tick) { Settings.canDrawOverlays(context) }
    dev.hearthos.truck.ui.FitPage(10) {
        // the next turn, from Google Maps' or Waze's own navigation notification (board 5)
        val turn by dev.hearthos.truck.data.NavListener.turn.collectAsState()
        val canRead = remember(tick) { dev.hearthos.truck.data.NavListener.allowed(context) }
        Card(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Label("Next turn")
                    when {
                        turn != null -> { Words(turn!!.what, 22.sp, weight = FontWeight.Medium); Label(listOf(turn!!.detail, turn!!.app).filter { it.isNotBlank() }.joinToString(" · "), l.soft, 13.sp) }
                        !canRead -> Label("Shows Google Maps' or Waze's next turn here and on the gauge strip. Needs Android's notification access for Hearth Truck (once); it only reads those two apps' navigation.", l.soft, 13.sp)
                        else -> Label("Start directions in Google Maps or Waze and the next turn shows here.", l.soft, 13.sp)
                    }
                }
                if (!canRead) Pill("Allow it", ember = true) { runCatching { context.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                else {
                    // full screen: the app giving directions, or Google Maps
                    val pkg = if (turn?.app == "Waze") MapsApps.WAZE else MapsApps.GOOGLE
                    val has = remember(tick, pkg) { MapsApps.installed(context, pkg) }
                    Pill("Full screen", enabled = has) { said = MapsApps.open(context, pkg, beside = false) }
                }
            }
        }
        // the three maps apps side by side (board 5)
        Cols(8) {
            listOf(
                Triple(MapsApps.GOOGLE, "Google Maps", "Beside my gauges"),
                Triple(MapsApps.CARPLAY, "Apple Maps", "Through CarPlay"),
                Triple(MapsApps.WAZE, "Waze", "Beside my gauges"),
            ).forEach { (pkg, name, about) ->
                val has = remember(tick) { MapsApps.installed(context, pkg) }
                Card(Modifier.weight(1f)) {
                    Words(name, 17.sp, weight = FontWeight.Medium)
                    Label(when { has -> about; pkg == MapsApps.CARPLAY -> "Connect your iPhone from the stereo's home screen"; else -> "Get it from Google Play" }, if (has) l.soft else l.warn, 13.sp)
                    when {
                        has -> Pill("Open", ember = pkg == MapsApps.GOOGLE) { said = MapsApps.open(context, pkg, beside = true) }
                        pkg == MapsApps.CARPLAY -> Pill("Open", enabled = false) {}
                        else -> Pill("Get it") { MapsApps.store(context, pkg) }
                    }
                }
            }
        }
        Card(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Words("Gauges over the map", 17.sp, weight = FontWeight.Medium)
                    Label(if (canDraw) "Speed, rpm and coolant floating over Maps or CarPlay; drag it where you want it" else "Needs Android's \"Display over other apps\" permission for Hearth Truck (once)", if (canDraw) l.soft else l.warn, 13.sp)
                }
                if (!canDraw) Pill("Allow it", ember = true) {
                    runCatching { context.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                } else Pill(if (strip) "On" else "Off", ember = strip) { if (strip) MapsOverlay.hide(context) else MapsOverlay.show(context) }
            }
        }
        said?.let { Label(it, l.warn, 13.sp) }
    }
}
