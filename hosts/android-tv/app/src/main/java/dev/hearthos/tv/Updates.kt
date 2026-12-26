package dev.hearthos.tv

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Hearth TV updating itself from inside the app (Settings › Updates). Each version is a GitHub release of its own in Hearth
 * OS's repo, tagged tv-v<version>, with hearth-tv-<version>.apk (android-tv.yml makes it). It's found by its tag: the repo
 * gets a dozen Store releases a day, so 1.18.1 (Dec 11, 2026) was far below the 15 newest and no TV ever saw it. With adb reachable the update installs by itself (Install
 * updates by themselves on); otherwise Android's own install screen asks.
 */
object Updates {
    private const val REPO = "https://api.github.com/repos/Dragongamer9/hearth-os"
    private val TAG = Regex("""^refs/tags/tv-v(\d+(?:\.\d+){0,2})$""")
    private val NAME = Regex("""^hearth-tv-(\d+(?:\.\d+){0,2})\.apk$""")

    fun newer(a: String, b: String): Boolean {
        val x = a.split(".").map { it.toIntOrNull() ?: 0 }; val y = b.split(".").map { it.toIntOrNull() ?: 0 }
        for (i in 0 until maxOf(x.size, y.size)) { val d = x.getOrElse(i) { 0 } - y.getOrElse(i) { 0 }; if (d != 0) return d > 0 }
        return false
    }

    /** The versions tagged tv-v…, newest first (from GitHub's list of tags). */
    fun versions(tags: String): List<String> {
        val a = JSONArray(tags)
        return (0 until a.length()).mapNotNull { TAG.find(a.getJSONObject(it).optString("ref"))?.groupValues?.get(1) }
            .distinct().sortedWith { x, y -> if (newer(x, y)) -1 else if (newer(y, x)) 1 else 0 }
    }

    /** A release's Hearth TV for this version; null when it's a draft, a test, or hasn't got its file yet. */
    fun apkOf(r: JSONObject, version: String): String? {
        if (r.optBoolean("draft") || r.optBoolean("prerelease")) return null
        val assets = r.optJSONArray("assets") ?: return null
        return (0 until assets.length()).map { assets.getJSONObject(it) }
            .firstOrNull { NAME.find(it.optString("name"))?.groupValues?.get(1) == version }?.optString("browser_download_url")?.takeIf { it.isNotBlank() }
    }

    /** {current, latest, url, newer} or {error}. */
    fun check(): JSONObject {
        val cur = BuildConfig.VERSION_NAME.removeSuffix("-debug")
        return try {
            val json = mapOf("Accept" to "application/vnd.github+json")
            val (code, body) = Net.get("$REPO/git/matching-refs/tags/tv-v", headers = json)
            if (code != 200) return JSONObject().put("current", cur).put("error", "GitHub answered $code")
            var best: String? = null; var url: String? = null
            // the newest that is really published (one being made, or taken back, is passed over)
            for (v in versions(body).take(4)) {
                val (c, rel) = Net.get("$REPO/releases/tags/tv-v$v", headers = json)
                val u = if (c == 200) apkOf(JSONObject(rel), v) else null
                if (u != null) { best = v; url = u; break }
            }
            JSONObject().put("current", cur).put("latest", best ?: cur).put("url", url ?: "").put("newer", best != null && newer(best, cur))
        } catch (e: Exception) {
            JSONObject().put("current", cur).put("error", "Couldn't reach GitHub: ${e.message}")
        }
    }

    /** Downloads [url] and installs it: through adb when it can (no questions), otherwise Android's install screen. */
    fun install(ctx: Context, url: String, onProgress: (Int) -> Unit): JSONObject {
        val f = File(ctx.cacheDir, "updates/hearth-tv.apk")
        Net.download(url, f) { got, total -> if (total > 0) onProgress((got * 100 / total).toInt()) }
        val adb = TvApp.app.adb
        if (adb.reachable()) {
            val r = adb.install(f)
            if (r.ok) { Logs.add("updates: installed through adb"); return JSONObject().put("ok", true).put("how", "adb") }
            Logs.add("updates: adb install failed: ${r.out}")
        }
        if (Build.VERSION.SDK_INT >= 26 && !ctx.packageManager.canRequestPackageInstalls()) {
            ctx.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + ctx.packageName)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return JSONObject().put("ok", false).put("message", "Allow Hearth TV to install updates, then try again")
        }
        val uri = FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f)
        ctx.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
        return JSONObject().put("ok", true).put("how", "android")
    }
}
