package dev.hearthos.tv

import android.content.ComponentName
import android.content.Context
import android.content.Intent

/**
 * Tailscale, the old way to the PC, kept only as the fallback (docs/TAILSCALE-MOVE.md): My Media now reaches your PCs
 * through the Hearth network (Hearth Link's net.forward, assets/tv/route.js), at home or away, with no Tailscale. A
 * sign-in made with a Tailscale address still works through Tailscale when the Hearth network can't reach that PC
 * (an older Hearth Link on it). TCL's TVs block Tailscale from starting by itself after a restart, so Hearth TV
 * (which the TV always opens) asks it to connect when Hearth TV starts, using Tailscale's own "connect" request, only
 * when Tailscale is on the TV. Switched off in Settings › Hearth network › The old way.
 */
object Tailscale {
    const val PKG = "com.tailscale.ipn"

    fun connect(ctx: Context) {
        if (!Apps.installed(ctx, PKG)) return
        try {
            ctx.sendBroadcast(Intent("com.tailscale.ipn.CONNECT_VPN").setComponent(ComponentName(PKG, "com.tailscale.ipn.IPNReceiver")))
            Logs.add("tailscale: asked to connect")
        } catch (e: Exception) { Logs.add("tailscale: ${e.message}") }
    }

    /** Once each time Hearth TV starts, unless switched off (settings media.tailscale). */
    private var done = false
    fun onStart(ctx: Context) {
        if (done) return
        done = true
        val on = try { TvApp.app.settings.read().optJSONObject("media")?.optBoolean("tailscale", true) ?: true } catch (_: Exception) { true }
        if (on) connect(ctx)
    }
}
