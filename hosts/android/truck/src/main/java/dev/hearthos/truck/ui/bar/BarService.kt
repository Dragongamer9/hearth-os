package dev.hearthos.truck.ui.bar

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import dev.hearthos.truck.MainActivity
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TruckLog

/**
 * Our bar as the stereo's bottom bar (the owner, Dec 12: "now that we disabled the stock bottom bars, ours needs to be
 * the new default bottom bar"): a light foreground service that holds the bar over every app from power-on, without
 * opening Hearth Truck, and keeps it when Hearth Truck is swiped away. It does nothing on its own (no timers, no
 * polling): it only keeps the bar's window, so the CPU stays at rest.
 */
class BarService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val nm = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) nm?.createNotificationChannel(NotificationChannel(CHANNEL, "Our bar", NotificationManager.IMPORTANCE_MIN).apply { setShowBadge(false) })
        val n = (if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL) else @Suppress("DEPRECATION") Notification.Builder(this))
            .setSmallIcon(android.R.drawable.ic_menu_more).setContentTitle("Hearth Truck's bar").setContentText("Your bottom bar over every app").setOngoing(true).build()
        runCatching {
            if (Build.VERSION.SDK_INT >= 34) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) else startForeground(ID, n)
        }.onFailure { TruckLog.log("bar service: couldn't stay in the foreground: ${it.message}") }
        if (!MainActivity.inFront) OverlayBar.show(application as TruckApp)
        TruckLog.log("bar service: up")
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!MainActivity.inFront) OverlayBar.show(application as TruckApp)
        return START_STICKY
    }

    companion object {
        const val CHANNEL = "bar"
        const val ID = 41

        /** Whether the bar's service should run: our bar on and Display over other apps allowed (both checked live). */
        fun wanted(overlayBar: Boolean, allowed: Boolean): Boolean = overlayBar && allowed

        fun start(ctx: Context) {
            val app = ctx.applicationContext as? TruckApp ?: return
            if (!wanted(app.settings.value.value.overlayBar, OverlayBar.allowed(ctx))) return
            runCatching {
                val i = Intent(ctx, BarService::class.java)
                if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(i) else ctx.startService(i)
            }.onFailure { TruckLog.log("bar service: couldn't start: ${it.message}") }
        }

        fun stop(ctx: Context) { runCatching { ctx.stopService(Intent(ctx, BarService::class.java)) } }
    }
}
