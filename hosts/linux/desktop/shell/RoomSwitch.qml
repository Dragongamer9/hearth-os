pragma Singleton

// Switching rooms by itself (Rooms, fully customizable, board 3: docs/mockups/rooms-fully-custom/desk-3-rules.png;
// activities.js decide / gRule; checklist docs/mockups/checklists/rooms-fully-custom.md). One ordered list of rules for
// every room (Activities.rules, activities.json "rules"; the higher one wins). Each is off until you turn it on (red
// flag 9: only rules you made move you), and every switch is shown with Undo (Activities.walkInByRule).
//
// Light (red flag 19): nothing here polls. Each kind of When is watched only while an ON rule uses it, through events:
// screens coming and going (Quickshell), power (UPower), the Wi-Fi (nmcli monitor), Bluetooth and USB devices (udevadm
// monitor), apps opening (the window list), a controller waking (Pad.qml), the time (one check a minute while a time rule
// is on). It never switches while a game is running, you're in a call or sharing the screen, or typing (any key or
// pointer in the last 3 seconds), and, if you tick it, while a video is full screen: a rule that matches then waits, and
// is looked at again the moment that's over.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "activities.js" as A

Singleton {
    id: rs
    readonly property var rules: Activities.rules
    readonly property var sw: Activities.switching
    readonly property bool live: Activities.loaded && !Settings.roomsOff && sw.on && rules.some(r => r.on)
    function uses(kind) { return live && rules.some(r => r.on && (r.when === kind || r.also.some(c => c.when === kind))); }
    readonly property bool wantsWifi: uses("wifi") || uses("place")
    readonly property bool wantsDevice: uses("device")
    readonly property bool wantsTime: uses("time")
    readonly property bool wantsDock: uses("dock")

    // ---- what's true now
    property string ssid: ""
    property var devices: []          // Bluetooth devices connected and USB/input devices plugged in, by name
    property bool lid: false
    property double controllerAt: 0
    property bool paused: sw.pausedUntil > Date.now()
    readonly property bool game: DeskState.gameFront || Activities.gameNow
    readonly property bool call: { const n = Pipewire.nodes ? Pipewire.nodes.values : []; return n.some(x => x.isStream && x.audio && x.isSink); }   // something records from a microphone
    readonly property bool sharing: NotifyHub.sharing
    readonly property bool fullscreenVideo: NotifyHub.fullscreenFront && !game
    readonly property bool typing: !typingIdle.isIdle
    IdleMonitor { id: typingIdle; enabled: rs.live; timeout: 3; respectInhibitors: false }
    PwObjectTracker { objects: Pipewire.nodes ? Pipewire.nodes.values.filter(x => x.isStream) : [] }

    function place() {
        const pl = sw.places || {};
        for (const k in pl) if ((pl[k] || []).indexOf(ssid) >= 0) return k;
        return "";
    }
    function state(ev) {
        const d = new Date();
        const e = ev || {};
        const scr = Quickshell.screens.map(s => s.name);
        return {
            day: e.day !== undefined ? e.day : d.getDay(),
            now: e.now || (("0" + d.getHours()).slice(-2) + ":" + ("0" + d.getMinutes()).slice(-2)),
            ssid: e.ssid !== undefined ? e.ssid : ssid, place: place(), screens: scr, plugged: scr, baseScreens: 1,
            controllers: e.kind === "controller" || Date.now() - controllerAt < 10 * 60000 ? [e.detail || "controller"] : [],
            devices: devices, apps: Activities.wins().map(t => t ? (AppIcons.entryFor(t.appId) ? AppIcons.entryFor(t.appId).id : (t.appId || "")) : ""),
            game: game, battery: UPower.onBattery, docked: !UPower.onBattery && scr.length > 1, lid: lid,
            call: call, sharing: sharing, typing: typing, fullscreenVideo: fullscreenVideo
        };
    }
    // rules that already walked you (or asked) while they stayed true: asked once, not again until they stop
    property var fired: ({})
    property var held: null              // a match waiting for a game, a call, typing… to end ({ rule, room, then, hold })
    property string lastWhy: ""
    function event(ev) {
        if (!live && !Activities.walked) return;
        if (ev && ev.kind === "controller") controllerAt = Date.now();
        evaluate(ev || {});
    }
    function evaluate(ev) {
        const s = state(ev);
        // walking back out when the rule that walked you in stops (its "When it stops: Walk back to where I was")
        if (A.gStopped(Activities.walked, Activities.current, s)) {
            const hold = A.holdReason(sw, s);
            if (hold) { held = { back: true, hold: hold }; return; }
            Activities.walkBack();
            return;
        }
        const f = {};
        for (const r of rules) if (r.on && fired[r.id] && A.ruleTrue(r, s)) f[r.id] = true;
        fired = f;
        if (!live || paused) return;
        const d = A.decide(rules, sw, s, Date.now());
        if (!d || d.room === Activities.current || fired[d.rule.id]) { held = null; return; }
        if (d.hold) { held = d; lastWhy = d.hold; return; }
        held = null;
        const f2 = Object.assign({}, fired); f2[d.rule.id] = true; fired = f2;
        Activities.ruleMatched(d, ev && ev.kind ? ev.kind : d.rule.when);
    }
    // a match that waited: looked at again the moment the game, call, sharing or typing is over
    onGameChanged: if (held) evaluate({})
    onCallChanged: if (held) evaluate({})
    onSharingChanged: if (held) evaluate({})
    onTypingChanged: if (held && !typing) evaluate({})
    onFullscreenVideoChanged: if (held) evaluate({})

    // ---- Pause for 1 hour (board 3): written into the file (you pressed it), and looked at again when it ends
    Timer { interval: Math.max(1000, rs.sw.pausedUntil - Date.now()); running: rs.sw.pausedUntil > Date.now(); onTriggered: { rs.paused = false; rs.evaluate({}); } }
    onSwChanged: paused = sw.pausedUntil > Date.now()

    // ---- the events
    Connections { target: UPower; function onOnBatteryChanged() { rs.event({ kind: "power" }); } }
    Connections {
        target: Quickshell
        function onScreensChanged() { if (rs.wantsDock) lidRead.running = true; rs.event({ kind: "screen" }); }
    }
    Connections { target: Activities; function onSwitched() { rs.held = null; } }
    // the Wi-Fi: read once, then again whenever NetworkManager says something changed
    Process {
        id: wifiRead
        command: ["sh", "-c", "nmcli -t -f ACTIVE,SSID dev wifi 2>/dev/null | grep -m1 '^yes:' | cut -d: -f2-"]
        stdout: StdioCollector { onStreamFinished: { const n = text.trim(); if (n !== rs.ssid) { rs.ssid = n; rs.event({ kind: "wifi", ssid: n }); } } }
    }
    Process {
        running: rs.wantsWifi
        command: ["nmcli", "monitor"]
        onRunningChanged: if (running) wifiRead.running = true
        stdout: SplitParser { onRead: line => { if (/connected|disconnected|using connection/i.test(line) && !wifiRead.running) wifiLater.restart(); } }
    }
    Timer { id: wifiLater; interval: 1500; onTriggered: wifiRead.running = true }
    // Bluetooth and USB devices: read once, then again whenever udev says one came or went
    Process {
        id: devRead
        command: ["sh", "-c", "{ bluetoothctl devices Connected 2>/dev/null | cut -d' ' -f3-; grep -h '^N: Name=' /proc/bus/input/devices 2>/dev/null | sed 's/^N: Name=\"//; s/\"$//'; } | sort -u"]
        stdout: StdioCollector { onStreamFinished: { const l = text.split("\n").map(x => x.trim()).filter(x => x); if (JSON.stringify(l) !== JSON.stringify(rs.devices)) { rs.devices = l; rs.event({ kind: "device" }); } } }
    }
    Process {
        running: rs.wantsDevice
        command: ["udevadm", "monitor", "--udev", "--subsystem-match=input", "--subsystem-match=bluetooth", "--subsystem-match=usb"]
        onRunningChanged: if (running) devRead.running = true
        stdout: SplitParser { onRead: line => { if (/^UDEV/.test(line)) devLater.restart(); } }
    }
    Timer { id: devLater; interval: 1200; onTriggered: devRead.running = true }
    // the lid (logind): read when the screens change (closing the lid turns the built-in screen off)
    Process {
        id: lidRead
        command: ["busctl", "get-property", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "LidClosed"]
        stdout: StdioCollector { onStreamFinished: { const c = /true/.test(text); if (c !== rs.lid) { rs.lid = c; rs.event({ kind: "dock" }); } } }
    }
    // the time: once a minute while a time rule is on
    Timer {
        interval: 20000; repeat: true; running: rs.wantsTime
        property string last: ""
        onTriggered: { const d = new Date(), hm = ("0" + d.getHours()).slice(-2) + ":" + ("0" + d.getMinutes()).slice(-2); if (hm === last) return; last = hm; rs.event({ kind: "time" }); }
    }
    Component.onCompleted: { if (wantsDock) lidRead.running = true; }
}
