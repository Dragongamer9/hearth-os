package dev.hearthos.tv.stream

import android.view.KeyEvent
import dev.hearthos.tv.stream.HsMedia.Pad

/**
 * The TV's remote and a controller as Hearth Stream's controller (Pad messages): the remote's D-pad is the
 * controller's D-pad, OK is A and Back is B (held for a second, Back opens the stream's menu instead); a controller's
 * buttons are its own. Pure, so it's tested on its own (PadMapTest).
 */
object PadMap {
    /** The Pad bit for a key, or 0 when it isn't a controller button. */
    fun bit(keyCode: Int): Int = when (keyCode) {
        KeyEvent.KEYCODE_DPAD_UP -> Pad.UP
        KeyEvent.KEYCODE_DPAD_DOWN -> Pad.DOWN
        KeyEvent.KEYCODE_DPAD_LEFT -> Pad.LEFT
        KeyEvent.KEYCODE_DPAD_RIGHT -> Pad.RIGHT
        KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_BUTTON_A -> Pad.A
        KeyEvent.KEYCODE_BUTTON_B, KeyEvent.KEYCODE_BACK -> Pad.B
        KeyEvent.KEYCODE_BUTTON_X -> Pad.X
        KeyEvent.KEYCODE_BUTTON_Y -> Pad.Y
        KeyEvent.KEYCODE_BUTTON_L1 -> Pad.LB
        KeyEvent.KEYCODE_BUTTON_R1 -> Pad.RB
        KeyEvent.KEYCODE_BUTTON_THUMBL -> Pad.LS
        KeyEvent.KEYCODE_BUTTON_THUMBR -> Pad.RS
        KeyEvent.KEYCODE_BUTTON_START -> Pad.START
        KeyEvent.KEYCODE_BUTTON_SELECT -> Pad.BACK
        KeyEvent.KEYCODE_BUTTON_MODE -> Pad.GUIDE
        else -> 0
    }

    /** Keys the remote has that open the stream's menu at once (the remote's Menu or Settings button). */
    fun opensMenu(keyCode: Int): Boolean = keyCode == KeyEvent.KEYCODE_MENU || keyCode == KeyEvent.KEYCODE_SETTINGS

    /** Keys left to the TV itself (volume, Home, power, inputs). */
    fun tvsOwn(keyCode: Int): Boolean = keyCode in setOf(
        KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_VOLUME_MUTE, KeyEvent.KEYCODE_HOME,
        KeyEvent.KEYCODE_POWER, KeyEvent.KEYCODE_TV_POWER, KeyEvent.KEYCODE_TV_INPUT, KeyEvent.KEYCODE_SLEEP, KeyEvent.KEYCODE_WAKEUP,
    )

    /** How long Back is held to open the menu (a tap is the controller's B). */
    const val HOLD_MS = 800L

    /** Select and Start held together open the menu too (a controller has no Back to hold). */
    fun menuChord(buttons: Int): Boolean = buttons and (Pad.START or Pad.BACK) == (Pad.START or Pad.BACK)

    /** A stick axis (-1..1, down positive as Android has it) in Hearth Stream's range, up positive. */
    fun stick(v: Float, flip: Boolean): Int {
        val c = v.coerceIn(-1f, 1f) * (if (flip) -1f else 1f)
        // A little dead zone: a stick at rest doesn't drift on the PC.
        if (kotlin.math.abs(c) < 0.06f) return 0
        return (c * 32767f).toInt().coerceIn(-32768, 32767)
    }

    /** A trigger (0..1) as 0..255. */
    fun trigger(v: Float): Int = (v.coerceIn(0f, 1f) * 255f + 0.5f).toInt()

    /** The hat (D-pad as axes, -1..1) as Pad bits. */
    fun hat(x: Float, y: Float): Int =
        (if (x < -0.5f) Pad.LEFT else 0) or (if (x > 0.5f) Pad.RIGHT else 0) or (if (y < -0.5f) Pad.UP else 0) or (if (y > 0.5f) Pad.DOWN else 0)

    /** A mouse button (Android's MotionEvent.BUTTON_*) as Hearth Stream's: 1 left, 2 middle, 3 right, 4 and 5 the sides. */
    fun mouseButton(androidButton: Int): Int = when (androidButton) {
        1 -> 1 // BUTTON_PRIMARY
        4 -> 2 // BUTTON_TERTIARY
        2 -> 3 // BUTTON_SECONDARY
        8 -> 4 // BUTTON_BACK
        16 -> 5 // BUTTON_FORWARD
        else -> 0
    }
}
