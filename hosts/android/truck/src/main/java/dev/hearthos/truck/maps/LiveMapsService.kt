package dev.hearthos.truck.maps

import android.content.AttributionSource
import android.content.Context
import android.content.ContextWrapper
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.os.Binder
import android.os.Build
import android.os.Parcel
import android.view.InputDevice
import android.view.InputEvent
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface

/**
 * The live Maps window's helper (board 1's Maps card): a Shizuku user service, so it runs in its own process with
 * the shell's rights (the same as a developer cable), like scrcpy's "new display". It makes a virtual display on the
 * Surface Hearth Truck gives it (Hearth Truck's own SurfaceView), starts Google Maps or Waze on that display, and
 * passes Hearth Truck's touches to that display. Plain Binder calls (see LiveMaps for the client side).
 * Untested on the stereo until the owner tries it; Hearth Truck falls back to split screen when it can't.
 */
class LiveMapsService() : Binder() {
    private var context: Context? = null
    private var display: VirtualDisplay? = null

    /** Shizuku hands the service a Context (API 13 and newer). */
    constructor(context: Context) : this() { this.context = context }

    override fun onTransact(code: Int, data: Parcel, reply: Parcel?, flags: Int): Boolean {
        when (code) {
            DESTROY -> { runCatching { display?.release() }; System.exit(0) }
            START -> {
                data.enforceInterface(DESCRIPTOR)
                val surface = Surface.CREATOR.createFromParcel(data)
                val w = data.readInt(); val h = data.readInt(); val dpi = data.readInt()
                val component = data.readString().orEmpty()
                val r = runCatching { start(surface, w, h, dpi, component) }
                reply?.writeNoException()
                reply?.writeInt(r.getOrDefault(-1))
                reply?.writeString(r.exceptionOrNull()?.let { "${it.javaClass.simpleName}: ${it.message}" }.orEmpty())
                return true
            }
            TOUCH -> {
                data.enforceInterface(DESCRIPTOR)
                val ev = MotionEvent.CREATOR.createFromParcel(data)
                runCatching { inject(ev) }
                ev.recycle()
                return true
            }
            KEY -> {
                data.enforceInterface(DESCRIPTOR)
                val keyCode = data.readInt()
                runCatching { key(keyCode) }
                reply?.writeNoException()
                return true
            }
            LAUNCH -> {
                data.enforceInterface(DESCRIPTOR)
                val component = data.readString().orEmpty()
                val out = runCatching { launch(component) }.getOrElse { it.message.orEmpty() }
                reply?.writeNoException()
                reply?.writeString(out)
                return true
            }
            STOP -> {
                data.enforceInterface(DESCRIPTOR)
                runCatching { display?.release() }
                display = null
                reply?.writeNoException()
                return true
            }
        }
        return super.onTransact(code, data, reply, flags)
    }

    /** A Context that says it's the shell (the display is made in the shell's name, as scrcpy does). */
    private fun shellContext(): Context {
        val base = context ?: systemContext()
        return object : ContextWrapper(base) {
            override fun getPackageName() = "com.android.shell"
            override fun getOpPackageName() = "com.android.shell"
            override fun getAttributionSource(): AttributionSource =
                if (Build.VERSION.SDK_INT >= 31) AttributionSource.Builder(android.os.Process.myUid()).setPackageName("com.android.shell").build() else super.getAttributionSource()
            override fun getApplicationContext(): Context = this
        }
    }

    private fun systemContext(): Context {
        val at = Class.forName("android.app.ActivityThread")
        val current = at.getMethod("currentActivityThread").invoke(null) ?: at.getMethod("systemMain").invoke(null)
        return at.getMethod("getSystemContext").invoke(current) as Context
    }

