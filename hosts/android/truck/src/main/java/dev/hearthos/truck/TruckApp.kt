package dev.hearthos.truck

import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.Manifest
import android.annotation.SuppressLint
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Looper
import android.speech.tts.TextToSpeech
import androidx.core.content.ContextCompat
import dev.hearthos.truck.data.Source
import dev.hearthos.truck.data.CanProbe
import dev.hearthos.truck.data.Logbook
import dev.hearthos.truck.data.ObdLink
import dev.hearthos.truck.data.Readings
import dev.hearthos.truck.data.Recorder
import dev.hearthos.truck.data.SettingsStore
import dev.hearthos.truck.data.movedToHearth
import dev.hearthos.truck.data.TripMeter
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.Wheel
import dev.hearthos.truck.update.Updater
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.map

/** A finished fueling on its sheet: whether its fill-up is saved (false: he types the gallons), and what went wrong. */
data class FuelSheet(val done: dev.hearthos.truck.data.FuelDone, val saved: Boolean, val error: String?)

/** A warning the screens show (and say out loud when that's on). */
data class Warning(val key: String, val title: String, val about: String, val serious: Boolean)

/** Warnings from the readings and the person's limits (Settings › Warn me when). */
fun warnings(r: Readings, s: TruckSettings, towing: Boolean): List<Warning> = buildList {
    r.transF?.let { if (it >= s.warnTransF) add(Warning("trans", "Transmission is hot · ${it.toInt()} °F", if (towing) "Towing: ease off, or use Tow/Haul; pull over and idle if it passes ${s.warnTransF.toInt() + 20} °F." else "Ease off; pull over and idle if it keeps rising.", true)) }
    r.coolantF?.let { if (it >= s.warnCoolantF) add(Warning("coolant", "Engine is hot · ${it.toInt()} °F", "Turn the heat on full to shed heat, ease off, and pull over if it keeps climbing.", true)) }
    r.oilPsi?.let { if (it < s.warnOilPsi && (r.rpm ?: 0.0) > 400) add(Warning("oil", "Oil pressure low · ${it.toInt()} psi", "Pull over safely and switch the engine off; check the oil level.", true)) }
    if (r.tires.isNotEmpty()) {
        r.tires.forEach { (w, t) ->
            val want = if (w == Wheel.FrontLeft || w == Wheel.FrontRight) s.tireFrontPsi else s.tireRearPsi
            if (t.psi <= want - s.warnTireLowPsi) add(Warning("tire-$w", "${w.words} tire low · ${t.psi.toInt()} psi", "${(want - t.psi).toInt()} psi below where it should be (${want.toInt()} psi).", false))
        }
    }
    r.batteryV?.let { if (it < 12.0 && (r.rpm ?: 0.0) > 400) add(Warning("battery", "Battery isn't charging · ${"%.1f".format(it)} V", "The alternator may not be charging; get it checked soon.", false)) }
}

/** The app's parts, kept while it runs: settings, the logbook, the OBD-II link, updates, the trip being driven. */
class TruckApp : Application() {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    lateinit var settings: SettingsStore
    lateinit var logbook: Logbook
    lateinit var obd: ObdLink
    lateinit var updater: Updater
    lateinit var recorder: Recorder
    lateinit var laptop: dev.hearthos.truck.stream.Laptop
    val meter = TripMeter()
    /** The quick switch's showing and last one (Swap flips back to it; QuickSwitch.kt). */
    val quick: dev.hearthos.truck.data.QuickMemory by lazy { dev.hearthos.truck.data.QuickMemory(filesDir) }
    /** Theater's sites, catalogs and kept titles (TheaterStore). */
    lateinit var theater: dev.hearthos.truck.data.TheaterStore
    /** Spots a fill-up from the fuel level (see FillUpDetector). */
    val fills = dev.hearthos.truck.data.FillUpDetector()
    /** The last fuel level, kept on disk; and the Fueling up button's fueling (see Fueling). */
    lateinit var fuelMemory: dev.hearthos.truck.data.FuelMemory
    lateinit var fueling: dev.hearthos.truck.data.Fueling
    /** A finished fueling waiting for its price (or its gallons): the sheet over every page shows it. */
    val fuelSheet = MutableStateFlow<FuelSheet?>(null)
    private var fuelNotedAt = 0L

