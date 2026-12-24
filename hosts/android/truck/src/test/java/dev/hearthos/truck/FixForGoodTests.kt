package dev.hearthos.truck

import dev.hearthos.truck.data.FixForGood
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The owner, Dec 24: the stereo's bars and "open Shizuku" kept showing up, because the fix hid behind two buttons in Settings. */
class FixForGoodTests {
    private val nothingDone = FixForGood.todo(noWifiOn = false, keyMade = false, barsForGood = false, barsWhyNot = null)
    private val allDone = FixForGood.todo(noWifiOn = true, keyMade = true, barsForGood = true, barsWhyNot = null)

    @Test fun offeredOnlyWhenItCanBeDone() {
        assertNotNull(FixForGood.offer(true, true, nothingDone))
        assertNull(FixForGood.offer(true, false, nothingDone)) // Shizuku isn't running: the button couldn't do anything
        assertNull(FixForGood.offer(false, true, nothingDone)) // still in first start
        assertNull(FixForGood.offer(true, true, allDone))
    }

    @Test fun onlyWhatIsLeft() {
        val barsLeft = FixForGood.todo(true, true, false, null)
        assertTrue(FixForGood.offer(true, true, barsLeft)!!.contains("bottom bars"))
        assertFalse(FixForGood.offer(true, true, barsLeft)!!.contains("Shizuku"))
        // the bars can't go yet (Hearth Truck isn't home): only Shizuku is offered, and nothing when that's done
        val notHome = FixForGood.todo(false, false, false, "Needs Hearth Truck as the home screen first.")
        assertFalse(FixForGood.offer(true, true, notHome)!!.contains("bottom bars"))
        assertNull(FixForGood.offer(true, true, notHome.copy(shizuku = false)))
        // set up once but the key is gone: set up again
        assertTrue(FixForGood.todo(true, false, true, null).shizuku)
    }

    @Test fun saysWhatReallyHappened() {
        assertEquals("Set. Now restart the stereo once.", FixForGood.said("Set up." to true, "ok" to true, null))
        val failed = FixForGood.said("The stereo didn't take its adb port setting." to false, null, null)
        assertTrue(failed.contains("didn't take")); assertFalse(failed.contains("Set."))
        assertTrue(FixForGood.said("Set up. … tick \"Always allow\"" to true, null, null).contains("USB debugging"))
        val half = FixForGood.said("Set up." to true, null, "Needs Hearth Truck as the home screen first.")
        assertTrue(half.contains("restart the stereo") && half.contains("home screen first"))
    }
}
