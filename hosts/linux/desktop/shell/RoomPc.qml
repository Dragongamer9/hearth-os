pragma Singleton

// A room's own PC settings while you're in it (Rooms, fully customizable, board 1; activities.js PC_FIELDS; docs/ROOMS.md).
// Mantel's own (look, bar, dock, glass, sleep, night light, lock…) follow the room through Settings.applyRoom; these are
// the PC's: hearth-room-pc does keyboard layout, shortcuts, window buttons, pointer, icons, microphone, default apps and
// VPN for this session only; this file does the screen and the controller. Nothing of yours is written (red flag 9):
// walking into a room without them puts the PC's own back.
//
// The screen (red flag 2: a room must never leave a screen black): the room's resolution, refresh and scale are put on
// with hearth-screens apply (not saved), then "Keep Couch's display? Going back in 15 s" (RoomDisplayKeep.qml). Not
// kept in 15 seconds, or Go back: hearth-screens restore puts the screen's own settings back, the room isn't tried again
// this session, and the Rooms page says why with Try again. A mode the screen doesn't list is never tried.
import QtQuick
import Quickshell
import Quickshell.Io
import "activities.js" as A

Singleton {
    id: pc
    readonly property string shell: Quickshell.shellDir
    property string applied: ""          // the last payload hearth-room-pc took (nothing runs when it's the same)
    property var problems: []            // plain words: what couldn't be done in the room you're in (the Rooms page shows them)
    property string problemRoom: ""
    property var refused: ({})           // rooms whose display you went back from this session
    property string displayRoom: ""      // the room whose display is on the screen now ("" = the screen's own)
    // the Keep or go back question
    property int countdown: 0
    property string keepRoom: ""
    property string keepWords: ""

    function payload(r) {
        const p = r && r.pc ? r.pc : {};
        const o = {};
        for (const k of ["kbd", "shortcuts", "cursor", "icons", "mic", "defaults", "vpn"]) if (p[k] !== null && p[k] !== undefined) o[k] = p[k];
        if (A.groupOwn(r, "frames")) { const lk = A.lookOver(r); if (typeof lk.windowButtons === "string") o.windowButtons = lk.windowButtons; }
        if (r && r.colorOn && r.colorOn.frames && A.color(r.color)) o.frameColor = r.color;    // board 2: its colour on window frames
        return o;
    }
    function walkIn(r, fromRoom) {
        if (!r) return;
        const p = payload(r);
        const key = JSON.stringify(p);
        if (key !== applied) {
            applied = key;
            job.room = r.id;
            job.name = r.name;
            job.command = Object.keys(p).length ? ["python3", shell + "/hearth-room-pc", "apply", JSON.stringify({ room: r.id, name: r.name, pc: p })]
                                                : ["python3", shell + "/hearth-room-pc", "clear"];
            job.running = true;
        }
        controller(r);
        display(r, false);
    }
    function retry() { applied = ""; refused = {}; walkIn(Activities.cur, null); }
    Process {
        id: job
        property string room: ""
        property string name: ""
        stdout: StdioCollector {
            onStreamFinished: {
                let o = null;
                try { o = JSON.parse(text.trim().split("\n").pop()); } catch (e) { o = null; }
                pc.problemRoom = job.room;
                pc.problems = o && Array.isArray(o.problems) ? o.problems : (o ? [] : [job.name + "'s own settings couldn't be put on (hearth-room-pc didn't answer)"]);
                for (const p of pc.problems) SettingsNav.toast(job.name + ": " + p);
            }
        }
    }
    // At Mantel's start: whatever a session that ended inside a room left is taken away, then the room you're in is put on.
    Connections {
        target: Activities
        function onLoadedChanged() { if (Activities.loaded) Qt.callLater(() => { pc.applied = "start"; pc.walkIn(Activities.cur, null); }); }
    }

    // ---- the controller (hearth-pad's runtime switch; nothing saved)
    property var padBefore: null
    function controller(r) {
        const pd = SettingsNav.pad;
        if (!pd) return;
        const c = r && r.pc ? r.pc.controller : null;
        if (c) {
            if (padBefore === null) padBefore = pd.mouseOn;
            const on = c.mode === "mouse";
            if (pd.mouseOn !== on) pd.send({ cmd: "mouse", on: on });
        } else if (padBefore !== null) {
            if (pd.mouseOn !== padBefore) pd.send({ cmd: "mouse", on: padBefore });
            padBefore = null;
        }
    }

    // ---- the screen
    function screenOf(r) {
        if (r && r.screen && Quickshell.screens.some(s => s.name === r.screen)) return r.screen;
        return MainScreen.screen ? MainScreen.screen.name : "";
    }
    function display(r, again) {
        const d = r && r.pc ? r.pc.display : null, sc = r && r.pc ? r.pc.scale : null;
        if (!d && !sc) {
            if (displayRoom) { displayRoom = ""; countdown = 0; screens.run(["restore"], null); }
            return;
        }
        if (refused[r.id] && !again) return;
        const name = screenOf(r);
        if (!name) return;
        probe.want = { room: r.id, roomName: r.name, screen: name, d: d, scale: sc };
        probe.running = true;
    }
    Process {
        id: probe
        property var want: null
        command: ["python3", pc.shell + "/hearth-screens", "get"]
        stdout: StdioCollector {
            onStreamFinished: {
                const w = probe.want;
                if (!w || w.room !== Activities.current) return;
                let outs = [];
                try { outs = JSON.parse(text); } catch (e) { outs = []; }
                const o = (Array.isArray(outs) ? outs : []).find(x => x.name === w.screen);
                if (!o) { pc.problems = pc.problems.concat([w.screen + " isn't connected, so " + w.roomName + "'s display waits"]); return; }
                const ch = {};
                if (w.d) {
                    const m = (o.modes || []).find(x => x.width === w.d.w && x.height === w.d.h && Math.abs(x.refresh - w.d.r) < 1.5);
                    if (!m) { pc.problemRoom = w.room; pc.problems = pc.problems.concat([w.d.w + " × " + w.d.h + " at " + Math.round(w.d.r) + " Hz isn't one " + w.screen + " can show; it stays as it is"]); }
                    else ch.mode = { w: m.width, h: m.height, r: m.refresh };
                }
                if (w.scale) ch.scale = w.scale / 100;
                if (!Object.keys(ch).length) return;
                const same = (!ch.mode || (o.modes || []).some(x => x.current && x.width === ch.mode.w && x.height === ch.mode.h && Math.abs(x.refresh - ch.mode.r) < 0.5))
                             && (!ch.scale || Math.abs((o.scale || 1) - ch.scale) < 0.01);
                if (same) { pc.displayRoom = w.room; return; }
                const outsCh = {}; outsCh[w.screen] = ch;
                pc.displayRoom = w.room;
                pc.keepRoom = w.room;
                pc.keepWords = w.roomName;
                screens.run(["apply", JSON.stringify({ outputs: outsCh })], res => {
                    if (res && res.problem) { pc.goBack(true, res.problem); return; }
                    pc.countdown = 15;
                });
            }
        }
    }
    // Keep (the question's button): the room's display stays while you're in it (nothing saved: it's the room's)
    function keep() { countdown = 0; }
    // Go back (the button, or by itself after 15 s): the screen's own settings, and the room's display isn't tried again
    function goBack(byItself, why) {
        countdown = 0;
        const r = Object.assign({}, refused); r[keepRoom] = true; refused = r;
        displayRoom = "";
        screens.run(["restore"], null);
        problemRoom = keepRoom;
        problems = problems.concat([why ? "the screen didn't take " + keepWords + "'s display (" + why + "); it went back"
                                        : byItself ? keepWords + "'s display wasn't kept within 15 seconds, so the screen went back"
                                                   : "you went back from " + keepWords + "'s display"]);
        SettingsNav.toast("Went back to the display settings you had");
    }
    Timer { interval: 1000; repeat: true; running: pc.countdown > 0; onTriggered: { pc.countdown--; if (pc.countdown === 0) pc.goBack(true, ""); } }
    // hearth-screens, one job at a time
    Process {
        id: screensProc
        property var done: null
        stdout: StdioCollector { onStreamFinished: { let o = null; try { o = JSON.parse(text); } catch (e) {} const f = screensProc.done; screensProc.done = null; if (f) f(o); } }
    }
    QtObject {
        id: screens
        function run(args, done) {
            screensProc.done = done;
            screensProc.command = ["python3", pc.shell + "/hearth-screens"].concat(args);
            screensProc.running = true;
        }
    }
}