    /** The Fueling up button: starts a fueling, or (while one runs) finishes it. */
    fun fuelTap() {
        val r = TruckData.readings.value
        val now = System.currentTimeMillis()
        val live = r.fuelPct?.takeIf { r.fuelAt > 0 && now - r.fuelAt in 0L..60_000L }?.let { dev.hearthos.truck.data.FuelLevel(it, r.fuelAt) }
        if (fueling.active.value == null) {
            val s = fueling.start(now, live, fuelMemory.last, r.odometerMi, place.value)
            dev.hearthos.truck.data.TruckLog.log("fueling started at ${s.beforePct?.let { "%.0f%%".format(it) } ?: "no reading"}${if (s.beforeLive) " (live)" else " (last saved)"}")
        } else fueling.done(now, live, settings.value.value.tankGal)?.let { finishFueling(it) }
    }

    /** A fueling ended: the fill-up is saved (when the gallons are known) and the sheet opens for the price. */
    fun finishFueling(d: dev.hearthos.truck.data.FuelDone) {
        // the detector stays quiet for 30 minutes, so the same fill-up is never saved twice
        fills.saved(d.at)
        dev.hearthos.truck.data.TruckLog.log("fueling ended (${d.how}): ${d.gallons?.let { "%.1f gal".format(it) } ?: d.whyNoGallons}")
        if (d.gallons == null) { fuelSheet.value = FuelSheet(d, saved = false, error = null); return }
        val f = dev.hearthos.truck.data.FillUp(d.at, d.gallons, 0.0, d.session.odometerMi ?: TruckData.readings.value.odometerMi, place = d.session.place ?: place.value, button = true)
        val res = logbook.addFillUp(f)
        fuelSheet.value = FuelSheet(d, saved = res.isSuccess, error = res.exceptionOrNull()?.let { "Couldn't save the fill-up: ${it.message}" })
        if (res.isSuccess && settings.value.value.speakWarnings && !settings.value.value.quiet) say("Fill-up saved, %.0f gallons.".format(d.gallons))
    }
    val canFound = MutableStateFlow<CanProbe.Found?>(null)
    val codes = MutableStateFlow<List<String>?>(null)
    val codesReadAt = MutableStateFlow(0L)
    /** Where the truck is (GPS), null until a fix; and where it was last parked. */
    val place = MutableStateFlow<Pair<Double, Double>?>(null)
    val parked = MutableStateFlow<Pair<Double, Double>?>(null)
    /** Whether the GPS is being listened to, checked when it starts (the map says why when it isn't). */
    val gpsOn = MutableStateFlow(false)
    private var gpsListener: LocationListener? = null
    private var tts: TextToSpeech? = null
    private val spoken = mutableSetOf<String>()

    /** The last "Listen to the CAN box" recording (for the logs). */
    val lastListen = MutableStateFlow<String?>(null)

    /** The report "Send logs" sends: the head unit, the CAN box, the last recording, and the log. */
    fun logReport(): String {
        val device = "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL} · Android ${android.os.Build.VERSION.RELEASE} · board ${android.os.Build.BOARD} · ${android.os.Build.HARDWARE}"
        val extra = buildList {
            canFound.value?.let { add("The CAN box" to CanProbe.report(it, TruckData.readings.value, "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}", android.os.Build.VERSION.RELEASE, CanProbe.carApps(packageManager))) }
            lastListen.value?.let { add("The last CAN box recording" to it.take(200_000)) }
            add("The head unit's car service" to runCatching { dev.hearthos.truck.data.HeadUnit.report(this@TruckApp) }.getOrElse { "couldn't look: ${it.message}" })
            add("Data sources" to dev.hearthos.truck.data.READING_NAMES.joinToString("\n") { (k, w) -> "$w: ${TruckData.readings.value.from[k]?.words ?: "not read yet"}" })
        }
        return dev.hearthos.truck.data.TruckLog.report(BuildConfig.VERSION_NAME, device, extra)
    }

    /** What hiding the stereo's bars everywhere did last (Settings shows it). */
    val stockBars = kotlinx.coroutines.flow.MutableStateFlow<String?>(null)

    /** Hearth's look just replaced the one he had (this start only): the home page says so, with the way back. */
    var justMoved = false

    /** What the stereo's door pop-up setting did last (Settings shows it); null until it's been tried. */
    val doorPopup = kotlinx.coroutines.flow.MutableStateFlow<String?>(null)

