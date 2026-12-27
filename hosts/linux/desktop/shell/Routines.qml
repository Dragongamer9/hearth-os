// Routines (board 5 of docs/mockups/mantel-rise and android-style; the rules: rise-routines.js; the window:
// RoutinesWindow.qml): when something happens, your PC does the steps you picked, and puts back what it changed when it ends.
// They run in every theme. Only what a routine that's on needs is looked at (red flag 19): with none on, nothing here runs.
//   ~/.local/share/nimbus/routines.json    yours: { list: [...] } (merged, never written over when it can't be read)
//   ~/.local/state/nimbus/routines.json    what happened, and what still has to be put back (so a restart of Mantel in the
//                                          middle of one never leaves your screen dim or Do Not Disturb on)
//   quickshell ipc -p <shell folder> call routines open | close | state | say <a sentence>   (the checks: make <json> | wipe)
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "rise-routines.js" as RT

Scope {
    id: ro
    readonly property string home: Quickshell.env("HOME")
    readonly property string file: home + "/.local/share/nimbus/routines.json"
    readonly property string stateFile: home + "/.local/state/nimbus/routines.json"
    property var list: []
    property bool ready: false           // both files have been looked at
    property bool broken: false          // yours couldn't be read: nothing runs and nothing is saved until it's put right
    property var last: ({})              // id: when it last ran (ms)
    property var log: []                 // newest first: { at, id, name, what, ok }
    property var runs: ({})              // id: { prev: [{ k, was, put }], step } while one is going on
    property bool shown: false
    signal said(string text)             // the window shows it (a sentence that didn't work…)

    function helper(n) { return Quickshell.shellDir + "/" + n; }
    readonly property var names: ({ h24: Settings.clock24, app: id => { const e = AppEntries.byId(id) || AppEntries.byId(id + ".desktop"); return e ? String(e.name).replace(/^Hearth /, "") : id; }, room: id => { const r = Activities.list.find(x => x.id === id); return r ? r.name : id; } })
    function nameOf(r) { return r.name || RT.whenText(r.when, names); }

    // ---------------------------------------------------------------- the files
    SettingsWriter { id: writer; path: ro.file; history: true }
    SettingsWriter { id: stateWriter; path: ro.stateFile }
    property bool gotList: false
    property bool gotState: false
    function read(t) { const o = JSON.parse(t); if (!o || typeof o !== "object") throw new Error("not a list"); return o; }
    FileView {
        id: mine
        path: ro.file; watchChanges: true; onFileChanged: reload()
        onLoaded: {
            try { const o = ro.read(text()); ro.broken = false; if (!writer.owns("list")) ro.list = RT.clean(o.list); }
            catch (e) { ro.broken = true; writer.repair(); }      // (put back from its .bak; the change is read again)
            ro.gotList = true; ro.begin();
            // changed in the Settings app: one turned off ends now (what it changed goes back), one turned on is watched from now
            if (ro.ready && !ro.broken) { for (const id in ro.runs) { const r = ro.list.find(x => x.id === id); if (r && !r.on && !ro.runs[id].trying) ro.end(r); } Qt.callLater(ro.look); }
        }
        onLoadFailed: { ro.gotList = true; ro.begin(); }          // none made yet
    }
    FileView {
        path: ro.stateFile
        onLoaded: { try { const o = ro.read(text()); ro.last = o.last || {}; ro.log = Array.isArray(o.log) ? o.log : []; ro.runs = o.runs || {}; } catch (e) {} ro.gotState = true; ro.begin(); }
        onLoadFailed: { ro.gotState = true; ro.begin(); }
    }
    function begin() {
        if (!gotList || !gotState || ready) return;
        ready = true;
        // tried, or of a kind that has no end, when Mantel stopped: put back now
        for (const id in runs) { const r = list.find(x => x.id === id), w = r ? RT.when(r.when.k) : null; if (runs[id].trying || !w || !w.lasts || !r.on) end(r || ghost(id)); }
        look();
        for (const r of list) if (r.on && r.when.k === "signin" && signedInNow()) start(r, false);
    }
    // Signing in, not Mantel starting again: once for each sign-in
    readonly property string session: Quickshell.env("XDG_SESSION_ID") || Quickshell.env("LABWC_PID") || ""
    function signedInNow() { const key = "s" + session + "/" + boot; if (last.session === key) return false; last = Object.assign({}, last, { session: key }); stateWriter.merge({ last: last }); return true; }
    property string boot: ""
    FileView { path: "/proc/sys/kernel/random/boot_id"; blockLoading: true; Component.onCompleted: ro.boot = text().trim() }

    function keep(l) { if (broken) { said("Your routines can't be read right now, so nothing was changed"); return false; } list = l; writer.merge({ list: l }); Qt.callLater(look); return true; }
    function set(r) {
        const i = list.findIndex(x => x.id === r.id), l = list.slice(), n = Object.assign({}, r);
        if (i >= 0) { if (runs[r.id]) end(l[i]); l[i] = n; } else { n.id = RT.fresh(l); l.push(n); }
        delete was[n.id];
        return keep(l) ? n.id : "";
    }
    function turn(r, on) { if (!on && runs[r.id]) end(r); set(Object.assign({}, r, { on: on })); }
    function remove(r) { if (runs[r.id]) end(r); keep(list.filter(x => x.id !== r.id)); }
    function ghost(id) { return { id: id, name: "A routine", when: { k: "" }, then: [] }; }
    function note(r, what, ok) {
        log = [{ at: Date.now(), id: r.id, name: nameOf(r), what: what, ok: ok }].concat(log).slice(0, 60);
        stateWriter.merge({ log: log });
    }

    // ---------------------------------------------------------------- what's going on now, and only what's asked for
    function uses(k) { return ready && list.some(r => r.on && r.when.k === k); }
    readonly property var kinds: { const o = {}; if (ready) for (const r of list) if (r.on) o[r.when.k] = true; return o; }
    readonly property var batt: UPower.displayDevice
    readonly property var devs: UPower.devices ? UPower.devices.values : []
    property bool headset: false
    property bool pads: false
    property var wifi: null              // the network's name, "" when not on one, null not known
    property var phone: null
    property bool printing: false
    readonly property var apps: { if (!kinds.app) return null; const o = []; const l = WinList.toplevels ? WinList.toplevels.values : []; for (const t of l) { const e = AppIcons.entryFor(t.appId || ""); o.push(String(t.appId || "").toLowerCase()); if (e) o.push(String(e.id).toLowerCase().replace(/\.desktop$/, "")); } return o; }
    function now() {
        const has = !!batt && batt.isLaptopBattery;
        return { battery: has ? Math.round(batt.percentage * 100) : -1, plugged: !UPower.onBattery, headphones: headset || devs.some(d => d && (d.type === UPowerDeviceType.Headphones || d.type === UPowerDeviceType.Headset)),
            controller: pads, game: DeskState.gameFront, apps: apps, wifi: wifi, phone: phone };
    }
    // A moment after something changed, so a cable that's wiggled or a Bluetooth hiccup isn't two starts
    Timer { id: soon; interval: 1600; onTriggered: ro.look() }
    function changed() { if (ready && Object.keys(kinds).length) soon.restart(); }
    readonly property string mark: [batt ? Math.round(batt.percentage * 100) : "", UPower.onBattery, devs.length, headset, pads, DeskState.gameFront, wifi, phone, (apps || []).join()].join("|")
    onMarkChanged: changed()
    onKindsChanged: changed()
    property var was: ({})               // id: whether it was so when last looked
    function look() {
        if (!ready || broken) return;
        const n = now();
        for (const r of list) {
            if (!r.on || RT.lacks(r)) continue;
            const a = RT.active(r.when, n), before = was[r.id];
            if (a === null) continue;
            was[r.id] = a;
            if (runs[r.id]) { if (!a) end(r); }                     // (also one that was left going when Mantel stopped)
            else if (a && before === false) start(r, false);        // it became so; what's already so when you sign in doesn't start it
        }
        for (const id in runs) if (!runs[id].trying && !list.some(r => r.id === id)) end(ghost(id));
    }

    // headphones by cable or Bluetooth: the sound system's own word for what's plugged in
    PwObjectTracker { objects: ro.kinds.headphones && Pipewire.defaultAudioSink ? [Pipewire.defaultAudioSink] : [] }
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property string form: ro.kinds.headphones && sink && sink.properties ? [sink.properties["device.form_factor"], sink.properties["device.form-factor"], sink.properties["node.name"], sink.description].join(" ") : ""
    onFormChanged: headset = /head(phone|set)|earbud|airpod|hands-?free/i.test(form)

    // controllers: the kernel says when something is plugged in or let go
    Process { running: !!ro.kinds.controller; command: ["udevadm", "monitor", "--udev", "--subsystem-match=input"]; stdout: SplitParser { onRead: l => { if (/(add|remove)/.test(l)) padSoon.restart(); } } }
    Timer { id: padSoon; interval: 700; onTriggered: padLook.running = true }
    Process { id: padLook; command: ["sh", "-c", "ls /dev/input/js* 2>/dev/null | wc -l"]; stdout: StdioCollector { onStreamFinished: ro.pads = parseInt(text.trim()) > 0 } }
    // Wi-Fi: NetworkManager says when it changes
    Process { running: !!ro.kinds.wifi; command: ["nmcli", "monitor"]; stdout: SplitParser { onRead: l => wifiSoon.restart() } }
    Timer { id: wifiSoon; interval: 1500; onTriggered: wifiLook.running = true }
    Process { id: wifiLook; command: ["nmcli", "-t", "-f", "TYPE,NAME", "connection", "show", "--active"]
        stdout: StdioCollector { id: wifiOut }
        onExited: code => { if (code !== 0) { ro.wifi = null; return; } const l = wifiOut.text.split("\n").find(x => /^802-11-wireless:/.test(x)); ro.wifi = l ? l.replace(/^802-11-wireless:/, "").replace(/\\:/g, ":") : ""; } }
    // the phone and the printer have to be asked
    property int away: 0
    Timer { interval: 60000; repeat: true; triggeredOnStart: true; running: !!ro.kinds.phone; onTriggered: if (!phoneLook.running) phoneLook.running = true }
    Process { id: phoneLook; command: ["python3", ro.helper("hearth-phone"), "tile"]; stdout: StdioCollector { onStreamFinished: {
        let r = null; try { r = JSON.parse(text.trim().split("\n").pop()); } catch (e) {}
        if (!r || !r.running || !(r.phones || []).length) { ro.phone = null; return; }
        if (r.phones.some(p => p.reachable)) { ro.away = 0; ro.phone = true; } else if (++ro.away >= 2 && ro.phone !== null) ro.phone = false;      // twice in a row: a phone naps
    } } }
    Timer { interval: ro.printing ? 30000 : 180000; repeat: true; triggeredOnStart: true; running: !!ro.kinds.print; onTriggered: if (!prl.running) prl.running = true }
    Process { id: prl; command: ["sh", "-c", "id=$(python3 \"$0\" list | python3 -c 'import json,sys; d=json.load(sys.stdin); l=[p for p in d.get(\"printers\",[]) if p.get(\"kind\")==\"flashforge-5m\"]; print(d.get(\"default\") if any(p[\"id\"]==d.get(\"default\") for p in l) else (l[0][\"id\"] if l else \"\"))'); [ -n \"$id\" ] && exec python3 \"$0\" state \"$id\"", ro.helper("hearth_printers.py")]
        stdout: StdioCollector { onStreamFinished: {
            let s = null; try { s = JSON.parse(text.trim().split("\n").pop()); } catch (e) { return; }
            const busy = ["printing", "paused", "heating"].indexOf(s.state) >= 0;
            if (ro.printing && !busy && ro.printPct >= 95 && s.state && s.state !== "error" && s.state !== "offline") for (const r of ro.list) if (r.on && r.when.k === "print") ro.start(r, false);
            if (s.state && s.state !== "offline") { ro.printing = busy; if (busy) ro.printPct = s.progress || 0; }
        } } }
    property real printPct: 0
    // times: one alarm for the next one, set again at least every hour (the clock can be changed, the PC can sleep)
    property var due: null               // { at, ids }
    readonly property bool timed: !!kinds.time
    onTimedChanged: plan()
    onListChanged: plan()
    function plan() {
        due = null; alarm.stop();
        if (!ready) { return; }
        const from = new Date();
        for (const r of list) {
            if (!r.on || r.when.k !== "time" || RT.lacks(r)) continue;
            const d = RT.next(r.when, from); if (!d) continue;
            if (!due || d.getTime() < due.at) due = { at: d.getTime(), ids: [r.id] }; else if (d.getTime() === due.at) due.ids.push(r.id);
        }
        if (due) { alarm.interval = Math.max(200, Math.min(3600000, due.at - Date.now())); alarm.start(); }
    }
    onReadyChanged: plan()
    Timer { id: alarm; onTriggered: {
        const d = ro.due, late = d ? Date.now() - d.at : -1;
        // up to ten minutes late counts (it was busy, or just woke); a time slept through is let go
        if (d && late >= 0 && late < 600000) for (const id of d.ids) { const r = ro.list.find(x => x.id === id); if (r && r.on) ro.start(r, false); }
        ro.plan();
    } }

    // ---------------------------------------------------------------- doing the steps
    Component {
        id: job
        Process {
            id: jp
            property var cb: null
            property string out: ""
            stdout: StdioCollector { onStreamFinished: jp.out = text }
            stderr: StdioCollector { id: errs }
            onExited: code => { const c = jp.cb, o = jp.out, e = errs.text; try { if (c) c(code, o, e); } finally { jp.destroy(); } }
        }
    }
    function exec(cmd, cb, env) { const p = job.createObject(ro, Object.assign({ command: cmd, cb: cb || null }, env ? { environment: env } : {})); p.running = true; }
    PwObjectTracker { objects: Object.keys(ro.runs).length || ro.shown ? [Pipewire.defaultAudioSink] : [] }
    // Each: get(cb) what it is now (undefined: can't here), put(v, cb(problem))
    readonly property var parts: ({
        bright: { get: cb => ro.exec(["brightnessctl", "-m", "-c", "backlight"], (c, o) => { const f = o.trim().split("\n")[0].split(","); cb(c === 0 && f.length >= 4 ? parseInt(f[3]) : undefined); }), no: "this screen's brightness is set on the screen itself",
            put: (v, cb) => ro.exec(["brightnessctl", "-q", "-c", "backlight", "set", Math.max(1, v) + "%"], c => cb(c ? "the brightness couldn't be set" : "")) },
        volume: { get: cb => { const a = ro.sink ? ro.sink.audio : null; cb(a ? { v: Math.round(a.volume * 100), m: a.muted } : undefined); }, no: "no speakers were found",
            put: (v, cb) => { const a = ro.sink ? ro.sink.audio : null; if (!a) return cb("no speakers were found"); const o = typeof v === "object" ? v : { v: v, m: v === 0 }; a.volume = Math.min(Buttons.maxVolume, o.v / 100); a.muted = o.m; cb(""); } },
        power: { get: cb => ro.exec(["powerprofilesctl", "get"], (c, o) => cb(c === 0 && o.trim() ? o.trim() : undefined)), no: "this PC has no power modes",
            put: (v, cb) => ro.exec(["python3", ro.helper("hearth-power"), "mode", v], c => cb(c ? "the power mode couldn't be changed" : "")) },
        quiet: { get: cb => cb(DeskState.dnd), put: (v, cb) => { if (DeskState.dnd !== v) DeskState.setDnd(v); cb(""); } },
        night: { get: cb => cb({ on: Settings.nightLight, mode: Settings.nightMode }), put: (v, cb) => { if (typeof v === "object") { Settings.nightMode = v.mode; Settings.nightLight = v.on; } else { if (v) Settings.nightMode = "always"; Settings.nightLight = v; } cb(""); } },
        dark: { get: cb => cb({ mode: Settings.mode, sunset: Settings.sunset }), put: (v, cb) => { if (typeof v === "object") { Settings.mode = v.mode; Settings.sunset = v.sunset; } else { Settings.sunset = false; Settings.mode = v ? "dark" : "light"; } cb(""); } },
        lights: { get: cb => cb(Settings.kbdLights ? "accent" : undefined), no: "turn on “Keyboard lights follow the accent” in Settings › Appearance first, so Hearth may color them",
            put: (v, cb) => ro.exec(["python3", ro.helper("hearth-kbd-lights"), "apply", v === "accent" ? ro.hex(Theme.accent) : v], (c, o, e) => cb(c ? "the keyboard's lights didn't answer" : "")) },
        room: { get: cb => cb(Activities.current), put: (v, cb) => { if (!Activities.list.some(r => r.id === v)) return cb("that room isn't here any more"); Activities.switchTo(v); cb(""); } }
    })
    function hex(c) { return "#" + [c.r, c.g, c.b].map(v => ("0" + Math.round(v * 255).toString(16)).slice(-2)).join(""); }
    function act(r, s, run, cb) {        // the steps that only do something
        switch (s.k) {
        case "open": { const e = AppEntries.byId(s.v) || AppEntries.byId(s.v + ".desktop"); if (!e) return cb("that app isn't on this PC any more"); e.execute(); return cb(""); }
        case "music": { const l = Mpris.players.values, p = s.v === "pause" ? l.find(x => x.isPlaying) : l.find(x => x.isPlaying) || l.find(x => x.canPlay); if (s.v === "pause") { if (p && p.canPause) p.pause(); return cb(""); } if (!p) return cb("nothing that plays music is open"); if (!p.isPlaying) p.play(); return cb(""); }
        case "game": if (Settings.gameModeOff) return cb("Game Mode is off on this PC (Settings › Gaming)"); exec(["nimbus-mode", "game"], c => cb(c ? "Game Mode didn't start" : "")); return;
        case "say": exec(["notify-send", "-a", "Routines", nameOf(r), s.v], c => cb(c ? "the message couldn't be shown" : "")); return;
        case "phone": exec(["python3", helper("hearth-phone"), "tile"], (c, o) => {
            let p = null; try { p = (JSON.parse(o.trim().split("\n").pop()).phones || []).find(x => x.reachable); } catch (e) {}
            if (!p) return cb("your phone can't be reached");
            exec(["python3", helper("hearth-phone"), "call", "ping"], c2 => cb(c2 ? "your phone didn't get it" : ""), { HEARTH_INPUT: JSON.stringify({ id: p.id, message: s.v }) });
        }); return;
        case "saves": exec(["python3", helper("hearth-saves"), "backup"], (c, o, e) => cb(c ? /Ludusavi isn/.test(o + e) ? "Saved Games isn't on this PC: get it in the Hearth Store" : "the saves couldn't be backed up" : "")); return;
        case "lock": exec(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "lock", "lock"], c => cb(c ? "it couldn't lock" : "")); return;
        case "wait": later.createObject(ro, { interval: Math.max(1, s.v) * 60000, cb: () => cb("") }); return;
        case "waitwifi": { let left = 120; const t = () => exec(["nmcli", "-t", "-f", "STATE", "general"], (c, o) => { if (/^connected/.test(o)) cb(""); else if (c !== 0 || --left <= 0) cb("there was no Wi-Fi for half an hour"); else later.createObject(ro, { interval: 15000, cb: t }); }); t(); return; }
        }
        cb("this version doesn't know that step");
    }
    Component { id: later; Timer { property var cb: null; running: true; onTriggered: { const c = cb; destroy(); if (c) c(); } } }

    property int turnNo: 0
    property var live: ({})              // id: the number of the run that's still taking steps (ended ones stop there)
    function start(r, trying) {
        if (live[r.id] || (runs[r.id] && !trying)) return;
        const w = RT.when(r.when.k), no = ++turnNo, keepBack = r.back === true && (trying || RT.canBack(r)), prev = [], bad = [];
        live[r.id] = no;
        if (!trying) { last = Object.assign({}, last, { [r.id]: Date.now() }); stateWriter.merge({ last: last }); }
        const hold = () => { if (trying ? keepBack : w && w.lasts) { runs = Object.assign({}, runs, { [r.id]: { prev: prev.slice(), trying: !!trying } }); stateWriter.merge({ runs: runs }); } };
        hold();
        let i = -1;
        const next = why => {
            if (why) bad.push(why);
            if (live[r.id] !== no) return;                         // it ended while this step was being done
            if (++i >= r.then.length) {
                const l = Object.assign({}, live); delete l[r.id]; live = l;
                note(r, bad.length ? RT.cap(bad[0]) : RT.thenText(r, names), !bad.length);
                if (bad.length && (trying || r.when.k !== "signin")) said(RT.cap(bad[0]));
                return;
            }
            const s = r.then[i], p = parts[s.k];
            if (!p) return act(r, s, no, next);
            p.get(was => {
                if (was === undefined) return next(p.no);
                if (live[r.id] !== no) return;
                p.put(s.v, why2 => { if (!why2 && keepBack && !prev.some(x => x.k === s.k)) { prev.push({ k: s.k, was: was, put: s.v }); hold(); } next(why2); });
            });
        };
        next("");
    }
    // It ended: put back what it changed, newest first, but only what's still as the routine left it (you turned the sound up
    // yourself meanwhile: yours stays)
    function same(k, now, put) {
        if (now === undefined) return false;
        if (k === "volume") return Math.abs(now.v - put) <= 1 || (put === 0 && now.m);
        if (k === "bright") return Math.abs(now - put) <= 2;
        if (k === "night") return now.on === put;
        if (k === "dark") return now.mode === (put ? "dark" : "light") && !now.sunset;
        if (k === "lights") return true;
        return now === put;
    }
    function forget(id) { const l = Object.assign({}, live); delete l[id]; live = l; const o = Object.assign({}, runs); delete o[id]; runs = o; stateWriter.merge({ runs: o }); }
    function end(r) {
        const run = runs[r.id]; if (!run) return;
        const todo = (run.prev || []).slice().reverse(); let n = 0;
        forget(r.id);
        const next = () => {
            const x = todo.shift();
            if (!x) { if (n) note(r, "Put back how it was", true); return; }
            const p = parts[x.k]; if (!p) return next();
            p.get(v => { if (!same(x.k, v, x.put)) return next(); p.put(x.was, () => { n++; next(); }); });
        };
        next();
    }

    // ---------------------------------------------------------------- the window
    readonly property var env: ({ apps: AppEntries.values ? AppEntries.values.filter(e => !e.noDisplay).map(e => ({ id: String(e.id).replace(/\.desktop$/, ""), name: e.name })) : [], rooms: Settings.roomsOff ? [] : Activities.list.map(r => ({ id: r.id, name: r.name })), wifi: wifi || "", names: names })
    readonly property var win: winLoad.item
    function open() { shown = true; }
    LazyLoader { id: winLoad; active: ro.shown; source: "RoutinesWindow.qml" }
    Connections { target: winLoad; function onItemChanged() { if (winLoad.item) winLoad.item.ro = ro; } }
    IpcHandler {
        target: "routines"
        function open(): void { ro.open(); }
        function close(): void { ro.shown = false; }
        function say(text: string): void { ro.open(); if (ro.win) ro.win.say(text); }
        function make(json: string): void { try { ro.set(JSON.parse(json)); } catch (e) {} }      // for the checks
        function wipe(): void { for (const r of ro.list.slice()) ro.remove(r); }
        function edit(id: string): void { if (ro.win) ro.win.pick(id); }
        function state(): string { return JSON.stringify({ shown: ro.shown, ready: ro.ready, broken: ro.broken, n: ro.list.length, on: ro.list.filter(r => r.on).length, running: Object.keys(ro.runs), quiet: DeskState.dnd, log: ro.log.slice(0, 3), editing: ro.win ? ro.win.draft : null, problem: ro.win ? ro.win.problem : "" }); }
    }
    Component.onCompleted: SettingsNav.routines = ro
}
