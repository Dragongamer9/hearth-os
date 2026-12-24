package dev.hearthos.truck.ui.pages

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow

/**
 * Opening Settings at one row (the owner, Dec 12: "when I click on something it needs to take me to that setting, not
 * stay at the top of the page"). Every row something links to has a key here; Settings opens scrolled to it and lights
 * it for a moment. Every "open Settings for X" goes through [openSettings] (a test checks each caller's key is here and
 * on a row).
 */
object SettingsSpot {
    /** Every row (or section) a link can open, by key. */
    val KEYS = setOf(
        "tank", "truck-data", "internet", "style", "door-popup", "stock-bars", "stock-bars-restart", "warnings",
        "home-screen", "shizuku-boot", "shizuku-no-wifi", "stock-bars-back", "updates", "claude", "logs", "hide-bars", "night", "open-on-start", "bar-room", "obd-pause", "theater", "quick-switch",
        "look", "bluetooth", "devices", "follow-pc", "wallpaper", "text-size", "brightness", "permissions", "store", "apps", "clock", "accounts",
    )

    /** The row to open at (taken by the Settings page once it has scrolled there). */
    val target = MutableStateFlow<String?>(null)

    /** The row lit now (for a moment after opening at it). */
    val lit = MutableStateFlow<String?>(null)

    const val LIT_MS = 2600L
}

/** Opens Settings at a row (its key in SettingsSpot.KEYS); an unknown key opens Settings at the top and is logged. */
fun openSettings(go: (Page) -> Unit, key: String) {
    if (key !in SettingsSpot.KEYS) dev.hearthos.truck.data.TruckLog.log("settings link: no row $key")
    else SettingsSpot.target.value = key
    go(Page.Settings)
}

/** Where each keyed row is on the Settings page, and the page's own top (to scroll to a row). */
class SpotRows {
    val rows = mutableMapOf<String, LayoutCoordinates>()
    var top: LayoutCoordinates? = null
}

val LocalSpotRows = compositionLocalOf<SpotRows?> { null }

/** Marks a row of Settings with its key: a link can open Settings here, and it lights up for a moment when it does. */
@Composable
fun Modifier.spot(key: String): Modifier {
    val reg = LocalSpotRows.current ?: return this
    val l = LocalLook.current
    val lit by SettingsSpot.lit.collectAsState()
    val bg by animateColorAsState(if (lit == key) l.accent.copy(alpha = 0.22f) else Color.Transparent, tween(400), label = "spot")
    return this.onGloballyPositioned { reg.rows[key] = it }.clip(RoundedCornerShape(12.dp)).background(bg)
}

/** On the Settings page: scrolls to the row a link asked for (once it's laid out) and lights it. */
@Composable
fun ScrollToSpot(reg: SpotRows, scroll: ScrollState) {
    val target by SettingsSpot.target.collectAsState()
    val margin = with(LocalDensity.current) { 16.dp.toPx() }
    LaunchedEffect(target) {
        val key = target ?: return@LaunchedEffect
        var tries = 0
        while (tries++ < 40) {
            val row = reg.rows[key]; val top = reg.top
            if (row != null && top != null && row.isAttached && top.isAttached) {
                val y = row.positionInRoot().y - top.positionInRoot().y + scroll.value - margin
                scroll.animateScrollTo(y.toInt().coerceIn(0, scroll.maxValue))
                break
            }
            delay(50)
        }
        SettingsSpot.target.value = null
        SettingsSpot.lit.value = key
        delay(SettingsSpot.LIT_MS)
        if (SettingsSpot.lit.value == key) SettingsSpot.lit.value = null
    }
}
