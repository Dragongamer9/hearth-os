package dev.hearthos.truck.ui.boards

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.Warning
import dev.hearthos.truck.data.NextTurn
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkState
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.warnings
import kotlin.math.roundToInt

/** One item of the warnings strip: its icon, its words, and whether it's good (null: not read yet, or just so). */
data class WarnItem(val icon: String, val text: String, val ok: Boolean?)

/** A one-tap tile: its icon, its name (and short name), the line under it, lit when it's live, what it does. */
data class TileItem(val icon: String, val title: String, val short: String, val sub: String, val hot: Boolean, val go: () -> Unit)

/** Everything a main screen shows, read live (never a saved guess; "not read yet" where it isn't known). */
data class Board(
    val r: Readings,
    val s: TruckSettings,
    val codes: List<String>?,
    val warnings: List<Warning>,
    val items: List<WarnItem>,
    /** All clear: true, something needs you: false, too little read to say: null. */
    val clear: Boolean?,
    val rangeMi: Int?,
    val tripMpg: Double?,
    val miToday: Double,
    val pcOn: String?,
    val trailer: String,
    val turn: NextTurn?,
    val tiles: List<TileItem>,
) {
    val tires: String get() = listOf(Wheel.FrontLeft, Wheel.FrontRight, Wheel.RearLeft, Wheel.RearRight).joinToString(" / ") { w -> r.tires[w]?.psi?.roundToInt()?.toString() ?: "--" }
    /** The short line of the strip: "All clear · no codes · doors shut · tires OK". */
    val line: String get() = (listOf(when (clear) { true -> "All clear"; false -> "${warnings.size + (codes?.size ?: 0)} to see"; null -> "Not read yet" }) + items.take(3).map { it.text.lowercase() }).joinToString(" · ")
}

fun n(v: Double?): String = v?.roundToInt()?.let { "%,d".format(it) } ?: "--"

