package dev.hearthos.truck.bridge

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Bitmap
import android.graphics.Path
import android.os.Build
import android.os.Bundle
import android.view.Display
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The bridge's screen (layer 2): with Android's accessibility permission on for Hearth Truck, the bridge can read
 * what's on the stereo's screen, take a picture of it, tap, swipe, type and press Back/Home, as a finger would.
 * It does nothing by itself: only the bridge's jobs, and only while Bridge is switched on.
 */
class ScreenService : AccessibilityService() {
    override fun onServiceConnected() {
        running = this
    }

    override fun onDestroy() {
        if (running === this) running = null
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
    override fun onInterrupt() {}

    /** What's on screen: each item with its text, id, where it is, and whether it can be pressed. */
    fun tree(): String = buildString {
        val roots = windows.mapNotNull { it.root }.ifEmpty { listOfNotNull(rootInActiveWindow) }
        for (root in roots) {
            appendLine("window ${root.packageName}")
            walk(root, 1)
        }
    }

    private fun StringBuilder.walk(n: AccessibilityNodeInfo, depth: Int) {
        if (depth > 40) return
        val r = android.graphics.Rect().also { n.getBoundsInScreen(it) }
        val text = listOfNotNull(n.text?.toString(), n.contentDescription?.toString()).joinToString(" / ").take(80)
        val id = n.viewIdResourceName?.substringAfter(":id/") ?: ""
        if (text.isNotEmpty() || n.isClickable || id.isNotEmpty()) {
            append("  ".repeat(depth)).append(n.className?.toString()?.substringAfterLast('.') ?: "?")
            if (text.isNotEmpty()) append(" \"").append(text).append('"')
            if (id.isNotEmpty()) append(" #").append(id)
            append(" [${r.centerX()},${r.centerY()}]")
            if (n.isClickable) append(" tap")
            if (n.isScrollable) append(" scroll")
            if (n.isEditable) append(" edit")
            appendLine()
        }
        for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it, depth + 1) }
    }

    private fun gesture(path: Path, ms: Long): Boolean {
        val done = CountDownLatch(1)
        var ok = false
        dispatchGesture(GestureDescription.Builder().addStroke(GestureDescription.StrokeDescription(path, 0, ms.coerceIn(1, 10_000))).build(), object : GestureResultCallback() {
            override fun onCompleted(g: GestureDescription?) { ok = true; done.countDown() }
            override fun onCancelled(g: GestureDescription?) { done.countDown() }
        }, null)
        done.await(ms + 3000, TimeUnit.MILLISECONDS)
        return ok
    }

    fun tap(x: Float, y: Float): Boolean = gesture(Path().apply { moveTo(x, y) }, 60)
    fun hold(x: Float, y: Float, ms: Long): Boolean = gesture(Path().apply { moveTo(x, y) }, ms)
    fun swipe(x1: Float, y1: Float, x2: Float, y2: Float, ms: Long): Boolean = gesture(Path().apply { moveTo(x1, y1); lineTo(x2, y2) }, ms)

    /** Presses the first thing whose text or description has `label` (or its parent that can be pressed). */
    fun press(label: String): Boolean {
        val roots = windows.mapNotNull { it.root }.ifEmpty { listOfNotNull(rootInActiveWindow) }
        for (root in roots) {
            val found = root.findAccessibilityNodeInfosByText(label).firstOrNull() ?: continue
            var n: AccessibilityNodeInfo? = found
            while (n != null && !n.isClickable) n = n.parent
            if (n != null && n.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return true
            val r = android.graphics.Rect().also { found.getBoundsInScreen(it) }
            return tap(r.exactCenterX(), r.exactCenterY())
        }
        return false
    }

    /** Types into the field that has focus. */
    fun type(text: String): Boolean {
        val f = rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return false
        return f.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text) })
    }

    fun key(which: String): Boolean = performGlobalAction(
        when (which) {
            "home" -> GLOBAL_ACTION_HOME
            "recents" -> GLOBAL_ACTION_RECENTS
            "notifications" -> GLOBAL_ACTION_NOTIFICATIONS
            "settings" -> GLOBAL_ACTION_QUICK_SETTINGS
            else -> GLOBAL_ACTION_BACK
        },
    )

    /** A picture of the screen, half size, as JPEG (Android 11 and later). */
    fun picture(): ByteArray? {
        if (Build.VERSION.SDK_INT < 30) return null
        val done = CountDownLatch(1)
        var out: ByteArray? = null
        takeScreenshot(Display.DEFAULT_DISPLAY, mainExecutor, object : TakeScreenshotCallback {
            override fun onSuccess(shot: ScreenshotResult) {
                runCatching {
                    val hw = Bitmap.wrapHardwareBuffer(shot.hardwareBuffer, shot.colorSpace) ?: return@runCatching
                    val soft = hw.copy(Bitmap.Config.ARGB_8888, false)
                    val small = Bitmap.createScaledBitmap(soft, soft.width / 2, soft.height / 2, true)
                    out = ByteArrayOutputStream().also { small.compress(Bitmap.CompressFormat.JPEG, 60, it) }.toByteArray()
                    shot.hardwareBuffer.close()
                }
                done.countDown()
            }
            override fun onFailure(code: Int) { done.countDown() }
        })
        done.await(5, TimeUnit.SECONDS)
        return out
    }

    companion object {
        @Volatile var running: ScreenService? = null
    }
}
