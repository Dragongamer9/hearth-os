package dev.hearthos.truck.ui.boards

import android.widget.Toast
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import dev.hearthos.truck.data.StereoApp
import dev.hearthos.truck.data.StereoNav
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.mix
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The stock stereo's home screen as it is now: the launcher, or why there's none (checked live when shown). */
data class StockNow(val app: StereoApp?, val why: String?, val looked: Boolean)

@Composable
fun rememberStock(): StockNow {
    val ctx = LocalContext.current
    var now by remember { mutableStateOf(StockNow(null, null, false)) }
    LaunchedEffect(Unit) { val (a, w) = withContext(Dispatchers.IO) { StereoNav.stockHome(ctx) }; now = StockNow(a, w, true) }
    return now
}

/** Opens the stock stereo (its own launcher); a toast says why when it can't. */
fun openStock(ctx: android.content.Context, s: StockNow) {
    val words = when {
        s.app != null -> StereoNav.openHome(ctx, s.app)
        !s.looked -> "Still looking for the stereo's own home screen…"
        else -> s.why ?: "The stereo's own home screen wasn't found."
    }
    if (words != null) Toast.makeText(ctx, words, Toast.LENGTH_LONG).show()
}

/**
 * The Stock stereo card (in the home screen's slider, right after Maps; the owner, Dec 11): opens the stereo's own
 * launcher, which is how he gets back to the stock stereo screens with Hearth Truck as the home screen. Disabled, with
 * the reason, when the stereo's launcher isn't there.
 */
@Composable
fun StockStereoCard(modifier: Modifier = Modifier) {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s = rememberStock()
    val icon by androidx.compose.runtime.produceState<ImageBitmap?>(null, s.app) {
        value = s.app?.let { a -> withContext(Dispatchers.IO) { runCatching { StereoNav.icon(ctx, a)?.toBitmap(192, 192)?.asImageBitmap() }.getOrNull() } }
    }
    val ok = s.app != null
    Box(
        modifier.background(Brush.linearGradient(listOf(mix(l.bg, l.accent, 0.10f), mix(l.bg, Color.Black, 0.25f))))
            .clickable(enabled = ok) { openStock(ctx, s) }.padding(48.dp),
    ) {
        Column(Modifier.align(Alignment.CenterStart)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(150.dp).clip(RoundedCornerShape(34.dp)).background(mix(l.bg, l.text, 0.08f)), contentAlignment = Alignment.Center) {
                    icon?.let { Image(it, null, Modifier.size(120.dp)) } ?: dev.hearthos.truck.ui.Icon("home", if (ok) l.accent else l.muted, 80.dp)
                }
                Spacer(Modifier.width(36.dp))
                Column {
                    Text("Stock stereo", color = if (ok) l.text else l.muted, fontSize = 54.sp)
                    Lab(
                        when {
                            !s.looked -> "Looking for the stereo's own home screen…"
                            ok -> "The stereo's own screens: its radio, settings and car pages (${s.app!!.label}). Home on the bar brings you back."
                            else -> s.why!!
                        },
                        24.sp,
                    )
                }
            }
            Spacer(Modifier.height(36.dp))
            dev.hearthos.truck.ui.pages.ChipButton(if (ok) "Open the stock stereo" else "Not available on this stereo", prime = ok, enabled = ok) { openStock(ctx, s) }
        }
    }
}

/**
 * The Stock stereo button over the map, for layouts with no slider (in the same place as the card). Greyed when the
 * stereo's launcher isn't there; tapping it then says why.
 */
@Composable
fun StockStereoButton(modifier: Modifier = Modifier, label: String = "Stock stereo") {
    val l = LocalLook.current
    val ctx = LocalContext.current
    val s = rememberStock()
    val ok = s.app != null
    val shape = RoundedCornerShape(20.dp)
    Box(
        modifier.height(56.dp).clip(shape).background(mix(l.bg, Color.Black, 0.2f).copy(alpha = 0.82f)).border(1.dp, l.fx?.edge ?: l.line, shape)
            .clickable { openStock(ctx, s) }.padding(horizontal = 26.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            dev.hearthos.truck.ui.Icon("home", if (ok) l.text else l.muted, 28.dp)
            Text(label, color = if (ok) l.text else l.muted, fontSize = 23.sp)
        }
    }
}
