package dev.hearthos.theater

import android.net.Uri

/** Reading a page's own card (Open Graph), shared by Hearth TV's saved links and Hearth Truck's Theater. */
object PageMeta {
    fun og(html: String, prop: String): String? {
        val re = Regex("""<meta[^>]+(?:property|name)=["']$prop["'][^>]*>""", RegexOption.IGNORE_CASE)
        val tag = re.find(html)?.value ?: return null
        return Regex("""content=["']([^"']*)["']""", RegexOption.IGNORE_CASE).find(tag)?.groupValues?.get(1)?.let { unescape(it) }
    }

    fun unescape(s: String) = s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")

    /** The page's <title>. */
    fun title(html: String): String? = Regex("<title[^>]*>([^<]*)</title>", RegexOption.IGNORE_CASE).find(html)?.groupValues?.get(1)?.let { unescape(it.trim()) }

    fun youtubeId(u: Uri): String? = when {
        u.host?.endsWith("youtu.be") == true -> u.pathSegments.firstOrNull()
        u.host?.contains("youtube.com") == true && u.path == "/watch" -> u.getQueryParameter("v")
        u.host?.contains("youtube.com") == true && (u.path?.startsWith("/shorts/") == true || u.path?.startsWith("/live/") == true || u.path?.startsWith("/embed/") == true) -> u.pathSegments.getOrNull(1)
        else -> null
    }

    fun clock(secs: Long): String {
        val h = secs / 3600; val m = (secs % 3600) / 60; val s = secs % 60
        return if (h > 0) "%d:%02d:%02d".format(h, m, s) else "%d:%02d".format(m, s)
    }
}