    private fun start(surface: Surface, w: Int, h: Int, dpi: Int, component: String): Int {
        runCatching { display?.release() }
        val dm = DisplayManager::class.java.getDeclaredConstructor(Context::class.java).apply { isAccessible = true }.newInstance(shellContext()) as DisplayManager
        // public, its own content, takes touches, gone with its windows when released; trusted where Android allows the shell
        val basic = FLAG_PUBLIC or FLAG_OWN_CONTENT_ONLY or FLAG_SUPPORTS_TOUCH or FLAG_DESTROY_CONTENT_ON_REMOVAL
        val trusted = basic or FLAG_TRUSTED or FLAG_OWN_DISPLAY_GROUP or FLAG_ALWAYS_UNLOCKED
        val d = (if (Build.VERSION.SDK_INT >= 33) runCatching { dm.createVirtualDisplay("Hearth Truck Maps", w, h, dpi, surface, trusted) }.getOrNull() else null)
            ?: dm.createVirtualDisplay("Hearth Truck Maps", w, h, dpi, surface, basic)
            ?: error("Android didn't make the display")
        display = d
        val id = d.display.displayId
        // apps that ask for portrait (the stereo's Console) fill the card instead of a letterboxed box with empty space
        // around it (the owner, Dec 12: "make that full screen within its own box")
        runCatching { ProcessBuilder(*fillCommand(id).toTypedArray()).redirectErrorStream(true).start().apply { inputStream.readBytes(); waitFor() } }
        if (component.isNotBlank()) launch(component)
        return id
    }

    /** Starts the maps app on the display (am start --display, as the shell). */
    private fun launch(component: String): String {
        val id = display?.display?.displayId ?: error("no display yet")
        val p = ProcessBuilder("am", "start", "--display", id.toString(), "--activity-clear-task", "-n", component).redirectErrorStream(true).start()
        val out = p.inputStream.bufferedReader().readText()
        p.waitFor()
        return out.trim()
    }

    private val injector: Pair<Any, java.lang.reflect.Method> by lazy {
        val im = runCatching { Class.forName("android.hardware.input.InputManagerGlobal").getMethod("getInstance").invoke(null) }.getOrNull()
            ?: Class.forName("android.hardware.input.InputManager").getMethod("getInstance").invoke(null)
        im!! to im.javaClass.getMethod("injectInputEvent", InputEvent::class.java, Int::class.javaPrimitiveType)
    }

    private fun onDisplay(ev: InputEvent) {
        val id = display?.display?.displayId ?: return
        ev.javaClass.getMethod("setDisplayId", Int::class.javaPrimitiveType).invoke(ev, id)
    }

    private fun inject(ev: MotionEvent) {
        if (display == null) return
        ev.source = InputDevice.SOURCE_TOUCHSCREEN
        onDisplay(ev)
        injector.second.invoke(injector.first, ev, 0)
    }

    private fun key(code: Int) {
        if (display == null) return
        val now = android.os.SystemClock.uptimeMillis()
        for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
            val k = KeyEvent(now, now, action, code, 0, 0, -1, 0, 0, InputDevice.SOURCE_KEYBOARD)
            onDisplay(k)
            injector.second.invoke(injector.first, k, 0)
        }
    }

    companion object {
        /** The shell command that makes the card's display ignore apps' orientation requests (so they fill it). */
        fun fillCommand(displayId: Int): List<String> = listOf("cmd", "window", "set-ignore-orientation-request", "true", "-d", displayId.toString())

        const val DESCRIPTOR = "dev.hearthos.truck.maps.LiveMaps"
        const val START = 1
        const val TOUCH = 2
        const val STOP = 3
        const val LAUNCH = 4
        const val KEY = 5
        /** Shizuku's own "destroy" call when the service is unbound for good. */
        const val DESTROY = 16777115

        // DisplayManager's virtual display flags (some are hidden in the SDK)
        const val FLAG_PUBLIC = 1
        const val FLAG_OWN_CONTENT_ONLY = 1 shl 3
        const val FLAG_SUPPORTS_TOUCH = 1 shl 6
        const val FLAG_DESTROY_CONTENT_ON_REMOVAL = 1 shl 8
        const val FLAG_TRUSTED = 1 shl 10
        const val FLAG_OWN_DISPLAY_GROUP = 1 shl 11
        const val FLAG_ALWAYS_UNLOCKED = 1 shl 12
    }
}
