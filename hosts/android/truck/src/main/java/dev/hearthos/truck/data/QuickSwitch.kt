package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONObject
import java.io.File
import kotlin.math.atan2
import kotlin.math.hypot

/*
 * Switch between Stereo, Maps and Music (docs/mockups/hearth-truck-quick-switch; the owner, Dec 12, 10:22 am: "A, B,
 * and C i like make a switch for them in setting"). Three ways, each its own switch in Settings › Look, on together if
 * he likes:
 *   A  a three-way switch on our bar (every bar style), the one showing lit;
 *   B  big pages with the next and last one peeking in, three named tabs, Expand, pull tabs over a full-screen app;
 *   C  one Swap key: a tap flips back to the last one, holding brings up three wedges.
 * Without Shizuku, Stereo and Maps can't sit inside the card: they open full screen (our bar stays), Music still plays
 * in the card. Idea for later (not built): the steering wheel's star / Source key doing what Swap does.
 */

/** The three, in the card's order (Stock stereo right before Maps; the owner, Dec 12). `card` is the Drive card's id. */
enum class QApp(val card: String, val label: String, val icon: String, val long: String) {
    Stereo("stock", "Stereo", "radio", "Stock stereo"),
    Maps("maps", "Maps", "map", "Maps"),
    Music("music", "Music", "music", "Music");

    companion object {
        fun of(id: String?): QApp? = entries.firstOrNull { it.card == id || it.name.equals(id, true) }
        fun at(i: Int): QApp = entries[i.coerceIn(0, entries.size - 1)]
    }
}

/** Which of the three ways are on (Settings › Look): A on when it comes, B and C off (the board recommends A). */
data class QuickOpts(val bar: Boolean = true, val pages: Boolean = false, val swap: Boolean = false) {
    companion object {
        val OFF = QuickOpts(bar = false, pages = false, swap = false)
        fun of(s: TruckSettings) = QuickOpts(s.quickBar, s.quickPages, s.quickSwap)

        /** CI's pictures (debug builds, --es quick a,b,c): which to show, never saved. */
        fun parse(v: String): QuickOpts {
            val k = v.lowercase().split(',', ' ', '+').map { it.trim() }
            return QuickOpts("a" in k, "b" in k, "c" in k)
        }
    }
}

/** Where a pick goes: the Drive screen's top card, or the app itself full screen (our bar stays over it). */
enum class QRoute { Card, FullScreen }

/**
 * Where a tap on Stereo, Maps or Music goes. In Hearth Truck with the top card (the Drive layout): into the card, except
 * Stereo and Maps without Shizuku (they can't sit inside it, so they open full screen). Over another app, or a layout
 * with no top card: full screen.
 */
fun quickRoute(target: QApp, inHearthTruck: Boolean, hasCard: Boolean, shizuku: Boolean): QRoute = when {
    !inHearthTruck || !hasCard -> QRoute.FullScreen
    target == QApp.Music || shizuku -> QRoute.Card
    else -> QRoute.FullScreen
}

/** Whether a pick of this one opens it full screen only (Stereo and Maps without Shizuku: the "opens full screen" mark). */
fun opensFullOnly(a: QApp, shizuku: Boolean): Boolean = a != QApp.Music && !shizuku

/**
 * Where Swap's tap goes (and what the key says): back to the last one used, like a channel flip; with no last one yet,
 * Maps (or Stereo when Maps is the one showing).
 */
fun flipTarget(current: QApp?, last: QApp?): QApp = when {
    last != null && last != current -> last
    current == QApp.Maps -> QApp.Stereo
    else -> QApp.Maps
}

/** The one before and the one after (the card's peeks, the pull tabs over a full-screen app); null at the ends. */
fun neighbors(a: QApp?): Pair<QApp?, QApp?> {
    if (a == null) return null to null
    val i = a.ordinal
    return QApp.entries.getOrNull(i - 1) to QApp.entries.getOrNull(i + 1)
}

