package dev.hearthos.truck

import dev.hearthos.truck.link.HearthLink
import dev.hearthos.truck.link.LinkPc
import dev.hearthos.truck.ui.pages.pairCodeWords
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/** Hearth Link in Hearth Truck: what it says it is, which PCs it lists, and what PC Remote Play sends it. */
class HearthLinkTests {
    private val pc1 = "a".repeat(64)
    private val pc2 = "b".repeat(64)

    @Test fun itSaysItsATruck() {
        // Hearth Link's KINDS has "truck" (discovery.rs); PC Remote Play lists it as Your truck, never as a PC.
        assertEquals("truck", HearthLink.ENV["HEARTH_LINK_KIND"])
        assertEquals("Hearth Truck", HearthLink.ENV["HEARTH_LINK_EDITION"])
    }

    @Test fun onlyYourOwnPcsAreListedOnFirst() {
        val status = JSONObject("""{"me": {"id": "${"c".repeat(64)}", "name": "Truck"}, "peers": [
            {"id": "$pc2", "name": "Laptop", "online": false, "relation": "mine", "kind": "laptop"},
            {"id": "$pc1", "name": "Nvidia PC", "online": true, "relation": "mine", "kind": "desktop"},
            {"id": "${"d".repeat(64)}", "name": "Living room TV", "online": true, "relation": "mine", "kind": "tv"},
            {"id": "${"e".repeat(64)}", "name": "Phone", "online": true, "relation": "mine", "kind": "phone"},
            {"id": "${"f".repeat(64)}", "name": "Dad's PC", "online": true, "relation": "family", "kind": "desktop"},
            {"id": "${"0".repeat(64)}", "name": "Friend", "online": true, "relation": "friend", "kind": "desktop"},
            {"id": "ts:x", "name": "Odd", "online": true, "relation": "mine", "kind": "desktop"}
        ]}""")
        val s = HearthLink.parseStatus(status)
        assertEquals("Truck", s.name)
        assertEquals(listOf(LinkPc(pc1, "Nvidia PC", true, "desktop"), LinkPc(pc2, "Laptop", false, "laptop")), s.pcs)
        assertEquals(emptyList<LinkPc>(), HearthLink.parseStatus(JSONObject()).pcs)
    }

    @Test fun pcRemotePlaysAskIsOpenedAndNothingElse() {
        val items = JSONArray("""[
            {"kind": "stream", "title": "Nvidia PC", "stream": {"pc": "${pc1.uppercase()}"}},
            {"kind": "link", "url": "https://example.com"},
            {"kind": "stream", "stream": {"pc": "../etc"}},
            {"kind": "stream", "stream": {"pc": "$pc2"}}
        ]""")
        assertEquals(listOf(pc1 to "Nvidia PC", pc2 to "your PC"), HearthLink.streamsIn(items))
    }

    @Test fun thePairingCodeReadsInTwoHalves() {
        assertEquals("123 456", pairCodeWords("123456"))
        assertEquals("123 456", pairCodeWords("123-456"))
        assertEquals("··· ···", pairCodeWords(""))
    }
}
