package dev.hearthos.tv

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Follow my PC, quick settings and notifications (docs/mockups/hearth-tv-match-hearth): what's read is shown as it is. */
class QuickTest {
    @Test fun thePcsLookIsReadTheSameWayAsOnTheTruck() {
        val pc = PcLook.parse("chris-hearth", JSONObject("""{"look":"arcade","mode":"dark","accent":"#23D3EE","wallpaper":"/home/chris/a.jpg"}"""))
        assertEquals(PcLook("chris-hearth", "arcade", true, "#23d3ee", "/home/chris/a.jpg"), pc)
        assertEquals("/home/chris/a.jpg", pc.pictureFile)
        assertEquals("kept as it was", pc, PcLook.from(pc.toJson()))
        assertEquals("glass", PcLook.parse("p", JSONObject("""{"look":"hearthglass"}""")).look)
        // a look the TV's three don't have: its colors still come; Hearth's own wallpapers aren't sent, the TV has them
        val other = PcLook.parse("p", JSONObject("""{"look":"steam","mode":"light","accent":"red","wallpaper":"builtin:slate-dusk"}"""))
        assertEquals(PcLook("p", "", false, "", "builtin:slate-dusk"), other)
        assertEquals("", other.pictureFile)
        assertEquals("", PcLook.parse("p", JSONObject("""{"wallpaper":"/usr/share/backgrounds/hearth/hearth-peaks.jpg"}""")).pictureFile)
        assertEquals("a video isn't a picture", "", PcLook.parse("p", JSONObject("""{"wallpaper":"/home/chris/a.mp4"}""")).wallpaper)
        assertNull("nothing read yet", PcLook.from(JSONObject()))
    }

    @Test fun onlyYourOwnPcsAreFollowed() {
        val st = JSONObject("""{"ok":true,"data":{"peers":[
            {"id":"a","name":"Ally","online":false,"relation":"mine","kind":"handheld"},
            {"id":"b","name":"chris-hearth","online":true,"relation":"mine","kind":"desktop"},
            {"id":"c","name":"Sam's PC","online":true,"relation":"friend","friend":true,"kind":"desktop"},
            {"id":"d","name":"Dad's PC","online":true,"relation":"family","kind":"desktop"},
            {"id":"e","name":"Truck","online":true,"relation":"mine","kind":"truck"},
            {"id":"f","name":"Old Link","online":true}]}}""")
        val pcs = LinkPc.list(st)
        assertEquals(listOf("b", "f", "a"), pcs.map { it.id })
        assertEquals("b", LinkPc.pick(pcs, "")?.id)
        assertNull("the one picked is off: nothing else is followed instead", LinkPc.pick(pcs, "a"))
        assertTrue(LinkPc.list(JSONObject("""{"ok":false,"error":"starting"}""")).isEmpty())
    }

    @Test fun thePcsPrinterIsReadAsItSaysIt() {
        val p = PcPrinter.parse("1", "Adventurer 5M", JSONObject("""{"ok":true,"state":"printing","progress":62.0,"left":2280,"file":"Lantern.gcode"}"""))!!
        assertEquals("Lantern, 62 % printed", p.title); assertEquals("38 min left on the Adventurer 5M", p.about); assertTrue(p.printing)
        assertFalse(PcPrinter.parse("1", "x", JSONObject("""{"ok":true,"state":"idle","progress":null,"left":null}"""))!!.printing)
        assertNull(PcPrinter.parse("1", "x", JSONObject("""{"ok":false}""")))
    }

    @Test fun theCouchRoomIsTheOneOnThePc() {
        val r = CouchRoom.parse(JSONObject("""{"current":"r2","act:default":{"name":"Desk","icon":"display"},"act:r2":{"name":"Living room","icon":"couch"}}"""))!!
        assertEquals(CouchRoom("r2", "Living room", true, "default"), r)
        assertFalse(CouchRoom.parse(JSONObject("""{"act:x":{"name":"Couch"}}"""))!!.here)
        assertNull("no Couch room: the tile says so", CouchRoom.parse(JSONObject("""{"current":"default","act:default":{}}""")))
        assertNull(CouchRoom.parse(JSONObject()))
    }

