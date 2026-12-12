package dev.hearthos.theater

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import android.webkit.WebView
import org.json.JSONObject

/**
 * Reads what a site lists the way a browser shows it, as the PC Theater does (docs/THEATER.md, "How a site's catalog
 * is read"): a hidden web view loads the site's page with the viewer's own cookies and sign-ins and runs the PC
 * Theater's own reader (reader.js, copied from hosts/hearth-theater/src/reader.js into the APK when it's built) once
 * the page has loaded. Nothing else fetches the page; no server, no separate scraper. On a bot check it waits for the
 * check to pass, never running anything on it; when it doesn't pass by itself, the answer says to open the site once.
 *
 * Runs on the main thread (web views live there). One reading at a time per reader.
 */
class CatalogReader(private val ctx: Context, private val readerAsset: String = "theater/reader.js", private val blockAds: () -> Boolean = { true }) {
    /** What a reading gives back: reader.js's own result (to [CatalogRules.sanitize]), or why there is none. */
    sealed class Result {
        data class Read(val raw: JSONObject) : Result()
        data class Failed(val why: String, val botCheck: Boolean = false) : Result()
    }

    private val ui = Handler(Looper.getMainLooper())
    /** This reader's own timeout (the catalog reader's and the searcher's never cancel each other's). */
    private val TOKEN = Any()
    private var web: WebView? = null
    private var finished = true

    private val script: String? by lazy { try { ctx.assets.open(readerAsset).bufferedReader().use { it.readText() } } catch (e: Exception) { TheaterLog.add("theater: no catalog reader in the app (${e.message})"); null } }

    /** Reads [url] ("catalog": the site's rows; "search": only this page's results). [done] is called once, on the main thread. */
    @SuppressLint("SetJavaScriptEnabled", "AddJavascriptInterface")
    fun read(url: String, mode: String = "catalog", timeoutMs: Long = 90_000, done: (Result) -> Unit) { val g = ++gen; ui.post { start(g, url, mode, timeoutMs, done) } }

    /** Counts readings asked for; [stop] counts one too, so a reading asked for just before a stop never starts. */
    private var gen = 0

    @SuppressLint("SetJavaScriptEnabled", "AddJavascriptInterface")
    private fun start(g: Int, url: String, mode: String, timeoutMs: Long, done: (Result) -> Unit) {
        if (g != gen) return
        ui.removeCallbacksAndMessages(TOKEN)
        close()
        val js = script ?: return done(Result.Failed("This copy of the app has no catalog reader. Get the latest in Settings › Updates."))
        finished = false
        var challenge = false
        val w = WebView(ctx.applicationContext)
        web = w
        // a page needs a size to lay its cards out (reader.js looks at what's shown)
        w.layout(0, 0, 1200, 1920)
        TheaterWeb.setup(w, ctx)
        TheaterWeb.background(w)
        val everyFrame = if (blockAds()) TheaterWeb.cleanEveryFrame(w) else false
        fun finish(r: Result) {
            if (finished) return
            finished = true
            ui.removeCallbacksAndMessages(TOKEN)
            ui.post { close() }
            done(r)
        }
        w.addJavascriptInterface(object {
            @JavascriptInterface fun done(json: String) {
                ui.post {
                    val o = try { JSONObject(json) } catch (e: Exception) { null }
                    if (o == null) finish(Result.Failed("The site's list couldn't be read."))
                    else if (o.optString("error").isNotBlank() && (o.optJSONArray("rows")?.length() ?: 0) == 0 && (o.optJSONArray("items")?.length() ?: 0) == 0) finish(Result.Failed("The site's list couldn't be read (${o.optString("error").take(120)})."))
                    else finish(Result.Read(o))
                }
            }
        }, "HearthReader")
        w.webViewClient = object : TheaterWeb.Client(url, everyFrame, blockAds, reopen = { finish(Result.Failed("The site's page stopped loading. Try again.")) }) {
            override fun onPageFinished(view: WebView, url: String?) {
                super.onPageFinished(view, url)
                // a bot check ("Just a moment…", Cloudflare's, DDoS-Guard's): wait for it to pass by itself, untouched
                view.evaluateJavascript(CHALLENGE_JS) { r ->
                    if (r == "true") { challenge = true; TheaterLog.add("theater: a bot check on ${CatalogRules.hostName(url ?: "")}; waiting"); return@evaluateJavascript }
                    view.evaluateJavascript("window.__hearthReaderMode=${JSONObject.quote(mode)};window.__hearthReaderSink=function(o){HearthReader.done(JSON.stringify(o))};\n$js", null)
                }
            }
            override fun failed(code: Int, words: String) { finish(Result.Failed("The site couldn't be reached ($words). Check the internet, then try again.")) }
        }
        w.webChromeClient = TheaterWeb.Chrome()
        ui.postAtTime({
            finish(if (challenge) Result.Failed("The site asks for a bot check. Open it once in Theater, then Refresh now.", botCheck = true) else Result.Failed("The site took too long to list its titles. Try again later."))
        }, TOKEN, android.os.SystemClock.uptimeMillis() + timeoutMs)
        w.loadUrl(url)
    }

    /** Stops a reading (its answer never comes, and its timeout is called off), and one asked for but not started. */
    fun stop() {
        gen++
        finished = true
        ui.removeCallbacksAndMessages(TOKEN)
        close()
    }

    private fun close() {
        web?.let { w -> try { w.stopLoading(); w.removeJavascriptInterface("HearthReader"); w.destroy() } catch (_: Exception) {} }
        web = null
    }

    companion object {
        /** The same signs of a bot check as the PC Theater's rules (hosts/hearth-theater/electron/rules.js). */
        const val CHALLENGE_JS = "(function(){var t=(document.title||'').toLowerCase();return /just a moment|attention required|checking your browser|ddos-guard|please wait while we verify/.test(t)||!!document.querySelector('#challenge-form,#cf-challenge-running,.cf-browser-verification,iframe[src*=\"challenges.cloudflare.com\"],iframe[src*=\"hcaptcha.com\"]')})()"
    }
}
