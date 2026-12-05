package dev.hearthos.truck.update

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/** A version on GitHub: its number, whether it's a test version, what's new, its APK and checksum file. */
data class Release(val version: String, val test: Boolean, val notes: String, val apkUrl: String, val sumsUrl: String?)

/** "1.18.2" is newer than "1.18.1"; "1.18.10" than "1.18.9"; anything after a dash (-test) is ignored. */
fun newer(a: String, b: String): Boolean {
    fun parts(v: String) = v.substringBefore('-').trimStart('v').split('.').map { it.toIntOrNull() ?: 0 }
    val (x, y) = parts(a) to parts(b)
    for (i in 0 until maxOf(x.size, y.size)) {
        val d = (x.getOrElse(i) { 0 }) - (y.getOrElse(i) { 0 })
        if (d != 0) return d > 0
    }
    return false
}

const val TAG_PREFIX = "truck-"

/** The newest release as the small file a release writes says ({"tag","version","test","apk","sums"}). */
fun latestFrom(json: String): Release? {
    val j = JSONObject(json)
    val apk = j.optString("apk").ifEmpty { return null }
    return Release(j.optString("version").ifEmpty { j.optString("tag").removePrefix(TAG_PREFIX) }, j.optBoolean("test"), "", apk, j.optString("sums").ifEmpty { null })
}

/** The releases GitHub lists (newest first) as [Release]s: those with an APK. */
fun releasesFrom(json: String): List<Release> {
    val a = JSONArray(json)
    return (0 until a.length()).mapNotNull { i ->
        val r = a.getJSONObject(i)
        if (r.optBoolean("draft")) return@mapNotNull null
        val assets = r.optJSONArray("assets") ?: JSONArray()
        var apk: String? = null
        var sums: String? = null
        for (k in 0 until assets.length()) {
            val s = assets.getJSONObject(k)
            val name = s.optString("name")
            if (name.endsWith(".apk")) apk = s.optString("browser_download_url")
            if (name.equals("SHA256SUMS.txt", true)) sums = s.optString("browser_download_url")
        }
        // Hearth Truck's releases live in Hearth OS's repo, tagged truck-<version>; everything else there is Hearth OS's.
        val tag = r.optString("tag_name")
        if (!tag.startsWith(TAG_PREFIX)) return@mapNotNull null
        apk?.let { Release(tag.removePrefix(TAG_PREFIX), r.optBoolean("prerelease"), r.optString("body"), it, sums) }
    }
}

/** A test build's number ("1.18.1-test.5" is 5), 0 for a main release. */
fun testNumber(v: String): Int = v.substringAfter("-test.", "").toIntOrNull() ?: 0

/**
 * Whether a release is newer than what's running: a higher version, or the same version's later test build (each
 * build knows its own number, [BuildConfig.BUILD_NUMBER], which a test release's tag carries).
 */
fun isUpdate(release: String, current: String, myBuild: Int): Boolean =
    newer(release, current) || (!newer(current, release) && testNumber(release) > myBuild)

/** Hearth Truck's tags from GitHub's matching-refs answer, newest first. */
fun truckTags(json: String): List<String> {
    val a = JSONArray(json)
    val tags = (0 until a.length()).map { a.getJSONObject(it).optString("ref").removePrefix("refs/tags/") }.filter { it.startsWith(TAG_PREFIX) }
    return tags.sortedWith { x, y ->
        val vx = x.removePrefix(TAG_PREFIX); val vy = y.removePrefix(TAG_PREFIX)
        when { newer(vx, vy) -> -1; newer(vy, vx) -> 1; else -> testNumber(vy) - testNumber(vx) }
    }
}

/** The newest release for a channel: Main takes only full releases; Test takes test ones too. */
fun pick(releases: List<Release>, channel: String): Release? =
    releases.filter { channel == "test" || !it.test }.maxWithOrNull { a, b -> if (newer(a.version, b.version)) 1 else if (newer(b.version, a.version)) -1 else 0 }

/** The checksum a SHA256SUMS.txt gives a file name. */
fun sumFor(sums: String, file: String): String? = sums.lines().map { it.trim().split(Regex("\\s+")) }.firstOrNull { it.size >= 2 && it.last().trimStart('*') == file }?.first()?.lowercase()

sealed class UpdateState(val words: String) {
    data object Idle : UpdateState("")
    data object Checking : UpdateState("Checking GitHub…")
    data class UpToDate(val version: String) : UpdateState("Up to date ($version)")
    data class Available(val release: Release) : UpdateState("${release.version} is ready${if (release.test) " (test)" else ""}")
    data class Downloading(val pct: Int) : UpdateState("Downloading… $pct%")
    data object Installing : UpdateState("Installing: confirm on the screen")
    data class Failed(val why: String) : UpdateState(why)
}

/**
 * Updates from the app's GitHub releases (in Hearth OS's repo, Dragongamer9/hearth-os, tagged truck-<version>), Main or Test: checks, downloads,
 * checks the download against SHA256SUMS.txt, and hands it to Android's installer (which asks the person to
 * confirm). A failed check never installs anything; the version there keeps running.
 */
