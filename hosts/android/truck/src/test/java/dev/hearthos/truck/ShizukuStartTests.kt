package dev.hearthos.truck

import dev.hearthos.truck.data.ShizukuStart
import dev.hearthos.truck.data.ShizukuStart.Facts
import dev.hearthos.truck.data.ShizukuStart.Method
import dev.hearthos.truck.data.ShizukuStart.Outcome
import dev.hearthos.truck.data.ShizukuStart.Step
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The owner, Dec 19: Shizuku has to start by itself, "but it can't start because there's no Wi-Fi". */
class ShizukuStartTests {
    private val setUp = Facts(installed = true, running = false, ready = false, noWifiOn = true, keyMade = true, portOpen = true,
        wirelessOn = false, mayWriteSecure = true, wifiJoined = false, adbEnabled = true)

    @Test fun whichWay() {
        assertEquals(Method.Loopback, ShizukuStart.method(setUp))
        assertEquals(Method.Loopback, ShizukuStart.method(setUp.copy(wirelessOn = true)))
        assertEquals(Method.WirelessOnWifi, ShizukuStart.method(setUp.copy(noWifiOn = false, wirelessOn = true)))
        assertEquals(Method.None, ShizukuStart.method(setUp.copy(keyMade = false)))
        assertEquals(Method.None, ShizukuStart.method(setUp.copy(noWifiOn = false, wirelessOn = true, mayWriteSecure = false)))
    }

    @Test fun whatEachTryDoes() {
        // no Wi-Fi needed: the stereo's own adb answers, so connect
        assertEquals(Step.Connect, ShizukuStart.step(setUp, 0))
        // already running or not installed: nothing at all
        assertEquals(Step.Nothing, ShizukuStart.step(setUp.copy(running = true), 0))
        assertEquals(Step.Nothing, ShizukuStart.step(setUp.copy(installed = false), 0))
        // adb itself off: on again (write secure settings), then the next try connects
        assertEquals(Step.TurnOnAdb, ShizukuStart.step(setUp.copy(portOpen = false, adbEnabled = false), 0))
        // port shut: wait (it may still be starting); after two tries the Wi-Fi way when he has it on
        assertEquals(Step.WaitPort, ShizukuStart.step(setUp.copy(portOpen = false), 0))
        assertEquals(Step.WaitPort, ShizukuStart.step(setUp.copy(portOpen = false), 2))
        assertEquals(Step.WaitWifi, ShizukuStart.step(setUp.copy(portOpen = false, wirelessOn = true), 2))
        assertEquals(Step.WirelessOn, ShizukuStart.step(setUp.copy(portOpen = false, wirelessOn = true, wifiJoined = true), 2))
        // only the Wi-Fi way: needs a Wi-Fi network (the OBD adapter's counts)
        val wifiOnly = setUp.copy(noWifiOn = false, keyMade = false, wirelessOn = true)
        assertEquals(Step.WaitWifi, ShizukuStart.step(wifiOnly, 0))
        assertEquals(Step.WirelessOn, ShizukuStart.step(wifiOnly.copy(wifiJoined = true), 0))
    }

    @Test fun whenToTryAgainNeverHammers() {
        assertEquals(15_000L, ShizukuStart.retryAfter(1, Outcome.PortClosed))
        assertEquals(45_000L, ShizukuStart.retryAfter(2, Outcome.NotAllowed))
        assertEquals(120_000L, ShizukuStart.retryAfter(3, Outcome.StarterFailed("x")))
        assertEquals(300_000L, ShizukuStart.retryAfter(4, Outcome.PortClosed))
        assertNull("it stops after five tries", ShizukuStart.retryAfter(5, Outcome.PortClosed))
        for (done in listOf(Outcome.Started, Outcome.AlreadyRunning, Outcome.NotInstalled, Outcome.NotSetUp, Outcome.WirelessTurnedOn, Outcome.WaitingWifi))
            assertNull(done.words, ShizukuStart.retryAfter(1, done))
        // the waits only grow, and the whole run is under 10 minutes
        assertEquals(ShizukuStart.RETRY_MS.sorted(), ShizukuStart.RETRY_MS)
        assertTrue(ShizukuStart.RETRY_MS.sum() < 10 * 60_000L)
    }