/** Which of the three a package in front is (the maps app, the factory Chevy screen, the player playing), or null. */
fun frontOf(pkg: String, mapsPkg: String, musicPkg: String?): QApp? = when {
    pkg == mapsPkg -> QApp.Maps
    FACTORY_SCREEN.any { it.substringBefore("/") == pkg } -> QApp.Stereo
    musicPkg != null && pkg == musicPkg -> QApp.Music
    else -> null
}

/**
 * Swap held: which wedge a finger is on. The three wedges fan out above the hub (Stereo on the left, Maps up, Music on
 * the right), each 60°; dx, dy from the hub with y down; between the hub's edge and a little past the wedges' edge.
 */
fun wedgeAt(dx: Float, dy: Float, inner: Float, outer: Float): QApp? {
    val d = hypot(dx, dy)
    if (d < inner || d > outer * 1.15f) return null
    val deg = Math.toDegrees(atan2(-dy.toDouble(), dx.toDouble()))
    return when {
        deg < -10.0 || deg > 190.0 -> null
        deg >= 120.0 -> QApp.Stereo
        deg >= 60.0 -> QApp.Maps
        else -> QApp.Music
    }
}

/**
 * The one showing and the one before it, kept in `quick-switch.json` the safe way (SafeFile), so Swap flips back to the
 * right one after a restart. Only what he picked or swiped to is written (never a setting; settings stay his).
 */
class QuickMemory(dir: File) {
    private val safe = SafeFile(File(dir, "quick-switch.json"))
    val current = MutableStateFlow<QApp?>(null)
    val last = MutableStateFlow<QApp?>(null)

    init {
        (safe.load() as? SafeFile.Loaded.Good)?.json?.let { j ->
            current.value = QApp.of(j.optString("current", ""))
            last.value = QApp.of(j.optString("last", ""))
        }
    }

    /** It's showing now: the one that was showing becomes the last one (and both are saved). */
    fun shown(a: QApp) {
        val now = current.value
        if (a == now) return
        if (now != null) last.value = now
        current.value = a
        safe.save(JSONObject().put("current", a.card).put("last", last.value?.card ?: JSONObject.NULL))
    }

    /** Where Swap goes now. */
    fun flip(): QApp = flipTarget(current.value, last.value)
}

/** The quick switch while the app runs: what the card shows, what's full screen, Expand, the wedges. */
object QuickSwitch {
    /** The Drive card's page now (null when the Drive screen isn't up). */
    val card = MutableStateFlow<QApp?>(null)
    /** Asked of the Drive card (a bar key, a tab, a peek, a wedge): go to this one. The Long makes each ask new. */
    val cardAsk = MutableStateFlow<Pair<QApp, Long>?>(null)
    /** The one Hearth Truck last brought up full screen (cleared by Home, Back to Hearth Truck, Apps). */
    val front = MutableStateFlow<QApp?>(null)
    /** B's Expand: the three as full pages with a slim gauge strip on top. */
    val expanded = MutableStateFlow(false)
    /** Swap held in Hearth Truck: the wedges are up; `finger` is where the finger is (root pixels), null when lifted. */
    val wedges = MutableStateFlow(false)
    val finger = MutableStateFlow<Pair<Float, Float>?>(null)

    /** Settings › Look opens at the quick switch's section (Settings' row › Change; CI's picture of it). */
    val lookAt = MutableStateFlow(false)

    /** CI's pictures (debug builds): the ways to show, Shizuku as running, the wedges open, the one in front. */
    @Volatile var demo: QuickOpts? = null
    @Volatile var demoShizuku: Boolean? = null
    @Volatile var demoHover: QApp? = null

    fun opts(s: TruckSettings): QuickOpts = demo ?: QuickOpts.of(s)

    fun askCard(a: QApp) { cardAsk.value = a to System.nanoTime() }
}
