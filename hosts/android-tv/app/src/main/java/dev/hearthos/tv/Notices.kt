package dev.hearthos.tv

import android.app.Notification
import android.content.ComponentName
import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.provider.Settings
import android.service.notification.NotificationListenerService
import org.json.JSONArray
import org.json.JSONObject

/**
 * The other apps' notifications and what they're playing, for search and quick settings, read live from Android's
 * notification access (allowed once, by you, from there). Only shown on this TV: never saved, logged or sent anywhere.
 */
class NoticeListener : NotificationListenerService() {
    override fun onListenerConnected() { here = this }
    override fun onListenerDisconnected() { here = null }

    companion object {
        @Volatile private var here: NoticeListener? = null
        private fun name(ctx: Context) = ComponentName(ctx, NoticeListener::class.java)

        fun allowed(ctx: Context): Boolean = (Settings.Secure.getString(ctx.contentResolver, "enabled_notification_listeners") ?: "").split(":").any { ComponentName.unflattenFromString(it) == name(ctx) }

        /** Allows it through the TV's own adb (Google TV has no page for it); false: Android's page has to do it. */
        fun allow(ctx: Context): Boolean = TvApp.app.adb.shell("cmd notification allow_listener " + name(ctx).flattenToString()).ok && allowed(ctx)

        /** Worth showing: words of its own, not our own, not a service's "running" note, a group's summary or a player's controls. */
        fun worthShowing(own: Boolean, title: String, flags: Int, category: String?, ongoing: Boolean): Boolean =
            !own && title.isNotBlank() && !ongoing && flags and Notification.FLAG_GROUP_SUMMARY == 0 && category !in setOf("transport", "service", "navigation")

        fun list(ctx: Context): JSONArray {
            val out = JSONArray()
            val l = here ?: return out
            val shown = try { l.activeNotifications } catch (_: Exception) { null } ?: return out
            for (n in shown) {
                val x = n.notification.extras
                val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
                if (!worthShowing(n.packageName == ctx.packageName, title, n.notification.flags, n.notification.category, n.isOngoing)) continue
                val app = try { ctx.packageManager.getApplicationLabel(ctx.packageManager.getApplicationInfo(n.packageName, 0)).toString() } catch (_: Exception) { "" }
                out.put(JSONObject().put("key", n.key).put("app", app).put("title", title).put("text", x.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty())
                    .put("clearable", n.isClearable).put("opens", n.notification.contentIntent != null))
            }
            return out
        }

        fun open(key: String): Boolean = try { here?.activeNotifications?.firstOrNull { it.key == key }?.notification?.contentIntent?.let { it.send(); true } ?: false } catch (_: Exception) { false }
        fun clear(key: String) { try { here?.cancelNotification(key) } catch (_: Exception) {} }

        private fun player(ctx: Context): MediaController? = if (here == null) null else try {
            val all = ctx.getSystemService(MediaSessionManager::class.java).getActiveSessions(name(ctx)).filter { it.packageName != ctx.packageName && it.metadata != null }
            all.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING } ?: all.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PAUSED }
        } catch (_: Exception) { null }

        /** What another app is playing: {title, by, app, playing} or null. */
        fun playing(ctx: Context): JSONObject? {
            val c = player(ctx) ?: return null
            val m = c.metadata ?: return null
            fun t(k: String) = m.getString(k).orEmpty()
            val app = try { ctx.packageManager.getApplicationLabel(ctx.packageManager.getApplicationInfo(c.packageName, 0)).toString() } catch (_: Exception) { "" }
            val title = t(MediaMetadata.METADATA_KEY_TITLE).ifBlank { t(MediaMetadata.METADATA_KEY_DISPLAY_TITLE) }.ifBlank { app }
            if (title.isBlank()) return null
            return JSONObject().put("title", title).put("by", t(MediaMetadata.METADATA_KEY_ARTIST).ifBlank { t(MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE) }).put("app", app)
                .put("playing", c.playbackState?.state == PlaybackState.STATE_PLAYING)
        }

        fun press(ctx: Context, what: String): Boolean {
            val c = player(ctx)?.transportControls ?: return false
            when (what) { "play" -> c.play(); "pause" -> c.pause(); "next" -> c.skipToNext(); "prev" -> c.skipToPrevious(); else -> return false }
            return true
        }
    }
}

/**
 * What your devices sent to this TV since it started (Send to TV), for Notifications. While Quiet is on, what's sent waits
 * here instead of coming to the front and playing; Play on its row plays it.
 */
object SentItems {
    private const val MOST = 20
    private val items = ArrayList<JSONObject>()
    private var n = 0

    /** [event] is what the page gets to play it ({type: sent | theaterAdded, ...}). */
    @Synchronized fun add(from: String, title: String, held: Boolean, event: JSONObject) {
        items.add(0, JSONObject().put("key", "sent" + ++n).put("from", from).put("title", title.ifBlank { "a link" }).put("held", held).put("event", event))
        while (items.size > MOST) items.removeAt(items.size - 1)
    }

    /** Newest first, without the addresses in them. */
    @Synchronized fun list(): JSONArray = JSONArray().also { a -> items.forEach { x -> a.put(JSONObject().put("key", x.getString("key")).put("from", x.getString("from")).put("title", x.getString("title")).put("held", x.getBoolean("held"))) } }
    /** What to play for a row, which leaves the list with it. */
    @Synchronized fun take(key: String): JSONObject? = items.firstOrNull { it.getString("key") == key }?.let { items.remove(it); it.getJSONObject("event") }
    @Synchronized fun clear() { items.clear() }
}