    @Test fun whatThePersonSees() {
        val notInstalled = ShizukuStart.status(setUp.copy(installed = false), null, false)
        assertEquals(ShizukuStart.Button.GetShizuku, notInstalled.button)
        // running and set up: on, nothing to press but Turn off
        val on = ShizukuStart.status(setUp.copy(running = true, ready = true), Outcome.Started, false)
        assertNull(on.button); assertFalse(on.bad); assertTrue(on.canTurnOff); assertTrue(on.words.startsWith("On"))
        assertTrue(on.words.contains("no Wi-Fi"))
        // running, not set up: the one-time setup button
        assertEquals(ShizukuStart.Button.SetUp, ShizukuStart.status(setUp.copy(running = true, ready = true, noWifiOn = false), null, false).button)
        // running but Hearth Truck not allowed in Shizuku
        assertEquals(ShizukuStart.Button.AllowShizuku, ShizukuStart.status(setUp.copy(running = true), null, false).button)
        // not running, not set up: open Shizuku to start it once (never a dead button)
        assertEquals(ShizukuStart.Button.OpenShizuku, ShizukuStart.status(setUp.copy(noWifiOn = false), null, false).button)
        // every failure: plain words and Try again
        for (o in listOf(Outcome.PortClosed, Outcome.NotAllowed, Outcome.StarterFailed("no answer"))) {
            val st = ShizukuStart.status(setUp, o, false)
            assertEquals(o.words, ShizukuStart.Button.TryAgain, st.button); assertTrue(st.bad)
            assertTrue(st.words.contains(o.words))
        }
        assertTrue(ShizukuStart.status(setUp, Outcome.NotAllowed, false).words.contains("Always allow"))
        // while trying: no button (no double tries), never a spinner without words
        val trying = ShizukuStart.status(setUp, null, true)
        assertNull(trying.button); assertTrue(trying.words.isNotBlank())
    }

    @Test fun theCommands() {
        // Shizuku's own starter (what Shizuku shows for adb), with its start.sh as the fallback
        val c = ShizukuStart.starterCommand("/data/app/~~x/moe.shizuku.privileged.api-1/lib/arm64")
        assertTrue(c.contains("/data/app/~~x/moe.shizuku.privileged.api-1/lib/arm64/libshizuku.so"))
        assertTrue(c.contains("start.sh"))
        assertTrue(ShizukuStart.starterCommand(null).startsWith("sh "))
        // setup: adb on, its port, our key in the allowed keys once, the firewall
        val s = ShizukuStart.setupCommand("/data/user/0/dev.hearthos.truck/no_backup/adb/adbkey.pub")
        assertTrue(s.contains("settings put global adb_enabled 1") && s.contains("setprop persist.adb.tcp.port 5555"))
        assertTrue(s.contains(ShizukuStart.KEYS) && s.contains("grep -qF"))
        assertTrue("only the stereo itself reaches the port", ShizukuStart.FIREWALL.contains("! -i lo -j DROP") && s.contains(ShizukuStart.FIREWALL))
        assertEquals(true to true, ShizukuStart.setupResult("exit 0\nport=5555\nkey=1\n"))
        assertEquals(true to false, ShizukuStart.setupResult("exit 0\nport=5555\nkey=0\n"))
        assertEquals(false to false, ShizukuStart.setupResult("can't: Shizuku isn't running"))
        // the undo forgets the port and takes our key out
        val u = ShizukuStart.undoCommand("/k.pub")
        assertTrue(u.contains("setprop persist.adb.tcp.port ''") && u.contains("grep -vF"))
        assertNotNull(ShizukuStart.HOST.takeIf { it == "127.0.0.1" })
    }

    @Test fun startsAtBootAndLogsEachTryOnce() {
        val app = java.io.File("src/main/java/dev/hearthos/truck/TruckApp.kt").readText()
        assertTrue(app.contains("ShizukuStart.atBoot("))
        val code = java.io.File("src/main/java/dev/hearthos/truck/data/ShizukuStart.kt").readText()
        val once = code.substring(code.indexOf("fun tryOnce("))
        assertEquals("one log line per try", 1, Regex("TruckLog\\.log\\(").findAll(once.substring(0, once.indexOf("suspend fun atBoot"))).count())
        // the key never goes in the log
        assertFalse(code.lines().any { it.contains("TruckLog.log") && (it.contains("readText") || it.contains("pubKey(ctx).read")) })
    }
}
