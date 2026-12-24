package dev.hearthos.truck.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONObject
import java.io.File

/** The person's settings (Settings): their truck, when to warn them, the screen, the look, updates. */
data class TruckSettings(
    val truck: String = "2020 Silverado 2500 HD",
    val cabBed: String = "Crew Cab · 8 ft long bed · 172 in wheelbase",
    val engine: String = "6.6 L gas V8",
    val tankGal: Double = 36.0,
    val paint: String = "#F2F2EE",
    val tireFrontPsi: Double = 65.0,
    val tireRearPsi: Double = 75.0,
    val warnCoolantF: Double = 230.0,
    val warnTransF: Double = 220.0,
    val warnOilPsi: Double = 15.0,
    val warnTireLowPsi: Double = 5.0,
    val speakWarnings: Boolean = true,
    val openOnStart: Boolean = true,
    val darkerAtNight: Boolean = true,
    val look: String = "hearth",
    val homeScreen: Boolean = false,
    /** "main" or "test". */
    val updates: String = "main",
    val updateOnWifiOnly: Boolean = true,
    val setupDone: Boolean = false,
    val obdAddress: String = "",
    /** A Wi-Fi OBD-II adapter where it last answered ("192.168.0.10:35000"); empty when it's Bluetooth or none. */
    val obdWifi: String = "",
    /** The Wi-Fi adapter's own Wi-Fi name, when Hearth Truck joins it privately (the stereo stays off Wi-Fi, so the
     *  cloud SIM keeps running); empty to use the stereo's Wi-Fi settings as before. Its password, if it has one. */
    val obdSsid: String = "",
    val obdPass: String = "",
    /** Where the big speed comes from: "truck" (the truck's own, like the dash) or "gps". */
    val speedFrom: String = "truck",
    /** The bridge (Claude working on this stereo): off unless the owner turns it on. */
    val bridge: Boolean = false,
    /** The new look (Settings › Style): the main screen's layout (Layout ids), the bottom bar ("auto" = the layout's own,
     *  or a BarStyle id), and the colors (ColorChoice: "" the layout's own, "preset:<look>", "custom:…"). */
    val layout: String = "hearth",
    val bar: String = "auto",
    val colors: String = "",
    /** Hide the stereo's own two bottom bars (its Android navigation bar) while Hearth Truck is in front. */
    val hideStereoBars: Boolean = true,
    /** The Cards layout's cards, sizes and order ("maps:wide,speed:half,…"; "" the usual layout; see parseCards). */
    val cardOrder: String = "",
    /** The live Maps card's app (Maps ▾): Google Maps, Waze, or Apple Maps through the stereo's CarPlay. */
    val mapsApp: String = "com.google.android.apps.maps",
    /** Hearth Truck's own SYNC (the truck has none): keeps the passenger temperature matched to the driver's. */
    val syncTemps: Boolean = false,
    /** Hearth Truck's bar over every other app (needs "Display over other apps"). On (the owner, Dec 11: "any app
     *  that I open uses the stock 2 bottom bars instead of ours"); kept as he leaves it once he changes it. */
    val overlayBar: Boolean = true,
    /** Hides the stereo's own bars in every app while our bar is showing (StockBars; root stereos only; his tap). */
    val hideStockBarsEverywhere: Boolean = false,
    /** The stereo's own bars switched off from the next restart (StockBars.offAtRestart; his tap; he restarts it). */
    val stockBarsOffAtRestart: Boolean = false,
    /** Turns the stereo's own door pop-up off (its setting, put back when this is off; StereoDoorPopup). */
    val hideStereoDoorPopup: Boolean = true,
    /** Turns on Wireless debugging when the truck starts, so Shizuku starts with one tap (ShizukuBoot; off until he turns it on). */
    val wirelessDebugAtStart: Boolean = false,
    /** Other apps and our bar (the owner, Dec 12): "" as the stereo does, "above" apps stop above our bar, "full" apps
     *  go full screen and our bar hides (a swipe up from the bottom edge brings it back). Only he changes it. */
    val appsUnderBar: String = "",
    /** The Side bar on the left edge instead of the right (the owner, Dec 12); its cutout follows it. */
    val sideBarLeft: Boolean = false,
    /** How much room other apps leave for our bar, in pixels ("Above our bar"); -1 is the bar's own size. */
    val bottomSpacePx: Int = -1,
    /** Pause OBD (the owner's traction-light scare, Dec 12): nothing at all goes to the OBD adapter while it's on. */
    val obdPaused: Boolean = false,
    val sideSpacePx: Int = -1,
    /** Internet (Settings › Internet): keep the cloud SIM's internet while Hearth Truck is on a no-internet Wi-Fi (the
     *  OBD adapter's): that Wi-Fi is joined for Hearth Truck alone, and the SIM is watched (the owner, Dec 11: "we need
     *  to figure out how to get the cloud sim and the wifi working at the same time"). */
    val keepSimWithWifi: Boolean = true,
    /** Start the cloud SIM again at once when a Wi-Fi with internet (home, a hotspot) drops, so music keeps playing. */
    val simBackOnWifiDrop: Boolean = true,
    /** The OBD adapter's Wi-Fi on Hearth Truck's own link (root), so the cloud SIM keeps running (OwnWifiLink). Off
     *  until he turns it on: it turns Android's Wi-Fi off while it's on. */
    val obdOwnLink: Boolean = false,
    /** The adapter's Wi-Fi name for the own link when obdSsid is empty (set with the bridge's lasting link, Dec 11). */
    val obdLinkSsid: String = "",
    /** Settings › Look › Background (BgMode ids): "dark", "light" or "daynight" (the layout's own by day, dark at night). */
    val background: String = "daynight",
    /** Settings › Look › Text (TextSize ids): "a", "a+", "a++". */
    val textSize: String = "a",
    /** The Tiles layout's tiles, sizes, order and pages ("speed:m,fuel:m,…,|,…"; "" the usual ones; see parseTiles). */
    val tiles: String = "",
    /** Settings › Theater › Pause video while driving: a website's picture shows only while parked, its sound keeps
     *  playing (DriveGate). On when it comes; only he turns it off (the owner, Dec 12). */
    val theaterPauseWhileDriving: Boolean = true,
    /** The one-time note about turning Pause video while driving off has been shown (it isn't shown again). */
    val theaterDrivingNoteShown: Boolean = false,
    /** Settings › Theater › Ad and pop-up blocker (on). */
    val theaterAdBlock: Boolean = true,
    /** Settings › Look › Switch between Stereo, Maps and Music (the owner, Dec 12: "A, B, and C i like make a switch for
     *  them in setting"): A the switch on our bar (on when it comes), B the big pages with peeks and tabs, C the Swap
     *  key. On together if he likes; only he changes them (QuickSwitch.kt). */
    val quickBar: Boolean = true,
    val quickPages: Boolean = false,
    val quickSwap: Boolean = false,
    /** The stereo's own two bars off for good (the owner, Dec 19: "disable the stock bottom bars completely because they
     *  just keep coming back"): nothing brings them back by itself (no watchdog, no restore); only his tap does
     *  (StockBars.forGood). Goes with stockBarsOffAtRestart. */
    val stockBarsForGood: Boolean = false,
    /** Shizuku starts by itself with no Wi-Fi (ShizukuStart): the stereo's own adb on 127.0.0.1:5555, set up once by his tap. */
    val shizukuNoWifi: Boolean = false,
    /** Hearth's look on every layout (HearthLook ids: "arcade", "glass", "solid"; "own": each layout's own colors). */
    val hearthLook: String = "arcade",
    /** Hearth's look and home have come up once (the owner, Dec 24: "Build both, start on Arcade"); never again by itself. */
    val hearthMoved: Boolean = false,
    /** The layout, bar and colors from before that ("" when there were none); Go back to how it was brings them back. */
    val styleBefore: String = "",
    /** Follow my PC: the look, colors and wallpaper of one of your PCs (PcFollow); `followPcId`: which ("": the first that's on). */
    val followPc: Boolean = true,
    val followPcId: String = "",
    /** The picture behind everything: "pc" (your PC's, when it has one), "look" (the look's own), "mine" (his own picture). */
    val wallpaper: String = "pc",
    /** Quiet: Hearth Truck only says serious warnings out loud. */
    val quiet: Boolean = false,
) {
    fun toJson(): JSONObject = JSONObject().apply {
        put("truck", truck); put("cabBed", cabBed); put("engine", engine); put("tankGal", tankGal); put("paint", paint)
        put("tireFrontPsi", tireFrontPsi); put("tireRearPsi", tireRearPsi)
        put("warnCoolantF", warnCoolantF); put("warnTransF", warnTransF); put("warnOilPsi", warnOilPsi); put("warnTireLowPsi", warnTireLowPsi)
        put("speakWarnings", speakWarnings); put("openOnStart", openOnStart); put("darkerAtNight", darkerAtNight); put("look", look)
        put("homeScreen", homeScreen); put("updates", updates); put("updateOnWifiOnly", updateOnWifiOnly); put("setupDone", setupDone)
        put("obdAddress", obdAddress); put("obdWifi", obdWifi); put("obdSsid", obdSsid); put("obdPass", obdPass); put("speedFrom", speedFrom); put("bridge", bridge)
        put("layout", layout); put("bar", bar); put("colors", colors); put("hideStereoBars", hideStereoBars); put("cardOrder", cardOrder)
        put("mapsApp", mapsApp); put("syncTemps", syncTemps); put("overlayBar", overlayBar)
        put("hideStereoDoorPopup", hideStereoDoorPopup); put("wirelessDebugAtStart", wirelessDebugAtStart); put("appsUnderBar", appsUnderBar); put("sideBarLeft", sideBarLeft); put("bottomSpacePx", bottomSpacePx); put("obdPaused", obdPaused); put("sideSpacePx", sideSpacePx); put("hideStockBarsEverywhere", hideStockBarsEverywhere); put("stockBarsOffAtRestart", stockBarsOffAtRestart)
        put("keepSimWithWifi", keepSimWithWifi); put("simBackOnWifiDrop", simBackOnWifiDrop); put("obdOwnLink", obdOwnLink); put("obdLinkSsid", obdLinkSsid)
        put("background", background); put("textSize", textSize); put("tiles", tiles)
        put("theaterPauseWhileDriving", theaterPauseWhileDriving); put("theaterDrivingNoteShown", theaterDrivingNoteShown); put("theaterAdBlock", theaterAdBlock)
        put("quickBar", quickBar); put("quickPages", quickPages); put("quickSwap", quickSwap)
        put("stockBarsForGood", stockBarsForGood); put("shizukuNoWifi", shizukuNoWifi)
        put("hearthLook", hearthLook); put("hearthMoved", hearthMoved); put("styleBefore", styleBefore)
        put("followPc", followPc); put("followPcId", followPcId); put("wallpaper", wallpaper); put("quiet", quiet)
    }

    companion object {
        /** From a saved file, the defaults for anything it doesn't say (a newer app's keys are kept in the file). */
        fun from(j: JSONObject): TruckSettings {
            val d = TruckSettings()
            return TruckSettings(
                truck = j.optString("truck", d.truck), cabBed = j.optString("cabBed", d.cabBed), engine = j.optString("engine", d.engine),
                tankGal = j.optDouble("tankGal", d.tankGal), paint = j.optString("paint", d.paint),
                tireFrontPsi = j.optDouble("tireFrontPsi", d.tireFrontPsi), tireRearPsi = j.optDouble("tireRearPsi", d.tireRearPsi),
                warnCoolantF = j.optDouble("warnCoolantF", d.warnCoolantF), warnTransF = j.optDouble("warnTransF", d.warnTransF),
                warnOilPsi = j.optDouble("warnOilPsi", d.warnOilPsi), warnTireLowPsi = j.optDouble("warnTireLowPsi", d.warnTireLowPsi),
                speakWarnings = j.optBoolean("speakWarnings", d.speakWarnings), openOnStart = j.optBoolean("openOnStart", d.openOnStart),
                darkerAtNight = j.optBoolean("darkerAtNight", d.darkerAtNight), look = j.optString("look", d.look),
                homeScreen = j.optBoolean("homeScreen", d.homeScreen), updates = j.optString("updates", d.updates),
                updateOnWifiOnly = j.optBoolean("updateOnWifiOnly", d.updateOnWifiOnly), setupDone = j.optBoolean("setupDone", d.setupDone),
                obdAddress = j.optString("obdAddress", d.obdAddress), obdWifi = j.optString("obdWifi", d.obdWifi), obdSsid = j.optString("obdSsid", d.obdSsid), obdPass = j.optString("obdPass", d.obdPass), speedFrom = j.optString("speedFrom", d.speedFrom), bridge = j.optBoolean("bridge", d.bridge),
                // a file from before Hearth's own home had Drive as its unsaved layout
                layout = j.optString("layout", if (j.has("hearthMoved")) d.layout else "drive"), bar = j.optString("bar", d.bar),
                // A look he picked before the new look (Settings › Looks) carries on as his colors, so nothing he had
                // is lost; he never picked one (no "look" in the file): the layout's own colors.
                colors = if (j.has("colors")) j.optString("colors", d.colors) else if (j.has("look")) "preset:" + j.optString("look", d.look) else d.colors,
                hideStereoBars = j.optBoolean("hideStereoBars", d.hideStereoBars), cardOrder = j.optString("cardOrder", d.cardOrder),
                mapsApp = j.optString("mapsApp", d.mapsApp), syncTemps = j.optBoolean("syncTemps", d.syncTemps), overlayBar = j.optBoolean("overlayBar", d.overlayBar),
                hideStereoDoorPopup = j.optBoolean("hideStereoDoorPopup", d.hideStereoDoorPopup),
                wirelessDebugAtStart = j.optBoolean("wirelessDebugAtStart", d.wirelessDebugAtStart),
                appsUnderBar = j.optString("appsUnderBar", d.appsUnderBar).takeIf { it in listOf("", "above", "full") } ?: d.appsUnderBar,
                sideBarLeft = j.optBoolean("sideBarLeft", d.sideBarLeft),
                bottomSpacePx = j.optInt("bottomSpacePx", d.bottomSpacePx).coerceIn(-1, 1000),
                obdPaused = j.optBoolean("obdPaused", d.obdPaused),
                sideSpacePx = j.optInt("sideSpacePx", d.sideSpacePx).coerceIn(-1, 1000),
                hideStockBarsEverywhere = j.optBoolean("hideStockBarsEverywhere", d.hideStockBarsEverywhere),
                stockBarsOffAtRestart = j.optBoolean("stockBarsOffAtRestart", d.stockBarsOffAtRestart),
                keepSimWithWifi = j.optBoolean("keepSimWithWifi", d.keepSimWithWifi), simBackOnWifiDrop = j.optBoolean("simBackOnWifiDrop", d.simBackOnWifiDrop), obdOwnLink = j.optBoolean("obdOwnLink", d.obdOwnLink), obdLinkSsid = j.optString("obdLinkSsid", d.obdLinkSsid),
                background = j.optString("background", d.background), textSize = j.optString("textSize", d.textSize), tiles = j.optString("tiles", d.tiles),
                theaterPauseWhileDriving = j.optBoolean("theaterPauseWhileDriving", d.theaterPauseWhileDriving), theaterDrivingNoteShown = j.optBoolean("theaterDrivingNoteShown", d.theaterDrivingNoteShown),
                theaterAdBlock = j.optBoolean("theaterAdBlock", d.theaterAdBlock),
                quickBar = j.optBoolean("quickBar", d.quickBar), quickPages = j.optBoolean("quickPages", d.quickPages), quickSwap = j.optBoolean("quickSwap", d.quickSwap),
                stockBarsForGood = j.optBoolean("stockBarsForGood", d.stockBarsForGood), shizukuNoWifi = j.optBoolean("shizukuNoWifi", d.shizukuNoWifi),
                hearthLook = j.optString("hearthLook", d.hearthLook), hearthMoved = j.optBoolean("hearthMoved", d.hearthMoved), styleBefore = j.optString("styleBefore", d.styleBefore),
                followPc = j.optBoolean("followPc", d.followPc), followPcId = j.optString("followPcId", d.followPcId), wallpaper = j.optString("wallpaper", d.wallpaper), quiet = j.optBoolean("quiet", d.quiet),
            )
        }
    }
}

