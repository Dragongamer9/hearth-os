package dev.hearthos.tv

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** A new Hearth TV is found however many other releases there are (1.18.1 was never seen by a TV, Dec 2026). */
class UpdatesTest {
    @Test fun theNewestTagComesFirst() {
        val tags = """[{"ref":"refs/tags/tv-v1.18.1"},{"ref":"refs/tags/tv-v1.18.10"},{"ref":"refs/tags/tv-v1.18.2"},{"ref":"refs/tags/tv-v1.4"},{"ref":"refs/tags/tv-vnext"}]"""
        assertEquals(listOf("1.18.10", "1.18.2", "1.18.1", "1.4"), Updates.versions(tags))
        assertTrue(Updates.newer("1.18.1", "1.4"))
        assertFalse(Updates.newer("1.18.1", "1.18.1"))
    }

    @Test fun onlyAPublishedReleaseWithItsFileCounts() {
        fun rel(extra: String) = JSONObject("""{$extra"assets":[{"name":"notes.txt","browser_download_url":"n"},{"name":"hearth-tv-1.18.2.apk","browser_download_url":"u"}]}""")
        assertEquals("u", Updates.apkOf(rel(""), "1.18.2"))
        assertNull("another version's file", Updates.apkOf(rel(""), "1.18.3"))
        assertNull(Updates.apkOf(rel("\"draft\":true,"), "1.18.2"))
        assertNull(Updates.apkOf(rel("\"prerelease\":true,"), "1.18.2"))
        assertNull(Updates.apkOf(JSONObject("{}"), "1.18.2"))
    }

    @Test fun itNeverGoesByTheNewestReleases() {
        val src = File("src/main/java/dev/hearthos/tv/Updates.kt").readText()
        assertTrue(src.contains("git/matching-refs/tags/tv-v") && !src.contains("releases?per_page"))
    }
}
