// Hearth Settings › Hearth Link: your Hearth devices (hosts/hearth-link). Pair with a code, see your devices, the
// games being copied here, and turn sync on or off. Games are picked in Hearth itself (Library › Get from another
// Hearth). Everything goes through hearth-link-settings (the service's socket).
// Pairing: "Pair a device" shows a 6-digit code (the devices on this network list this one as ready) and, when
// asked, a short code for a device somewhere else. Pairing with another: pick it from the list and type its code,
// or type a short code; a wrong code keeps the field open with the tries left.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Hearth Link"
    property var st: null
    property string message: ""
    property bool messageBad: false
    property string joining: ""
    property string joiningName: ""
    property bool pairingBusy: false
    // Whose the next device you pair is (family.rs): "mine" (paired with all your devices, everything shared),
    // "family" (a family member's device: shown on all your devices, you can see it and help on it, nothing of
    // yours goes onto it) or "friend" (this device only, for copying games). Only for this screen, never saved.
    property string pairAs: "mine"
    function f(args) { return page.pairAs === "mine" ? args : args.concat([page.pairAs]); }
    readonly property var pairAsLines: ({
        mine: "Yours: paired with all your devices at once, with your settings, library, saves and status",
        family: "Pick this on your own device. You see it in Your devices and can help on it (wake it, remote desktop). None of your settings, saves or library go onto it",
        friend: "Paired with this device only, just for copying games. Nothing else is shared" })
    // A device of the list whose choices are open (its menu), and what its remote desktop said.
    property string sel: ""
    readonly property var selDev: page.st && page.sel ? (page.st.peers || []).find(p => p.id === page.sel) || null : null
    property var remote: null
    function whose(p) {
        if (p.relation === "family") return p.familySide === "helper" ? "Family · helps on this device · " : "Family member's device · ";
        return p.friend ? "Friend's device · " : "";
    }
    function theirLine(p) {
        const t = p.theirShares || {}, on = [];
        if (t.status) on.push("its status");
        if (t.library) on.push("its game library");
        if (t.saves) on.push("its saves");
        if (t.storage) on.push("your Hearth Storage");
        if (t.backup) on.push("backing the PC up");
        return on.length ? "They share: " + on.join(", ") + ". Only they can change this, on their device" : "They don't share anything else with you yet. Only they can turn that on, on their device";
    }
    function share(key, v) { page.run(["share", page.sel, key, v ? "on" : "off"]); }
    // Hearth Storage's settings (in Hearth Link's status), for its section at the end.
    readonly property var stc: page.st && page.st.storage ? (page.st.storage.config || {}) : null
    readonly property var kinds: ({ handheld: "Handheld", laptop: "Laptop", desktop: "Desktop", tablet: "Tablet", tv: "TV" })
    readonly property string abc: "23456789ABCDEFGHJKMNPQRSTUVWXYZ"
    function say(t, bad) { message = t; messageBad = !!bad; }
    function minsLeft(until) { const m = Math.max(0, Math.ceil((until - Date.now()) / 60000)); return m <= 1 ? "less than a minute left" : m + " min left"; }
    function what(n) { return [kinds[n.kind] || "", n.edition || ""].filter(x => x).join(" · "); }
    // Short codes (hosts/hearth-link shortcode.rs): K7M-4QX-92HC, no 0/O/1/I/L, a check character.
    function squash(t) { return (t || "").replace(/[\s\-._·]/g, "").toUpperCase(); }
    function shortFmt(t) { const c = squash(t).slice(0, 10); return [c.slice(0, 3), c.slice(3, 6), c.slice(6)].filter(x => x).join("-"); }
    function shortCheck(t) {
        const c = squash(t);
        if (/[01OIL]/.test(c)) return "That code doesn't look right: codes never have 0, O, 1, I or L in them";
        for (let i = 0; i < c.length; i++) if (abc.indexOf(c[i]) < 0) return "That code doesn't look right: \"" + c[i] + "\" isn't in codes";
        if (c.length !== 10) return "That code doesn't look right: it's 10 characters, and this is " + c.length;
        let sum = 0;
        for (let i = 0; i < 10; i++) sum += (i + 1) * abc.indexOf(c[i]);
        return sum % 31 ? "That code doesn't look right: one of the characters is off. Check it on the other device" : "";
    }
    function eventLine(ev) {
        if (!ev) return "Waiting for the other device…";
        if (ev.state === "checking") return "Found " + ev.name + ": checking the code…";
        if (ev.state === "wrong") return ev.name + " typed a wrong code (" + ev.triesLeft + (ev.triesLeft === 1 ? " try" : " tries") + " left)";
        return "Waiting for the other device…";
    }
    function joiningLine() {
        const j = page.st && page.st.joining;
        if (!j) return "Pairing…";
        return ({ looking: "Looking up the code…", found: "Found " + j.name, connecting: "Found " + j.name + ": connecting…", checking: "Checking the code with " + j.name + "…" })[j.state] || "Pairing…";
    }
    // A pairing: a wrong code keeps the field open (with the tries left), anything else closes it.
    function join(args, input, okText) {
        page.pairingBusy = true;
        page.say("");
        act.run(page.f(args), r => { page.pairingBusy = false; page.joining = ""; page.say("Paired ✓ with " + ((r && r.name) || page.joiningName) + (r && r.friend ? ": a friend's device, for copying games only" : r && r.relation === "family" ? (r.familySide === "helper" ? ": it can help on this device. What it gets of this one is up to you, on its row below" : ": a family member's device. It shows on your other devices too; none of your things go onto it") : ": it's paired with your other devices too")); page.refresh(); },
                e => { page.pairingBusy = false; const wrong = /^Wrong code/.test(e) && !/last try/.test(e); if (!wrong) page.joining = ""; page.say(e, true); if (wrong) code.focusInput(); page.refresh(); }, input || "");
    }
    function refresh() { job.run(["status"], r => page.st = r, e => { page.st = { error: e }; }); }
    function bytes(n) { return n >= 1e9 ? (n / 1e9).toFixed(1) + " GB" : Math.round((n || 0) / 1e6) + " MB"; }
    function jobLine(t) {
        const names = { waiting: "Waiting for the other device", interrupted: "Interrupted", preparing: "Getting ready", comparing: "Comparing with what's here",
                        copying: "Copying", finishing: "Finishing", paused: "Paused", done: "Done", error: "Didn't work", cancelled: "Cancelled" };
        let s = names[t.state] || t.state;
        if (t.state === "copying" && t.total) s += " · " + Math.floor(100 * t.done / t.total) + "% of " + bytes(t.total) + (t.speed ? " · " + bytes(t.speed) + "/s" : "");
        if (t.state === "done" && t.note) s += " · " + t.note;
        if (t.state === "error" && t.error) s += ": " + t.error;
        if (t.relay && t.state !== "done") s += " · through a relay (slower)";
        return s;
    }
    Component.onCompleted: refresh()
    Timer { interval: 2000; running: page.visible; repeat: true; onTriggered: if (!job.busy) page.refresh() }
    SetJob { id: job; helper: "hearth-link-settings" }
    SetJob { id: act; helper: "hearth-link-settings" }
    function run(args, ok, input) { act.run(args, () => { if (ok) page.say(ok); page.refresh(); }, e => page.say(e, true), input || ""); }

    Text {
        visible: !!page.st && !!page.st.error
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: page.st && page.st.error ? page.st.error : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetHeader { text: "This device"; visible: !!page.st && !!page.st.me }
    SetRow {
        visible: !!page.st && !!page.st.me
        icon: "display"; chevron: false; title: page.st && page.st.me ? page.st.me.name : ""
        sub: page.st && page.st.me ? [page.what(page.st.me), "Its name on your other Hearth devices"].filter(x => x).join(" · ") : ""
    }
    SetField { id: newName; visible: !!page.st && !!page.st.me; placeholder: "Rename this device"; onSubmitted: t => { if (t.trim()) page.run(["set", "name", t.trim()], "Renamed"); newName.text = ""; } }
    // ---- Share this device's AI (docs/AI-SHARE.md): its own page, SetHomeAIDevices.qml
    SetRow {
        visible: !!page.st && !!page.st.me
        icon: "mic"; title: "Share this device's AI"
        sub: "Its AI (chat, voices, pictures, speech to text) for your other devices and the Command Center, over the Hearth network"
        onActivated: SettingsNav.openPage("hs-aidevices")
    }
    // ---- end Share this device's AI
    SetRow {
        visible: !!page.st && !!page.st.me && !page.st.pairing
        icon: "lock"; title: "Pair a device"
        sub: page.st && page.st.pairEvent && page.st.pairEvent.state === "paired" ? "Paired ✓ with " + page.st.pairEvent.name + ". Select to pair another"
           : page.st && page.st.pairEvent && page.st.pairEvent.state === "locked" ? "Too many wrong codes, so pairing stopped. Select for a new code"
           : "Shows a code to type on your other Hearth device"
        onActivated: page.run(page.f(["pair-open"]))
    }
    SetChoice {
        visible: !!page.st && !!page.st.me
        icon: "users"; title: "The next device you pair is"
        sub: page.pairAsLines[page.pairAs]
        options: [{ value: "mine", label: "My device" }, { value: "family", label: "A family member's device" }, { value: "friend", label: "A friend's device" }]
        current: page.pairAs
        onChosen: v => page.pairAs = v
    }
    SetRow {
        visible: !!page.st && !!page.st.pairing && !!page.st.pairing.code
        icon: "lock"; chevron: false
        title: page.st && page.st.pairing && page.st.pairing.code ? "Code: " + page.st.pairing.code.slice(0, 3) + " " + page.st.pairing.code.slice(3) : ""
        sub: page.st && page.st.pairing ? page.eventLine(page.st.pairEvent) + " On the other device: Settings › Hearth Link, pick " + page.st.me.name + " and type this code. " + page.minsLeft(page.st.pairing.until) + "." : ""
    }
    SetRow {
        visible: !!page.st && !!page.st.pairing && !!page.st.pairing.netCode
        icon: "globe"; chevron: false
        title: page.st && page.st.pairing && page.st.pairing.netCode ? "Code for somewhere else: " + page.st.pairing.netCode : ""
        sub: page.st && page.st.pairing && page.st.pairing.netCode ? "On the other device: Settings › Hearth Link › Enter a code. Works once, " + page.minsLeft(page.st.pairing.netUntil) + "." : ""
    }
    SetRow {
        visible: !!page.st && !!page.st.pairing && !page.st.pairing.netCode && page.st.shortCodes !== false
        icon: "globe"; title: "Not on the same network?"; sub: "Get a code to type on a device somewhere else (over the internet)"
        onActivated: page.run(page.f(["pair-open-internet"]))
    }
    SetRow {
        visible: !!page.st && !!page.st.pairing
        icon: "close"; title: "Stop pairing"; chevron: false
        onActivated: page.run(["pair-close"])
    }
    // Your Tailscale devices, one list with Hearth Link's (the owner, Dec 3: "Both link and Tail scale need to be
    // connected", "need to be able to move them to the friends or family", "even if im signed into thiers"; checklist
    // settings-sections-w11.md, board 3). Your choice wins whatever account it's signed in to; nothing changes by itself.
    readonly property var tailnet: page.st && page.st.tailnet ? page.st.tailnet : null
    function osWord(o) { return ({ linux: "Linux", windows: "Windows", android: "Android", ios: "iPhone or iPad", macos: "Mac" })[(o || "").toLowerCase()] || "Device"; }
    SetHeader { text: "Your Tailscale devices"; visible: !!page.st && !!page.st.me && !!page.tailnet }
    SetRow {
        visible: !!page.st && !!page.st.me && !!page.tailnet
        icon: "wifi"; chevron: true
        title: (page.st && page.st.tailscaleAccount ? "Tailscale signed in as " + page.st.tailscaleAccount : "Tailscale") + ": "
               + (page.tailnet && page.tailnet.length ? page.tailnet.length + " devices, " + page.tailnet.filter(d => !!d.paired).length + " with Hearth paired" : "no other devices on your account")
        sub: "Each Hearth device on it pairs by itself. Your choice of yours, a family member's or a friend's wins, whatever account it's signed in to, and never changes by itself"
        onActivated: SettingsNav.openPage("hs-tailscale")
    }
    Repeater {
        model: page.st && page.st.me && page.tailnet ? page.tailnet : []
        delegate: SetChoice {
            required property var modelData
            readonly property bool hearth: !!modelData.paired
            readonly property string name: hearth && modelData.paired.name ? modelData.paired.name : modelData.host
            icon: ["android", "ios"].indexOf((modelData.os || "").toLowerCase()) >= 0 ? "pad" : "display"
            title: name
            sub: page.osWord(modelData.os) + (hearth ? " with Hearth · paired, " + (modelData.paired.relation === "family" ? "a family member's" : modelData.paired.relation === "friend" ? "a friend's" : "yours")
                 : modelData.online ? " · no Hearth on it, so nothing to pair" : " · not paired") + " · " + (modelData.online ? "On" : "Off")
            enabled: hearth || modelData.online
            options: hearth || modelData.online ? [{ value: "mine", label: "Mine" }, { value: "family", label: "Family" }, { value: "friend", label: "Friend" }] : []
            current: modelData.kind || (hearth ? (modelData.paired.relation || "mine") : "")
            onChosen: v => page.run(["tailnet-kind", modelData.host, v])
        }
    }
    SetRow {
        visible: !!page.st && !!page.st.me && !!page.tailnet
        icon: "update"; chevron: false; title: "Look for them now"; sub: "Asks Tailscale again and pairs any Hearth device of yours that's on"
        onActivated: page.run(["tailnet-now"])
    }
    SetHeader { text: "Pair with a device"; visible: !!page.st && !!page.st.me }
    SetRow {
        visible: page.pairingBusy
        icon: "update"; chevron: false; title: page.joiningLine()
    }
    Repeater {
        model: page.st ? (page.st.nearby || []) : []
        delegate: SetRow {
            required property var modelData
            icon: modelData.kind === "handheld" || modelData.kind === "tablet" ? "pad" : "display"; title: modelData.name
            chevron: modelData.pairing
            sub: (page.what(modelData) ? page.what(modelData) + " · " : "")
                 + (page.joining === modelData.id ? "Type the 6-digit code it shows below, then Enter" : modelData.pairing ? "Ready to pair: select, then type the code it shows" : "To pair, select Pair a device on it first")
            onActivated: {
                if (!modelData.pairing) { page.say("On " + modelData.name + ", select Settings › Hearth Link › Pair a device first", true); return; }
                page.joining = modelData.id; page.joiningName = modelData.name; page.say(""); code.focusInput();
            }
        }
    }
    Text {
        visible: !!page.st && !!page.st.me && !(page.st.nearby || []).some(n => n.pairing)
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "Looking for Hearth devices on this network. On the other device, select Settings › Hearth Link › Pair a device."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetField {
        id: code
        visible: page.joining !== ""
        placeholder: "The 6-digit code " + (page.joiningName || "it") + " shows"
        onSubmitted: t => { const c = t.replace(/\D/g, ""); if (c.length !== 6) { page.say("The code is 6 digits", true); return; } page.join(["join", page.joining], c); code.text = ""; }
    }
    SetField {
        id: shortField
        visible: !!page.st && !!page.st.me && page.st.shortCodes !== false
        placeholder: "Enter a code from a device somewhere else (like K7M-4QX-92HC), then Enter"
        onTextChanged: { const f = page.shortFmt(text); if (f !== text && page.squash(text).length <= 10) text = f; }
        onSubmitted: t => {
            const bad = page.shortCheck(t);
            if (bad) { page.say(bad, true); return; }
            page.joiningName = "the other device"; page.join(["join-code"], page.shortFmt(t)); shortField.text = "";
        }
    }
    SetRow {
        visible: !!page.st && !!page.st.me
        icon: "info"; chevron: false; title: "Other ways: this device's long link"
        sub: page.st && page.st.me ? page.st.me.ticket : ""
    }
    SetField {
        id: far
        visible: !!page.st && !!page.st.me
        placeholder: "Other ways: paste the other device's long link, then Enter"
        onSubmitted: t => { if (t.trim()) { page.joining = t.trim(); page.joiningName = "the other device"; far.text = ""; code.focusInput(); } }
    }
    SetHeader { text: "Your devices"; visible: !!page.st && !!page.st.peers }
    Repeater {
        model: page.st ? (page.st.peers || []) : []
        delegate: SetRow {
            required property var modelData
            icon: modelData.relation === "family" ? "users" : modelData.friend ? "user" : "display"; title: modelData.name
            sub: page.whose(modelData) + (modelData.online ? "Online" : modelData.lastSeen ? "Not on right now" : "Not reached yet")
                 + (modelData.introducedBy ? " · paired through " + modelData.introducedBy : "") + " · select for its choices"
            value: modelData.online ? "Online" : ""
            chevron: true
            onActivated: { page.sel = page.sel === modelData.id ? "" : modelData.id; page.remote = null; }
        }
    }
    // ---- one device's choices (its menu): whose it is, a family device's switches, help on it, unpair.
    SetHeader { text: page.selDev ? page.selDev.name : ""; visible: !!page.selDev }
    SetRow {
        visible: !!page.selDev && page.selDev.relation !== "family"
        icon: "users"; title: "Make it a family member's device"
        sub: "It stays on your devices and you can help on it, but it stops getting your settings, library, saves and status right away"
        onActivated: page.run(["make-family", page.sel], page.selDev.name + " is a family member's device now")
    }
    SetRow {
        visible: !!page.selDev && !page.selDev.friend
        icon: "user"; title: "Make it a friend's device"
        sub: "This device stops sharing anything with it but game copies, right away"
        onActivated: page.run(["make-friend", page.sel], page.selDev.name + " is a friend's device now")
    }
    SetRow {
        visible: !!page.selDev && page.selDev.relation !== "mine"
        icon: "display"; title: "Make it one of my devices"
        sub: "Both devices have to agree: unpair it, then pair again and pick My device on both"
        onActivated: page.run(["make-mine", page.sel])
    }
    // What this device lets that family device see (its status), on either side.
    SetSwitch {
        visible: !!page.selDev && page.selDev.relation === "family"
        icon: "eye"; title: "Let it see this device's status"
        sub: "Battery, use, temperatures, drives and what's playing, for " + (page.selDev ? page.selDev.name : "") + " only"
        checked: !!page.selDev && !!page.selDev.shares && page.selDev.shares.status
        onToggled: v => page.share("status", v)
    }
    // On the family member's own device: what it shares with the person who helps on it. All off to start with;
    // only changed here.
    SetSwitch {
        visible: !!page.selDev && page.selDev.relation === "family" && page.selDev.familySide !== "member"
        icon: "store"; title: "Share my game library"
        sub: "Favorites, hidden games, collections and play time, both ways with " + (page.selDev ? page.selDev.name : "") + ". Never settings"
        checked: !!page.selDev && !!page.selDev.shares && page.selDev.shares.library
        onToggled: v => page.share("library", v)
    }
    SetSwitch {
        visible: !!page.selDev && page.selDev.relation === "family" && page.selDev.familySide !== "member"
        icon: "update"; title: "Back up my saves"
        sub: "Game saves kept on their Hearth Storage, and saves follow you there"
        checked: !!page.selDev && !!page.selDev.shares && page.selDev.shares.saves
        onToggled: v => page.share("saves", v)
    }
    SetSwitch {
        visible: !!page.selDev && page.selDev.relation === "family" && page.selDev.familySide !== "member"
        icon: "store"; title: "Use Hearth Storage (shared folders, the game archive, backups)"
        sub: "Their shared folders, their game archive and their download caches, from this device"
        checked: !!page.selDev && !!page.selDev.shares && page.selDev.shares.storage
        onToggled: v => page.share("storage", v)
    }
    SetSwitch {
        visible: !!page.selDev && page.selDev.relation === "family" && page.selDev.familySide !== "member"
        icon: "update"; title: "Back up this PC"
        sub: "This PC's saves and screenshots backed up to their Hearth Storage"
        checked: !!page.selDev && !!page.selDev.shares && page.selDev.shares.backup
        onToggled: v => page.share("backup", v)
    }
    // On your side: what the family member chose (only shown), and helping on it.
    SetRow {
        visible: !!page.selDev && page.selDev.relation === "family" && page.selDev.familySide !== "helper"
        icon: "info"; chevron: false; interactive: false
        title: "What they share with you"; sub: page.selDev ? page.theirLine(page.selDev) : ""
    }
    // One of your own devices: Remote play with no PIN (Hearth pairs Moonlight by itself: tailnet.rs, peer.play).
    SetRow {
        visible: !!page.selDev && page.selDev.relation === "mine" && page.selDev.online
        icon: "play"; title: "Play on it from here"
        sub: "Its desktop here with Moonlight, over Hearth Link (no Tailscale needed). No PIN: Hearth pairs Moonlight with it by itself"
        onActivated: page.run(["play", page.sel], "Connecting to " + page.selDev.name + "…")
    }
    SetRow {
        visible: !!page.selDev && (page.selDev.relation === "mine" || (page.selDev.relation === "family" && page.selDev.familySide !== "helper"))
        icon: "play"; title: "Remote desktop"
        sub: page.remote ? (page.remote.on ? "In Moonlight, add " + page.remote.host + (page.remote.tailscale ? "" : " (it isn't signed in to Tailscale right now)") + ". Select to open Moonlight"
                                           : "Use this PC from anywhere is off on it: it has to be turned on there (Settings › Remote play)")
                         : "Its screen here with Moonlight, through Tailscale. Select to see how to reach it"
        onActivated: {
            if (page.remote && page.remote.on) { Quickshell.execDetached(["sh", "-c", "command -v moonlight >/dev/null && exec moonlight || exec flatpak run com.moonlight_stream.Moonlight"]); return; }
            act.run(["remote", page.sel], r => page.remote = r, e => page.say(e, true));
        }
    }
    SetField {
        visible: !!page.selDev && !!page.remote && page.remote.on
        placeholder: "Moonlight's 4-number PIN for " + (page.selDev ? page.selDev.name : "it") + ", then Enter"
        onSubmitted: t => { const c = t.replace(/\D/g, ""); if (c.length !== 4) { page.say("Moonlight's PIN is 4 numbers", true); return; } act.run(["remote-pin", page.sel], () => page.say("Sent: Moonlight is paired with it"), e => page.say(e, true), c); text = ""; }
    }
    SetRow {
        visible: !!page.selDev && !page.selDev.online && !!page.selDev.canWake
        icon: "power"; title: "Wake it"; sub: "Wake-on-LAN (it has to be set to wake from the network)"
        onActivated: page.run(["wake", page.sel], "Waking " + page.selDev.name + "…")
    }
    SetRow {
        visible: !!page.selDev
        icon: "trash"; title: "Unpair it"
        sub: page.selDev && page.selDev.friend ? "Nothing is copied between them anymore, until you pair again" : "Nothing is shared with it anymore, until you pair again. Your other devices remove it too"
        onActivated: { page.run(["unpair", page.sel], "Unpaired " + page.selDev.name); page.sel = ""; }
    }
    SetRow {
        visible: !!page.st && (page.st.peers || []).length > 0
        icon: "cpu"; title: "Your devices"; chevron: true
        sub: "Each device's battery, use, temperatures, drives and what's playing, with the last hour"
        onActivated: SettingsNav.openPage("devices")
    }
    SetHeader { text: "Copies"; visible: !!page.st && (page.st.transfers || []).length > 0 }
    Repeater {
        model: page.st ? (page.st.transfers || []) : []
        delegate: SetRow {
            required property var modelData
            icon: "store"; title: modelData.title + (modelData.from ? " from " + modelData.from : "")
            sub: page.jobLine(modelData) + (["copying", "waiting", "preparing", "comparing"].includes(modelData.state) ? " · select to pause" : ["paused", "error", "interrupted"].includes(modelData.state) ? " · select to resume" : "")
            onActivated: {
                if (["copying", "waiting", "preparing", "comparing"].includes(modelData.state)) page.run(["pause", modelData.id], "Paused");
                else if (["paused", "error", "interrupted"].includes(modelData.state)) page.run(["resume", modelData.id], "Resumed");
            }
        }
    }
    SetRow {
        visible: !!page.st && (page.st.peers || []).length > 0
        icon: "store"; title: "Get a game from another Hearth"; sub: "Pick the game in your library's Get from another Hearth. Opens in the Hearth app's window for now."
        onActivated: { Quickshell.execDetached(["nimbus", "--windowed", "--page", "library"]); SettingsNav.toast("Opening your library in the Hearth app…"); }
    }
    Repeater {
        model: page.st ? (page.st.signInHints || []) : []
        delegate: Text { required property var modelData; Layout.fillWidth: true; Layout.leftMargin: 4; text: modelData.text; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap }
    }
    SetHeader { text: "Settings"; visible: !!page.st && !!page.st.settings }
    SetSwitch {
        visible: !!page.st && !!page.st.settings
        icon: "update"; title: "Keep Hearth data in sync"
        sub: "Favorites, collections, play time, per-game settings, profile, appearance, controller layouts. Never sign-ins."
        checked: !!page.st && !!page.st.settings && page.st.settings.sync
        onToggled: v => page.run(["set", "sync", v ? "on" : "off"])
    }
    SetSwitch {
        visible: !!page.st && !!page.st.settings
        icon: "wifi"; title: "Pair my Tailscale devices by themselves"
        sub: "Devices signed in to Tailscale with your account become your devices here, with no code (Hearth asks Tailscale who each one belongs to). A family member's or a friend's device stays as it is; one you removed stays removed"
        checked: !!page.st && !!page.st.settings && page.st.settings.tailscale !== false
        onToggled: v => page.run(["set", "tailscale", v ? "on" : "off"])
    }
    SetSwitch {
        visible: !!page.st && !!page.st.settings
        icon: "store"; title: "Accept games from my devices without asking"
        checked: !!page.st && !!page.st.settings && page.st.settings.alwaysAccept
        onToggled: v => page.run(["set", "alwaysAccept", v ? "on" : "off"])
    }
    // Your devices (SetDevices.qml): a Mantel setting (desktop.json shareStatus), on unless you turn it off; only
    // devices paired with this one can ask, over Hearth Link.
    SetSwitch {
        icon: "eye"; title: "Let my other devices see this device's status"
        sub: "Battery, use, temperatures, drives and what's playing, only for devices paired with this one. Never the internet."
        checked: Settings.shareStatus
        onToggled: v => Settings.shareStatus = v
    }
    SetChoice {
        visible: !!page.st && !!page.st.settings
        title: "Relay"; sub: "Only when two devices can't connect directly over the internet; the data stays encrypted end to end"
        options: [{ value: "default", label: "n0's public relays" }, { value: "off", label: "Off (same network only)" }]
        current: page.st && page.st.settings ? page.st.settings.relay : "default"
        onChosen: v => page.run(["set", "relay", v], "Hearth Link restarts with the new setting")
    }
    // Hearth Storage (hosts/hearth-link storage.rs, saves.rs, health.rs), in the same sections as Game Mode's page:
    // this device's role, servers & devices (health, remove), shared folders, backups & saves, advanced. Browsing,
    // moving games, media and downloads open in the Hearth app's window for now (--page storage, docs/SETTINGS-MOVE.md
    // "Interim"); shared folders on other
    // devices show up in Hearth Files.
    property var devs: null
    property string removing: ""
    function devLine(d) {
        const b = d.battery, boot = d.boot || {};
        return [d.me ? "This device" : d.online ? "Online" : (d.lastSeen ? "Last seen " + new Date(d.lastSeen).toLocaleString() : "Not seen yet"),
                b && b.percent !== undefined && b.percent !== null ? "Battery " + b.percent + "%" + (b.charging ? " (charging)" : "") : "",
                d.free !== undefined && d.free !== null ? page.bytes(d.free) + " free" : "",
                d.lastBackup ? "Backed up " + new Date(d.lastBackup).toLocaleString() : "",
                d.version ? "Hearth " + d.version + (d.upToDate === false ? " (" + d.newest + " is out)" : "") : "",
                boot.fellBack ? "Last update didn't start: went back to the previous version" : boot.good === false ? "Start not confirmed yet" : ""].filter(x => x).join(" · ");
    }
    function loadDevices() { if (page.stc) devJob.run(["devices"], r => page.devs = r, e => {}); }
    SetJob { id: devJob; helper: "hearth-link-settings" }
    Timer { interval: 60000; running: page.visible && !!page.stc; repeat: true; triggeredOnStart: true; onTriggered: if (!devJob.busy) page.loadDevices() }

    SetHeader { text: "Hearth Storage · This device"; visible: !!page.stc }
    SetSwitch {
        visible: !!page.stc
        icon: "store"; title: "Use this device as Hearth Storage"
        sub: "A home server for your paired Hearth devices: shared folders, games kept for them, their backups and saves. Only paired devices; nothing is opened to the internet."
        checked: !!page.stc && !!page.stc.server
        onToggled: v => page.run(["storage-set", "server", v ? "on" : "off"])
    }
    SetHeader { text: "Servers & devices"; visible: !!page.stc && !!page.devs && (page.devs.devices || []).length > 0 }
    Text {
        visible: !!page.devs && !!page.devs.serverOffline
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: (page.devs && page.devs.serverName ? page.devs.serverName : "Your Hearth Storage") + " isn't answering (asleep or away), so only what this device knows is shown."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    Repeater {
        model: page.stc && page.devs ? (page.devs.devices || []) : []
        delegate: SetRow {
            required property var modelData
            icon: "display"; title: modelData.name + (modelData.server ? " · Hearth Storage" : "")
            sub: page.devLine(modelData) + (modelData.me ? "" : " · select to remove it")
            value: modelData.me || modelData.online ? "OK" : "Off"
            chevron: !modelData.me
            onActivated: if (!modelData.me) page.removing = (page.removing === modelData.id ? "" : modelData.id)
        }
    }
    SetRow {
        visible: page.removing !== ""
        icon: "trash"; title: "Remove it"; sub: "Unpaired from your devices. What Hearth Storage keeps of it stays. It can pair again any time."
        onActivated: { page.run(["device-remove", page.removing], "Removed"); page.removing = ""; page.loadDevices(); }
    }
    SetRow {
        visible: page.removing !== ""
        icon: "trash"; title: "Remove it and delete its backups and archived games"
        sub: "Also frees their space on Hearth Storage. This can't be undone."
        onActivated: { page.run(["device-remove", page.removing, "backups", "archive"], "Removed, and its backups and games deleted"); page.removing = ""; page.loadDevices(); }
    }
    SetHeader { text: "Shared folders"; visible: !!page.stc && !!page.stc.server }
    Repeater {
        model: page.stc && page.stc.server ? (page.stc.shares || []) : []
        delegate: SetRow {
            required property var modelData
            icon: "store"; title: modelData.name
            sub: modelData.path + " · select to stop sharing it"
            onActivated: page.run(["share-remove", modelData.id], modelData.name + " isn't shared anymore")
        }
    }
    SetRow {
        visible: !!page.stc && !!page.stc.server
        icon: "store"; title: "Share a folder"; sub: "Type its full path (in Home or on a drive). Hidden files are never shared."
        onActivated: { shareField.visible = !shareField.visible; if (shareField.visible) shareField.focusInput(); }
    }
    SetField {
        id: shareField
        visible: false
        placeholder: "Folder to share, like /home/you/Videos"
        onSubmitted: t => { if (t.trim()) page.run(["share-add", t.trim()], "Shared"); shareField.text = ""; shareField.visible = false; }
    }
    SetHeader { text: "Backups & saves"; visible: !!page.stc && (!!page.stc.backupTo || !!page.stc.server) }
    SetRow {
        visible: !!page.stc && !!page.stc.backupTo
        icon: "update"; title: "Back up now"
        sub: "Saves and screenshots to your Hearth Storage (only what changed)" + (page.stc && page.stc.lastBackup ? " · last " + new Date(page.stc.lastBackup).toLocaleString() : "")
        onActivated: page.run(["backup-now"], "Backing up")
    }
    SetSwitch {
        visible: !!page.stc && !!page.stc.backupTo
        icon: "update"; title: "Saves follow you"
        sub: "Games without their store's cloud saves get their newest save from Hearth Storage before they start, and send it back after. If both changed, you're asked."
        checked: !!page.stc && page.stc.savesFollow !== false
        onToggled: v => page.run(["storage-set", "savesFollow", v ? "on" : "off"])
    }
    SetSwitch {
        visible: !!page.stc && !!page.stc.server
        icon: "store"; title: "Keep backups and saves for my devices"
        checked: !!page.stc && !!page.stc.backups
        onToggled: v => page.run(["storage-set", "backups", v ? "on" : "off"])
    }
    SetHeader { text: "Advanced"; visible: !!page.stc && !!page.stc.server }
    SetSwitch {
        visible: !!page.stc && !!page.stc.server
        icon: "update"; title: "Away from home"
        sub: "Your devices can use it when they aren't home, over Hearth Link's encrypted connection. No port is opened."
        checked: !!page.stc && !!page.stc.away
        onToggled: v => page.run(["storage-set", "away", v ? "on" : "off"])
    }
    SetSwitch {
        visible: !!page.stc && !!page.stc.server
        icon: "display"; title: "Windows sharing (SMB)"
        sub: "The shared folders for Windows PCs on this network (port 445, this network only). Its password, media and downloads: Hearth Storage's extras, below."
        checked: !!page.stc && !!page.stc.smb
        onToggled: v => page.run(["storage-set", "smb", v ? "on" : "off"])
    }
    SetRow {
        visible: !!page.stc && !!page.stc.server
        icon: "open"; title: "Hearth Storage's extras"
        sub: "The Windows sharing password, browsing the game archive, media and downloads. Opens in the Hearth app's window for now."
        onActivated: { Quickshell.execDetached(["nimbus", "--windowed", "--page", "storage"]); SettingsNav.toast("Opening Hearth Storage in the Hearth app…"); }
    }
    Text {
        visible: page.message !== ""
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: page.message; color: page.messageBad ? Theme.danger : Theme.flame
        font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
}