/** Hearth's look and home come up once (his choice, Dec 24), keeping what he had; null when that's done already. */
fun TruckSettings.movedToHearth(): TruckSettings? = if (hearthMoved) null else copy(
    styleBefore = if (setupDone) StyleBefore(layout, bar, colors).encode() else "", layout = "hearth", bar = "auto", colors = "", hearthLook = "arcade", hearthMoved = true,
)

/** One tap: the layout, bar and colors from before Hearth's look, each layout in its own colors again. */
fun TruckSettings.backToBefore(): TruckSettings = StyleBefore.parse(styleBefore)?.let { copy(layout = it.layout, bar = it.bar, colors = it.colors, hearthLook = "own", styleBefore = "", followPc = false) } ?: this

/** The settings, kept in `settings.json` the safe way (see [SafeFile]). */
class SettingsStore(dir: File) {
    private val safe = SafeFile(File(dir, "settings.json"))
    private val _value = MutableStateFlow(TruckSettings())
    val value: StateFlow<TruckSettings> = _value

    /** Why the settings file couldn't be read (shown in Settings; nothing is saved over it until it's fixed). */
    var problem: String? = null
        private set

    init {
        when (val l = safe.load()) {
            SafeFile.Loaded.Missing -> {}
            is SafeFile.Loaded.Good -> {
                _value.value = TruckSettings.from(l.json)
                if (l.fromBackup) problem = "Your settings file was damaged; the backup was used."
            }
            is SafeFile.Loaded.Broken -> problem = "${l.why}. The usual settings are shown and the file is left alone."
        }
    }

    /** Changes settings: only what differs is written. False (and [problem] says why) when it couldn't be saved. */
    fun change(f: TruckSettings.() -> TruckSettings): Boolean {
        val before = _value.value
        val after = before.f()
        if (after == before) return true
        val a = after.toJson()
        val b = before.toJson()
        val changes = JSONObject()
        for (k in a.keys()) if (a.get(k) != b.opt(k)) changes.put(k, a.get(k))
        val r = safe.save(changes)
        return if (r.isSuccess) {
            _value.value = after
            true
        } else {
            problem = r.exceptionOrNull()?.message
            false
        }
    }
}
