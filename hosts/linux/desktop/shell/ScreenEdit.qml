// The Blocks editor's whole-screen layouts (BlockEditor.qml's "screen" and "lock" surfaces; the owner, Dec 22: one edit
// system): Build anything's desktop (ScreenLayout.qml) and the lock screen (hearth-lockscreen). What BlockEditor needs to
// know about them, and everything that isn't a block: the background and the look, the lock screen's privacy, Try it,
// Share it, Describe it for a whole screen (with a sketch), and keeping it. blocks.js turns a layout into the editor's
// blocks and back, each keeping its whole record, so a layout saved before this opens as it was and nothing is lost.
//   The desktop: checked by hearth-layout check-screen, then ScreenLayout.keep (merged, atomic, a .bak).
//   The lock screen: made safe by hearth-lockscreen (only blocks that show things; the password block always there, on
//   top and never covered), and kept by it, for the room it was edited in.
// Nothing changes your desktop or your lock screen until Keep this.
import QtQuick
import Quickshell
import Quickshell.Io
import "blocks.js" as B

Item {
    id: se
    property var ed: null
    readonly property bool lock: !!ed && ed.surf === "lock"
    property var rest: ({ grid: { cols: 24, rows: 14 } })      // the layout without its blocks
    property var given: null                                     // {screen, title}: one to start from instead of yours
    property string name: ""
    property string from: ""                                     // the ready-made lock screen it came from
    property bool match: false                                   // the lock screen follows your desktop's look
    property bool fresh: false                                   // not kept yet even with nothing changed (a ready-made one)
    property string said: ""
    property string sketch: ""
    property var made: null                                      // a block your AI made just now: {block, asks, asked}
    property string error: ""
    property string next: ""                                     // the tab to go to once it's kept
    readonly property string lockHelper: decodeURIComponent(Qt.resolvedUrl("hearth-lockscreen").toString().replace(/^file:\/\//, ""))
    readonly property string deskId: ScreenLayout.on && ScreenLayout.from ? ScreenLayout.from : "hearth"
    readonly property string deskName: ScreenLayout.on ? (ScreenLayout.readyMade.find(r => r.id === ScreenLayout.from) || { name: "your desktop" }).name : "Hearth OS Mantel"
    readonly property var privacy: Object.assign({ notifications: "names", media: true }, rest.privacy || {})
    function copy(o) { return JSON.parse(JSON.stringify(o)); }
    function outOf(blocks) { return B.toScreen(rest, blocks); }

    // ---- opening one
    function load() {
        error = ""; made = null; sketch = ""; match = false; fresh = false; from = "";
        if (given) { const g = given; given = null; fresh = true; show(g.screen, g.title); return; }
        if (!lock) { show(ScreenLayout.screen || nothing(), (ScreenLayout.readyMade.find(r => r.id === ScreenLayout.from) || { name: ScreenLayout.screen ? "Your desktop" : "Start from nothing" }).name); return; }
        let o = null;
        try { lockView.reload(); const t = lockView.text(); o = t && t.trim() ? JSON.parse(t) : null; } catch (e) { o = null; }
        // the one block format first: this room's, else Desk's (as the lock screen reads it, LockBlocks.qml)
        try { if (BlockStore.loaded && !BlockStore.unreadable) o = B.screenOf(BlockStore.raw, BlockStore.parsed, ed.room, "lock") || B.screenOf(BlockStore.raw, BlockStore.parsed, "default", "lock") || o; } catch (e) {}
        if (o && o.on === true && o.match !== true && o.screen && Array.isArray(o.screen.blocks) && o.screen.blocks.length) { from = o.from || ""; show(o.screen, o.screen.name || "Your own"); return; }
        // (what shows until you keep one is the plain lock screen, unless your desktop is a ready-made one)
        fresh = !(o && o.on === true && o.match === true) && !(!o && ScreenLayout.on);
        ready(deskId, !!o && o.match === true);
    }
    function nothing() { return { grid: { cols: 24, rows: 14 }, background: { kind: "gradient", from: "#1a1410", to: "#0c0907" }, look: {}, blocks: [] }; }
    function show(screen, title) {
        const r = B.fromScreen(screen);
        rest = r.rest; name = title || "Your own"; said = r.rest.said || "";
        ed.opened(r.blocks);
    }
    FileView { id: lockView; path: Quickshell.env("HOME") + "/.local/share/nimbus/lock-screen.json"; blockLoading: true; watchChanges: false; printErrors: false }
    // a ready-made lock screen (made safe by hearth-lockscreen)
    function ready(id, matching) { readyP.wanted = id; readyP.matching = matching; readyP.command = ["python3", lockHelper, "ready", id]; readyP.running = true; }
    function read(t) { try { return JSON.parse(t.trim().split("\n").pop() || "{}"); } catch (e) { return null; } }
    Process {
        id: readyP
        property string wanted: ""
        property bool matching: false
        property bool asChange: false
        stdout: StdioCollector {
            onStreamFinished: {
                const o = se.read(text);
                if (!o || !Array.isArray(o.blocks)) { se.error = "The lock screen couldn't be read. Your own is as it was."; readyP.asChange = false; return; }
                if (readyP.asChange) { readyP.asChange = false; se.change(o); se.name = o.name || readyP.wanted; } else se.show(o, o.name || readyP.wanted);
                se.from = readyP.wanted; se.match = readyP.matching;
            }
        }
    }
    // Same as your desktop: the ready-made one that goes with it, and it follows when you change your desktop
    function matchDesktop() { readyP.asChange = true; ready(deskId, true); }

    // ---- changing it (one Undo each; the blocks themselves are the editor's)
    function change(screen) { const r = B.fromScreen(screen); ed.changeAll(r.blocks, r.rest); match = false; }
    function setRest(fn) { const r = copy(rest); fn(r); ed.changeAll(ed.draft, r); match = false; }
    function setPrivacy(k, v) { setRest(r => { r.privacy = Object.assign({ notifications: "names", media: true }, r.privacy || {}); r.privacy[k] = v; }); }
    // a field of the picked block's record, or of its style ("" takes it out: the look's own again)
    readonly property var rec: ed && ed.cur && ed.cur.cfg && ed.cur.cfg.rec ? ed.cur.cfg.rec : ({})
    readonly property var style: rec.style || ({})
    function setRec(fn) {
        if (!ed.cur) return;
        const r = copy(rec); fn(r);
        ed.setOne(ed.cur.id, { cfg: Object.assign({}, ed.cur.cfg, { rec: r }) });
    }
    function setField(k, v) { setRec(r => { if (v === "" || v === undefined) delete r[k]; else r[k] = v; }); }
    function setStyle(k, v) { setRec(r => { r.style = r.style || {}; if (v === "" || v === undefined) delete r.style[k]; else r.style[k] = v; }); }

    // ---- the weather's place, looked up by name (Open-Meteo, through hearth-widgets)
    function findPlace(t) {
        if (!t.trim()) return;
        placeP.asked = t.trim();
        placeP.command = ["python3", decodeURIComponent(Qt.resolvedUrl("hearth-widgets").toString().replace(/^file:\/\//, "")), "places", t.trim()];
        placeP.running = true;
    }
    Process {
        id: placeP
        property string asked: ""
        stdout: StdioCollector {
            onStreamFinished: {
                const o = se.read(text), p = ((o || {}).places || [])[0];
                if (!p) { se.error = "No place called \"" + placeP.asked + "\" was found. Try the town's name."; return; }
                se.error = "";
                se.setRec(r => { r.place = p.name; r.lat = p.lat; r.lon = p.lon; });
            }
        }
    }

    // ---- Describe it, for a whole screen: your AI changes it (or a sketch does), and makes a block Hearth hasn't got
    Process {
        id: sketchPick
        command: ["sh", "-c", "if command -v kdialog >/dev/null; then kdialog --title 'Add a sketch or a picture' --getopenfilename \"$HOME/Pictures\" 'image/png image/jpeg'; elif command -v zenity >/dev/null; then zenity --file-selection --title='Add a sketch or a picture' --filename=\"$HOME/Pictures/\" --file-filter='Pictures | *.png *.jpg *.jpeg'; else exit 3; fi"]
        stdout: StdioCollector { onStreamFinished: { const f = text.trim(); if (f !== "") se.sketch = f; } }
        onExited: code => { if (code === 3) se.error = "There's nothing here to pick a picture with"; }
    }
    function pickSketch() { if (sketch) sketch = ""; else sketchPick.running = true; }
    property string asking: ""
    function ask(t) {
        asking = t || (sketch ? "Make it like this sketch" : "");
        const words = lock ? "This is the LOCK SCREEN, not the desktop: only blocks that show things (clock, date, weather, media, notifications, downloads, battery, calendar, picture, text, friends), nothing pressed opens anything, and the password block stays. " + asking : asking;
        return ["env", "HEARTH_DESCRIBE_APP=Mantel " + (Quickshell.env("HEARTH_MANTEL_VERSION") || "")]
            .concat(ScreenLayout.layoutCmd(["describe-screen", words, JSON.stringify(outOf(ed.draft))].concat(sketch ? [sketch] : [])));
    }
    // its answer ({screen, made, asks}); returns what was done, in words
    function answer(r) {
        said = asking; sketch = "";
        if (lock) {
            // made safe first (the password block kept, nothing that opens anything)
            checkP.after = "said"; checkP.command = ["python3", lockHelper, "check", JSON.stringify(Object.assign({}, r.screen || {}, { privacy: privacy, name: name }))];
            checkP.running = true;
            return "Your lock screen is changed. Undo takes it back.";
        }
        change(r.screen);
        name = name === "Start from nothing" ? "Your own" : name;
        if (r.made && r.made.length) {
            const m = r.made[0];
            const at = ed.draft.find(b => b.kind === "scr:own:" + m.id);
            if (at) ed.picked = at.id;
            // kept first (so it can run and ask), then shown
            keepBlockP.next = { block: m, asks: (r.asks || [])[0] || null, asked: asking };
            keepBlockP.command = ScreenLayout.layoutCmd(["keep-block", JSON.stringify(m)]);
            keepBlockP.running = true;
            for (const b of r.made.slice(1)) Quickshell.execDetached(ScreenLayout.layoutCmd(["keep-block", JSON.stringify(b)]));
        }
        return "Your screen is changed. Undo takes it back.";
    }
    Process { id: keepBlockP; property var next: null; onExited: code => { if (code === 0) se.made = next; else se.error = "The new block couldn't be kept. Try again."; ed.refreshMine(); } }
    function unmake() { if (!made) return; Quickshell.execDetached(ScreenLayout.layoutCmd(["block-on", made.block.id, "false"])); made = null; ed.undo(); ed.refreshMine(); }
    function send(idea) { Quickshell.execDetached(ScreenLayout.layoutCmd(["send-idea", JSON.stringify(idea)])); SettingsNav.toast("Sent to Hearth's makers: if they share it, it shows under Made by people"); }
    function share() { send({ format: 1, part: "screen", asked: (said || name || "My desktop").slice(0, 1000), needs: ["A desktop shared with Hearth: " + (name || "my own")], sketch: false, hearth: "", app: "Mantel", kept: true }); }

    // ---- trying it: the desktop full screen (Esc or Back to editing), the lock screen for real (your password unlocks)
    property var tryWin: null
    function tryIt() {
        if (lock) { checkP.after = "try"; checkP.command = ["python3", lockHelper, "try", JSON.stringify(outOf(ed.draft))]; checkP.running = true; return; }
        if (tryWin) { tryWin.destroy(); tryWin = null; }
        const c = Qt.createComponent("Screen.qml");
        if (c.status !== Component.Ready) { error = "It couldn't be shown: " + c.errorString(); return; }
        const w = ed.blocks || {};
        tryWin = c.createObject(ed, { screen: ed.screen, trying: true, preview: copy(outOf(ed.draft)), launcher: w.launcher || null, quick: w.quick || null, settingsApp: SettingsNav.settingsApp, filesApp: w.filesApp || null, powerMenu: w.powerMenu || null });
        if (tryWin) tryWin.previewChanged.connect(() => { if (se.tryWin && !se.tryWin.preview) { const x = se.tryWin; se.tryWin = null; Qt.callLater(() => x.destroy()); ed.takeKeys(); } });
    }
    Component.onDestruction: if (tryWin) tryWin.destroy()

    // ---- Keep this
    readonly property bool busy: checkP.running
    function keep(goTo) {
        if (busy) return;
        next = goTo || ""; error = "";
        if (!fresh && !ed.dirty) { done(); return; }                 // nothing changed: nothing is written
        const out = Object.assign(copy(outOf(ed.draft)), { said: said });
        checkP.after = "keep";
        if (lock) checkP.command = ["python3", lockHelper, "keep", JSON.stringify({ screen: Object.assign(out, { name: name }), match: match, from: from, room: ed.room === "*" ? "default" : ed.room })];
        else checkP.command = ScreenLayout.layoutCmd(["check-screen", JSON.stringify(out)]);
        checkP.running = true;
    }
    function done() { if (next) { const n = next; next = ""; ed.goTo(n); } else ed.close(); }
    Process {
        id: checkP
        property string after: ""
        stdout: StdioCollector {
            onStreamFinished: {
                const r = se.read(text), bad = r ? r.error || (r.problems || []).join(" ") : "";
                if (checkP.after === "keep" && !se.lock) {
                    // (with no hearth-layout here at all, the screen is kept as it is: ScreenView.qml draws only what it knows)
                    if (r && r.ok === false) { se.error = bad || "That can't be kept as it is."; return; }
                    const e = ScreenLayout.keep(Object.assign(se.copy(se.outOf(ed.draft)), { said: se.said }), se.said);
                    if (e) { se.error = e; return; }
                    SettingsNav.toast("Your desktop is kept");
                    se.done();
                    return;
                }
                if (!r || r.ok !== true) { se.error = bad || (checkP.after === "try" ? "It couldn't be tried." : checkP.after === "keep" ? "Your lock screen couldn't be kept. The one you had is as it was." : "That lock screen couldn't be checked."); return; }
                if (checkP.after === "said") { se.change(r.screen); se.error = bad; }
                else if (checkP.after === "try") Quickshell.execDetached(["loginctl", "lock-session"]);   // Hearth's own lock with this layout, once
                else { SettingsNav.toast(bad ? "Your lock screen is kept. " + bad : "Your lock screen is kept (Super+L to see it)"); se.done(); }
            }
        }
    }
}