class Updater(private val context: Context, private val current: String, private val myBuild: Int = 0) {
    private val _state = MutableStateFlow<UpdateState>(UpdateState.Idle)
    val state: StateFlow<UpdateState> = _state

    suspend fun check(channel: String) = withContext(Dispatchers.IO) {
        _state.value = UpdateState.Checking
        _state.value = runCatching {
            // First the small file each release writes (a plain file: no limit on how often it's asked).
            val quick = runCatching { latestFrom(get("https://raw.githubusercontent.com/$REPO/truck-updates/latest-$channel.json?n=${System.currentTimeMillis()}")) }.getOrNull()
            if (quick != null) {
                return@runCatching if (isUpdate(quick.version, current, myBuild)) UpdateState.Available(quick) else UpdateState.UpToDate(current)
            }
            // Hearth OS's repo has hundreds of releases, so Hearth Truck's are found by their tags, newest first.
            val tags = truckTags(get("https://api.github.com/repos/$REPO/git/matching-refs/tags/$TAG_PREFIX"))
                .filter { channel == "test" || testNumber(it) == 0 }
            val best = tags.take(4).firstNotNullOfOrNull { tag ->
                runCatching { releasesFrom("[" + get("https://api.github.com/repos/$REPO/releases/tags/$tag") + "]").firstOrNull() }.getOrNull()
            }
            when {
                best == null -> UpdateState.UpToDate(current)
                isUpdate(best.version, current, myBuild) -> UpdateState.Available(best)
                else -> UpdateState.UpToDate(current)
            }
        }.getOrElse { UpdateState.Failed("Couldn't reach GitHub (${it.message ?: "no internet"}). Try again when the screen is online.") }
    }

    suspend fun install(r: Release) = withContext(Dispatchers.IO) {
        try {
            val sums = r.sumsUrl?.let { get(it) } ?: throw IllegalStateException("this release has no checksum file, so it isn't installed")
            val name = r.apkUrl.substringAfterLast('/')
            val want = sumFor(sums, name) ?: throw IllegalStateException("the checksum file doesn't list $name")
            val file = File(context.cacheDir, "update.apk")
            download(r.apkUrl, file)
            val got = sha256(file)
            if (got != want) {
                file.delete()
                throw IllegalStateException("the download didn't match its checksum; nothing was installed")
            }
            _state.value = UpdateState.Installing
            val installer = context.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            val id = installer.createSession(params)
            installer.openSession(id).use { s ->
                file.inputStream().use { input -> s.openWrite("hearth-truck", 0, file.length()).use { out -> input.copyTo(out); s.fsync(out) } }
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
                val pi = PendingIntent.getBroadcast(context, id, Intent(context, InstallResult::class.java), flags)
                s.commit(pi.intentSender)
            }
        } catch (e: Exception) {
            _state.value = UpdateState.Failed("Not updated: ${e.message}")
        }
    }

    private fun get(url: String): String {
        val c = URL(url).openConnection() as HttpURLConnection
        c.setRequestProperty("Accept", "application/vnd.github+json")
        c.setRequestProperty("User-Agent", "hearth-truck")
        c.connectTimeout = 10_000; c.readTimeout = 20_000
        try {
            if (c.responseCode !in 200..299) throw IllegalStateException("GitHub said ${c.responseCode}")
            return c.inputStream.bufferedReader().readText()
        } finally { c.disconnect() }
    }

    private fun download(url: String, to: File) {
        val c = URL(url).openConnection() as HttpURLConnection
        c.instanceFollowRedirects = true
        c.setRequestProperty("User-Agent", "hearth-truck")
        try {
            if (c.responseCode !in 200..299) throw IllegalStateException("the download failed (${c.responseCode})")
            val total = c.contentLengthLong
            c.inputStream.use { input ->
                to.outputStream().use { out ->
                    val buf = ByteArray(64 * 1024)
                    var got = 0L
                    while (true) {
                        val n = input.read(buf); if (n < 0) break
                        out.write(buf, 0, n); got += n
                        if (total > 0) _state.value = UpdateState.Downloading((got * 100 / total).toInt())
                    }
                }
            }
        } finally { c.disconnect() }
    }

    companion object {
        const val REPO = "Dragongamer9/hearth-os"
        fun sha256(f: File): String {
            val md = MessageDigest.getInstance("SHA-256")
            f.inputStream().use { i -> val b = ByteArray(64 * 1024); while (true) { val n = i.read(b); if (n < 0) break; md.update(b, 0, n) } }
            return md.digest().joinToString("") { "%02x".format(it) }
        }
    }
}

/** Android's answer from the installer: asks the person to confirm, or says what went wrong. */
class InstallResult : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -999)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirm = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                confirm?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)?.let { context.startActivity(it) }
            }
            PackageInstaller.STATUS_SUCCESS -> {}
            else -> lastProblem = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "Android didn't install the update"
        }
    }

    companion object {
        @Volatile var lastProblem: String? = null
    }
}
