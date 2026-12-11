package dev.hearthos.truck.data

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.io.File
import java.util.zip.ZipFile

/**
 * The stereo's own 3D Silverado (its launcher's assets/poly/Lamborghini/Chevrolet.glb), read at run time from the
 * installed launcher (com.szchoiceway.customerui, /product/app/CustomerUI/CustomerUI.apk, 310 MB) on the owner's
 * stereo. It's the stereo maker's model, so it's never copied into the app or the repo: only the one entry is
 * streamed out of the APK into memory and handed to the 3D page. Without it (another stereo, CI) the 3D page uses the
 * owner's own truck.glb, and Your truck says which one it shows and why.
 */
object StereoModel {
    const val PKG = "com.szchoiceway.customerui"
    const val ENTRY = "assets/poly/Lamborghini/Chevrolet.glb"
    const val APK = "/product/app/CustomerUI/CustomerUI.apk"
    @Volatile private var cached: ByteArray? = null
    @Volatile private var whyNot: String? = null

    /** Which model the 3D truck shows now: null not drawn yet; else (the stereo's?, the words for Your truck). */
    private val state = MutableStateFlow<Pair<Boolean, String>?>(null)
    val shown: StateFlow<Pair<Boolean, String>?> = state

    /** The words for Your truck, from what the 3D page loaded ("stereo"/"own") and why the stereo's wasn't used. */
    fun words(stereo: Boolean, why: String?): String =
        if (stereo) "The stereo's own model" else "Your truck model (the stereo's wasn't found: ${why?.ifBlank { null } ?: "not on this stereo"})"

    /** What the 3D page reports (truck.html: which model it drew, and why not the stereo's). */
    fun report(which: String, why: String?) {
        val stereo = which == "stereo"
        val w = if (stereo) null else (why?.ifBlank { null } ?: whyNot)
        state.value = stereo to words(stereo, w)
        TruckLog.log("3D truck: ${if (stereo) "the stereo's own model" else "own truck.glb"}${w?.let { " ($it)" } ?: ""}")
    }

    /** The launcher's APK on this stereo: its installed path, else the fixed one when it's readable; or why not. */
    private fun apk(ctx: Context): Pair<String?, String?> {
        val installed = runCatching { ctx.packageManager.getApplicationInfo(PKG, 0).sourceDir }
        installed.getOrNull()?.let { if (File(it).canRead()) return it to null }
        if (File(APK).canRead()) return APK to null
        return null to (if (installed.isFailure) "the stereo's launcher ($PKG) isn't installed" else "its launcher's file can't be read")
    }

    /** Whether the stereo's launcher has its truck (checked live; the zip's directory only, not the 310 MB). */
    fun available(ctx: Context): Boolean {
        val (p, why) = apk(ctx)
        if (p == null) { whyNot = why; return false }
        val ok = runCatching { ZipFile(p).use { it.getEntry(ENTRY) != null } }
        if (ok.getOrDefault(false)) return true
        whyNot = ok.exceptionOrNull()?.let { "the launcher's file couldn't be opened: ${it.message}" } ?: "the launcher has no Chevrolet.glb"
        TruckLog.log("stereo model: $whyNot")
        return false
    }

    /** The model's bytes (only that entry streamed out of the APK, read once, kept in memory), or null. Off the main thread. */
    fun bytes(ctx: Context): ByteArray? = cached ?: apk(ctx).first?.let { p ->
        runCatching { ZipFile(p).use { z -> z.getEntry(ENTRY)?.let { e -> z.getInputStream(e).use { it.readBytes() } } } }
            .onSuccess { TruckLog.log("stereo model: read ${it?.size ?: 0} bytes from $p") }
            .onFailure { whyNot = "it couldn't be read: ${it.message}"; TruckLog.log("stereo model: couldn't read it: ${it.message}") }.getOrNull()
    }?.also { cached = it }

    /** Why the stereo's model isn't used (last seen), or null. */
    fun why(): String? = whyNot
}
