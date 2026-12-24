package dev.hearthos.truck.data

import android.app.Notification
import android.content.ComponentName
import android.content.Context
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** The next turn from Google Maps' or Waze's own navigation notification ("Turn right onto Hwy 30", "0.4 mi · 6:12 PM"). */
data class NextTurn(val what: String, val detail: String, val app: String)

/**
 * Reads Google Maps' and Waze's navigation notifications for the Maps tab's next turn and the gauge strip, and lists the
 * stereo's other notifications on the search and quick settings page (AppNotices)
 * (docs/mockups/hearth-truck-fit, board 5). Needs Android's notification access for Hearth Truck, asked on the Maps tab.
 */
class NavListener : NotificationListenerService() {
    override fun onListenerConnected() { here = this; tell() }
    override fun onListenerDisconnected() { here = null; AppNotices.now.value = emptyList() }

    /** Notifications on the search and quick settings page: the ones showing now. */
    private fun tell() { runCatching { AppNotices.read(activeNotifications, packageName) } }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        tell()
        val app = NAV_APPS[sbn.packageName] ?: return
        val x = sbn.notification.extras
        val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
        val text = x.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty()
        turnFrom(title, text, app)?.let { next.value = it }
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        tell()
        if (sbn.packageName in NAV_APPS) next.value = null
    }

    companion object {
        private var here: NavListener? = null
        /** Takes one away in Android too (Clear all, or its own row). */
        fun clear(key: String) { runCatching { here?.cancelNotification(key) } }

        val NAV_APPS = mapOf("com.google.android.apps.maps" to "Google Maps", "com.waze" to "Waze")
        private val next = MutableStateFlow<NextTurn?>(null)
        val turn: StateFlow<NextTurn?> = next

        /** A navigation notification as a next turn; null for Maps' other notifications (no direction words). */
        fun turnFrom(title: String, text: String, app: String): NextTurn? {
            val t = title.trim(); val d = text.trim()
            if (t.isEmpty()) return null
            val looksLikeNav = Regex("""(?i)\b(turn|keep|merge|exit|continue|head|arrive|roundabout|take|slight|u-turn)\b|\d+(\.\d+)?\s?(mi|ft)\b""").containsMatchIn("$t $d")
            return if (looksLikeNav) NextTurn(t, d, app) else null
        }

        fun allowed(context: Context): Boolean =
            (Settings.Secure.getString(context.contentResolver, "enabled_notification_listeners") ?: "").contains(ComponentName(context, NavListener::class.java).flattenToString())
    }
}