/** Board data for the main screens (shared by every layout). */
@Composable
fun rememberBoard(app: TruckApp, go: (Page) -> Unit): Board {
    val ctx = LocalContext.current
    val theater by app.theater.data.collectAsState()
    val r by TruckData.readings.collectAsState()
    val s by app.settings.value.collectAsState()
    val codes by app.codes.collectAsState()
    val trailer by app.logbook.activeTrailer.collectAsState()
    val trips by app.logbook.trips.collectAsState()
    val fills by app.logbook.fillUps.collectAsState()
    val link by HearthLink.state.collectAsState()
    val turn by dev.hearthos.truck.data.NavListener.turn.collectAsState()
    val warns = warnings(r, s, trailer.isNotEmpty())
    val trip = app.meter.current()
    val lastFill = fills.maxOfOrNull { it.at } ?: 0L
    val mpg = dev.hearthos.truck.ui.pages.sum(trips.filter { it.start >= lastFill } + trip).mpg ?: dev.hearthos.truck.ui.pages.sum(trips).mpg
    val range = dev.hearthos.truck.data.rangeMiles(r.fuelPct, s.tankGal, mpg)
    val dayStart = java.util.Calendar.getInstance().apply { set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0) }.timeInMillis
    val today = dev.hearthos.truck.ui.pages.sum(trips.filter { it.start >= dayStart } + trip).miles
    val tiresLow = warns.any { it.key.startsWith("tire-") }
    val items = listOf(
        WarnItem("engine", when { codes == null -> "Codes --"; codes!!.isEmpty() -> "No codes"; else -> "${codes!!.size} code${if (codes!!.size == 1) "" else "s"}" }, codes?.isEmpty()),
        WarnItem("door", when { r.doors.isEmpty() && r.tailgateOpen == null -> "Doors --"; r.anyDoorOpen -> "Something's open"; else -> "Doors shut" }, if (r.doors.isEmpty() && r.tailgateOpen == null) null else !r.anyDoorOpen),
        WarnItem("tire", when { r.tires.isEmpty() -> "Tires --"; tiresLow -> "Tire low"; else -> "Tires OK" }, if (r.tires.isEmpty()) null else !tiresLow),
        WarnItem("oil", r.oilLifePct?.let { "Oil life ${it.roundToInt()}%" } ?: "Oil life --", r.oilLifePct?.let { it > 15 }),
        WarnItem("light", when (r.lowBeams) { true -> "Lights on"; false -> "Lights off"; null -> "Lights --" }, null),
    )
    val known = items.count { it.ok != null }
    val clear = when { warns.isNotEmpty() || items.any { it.ok == false } -> false; known == 0 -> null; else -> true }
    val pcs = (link as? LinkState.Running)?.pcs.orEmpty()
    val pcOn = pcs.firstOrNull { it.online }?.name
    val tiles = listOf(
        TileItem("stream", "Play a PC", "Play a PC", if (pcOn != null) "$pcOn on" else if (pcs.isEmpty()) "Pair a PC" else "PCs asleep", pcOn != null) {
            // one tap: the only PC that's on plays straight away; otherwise the list
            val on = pcs.filter { it.online }
            if (on.size == 1) HearthLink.play(ctx.applicationContext, on[0].id, on[0].name) else go(Page.Laptop)
        },
        TileItem("codes", "Trouble codes", "Codes", when { codes == null -> "Not read yet"; codes!!.isEmpty() -> "None"; else -> "${codes!!.size}" }, false) { go(Page.Codes) },
        TileItem("truck", "Your truck", "Your truck", "Doors, tires, lights", false) { go(Page.Truck) },
        TileItem("pump", "Trip & fuel", "Trip & fuel", mpg?.let { "%.1f mpg".format(it) } ?: "-- mpg", false) { go(Page.Trip) },
        TileItem("trailer", "Towing", "Towing", trailer.ifEmpty { "No trailer" }, false) { go(Page.Towing) },
        // Theater in Laptop & Xbox's place (the owner, Dec 12: "replace laptop and xbox with theater"); Laptop & Xbox stays in Apps
        TileItem("theater", "Theater", "Theater", theaterLine(theater.continueList().firstOrNull()?.item?.title), theater.continueList().isNotEmpty()) { go(Page.Theater) },
        TileItem("claude", "Talk to Claude", "Claude", if (s.bridge) "Bridge on" else "Bridge off", false) { go(Page.Claude) },
        TileItem("gear", "Quick settings", "Quick settings", "Look, bars, night…", false) { go(Page.Quick) },
    )
    return Board(r, s, codes, warns, items, clear, range, trip.mpg ?: mpg, today, pcOn, trailer, turn, tiles)
}

/** The Quick switches every main screen shows (the stereo's bars, darker at night, say warnings). */
fun switches(app: TruckApp, s: TruckSettings): List<Triple<String, String, Pair<Boolean, (Boolean) -> Unit>>> = listOf(
    Triple("hide", "Stereo's bars hidden", s.hideStereoBars to { v: Boolean -> app.settings.change { copy(hideStereoBars = v) }; Unit }),
    Triple("moon", "Darker at night", s.darkerAtNight to { v: Boolean -> app.settings.change { copy(darkerAtNight = v) }; Unit }),
    Triple("speak", "Say warnings", s.speakWarnings to { v: Boolean -> app.settings.change { copy(speakWarnings = v) }; Unit }),
)

/** Whether a next turn goes left (the arrow is drawn the other way round). */
fun NextTurn.left(): Boolean = Regex("(?i)\\bleft\\b").containsMatchIn("$what $detail")

/** A next turn's distance and road, split ("0.4 mi", "Turn right onto US-287 N"). */
fun NextTurn.parts(): Pair<String, String> {
    val all = "$what · $detail"
    val dist = Regex("""\d+(\.\d+)?\s?(mi|ft)\b""").find(all)?.value
    val road = listOf(what, detail).firstOrNull { !Regex("""^\s*\d+(\.\d+)?\s?(mi|ft)\b""").containsMatchIn(it) && it.isNotBlank() } ?: what
    return (dist ?: "") to road
}


/** The Theater tile's second line: Continue with the last show, or "Shows & sites". */
fun theaterLine(lastTitle: String?): String = lastTitle?.takeIf { it.isNotBlank() }?.let { "Continue: $it" } ?: "Shows & sites"
