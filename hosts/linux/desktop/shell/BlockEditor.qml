// Build anything's ONE editor (the Mantel overhaul, boards desk-03, desk-04 and hand-3): the desktop steps back, every
// block lifts with a − and a size grip, the gallery opens beside it (below it on a narrow screen). The same editor, the
// same keys and the same undo/redo for a room's desktop, the lock screen, a whole-screen desktop (Build anything's
// ready-made ones and your own: ScreenEdit.qml, everything about its picked block in BlockInspect.qml), Game Mode's
// pages and an app's blocks.
//   Mouse and touch: drag a block (it snaps; the others make room, with springs; dots and a line show while you drag),
//   drag any side or corner (40 px for a finger: any size, a square at a time, and the others make room), drop one block
//   on another to make a stack, drag a block in from the gallery or press it.
//   Controller: A pick up / put down · D-pad a square (or the next block) · LB/RB smaller / bigger · X its options ·
//   Y the blocks · View undo, hold: redo · B done, twice: put back.
//   Keyboard: arrows, Shift+arrows size, Enter, Delete, Ctrl+Z, Ctrl+Shift+Z, Esc.
// Nothing is written until Done (BlockStore.keep: only the blocks that changed); the undo history is kept until then.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "blocks.js" as B

PanelWindow {
    id: ed
    property var blocks: null                       // Blocks.qml
    property string screenName: ""
    property string pick: ""                        // the block it was opened on
    screen: Quickshell.screens.find(s => s.name === screenName) || MainScreen.screen

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-block-editor"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"

    // ---- what's being edited
    property string room: Activities.blocksRoom
    property string surf: "desktop"
    property var draft: []
    property var hist: B.history()
    property int page: BlockStore.page(room)
    property int pages: 1
    property string density: "snug"
    property string picked: ""                      // the block with the ring
    property string merged: ""                      // a stack just made (Liquid Glass: it swells and settles, then "")
    property bool holding: false                    // picked up (A): the D-pad moves it
    property var heldFrom: null                     // where it was when picked up (B puts it back)
    property bool galleryFocus: false               // Y: the focus is in the blocks sheet
    property bool optionsOpen: false
    property string slidNote: ""
    // (checks: what the stage holds, for `blocks state`)
    function probe() { return stage.children.map(c => [Math.round(c.x), Math.round(c.y), Math.round(c.width), Math.round(c.height), c.visible, c.opacity, String(c).slice(0, 24)]); }
    // a whole-screen layout: its own grid, its blocks drawn by the screen itself, nothing kept until Keep this
    readonly property bool scr: surf === "screen" || surf === "lock"
    property bool inspect: false                    // the panel shows the picked block instead of the gallery
    property var given: null                        // {screen, title}: a layout to start from (set before surf)
    readonly property var self: ed
    ScreenEdit { id: se; ed: self }
    function openWith(sf, layout, title) { given = layout ? { screen: layout, title: title || "" } : null; if (surf === sf) reload(); else surf = sf; }
    function askScreen(t) { if (t) sayBox.say(t); else sayBox.focusIt(); }
    function startAgain() { const g = se.nothing(); openWith("screen", g, "Start from nothing"); }
    function opened(list) { draft = list; pages = 1; page = 0; hist = B.history(); picked = (list.find(b => b.kind === "scr:weather" && se.lock) || list[0] || { id: "" }).id; inspect = false; optionsOpen = false; }
    // the blocks and the rest of a whole-screen layout changed together: one Undo
    function changeAll(list, rest) { hist = B.remember(hist, now()); draft = list; se.rest = rest; if (!list.some(b => b.id === picked)) picked = (list[0] || { id: "" }).id; }
    function now() { return { d: draft, p: pages, r: scr ? se.rest : null }; }
    function was(st) { draft = st.d; pages = st.p; if (st.r) se.rest = st.r; }
    function refreshMine() { mineRead.running = true; }
    function takeKeys() { keys.forceActiveFocus(); }
    // whether a change to a whole-screen layout can be: it all stays on the one screen, and nothing covers the password block
    function fitsScreen(list, id) {
        if (!scr) return true;
        if (list.some(b => b.page > 0)) { slidNote = "There's no room for that there"; noteTimer.restart(); return false; }
        if (se.lock && B.movesPassword(draft, list, id)) { slidNote = "Nothing can cover the password block"; noteTimer.restart(); return false; }
        return true;
    }
    function load() {
        if (scr) { if (given) { se.given = given; given = null; } se.load(); return; }
        const s = BlockStore.surface(room, surf);
        // on a screen smaller than the layout was made on, edit what's shown here (blocks.js fitLayout); it's only
        // written if you change something
        // (Today until you first edit it shows Hearth's: the editor starts from those, written only if you change one)
        const own = (s.blocks.length || surf !== "today" ? s.blocks : B.ready("today")).map(b => Object.assign({}, b));
        draft = !sized ? own : B.fitLayout(own, grid.cols, grid.rows).map(b => { const o = Object.assign({}, b); delete o.moved; return o; });
        pages = Math.max(1, s.pages);
        density = s.density;
        page = Math.min(page, pages - 1);
        hist = B.history();
        pages = Math.max(pages, draft.reduce((m, b) => Math.max(m, b.page + 1), 1));
        if (!draft.some(b => b.id === picked)) picked = (B.onPage(draft, page)[0] || { id: "" }).id;
        if (Quickshell.env("HEARTH_CHECKS")) console.info("block editor: " + room + " / " + surf + ": " + draft.length + " blocks, page " + (page + 1) + " of " + pages);
    }
    property bool saying: false   // opened by Describe it: ready to type in
    onSayingChanged: if (saying) Qt.callLater(sayBox.focusIt)
    Component.onCompleted: { picked = pick; load(); SettingsNav.blockEditor = ed; shownAnim.start(); keys.forceActiveFocus(); }
    Component.onDestruction: if (SettingsNav.blockEditor === ed) SettingsNav.blockEditor = null
    // Another room or surface: what's worked out from it (the grid, whether it's a whole-screen layout) hasn't followed yet
    // in here, so it's opened a moment later; until then there's nothing to keep.
    property bool settling: false
    function reload() { settling = true; draft = []; hist = B.history(); preview = null; Qt.callLater(loadNow); }
    function loadNow() { if (!settling) return; settling = false; load(); }
    onRoomChanged: reload()
    // (the window has no size for a moment when it opens: load again once it has, never fitting to a 0 × 0 grid)
    readonly property bool sized: width > 200 && height > 200
    readonly property string gridKey: sized ? grid.cols + "x" + grid.rows : ""
    onGridKeyChanged: if (sized && !settling && !scr && hist.past.length === 0) load()
    onSurfChanged: reload()

    readonly property bool dirty: hist.past.length > 0
    function change(next, note) {
        hist = B.remember(hist, now());
        draft = next;
        slidNote = note || "";
        if (note) noteTimer.restart();
    }
    function undo() { const u = B.undo(hist, now()); if (u) { hist = u.h; was(u.state); } }
    function redo() { const r = B.redo(hist, now()); if (r) { hist = r.h; was(r.state); } }
    function finish() {
        if (settling) { close(); return; }
        if (scr) { se.keep(""); return; }
        if (dirty || BlockStore.surface(room, surf).density !== density || BlockStore.surface(room, surf).pages !== pages)
            BlockStore.keep(room, surf, draft, { pages: pages, density: density });
        close();
    }
    function putBack() { close(); SettingsNav.toast("Put back as it was"); }
    function close() { if (blocks) blocks.stopEdit(); }
    Timer { id: noteTimer; interval: 2600; onTriggered: ed.slidNote = "" }

    // ---- the grid: the real desktop's (fit to this screen), drawn smaller in the stage
    // the saved layout's extent (not the draft's, so the grid doesn't jump while you drag): the desktop's own grid (hand-2/3)
    readonly property var grid: { void BlockStore.rev; return scr ? B.screenGrid(width, height, se.rest.grid) : B.fit(width, height, density, { top: DeskState.topInset + B.handInset(width, height, Theme.handheld), bottom: DeskState.bottomInset, left: DeskState.leftInset, right: DeskState.rightInset },
                                                                 surf === "desktop" ? B.extent(BlockStore.surface(room, surf).blocks) : null); }
    readonly property var here: B.onPage(draft, page)
    // while something's dragged or sized: how it would be, the others making room as it goes (kept when it's let go)
    property var preview: null
    readonly property var live: preview !== null ? preview : draft
    // the blocks shown, by id: a block keeps its place in the list (and the press on it) while it changes
    readonly property string liveKey: B.onPage(live, page).map(b => b.id).join("|")
    readonly property var cur: draft.find(b => b.id === picked) || null
    function name(b) { const t = B.info(b.kind); return b.kind === "own" && b.cfg && b.cfg.name ? b.cfg.name : t ? t.name : "Block"; }
    // a new block on a whole-screen layout: its first size where it was let go, else the first free place
    function placeScreen(kind, at) {
        const t = B.info(kind), s = at && at.w ? at : t.sizes[0], w = Math.min(s.w, grid.cols), h = Math.min(s.h, grid.rows);
        const spot = at || B.findSpot(draft, w, h, grid.cols, grid.rows, 0, 1), full = !at && spot.page > 0;
        if (full && se.lock) { slidNote = "There's no room there: nothing can cover the password block"; noteTimer.restart(); return; }
        const base = kind.slice(4).replace(":", "-");
        let id = base, n = 2;
        while (draft.some(b => b.id === id)) id = base + "-" + n++;
        const b = { id: id, kind: kind, page: 0, x: full ? 0 : Math.max(0, Math.min(grid.cols - w, spot.x)), y: full ? 0 : Math.max(0, Math.min(grid.rows - h, spot.y)), w: w, h: h, float: full || kind === "scr:guide", items: [], cfg: { rec: B.screenNew(kind.slice(4), se.lock) }, from: null };
        const r = B.makeRoom(draft.concat([b]), id, grid.cols, grid.rows);
        if (!fitsScreen(r.blocks, id)) return;
        change(r.blocks, r.slid.length ? r.slid.map(i => ed.name(r.blocks.find(x => x.id === i))).join(", ") + " slid over" : "");
        picked = id;
    }
    function place(kind, at, cfg) {
        if (scr) { placeScreen(kind, at); return; }
        const t = B.info(kind); if (!t) return;
        const s = t.sizes[0];
        const spot = at ? { page: page, x: at.x, y: at.y } : B.findSpot(draft, s.w, s.h, grid.cols, grid.rows, page, pages);
        const b = { id: B.newId(Date.now(), Math.random()), kind: kind, page: spot.page, x: spot.x, y: spot.y, w: at && at.w ? at.w : s.w, h: at && at.h ? at.h : s.h, float: false, items: [], cfg: cfg || {}, from: null };
        let next = draft.concat([b]), note = "";
        if (at) { const r = B.makeRoom(next, b.id, grid.cols, grid.rows); next = r.blocks; note = r.slid.length ? r.slid.map(id => ed.name(next.find(x => x.id === id))).join(", ") + " slid over" : ""; }
        change(next, note);
        if (spot.page >= pages) pages = spot.page + 1;
        page = spot.page; picked = b.id;
        SettingsNav.toast((cfg && cfg.name || t.name) + (spot.newPage ? " is on a new page" : " is on the desktop"));
    }
    function screenState() { return scr ? { name: se.name, fresh: se.fresh, dirty: dirty, match: se.match, error: se.error, made: !!se.made, blocks: draft.map(b => [b.id, b.x, b.y, b.w, b.h]) } : null; }
    readonly property string saidNow: sayBox.busy ? "…" : sayBox.error || sayBox.did
    function sayText(t) { sayBox.say(t); }
    // Describe it's changes, as one step (Undo takes them all back)
    function applySay(list) {
        let n = 0;
        const r = B.applySay(draft, list, page, pages, grid.cols, grid.rows, () => B.newId(Date.now() + n++, Math.random()));
        if (JSON.stringify(r.blocks) !== JSON.stringify(draft)) {
            change(r.blocks, "");
            pages = Math.max(pages, r.blocks.reduce((m, b) => Math.max(m, b.page + 1), 1));
        }
        if (r.picked && r.blocks.some(b => b.id === r.picked)) picked = r.picked;
        sayBox.did = r.did.length ? r.did.join(" · ") + "." : "Nothing needed changing.";
    }
    // a block your AI made, kept with yours: put where there's room
    function placeMade(b) { mineRead.running = true; place("own", undefined, { id: b.id, name: b.name }); sayBox.did = b.name + " is made and in place."; }
    // the blocks you've made (hearth-layout blocks-mine), for the gallery's Your AI
    property var mine: []
    Process {
        id: mineRead
        command: ScreenLayout.layoutCmd(["blocks-mine"])
        running: true
        stdout: StdioCollector { onStreamFinished: { try { const v = JSON.parse(text.trim() || "[]"); if (Array.isArray(v)) ed.mine = v; } catch (e) {} } }
    }
    function moveBy(dx, dy) {
        if (!cur) return;
        const r = B.moveTo(draft, cur.id, cur.x + dx, cur.y + dy, grid.cols, grid.rows);
        if (!fitsScreen(r.blocks, cur.id)) return;
        change(r.blocks, r.slid.length ? r.slid.map(id => ed.name(r.blocks.find(x => x.id === id))).join(", ") + " slid over" : "");
    }
    function sizeBy(dir) {
        if (!cur) return;
        if (scr) {   // (any size there: a square each way)
            const m = B.minSize(cur.kind), r = B.resize(draft, cur.id, Math.max(m.w, cur.w + dir), Math.max(m.h, cur.h + (cur.h > 2 || dir > 0 && cur.w > 6 ? dir : 0)), grid.cols, grid.rows);
            if (fitsScreen(r.blocks, cur.id)) change(r.blocks, "");
            return;
        }
        const s = B.sizeStep(cur.kind, cur.w, cur.h, dir);
        if (s.last && s.w === cur.w && s.h === cur.h) { SettingsNav.toast(dir < 0 ? "That's the smallest it can be read at" : "That's its biggest size"); return; }
        const r = B.resize(draft, cur.id, s.w, s.h, grid.cols, grid.rows);
        change(r.blocks, "");
    }
    function remove(id) {
        const b = draft.find(x => x.id === id); if (!b) return;
        if (b.kind === "scr:password") { SettingsNav.toast("The password block is always there: it can be moved, sized and styled, never removed"); return; }
        change(draft.filter(x => x.id !== id), "");
        picked = (B.onPage(draft, page)[0] || { id: "" }).id;
        SettingsNav.toast(ed.name(b) + " taken away · Undo brings it back");
    }
    function setOne(id, changes) { change(draft.map(b => b.id === id ? Object.assign({}, b, changes) : b), ""); }
    function act(a) {
        switch (a.act) {
        case "pick": if (cur) { holding = true; heldFrom = { x: cur.x, y: cur.y, page: cur.page }; } else galleryFocus = true; break;
        case "drop": holding = false; heldFrom = null; break;
        case "move": moveBy(a.dx, a.dy); break;
        case "focus": picked = B.nearest(here, picked, a.dx, a.dy); break;
        case "size": sizeBy(a.dir); break;
        case "options": if (cur) optionsOpen = !optionsOpen; break;
        case "gallery": galleryFocus = !galleryFocus; galleryAt = 0; break;
        case "undo": undo(); break;
        case "redo": redo(); break;
        case "remove": if (cur) remove(cur.id); break;
        case "putback":
            if (cur && heldFrom) setOne(cur.id, heldFrom);
            holding = false; heldFrom = null; break;
        case "done":
            if (scr) {   // nothing here is kept but by Keep this (☰): leaving a changed one asks once
                if (!dirty && !se.fresh || leaving.running) putBack();
                else { leaving.restart(); SettingsNav.toast("Not kept yet: Keep this keeps it. Once more leaves it as it was"); }
                break;
            }
            bTwice.running ? (bTwice.stop(), putBack()) : bTwice.start(); break;
        }
    }
    Timer { id: leaving; interval: 3000 }
    Timer { id: bTwice; interval: 450; onTriggered: ed.finish() }   // B: done; twice quickly: put back
    // the controller (hearth-pad sends its buttons here as they are while the editor is open)
    property double viewDown: 0
    Timer { id: viewHold; interval: 600; onTriggered: { ed.viewDown = 0; ed.redo(); } }
    function pad(b, down) {
        if (b === "view" || b === "select" || b === "back") {
            if (down) { viewDown = Date.now(); viewHold.restart(); }
            else if (viewDown) { viewHold.stop(); viewDown = 0; undo(); }
            return;
        }
        if (!down) return;
        if (scr && (b === "menu" || b === "start")) { se.keep(""); return; }
        if (galleryFocus) { galleryPad(b); return; }
        if (optionsOpen) { optionsPad(b); return; }
        const m = { a: "a", b: "b", x: "x", y: "y", lb: "lb", rb: "rb", up: "up", down: "down", left: "left", right: "right" };
        if (m[b]) act(B.keyAction(m[b], holding));
    }

    // ---- the gallery (desk-03's Blocks; hand-3's sheet)
    property string kind: "suggested"
    property string query: ""
    property string sizesOf: "weather"            // the block whose sizes are shown
    // (an app's blocks only where that app lets them go: Files' "Where Files' blocks can go", desk-10)
    // hand-3: a narrow screen's sheet has the handheld's kinds and Suggested (B.handGallery)
    readonly property var kinds: narrow ? B.handKinds() : B.KINDS
    readonly property var list: {
        void BlockStore.rev;
        if (scr) return B.screenGallery(se.lock, query).concat(mine.filter(m => !query || (m.name + " " + (m.asked || "")).toLowerCase().indexOf(query.toLowerCase().trim()) >= 0)
            .map(m => ({ id: "scr:own:" + m.id, name: m.name, line: m.on === false ? "off in Settings › Your desktop" : "made by " + (m.by || "your AI"), icon: "sparkle", kind: "" })));
        const l = (narrow ? B.handGallery(kind, query) : B.gallery(kind, query)).filter(t => t.id !== "own" && (!t.app || B.canGo(t.id, ed.surf, B.goOf(BlockStore.raw, t.app)) !== "no"));
        // the ones you've made, each by its own name
        const q = query.toLowerCase().trim();
        const own = q || kind === "ai" ? mine.filter(m => !q || (m.name + " " + (m.asked || "")).toLowerCase().indexOf(q) >= 0) : [];
        return l.concat(own.map(m => ({ id: "own", name: m.name, line: m.on === false ? "off in Settings › Your desktop" : "made by " + (m.by || "your AI"), icon: "sparkle", kind: "ai", cfg: { id: m.id, name: m.name } })));
    }
    property int galleryAt: 0
    function galleryPad(b) {
        const n = list.length;
        if (b === "left" || b === "up") galleryAt = Math.max(0, galleryAt - (b === "up" ? 2 : 1));
        else if (b === "right" || b === "down") galleryAt = Math.min(n - 1, galleryAt + (b === "down" ? 2 : 1));
        else if (b === "lb" || b === "rb") { const ks = kinds, i = ks.findIndex(k => k.id === kind); kind = ks[(i + (b === "rb" ? 1 : ks.length - 1)) % ks.length].id; galleryAt = 0; }
        else if (b === "a" && list[galleryAt]) { place(list[galleryAt].id, undefined, list[galleryAt].cfg); galleryFocus = false; }
        else if (b === "b" || b === "y") galleryFocus = false;
        if (list[galleryAt]) sizesOf = list[galleryAt].id;
    }
    property int optionsAt: 0
    readonly property var options: {
        const b = cur; if (!b) return [];
        const o = [];
        const t = B.info(b.kind);
        if (scr) return [{ t: "Its look and what it does", run: () => { ed.inspect = true; if (ed.narrow) ed.galleryFocus = true; } }]
            .concat(b.kind === "scr:guide" || se.lock ? [] : [{ t: b.float ? "Make room for it (nothing over it)" : "Let it sit over others", run: () => { const l = ed.draft.map(x => x.id === b.id ? Object.assign({}, x, { float: !b.float }) : x), r = b.float ? B.makeRoom(l, b.id, ed.grid.cols, ed.grid.rows) : { blocks: l }; if (ed.fitsScreen(r.blocks, b.id)) ed.change(r.blocks, ""); } }])
            .concat(b.kind === "scr:password" ? [] : [{ t: "Remove", danger: true, run: () => ed.remove(b.id) }]);
        for (const s of (t ? t.sizes : [])) o.push({ t: B.sizeLabel(b.kind, s.w, s.h), on: s.w === b.w && s.h === b.h, run: () => { const r = B.resize(ed.draft, b.id, s.w, s.h, ed.grid.cols, ed.grid.rows); ed.change(r.blocks, ""); } });
        if (b.kind === "stack") {
            o.push({ t: b.cfg.turns === false ? "Take turns by itself" : "Stop taking turns", run: () => ed.setOne(b.id, { cfg: Object.assign({}, b.cfg, { turns: b.cfg.turns === false }) }) });
            o.push({ t: "Take them out of the stack", run: () => ed.unstack(b.id) });
        }
        o.push({ t: b.float ? "Stay on the grid (others make room)" : "Float (may sit over others)", run: () => ed.setOne(b.id, { float: !b.float }) });
        if (ed.pages > 1) o.push({ t: "Move to page " + ((b.page + 1) % ed.pages + 1), run: () => ed.setOne(b.id, { page: (b.page + 1) % ed.pages }) });
        o.push({ t: "Remove", danger: true, run: () => ed.remove(b.id) });
        return o;
    }
    function optionsPad(b) {
        if (b === "up") optionsAt = Math.max(0, optionsAt - 1);
        else if (b === "down") optionsAt = Math.min(options.length - 1, optionsAt + 1);
        else if (b === "a" && options[optionsAt]) { options[optionsAt].run(); optionsOpen = false; }
        else if (b === "b" || b === "x") optionsOpen = false;
    }
    function unstack(id) {
        const st = draft.find(x => x.id === id); if (!st) return;
        let next = draft.filter(x => x.id !== id);
        for (let i = 0; i < st.items.length; i++) {
            const it = st.items[i], s = B.info(it.kind).sizes[0];
            const spot = i === 0 ? { page: st.page, x: st.x, y: st.y } : B.findSpot(next, s.w, s.h, grid.cols, grid.rows, st.page, pages);
            next = next.concat([{ id: B.newId(Date.now() + i, Math.random()), kind: it.kind, page: spot.page, x: spot.x, y: spot.y, w: i === 0 ? st.w : s.w, h: i === 0 ? st.h : s.h, float: false, items: [], cfg: it.cfg || {}, from: null }]);
        }
        change(next, "");
    }

    // ---- look and size: a wide screen (desk-03) or a narrow one (hand-3: the sheet below); never smaller than readable
    readonly property bool narrow: width < 1600
    readonly property bool tight: scr && !narrow && width < 2200   // a whole-screen layout has more in its top bar
    readonly property real u: narrow ? 1 : Math.min(1.25, width / 1920)
    readonly property int edge: Math.round(28 * u)
    readonly property int barH: Math.round(64 * u)
    readonly property int galW: narrow ? 0 : Math.round(460 * u)
    // hand-3: Y slides the sheet up (the shared motion; Reduce motion: it's just there)
    property real sheetK: galleryFocus ? 1 : 0
    Behavior on sheetK { enabled: !Theme.still; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
    readonly property int sheetH: narrow ? Math.round(height * 0.34 * sheetK) : 0
    readonly property int hintsH: 52
    readonly property rect stageBox: Qt.rect(edge, edge + barH + 14, width - 2 * edge - (narrow ? 0 : galW + edge), height - (edge + barH + 14) - hintsH - 28)   // hand-3: the sheet slides up over the lower blocks, the rest stay their size
    // how far the desktop steps back (never NaN while the window is still 0 × 0: a spring that starts from NaN never lands)
    readonly property real k: width > 0 && height > 0 ? Math.max(0.1, Math.min(stageBox.width / width, stageBox.height / height)) : 0.7
    readonly property real sx: stageBox.x + (stageBox.width - width * k) / 2
    readonly property real sy: stageBox.y + (stageBox.height - height * k) / 2
    function toStage(r) { return Qt.rect(sx + r.x * k, sy + r.y * k, r.w * k, r.h * k); }
    function cellFromStage(px, py) { return B.cellAt((px - sx) / k, (py - sy) / k, grid); }

    // stepping back and lifting (Liquid Glass: a spring; Reduce motion: none)
    property real enter: 0
    property bool settled: false      // the blocks' springs only once it's open (they make room after that)
    NumberAnimation { id: shownAnim; target: ed; property: "enter"; from: 0; to: 1; duration: Theme.still ? 1 : Theme.spring; easing.type: Easing.OutBack; easing.overshoot: 1.1; onFinished: ed.settled = true }

    component Chip: Rectangle {
        id: chip
        property string text: ""
        property bool on: false
        property bool lit: false
        property bool enabled2: true
        property string why: ""
        signal clicked()
        implicitWidth: ct.implicitWidth + 30; implicitHeight: 38
        radius: height / 2
        color: on ? "#ffffff" : lit ? Theme.accent : Qt.rgba(1, 1, 1, ma.containsMouse ? 0.22 : 0.12)
        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.22)
        opacity: enabled2 ? 1 : 0.45
        transform: GelPress { pressed: ma.pressed && chip.enabled2; item: chip }   // Liquid Glass's gel press (shared)
        Text { id: ct; anchors.centerIn: parent; text: chip.text; color: chip.on ? "#1b1b22" : chip.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: chip.on || chip.lit ? Font.DemiBold : Font.Normal }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: chip.enabled2 ? chip.clicked() : SettingsNav.toast(chip.why) }
    }

    // ---- the desktop behind, stepping back
    Rectangle { anchors.fill: parent; color: "#000000"; opacity: 0.18 * ed.enter }
    MouseArea { anchors.fill: parent; onClicked: { ed.optionsOpen = false; ed.galleryFocus = false; } }

    Item {
        id: stage
        x: ed.sx; y: ed.sy
        width: ed.width * ed.k; height: ed.height * ed.k
        scale: 1 + (1 - ed.enter) * 0.12
        Frame { anchors.fill: parent; rad: 34; solid: true }
        // dots on the grid only while something is dragged (desk-04)
        Repeater {
            model: mover.active ? ed.grid.cols * ed.grid.rows : 0
            delegate: Rectangle {
                required property int index
                readonly property var r: B.rect({ x: index % ed.grid.cols, y: Math.floor(index / ed.grid.cols), w: 1, h: 1 }, ed.grid)
                x: (r.x + r.w / 2) * ed.k - 2; y: (r.y + r.h / 2) * ed.k - 2; width: 4; height: 4; radius: 2
                color: Theme.text; opacity: 0.35
            }
        }
        // a whole-screen layout, live, stepped back: the desktop's own drawing (ScreenView.qml), or the lock screen's with
        // its password block (LockBlocks.qml, LockPassword.qml)
        Item {
            visible: ed.scr
            width: ed.width; height: ed.height
            scale: ed.k; transformOrigin: Item.TopLeft
            clip: true
            readonly property var shown: ed.scr ? se.outOf(ed.live) : null
            id: whole
            Loader {
                anchors.fill: parent
                active: ed.surf === "screen" && ed.sized
                source: "ScreenView.qml"
                onLoaded: { item.editing = true; item.preview = Qt.binding(() => whole.shown); }
                onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the desktop couldn't be drawn in the editor (ScreenView.qml)")
            }
            Loader {
                id: lockPic
                anchors.fill: parent
                active: ed.surf === "lock" && ed.sized
                source: "LockBlocks.qml"
                onLoaded: { item.editing = true; item.preview = Qt.binding(() => whole.shown); }
            }
            Loader {
                active: lockPic.status === Loader.Ready && !!lockPic.item && lockPic.item.ready
                source: "LockPassword.qml"
                x: active ? lockPic.item.pwRect.x : 0; y: active ? lockPic.item.pwRect.y : 0
                width: active ? lockPic.item.pwRect.width : 0; height: active ? lockPic.item.pwRect.height : 0
                onLoaded: { item.preview = true; item.retro = Qt.binding(() => !!lockPic.item && lockPic.item.pwRetro); item.st = Qt.binding(() => lockPic.item ? lockPic.item.pwBlock.style : ({})); }
            }
        }
        // the bar, small, where it is on the desktop
        Rectangle {
            visible: DeskState.bottomInset > 0 && !ed.scr
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 10 * ed.k }
            width: Math.min(parent.width * 0.55, 1040 * ed.k); height: Math.max(16, DeskState.bottomInset * ed.k * 0.7); radius: height / 2
            color: Qt.rgba(1, 1, 1, 0.14); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.3)
            Row {
                anchors.centerIn: parent
                spacing: 6 * ed.k + 2
                Rectangle { width: parent.parent.height * 0.7; height: width; radius: width / 2; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
                Rectangle { width: parent.parent.height * 2.2; height: parent.parent.height * 0.62; radius: height / 2; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter
                    Text { anchors.centerIn: parent; text: (Activities.cur ? Activities.cur.name : "Desk") + " ▾"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: Math.max(8, parent.height * 0.5); font.weight: Font.DemiBold } }
                Repeater { model: (DeskState.pins || []).slice(0, 8); delegate: AppIcon { required property var modelData; appId: modelData; size: parent.parent.height * 0.66; anchors.verticalCenter: parent.verticalCenter } }
            }
        }
        // the empty space: drop a block or press here
        Item {
            readonly property var gap: ed.scr ? null : B.biggestGap(ed.draft, ed.grid.cols, ed.grid.rows, ed.page)
            readonly property var r: gap ? B.rect(gap, ed.grid) : null
            visible: !!r && !mover.active
            x: r ? r.x * ed.k : 0; y: r ? r.y * ed.k : 0; width: r ? r.w * ed.k : 0; height: r ? r.h * ed.k : 0
            Rectangle { anchors.fill: parent; radius: 22; color: "transparent"; border.width: 2; border.color: Qt.rgba(1, 1, 1, 0.35) }
            Text { anchors.centerIn: parent; width: parent.width - 20; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: parent.width > 330 ? "+ empty: drop a block or press here" : "+ add a block"; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 16 }
            MouseArea { anchors.fill: parent; onClicked: { if (ed.narrow) ed.galleryFocus = true; else gsearch.forceActiveFocus(); } }
        }
        // where the dragged block will land (dashed)
        Rectangle {
            visible: mover.active && !!mover.target
            readonly property var r: mover.target ? B.rect(mover.target, ed.grid) : null
            x: r ? r.x * ed.k : 0; y: r ? r.y * ed.k : 0; width: r ? r.w * ed.k : 0; height: r ? r.h * ed.k : 0
            radius: 22; color: Qt.rgba(1, 1, 1, 0.08); border.width: 2; border.color: Qt.rgba(1, 1, 1, 0.6)
        }
        // the line it lines up with (pink)
        Repeater {
            model: mover.active && mover.target ? B.alignLines(ed.here, mover.target).xs : []
            delegate: Rectangle { required property int modelData; x: (ed.grid.x0 + modelData * (ed.grid.cell + ed.grid.gap) - ed.grid.gap / 2) * ed.k - 1; y: 0; width: 2; height: stage.height; color: "#ff5c9a"; opacity: 0.9 }
        }

        // the blocks, lifted
        Repeater {
            model: ed.liveKey === "" ? [] : ed.liveKey.split("|")
            delegate: Item {
                id: bv
                required property string modelData
                required property int index
                readonly property var blk: ed.live.find(b => b.id === bv.modelData) || ({ id: bv.modelData, kind: "kept", page: 0, x: 0, y: 0, w: 1, h: 1, cfg: {}, items: [] })
                readonly property var r: B.rect(blk, ed.grid)
                readonly property bool isPicked: ed.picked === blk.id
                readonly property bool dragged: mover.active && mover.bid === blk.id
                readonly property bool sizing: sizer.active && sizer.bid === blk.id
                x: dragged ? mover.at.x - stage.x : r.x * ed.k
                y: dragged ? mover.at.y - stage.y : r.y * ed.k
                width: r.w * ed.k
                height: r.h * ed.k
                opacity: dragged ? 0.92 : 1
                z: dragged ? 10 : blk.kind === "scr:guide" ? (isPicked ? 2 : 0) : sizing || isPicked ? 5 : blk.float ? 3 : 1   // (the guide opens over the screen: under the others here, so they can be picked)
                // the others make room with springs; lift a little and tilt while editing (Reduce motion: still)
                Behavior on x { enabled: ed.settled && !bv.dragged && !Theme.still; SpringAnimation { spring: 3.4; damping: 0.3; epsilon: 0.25 } }
                Behavior on y { enabled: ed.settled && !bv.dragged && !Theme.still; SpringAnimation { spring: 3.4; damping: 0.3; epsilon: 0.25 } }
                rotation: bv.dragged && !Theme.still ? -2 : 0
                // Liquid Glass: blocks merge like liquid: the stack they just became swells and settles on a spring
                // (Reduce motion: nothing moves; it runs only when a stack is made)
                property real swell: 0
                transform: Scale { origin.x: bv.width / 2; origin.y: bv.height / 2; xScale: 1 + 0.07 * bv.swell; yScale: 1 + 0.07 * bv.swell }
                Connections { target: ed; function onMergedChanged() { if (ed.merged !== "" && ed.merged === bv.blk.id && !Theme.still) swellAnim.restart(); } }
                SequentialAnimation {
                    id: swellAnim
                    NumberAnimation { target: bv; property: "swell"; from: 0; to: 1; duration: 130; easing.type: Easing.OutCubic }
                    SpringAnimation { target: bv; property: "swell"; to: 0; spring: 3; damping: 0.22; epsilon: 0.01 }
                }
                Behavior on width { enabled: ed.settled && !Theme.still; NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
                Behavior on height { enabled: ed.settled && !Theme.still; NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
                Behavior on rotation { NumberAnimation { duration: 160 } }
                // desk-04 touch: two fingers pinch it bigger or smaller; it snaps to its own sizes when let go
                PinchHandler {
                    id: pinch
                    target: null
                    onActiveChanged: {
                        if (active) { ed.picked = bv.blk.id; return; }
                        const f = activeScale;
                        if (Math.abs(f - 1) < 0.15) return;
                        const s = B.snapSize(bv.blk.kind, bv.blk.w * f, bv.blk.h * f, false, ed.grid);
                        if (s.w !== bv.blk.w || s.h !== bv.blk.h) { const r = B.resize(ed.draft, bv.blk.id, s.w, s.h, ed.grid.cols, ed.grid.rows); ed.change(r.blocks, ""); }
                        else SettingsNav.toast(f < 1 ? "That's the smallest it can be read at" : "That's its biggest size");
                    }
                }
                Frame { visible: !ed.scr; anchors.fill: parent; rad: 22; lit: bv.isPicked }
                Rectangle {   // a whole-screen layout draws its own blocks (above): here only where each one is
                    visible: ed.scr && !bv.isPicked
                    anchors.fill: parent; radius: 12
                    color: bv.dragged || bodyMa.containsMouse ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : "transparent"
                    border.width: 1; border.color: Qt.rgba(1, 1, 1, bodyMa.containsMouse ? 0.8 : 0.35)
                    Text { visible: bv.blk.kind === "scr:guide"; anchors.centerIn: parent; text: "Guide menu · opens on Home"; color: "white"; font.family: Theme.font; font.pixelSize: 13 }
                }
                Loader {
                    active: !ed.scr
                    anchors.fill: parent
                    clip: true
                    sourceComponent: BlockFace { width: bv.r.w; height: bv.r.h; scale: ed.k; transformOrigin: Item.TopLeft; block: bv.blk; preview: false; enabled: false }   // the real thing, live, stepped back
                }
                Rectangle {   // the ring of the picked one
                    anchors { fill: parent; margins: -4 }
                    radius: 26; color: "transparent"
                    visible: bv.isPicked
                    border.width: 4; border.color: Theme.accent
                }
                // its label above: "Jump back in · Wide 8×2 · right-click: options"
                Rectangle {
                    visible: bv.isPicked
                    anchors { bottom: parent.top; bottomMargin: 10; horizontalCenter: parent.horizontalCenter }
                    width: lbl.implicitWidth + 26; height: 32; radius: 16
                    color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.85)
                    Text { id: lbl; anchors.centerIn: parent; text: ed.name(bv.blk) + " · " + (ed.scr ? bv.blk.w + "×" + bv.blk.h + (ed.narrow ? "" : " · right-click: options") : ed.narrow ? bv.blk.w + "×" + bv.blk.h + " · LB/RB size" : B.sizeLabel(bv.blk.kind, bv.blk.w, bv.blk.h) + " · right-click: options"); color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                    MouseArea { anchors.fill: parent; onClicked: ed.optionsOpen = !ed.optionsOpen }
                }
                // desk-04: its own sizes as chips under it (the one it is ringed), "Any size: hold Alt"
                Row {
                    id: sizeRow
                    visible: bv.isPicked && !ed.scr && !ed.narrow && !bv.dragged && !bv.sizing
                    // under it, from its left edge, never past the grid's sides (run 26: centred, its first chip was cut off)
                    anchors { top: parent.bottom; topMargin: 26 }   // (clear of the bottom edge's grips)
                    x: bv.parent ? Math.max(-bv.x, Math.min(0, bv.parent.width - bv.x - width)) : 0
                    spacing: 6
                    z: 20
                    // on its own backing, so the block under it doesn't show through the words (run 27)
                    Rectangle {
                        width: sizesT.implicitWidth + 18; height: 30; radius: 15
                        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.9)
                        Text { id: sizesT; anchors.centerIn: parent; text: "ITS SIZES"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
                    }
                    Repeater {
                        // smallest first, as the board: Small 2×2, Medium 3×2, Wide 4×2, Large 4×3 (B.sizesInOrder)
                        model: B.sizesInOrder(bv.blk.kind)
                        delegate: Rectangle {
                            id: szChip
                            required property var modelData
                            readonly property bool on: modelData.w === bv.blk.w && modelData.h === bv.blk.h
                            width: szT.implicitWidth + 22; height: 30; radius: 15
                            color: on ? "white" : Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.9)
                            Behavior on color { enabled: !Theme.still; ColorAnimation { duration: Theme.spring / 2; easing.type: Easing.OutCubic } }
                            border.width: on ? 2 : 1; border.color: on ? Theme.accent : Theme.line
                            Accessible.role: Accessible.Button; Accessible.name: szT.text
                            transform: GelPress { pressed: szMa.pressed; item: szChip }
                            Text { id: szT; anchors.centerIn: parent; text: B.sizeLabel(bv.blk.kind, szChip.modelData.w, szChip.modelData.h); color: szChip.on ? "#1b1b22" : Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: szChip.on ? Font.DemiBold : Font.Normal }
                            MouseArea { id: szMa; anchors.fill: parent; onClicked: { if (!szChip.on) { const r = B.resize(ed.draft, bv.blk.id, szChip.modelData.w, szChip.modelData.h, ed.grid.cols, ed.grid.rows); ed.change(r.blocks, ""); } } }
                        }
                    }
                    Rectangle {
                        width: altT.implicitWidth + 22; height: 30; radius: 15
                        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.9); border.width: 1; border.color: Theme.line
                        Text { id: altT; anchors.centerIn: parent; text: "Any size: drag an edge"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    }
                }
                // body: press to pick, drag to move (drop on another block: a stack)
                MouseArea {
                    id: bodyMa
                    anchors.fill: parent
                    hoverEnabled: ed.scr
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: mover.active ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    onClicked: m => { if (m.button === Qt.RightButton) ed.optionsOpen = true; else if (ed.scr && !mover.moved) ed.inspect = true; }
                    onPressed: m => { ed.picked = bv.blk.id; ed.optionsOpen = false; if (m.button === Qt.LeftButton) mover.begin(bv.blk, mapToItem(null, m.x, m.y), Qt.point(m.x, m.y)); }
                    onPositionChanged: m => mover.update(mapToItem(null, m.x, m.y))
                    onReleased: mover.end()
                    onCanceled: mover.cancel()
                }
                // − takes it away (Undo brings it back)
                Rectangle {
                    visible: !ed.scr || bv.isPicked && bv.blk.kind !== "scr:password"
                    x: -14; y: -14; width: 34; height: 34; radius: 17
                    color: "#f2f2f5"; border.width: 1; border.color: "#00000030"
                    Rectangle { anchors.centerIn: parent; width: 14; height: 3; radius: 1.5; color: "#1b1b22" }
                    MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: ed.remove(bv.blk.id) }
                }
                // grips on every side and corner, 40 px for a finger: the whole length of each side, and the corners over
                // them (the picked one's; the corner grip always shows). Always here, only shown and pressed when they
                // count, so picking a block never takes the grip out from under the press.
                Repeater {
                    model: [[0, -1], [1, 0], [0, 1], [-1, 0], [1, -1], [1, 1], [-1, 1]]   // (the fourth corner is the −'s)
                    delegate: Item {
                        id: grip
                        required property var modelData
                        readonly property bool side: modelData[0] === 0 || modelData[1] === 0
                        readonly property bool corner: modelData[0] === 1 && modelData[1] === 1
                        visible: bv.isPicked || corner && !ed.scr
                        z: side ? 25 : 30
                        width: modelData[0] === 0 ? Math.max(20, bv.width - 40) : 40
                        height: modelData[1] === 0 ? Math.max(20, bv.height - 40) : 40
                        x: modelData[0] === 0 ? (bv.width - width) / 2 : (modelData[0] + 1) / 2 * bv.width - (modelData[0] < 0 ? 26 : 14)
                        y: modelData[1] === 0 ? (bv.height - height) / 2 : (modelData[1] + 1) / 2 * bv.height - (modelData[1] < 0 ? 26 : 14)
                        Rectangle {
                            x: grip.modelData[0] === 0 ? (grip.width - width) / 2 : (grip.modelData[0] < 0 ? 26 : 14) - width / 2
                            y: grip.modelData[1] === 0 ? (grip.height - height) / 2 : (grip.modelData[1] < 0 ? 26 : 14) - height / 2
                            width: grip.corner ? 34 : grip.modelData[0] === 0 ? Math.min(44, bv.width / 3) : grip.modelData[1] === 0 ? 10 : 18
                            height: grip.corner ? 34 : grip.modelData[1] === 0 ? Math.min(44, bv.height / 3) : grip.modelData[0] === 0 ? 10 : 18
                            radius: Math.min(width, height) / 2
                            color: gripMa.containsMouse || gripMa.pressed ? Theme.accent : "#ffffff"; border.width: 1; border.color: "#00000030"
                            Text { visible: grip.corner; anchors.centerIn: parent; text: "⤡"; color: "#1b1b22"; font.pixelSize: 16 }
                        }
                        MouseArea {
                            id: gripMa
                            anchors.fill: parent
                            hoverEnabled: true
                            preventStealing: true
                            cursorShape: grip.modelData[0] === 0 ? Qt.SizeVerCursor : grip.modelData[1] === 0 ? Qt.SizeHorCursor : grip.modelData[0] === grip.modelData[1] ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
                            onPressed: m => { ed.picked = bv.blk.id; sizer.begin(bv.blk, grip.modelData, mapToItem(null, m.x, m.y)); }
                            onPositionChanged: m => { if (pressed) sizer.update(mapToItem(null, m.x, m.y)); }
                            onReleased: sizer.end()
                            onCanceled: sizer.cancel()
                        }
                    }
                }
            }
        }
        // "Others make room: nothing lands on top of another block" / what slid over
        Rectangle {
            visible: (mover.active && (mover.slid.length > 0 || mover.onto !== "")) || sizer.active || ed.slidNote !== ""
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 18 }
            width: noteT.implicitWidth + 30; height: 40; radius: 12
            color: "#000000c0"
            Text { id: noteT; anchors.centerIn: parent; textFormat: Text.StyledText; text: sizer.active ? "<b>" + sizer.now + "</b>" + (sizer.small ? " · that's the smallest it can be read at" : "")
                : mover.active && mover.onto !== "" ? "<b>Let go to stack them</b>: they take turns in one place"
                : mover.active ? "<b>Others make room</b>: nothing lands on top of another block" : ed.slidNote; color: "white"; font.family: Theme.font; font.pixelSize: 15 }
        }
    }

    // moving a block (or one dragged in from the gallery): the others make room as it goes, and it lands where it shows
    QtObject {
        id: mover
        property bool active: false
        property string bid: ""
        property string kind: ""                      // from the gallery: a new block of this kind
        property var cfg: ({})                        // and what it's set to (one of your own: which)
        property var size: null                       // and its size, when one was picked
        property point at: Qt.point(0, 0)             // its top-left, in the window
        property point grab: Qt.point(0, 0)
        property var target: null
        property string onto: ""                      // over another's middle: letting go stacks them
        property var slid: []
        property var before: null
        property bool moved: false
        function begin(b, p, g) { bid = b ? b.id : ""; if (b) { kind = ""; cfg = {}; size = null; } grab = g; at = Qt.point(p.x - g.x, p.y - g.y); target = null; onto = ""; slid = []; moved = false; before = p; }
        function take(k, c, sz, p) { kind = k; cfg = c || {}; size = sz || null; begin(null, p, Qt.point(10, 10)); }
        function update(p) {
            if (before === null) return;
            if (!moved && Math.abs(p.x - before.x) + Math.abs(p.y - before.y) < 6) return;
            moved = true; active = true;
            at = Qt.point(p.x - grab.x, p.y - grab.y);
            const b = bid ? ed.draft.find(x => x.id === bid) : null;
            const s = b ? { w: b.w, h: b.h } : size || B.info(kind).sizes[0];
            const step = (ed.grid.cell + ed.grid.gap), stepY = (ed.grid.cellH || ed.grid.cell) + ed.grid.gap;
            // the square its corner is nearest to
            const cx = Math.round(((at.x - ed.sx) / ed.k - ed.grid.x0) / step), cy = Math.round(((at.y - ed.sy) / ed.k - ed.grid.y0) / stepY);
            const st = b && !ed.scr ? B.stackOn(ed.draft, ed.page, ((p.x - ed.sx) / ed.k - ed.grid.x0) / step, ((p.y - ed.sy) / ed.k - ed.grid.y0) / step, bid) : null;
            onto = st ? st.id : "";
            if (st) { target = { id: bid, page: ed.page, x: st.x, y: st.y, w: st.w, h: st.h }; slid = []; ed.preview = null; return; }
            // (a new one only once it's over the desktop)
            if (!b && at.x > ed.sx + ed.width * ed.k) { target = null; slid = []; ed.preview = null; return; }
            target = { id: bid || "new", page: ed.page, x: Math.max(0, Math.min(cx, ed.grid.cols - s.w)), y: Math.max(0, Math.min(cy, ed.grid.rows - s.h)), w: Math.min(s.w, ed.grid.cols), h: Math.min(s.h, ed.grid.rows) };
            const tmp = (bid ? ed.draft.map(x => x.id === bid ? Object.assign({}, x, { x: target.x, y: target.y, page: ed.page }) : x) : ed.draft.concat([Object.assign({ kind: kind, float: false, items: [], cfg: cfg }, target)]));
            const r = B.makeRoom(tmp, target.id, ed.grid.cols, ed.grid.rows);
            if (!ed.fitsScreen(r.blocks, target.id)) { target = null; slid = []; ed.preview = null; return; }
            slid = r.slid;
            ed.preview = r.blocks;
        }
        function clear() { active = false; before = null; target = null; onto = ""; slid = []; ed.preview = null; }
        function cancel() { clear(); }
        function end() {
            if (!active) { clear(); return; }
            const t = target, on = onto, next = ed.preview, went = slid;
            clear();
            if (!t) return;
            if (on && bid) {
                const st = B.makeStack(ed.draft, on, bid, B.newId(Date.now(), Math.random()));
                if (st) { ed.change(st, "Made a stack: they take turns"); ed.picked = st[st.length - 1].id; ed.merged = ""; ed.merged = ed.picked; return; }
            }
            if (bid) {
                if (next) ed.change(next, went.length ? went.map(i => ed.name(next.find(x => x.id === i))).join(", ") + " slid over" : "");
            } else if (kind) ed.place(kind, t, cfg);
        }
    }
    // sizing from any side or corner: the edge follows the pointer square by square, the others make room as it goes
    QtObject {
        id: sizer
        property bool active: false
        property string bid: ""
        property var side: [1, 1]
        property point p0: Qt.point(0, 0)
        property string now: ""
        property bool small: false
        property var got: null
        function begin(b, s, p) { bid = b.id; side = s; p0 = p; got = null; small = false; now = B.sizeLabel(b.kind, b.w, b.h); active = true; }
        function update(p) {
            if (!active) return;
            const step = (ed.grid.cell + ed.grid.gap) * ed.k, stepY = ((ed.grid.cellH || ed.grid.cell) + ed.grid.gap) * ed.k;
            const r = B.dragSize(ed.draft, bid, side, (p.x - p0.x) / step, (p.y - p0.y) / stepY, ed.grid.cols, ed.grid.rows);
            if (!r.block || !ed.fitsScreen(r.blocks, bid)) return;
            got = r; small = r.small;
            now = B.sizeLabel(r.block.kind, r.block.w, r.block.h);
            ed.preview = r.blocks;
        }
        function cancel() { active = false; got = null; ed.preview = null; }
        function end() {
            if (!active) return;
            const r = got, was = ed.draft.find(x => x.id === bid);
            cancel();
            if (!r || !was || (r.block.w === was.w && r.block.h === was.h)) return;
            ed.change(r.blocks, r.slid.length ? r.slid.map(i => ed.name(r.blocks.find(x => x.id === i))).join(", ") + " slid over" : "");
        }
    }

    // ---- the top bar: what you're editing, the room, the page, Undo, Redo, the grid, Done
    Item {
        id: top
        x: ed.edge; y: ed.edge
        width: ed.stageBox.width; height: ed.barH
        opacity: ed.enter
        Frame { anchors.fill: parent; rad: height / 2 }
        Flickable {
            anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
            contentWidth: topRow.implicitWidth; clip: true
            flickableDirection: Flickable.HorizontalFlick
            RowLayout {
                id: topRow
                height: parent.height
                spacing: 10
                Rectangle {
                    implicitWidth: tabs.implicitWidth + 12; implicitHeight: 48; radius: 24; color: Qt.rgba(1, 1, 1, 0.08)
                    Row {
                        id: tabs; anchors.centerIn: parent; spacing: 4
                        Repeater {
                            // (no Game Mode here since Dec 22: that page belongs to Hearth's older Game Mode, and Game
                            // Mode is Steam's now, so what you made there never showed anywhere)
                            // hand-3: a narrow screen shows the board's four (Today and an app's page open the
                            // editor from their own ✎ Edit and Edit Home, so nothing is out of reach)
                            model: [{ id: "desktop", t: "Desktop" }, { id: "bardock", t: ed.narrow ? "Bar" : "Bar & dock" }, { id: "lock", t: ed.narrow ? "Lock" : "Lock screen" }].concat(ed.narrow ? [] : [{ id: "quick", t: "Quick settings" }]).concat(ed.surf.indexOf("gamemode.") === 0 ? [{ id: ed.surf, t: "Game Mode" }] : [])
                                .concat(ed.narrow && ed.surf !== "today" && ed.surf.indexOf("app.") !== 0 ? [] : [{ id: "today", t: "Today" }, { id: "app", t: "An app ▾" }])
                            delegate: Chip {
                                required property var modelData
                                text: modelData.t
                                on: modelData.id === ed.surf || (modelData.id === "desktop" && ed.surf === "screen") || (modelData.id === "app" && ed.surf.indexOf("app.") === 0)
                                onClicked: ed.openTab(modelData.id)
                            }
                        }
                    }
                }
                Chip { visible: ed.surf !== "screen"; lit: true; text: (ed.narrow || ed.scr ? "" : "Room: ") + (ed.room === "*" ? "Every room" : (Activities.list.find(a => a.id === ed.room) || { name: "Desk" }).name) + " ▾"; onClicked: ed.menu = ed.menu === "room" ? "" : "room" }
                Chip { visible: ed.surf === "desktop" && (!ed.narrow || ed.pages > 1); text: "Page " + (ed.page + 1) + " of " + ed.pages + " · +"; onClicked: { ed.pages = Math.min(9, ed.pages + 1); ed.page = ed.pages - 1; } }
                Item { Layout.fillWidth: true; implicitWidth: 10 }
                Chip { text: ed.tight ? "↶" : "↶ " + (ed.narrow ? "View" : "Undo"); enabled2: ed.hist.past.length > 0; why: "Nothing to undo yet"; onClicked: ed.undo() }
                Chip { visible: !ed.narrow; text: ed.tight ? "↷" : "↷ Redo"; enabled2: ed.hist.future.length > 0; why: "Nothing to redo"; onClicked: ed.redo() }
                Chip { visible: ed.scr; text: ed.narrow ? "Try it" : se.lock ? "Try it (locks for real)" : "Try it full screen"; onClicked: se.tryIt() }
                Chip { visible: ed.surf === "screen" && !ed.narrow; text: "Share it"; onClicked: se.share() }
                Chip { visible: ed.scr; text: "Cancel"; onClicked: ed.putBack() }
                Chip { visible: !ed.narrow && !ed.scr; text: "▦ Grid: " + ed.density + " ▾"; onClicked: ed.density = ed.density === "snug" ? "roomy" : "snug" }
                Chip { on: true; text: ed.scr ? "Keep this" : ed.narrow ? "Done · B" : "Done"; color: Theme.accent; onClicked: ed.finish() }
            }
        }
    }
    property string menu: ""
    function openTab(id) {
        // Bar & dock: the bar and dock editor over the real bar (BarDockEdit.qml, desk-09)
        if (id === "bardock") { if (scr && dirty) { se.keep("bardock"); return; } if (scr) close(); else finish(); Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "bardock", "open"]); return; }
        // Quick settings: edited on their own sheet, the same way (QuickAccess.qml)
        if (id === "quick") { if (scr && dirty) { se.keep("quick"); return; } if (scr) close(); else finish(); Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "quick", "edit"]); return; }
        if (id === "app") { menu = menu === "app" ? "" : "app"; return; }
        if (id === "desktop" && ScreenLayout.on && !ScreenLayout.failed) id = "screen";   // the desktop you're on is a whole-screen one
        if (id === surf) return;
        if (scr) { if (dirty) se.keep(id); else goTo(id); return; }
        if (dirty) BlockStore.keep(room, surf, draft, { pages: pages, density: density });
        goTo(id);
    }
    function goTo(id) { if (id === "bardock" || id === "quick") { close(); Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", id === "quick" ? "quick" : "bardock", id === "quick" ? "edit" : "open"]); } else { inspect = false; surf = id; } }
    // the room and app lists
    Rectangle {
        visible: ed.menu !== ""
        x: ed.edge + 300; y: ed.edge + ed.barH + 6
        width: 300; height: menuCol.implicitHeight + 20; radius: 18
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.96); border.width: 1; border.color: Theme.line
        Column {
            id: menuCol
            x: 10; y: 10; width: parent.width - 20
            Repeater {
                model: ed.menu === "room" ? Activities.list.map(a => ({ t: a.name, id: a.id })) : ed.appSurfaces()
                delegate: Rectangle {
                    required property var modelData
                    width: menuCol.width; height: 40; radius: 10
                    color: ma2.containsMouse ? Qt.rgba(1, 1, 1, 0.12) : "transparent"
                    Text { anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter } text: modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                    MouseArea { id: ma2; anchors.fill: parent; hoverEnabled: true; onClicked: { if (ed.menu === "room") { if (ed.scr && ed.dirty) SettingsNav.toast("Keep this lock screen or cancel it first, then pick the room"); else { if (ed.dirty) BlockStore.keep(ed.room, ed.surf, ed.draft, { pages: ed.pages, density: ed.density }); ed.room = modelData.id; } } else if (modelData.id) ed.openTab(modelData.id); ed.menu = ""; } }
                }
            }
        }
    }
    function appSurfaces() {
        void BlockStore.rev;
        const l = [];
        for (const r in BlockStore.parsed.rooms) for (const s in BlockStore.parsed.rooms[r]) if (s.indexOf("app.") === 0 && !l.some(x => x.id === s)) l.push({ id: s, t: s.slice(4).replace(/^hearth-/, "").replace(".", " · ") });
        return l.length ? l : [{ id: "", t: "No app has blocks yet (Hearth Files' Home comes first)" }];
    }

    // ---- the blocks gallery (desk-03, right; hand-3, a sheet below)
    Item {
        id: gallery
        visible: !ed.narrow || ed.sheetK > 0
        x: ed.narrow ? ed.edge : ed.width - ed.galW - ed.edge
        y: ed.narrow ? ed.height - ed.hintsH - 28 - ed.sheetH : ed.edge
        width: ed.narrow ? ed.width - 2 * ed.edge : ed.galW
        height: ed.narrow ? ed.sheetH : ed.height - 2 * ed.edge - ed.hintsH - 28
        opacity: ed.enter
        Frame { anchors.fill: parent; rad: 34; solid: true }
        Flickable {
            anchors { fill: parent; margins: 22 }
            contentHeight: gcol.implicitHeight
            clip: true
            ColumnLayout {
                id: gcol
                width: parent.width
                spacing: 14
                RowLayout {
                    Layout.fillWidth: true
                    Text { visible: !ed.scr; text: "Blocks"; color: Theme.text; font.family: Theme.font; font.pixelSize: 26; font.weight: Font.Bold }
                    Chip { visible: ed.scr; text: "Blocks"; on: !ed.inspect; onClicked: ed.inspect = false }
                    Chip { visible: ed.scr; text: "This block"; on: ed.inspect; onClicked: ed.inspect = true }
                    Item { Layout.fillWidth: true }
                    Text { Layout.maximumWidth: 190; elide: Text.ElideRight; text: ed.scr ? "“" + se.name + "”" : ed.narrow ? "LB/RB: kinds · stick: scroll · A: add" : "drag one in, or press it"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                }
                // Describe it: a change to what's here, or "✨ Describe a block that isn't here" and your AI makes it, boxed in
                SayBox {
                    id: sayBox
                    onEscaped: keys.forceActiveFocus()
                    Layout.fillWidth: true
                    hint: ed.surf === "lock" ? "“put the weather under the clock and hide my notifications”" : ed.scr ? "“make the hero tile bigger and add my printer's camera in the corner”" : "“the weather top right and a bigger clock” · or a block that isn't here: “a countdown to Christmas”"
                    // a whole screen is changed whole (its background and look too), or made from a sketch
                    asker: ed.scr ? t => se.ask(t) : null
                    sketches: ed.surf === "screen"; sketch: se.sketch
                    onSketchAsked: se.pickSketch()
                    onAnswered: r => sayBox.did = se.answer(r)
                    context: () => B.sayContext(ed.surf === "today" ? "the Today sheet" : ed.surf === "desktop" ? "your desktop" : "this page", ed.draft, ed.page, ed.grid.cols, ed.grid.rows)
                    onChanges: list => ed.applySay(list)
                    onMade: b => ed.placeMade(b)
                }
                Text { visible: ed.scr && se.error !== ""; Layout.fillWidth: true; wrapMode: Text.Wrap; text: se.error; color: Theme.danger; font.family: Theme.font; font.pixelSize: 14 }
                Loader {   // everything about the picked block (its own file: a problem there only loses this side)
                    active: ed.scr && ed.inspect
                    visible: active
                    Layout.fillWidth: true
                    Component.onCompleted: setSource("BlockInspect.qml", { ed: ed, se: se })
                    onStatusChanged: if (status === Loader.Error) { console.warn("Mantel: This block (BlockInspect.qml) couldn't load"); ed.inspect = false; }
                }
                Rectangle {
                    visible: !ed.narrow && !(ed.scr && ed.inspect)
                    Layout.fillWidth: true; implicitHeight: 48; radius: 24
                    color: Qt.rgba(1, 1, 1, 0.14); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.3)
                    Icon { id: sico; anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter } name: "search"; size: 18; color: Theme.muted }
                    TextInput {
                        id: gsearch
                        anchors { left: sico.right; leftMargin: 10; right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                        color: Theme.text; font.family: Theme.font; font.pixelSize: 16
                        onTextChanged: ed.query = text
                        Keys.onEscapePressed: { text = ""; keys.forceActiveFocus(); }
                        Text { visible: !parent.text; text: "Find a block: weather, a folder, a PC…"; color: Theme.muted; font: parent.font }
                    }
                }
                Flow {
                    visible: !ed.scr
                    Layout.fillWidth: true
                    spacing: 8
                    Repeater {
                        model: ed.kinds
                        delegate: Chip { required property var modelData; text: modelData.name; on: ed.kind === modelData.id && !ed.query; onClicked: { ed.kind = modelData.id; gsearch.text = ""; } }
                    }
                }
                // its sizes, drawn live (desk-03: WEATHER · PICK A SIZE)
                Text { visible: !ed.narrow && !ed.scr; text: (B.info(ed.sizesOf) || { name: "" }).name.toUpperCase() + " · PICK A SIZE"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
                Row {
                    visible: !ed.narrow && !ed.scr
                    spacing: 12
                    Repeater {
                        model: ed.scr ? [] : (B.info(ed.sizesOf) || { sizes: [] }).sizes.filter(s => s.w <= 4 && s.h <= 3).slice(0, 3)
                        delegate: Column {
                            required property var modelData
                            required property int index
                            spacing: 6
                            readonly property real cell: 52
                            Item {
                                width: modelData.w * parent.cell + (modelData.w - 1) * 6; height: modelData.h * parent.cell + (modelData.h - 1) * 6
                                Frame { anchors.fill: parent; rad: 18; lit: index === 1 }
                                Item { anchors.fill: parent; clip: true
                                    BlockFace { width: parent.width / 0.55; height: parent.height / 0.55; scale: 0.55; transformOrigin: Item.TopLeft; preview: true; block: ({ id: "g", kind: ed.sizesOf, w: modelData.w, h: modelData.h, cfg: {} }) } }
                                MouseArea {
                                    anchors.fill: parent
                                    property bool hand: false   // (a finger scrolls the list; a mouse drags a block in)
                                    preventStealing: !hand
                                    onPressed: m => { hand = m.source !== Qt.MouseEventNotSynthesized; mover.take(ed.sizesOf, {}, { w: modelData.w, h: modelData.h }, mapToItem(null, m.x, m.y)); }
                                    onCanceled: mover.cancel()
                                    onPositionChanged: m => mover.update(mapToItem(null, m.x, m.y))
                                    onReleased: { if (mover.active) mover.end(); else { const s = B.findSpot(ed.draft, modelData.w, modelData.h, ed.grid.cols, ed.grid.rows, ed.page, ed.pages); ed.place(ed.sizesOf, { x: s.x, y: s.y, w: modelData.w, h: modelData.h }); } }
                                }
                            }
                            Text { anchors.horizontalCenter: parent.horizontalCenter; text: B.sizeLabel(ed.sizesOf, modelData.w, modelData.h).replace("×", "×"); color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                        }
                    }
                }
                Text { visible: !ed.narrow && !(ed.scr && ed.inspect); text: ed.query ? "FOUND" : se.lock ? "DRAG ONTO YOUR LOCK SCREEN" : ed.scr ? "DRAG ONTO THE SCREEN" : "MORE FOR YOU"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
                Text { visible: ed.list.length === 0 && !(ed.scr && ed.inspect); text: ed.kind === "ai" && !ed.query ? "Blocks you make show here. Say what one should show in Describe it, above." : "No block like that yet. Say what it should show in Describe it, above, and your AI makes it."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.Wrap; Layout.fillWidth: true }
                GridLayout {
                    visible: !(ed.scr && ed.inspect)
                    Layout.fillWidth: true
                    columns: ed.narrow ? 6 : 2
                    columnSpacing: 12; rowSpacing: 12
                    Repeater {
                        model: ed.list
                        delegate: Rectangle {
                            id: gcard
                            required property var modelData
                            required property int index
                            readonly property bool foc: ed.galleryFocus && ed.galleryAt === index
                            Layout.fillWidth: true
                            implicitHeight: ed.narrow ? Math.max(96, Math.min(150, Math.round(ed.height * 0.34) - 140)) : 60   // the whole card shows in the sheet
                            radius: ed.narrow ? 22 : 18
                            color: foc ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.55) : Qt.rgba(1, 1, 1, gma.containsMouse ? 0.2 : 0.12)
                            border.width: foc ? 4 : 1; border.color: foc ? "#ffffff" : Qt.rgba(1, 1, 1, 0.25)
                            transform: GelPress { pressed: gma.pressed; item: gcard }
                            GridLayout {
                                anchors { fill: parent; margins: 14 }
                                columns: ed.narrow ? 1 : 2
                                Icon { name: modelData.icon; size: ed.narrow ? 36 : 24; color: Theme.text }
                                Column {
                                    Layout.fillWidth: true
                                    Text { width: parent.width; text: modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold; elide: Text.ElideRight }
                                    Text { width: parent.width; text: ed.narrow ? B.handLine(modelData) : modelData.line; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; elide: Text.ElideRight }
                                }
                            }
                            MouseArea {
                                id: gma
                                anchors.fill: parent; hoverEnabled: true
                                onEntered: if (!ed.scr) ed.sizesOf = modelData.id
                                property bool hand: false
                                preventStealing: !hand
                                onPressed: m => { hand = m.source !== Qt.MouseEventNotSynthesized; if (!ed.scr) ed.sizesOf = modelData.id; mover.take(modelData.id, modelData.cfg || {}, null, mapToItem(null, m.x, m.y)); }
                                onCanceled: mover.cancel()
                                onPositionChanged: m => mover.update(mapToItem(null, m.x, m.y))
                                onReleased: { if (mover.active) mover.end(); else ed.place(modelData.id, undefined, modelData.cfg); }
                            }
                        }
                    }
                }
                // the lock screen: what's always there, and the one that goes with your desktop
                ColumnLayout {
                    visible: se.lock && !ed.inspect
                    Layout.fillWidth: true
                    spacing: 9
                    Text { text: "ALWAYS THERE"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
                    Chip { text: "Password and fingerprint"; onClicked: { const p = ed.draft.find(b => b.kind === "scr:password"); if (p) { ed.picked = p.id; ed.inspect = true; } } }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "It can be moved, sized and styled, never removed or covered. Unlocking is Hearth's own, whatever the look."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    Text { text: "MATCH YOUR DESKTOP"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
                    Chip { text: "Same as " + se.deskName; lit: se.match; onClicked: se.matchDesktop() }
                }
                Text { visible: ed.surf === "screen" && !ed.inspect; Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "A block that isn't here: say what it should show in Describe it, above, and your AI makes it."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                RowLayout {
                    visible: !ed.narrow && !(ed.scr && ed.inspect)
                    Layout.fillWidth: true
                    // Made by people: where they come from is the owner's to decide; until then it's dimmed and
                    // says why (red flag 17), never pointing somewhere else
                    Text { text: "Made by people ›"; color: Theme.muted; opacity: 0.6; font.family: Theme.font; font.pixelSize: 14
                           Accessible.role: Accessible.Button; Accessible.name: "Made by people: blocks made by other people are coming later"
                           MouseArea { anchors.fill: parent; cursorShape: Qt.ForbiddenCursor; onClicked: SettingsNav.toast("Blocks made by other people are coming later") } }
                    Item { Layout.fillWidth: true }
                    Text { visible: !ed.scr; text: "From your apps ›"; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 14; MouseArea { anchors.fill: parent; onClicked: { gsearch.text = ""; ed.kind = "apps"; } } }
                }
            }
        }
    }

    // ---- a block your AI just made for this screen
    Loader {
        id: madeCard
        active: ed.scr && se.made !== null
        x: ed.edge; y: ed.edge + ed.barH + 14; z: 30
        width: ed.stageBox.width; height: ed.stageBox.height
        source: "MadeCard.qml"
        onLoaded: item.made = Qt.binding(() => se.made)
        onStatusChanged: if (status === Loader.Error) { console.warn("Mantel: the new block's card (MadeCard.qml) couldn't load; the block is in place"); se.made = null; }
        Connections {
            target: madeCard.item
            ignoreUnknownSignals: true
            function onKept() { se.made = null; ed.refreshMine(); }
            function onChangeIt(words) { se.made = null; sayBox.type(words); }
            function onAgain(words) { se.unmake(); sayBox.say(words); }
            function onUndone() { se.unmake(); }
            function onShared() { se.send({ format: 1, part: "screen", asked: se.made.asked, needs: ["A block made by your AI: " + se.made.block.name], sketch: false, hearth: "", app: "Mantel", kept: true }); }
            function onAnswered() { se.made = Object.assign({}, se.made, { asks: null }); }
        }
    }

    // ---- its options (X): sizes, stack, float, page, remove
    Rectangle {
        visible: ed.optionsOpen && !!ed.cur
        readonly property var r: ed.cur ? ed.toStage(B.rect(ed.cur, ed.grid)) : Qt.rect(0, 0, 0, 0)
        x: Math.min(ed.width - width - 20, r.x + r.width + 14); y: Math.max(20, Math.min(ed.height - height - 80, r.y))
        width: 320; height: optCol.implicitHeight + 20; radius: 20
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.97); border.width: 1; border.color: Theme.line
        Column {
            id: optCol
            x: 10; y: 10; width: parent.width - 20
            Repeater {
                model: ed.options
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    width: optCol.width; height: 40; radius: 10
                    color: ed.optionsAt === index || oma.containsMouse ? Qt.rgba(1, 1, 1, 0.12) : "transparent"
                    Text { anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter } text: (modelData.on ? "✓ " : "") + modelData.t; color: modelData.danger ? Theme.danger : Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                    MouseArea { id: oma; anchors.fill: parent; hoverEnabled: true; onClicked: { modelData.run(); ed.optionsOpen = false; } }
                }
            }
        }
    }

    // ---- the hints along the bottom (controller, as the boards)
    Item {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 }
        width: hints.implicitWidth + 40; height: ed.hintsH
        opacity: ed.enter
        Frame { anchors.fill: parent; rad: height / 2 }
        Row {
            id: hints
            anchors.centerIn: parent
            spacing: 22
            Repeater {
                model: ed.narrow ? [["A", "#3fbf6a", "add / put down"], ["✥", "#ffffff", "move"], ["LB RB", "#ffffff", "size"], ["X", "#3b82f6", "options"], ["Y", "#f2c14e", "blocks"]].concat(ed.scr ? [["☰", "#ffffff", "keep"], ["B", "#e5484d", "leave"]] : [["B", "#e5484d", "done"]])
                    : [["A", "#3fbf6a", "pick up / put down"], ["✥", "#ffffff", "move a square"], ["LB RB", "#ffffff", "smaller / bigger"], ["X", "#3b82f6", "its options"], ["Y", "#f2c14e", "blocks"], ["View", "#ffffff", "undo"]].concat(ed.scr ? [["☰", "#ffffff", "keep this"], ["B", "#e5484d", "leave"]] : [["B", "#e5484d", "done"]])
                delegate: Row {
                    required property var modelData
                    spacing: 8
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(28, kt.implicitWidth + 14); height: 28; radius: 14; color: modelData[1]
                        Text { id: kt; anchors.centerIn: parent; text: modelData[0]; color: modelData[1] === "#ffffff" ? "#1b1b22" : "white"; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Bold }
                    }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData[2]; color: Theme.text; font.family: Theme.font; font.pixelSize: 16 }
                }
            }
        }
    }

    // ---- keyboard (and a controller that types keys)
    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: e => {
            const shift = (e.modifiers & Qt.ShiftModifier) !== 0, ctrl = (e.modifiers & Qt.ControlModifier) !== 0;
            const name = { [Qt.Key_Up]: "up", [Qt.Key_Down]: "down", [Qt.Key_Left]: "left", [Qt.Key_Right]: "right", [Qt.Key_Return]: "enter", [Qt.Key_Enter]: "enter",
                           [Qt.Key_Space]: "space", [Qt.Key_Escape]: "escape", [Qt.Key_Delete]: "delete", [Qt.Key_Backspace]: "backspace", [Qt.Key_Menu]: "menu-key",
                           [Qt.Key_Z]: "z", [Qt.Key_Y]: "y-key", [Qt.Key_Tab]: "rb", [Qt.Key_Backtab]: "lb" }[e.key];
            if (!name) return;
            if (name === "escape" && (mover.active || sizer.active)) { mover.cancel(); sizer.cancel(); e.accepted = true; return; }   // back where it was
            if (ed.galleryFocus) ed.galleryPad({ up: "up", down: "down", left: "left", right: "right", enter: "a", space: "a", escape: "b" }[name] || "");
            else if (ed.optionsOpen) ed.optionsPad({ up: "up", down: "down", enter: "a", space: "a", escape: "b", "menu-key": "x" }[name] || "");
            else ed.act(B.keyAction(name, ed.holding, { shift: shift, ctrl: ctrl }));
            e.accepted = true;
        }
    }
}
