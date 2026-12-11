package dev.hearthos.truck.data

import android.content.Context
import java.io.File
import java.util.zip.ZipFile

/**
 * The stereo's own 3D Silverado (its launcher's assets/poly/Lamborghini/Chevrolet.glb), read at run time from the
 * installed launcher (com.szchoiceway.customerui) on the owner's stereo. It's the stereo maker's model, so it's never
 * copied into the app or the repo: only read into memory here and handed to the 3D page. Without it (another stereo,
 * CI) the 3D page uses the owner's own truck.glb. Untested on the stereo until the owner tries it.
 */
object StereoModel {
    const val PKG = "com.szchoiceway.customerui"
    const val ENTRY = "assets/poly/Lamborghini/Chevrolet.glb"
    private const val APK = "/product/app/CustomerUI/CustomerUI.apk"
    @Volatile private var cached: ByteArray? = null

    private fun apk(ctx: Context): String? =
        runCatching { ctx.packageManager.getApplicationInfo(PKG, 0).sourceDir }.getOrNull() ?: APK.takeIf { File(it).canRead() }

    /** Whether the stereo's launcher has its truck (checked live). */
    fun available(ctx: Context): Boolean = apk(ctx)?.let { p -> runCatching { ZipFile(p).use { it.getEntry(ENTRY) != null } }.getOrDefault(false) } ?: false

    /** The model's bytes (read once, kept in memory), or null. Call off the main thread. */
    fun bytes(ctx: Context): ByteArray? = cached ?: apk(ctx)?.let { p ->
        runCatching { ZipFile(p).use { z -> z.getEntry(ENTRY)?.let { e -> z.getInputStream(e).use { it.readBytes() } } } }
            .onFailure { TruckLog.log("stereo model: couldn't read it: ${it.message}") }.getOrNull()
    }?.also { cached = it }
}
