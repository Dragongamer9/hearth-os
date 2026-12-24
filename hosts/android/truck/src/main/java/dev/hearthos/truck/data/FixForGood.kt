package dev.hearthos.truck.data

import dev.hearthos.truck.TruckApp

/**
 * Shizuku by itself and the stereo's bars off for good, in one tap (the owner, Dec 24: "The bottom bars keep showing up.
 * The open Shizuku … still shows up"). They're one problem: the stereo turns its own bars back on every time it starts,
 * and Hearth Truck can only turn them off again through Shizuku. Dec 19's fix needed two buttons found in Settings;
 * now, whenever Shizuku is running and either isn't set up yet, Hearth Truck offers both on its own screen. Nothing
 * changes without the tap (red flag 9); Settings still has each one on its own, and the way back.
 */
object FixForGood {
    /** What's still to do. `barsWhyNot`: why the bars can't be off for good yet (StockBars.forGoodWhyNot), or null. */
    data class Todo(val shizuku: Boolean, val bars: Boolean, val barsWhyNot: String?) {
        /** Something the button can do right now. */
        val any get() = shizuku || (bars && barsWhyNot == null)
    }

    fun todo(noWifiOn: Boolean, keyMade: Boolean, barsForGood: Boolean, barsWhyNot: String?): Todo =
        Todo(shizuku = !noWifiOn || !keyMade, bars = !barsForGood, barsWhyNot = barsWhyNot)

    /** The words on the offer, or null when there's nothing to offer (not first start, not without Shizuku). */
    fun offer(setupDone: Boolean, shizukuReady: Boolean, t: Todo): String? = when {
        !setupDone || !shizukuReady || !t.any -> null
        t.shizuku && t.bars && t.barsWhyNot == null -> "Shizuku is running. One tap makes it start by itself from now on (no Wi-Fi needed) and keeps the stereo's bottom bars off."
        t.shizuku -> "Shizuku is running. One tap makes it start by itself from now on, with no Wi-Fi."
        else -> "The stereo's own bottom bars come back at every start. One tap keeps them off."
    }

    const val BUTTON = "Fix it for good"

    /** What to say after: each part's real result, never "done" for one that didn't take. */
    fun said(shizuku: Pair<String, Boolean>?, bars: Pair<String, Boolean>?, barsWhyNot: String?): String {
        val bad = listOfNotNull(shizuku?.takeIf { !it.second }?.first, bars?.takeIf { !it.second }?.first?.let { "The bottom bars: $it" })
        val asks = shizuku?.takeIf { it.second && it.first.contains("Always allow") } != null
        val good = shizuku?.second == true || bars?.second == true
        return listOfNotNull(
            bad.joinToString(" ").ifBlank { null },
            if (good) "Set. Now restart the stereo once." else null,
            if (asks) "If it asks to allow USB debugging, tick \"Always allow\" and tap Allow." else null,
            barsWhyNot?.let { "The bottom bars can't be turned off yet. $it" },
        ).joinToString(" ")
    }

    fun now(app: TruckApp): Todo {
        val s = app.settings.value.value
        val home = StereoNav.currentHome(app)?.startsWith(app.packageName + "/") == true
        val why = StockBars.forGoodWhyNot(home, s.overlayBar, dev.hearthos.truck.ui.bar.OverlayBar.allowed(app))
        return todo(s.shizukuNoWifi, ShizukuStart.keyMade(app), s.stockBarsForGood, why)
    }

    /** His tap. Off the main thread. */
    @Synchronized
    fun run(app: TruckApp): String {
        val t = now(app)
        val shizuku = if (!t.shizuku) null else ShizukuStart.setUp(app).also { (_, ok) -> if (ok) app.settings.change { copy(shizukuNoWifi = true) } }
        val bars = if (!t.bars || t.barsWhyNot != null) null else {
            val words = StockBars.chooseForGood(app.filesDir)
            val ok = words == StockBars.FOR_GOOD_WORDS
            if (ok) app.settings.change { copy(stockBarsOffAtRestart = true, stockBarsForGood = true, hideStockBarsEverywhere = false) }
            else StockBars.forGood = app.settings.value.value.stockBarsForGood
            app.stockBars.value = words
            words to ok
        }
        return said(shizuku, bars, if (t.bars) t.barsWhyNot else null).also { TruckLog.log("fix for good: $it") }
    }
}
