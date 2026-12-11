package dev.hearthos.tv.stream

import android.view.KeyEvent
import dev.hearthos.tv.stream.HsMedia.Pad
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The TV's remote and a controller as Hearth Stream's controller. */
class PadMapTest {
    @Test fun theRemotePlaysAsAController() {
        assertEquals(Pad.UP, PadMap.bit(KeyEvent.KEYCODE_DPAD_UP))
        assertEquals(Pad.DOWN, PadMap.bit(KeyEvent.KEYCODE_DPAD_DOWN))
        assertEquals(Pad.LEFT, PadMap.bit(KeyEvent.KEYCODE_DPAD_LEFT))
        assertEquals(Pad.RIGHT, PadMap.bit(KeyEvent.KEYCODE_DPAD_RIGHT))
        assertEquals(Pad.A, PadMap.bit(KeyEvent.KEYCODE_DPAD_CENTER))
        assertEquals(Pad.B, PadMap.bit(KeyEvent.KEYCODE_BACK))
    }

    @Test fun aControllersButtonsAreItsOwn() {
        val m = mapOf(KeyEvent.KEYCODE_BUTTON_A to Pad.A, KeyEvent.KEYCODE_BUTTON_B to Pad.B, KeyEvent.KEYCODE_BUTTON_X to Pad.X, KeyEvent.KEYCODE_BUTTON_Y to Pad.Y,
            KeyEvent.KEYCODE_BUTTON_L1 to Pad.LB, KeyEvent.KEYCODE_BUTTON_R1 to Pad.RB, KeyEvent.KEYCODE_BUTTON_THUMBL to Pad.LS, KeyEvent.KEYCODE_BUTTON_THUMBR to Pad.RS,
            KeyEvent.KEYCODE_BUTTON_START to Pad.START, KeyEvent.KEYCODE_BUTTON_SELECT to Pad.BACK, KeyEvent.KEYCODE_BUTTON_MODE to Pad.GUIDE)
        for ((k, b) in m) assertEquals("key $k", b, PadMap.bit(k))
        assertEquals(0, PadMap.bit(KeyEvent.KEYCODE_A))
    }

    @Test fun theTvKeepsItsOwnKeysAndMenuOpensTheMenu() {
        for (k in listOf(KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_VOLUME_MUTE, KeyEvent.KEYCODE_HOME, KeyEvent.KEYCODE_TV_INPUT, KeyEvent.KEYCODE_POWER)) assertTrue(PadMap.tvsOwn(k))
        assertFalse(PadMap.tvsOwn(KeyEvent.KEYCODE_DPAD_UP))
        assertTrue(PadMap.opensMenu(KeyEvent.KEYCODE_MENU))
        assertFalse(PadMap.opensMenu(KeyEvent.KEYCODE_BACK))
        assertTrue(PadMap.menuChord(Pad.START or Pad.BACK or Pad.A))
        assertFalse(PadMap.menuChord(Pad.START))
    }

    @Test fun sticksUpArePositiveAndRestIsStill() {
        assertEquals(32767, PadMap.stick(-1f, true)) // Android's up is negative
        assertEquals(-32767, PadMap.stick(1f, true))
        assertEquals(32767, PadMap.stick(1f, false))
        assertEquals(0, PadMap.stick(0.03f, false))
        assertEquals(32767, PadMap.stick(5f, false))
        assertEquals(0, PadMap.trigger(0f)); assertEquals(255, PadMap.trigger(1f)); assertEquals(255, PadMap.trigger(2f))
        assertEquals(Pad.UP or Pad.LEFT, PadMap.hat(-1f, -1f))
        assertEquals(Pad.DOWN or Pad.RIGHT, PadMap.hat(1f, 1f))
        assertEquals(0, PadMap.hat(0.2f, -0.2f))
    }

    @Test fun mouseButtonsAsHearthStreams() {
        assertEquals(1, PadMap.mouseButton(1)); assertEquals(3, PadMap.mouseButton(2)); assertEquals(2, PadMap.mouseButton(4))
        assertEquals(4, PadMap.mouseButton(8)); assertEquals(5, PadMap.mouseButton(16)); assertEquals(0, PadMap.mouseButton(64))
    }
}
