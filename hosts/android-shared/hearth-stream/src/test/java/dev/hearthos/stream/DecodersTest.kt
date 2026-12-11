package dev.hearthos.stream

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The owner's truck, Dec 11, 2026: "This screen can't decode a picture (no H.264 or HEVC decoder)". A screen whose
 *  decoder stops below 1080p plays at the biggest size it takes, not nothing. */
class DecodersTest {
    @Test fun a_decoder_that_stops_below_1080p_plays_at_its_biggest_size() {
        val p = Decoders.choose(1920, 1080, { mime, w, h -> mime == "video/avc" && w <= 1280 && h <= 720 }, { true })
        assertEquals(Decoders.Pick(listOf("h264"), 1280, 720), p)
    }

    @Test fun the_asked_size_and_hevc_first_when_it_takes_them() {
        assertEquals(Decoders.Pick(listOf("hevc", "h264"), 1920, 1080), Decoders.choose(1920, 1080, { _, _, _ -> true }, { true }))
    }

    @Test fun an_h264_decoder_that_wont_say_what_it_takes_is_tried_at_720p() {
        assertEquals(Decoders.Pick(listOf("h264"), 1280, 720), Decoders.choose(1920, 1080, { _, _, _ -> false }, { it == "video/avc" }))
    }

    @Test fun no_decoder_at_all_is_the_only_failure() {
        assertNull(Decoders.choose(1920, 1080, { _, _, _ -> false }, { false }))
    }
}
