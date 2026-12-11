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
    /** Spots a fill-up from the fuel level (see FillUpDetector). */
    val fills = dev.hearthos.truck.data.FillUpDetector()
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

    /** What the stereo's door pop-up setting did last (Settings shows it); null until it's been tried. */
    val doorPopup = kotlinx.coroutines.flow.MutableStateFlow<String?>(null)

    override fun onCreate() {
        super.onCreate()
        dev.hearthos.truck.data.TruckLog.init(java.io.File(filesDir, "logs"))
        dev.hearthos.truck.data.TruckLog.catchCrashes()
        dev.hearthos.truck.data.TruckLog.log("Hearth Truck ${BuildConfig.VERSION_NAME} started on ${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}, Android ${android.os.Build.VERSION.RELEASE}")
        settings = SettingsStore(filesDir)
        logbook = Logbook(filesDir)
        obd = ObdLink(scope)
        recorder = Recorder(java.io.File(filesDir, "recordings"))
        laptop = dev.hearthos.truck.stream.Laptop(this)
        // Hearth Link (kind "truck"): Hearth Stream from your PCs, and PC Remote Play's My PCs › Your truck.
        runCatching { dev.hearthos.truck.link.HearthLink.start(this) }.onFailure { dev.hearthos.truck.data.TruckLog.log("hearth link: ${it.message}") }
        updater = Updater(this, BuildConfig.VERSION_NAME.substringBefore("-"), BuildConfig.BUILD_NUMBER)
        // Look for the CAN box once at start (and again from Find truck data).
        scope.launch(Dispatchers.IO) {
            canFound.value = runCatching { CanProbe.look() }.onFailure { dev.hearthos.truck.data.TruckLog.log("CAN box look failed: ${it.message}") }.getOrNull()
            canFound.value?.let { f -> dev.hearthos.truck.data.TruckLog.log("CAN box: ${f.words}; lines ${f.ports.joinToString { p -> "${p.path}${if (p.readable) "" else " (locked)"}" }}; settings ${f.properties.size}") }
        }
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
        scope.launch(Dispatchers.IO) {
            kotlinx.coroutines.delay(20_000)
            repeat(20) {
                if (dev.hearthos.truck.data.StereoKeys.shizuku()) {
                    val s = settings.value.value
                    val (d, words) = dev.hearthos.truck.data.StockBars.startupCheck(filesDir, s.stockBarsOffAtRestart, s.overlayBar && dev.hearthos.truck.ui.bar.OverlayBar.allowed(this@TruckApp))
                    if (d == dev.hearthos.truck.data.StockBars.Startup.PutBack || d == dev.hearthos.truck.data.StockBars.Startup.Noted) settings.change { copy(stockBarsOffAtRestart = false) }
                    if (words != null) stockBars.value = words
                    return@launch
                }
                kotlinx.coroutines.delay(15_000)
            }
        }
        // The stereo's own door pop-up matches Settings' switch (once Shizuku is up; tries for a few minutes after start)
        scope.launch(Dispatchers.IO) {
            repeat(20) {
                if (dev.hearthos.truck.data.StereoKeys.shizuku()) {
                    doorPopup.value = dev.hearthos.truck.data.StereoDoorPopup.apply(filesDir, settings.value.value.hideStereoDoorPopup)
                    return@launch
                }
                kotlinx.coroutines.delay(15_000)
            }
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
                // a fill-up, saved by itself when the fuel jumps while parked (fuel comes from the OBD-II adapter)
                fills.step(r.updatedAt, r.fuelPct, r.speedMph)?.let { pct ->
                    val gal = pct / 100 * settings.value.value.tankGal
                    logbook.addFillUp(dev.hearthos.truck.data.FillUp(r.updatedAt, gal, 0.0, r.odometerMi, auto = true, place = place.value))
                    dev.hearthos.truck.data.TruckLog.log("fill-up saved by itself: %.1f gal".format(gal))
                    if (settings.value.value.speakWarnings) say("Fill-up saved, %.0f gallons. Add the price on the Trip page.".format(gal))
                }
                synchronized(meter) { meter.step(r.updatedAt, r.speedMph, r.fuelGph, place.value) }?.let { done -> logbook.addTrip(done.copy(trailer = logbook.activeTrailer.value)) }
                val s = settings.value.value
                val now = warnings(r, s, logbook.activeTrailer.value.isNotEmpty())
                if (s.speakWarnings) now.filter { it.key !in spoken }.forEach { say(it.title) }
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
        // The OBD-II adapter it was last paired with reconnects by itself.
        val addr = settings.value.value.obdAddress
        if (addr.isNotEmpty()) runCatching { obd.paired().firstOrNull { it.address == addr }?.let { obd.connect(it) } }
        else if (settings.value.value.obdOwnLink) Unit // OwnWifiLink joins the adapter and connects the OBD link itself
        else if (settings.value.value.obdWifi.isNotEmpty() || settings.value.value.obdSsid.isNotEmpty()) obd.connectWifi(this, settings.value.value.obdWifi, settings.value.value.obdSsid, settings.value.value.obdPass)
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
        }
        gpsOn.value = runCatching { lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, 2000L, 5f, listener, Looper.getMainLooper()) }.isSuccess
        if (gpsOn.value) gpsListener = listener
    }

    private fun say(text: String) {
        val t = tts
        if (t == null) {
            tts = TextToSpeech(this) { ok -> if (ok == TextToSpeech.SUCCESS) tts?.speak(text, TextToSpeech.QUEUE_ADD, null, text) }
        } else t.speak(text, TextToSpeech.QUEUE_ADD, null, text)
    }
}

/** Opens Hearth Truck when the head unit starts (the truck starts), when Settings › Open when the truck starts is on. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as? TruckApp ?: return
        if (!app.settings.value.value.openOnStart) return
        context.startActivity(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