    override fun onCreate() {
        super.onCreate()
        dev.hearthos.truck.data.TruckLog.init(java.io.File(filesDir, "logs"))
        dev.hearthos.truck.data.TruckLog.catchCrashes()
        dev.hearthos.truck.data.TruckLog.log("Hearth Truck ${BuildConfig.VERSION_NAME} started on ${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}, Android ${android.os.Build.VERSION.RELEASE}")
        settings = SettingsStore(filesDir)
        // Hearth's look and home come up once (his choice, Dec 24); what he had is kept and one tap brings it back
        settings.value.value.movedToHearth()?.let { moved ->
            val had = settings.value.value.setupDone
            justMoved = settings.problem == null && settings.change { moved } && had
        }
        // Theater (docs/THEATER.md, "The truck"): its sites and titles, and the parts shared with Hearth TV writing here
        theater = dev.hearthos.truck.data.TheaterStore(java.io.File(filesDir, "theater"))
        dev.hearthos.theater.TheaterLog.sink = { dev.hearthos.truck.data.TruckLog.log(it) }
        dev.hearthos.theater.AdBlock.by = "Hearth Truck"
        logbook = Logbook(filesDir)
        fuelMemory = dev.hearthos.truck.data.FuelMemory(filesDir)
        fueling = dev.hearthos.truck.data.Fueling(filesDir)
        // the level from before this start, so a fill-up made while the stereo was off is still spotted
        fills.remember(fuelMemory.last)
        obd = ObdLink(scope)
        recorder = Recorder(java.io.File(filesDir, "recordings"))
        laptop = dev.hearthos.truck.stream.Laptop(this)
        // Hearth Link (kind "truck"): Hearth Stream from your PCs, and PC Remote Play's My PCs › Your truck.
        // Follow my PC (Settings › Personalization): your PC's look over Hearth Link
        dev.hearthos.truck.data.PcFollow.start(this, scope)
        runCatching { dev.hearthos.truck.link.HearthLink.start(this) }.onFailure { dev.hearthos.truck.data.TruckLog.log("hearth link: ${it.message}") }
        updater = Updater(this, BuildConfig.VERSION_NAME.substringBefore("-"), BuildConfig.BUILD_NUMBER)
        // Look for the CAN box once at start (and again from Find truck data).
        scope.launch(Dispatchers.IO) {
            canFound.value = runCatching { CanProbe.look() }.onFailure { dev.hearthos.truck.data.TruckLog.log("CAN box look failed: ${it.message}") }.getOrNull()
            canFound.value?.let { f -> dev.hearthos.truck.data.TruckLog.log("CAN box: ${f.words}; lines ${f.ports.joinToString { p -> "${p.path}${if (p.readable) "" else " (locked)"}" }}; settings ${f.properties.size}") }
        }
        // Shizuku's state, live: whatever needs it fills in the moment it starts (no restart; the owner, Dec 12)
        dev.hearthos.truck.bridge.ShizukuWatch.start()
        // "Apps stop above our bar": the stereo drops the cutout at every restart (seen Dec 12), so it's made again once
        // Shizuku is up and our bar has its real size
        scope.launch(Dispatchers.IO) {
            dev.hearthos.truck.bridge.ShizukuWatch.whenReady()
            kotlinx.coroutines.delay(4000)
            if (settings.value.value.appsUnderBar == "above" && dev.hearthos.truck.data.BarCutout.state() == false)
                applyBarCutout()?.let { stockBars.value = "Apps above our bar: $it" }
        }
        // the picked bar or its side changed: our bar over other apps is laid out again, and with "Apps stop above our bar"
        // the cutout moves with it (the owner, Dec 12: "have the cutout move as well")
        scope.launch {
            settings.value.map { Triple(it.bar + "/" + it.layout + "/" + it.bottomSpacePx + "/" + it.sideSpacePx, it.sideBarLeft, it.appsUnderBar) }.distinctUntilChanged().drop(1).collect { (_, _, mode) ->
                if (!MainActivity.inFront && dev.hearthos.truck.ui.bar.OverlayBar.showing) { dev.hearthos.truck.ui.bar.OverlayBar.hide(this@TruckApp); dev.hearthos.truck.ui.bar.OverlayBar.show(this@TruckApp) }
                if (mode == "above") launch(Dispatchers.IO) {
                    kotlinx.coroutines.delay(1500)
                    if (dev.hearthos.truck.bridge.ShizukuWatch.ready) applyBarCutout()?.let { stockBars.value = "Apps above our bar: $it" }
                }
            }
        }
        // our bar's service (it holds the bar over other apps even when Hearth Truck is swiped away)
        dev.hearthos.truck.ui.bar.BarService.start(this)
        // Shizuku by itself when the truck starts (the owner, Dec 19: "it can't start because there's no Wi-Fi"): the
        // stereo's own adb on 127.0.0.1 when he set that up, else Wireless debugging once a Wi-Fi is joined (his older
        // switch); a few tries, each logged once, then it stops (ShizukuStart)
        scope.launch(Dispatchers.IO) { dev.hearthos.truck.data.ShizukuStart.atBoot(this@TruckApp) { settings.value.value } }
        // The stereo's bars off for good (the owner, Dec 19): the switch every automatic restore and the watchdog look at
        dev.hearthos.truck.data.StockBars.forGood = settings.value.value.stockBarsForGood
        scope.launch { settings.value.map { it.stockBarsForGood }.distinctUntilChanged().collect { dev.hearthos.truck.data.StockBars.forGood = it } }
        // and kept off: whenever the screen goes off or the stereo shuts down, the setting is put back to 0 if anything
        // (the stereo itself does at start) turned it on; never the other way
        runCatching {
            val keep = object : BroadcastReceiver() {
                override fun onReceive(c: Context, i: Intent) {
                    if (!dev.hearthos.truck.data.StockBars.forGood) return
                    val r = goAsync()
                    scope.launch(Dispatchers.IO) { try { dev.hearthos.truck.data.StockBars.keepOffNow(if (i.action == Intent.ACTION_SHUTDOWN) "at shutdown" else "when the screen went off") } finally { r.finish() } }
                }
            }
            registerReceiver(keep, android.content.IntentFilter().apply { addAction(Intent.ACTION_SCREEN_OFF); addAction(Intent.ACTION_SHUTDOWN) })
        }.onFailure { dev.hearthos.truck.data.TruckLog.log("stock bars: couldn't listen for screen off (${it.message})") }
        // The stereo's own CAN app (ZXW): its speed, rpm and doors become readings.
        dev.hearthos.truck.data.StereoFeed.start(this)
        // The stereo's own bars, hidden in every app (StockBars): back by themselves the moment they may not stay hidden
        // (switch off, Display over other apps lost, our bar not up for 20 s after start); the root watchdog covers
        // Hearth Truck stopping or crashing.
        scope.launch(Dispatchers.IO) {
            val started = System.currentTimeMillis()
            var dog = false
            while (true) {
                kotlinx.coroutines.delay(5000)
                // off for good: this loop never brings anything back (only his tap does)
                if (dev.hearthos.truck.data.StockBars.forGood) { dog = false; continue }
                val st = dev.hearthos.truck.data.StockBars.load(filesDir)
                val s = settings.value.value
                val ok = dev.hearthos.truck.data.StockBars.allowed(s.overlayBar && s.hideStockBarsEverywhere, dev.hearthos.truck.ui.bar.OverlayBar.allowed(this@TruckApp), dev.hearthos.truck.ui.bar.OverlayBar.showing, MainActivity.inFront)
                if (!ok && System.currentTimeMillis() - started < 20_000) continue
                runCatching {
                    when (dev.hearthos.truck.data.StockBars.decide(st, ok, dev.hearthos.truck.data.StockBars.learnedLive(filesDir))) {
                        dev.hearthos.truck.data.StockBars.Action.Restore -> { stockBars.value = dev.hearthos.truck.data.StockBars.restore(filesDir, if (!s.hideStockBarsEverywhere || !s.overlayBar) "switched off" else "Hearth Truck's bar isn't up"); dog = false }
                        dev.hearthos.truck.data.StockBars.Action.HideLive -> { dev.hearthos.truck.data.StockBars.hideLive(filesDir); dog = true }
                        dev.hearthos.truck.data.StockBars.Action.None -> if (st.hidden && !dog && dev.hearthos.truck.data.StereoKeys.shizuku()) { dev.hearthos.truck.data.StockBars.startWatchdog(st.was); dog = true }
                    }
                }.onFailure { dev.hearthos.truck.data.TruckLog.log("stock bars: ${it.message}") }
            }
        }
        // "Turn off the stereo's bars" (from the next restart): checked once at start-up, after Hearth Truck's own bar
        // has had 20 s to come up; the root watchdog brings the stock bars back if our bar is gone.
        // Waits for Shizuku however long it takes (it often starts minutes after the stereo; the owner, Dec 12).
        scope.launch(Dispatchers.IO) {
            kotlinx.coroutines.delay(20_000)
            dev.hearthos.truck.bridge.ShizukuWatch.whenReady()
            val s = settings.value.value
            val (d, words) = dev.hearthos.truck.data.StockBars.startupCheck(filesDir, s.stockBarsOffAtRestart, s.overlayBar && dev.hearthos.truck.ui.bar.OverlayBar.allowed(this@TruckApp), s.stockBarsForGood)
            if (d == dev.hearthos.truck.data.StockBars.Startup.PutBack) settings.change { copy(stockBarsOffAtRestart = false) }
            if (words != null) stockBars.value = words
        }
        // The stereo's own door pop-up matches Settings' switch (as soon as Shizuku is up, whenever that is)
        scope.launch(Dispatchers.IO) {
            dev.hearthos.truck.bridge.ShizukuWatch.whenReady()
            doorPopup.value = dev.hearthos.truck.data.StereoDoorPopup.apply(filesDir, settings.value.value.hideStereoDoorPopup)
        }
        // ask the CAN box for the readings it doesn't send by itself (its data request only; the owner, Dec 11)
        dev.hearthos.truck.data.BoxAsk.start(this, scope)
        // The head unit's own car service (ZXW/KSW): its carData becomes readings while it has them.
        scope.launch(Dispatchers.IO) {
            val first = runCatching { dev.hearthos.truck.data.HeadUnit.mcuJson() }.getOrNull()
            dev.hearthos.truck.data.TruckLog.log("head unit car service: ${if (first != null) "has carData" else "no carData"}; car services ${runCatching { dev.hearthos.truck.data.HeadUnit.carServices() }.getOrDefault(emptyList())}")
            if (first == null) return@launch
            while (true) {
                dev.hearthos.truck.data.HeadUnit.mcuJson()?.let { j -> dev.hearthos.truck.data.HeadUnit.readings(j)?.let { (change, names) -> TruckData.put(Source.CanBox, change, names) } }
                kotlinx.coroutines.delay(500)
            }
        }
        // The bridge and the chat with Claude (jobs only run while Bridge is on in Settings).
        dev.hearthos.truck.bridge.Bridge.loadChat(this)
        scope.launch(Dispatchers.IO) { dev.hearthos.truck.bridge.Bridge.loop(this@TruckApp, { settings.value.value.bridge }, BuildConfig.VERSION_NAME) }
        // The OBD-II link's ups and downs go in the log.
        scope.launch {
            obd.state.collect {
                dev.hearthos.truck.data.TruckLog.log("OBD-II: ${it.words}")
                // a Wi-Fi adapter that answered is remembered, so it reconnects by itself next time
                val at = obd.wifiAt
                if (it is dev.hearthos.truck.data.LinkState.Reading && at.isNotEmpty() && settings.value.value.obdAddress.isEmpty() && settings.value.value.obdWifi != at) settings.change { copy(obdWifi = at) }
            }
        }
        // The trip, and spoken warnings, follow the readings.
        scope.launch {
            TruckData.readings.collect { r ->
                if (!r.hasAnything) return@collect
                dev.hearthos.truck.data.TruckHistory.sample(r)
                // a new fuel level (not the same one again): kept on disk (cheaply), for the button and the detector
                val fuel = r.fuelPct
                val newFuel = fuel != null && r.fuelAt > fuelNotedAt
                if (newFuel) { fuelNotedAt = r.fuelAt; runCatching { fuelMemory.note(fuel!!, r.fuelAt) } }
                if (fueling.active.value != null) {
                    // the Fueling up button's fueling: ends by itself on driving off, or when the level rose and stayed
                    fueling.step(r.updatedAt, fuel, r.fuelAt, r.speedMph ?: r.gpsMph, settings.value.value.tankGal)?.let { finishFueling(it) }
                } else if (newFuel) {
                    // a fill-up, saved by itself when the fuel jumps while parked (fuel comes from the OBD-II adapter); quiet
                    // while the button's fueling runs, so the same fill-up is never saved twice
                    fills.step(r.fuelAt, fuel, r.speedMph ?: r.gpsMph)?.let { pct ->
                        val tank = settings.value.value.tankGal
                        if (dev.hearthos.truck.data.tankSet(tank)) {
                            val gal = pct / 100 * tank
                            logbook.addFillUp(dev.hearthos.truck.data.FillUp(r.fuelAt, gal, 0.0, r.odometerMi, auto = true, place = place.value))
                            dev.hearthos.truck.data.TruckLog.log("fill-up saved by itself: %.1f gal".format(gal))
                            if (settings.value.value.speakWarnings && !settings.value.value.quiet) say("Fill-up saved, %.0f gallons. Add the price on the Trip page.".format(gal))
                        } else dev.hearthos.truck.data.TruckLog.log("fill-up seen (%.0f points) but the tank size isn't set".format(pct))
                    }
                }
                synchronized(meter) { meter.step(r.updatedAt, r.speedMph, r.fuelGph, place.value) }?.let { done -> logbook.addTrip(done.copy(trailer = logbook.activeTrailer.value)) }
                val s = settings.value.value
                val now = warnings(r, s, logbook.activeTrailer.value.isNotEmpty())
                if (s.speakWarnings) now.filter { it.key !in spoken && (!s.quiet || it.serious) }.forEach { say(it.title) }
                spoken.retainAll(now.map { it.key }.toSet()); spoken.addAll(now.map { it.key })
            }
        }
        // a trip is saved five minutes after the truck stops sending (not only when the next drive starts)
        scope.launch {
            while (true) {
                kotlinx.coroutines.delay(60_000)
                synchronized(meter) { meter.idle(System.currentTimeMillis()) }?.let { done -> logbook.addTrip(done.copy(trailer = logbook.activeTrailer.value)) }
            }
        }
        // Hearth Truck's own SYNC: when the driver's temperature changes (or Sync is turned on), the passenger's follows
        scope.launch {
            kotlinx.coroutines.flow.combine(TruckData.readings, settings.value) { r, st -> if (st.syncTemps) r.climate?.left else null }
                .distinctUntilChanged()
                .collect { left -> if (left != null) dev.hearthos.truck.data.ClimateDriver.sync(this@TruckApp) }
        }
        // Settings › Internet: which way the internet goes, the cloud SIM kept going (the owner, Dec 11)
        dev.hearthos.truck.data.Internet.start(this, scope, { settings.value.value }, obd)
        // the OBD adapter's Wi-Fi on Hearth Truck's own link (root), so the cloud SIM keeps running (Settings › Internet)
        dev.hearthos.truck.data.OwnWifiLink.watch(this, scope, { settings.value.value }, obd)
        startGps()
        // Pause OBD: nothing to the adapter while it's on (checked before every connect and every command), and the
        // protocol that worked is remembered (CAN 11-bit 500k unless one auto search found another)
        obd.paused = { settings.value.value.obdPaused }
        obd.protocolFile = java.io.File(filesDir, "obd-protocol.txt")
        scope.launch { settings.value.map { it.obdPaused }.distinctUntilChanged().collect { p -> if (p) { obd.stop(); dev.hearthos.truck.data.TruckLog.log("obd: paused") } } }
        // The OBD-II adapter it was last paired with reconnects by itself (never while paused; never a Wi-Fi adapter
        // Hearth Truck joins on its own link when that's switched off: OBD + cloud SIM off means nothing is sent)
        val addr = settings.value.value.obdAddress
        if (settings.value.value.obdPaused) Unit
        else if (addr.isNotEmpty()) runCatching { obd.paired().firstOrNull { it.address == addr }?.let { obd.connect(it) } }
        else if (settings.value.value.obdOwnLink) Unit // OwnWifiLink joins the adapter and connects the OBD link itself
        else if (settings.value.value.obdLinkSsid.isNotEmpty()) Unit // its own-link adapter, with that switched off
        else if (settings.value.value.obdWifi.isNotEmpty() || settings.value.value.obdSsid.isNotEmpty()) obd.connectWifi(this, settings.value.value.obdWifi, settings.value.value.obdSsid, settings.value.value.obdPass)
    }

