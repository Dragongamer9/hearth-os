package dev.hearthos.theater

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Message
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import kotlin.concurrent.thread

/**
 * Theater's website viewer, the parts Hearth TV and Hearth Truck share (the owner, Nov 21: videos on the saved links
 * didn't load, showed an error screen, went to a random other website or played black; pop-ups with QR codes and VPN
 * deals): the device's own Chrome as the user agent (no "; wv", which some players refuse), pages from http and https
 * mixed, other sites' players' cookies, pop-ups never opened, where a page may go decided by [WebNav], ads stopped by
 * [AdBlock] and other sites' layers over a video taken away in every frame.
 */
object TheaterWeb {
    /** The web view's settings for a website in Theater. [fallbackUa]: the app's own user agent without its name. */
    fun setup(web: WebView, ctx: Context, fallbackUa: String = WebNav.FALLBACK_UA) {
        with(web.settings) {
            javaScriptEnabled = true; domStorageEnabled = true; mediaPlaybackRequiresUserGesture = false
            userAgentString = WebNav.userAgent(try { WebSettings.getDefaultUserAgent(ctx) } catch (_: Exception) { null }, fallbackUa)
            mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            setSupportMultipleWindows(true)
            javaScriptCanOpenWindowsAutomatically = false
            loadWithOverviewMode = true; useWideViewPort = true
        }
        try { CookieManager.getInstance().setAcceptThirdPartyCookies(web, true) } catch (_: Exception) {}
        web.setBackgroundColor(Color.BLACK)
    }

    /**
     * A hidden page (the catalog reader): its videos never play by themselves and its renderer gives way to the page
     * being watched, so reading a site never slows Theater's viewer.
     */
    fun background(web: WebView) {
        web.settings.mediaPlaybackRequiresUserGesture = true
        if (android.os.Build.VERSION.SDK_INT >= 26) runCatching { web.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_WAIVED, true) }
    }

    /** The page being watched: its renderer stays important while it's on the screen. */
    fun foreground(web: WebView) {
        if (android.os.Build.VERSION.SDK_INT >= 26) runCatching { web.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_IMPORTANT, false) }
    }

    /** Reads the ad list off the window's thread (a few hundred milliseconds for the whole list). */
    fun loadAds(ctx: Context, asset: String) { thread(isDaemon = true) { AdBlock.load(ctx.applicationContext, asset) } }

    /** The page cleaner put into every frame before the page's own scripts; false when this WebView can't (then
     *  [Client] runs it on each finished page instead). */
    fun cleanEveryFrame(web: WebView): Boolean = try {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) { WebViewCompat.addDocumentStartJavaScript(web, AdBlock.CLEAN_JS, setOf("*")); true } else false
    } catch (e: Exception) { TheaterLog.add("adblock: no page cleaner in every frame (${e.message})"); false }

    /**
     * Where the page may go, what it may load, and its renderer coming back after a crash. [startUrl]: the page it opens
     * on; [blockAds]: the ad blocker is on (Hearth TV's always is; Hearth Truck's has a switch); [reopen]: open this
     * address again in a new view (the old renderer stopped); [page]: a page started (its address).
     */
    open class Client(startUrl: String, private val everyFrame: Boolean, private val blockAds: () -> Boolean = { true }, private val reopen: (String?) -> Unit, private val page: (String) -> Unit = {}) : WebViewClient() {
        /** The page's own site (never blocked), kept here because the ad check runs off the window's thread. */
        @Volatile var pageSite: String = WebNav.site(Uri.parse(startUrl).host)
            private set
        private val start = startUrl

        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            if (request.isForMainFrame || !blockAds()) return null
            return if (AdBlock.blocked(request.url.host, pageSite)) AdBlock.empty() else null
        }
        override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
            pageSite = WebNav.site(Uri.parse(url ?: "").host)
            page(url ?: "")
        }
        override fun onPageFinished(view: WebView, url: String?) {
            if (!everyFrame && blockAds()) view.evaluateJavascript(AdBlock.CLEAN_JS, null)
        }
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            if (!request.isForMainFrame) return false
            val url = request.url.toString()
            return when (val g = WebNav.decide(url, view.url, request.hasGesture(), request.isRedirect)) {
                WebNav.Go.Allow -> false
                WebNav.Go.Block -> { TheaterLog.add("theater: stopped going to ${url.take(160)}"); true }
                is WebNav.Go.Instead -> { view.loadUrl(g.url); true }
            }
        }
        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame) {
                TheaterLog.add("theater: ${error.errorCode} ${error.description} at ${request.url.toString().take(160)}")
                failed(error.errorCode, error.description?.toString() ?: "")
            }
        }
        /** The page itself couldn't be loaded (Hearth Truck says so with Try again). */
        open fun failed(code: Int, words: String) {}
        // The page's renderer crashed (a heavy video page): the page again instead of a dead, black screen.
        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            TheaterLog.add("theater: the page's renderer stopped (crashed=${detail.didCrash()}); opening it again")
            reopen(view.url ?: start)
            return true
        }
    }

    /** Pop-ups never opened, only DRM allowed, a black poster; the app adds the page's own full screen. */
    open class Chrome : WebChromeClient() {
        // Pop-ups and pop-unders are never opened (they were the "random other website").
        override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message): Boolean {
            TheaterLog.add("theater: a pop-up wasn't opened")
            return false
        }
        // Videos that need DRM (Widevine) may use it; nothing else (camera, microphone) is ever allowed.
        override fun onPermissionRequest(request: PermissionRequest) {
            val ok = request.resources.filter { it == PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID }
            if (ok.isNotEmpty()) request.grant(ok.toTypedArray()) else request.deny()
        }
        // No grey "play" picture before a video starts: black, like a TV.
        override fun getDefaultVideoPoster(): Bitmap? = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLACK) }
    }
}
