// The side panel (board 9 of docs/mockups/mantel-rise and android-style): Ithil, Translate and Phone at the screen's side, in every
// theme, drawn in the new Hearth look (or the Android style). Its rules: side.js; the window: SideWindow.qml, with SideIthil.qml,
// SideTranslate.qml and SidePhone.qml; what needs a program of its own: hearth-layout side (Rust, hosts/hearth-layout/src/side).
// Nothing runs while it's closed (red flag 19): each program's standard input closes with it, which ends it. The one thing that
// goes on is a move to another PC you said yes to; it tells you when it's there.
//   ~/.local/share/nimbus/side.json       your two languages (merged, never written over)
//   ~/.local/state/nimbus/side-chat.json  the last 40 things said, on this PC only (Forget it all empties it)
//   quickshell ipc -p <shell folder> call side toggle | open <ithil|translate|phone> | close        Super+C
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import "rise-routines.js" as RT
import "side.js" as S

Scope {
    id: sp
    readonly property string home: Quickshell.env("HOME") || "/"
    readonly property string runDir: Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"
    readonly property string dir: decodeURIComponent(Qt.resolvedUrl(".").toString().replace(/^file:\/\//, "")).replace(/\/$/, "")
    property bool shown: false
    property string tab: "ithil"
    property bool boxing: false          // a box is being drawn on the screen: the panel steps aside
    property bool picking: false         // a window to pick files is open: it gets the keys
    function open(which) { if (S.TABS.some(t => t.id === which)) tab = which; if (!ready) begin(); if (DeskState.riseBar) DeskState.riseBar.hide(); shown = true; }
    function close() { shown = false; }
    function toggle() { shown ? close() : open(""); }
    onShownChanged: { SettingsNav.sideShown = shown; Rise.wanted = shown || (!!ro && ro.shown); if (shown) return; boxing = false; picking = false; busy = false; thinking = null; asking = null; if (adbUsed && !bigger) wait(1500, () => { if (!sp.shown && !sp.bigger) sp.endAdb(); }); }
    onBoxingChanged: SettingsNav.sideShown = shown
    Component.onCompleted: SettingsNav.side = sp

    // ---------------------------------------------------------------- the files
    property bool ready: false
    function begin() { ready = true; langFile.path = home + "/.local/share/nimbus/side.json"; chatFile.path = home + "/.local/state/nimbus/side-chat.json"; }
    SettingsWriter { id: langWriter; path: sp.home + "/.local/share/nimbus/side.json" }
    SettingsWriter { id: chatWriter; path: sp.home + "/.local/state/nimbus/side-chat.json" }
    property string from: "en"
    property string to: "es"
    FileView { id: langFile; printErrors: false; watchChanges: true; onFileChanged: reload()
        onLoaded: { try { const p = S.pair(JSON.parse(text())); if (!langWriter.owns("from") && !langWriter.owns("to")) { sp.from = p.from; sp.to = p.to; } } catch (e) { langWriter.repair(); } } }
    function speak(f, t) { if (f === t) { f = to; t = from; } from = f; to = t; langWriter.merge({ from: f, to: t }); }
    property bool chatRead: false
    FileView { id: chatFile; printErrors: false
        onLoaded: { if (sp.chatRead) return; sp.chatRead = true; try { const now = sp.chat; sp.chat = S.chat(JSON.parse(text())).concat(now); if (now.length) chatWriter.merge({ chat: S.keep(sp.chat) }); } catch (e) { chatWriter.repair(); } }
        onLoadFailed: { sp.chatRead = true; if (sp.chat.length) chatWriter.merge({ chat: S.keep(sp.chat) }); } }

    // ---------------------------------------------------------------- programs: one that answers once, and one that goes on
    Component {
        id: job
        Process {
            id: jp
            property var cb: null
            property var step: null
            property string input: ""
            property bool stays: false           // it goes on when the panel closes (a move)
            property bool talks: false           // it goes on until its standard input closes
            property bool gone: false
            property var last: null
            stdinEnabled: true
            onStarted: { if (input !== "") write(input); input = ""; if (!talks) stdinEnabled = false; }
            stdout: SplitParser { onRead: l => { let v = null; try { v = JSON.parse(l); } catch (e) { return; } jp.last = v; if (jp.step && v.ok === undefined && !jp.gone) jp.step(v); } }
            onExited: code => { const c = jp.cb, v = jp.last && jp.last.ok !== undefined ? jp.last : { ok: false, error: code === 2 || code === 127 ? "This needs the newest Mantel: update it in the Hearth Store." : "That didn't work. Try again." }; const g = jp.gone; jp.destroy(); if (c && !g) c(v); }
        }
    }
    // args for hearth-layout side; input: an object it reads; step: each line on the way. The panel closing ends it (stays: not)
    function run(args, input, cb, step, stays) {
        const p = job.createObject(sp, { command: ["env", "HEARTH_SHELL_DIR=" + dir, "hearth-layout", "side"].concat(args), cb: cb || null, step: step || null, input: input ? JSON.stringify(input) : "", stays: !!stays, talks: !!step && !input && !stays });
        if (!stays) going = going.filter(x => !!x).concat([p]);
        p.running = true;
        return p;
    }
    property var going: []
    function stop(p) { if (!p || p.gone === undefined || p.gone) return; p.gone = true; if (p.talks) p.stdinEnabled = false; else p.running = false; }
    Connections { target: sp; function onShownChanged() { if (sp.shown) return; for (const p of sp.going) { try { sp.stop(p); } catch (e) {} } sp.going = []; } }
    // a Mantel helper in Python, one JSON answer
    Component { id: helperJob; Process { id: hp; property var cb: null; stdout: StdioCollector { id: ho }
        onExited: code => { let v = null; try { v = JSON.parse(ho.text.trim().split("\n").pop()); } catch (e) {} const c = hp.cb; hp.destroy(); if (c) c(v, code); } } }
    function helper(args, cb, env) { const p = helperJob.createObject(sp, Object.assign({ command: ["python3", dir + "/" + args[0]].concat(args.slice(1)), cb: cb }, env ? { environment: env } : {})); p.running = true; return p; }

    // ---------------------------------------------------------------- the chat
    property var chat: []                // { who: "me" | "her", text, cards, buttons, doing }
    property var thinking: null          // what's going on now, in a few words: { t, p }
    property bool busy: false
    property var her: null               // hearth-layout side ithil-state, looked at when the panel opens
    readonly property var ro: SettingsNav.routines
    function say(m) { chat = chat.concat([m]).slice(-60); if (chatRead) chatWriter.merge({ chat: S.keep(chat) }); }
    function forget() { chat = []; chatWriter.merge({ chat: [] }); }
    function lookForHer() { run(["ithil-state"], null, r => { sp.her = r.ok ? r : null; }); }
    function think(t) { busy = true; thinking = { t: t }; }
    function done(m) { busy = false; thinking = null; if (m) say(Object.assign({ who: "her" }, m)); }
    function ask(text) {
        const q = String(text || "").trim(); if (q === "" || busy) return false;
        say({ who: "me", text: q });
        if (S.aboutDrive(q)) { driveAsk(); return true; }
        const steps = ro ? S.plan(q, ro.env, RT.stepOf) : null;
        if (steps) { think("Doing it"); doSteps(steps, d => done({ text: S.said(d) })); return true; }
        think("Ithil is thinking");
        run(["ithil-talk"], { text: q }, r => {
            if (r.ok) { sp.her = Object.assign({}, sp.her || {}, { running: true, on: r.on }); done({ text: r.reply, buttons: S.isJob(q) ? [{ id: "task", t: "Have her do it", goal: q }] : [] }); return; }
            if (r.off) { sp.her = { running: false, installed: r.installed }; done({ text: "Ithil isn't running, so she can't answer that. This PC can still do things itself, like “turn the volume down” or “what's filling my drive?”", buttons: sp.startButtons() }); return; }
            done({ text: r.error });
        });
        return true;
    }
    function startButtons() { return her && her.installed ? [{ id: "start", t: "Start Ithil" }] : [{ id: "get", t: "Get Hearth AI in the Hearth Store" }]; }

    // ---- what the PC does itself: Routines' own steps, then what's so now is read again and said (red flag 18)
    function doSteps(steps, cb) {
        const did = [], todo = steps.slice();
        const next = () => {
            const s = todo.shift(); if (!s) return cb(did);
            const p = ro.parts[s.k], end = why => { if (why) { did.push({ k: s.k, v: s.v, why: why }); return next(); } if (!p) { did.push({ k: s.k, v: s.v, name: s.k === "open" ? ro.names.app(s.v) : "" }); return next(); } wait(s.k === "volume" ? 150 : 50, () => p.get(n => { did.push({ k: s.k, v: s.v, now: n, name: s.k === "room" ? ro.names.room(n) : "" }); next(); })); };
            if (s.k === "music") return music(s, did, next);
            if (!p) return ro.act(ro.ghost("side"), s, 0, end);
            p.get(was => {
                if (was === undefined) return end(p.no);
                let v = s.v; const n = s.k === "volume" ? was.v : was;
                if (s.by) v = S.from(n, s.by);
                if (s.k === "volume") v = v === "on" ? { v: Math.max(5, n), m: false } : { v: v, m: v === 0 };
                p.put(v, end);
            });
        };
        next();
    }
    Component { id: later; Timer { property var cb: null; running: true; onTriggered: { const c = cb; destroy(); if (c) c(); } } }
    function wait(ms, cb) { later.createObject(sp, { interval: ms, cb: cb }); }
    PwObjectTracker { objects: sp.shown && Pipewire.defaultAudioSink ? [Pipewire.defaultAudioSink] : [] }      // its volume is only known while it's looked at
    function playing() { return Mpris.players.values.find(p => p.isPlaying) || null; }
    function music(s, did, next) {
        const heard = (left, was) => { const p = playing(); if (p && (p.trackTitle || "") !== "" && (was === "" || p.trackTitle !== was)) { did.push({ k: "music", v: s.v, now: p.trackTitle }); next(); } else if (left > 0) wait(400, () => heard(left - 1, was)); else { did.push({ k: "music", v: s.v, why: p ? "" : "nothing started playing", now: p ? p.trackTitle : "" }); next(); } };
        const plain = () => ro.act(ro.ghost("side"), { k: "music", v: s.v === "pause" ? "pause" : "play" }, 0, why => { if (why || s.v === "pause") { did.push({ k: "music", v: s.v, why: why }); next(); } else heard(10, ""); });
        if (s.v !== "quiet") return plain();
        run(["quiet-song"], null, r => {
            const e = AppEntries.byId("hearth-player") || AppEntries.byId("hearth-player.desktop");
            if (!r.ok || !r.path || !e) return plain();
            const now = playing(); const was = now ? now.trackTitle || "" : ""; if (now && now.canPause) now.pause();
            Quickshell.execDetached(["hearth-player", r.path]); heard(25, was);
        });
    }

    // ---- the drive, and moving something big to another PC
    property var pcs: []
    function driveAsk() {
        think("Looking through your drive");
        let left = 2, r = null;
        const both = () => { if (--left) return; if (!r.ok) { done({ text: r.error }); return; } done({ text: S.driveSay(r, new Date()), cards: r.things.map(t => sp.cardOf(t)) }); };
        run(["drive"], null, v => { r = v; both(); });
        run(["devices"], null, v => { sp.pcs = v.ok ? v.devices : []; both(); });
    }
    function cardOf(t) {
        const to = pcs[0] || "", w = t.stays || (to === "" ? "none of your PCs can be reached right now" : "");
        return { title: t.title, sub: t.sub, big: S.size(t.size), note: w ? "It can't be moved: " + w + "." : "", thing: t, buttons: [{ id: "move", t: to === "" ? "Move to another PC" : "Move to " + to, to: to, on: true, why: w }].concat(pcs.slice(1, 3).map(p => ({ id: "move", t: "To " + p, to: p, why: t.stays }))).concat([{ id: "show", t: "Show me" }]) };
    }
    property var asking: null            // { thing, to }: "Move it?" is up, and waits for a yes
    property var moving: null            // { title, to, n, of } while one goes on
    function move() {
        const a = asking; asking = null; if (!a || moving) return;
        moving = { title: a.thing.title, to: a.to, n: 1, of: a.thing.files.length };
        run(["move"], { paths: a.thing.files, to: a.to }, r => {
            sp.moving = null;
            if (r.ok) sp.chat = S.moved(sp.chat, a.thing, a.to);
            const t = r.ok ? a.thing.title + " is on " + a.to + " now, in Downloads › Hearth Link. " + S.size(r.bytes) + " is free again here." : (r.moved ? r.moved + " of " + r.of + " are on " + a.to + ". " : "") + r.error + (r.moved ? "" : " Nothing was taken away here.");
            sp.say({ who: "her", text: t });
            if (!sp.shown) Quickshell.execDetached(["notify-send", "-a", "Hearth", r.ok ? "Moved to " + a.to : "Moving stopped", t]);
        }, v => { if (v.moving && sp.moving) sp.moving = Object.assign({}, sp.moving, { n: v.n, of: v.of }); }, true);
    }
    function press(b, card) {
        if (b.why) return;
        switch (b.id) {
        case "show": Quickshell.execDetached(["sh", dir + "/../open.sh", "files-at", card.thing.show]); close(); break;
        case "move": asking = { thing: card.thing, to: b.to }; break;
        case "get": close(); Quickshell.execDetached(["sh", dir + "/../open.sh", "store"]); break;
        case "start": { const e = AppEntries.byId("hearth-ai") || AppEntries.byId("hearth-ai.desktop"); if (!e) { say({ who: "her", text: "Hearth AI couldn't be found in your apps." }); break; } think("Starting Ithil"); e.execute(); awake(20); break; }
        case "task": think("Giving Ithil the job"); run(["ithil-task"], { goal: b.goal }, r => { if (!r.ok) { done({ text: r.error }); return; } done({ text: "Ithil is on it. She works inside her own rules, and nothing goes out without your yes.", buttons: [{ id: "how", t: "How is it going?", task: r.task }] }); }); break;
        case "how": think("Asking her"); run(["ithil-task-state"], { id: b.task }, r => { if (!r.ok) { done({ text: r.error }); return; } done({ text: (r.summary || "It's " + (r.status || "going on")) , buttons: /done|finish|fail|error|stopp|cancel/i.test(r.status || "") ? [] : [{ id: "how", t: "How is it going now?", task: b.task }] }); }); break;
        }
    }
    function awake(left) {
        wait(1500, () => { if (!sp.shown) return; run(["ithil-state"], null, r => { if (r.ok) sp.her = r; if (r.ok && r.running) sp.done({ text: "Ithil is awake." }); else if (left > 0) sp.awake(left - 1); else sp.done({ text: "Ithil hasn't answered yet. Open Hearth AI to see why.", buttons: sp.startButtons() }); }); });
    }

    // ---------------------------------------------------------------- what Translate was at (kept while Mantel runs, never on disk)
    property string words: ""
    property string lastGot: ""
    property string lastGotFor: ""
    Component { id: clipJob; Process { id: cj; property var cb: null; stdout: StdioCollector { id: co } onExited: code => { const c = cj.cb, t = code === 0 ? co.text : ""; cj.destroy(); c(t); } } }
    function clipboard(cb) { clipJob.createObject(sp, { command: ["wl-paste", "--no-newline", "--type", "text"], cb: t => cb(t.trim()) }).running = true; }
    function toClipboard(t) { run2(["wl-copy"], t); }
    Component { id: feed; Process { id: fp; property string input: ""; stdinEnabled: true; onStarted: { write(input); stdinEnabled = false; } onExited: fp.destroy() } }
    function run2(cmd, input) { feed.createObject(sp, { command: cmd, input: input }).running = true; }
    // a box on the screen, its picture (only for as long as it's read), and the words in it
    function readBox(cb) {
        box(g => {
            if (g === "") { back(); cb({}); return; }
            helper(["hearth-capture-helper", "grab", "area", "--geometry", g], p => {
                back();
                if (!p || !p.ok || !p.path) { cb({ error: "The picture of the screen couldn't be taken. Try again." }); return; }
                helper(["hearth-capture-helper", "ocr", p.path, "--lang", S.READS[from] || "eng"], r => {
                    Quickshell.execDetached(["rm", "-f", "--", p.path]);
                    cb(r && r.ok ? (r.text ? { text: r.text } : { error: "No words were found in that box." }) : { error: r && r.missing ? "Reading words off the screen needs Tesseract, and this PC doesn't have it." : "The words couldn't be read. Try a bigger box." });
                });
            });
        });
    }
    function launch(id, missing) { const e = AppEntries.byId(id) || AppEntries.byId(id + ".desktop"); if (e) { close(); e.execute(); } else SettingsNav.toast(missing); }
    // Hearth Files' own Open window (picker.qml), the panel stepping back while it's up
    Process { id: picker; property var cb: null; stdout: StdioCollector { onStreamFinished: { let l = []; try { l = (JSON.parse(text.trim() || "{}").paths || []).map(p => decodeURIComponent(String(p).replace(/^file:\/\//, ""))); } catch (e) {} sp.picking = false; if (picker.cb) picker.cb(l); } } }
    function pickFiles(title, cb) {
        if (picker.running) return;
        const req = { kind: "open", title: title, accept: "Send", multiple: true, directory: false, filters: [], filter: -1, folder: home, name: "", files: [], choices: [], app: "", parent: "", raw: [] };
        const rq = runDir + "/hearth-side-pick-req.json", rs = runDir + "/hearth-side-pick-res.json";
        picking = true; picker.cb = cb;
        picker.command = ["sh", "-c", 'rm -f "$3"; printf "%s" "$1" > "$2" && env HEARTH_PICK_REQUEST="$2" HEARTH_PICK_RESULT="$3" quickshell -p "$4" >/dev/null 2>&1; cat "$3" 2>/dev/null; rm -f "$2" "$3"', "sh", JSON.stringify(req), rq, rs, dir + "/picker.qml"];
        picker.running = true;
    }

    // ---------------------------------------------------------------- hearing (Ithil's box and Translate's)
    property var ear: null               // the listener while the microphone is on
    property string earFor: ""
    property string earState: ""         // "" | "on" | "words"
    function hear(where, lang, cb, sorry) {
        if (ear) { if (earState === "on") { ear.write("stop\n"); earState = "words"; } return; }
        earFor = where; earState = "on";
        ear = run(["hear", lang], null, r => { sp.ear = null; sp.earState = ""; if (r.ok) { if (r.text) cb(r.text); } else sorry(r); }, v => { if (v.working) sp.earState = "words"; });
    }
    Connections { target: sp; function onShownChanged() { if (!sp.shown) { sp.ear = null; sp.earState = ""; } } }

    // ---------------------------------------------------------------- the phone's live screen: adb ends with the panel
    property bool adbUsed: false
    property bool bigger: false          // scrcpy's own window is open: it goes on until you close it
    function endAdb() { adbUsed = false; run(["phone-done"], null, null, null, true); }
    function openBig(serial, name) { if (bigger) return; bigger = true; run(["phone-big", serial, name], null, r => { sp.bigger = false; if (!sp.shown) sp.endAdb(); else if (!r.ok) SettingsNav.toast(r.error); }, null, true); }

    // ---------------------------------------------------------------- the windows
    readonly property var win: winLoad.item
    LazyLoader { id: winLoad; active: sp.shown; source: "SideWindow.qml" }
    Connections { target: winLoad; function onItemChanged() { if (winLoad.item) winLoad.item.sp = sp; } }
    property var boxDone: null
    LazyLoader { id: boxLoad; active: sp.shown && sp.boxing; source: "SideBox.qml" }
    Connections { target: boxLoad; function onItemChanged() { if (boxLoad.item) boxLoad.item.sp = sp; } }
    // cb("x,y,w,h" on the whole desktop) or cb("")
    function box(cb) { boxDone = cb; boxing = true; }
    function boxed(g) { const c = boxDone; boxDone = null; if (!c) return; boxGone = true; wait(260, () => { c(g); }); }
    property bool boxGone: false         // the box is drawn: it's off the screen before the picture is taken
    function back() { boxing = false; boxGone = false; }

    IpcHandler {
        target: "side"
        function toggle(): void { sp.toggle(); }
        function open(tab: string): void { sp.open(tab); }
        function close(): void { sp.close(); }
        function ask(text: string): void { sp.open("ithil"); sp.ask(text); }
        // for the checks: a button by its id on the newest answer; yes to what it asks
        function press(id: string): void { const m = sp.chat[sp.chat.length - 1]; if (!m) return; for (const c of m.cards || []) for (const b of c.buttons) if (b.id === id && !b.why) { sp.press(b, c); return; } for (const b of m.buttons || []) if (b.id === id) { sp.press(b, null); return; } }
        function yes(): void { sp.move(); }
        function forget(): void { sp.forget(); }
        function put(what: string, text: string): void { if (sp.win && sp.win.page) sp.win.page.put(what, text); }
        function state(): string { return JSON.stringify({ shown: sp.shown, tab: sp.tab, busy: sp.busy, chat: sp.chat.slice(-3).map(m => ({ who: m.who, text: m.text, cards: (m.cards || []).map(c => [c.title, c.big].concat(c.buttons.map(b => b.t + (b.why ? " (" + b.why + ")" : "")))), buttons: (m.buttons || []).map(b => b.t) })), her: sp.her, asking: !!sp.asking, moving: sp.moving, langs: [sp.from, sp.to], running: sp.going.filter(p => { try { return p && p.running; } catch (e) { return false; } }).length, page: sp.win && sp.win.page && sp.win.page.state_ ? sp.win.page.state_() : null }); }
    }
}
