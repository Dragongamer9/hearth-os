package dev.hearthos.truck

import dev.hearthos.truck.data.Elm
import dev.hearthos.truck.data.Obd
import dev.hearthos.truck.data.ObdBackoff
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The owner's traction and StabiliTrak lights (Dec 12, 12:01 and 12:04, after Read on Trouble codes). */
class ObdSafetyTests {
    private val link = File("src/main/java/dev/hearthos/truck/data/ObdLink.kt").readText()

    @Test fun onlyReadsAndTheFixedSetupReachTheTruck() {
        // reads pass
        for (c in listOf("03", "07", "0A", "0100", "0104", "010C", "0101", "020200", "0902", "221940", "2248E0")) assertNull(c, Elm.refuse(c))
        // anything that changes a module, its session or its communication never does
        for (c in listOf("1004", "1002", "1003", "1001", "2802", "2801", "3E00", "3E80", "14FFFFFF", "1101", "2701", "31010203", "2E1234", "2F1234", "8501", "0800", "05", "06"))
            assertNotNull("$c must be refused", Elm.refuse(c))
        // clearing codes only with his two taps
        assertNotNull(Elm.refuse("04")); assertNull(Elm.refuse("04", ownerClear = true))
        // never a lone return (an ELM repeats its last command on one)
        assertNotNull(Elm.refuse("")); assertNotNull(Elm.refuse("   "))
        // the only writes to the adapter: a checked command with its return, and the one character that stops listening
        val writes = link.lines().filter { it.contains("output.write(") }.map { it.trim() }
        assertEquals(3, writes.size)
        for (w in writes) assertTrue(w, w.startsWith("output.write(\"\$command\\r\".toByteArray())") || w.startsWith("output.write(Elm.STOP_MONITOR.toByteArray())"))
        assertFalse(Elm.STOP_MONITOR.contains("\r") || Elm.STOP_MONITOR.contains("\n"))
        assertTrue(link.contains("Elm.refuse(command)?.let { return \"\" }") && link.contains("Elm.refuse(command, ownerClear)?.let"))
    }

    @Test fun theTrucksOwnProtocolAndNoRestartOfTheAdapter() {
        val init = Obd.init()
        assertFalse("no ATZ on a connect", init.contains("ATZ"))
        assertEquals("ATSP6", init.last())
        assertFalse(init.contains("ATSP0"))
        assertEquals("ATSPA", Obd.init("A").last())
        // the auto search only when the truck says nothing at all on 6, once, and what worked is remembered
        assertFalse(Obd.answered("NO DATA")); assertFalse(Obd.answered("UNABLE TO CONNECT")); assertFalse(Obd.answered("CAN ERROR")); assertFalse(Obd.answered(""))
        assertTrue(Obd.answered("41 00 BE 3F A8 13"))
        assertTrue(link.contains("if (!Obd.answered(ask(input, output, \"0100\")))") && link.contains("protocolFile?.writeText(dpn)"))
    }

    @Test fun nothingIsTypedOverACommandTheAdapterIsStillOn() {
        // a cut-off command can reach the truck as another ("0104" as "10 04"): wait for ">" first, always
        assertTrue(link.contains("if (promptPending) {") && link.contains("if (!waitPrompt(input, sb, Elm.answerMs(command))) promptPending = true"))
        assertTrue(Elm.answerMs("03") >= 6_000); assertTrue(Elm.answerMs("ATD") >= 3_000)
    }

    @Test fun reconnectsBackOffAndStop() {
        assertEquals(15_000L, ObdBackoff.next(0)); assertEquals(60_000L, ObdBackoff.next(1)); assertEquals(300_000L, ObdBackoff.next(2))
        assertNull("then not again until the app starts or he taps Connect", ObdBackoff.next(3))
        assertTrue(ObdBackoff.mayStart(2)); assertFalse(ObdBackoff.mayStart(3))
        val own = File("src/main/java/dev/hearthos/truck/data/OwnWifiLink.kt").readText()
        assertTrue(own.contains("ObdBackoff.next(obdFailures)"))
        assertTrue(File("src/main/java/dev/hearthos/truck/ui/pages/FindData.kt").readText().contains("OwnWifiLink.resetBackoff()"))
    }

    @Test fun listeningOnlyEverSilently() {
        assertTrue(Elm.silentOk("OK")); assertFalse(Elm.silentOk("?")); assertFalse(Elm.silentOk(""))
        assertTrue(link.contains("if (!Elm.silentOk(ask(input, output, \"ATCSM1\")))"))
    }

    @Test fun pausedOrSwitchedOffSendsNothing() {
        // every command and every connect checks Pause OBD first
        assertTrue(link.contains("if (paused()) return \"\"\n        Elm.refuse(command, ownerClear)"))
        assertTrue(link.contains("if (paused()) { stop(); _state.value = LinkState.Failed(PAUSED_WORDS); return }"))
        assertTrue(link.contains("while (isActive && !paused())"))
        assertFalse(dev.hearthos.truck.data.TruckSettings().obdPaused)
        assertTrue(dev.hearthos.truck.data.TruckSettings.from(dev.hearthos.truck.data.TruckSettings(obdPaused = true).toJson()).obdPaused)
        val app = File("src/main/java/dev/hearthos/truck/TruckApp.kt").readText()
        assertTrue(app.contains("if (settings.value.value.obdPaused) Unit"))
        // OBD + cloud SIM off: its own-link adapter isn't connected at start either
        assertTrue(app.contains("else if (settings.value.value.obdLinkSsid.isNotEmpty()) Unit"))
        assertTrue(File("src/main/java/dev/hearthos/truck/data/OwnWifiLink.kt").readText().contains("val s = if (s0.obdPaused) s0.copy(obdOwnLink = false) else s0"))
        assertTrue(File("src/main/java/dev/hearthos/truck/ui/pages/Settings.kt").readText().contains("Row2(\"Pause OBD\", spot = \"obd-pause\""))
    }
}
