package dev.hearthos.stream

import dev.hearthos.stream.HsProto.Msg
import kotlin.math.abs
import kotlin.math.hypot

/**
 * Touch on the picture as the PC's mouse (a touch screen like the truck's head unit, or a TV with touch): pure, so it's
 * tested on its own (TouchMapTest). The player calls it with where each finger is (already as the PC's `At`) and sends
 * what it gives back.
 *
 * - A tap is a left click where you tapped.
 * - Moving a finger past a small distance drags: the left button goes down where the finger first touched, the pointer
 *   follows, and lifting lets go.
 * - Holding a finger still for [LONG_MS] is a right click.
 * - Two fingers moving up or down scroll (one notch per [notchPx]; fingers down scroll up, like a phone).
 * - A quick two-finger tap is a right click.
 */
class TouchMap(private var slopPx: Float, private var notchPx: Float) {
    private enum class Mode { IDLE, PENDING, DRAG, TWO, DONE }

    private var mode = Mode.IDLE
    private var first: Msg.At? = null
    private var downX = 0f
    private var downY = 0f
    private var downAt = 0L
    private var lastY = 0f
    private var acc = 0f
    private var twoAt = 0L
    private var twoMoved = false

    /** A finger is dragging the left button (the player stops waiting for a long press). */
    val dragging: Boolean get() = mode == Mode.DRAG || mode == Mode.TWO

    fun configure(slopPx: Float, notchPx: Float) {
        this.slopPx = slopPx
        this.notchPx = notchPx
    }

    /** The first finger down: the pointer goes there; the click waits to see what the finger does. */
    fun down(at: Msg.At, x: Float, y: Float, t: Long): List<Msg> {
        mode = Mode.PENDING
        first = at; downX = x; downY = y; downAt = t
        return listOf(at)
    }

    /** A second finger: scrolling (a drag in progress lets go first). [y] is the fingers' middle. */
    fun secondDown(y: Float, t: Long): List<Msg> {
        val out = if (mode == Mode.DRAG) listOf<Msg>(Msg.Button(LEFT, false)) else emptyList()
        if (mode != Mode.IDLE) {
            mode = Mode.TWO
            lastY = y; acc = 0f; twoAt = t; twoMoved = false
        }
        return out
    }

    /** Fingers moved: [pointers] how many are down, [y] their middle (for scrolling). */
    fun move(at: Msg.At, x: Float, y: Float, pointers: Int, midY: Float = y): List<Msg> = when (mode) {
        Mode.PENDING -> if (pointers == 1 && hypot(x - downX, y - downY) > slopPx) {
            mode = Mode.DRAG
            listOfNotNull(first, Msg.Button(LEFT, true), at)
        } else emptyList()
        Mode.DRAG -> listOf(at)
        Mode.TWO -> {
            if (pointers < 2) emptyList() else {
                acc += midY - lastY
                lastY = midY
                val out = ArrayList<Msg>()
                val step = notchPx.coerceAtLeast(1f)
                while (abs(acc) >= step) {
                    val up = acc > 0
                    out.add(Msg.Scroll(if (up) 1 else -1))
                    acc += if (up) -step else step
                    twoMoved = true
                }
                out
            }
        }
        else -> emptyList()
    }

    /** Called [LONG_MS] after the first finger went down: still there and still: a right click. */
    fun longPress(t: Long): List<Msg> {
        if (mode != Mode.PENDING || t - downAt < LONG_MS) return emptyList()
        mode = Mode.DONE
        return listOf(Msg.Button(RIGHT, true), Msg.Button(RIGHT, false))
    }

    /** The last finger up. */
    fun up(at: Msg.At, t: Long): List<Msg> {
        val out: List<Msg> = when (mode) {
            Mode.PENDING -> listOfNotNull(first, Msg.Button(LEFT, true), Msg.Button(LEFT, false))
            Mode.DRAG -> listOf(at, Msg.Button(LEFT, false))
            Mode.TWO -> if (!twoMoved && t - twoAt < TWO_TAP_MS) listOf(Msg.Button(RIGHT, true), Msg.Button(RIGHT, false)) else emptyList()
            else -> emptyList()
        }
        mode = Mode.IDLE
        return out
    }

    /** The touch was taken away (the menu opened, the window lost it): a held button is let go. */
    fun cancel(): List<Msg> {
        val out = if (mode == Mode.DRAG) listOf<Msg>(Msg.Button(LEFT, false)) else emptyList()
        mode = Mode.IDLE
        return out
    }

    companion object {
        const val LEFT = 1
        const val RIGHT = 3
        /** Held this long without moving: a right click. */
        const val LONG_MS = 600L
        /** Two fingers down and up within this: a right click. */
        const val TWO_TAP_MS = 350L
    }
}
