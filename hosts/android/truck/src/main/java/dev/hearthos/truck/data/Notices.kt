package dev.hearthos.truck.data

import android.app.Notification
import android.service.notification.StatusBarNotification
import kotlinx.coroutines.flow.MutableStateFlow

/** One thing in Notifications (search and quick settings): from the truck, Hearth, your PC's printer, or an app on the stereo. */
data class Notice(
    val key: String,
    val icon: String,
    val title: String,
    val about: String,
    /** The button's word, and what it does; the row itself does `open`. */
    val button: String,
    val act: () -> Unit,
    val open: () -> Unit = act,
    /** Its words when it was hidden come back when they change (a tire that's lower, a newer version). */
    val stamp: String = title,
)

/**
 * The notifications the other apps on the stereo have posted, read live from Android's notification access (the same
 * permission Music and the next turn use). Only shown on this screen: never saved, logged or sent anywhere.
 */
object AppNotices {
    data class Posted(val key: String, val pkg: String, val title: String, val text: String, val clearable: Boolean, val open: (() -> Unit)?)

    val now = MutableStateFlow<List<Posted>>(emptyList())

    /** Worth showing: words of its own, not our own, not a service's "running" note, a group's summary or a player's controls. */
    fun worthShowing(own: Boolean, title: String, flags: Int, category: String?, ongoing: Boolean): Boolean =
        !own && title.isNotBlank() && !ongoing && flags and Notification.FLAG_GROUP_SUMMARY == 0 &&
            category !in setOf(Notification.CATEGORY_TRANSPORT, Notification.CATEGORY_SERVICE, Notification.CATEGORY_NAVIGATION)

    fun read(list: Array<StatusBarNotification>?, ownPkg: String) {
        now.value = list.orEmpty().mapNotNull { n ->
            val x = n.notification.extras
            val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
            if (!worthShowing(n.packageName == ownPkg, title, n.notification.flags, n.notification.category, n.isOngoing)) return@mapNotNull null
            Posted(n.key, n.packageName, title, x.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty(), n.isClearable, n.notification.contentIntent?.let { i -> { runCatching { i.send() }; Unit } })
        }
    }
}

/** What Clear all and Later put away, until it changes (this drive only; a warning that gets worse comes back). */
object HiddenNotices {
    val hidden = MutableStateFlow<Map<String, String>>(emptyMap())
    fun hide(n: Notice) { hidden.value = hidden.value + (n.key to n.stamp) }
    fun showing(all: List<Notice>, hidden: Map<String, String>): List<Notice> = all.filter { hidden[it.key] != it.stamp }
}