    /**
     * "Apps stop above our bar": the cutout where the picked bar is (its edge and real size), drawn for the display's
     * rotation and the panel's natural size, both read live. Null when it's on, else why not. Off the main thread.
     */
    fun applyBarCutout(): String? {
        val s = settings.value.value
        val style = dev.hearthos.truck.data.BarStyle.of(s.bar, dev.hearthos.truck.data.Layout.of(s.layout))
        val area = dev.hearthos.truck.data.BarCutout.area(style, s.sideBarLeft, dev.hearthos.truck.ui.bar.OverlayBar.sizePx, s.bottomSpacePx, s.sideSpacePx)
        val d = (getSystemService(DISPLAY_SERVICE) as android.hardware.display.DisplayManager).getDisplay(android.view.Display.DEFAULT_DISPLAY)
            ?: return "the screen couldn't be read"
        val m = d.mode
        return dev.hearthos.truck.data.BarCutout.apply(area, d.rotation, m.physicalWidth, m.physicalHeight)
    }

    /** Listens to the GPS when location is allowed: the map, parked spot, and speed when nothing else has it. */
    @SuppressLint("MissingPermission")
    fun startGps() {
        if (gpsListener != null) return
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) { gpsOn.value = false; return }
        val lm = getSystemService(LOCATION_SERVICE) as? LocationManager ?: return
        val listener = LocationListener { loc: Location ->
            val p = loc.latitude to loc.longitude
            place.value = p
            val mph = if (loc.hasSpeed()) loc.speed * 2.23694 else null
            if (mph != null && mph < 1.0) parked.value = p
            val speedFrom = TruckData.readings.value.from["speed"]
            if (mph != null) TruckData.put(Source.Gps, { copy(gpsMph = mph) }, listOf("gpsspeed"))
            if (mph != null && (speedFrom == null || speedFrom == Source.Gps || speedFrom == Source.None)) TruckData.put(Source.Gps, { copy(speedMph = mph) }, listOf("speed"))
            // the Trail layout's compass, altitude and grade (from the stereo's own GPS; nothing made up when it has none)
            val sats = runCatching { loc.extras?.takeIf { it.containsKey("satellites") }?.getInt("satellites") }.getOrNull()
            dev.hearthos.truck.data.Gps.take(p, if (loc.hasAltitude()) loc.altitude else null, if (loc.hasBearing()) loc.bearing.toDouble() else null, mph, sats, System.currentTimeMillis())
        }
        gpsOn.value = runCatching { lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, 2000L, 5f, listener, Looper.getMainLooper()) }.isSuccess
        if (gpsOn.value) gpsListener = listener
    }

    /**
     * The GPS every second, even standing still, while Theater's viewer is open (its Pause video while driving trusts
     * only a fresh speed; the usual listening skips updates under 5 m apart, which a parked truck never makes).
     */
    @SuppressLint("MissingPermission")
    fun gpsEverySecond(on: Boolean) {
        val l = gpsListener ?: return
        val lm = getSystemService(LOCATION_SERVICE) as? LocationManager ?: return
        runCatching { lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, if (on) 1000L else 2000L, if (on) 0f else 5f, l, Looper.getMainLooper()) }
    }

    private fun say(text: String) {
        val t = tts
        if (t == null) {
            tts = TextToSpeech(this) { ok -> if (ok == TextToSpeech.SUCCESS) tts?.speak(text, TextToSpeech.QUEUE_ADD, null, text) }
        } else t.speak(text, TextToSpeech.QUEUE_ADD, null, text)
    }
}

/** Whether Hearth Truck opens itself: only when the stereo starts, never after an update. */
fun opensOnStart(action: String?, openOnStart: Boolean): Boolean = openOnStart && action != Intent.ACTION_MY_PACKAGE_REPLACED

/** Opens Hearth Truck when the head unit starts (the truck starts), when Settings › Open when the truck starts is on. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as? TruckApp ?: return
        // our bar over every app from power-on, without opening Hearth Truck (the owner, Dec 12)
        dev.hearthos.truck.ui.bar.BarService.start(context)
        // after an update only our bar comes back; Hearth Truck itself doesn't jump in front (Dec 15)
        if (!opensOnStart(intent.action, app.settings.value.value.openOnStart)) return
        context.startActivity(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
