package dev.hearthos.truck.maps

import android.content.ComponentName
import android.content.Context
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.os.IBinder
import android.os.Parcel
import android.view.MotionEvent
import android.view.Surface
import dev.hearthos.truck.BuildConfig
import dev.hearthos.truck.data.TruckLog
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import rikka.shizuku.Shizuku

/** Where the live Maps window is. */
sealed class MapsState(val words: String) {
    data object Off : MapsState("")
    data class NeedsShizuku(val why: String) : MapsState(why)
    data object Starting : MapsState("Opening Maps here…")
    data class Showing(val displayId: Int) : MapsState("")
    data class Failed(val why: String) : MapsState(why)
}

/**
 * The live Maps card (board 1): Google Maps or Waze running on a display of their own, drawn inside Hearth Truck's
 * card and touched there, through LiveMapsService (a Shizuku user service). Without Shizuku the card says why and
 * offers split screen instead.
 */
object LiveMaps : LiveWindow("maps")

/**
 * The stock Chevy screen live in its card (the owner, Dec 12: "can we have it show instead of requiring to open a
 * different app?"): the stereo's Console app on a display of its own, the same way as Maps, in its own helper process.
 * The Console is an ordinary app window (no video surface; bridge job bars-who2), so it draws there like Maps does.
 */
object LiveConsole : LiveWindow("console") {
    /** The card's Expand: the Console fills the main screen (Hearth Truck's own page over everything). */
    val expanded = MutableStateFlow(false)
}

/** One app shown live inside a Hearth Truck card, on its own display (a Shizuku user service per window). */
open class LiveWindow(private val tag: String) {
    private val _state = MutableStateFlow<MapsState>(MapsState.Off)
    val state: StateFlow<MapsState> = _state
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var binder: IBinder? = null
    private var pending: (() -> Unit)? = null
    private var bound = false

    private fun args(ctx: Context) = Shizuku.UserServiceArgs(ComponentName(ctx.packageName, LiveMapsService::class.java.name))
        .daemon(false).processNameSuffix(tag).tag(tag).debuggable(BuildConfig.DEBUG).version(BuildConfig.VERSION_CODE + BuildConfig.BUILD_NUMBER)

    private val conn = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
            binder = service
            pending?.let { p -> pending = null; scope.launch { p() } }
        }
        override fun onServiceDisconnected(name: ComponentName?) {
            binder = null; bound = false
            if (_state.value !is MapsState.Off) _state.value = MapsState.Failed("The Maps helper stopped. Try again.")
        }
    }

    /** Why the live window can't run now (Shizuku not running or not allowed), or null. Checked live. */
    fun whyNot(): String? = runCatching {
        when {
            !Shizuku.pingBinder() -> "Live Maps needs Shizuku running on the stereo (start it in the Shizuku app)."
            Shizuku.checkSelfPermission() != PackageManager.PERMISSION_GRANTED -> "Shizuku is running but hasn't allowed Hearth Truck yet."
            Shizuku.getVersion() < 13 -> "Shizuku is too old for live Maps (needs version 13 or newer)."
            else -> null
        }
    }.getOrElse { "Shizuku isn't installed on the stereo." }

    /** The maps app's own main screen ("package/activity"), or null when it isn't on the stereo. */
    fun component(ctx: Context, pkg: String): String? = ctx.packageManager.getLaunchIntentForPackage(pkg)?.component?.flattenToShortString()

    private fun withService(ctx: Context, run: () -> Unit) {
        val b = binder
        if (b != null && b.isBinderAlive) { scope.launch { run() }; return }
        pending = run
        if (!bound) {
            bound = true
            runCatching { Shizuku.bindUserService(args(ctx), conn) }.onFailure { bound = false; pending = null; _state.value = MapsState.Failed("Couldn't start the Maps helper: ${it.message}") }
        }
    }

    /** Shows the maps app on this surface (the card's size in pixels, the screen's density). */
    fun show(ctx: Context, surface: Surface, w: Int, h: Int, dpi: Int, pkg: String) {
        whyNot()?.let { _state.value = MapsState.NeedsShizuku(it); return }
        val comp = component(ctx, pkg) ?: run { _state.value = MapsState.Failed("That maps app isn't on this stereo."); return }
        showComponent(ctx, surface, w, h, dpi, comp)
    }

    /** Shows one app's screen ("package/activity") on this surface. */
    fun showComponent(ctx: Context, surface: Surface, w: Int, h: Int, dpi: Int, comp: String) {
        lastShow = System.currentTimeMillis()
        whyNot()?.let { _state.value = MapsState.NeedsShizuku(it); return }
        _state.value = MapsState.Starting
        withService(ctx) {
            val b = binder ?: return@withService
            val data = Parcel.obtain(); val reply = Parcel.obtain()
            try {
                data.writeInterfaceToken(LiveMapsService.DESCRIPTOR)
                surface.writeToParcel(data, 0)
                data.writeInt(w); data.writeInt(h); data.writeInt(dpi); data.writeString(comp)
                b.transact(LiveMapsService.START, data, reply, 0)
                reply.readException()
                val id = reply.readInt(); val err = reply.readString().orEmpty()
                _state.value = if (id >= 0) MapsState.Showing(id) else MapsState.Failed("Android wouldn't make the Maps window here: $err")
                TruckLog.log("live $tag: display $id ${err.ifBlank { "" }}")
            } catch (e: Exception) {
                _state.value = MapsState.Failed("The Maps helper didn't answer: ${e.message}")
            } finally { data.recycle(); reply.recycle() }
        }
    }

    /** A touch on the card, for the maps app (one way: it never waits). */
    fun touch(ev: MotionEvent) {
        val b = binder ?: return
        if (_state.value !is MapsState.Showing) return
        val data = Parcel.obtain()
        try {
            data.writeInterfaceToken(LiveMapsService.DESCRIPTOR)
            ev.writeToParcel(data, 0)
            b.transact(LiveMapsService.TOUCH, data, null, IBinder.FLAG_ONEWAY)
        } catch (_: Exception) {
        } finally { data.recycle() }
    }

    /** Back, inside the maps app. */
    fun back() = call(LiveMapsService.KEY) { it.writeInt(android.view.KeyEvent.KEYCODE_BACK) }

    /** Switches the window to another maps app. */
    fun switchTo(ctx: Context, pkg: String) {
        val comp = component(ctx, pkg) ?: return
        call(LiveMapsService.LAUNCH) { it.writeString(comp) }
    }

    @Volatile private var lastShow = 0L

    /** The card went away: the display is let go (the maps app keeps running, as usual). Not when another card just
     *  took the window over (Expand / Shrink swap one view for another). */
    /**
     * Takes the window off. [gone]: the card's picture surface is gone, so the window always goes (a window left on a
     * gone surface kept the maps app and the screen drawing 60 times a second into nothing, which slowed Theater's
     * pages; the owner, Dec 12).
     */
    fun hide(gone: Boolean = false) {
        if (!gone && System.currentTimeMillis() - lastShow < 1500) return
        call(LiveMapsService.STOP) {}
        _state.value = MapsState.Off
    }

    private fun call(code: Int, write: (Parcel) -> Unit) {
        val b = binder ?: return
        scope.launch {
            val data = Parcel.obtain(); val reply = Parcel.obtain()
            try {
                data.writeInterfaceToken(LiveMapsService.DESCRIPTOR); write(data)
                b.transact(code, data, reply, 0); reply.readException()
            } catch (_: Exception) {
            } finally { data.recycle(); reply.recycle() }
        }
    }
}
