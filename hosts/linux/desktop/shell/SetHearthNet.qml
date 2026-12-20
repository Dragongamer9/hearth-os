// Hearth Settings › Hearth network (docs/mockups/hearth-network; checklist docs/mockups/checklists/hearth-network.md):
// a private address and a .hearth name for each of your own Hearth devices, carried by Hearth Link
// (hosts/hearth-link/src/net.rs). Its own section (red flag 24).
//
// What it shows is asked from Hearth Link when the page opens and after each thing you do (hearth-link-settings
// net-status), never remembered (red flag 18). The switch is the only setting and Hearth Link keeps it, only once the
// network really started. Turning it on the first time asks for the admin password once (net-setup: polkit's own
// box, here in your session); "Turn it off" on the problem board takes its part off again (net-remove).
// Opening the page writes nothing. The Rust Settings app's page is hosts/hearth-ui/apps/settings/src/cats/hnet.rs.
//
// "Your home internet, anywhere" (hosts/hearth-link/src/exit.rs; docs/TAILSCALE-MOVE.md, "Exit node on the Hearth
// network"): this PC lets your own devices use its internet (exit-offer), or this device uses one of your PCs'
// (exit-use). Both off unless turned on; turning either on the first time asks for the admin password once. What it
// shows is Hearth Link's answer now (exit-status), asked again every 5 seconds only while one of them is on, so the
// fail-safe ("went back to normal by itself") shows as it happens.
//
// Secure addresses (https; docs/TAILSCALE-MOVE.md "HTTPS on the Hearth network", hosts/hearth-link/src/cert.rs): your
// own Hearth certificate authority signs each PC's .hearth name. Whether this PC trusts it, this PC's own certificate
// and the certificate authority's device are asked from Hearth Link each time (cert-status), never remembered. "Make
// it trusted" asks for the admin password once (cert-trust: polkit's own box, here in your session).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Hearth network"

    property var st: null             // net-status's answer; {} when Hearth Link couldn't be asked
    property var link: null           // hearth-link-settings status: the family's and friends' devices
    property var check: null          // the last Check now
    property bool checking: false
    property int step: 0              // turning it on: 0 nothing, 1 the password, 2 adding it, 3 finding your devices
    property bool busy: false         // turning it off, or taking its part off
    property string error: ""
    property int settle: 0            // asks again a few times after it was turned on
    property var cert: null           // cert-status: trusted here, your certificate authority, this PC's certificate
    property string certBusy: ""      // "trust", "make", "renew" or "save" while that runs
    property string certError: ""
    property var files: null          // files-status: "Receive files from my devices" and what went lately
    property string waking: ""        // the device being woken from here
    readonly property bool autoKnown: answered && st.auto !== undefined
    readonly property bool certAnswered: !!page.cert && page.cert.ca !== undefined
    readonly property bool caKnown: page.certAnswered && page.cert.ca.known === true
    readonly property var leaf: page.certAnswered && page.cert.cert ? page.cert.cert : null

    readonly property bool asked: st !== null
    readonly property bool answered: asked && st.address !== undefined
    readonly property bool on: answered && st.on === true
    readonly property bool running: answered && st.running === true
    readonly property string pc: !answered ? "PC" : st.kind === "laptop" ? "laptop" : st.kind === "handheld" ? "handheld" : st.kind === "tablet" ? "tablet" : st.kind === "tv" ? "TV" : "PC"
    readonly property var peers: answered && st.peers ? st.peers : []
    readonly property var others: link && link.peers ? link.peers.filter(d => d.relation === "family" || d.relation === "friend") : []
    readonly property var checked: check && check.devices ? check.devices : []

    // Your home internet, anywhere (exit.rs)
    property var ex: null             // exit-status's answer; {} when this Hearth Link can't say
    property var found: null          // exit-find: which of your devices share their internet
    property bool finding: false
    property bool exBusy: false
    property string exError: ""
    readonly property bool board3: page.answered && page.step === 0 && page.on && page.running
    readonly property bool exKnown: ex !== null && ex.offer !== undefined
    readonly property bool offerOn: exKnown && ex.offer.on === true
    // What exit-status says about using another PC's internet; {} until it has said (the rows below read it even while
    // hidden: "Cannot read property 'use' of null" in the desktop test while Hearth Link hadn't answered).
    readonly property var exUse: exKnown && ex.use ? ex.use : ({})
    readonly property string usePeer: exUse.peer ? exUse.peer : ""
    readonly property string useName: exKnown ? (exUse.host || exUse.name || "that PC") : ""
    readonly property var sharing: found && found.devices ? found.devices.filter(d => d.offering === true && d.id !== page.usePeer) : []

    SetJob { id: job; helper: "hearth-link-settings" }
    SetJob { id: linkJob; helper: "hearth-link-settings" }
    SetJob { id: certJob; helper: "hearth-link-settings" }

    SetJob { id: exJob; helper: "hearth-link-settings" }
    SetJob { id: findJob; helper: "hearth-link-settings" }
    SetJob { id: exAct; helper: "hearth-link-settings" }
    SetJob { id: filesJob; helper: "hearth-link-settings" }
    SetJob { id: sendJob; helper: "hearth-link-settings" }
    SetJob { id: wakeJob; helper: "hearth-link-settings" }
    SetJob { id: autoJob; helper: "hearth-link-settings" }

    function load() {
        job.run(["net-status"], r => page.st = r, e => { page.st = ({}); if (!page.error) page.error = e; });
        linkJob.run(["status"], r => page.link = r, () => {});
        exJob.run(["exit-status"], r => page.ex = r, () => page.ex = ({}));
        if (!page.certBusy) certJob.run(["cert-status"], r => page.cert = r, e => { page.cert = ({}); page.certError = e; });
        filesJob.run(["files-status"], r => page.files = r, () => page.files = ({}));
    }
    // "Turn on by itself" (net-auto), Send a file (files-send: picked in Hearth Files' Open window), Wake (net-wake:
    // your devices at home send the wake-up), "Receive files from my devices" (files-receive).
    function setAuto(on) {
        autoJob.run(["net-auto", on ? "on" : "off"], r => page.st = r, e => { page.error = e; page.load(); });
    }
    function sendTo(d) {
        sendJob.run(["files-send", d.id], r => { if (!r.cancelled) SettingsNav.toast("Sending it to " + (r.to || d.host) + ": it lands in Downloads › Hearth Link there"); page.load(); },
                    e => { page.error = "It couldn't be sent: " + e; page.load(); });
    }
    function wake(d) {
        if (page.waking !== "") return;
        page.waking = d.id;
        wakeJob.run(["net-wake", d.id], r => { page.waking = ""; page.settle = 6;
                        SettingsNav.toast("Wake-up sent to " + d.host + (r.helpers && r.helpers.length ? " (also by " + r.helpers.join(", ") + ", at home)" : "")); },
                    e => { page.waking = ""; page.error = "It couldn't be woken: " + e; });
    }
    function setReceive(on) {
        filesJob.run(["files-receive", on ? "on" : "off"], () => page.load(), e => { page.error = e; page.load(); });
    }
    function lately() {
        if (!page.files) return "";
        const v = [];
        (page.files.got || []).slice(0, 2).forEach(g => v.push(g.name + " from " + g.from));
        (page.files.sent || []).slice(0, 2).forEach(x => v.push(x.name + " to " + x.to + ": " + (x.state === "sent" ? "sent" : x.state === "failed" ? "didn't go" : "sending")));
        return v.length ? "Lately: " + v.join(" · ") : "";
    }
    function autoSub() {
        if (!page.autoKnown) return "Needs a newer Hearth Link (Hearth Store › Updates)";
        if (page.st.auto !== true) return "Off: it only runs on this " + page.pc + " when you turn it on above";
        if (page.st.setup === "ready") return "On: it starts by itself every time this " + page.pc + " starts, and your devices find each other by name";
        return "On: as soon as it's set up on this " + page.pc + " (turn it on once above; your admin password once) it starts by itself from then on";
    }
    function find() {
        if (page.finding) return;
        page.finding = true;
        findJob.run(["exit-find"], r => { page.finding = false; page.found = r; }, () => { page.finding = false; page.found = ({ devices: [] }); });
    }
    // Turning either on may ask for the admin password once (hearth-link-settings sets it up first).
    function exDo(args, said) {
        if (page.exBusy) return;
        page.exBusy = true; page.exError = "";
        exAct.run(args, r => { page.exBusy = false; page.ex = r; if (said) SettingsNav.toast(said); page.find(); },
                  e => { page.exBusy = false; page.exError = e; exJob.run(["exit-status"], r => page.ex = r, () => {}); });
    }
    function certDo(what, args, done) {
        if (page.certBusy) return;
        page.certError = ""; page.certBusy = what;
        certJob.run(args, r => { page.certBusy = ""; if (r && r.ca !== undefined) page.cert = r; if (done) done(r); page.load(); },
                    e => { page.certBusy = ""; page.certError = e; page.load(); });
    }
    function day(secs) { return Qt.formatDate(new Date(secs * 1000), "MMM d"); }
    Component.onCompleted: load()
    onBoard3Changed: if (board3 && page.found === null) page.find()
    Timer {
        interval: 5000; repeat: true
        running: page.board3 && page.exKnown && (page.offerOn || page.usePeer !== "")
        onTriggered: exJob.run(["exit-status"], r => page.ex = r, () => {})
    }
    Timer {
        interval: 2000; repeat: true; running: page.settle > 0
        onTriggered: { page.settle -= 1; page.load(); if (page.settle === 0 && page.step === 3) page.step = 0; }
    }

    function turnOn() {
        if (page.step !== 0 || page.busy) return;
        page.error = "";
        const ready = page.st.setup === "ready";
        page.step = ready ? 2 : 1;
        // net-setup asks for the password only when this PC isn't set up yet, then turns the network on.
        job.run(["net-setup"], r => { page.st = r; page.step = 3; page.settle = 5; page.load(); },
                e => { page.step = 0; page.error = e; page.load(); });
    }
    function turnOff() {
        if (page.step !== 0 || page.busy) return;
        page.error = ""; page.busy = true;
        job.run(["net-set", "off"], r => { page.busy = false; page.st = r; page.load(); }, e => { page.busy = false; page.error = e; page.load(); });
    }
    function retry() {
        if (page.step !== 0 || page.busy) return;
        page.error = ""; page.busy = true;
        job.run(["net-set", "on"], r => { page.busy = false; page.st = r; page.settle = 3; page.load(); }, e => { page.busy = false; page.error = e; page.load(); });
    }
    function remove() {
        if (page.step !== 0 || page.busy) return;
        page.error = ""; page.busy = true;
        job.run(["net-remove"], r => { page.busy = false; page.st = r; page.load(); }, e => { page.busy = false; page.error = e; page.load(); });
    }
    function checkNow() {
        if (page.checking) return;
        page.checking = true;
        job.run(["net-check"], r => { page.checking = false; page.check = r; if (r.me) page.st = r.me; },
                e => { page.checking = false; page.error = "The check couldn't run: " + e; });
    }
    // (Not "found": that name is exit-find's answer above, and a function by the same name was never called: every
    // device showed no state and no address on Mantel's page, CI picture hn-1-on, Dec 19.)
    function checkedOf(id) { return page.checked.find(c => c.id === id) || null; }
    function online(id) { const d = page.link && page.link.peers ? page.link.peers.find(x => x.id === id) : null; return d ? d.online : undefined; }
    // Connected (how, how fast once checked); answering but its network off; asleep; or not connected yet.
    function state(d) {
        const c = page.checkedOf(d.id);
        const relay = c && typeof c.relay === "boolean" ? c.relay : (typeof d.relay === "boolean" ? d.relay : null);
        const how = relay === null ? "" : relay ? "relay" : "direct";
        if (d.connected) return "Connected" + (how ? " · " + how + (c && typeof c.ms === "number" ? ", " + Math.round(c.ms) + " ms" : "") : "");
        if (c && c.answers === true) return c.network === false ? "Its network is off" : "Not connected yet";
        if (page.online(d.id) === false || (c && c.answers === false)) return "Asleep";
        return "Not connected yet";
    }
    function offers(d) {
        const c = page.checkedOf(d.id);
        if (!c || !c.offers) return "";
        const v = [];
        if (c.offers.files === true) v.push("Files");
        if (c.offers.remote === true) v.push("Remote desktop");
        if (c.offers.homeServer === true) v.push("Home server");
        return v.length ? " · " + v.join(", ") : "";
    }
    // Board 4: the step that failed, with what to do.
    readonly property string clash: page.answered && typeof page.st.clash === "string" ? page.st.clash : ""
    readonly property string failed: page.clash !== "" ? "A VPN or your home router uses the same range (" + page.clash + "), so Hearth left it alone. Turn that one off, then select Try again"
        : page.error !== "" ? page.error
        : !page.answered ? ""
        : page.st.setup === "needed" ? "The network isn't set up on this " + page.pc + " yet. Turn the switch off and on again: it asks for your admin password once"
        : page.st.setup === "old" ? "Its part on this " + page.pc + " is from another version. Turn the switch off and on again to set it up again (your admin password once)"
        : page.st.device !== true ? "Its network device isn't there yet. Select Try again; if another network (a VPN, your home router) already uses 10.77, turn that one off first"
        : "Select Try again. If it stays like this, Send logs says why"

    Text {
        visible: !page.asked
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "Asking Hearth Link…"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
    }

    // Hearth Link itself couldn't be asked
    SetBanner {
        visible: page.asked && !page.answered
        kind: "warn"; icon: "warn"
        title: "Hearth Link isn't answering on this PC"
        sub: (page.error ? page.error + ". " : "") + "The network's state can't be read; everything else works as before. Select to try again."
        action: "Try again"
        onActivated: { page.error = ""; page.st = null; page.load(); }
    }

    // ---- board 2: turning it on
    SetRow {
        visible: page.answered && page.step !== 0
        icon: "globe"; boxed: true
        title: "Turning on the Hearth network"
        sub: "Three steps, about ten seconds. Nothing restarts"
    }
    Repeater {
        model: page.answered && page.step !== 0 ? [
            { n: 1, title: "Your admin password", sub: "Asked once: Hearth adds two small files to this " + page.pc + " that only an administrator can change. You won't be asked again" },
            { n: 2, title: "Adding the network to this " + page.pc, sub: "Its own address range only (10.77). Your internet, home network and DNS are left as they are" },
            { n: 3, title: "Finding your devices", sub: "Each of your PCs that has the network on answers by its .hearth name" }] : []
        delegate: SetRow {
            required property var modelData
            icon: page.step > modelData.n ? "check" : "dot"
            title: modelData.title; sub: modelData.sub
            chip: page.step > modelData.n ? "Done" : page.step === modelData.n ? "Now" : ""
            chipKind: page.step > modelData.n ? "ok" : "new"
        }
    }
    Text {
        visible: page.answered && page.step !== 0
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "Turn it on on your other PCs too: Your devices › pick a PC › Settings › Hearth network. A PC with it off simply isn't on the network."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }

    // ---- board 4: on, but it couldn't start
    SetBanner {
        visible: page.answered && page.step === 0 && page.on && !page.running
        kind: "warn"; icon: "warn"
        title: "The Hearth network couldn't start on this " + page.pc + "."
        sub: "Everything else works as before; your switch is still on and it tries again by itself."
        action: "Try again"
        onActivated: page.retry()
    }
    SetSwitch {
        visible: page.answered && page.step === 0 && page.on && !page.running
        icon: "globe"; boxed: true
        title: "Hearth network"; sub: "On, but not running right now"
        checked: true
        onToggled: page.turnOff()
    }
    SetHeader { text: "What Hearth checked"; visible: page.answered && page.step === 0 && page.on && !page.running }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && !page.running
        icon: "check"; title: "Hearth Link is running"; sub: "It carries the network between your devices"
        chip: "OK"; chipKind: "ok"
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && !page.running
        icon: "warn"; sub: page.failed
        title: page.clash !== "" ? "Another network on this " + page.pc + " already uses 10.77" : "The network on this " + page.pc
        chip: "Failed"; chipKind: "bad"
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && !page.running
        icon: "check"; title: "Your devices"
        sub: page.peers.length === 1 ? "1 of yours is paired with this " + page.pc : page.peers.length + " of yours are paired with this " + page.pc
        chip: page.peers.length > 0 ? "OK" : ""; chipKind: "ok"
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && !page.running
        icon: "share"; title: "Send logs"; sub: "Sends this PC's logs, so the reason can be found"
        chevron: true
        onActivated: { Quickshell.execDetached(["nimbus", "--send-logs", "Sent from Settings › Hearth network"]); SettingsNav.toast("Sending the logs…"); }
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && !page.running
        icon: "power"; title: "Turn the network off on this " + page.pc
        sub: "Takes its part off this " + page.pc + " again. Your other devices keep theirs"
        value: page.busy ? "Turning it off…" : "Turn it off"
        onActivated: page.remove()
    }

    // ---- board 1: off
    Text {
        visible: page.answered && page.step === 0 && !page.on
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "A private address for each of your own Hearth devices, so file shares, remote desktop and any other program work between them at home and away. It runs over Hearth Link: no Tailscale, no router settings."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 15; wrapMode: Text.WordWrap
    }
    Text {
        visible: page.answered && page.step === 0 && !(page.on && !page.running) && page.error !== ""
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: page.error; color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetSwitch {
        visible: page.answered && page.step === 0 && !page.on
        icon: "globe"; boxed: true
        title: "Hearth network"
        sub: page.answered && page.st.setup === "ready" ? "Off. This " + page.pc + " is already set up for it: turning it on asks for nothing"
             : "Off. Turning it on asks for your admin password once, to add the network to this " + page.pc
        checked: false
        onToggled: page.turnOn()
    }
    SetSwitch {
        visible: page.answered && page.step === 0 && !page.on
        icon: "power"; title: "Turn on by itself"
        sub: page.autoSub()
        checked: page.autoKnown && page.st.auto === true
        enabled: page.autoKnown
        onToggled: page.setAuto(!(page.st.auto === true))
    }
    SetHeader { text: "What turning it on does"; visible: page.answered && page.step === 0 && !page.on }
    SetRow {
        visible: page.answered && page.step === 0 && !page.on
        icon: "info"; title: "Every PC of yours gets a name and an address"
        sub: "Like " + (page.answered && page.st.host ? page.st.host : "chris-hearth.hearth") + ": the same from any of your devices, and it never changes"
    }
    SetRow {
        visible: page.answered && page.step === 0 && !page.on
        icon: "lock"; title: "Only your own devices are on it"
        sub: "Devices paired as Mine in Your devices. Family and friends are not, and nothing is passed on to anyone else"
    }
    SetRow {
        visible: page.answered && page.step === 0 && !page.on
        icon: "wifi"; title: "Your internet stays as it is"
        sub: "Only traffic between your own PCs goes through it. Websites, downloads and your home network are untouched"
    }
    SetRow {
        visible: page.answered && page.step === 0 && !page.on
        icon: "power"; title: "This " + page.pc + " never needs it to start"
        sub: "If it can't start, everything else works as before and this page says why"
    }

    // ---- board 3: on
    SetSwitch {
        visible: page.answered && page.step === 0 && page.on && page.running
        icon: "globe"; boxed: true
        title: "Hearth network"
        sub: page.answered ? "On · this " + page.pc + " is " + (page.st.host || "") + " · " + (page.st.address || "") : ""
        checked: true
        onToggled: page.turnOff()
    }
    SetSwitch {
        visible: page.answered && page.step === 0 && page.on && page.running
        icon: "power"; title: "Turn on by itself"
        sub: page.autoSub()
        checked: page.autoKnown && page.st.auto === true
        enabled: page.autoKnown
        onToggled: page.setAuto(!(page.st.auto === true))
    }
    SetHeader { text: "Your devices on it"; visible: page.answered && page.step === 0 && page.on && page.running }
    Text {
        visible: page.answered && page.step === 0 && page.on && page.running && page.peers.length === 0
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "No other device of yours is paired with this one yet. Pair one in Your devices, as Mine."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    Repeater {
        model: page.answered && page.step === 0 && page.on && page.running ? page.peers : []
        delegate: SetRow {
            required property var modelData
            icon: "display"; title: modelData.host
            sub: modelData.address + page.offers(modelData)
            chip: page.state(modelData); chipKind: modelData.connected ? "ok" : "new"
            value: "Copy name"
            onActivated: { Quickshell.execDetached(["wl-copy", "--", modelData.host]); SettingsNav.toast("Copied " + modelData.host); }
        }
    }
    Repeater {
        model: page.answered && page.step === 0 && page.on && page.running ? page.others : []
        delegate: SetRow {
            required property var modelData
            icon: "home"; title: modelData.name
            sub: modelData.relation === "family" ? "A family member's PC: not on your network" : "A friend's device: not on your network"
            chip: "Not on it"; chipKind: "new"
        }
    }
    // ---- Send files to your devices (Hearth Link file sending, Taildrop's replacement) and waking one from away
    SetHeader { text: "Send files to your devices"; visible: page.answered && page.step === 0 && page.on && page.running }
    Text {
        visible: page.answered && page.step === 0 && page.on && page.running && page.files !== null && page.files.receive === undefined
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "Sending files between your devices needs a newer Hearth Link (Hearth Store › Updates)."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetSwitch {
        visible: page.answered && page.step === 0 && page.on && page.running && page.files !== null && page.files.receive !== undefined
        icon: "folder"; title: "Receive files from my devices"
        sub: page.files && page.files.receive === false ? "Off: your devices can't send files to this one"
             : "Files your devices send land in Downloads › Hearth Link. Only your own devices can send; a name that's taken gets a number"
        checked: !!page.files && page.files.receive !== false
        onToggled: page.setReceive(!(page.files && page.files.receive !== false))
    }
    Repeater {
        model: page.answered && page.step === 0 && page.on && page.running && page.files !== null && page.files.receive !== undefined ? page.peers : []
        delegate: SetRow {
            required property var modelData
            readonly property bool asleep: page.state(modelData) === "Asleep"
            icon: asleep ? "power" : "share"
            title: (asleep ? "Wake " : "Send a file to ") + modelData.host
            sub: asleep ? (modelData.canWake ? "From anywhere: your devices at home send the wake-up" : "This " + page.pc + " learns how to wake it the next time both are on")
                        : "Picked in Hearth Files; it lands in Downloads › Hearth Link there"
            value: asleep ? (page.waking === modelData.id ? "Waking…" : modelData.canWake ? "Wake" : "") : "Send a file…"
            enabled: !asleep || (modelData.canWake === true && page.waking === "")
            onActivated: asleep ? page.wake(modelData) : page.sendTo(modelData)
        }
    }
    Text {
        visible: page.answered && page.step === 0 && page.on && page.running && page.lately() !== ""
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: page.lately(); color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    // ---- Secure addresses (https): your own certificate authority, trusted here, and this PC's certificate
    SetHeader { text: "Secure addresses (https)"; visible: page.answered && page.step === 0 && page.on && page.running }
    Text {
        visible: page.answered && page.step === 0 && page.on && page.running && (page.certError !== "" || (page.cert !== null && !page.certAnswered))
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: page.certError !== "" ? page.certError : "Hearth Link couldn't say how your secure addresses are. Leave the page and open it again to ask again"
        color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && page.running && page.certAnswered
        icon: "lock"; title: "Trusted on this " + page.pc
        sub: !page.caKnown ? "None of your devices has a Hearth certificate authority yet. It's made the first time one of them serves https (like Vaultwarden), or now"
             : page.cert.trusted === true ? "Yes: browsers and apps here trust your Hearth certificate authority" + (page.cert.ca.holder ? " (it's kept on " + page.cert.ca.holder + ")" : "")
             : "No: https addresses of your PCs show a warning here. Making it trusted asks for your admin password once"
        chip: !page.caKnown ? "" : page.cert.trusted === true ? "Yes" : "No"
        chipKind: page.cert && page.cert.trusted === true ? "ok" : "new"
        value: page.certBusy === "trust" ? "Asking…" : page.certBusy === "make" ? "Making it…"
               : !page.caKnown ? "Make it now" : page.cert.trusted !== true ? "Make it trusted" : ""
        onActivated: {
            if (!page.caKnown) page.certDo("make", ["cert-issue", "make"]);
            else if (page.cert.trusted !== true) page.certDo("trust", ["cert-trust"], () => SettingsNav.toast("This " + page.pc + " trusts your Hearth certificate authority"));
        }
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && page.running && page.certAnswered && page.leaf !== null
        icon: "shield"; title: "This " + page.pc + "'s certificate"
        sub: !page.leaf ? "" : page.leaf.there !== true ? "None: only a PC that serves https (like Vaultwarden) needs one, and it's made then"
             : page.leaf.valid === true ? (page.leaf.names || []).concat(page.leaf.ips || []).join(" and ") + " · renews by itself, good until " + page.day(page.leaf.notAfter)
             : "It needs making again (" + page.leaf.why + "). It's tried by itself; Renew now does it at once"
        chip: page.leaf && page.leaf.there === true ? (page.leaf.valid === true ? "Good" : "Needs renewing") : ""
        chipKind: page.leaf && page.leaf.valid === true ? "ok" : "new"
        value: page.certBusy === "renew" ? "Renewing…" : page.leaf && page.leaf.there === true && page.leaf.valid !== true ? "Renew now" : ""
        onActivated: if (page.leaf && page.leaf.there === true && page.leaf.valid !== true) page.certDo("renew", ["cert-issue"], () => SettingsNav.toast("Renewed"))
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && page.running && page.caKnown
        icon: "phone"; title: "Your phone"
        sub: "Save the certificate authority to Downloads and copy it to your phone. Android: Settings › Security › Encryption & credentials › Install a certificate › CA certificate. iPhone: open it, install it, then turn it on in General › About › Certificate Trust Settings"
        value: page.certBusy === "save" ? "Saving…" : "Save it"
        onActivated: page.certDo("save", ["cert-save"], r => SettingsNav.toast("Saved to " + (r && r.file ? r.file : "Downloads")))
    }
    SetHeader { text: "Use it"; visible: page.answered && page.step === 0 && page.on && page.running }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && page.running
        icon: "folder"; title: "Open another PC's files"
        sub: "Hearth Files › Network shows each of your PCs by its .hearth name"
        value: "Open Hearth Files"
        onActivated: { Quickshell.execDetached(["hearth-files-app"]); SettingsNav.toast("Opening Hearth Files…"); }
    }
    SetRow {
        visible: page.answered && page.step === 0 && page.on && page.running
        icon: "speed"; title: "Check the network"
        sub: page.checking ? "Asking each of your devices…"
             : page.check ? page.checked.filter(c => c.answers === true).length + " of " + page.checked.length + " answered just now; each one's line above says how fast and whether it's direct or through a relay"
             : "Asks each of your devices and says which answer, how fast, and whether it's direct or through a relay"
        value: page.checking ? "Checking…" : "Check now"
        onActivated: page.checkNow()
    }
    // ---- Your home internet, anywhere (exit.rs)
    SetHeader { text: "Your home internet, anywhere"; visible: page.board3 }
    Text {
        visible: page.board3 && page.ex !== null && !page.exKnown
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "Using your home PC's internet while you're away needs a newer Hearth Link."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetRow {
        visible: page.board3 && page.ex !== null && !page.exKnown
        icon: "update"; title: "Update Hearth Link"; sub: "Hearth Store › Updates › Hearth Link"
        value: "Open the Hearth Store"
        onActivated: Quickshell.execDetached(["hearth-store-app"])
    }
    Text {
        visible: page.board3 && page.exError !== ""
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: page.exError; color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetSwitch {
        visible: page.board3 && page.exKnown
        icon: "wifi"; boxed: true
        title: "Let my devices use this " + page.pc + "'s internet"
        sub: !page.offerOn ? "Off. Your own devices away from home can send their internet through this " + page.pc + ", as if they were at home. Only yours: never family or friends"
             : page.ex.offer.running !== true ? "On, but it isn't in place right now" + (page.ex.offer.error ? ": " + page.ex.offer.error : "") + ". It tries again by itself"
             : page.ex.offer.clients && page.ex.offer.clients.length ? "On · used now by " + page.ex.offer.clients.map(c => c.host || c.name).join(", ")
             : "On · none of your devices is using it right now"
        checked: page.offerOn
        onToggled: v => page.exDo(["exit-offer", v ? "on" : "off"], v ? "Your devices can use this " + page.pc + "'s internet" : "")
    }
    SetRow {
        visible: page.board3 && page.offerOn && page.ex.offer.running !== true
        icon: "warn"; title: "Try again now"; sub: "Puts this " + page.pc + "'s part back in place"
        value: page.exBusy ? "Trying…" : "Try again"
        onActivated: page.exDo(["exit-offer", "on"], "")
    }
    // Using one of your PCs' internet: on, waiting for it, or back to normal by itself (the fail-safe), with why.
    SetRow {
        visible: page.board3 && page.usePeer !== "" && page.exUse.state === "on"
        icon: "globe"; boxed: true
        title: "Your internet goes through " + page.useName
        sub: "Everything this " + page.pc + " sends to the internet goes, encrypted, through " + page.useName
             + (page.exUse.dns === true ? ", and so do the names it looks up" : ". Names are still looked up on the network you're on")
             + ". If it stops answering, your own internet comes back by itself within " + page.exUse.failsafeSeconds + " seconds"
        chip: "On"; chipKind: "ok"
        value: page.exBusy ? "Stopping…" : "Stop"
        onActivated: page.exDo(["exit-use", "off"], "Your internet goes the normal way again")
    }
    SetRow {
        visible: page.board3 && page.usePeer !== "" && page.exUse.state === "waiting"
        icon: "globe"; boxed: true
        title: "Waiting for " + page.useName
        sub: "Your internet stays as it is until " + page.useName + " answers"
        chip: "Waiting"; chipKind: "new"
        value: "Stop"
        onActivated: page.exDo(["exit-use", "off"], "")
    }
    SetBanner {
        visible: page.board3 && page.usePeer !== "" && page.exUse.state === "fallback"
        kind: "warn"; icon: "warn"
        title: "Your internet went back to normal by itself"
        sub: (page.exUse.reason ? page.exUse.reason.charAt(0).toUpperCase() + page.exUse.reason.slice(1) + ". " : "")
             + "Hearth goes back to " + page.useName + " when it answers again." + (page.exUse.error ? " " + page.exUse.error : "")
        action: "Stop using it"
        onActivated: page.exDo(["exit-use", "off"], "Your internet goes the normal way again")
    }
    Repeater {
        model: page.board3 && page.exKnown && !page.offerOn ? page.sharing : []
        delegate: SetRow {
            required property var modelData
            icon: "display"; title: modelData.host || modelData.name
            sub: "Shares its internet with your devices"
            value: page.exBusy ? "…" : "Use its internet"
            onActivated: page.exDo(["exit-use", modelData.id], "Your internet goes through " + (modelData.host || modelData.name) + " now")
        }
    }
    SetRow {
        visible: page.board3 && page.exKnown && !page.offerOn && page.usePeer === ""
        icon: "speed"; title: page.finding ? "Looking for your PCs that share their internet…"
               : page.sharing.length ? "Your PCs that share their internet" : "None of your PCs shares its internet right now"
        sub: page.sharing.length || page.finding ? "Asks each of your devices again"
             : "On the PC at home: Settings › Hearth network › Let my devices use this PC's internet. Then select Look again"
        value: page.finding ? "Looking…" : "Look again"
        onActivated: page.find()
    }
    Text {
        visible: page.board3 && page.offerOn
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: "This " + page.pc + " shares its own internet, so it doesn't use another PC's."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
}
