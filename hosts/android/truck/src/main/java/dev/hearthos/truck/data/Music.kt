package dev.hearthos.truck.data

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Handler
import android.os.Looper
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** What's playing now, from any player that shows "now playing" (its media session). */
data class NowPlaying(
    val pkg: String, val app: String, val title: String, val artist: String, val art: Bitmap?,
    val playing: Boolean, val positionMs: Long, val durationMs: Long, val at: Long, val speed: Float,
    /** What's next (title, artist), as the player shares it; empty when it doesn't (Co-pilot's Up next says so). */
    val queue: List<Pair<String, String>> = emptyList(),
) {
    /** Where it is now (it moves on by itself while playing). */
    fun position(now: Long = android.os.SystemClock.elapsedRealtime()): Long =
        if (!playing || at <= 0) positionMs else (positionMs + ((now - at) * speed).toLong()).coerceIn(0, if (durationMs > 0) durationMs else Long.MAX_VALUE)
}

/** "1:41" for a position or length. */
fun mmss(ms: Long): String { val s = (ms / 1000).coerceAtLeast(0); return "%d:%02d".format(s / 60, s % 60) }

/**
 * The Music card (board 1b): the stereo's media sessions, read through Hearth Truck's notification listener (the same
 * Android permission as the next turn). Nothing is read until that's allowed; the card asks for it.
 */
object Music {
    private val _now = MutableStateFlow<NowPlaying?>(null)
    val now: StateFlow<NowPlaying?> = _now
    /** Every player with a session now (package, name). */
    private val _players = MutableStateFlow<List<Pair<String, String>>>(emptyList())
    val players: StateFlow<List<Pair<String, String>>> = _players
    private var started = false
    private var controllers: List<MediaController> = emptyList()
    private var picked: String? = null
    private val main = Handler(Looper.getMainLooper())
    private val callback = object : MediaController.Callback() {
        override fun onMetadataChanged(metadata: MediaMetadata?) = refresh()
        override fun onPlaybackStateChanged(state: PlaybackState?) = refresh()
        override fun onSessionDestroyed() = refresh()
        override fun onQueueChanged(queue: MutableList<android.media.session.MediaSession.QueueItem>?) = refresh()
    }
    private var appContext: Context? = null

    /** Players people use in the truck, offered under Other player ▾ when they're on the stereo. */
    val KNOWN = listOf(
        "com.spotify.music" to "Spotify", "com.google.android.apps.youtube.music" to "YouTube Music", "com.pandora.android" to "Pandora",
        "com.amazon.mp3" to "Amazon Music", "com.apple.android.music" to "Apple Music", "com.sirius" to "SiriusXM", "com.iheartradio.connect" to "iHeart",
        "au.com.shiftyjelly.pocketcasts" to "Pocket Casts", "com.audible.application" to "Audible",
    )

    fun allowed(ctx: Context) = NavListener.allowed(ctx)

    private fun comp(ctx: Context) = ComponentName(ctx, NavListener::class.java)

    /** Starts reading the sessions once notification access is allowed (safe to call again). */
    fun start(ctx: Context) {
        if (started || !allowed(ctx)) return
        val msm = ctx.getSystemService(Context.MEDIA_SESSION_SERVICE) as? MediaSessionManager ?: return
        appContext = ctx.applicationContext
        runCatching {
            msm.addOnActiveSessionsChangedListener({ list -> watch(list.orEmpty()) }, comp(ctx), main)
            watch(msm.getActiveSessions(comp(ctx)))
            started = true
        }.onFailure { TruckLog.log("music: ${it.message}") }
    }

    private fun watch(list: List<MediaController>) {
        controllers.forEach { runCatching { it.unregisterCallback(callback) } }
        controllers = list
        list.forEach { runCatching { it.registerCallback(callback, main) } }
        refresh()
    }

    private fun label(pkg: String): String = runCatching {
        val pm = appContext!!.packageManager
        pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString()
    }.getOrDefault(KNOWN.firstOrNull { it.first == pkg }?.second ?: pkg)

    private fun current(): MediaController? =
        controllers.firstOrNull { it.packageName == picked } ?: controllers.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING } ?: controllers.firstOrNull()

    fun refresh() {
        _players.value = controllers.map { it.packageName to label(it.packageName) }.distinctBy { it.first }
        val c = current() ?: run { _now.value = null; return }
        val m = c.metadata
        val st = c.playbackState
        _now.value = NowPlaying(
            pkg = c.packageName, app = label(c.packageName),
            title = m?.getString(MediaMetadata.METADATA_KEY_TITLE).orEmpty(),
            artist = m?.getString(MediaMetadata.METADATA_KEY_ARTIST) ?: m?.getString(MediaMetadata.METADATA_KEY_ALBUM_ARTIST).orEmpty(),
            art = m?.getBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART) ?: m?.getBitmap(MediaMetadata.METADATA_KEY_ART) ?: m?.getBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON),
            playing = st?.state == PlaybackState.STATE_PLAYING, positionMs = st?.position ?: 0, durationMs = m?.getLong(MediaMetadata.METADATA_KEY_DURATION) ?: 0,
            at = st?.lastPositionUpdateTime ?: 0, speed = st?.playbackSpeed ?: 1f,
            queue = upNext(c),
        )
    }

    /** The next three in the player's queue (after the one playing), when it shares its queue. */
    private fun upNext(c: MediaController): List<Pair<String, String>> = runCatching {
        val q = c.queue ?: return emptyList()
        val at = c.playbackState?.activeQueueItemId ?: -1L
        val from = q.indexOfFirst { it.queueId == at }.let { if (it < 0) 0 else it + 1 }
        q.drop(from).take(3).map { (it.description.title?.toString().orEmpty()) to (it.description.subtitle?.toString().orEmpty()) }.filter { it.first.isNotBlank() }
    }.getOrDefault(emptyList())

    fun pick(pkg: String) { picked = pkg; refresh() }

    private fun controls() = current()?.transportControls
    fun playPause() { val n = _now.value; if (n?.playing == true) controls()?.pause() else controls()?.play() }
    fun next() { controls()?.skipToNext() }
    fun previous() { controls()?.skipToPrevious() }
    fun seek(ms: Long) { controls()?.seekTo(ms) }

    /** Opens a player (its own app). */
    fun open(ctx: Context, pkg: String): Boolean = runCatching {
        ctx.startActivity(ctx.packageManager.getLaunchIntentForPackage(pkg)!!.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }.isSuccess

    /** Players on this stereo to offer (those with a session first, then the known ones installed). */
    fun choices(ctx: Context): List<Pair<String, String>> {
        val pm = ctx.packageManager
        val installed = KNOWN.filter { pm.getLaunchIntentForPackage(it.first) != null }
        return (_players.value + installed).distinctBy { it.first }
    }
}
