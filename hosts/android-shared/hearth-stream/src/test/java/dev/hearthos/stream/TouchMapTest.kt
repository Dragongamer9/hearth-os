package dev.hearthos.stream

import dev.hearthos.stream.HsProto.Msg
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Touch on the picture as the PC's mouse (the truck's head unit). */
class TouchMapTest {
    private fun at(x: Int, y: Int) = Msg.At(x, y, 1920, 1080)
    private val L = TouchMap.LEFT
    private val R = TouchMap.RIGHT

    @Test fun aTapIsALeftClickWhereYouTapped() {
        val t = TouchMap(10f, 30f)
        assertEquals(listOf(at(5, 5)), t.down(at(5, 5), 5f, 5f, 0))
        // A little wobble isn't a drag.
        assertEquals(emptyList<Msg>(), t.move(at(7, 6), 7f, 6f, 1))
        assertEquals(listOf(at(5, 5), Msg.Button(L, true), Msg.Button(L, false)), t.up(at(7, 6), 120))
    }

    @Test fun movingAFingerDragsFromWhereItTouched() {
        val t = TouchMap(10f, 30f)
        t.down(at(5, 5), 5f, 5f, 0)
        assertEquals(listOf(at(5, 5), Msg.Button(L, true), at(40, 5)), t.move(at(40, 5), 40f, 5f, 1))
        assertTrue(t.dragging)
        assertEquals(listOf(at(80, 9)), t.move(at(80, 9), 80f, 9f, 1))
        assertEquals(listOf(at(80, 9), Msg.Button(L, false)), t.up(at(80, 9), 900))
        // No long press after a drag.
        assertEquals(emptyList<Msg>(), t.longPress(900))
    }

    @Test fun holdingStillIsARightClickAndNothingMoreOnLift() {
        val t = TouchMap(10f, 30f)
        t.down(at(5, 5), 5f, 5f, 1000)
        assertEquals("too early", emptyList<Msg>(), t.longPress(1000 + TouchMap.LONG_MS - 1))
        assertEquals(listOf(Msg.Button(R, true), Msg.Button(R, false)), t.longPress(1000 + TouchMap.LONG_MS))
        assertEquals(emptyList<Msg>(), t.move(at(50, 50), 50f, 50f, 1))
        assertEquals(emptyList<Msg>(), t.up(at(50, 50), 2000))
    }

    @Test fun twoFingersScrollOneNotchAtATime() {
        val t = TouchMap(10f, 30f)
        t.down(at(5, 5), 5f, 100f, 0)
        t.secondDown(100f, 10)
        // Fingers moving down 65 px: two notches up (like a phone); moving back up: down.
        assertEquals(listOf(Msg.Scroll(1), Msg.Scroll(1)), t.move(at(5, 5), 5f, 165f, 2, 165f))
        assertEquals(listOf(Msg.Scroll(-1)), t.move(at(5, 5), 5f, 130f, 2, 130f))
        // A scroll isn't a right click when the fingers lift.
        assertEquals(emptyList<Msg>(), t.up(at(5, 5), 100))
    }

    @Test fun aQuickTwoFingerTapIsARightClick() {
        val t = TouchMap(10f, 30f)
        t.down(at(5, 5), 5f, 5f, 0)
        t.secondDown(5f, 20)
        assertEquals(listOf(Msg.Button(R, true), Msg.Button(R, false)), t.up(at(5, 5), 120))
        // A slow one isn't.
        t.down(at(5, 5), 5f, 5f, 0); t.secondDown(5f, 20)
        assertEquals(emptyList<Msg>(), t.up(at(5, 5), 20 + TouchMap.TWO_TAP_MS + 1))
    }

    @Test fun aSecondFingerOrTheMenuLetsGoOfADrag() {
        val t = TouchMap(10f, 30f)
        t.down(at(5, 5), 5f, 5f, 0); t.move(at(40, 5), 40f, 5f, 1)
        assertEquals(listOf(Msg.Button(L, false)), t.secondDown(5f, 50))
        val u = TouchMap(10f, 30f)
        u.down(at(5, 5), 5f, 5f, 0); u.move(at(40, 5), 40f, 5f, 1)
        assertEquals(listOf(Msg.Button(L, false)), u.cancel())
        assertEquals("nothing held after", emptyList<Msg>(), u.cancel())
    }
}