    @Test fun aProgramThatFailedOnThePcSaysWhy() {
        assertEquals("hi", PcFollow.outOf(JSONObject("""{"code":0,"out":"hi"}""")).getOrNull())
        assertEquals("no such file", PcFollow.outOf(JSONObject("""{"code":1,"err":"oops\nno such file\n"}""")).exceptionOrNull()?.message)
        assertEquals("Your PC couldn't do that", PcFollow.outOf(JSONObject("""{"code":1}""")).exceptionOrNull()?.message)
        assertNotNull(PcFollow.lastJson("a warning\n{\"ok\":true}\n"))
        assertNull(PcFollow.lastJson("not json"))
    }

    @Test fun wifiSaysItsNameOnlyWhenAndroidDoes() {
        assertEquals("Home 5G", Quick.ssid("\"Home 5G\"")); assertEquals("", Quick.ssid("<unknown ssid>")); assertEquals("", Quick.ssid(null))
        assertEquals("Home 5G", Quick.nameIn("Wifi is enabled\nWifi is connected to \"Home 5G\"\nWifiInfo: SSID: \"Home 5G\"")); assertEquals("", Quick.nameIn("Wifi is disabled"))
        assertEquals("2.4 GHz", Quick.band(2437)); assertEquals("5 GHz", Quick.band(5180)); assertEquals("6 GHz", Quick.band(6115)); assertEquals("", Quick.band(-1))
    }

    /** Minutes, never milliseconds or seconds. */
    @Test fun theSleepTimerCountsMinutes() {
        assertEquals(30, SleepTimer.minutes(1_000_000 + 30 * 60_000L, 1_000_000)); assertEquals(1, SleepTimer.minutes(1_000_001, 1_000_000))
        assertEquals(0, SleepTimer.minutes(0, 1_000_000)); assertEquals(0, SleepTimer.minutes(1_000_000, 1_000_000))
    }

    @Test fun otherAppsNotificationsWorthShowing() {
        val f = NoticeListener
        assertTrue(f.worthShowing(false, "New episode", 0, null, false))
        assertFalse("ours", f.worthShowing(true, "Hearth TV", 0, null, false))
        assertFalse("a service", f.worthShowing(false, "Running", 0, "service", false))
        assertFalse("no words", f.worthShowing(false, "", 0, null, false))
        assertFalse("still going on", f.worthShowing(false, "Casting", 0, null, true))
    }

    /** The switch did nothing before Dec 24, 2026. */
    @Test fun sendToTvCanBeTurnedOff() {
        assertTrue(SendToTv.allowed(JSONObject())); assertTrue(SendToTv.allowed(JSONObject("""{"link":{"friends":true}}""")))
        assertFalse(SendToTv.allowed(JSONObject("""{"link":{"sendTo":false}}""")))
    }

    @Test fun whatWasSentWaitsUntilYouPlayItOnce() {
        SentItems.clear()
        SentItems.add("chris-hearth", "Holiday 2026.mp4", true, JSONObject("""{"type":"sent","item":{"url":"http://127.0.0.1/secret"}}"""))
        val row = SentItems.list().getJSONObject(0)
        assertEquals("Holiday 2026.mp4", row.getString("title")); assertTrue(row.getBoolean("held"))
        assertFalse("its address isn't in the list", SentItems.list().toString().contains("secret"))
        assertEquals("sent", SentItems.take(row.getString("key"))?.getString("type"))
        assertNull(SentItems.take(row.getString("key")))
        assertEquals(0, SentItems.list().length())
        repeat(30) { SentItems.add("pc", "v$it", false, JSONObject()) }
        assertEquals("the newest ones only", 20, SentItems.list().length())
        SentItems.clear()
    }
}
