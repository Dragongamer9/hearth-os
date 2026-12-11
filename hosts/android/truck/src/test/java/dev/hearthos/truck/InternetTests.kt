package dev.hearthos.truck

import dev.hearthos.truck.data.CloudSim
import dev.hearthos.truck.data.InternetRules
import dev.hearthos.truck.data.NetAction
import dev.hearthos.truck.data.NetNow
import dev.hearthos.truck.data.TruckSettings
import dev.hearthos.truck.data.Way
import dev.hearthos.truck.ui.pages.internetFixLabel
import dev.hearthos.truck.ui.pages.simButtonWhyNot
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Settings › Internet: the cloud SIM and Wi-Fi together (the owner, Dec 11: "to listen to music or anything else"). */
class InternetTest {
    private fun n(way: Way, working: Boolean, sim: Boolean, wifi: String? = null, wifiNet: Boolean = false, mine: String? = null, at: Long) =
        NetNow(way, working, sim, wifi, wifiNet, mine, at)

    @Test fun startsTheSimTheWayThatWorked() {
        // Dec 7 on the owner's stereo: 143 {enable 0} then 1001 started the SIM with the service alone
        val m = CloudSim.startMessages().map { CloudSim.hex(it) }
        assertEquals(listOf("088f011002fa08020800", "08e9071002"), m)
    }

    @Test fun refusalsInPlainWords() {
        assertEquals("the cloud SIM service won't start while the stereo is on Wi-Fi", CloudSim.refusal("answer: 1=3 2=2 204={1=8 2=1061}"))
        assertTrue(CloudSim.refusal("answer: 204={1=8 2=7}")!!.contains("error 7"))
        assertNull(CloudSim.refusal("answer: 1=2001 2=2 2001={1=3}"))
        // Dec 11 on the stereo: a start that worked answers 204 with err_code 0 and the run step (10, 20, … 65)
        assertNull(CloudSim.refusal("answer: 1=204 2=20265 204={1=0 2=0 3=10 4=0 5={}}\nanswer: 1=204 2=20267 204={1=0 2=0 3=20 4=0 5={}}"))
        assertEquals("the cloud SIM service won't start while the stereo is on Wi-Fi", CloudSim.refusal("answer: 204={1=0 2=0 3=10 4=0 5={}}\nanswer: 204={1=8 2=1061}"))
    }

    @Test fun wifiDropBringsTheSimBackAtOnce() {
        var m = InternetRules.Memory()
        val home = n(Way.Wifi, true, false, "Home", true, at = 1_000)
        m = InternetRules.step(null, home, keep = true, backOnDrop = true, m = m).second
        // Wi-Fi gone, the stereo is off Wi-Fi: start the SIM now (not after a wait)
        val gone = n(Way.None, false, false, at = 3_000)
        val (a, m2) = InternetRules.step(home, gone, true, true, m)
        assertTrue(a is NetAction.StartSim)
        // not again two seconds later, but again after the retry gap
        assertEquals(NetAction.Idle, InternetRules.step(gone, gone.copy(at = 5_000), true, true, m2).first)
        assertTrue(InternetRules.step(gone, gone.copy(at = 3_000 + InternetRules.RETRY_MS), true, true, m2).first is NetAction.StartSim)
        // switch off: never
        assertEquals(NetAction.Idle, InternetRules.step(home, gone, true, false, m).first)
    }

    @Test fun noStartWhileStillOnWifiOrSimUp() {
        val m = InternetRules.step(null, n(Way.Wifi, true, false, "Home", true, at = 0), true, true, InternetRules.Memory()).second
        // the hotspot lost its internet but the stereo is still on it: the service would refuse, so don't ask
        assertEquals(NetAction.Idle, InternetRules.step(n(Way.Wifi, true, false, "Home", true, at = 0), n(Way.Wifi, false, false, "Home", false, at = 2_000), true, true, m).first)
        // the SIM came up by itself: nothing to do
        assertEquals(NetAction.Idle, InternetRules.step(n(Way.Wifi, true, false, "Home", true, at = 0), n(Way.CloudSim, true, true, at = 2_000), true, true, m).first)
    }

    @Test fun guardLetsGoOfTheAdapterWifiWithinAMinute() {
        // safety: Hearth Truck's own Wi-Fi never costs the stereo its internet for more than a minute
        var m = InternetRules.Memory()
        val joined = n(Way.CloudSim, true, true, mine = "WiFi_OBDII", at = 0)
        m = InternetRules.step(null, joined, true, true, m).second
        val down = n(Way.None, false, false, mine = "WiFi_OBDII", at = 10_000)
        val r1 = InternetRules.step(joined, down, true, true, m); m = r1.second
        assertEquals(NetAction.Idle, r1.first)
        val r2 = InternetRules.step(down, down.copy(at = 10_000 + InternetRules.GUARD_MS - 1), true, true, m)
        assertEquals(NetAction.Idle, r2.first)
        assertTrue(InternetRules.step(down, down.copy(at = 10_000 + InternetRules.GUARD_MS), true, true, r2.second).first is NetAction.LetGoOfPrivate)
        assertTrue(InternetRules.GUARD_MS <= 60_000)
        // with the SIM still up, never
        assertEquals(NetAction.Idle, InternetRules.step(joined, joined.copy(at = 200_000), true, true, m).first)
    }

    @Test fun explainsAndOffersTheRightFix() {
        val onObd = n(Way.None, false, false, "WiFi_OBDII", false, at = 0)
        val (w, fix) = InternetRules.explain(onObd, keep = true, simInstalled = true)
        assertTrue(w.contains("WiFi_OBDII")); assertEquals("obd", fix)
        assertEquals("sim", InternetRules.explain(n(Way.None, false, false, at = 0), true, true).second)
        assertNull(InternetRules.explain(n(Way.CloudSim, true, true, mine = "WiFi_OBDII", at = 0), true, true).second)
        assertTrue(InternetRules.explain(n(Way.CloudSim, true, true, mine = "WiFi_OBDII", at = 0), true, true).first.contains("same time"))
    }

    @Test fun simButtonSaysWhyNot() {
        // red flag: a control that can't work looks disabled and says why
        assertNotNull(simButtonWhyNot(n(Way.None, false, false, "WiFi_OBDII", at = 0), true))
        assertNotNull(simButtonWhyNot(null, true))
        assertNotNull(simButtonWhyNot(n(Way.None, false, false, at = 0), false))
        assertNull(simButtonWhyNot(n(Way.None, false, false, at = 0), true))
        assertEquals("Join WiFi_OBDII again", internetFixLabel("private", "WiFi_OBDII"))
        assertEquals("Find truck data", internetFixLabel("private", ""))
    }

    @Test fun switchesAreRememberedAndNeverFlip() {
        val s = TruckSettings(keepSimWithWifi = false, simBackOnWifiDrop = false)
        val back = TruckSettings.from(JSONObject(s.toJson().toString()))
        assertFalse(back.keepSimWithWifi); assertFalse(back.simBackOnWifiDrop)
        // an older file without them: the defaults, and the rest of the file kept
        val old = TruckSettings.from(JSONObject().put("syncTemps", true))
        assertTrue(old.keepSimWithWifi); assertTrue(old.simBackOnWifiDrop); assertTrue(old.syncTemps)
    }
}
