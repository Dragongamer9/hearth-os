pragma Singleton

// The one block system's store (the Mantel overhaul; blocks.js has the format and the rules, docs/BLOCKS.md):
// ~/.config/nimbus/blocks.json, one key per block per room and surface. Red flag 9: only what you changed is merged in
// (SettingsWriter → hearth_settings_io: locked, atomic, a .bak kept), a file that can't be read is put back from its
// .bak and never written over with defaults, and nothing here changes by itself.
// At the start of each session the one-time move runs (hearth_blocks_move.py: the 1.14 widgets, Build anything's
// screen, the lock screen, the bar, Game Mode's and the apps' blocks; the old files are kept and never changed). Until
// it has run, and if it couldn't read widgets.json, the 1.14 widgets go on drawing the desktop as before
// (ownsDesktop false), so nothing is ever missing.
import QtQuick
import Quickshell
import Quickshell.Io
import "blocks.js" as B

Singleton {
    id: st
    readonly property string path: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/blocks.json"
    property var raw: ({})
    property var parsed: B.parse({})
    property int rev: 0
    property bool loaded: false
    property bool unreadable: false
    property bool moveDone: false
    property var moveResult: null
    // The desktop is the blocks' once the move has run and widgets.json (if there was one) moved.
    readonly property bool ownsDesktop: loaded && moveDone && !unreadable
        && !(moveResult && (moveResult.skipped || []).some(s => s.file === "widgets.json"))
    // which page each room's desktop is on (not a setting: where you are now)
    property var pageOf: ({})
    // what's being edited, by Blocks.qml's editor (shown dimmed under the editor, never written until a change)
    property string editing: ""
    // the block being dragged or sized on the desktop itself (PlasmaEdit.qml): {id, x, y, w, h}, never written
    property var moving: null

    // Each whole theme has widgets of its own on the desktop (what you change in one theme stays in that theme): the same
    // rooms, kept as "desktop-<theme>". Everything here goes through on(), so nobody else has to know.
    readonly property string themed: ["windows11", "macos", "gnome", "plasma", "rise", "android"].indexOf(Settings.theme) >= 0 ? Settings.theme : ""
    function on(surf) { return surf === "desktop" && themed !== "" ? "desktop-" + themed : surf; }
    // the desktop's grid on the main screen
    function gridFor(density, blocks) { const scr = MainScreen.screen; return B.fit(scr ? scr.width : 1920, scr ? scr.height : 1080, density, { top: DeskState.topInset + B.handInset(scr ? scr.width : 1920, scr ? scr.height : 1080, Theme.handheld), bottom: DeskState.bottomInset, left: DeskState.leftInset, right: DeskState.rightInset }, B.extent(blocks)); }
    function surface(room, surf) {
        void rev;
        const u = on(surf), s = B.surface(parsed, room, u);
        // KDE Plasma starts with a clock and This PC (kde-1-desktop); shown, not written, until you change something
        if (u === "desktop-plasma" && room !== "*" && loaded && s.blocks.length === 0 && raw[B.surfaceKey(room, u)] === undefined) {
            const cols = gridFor(s.density, B.ready("plasma")).cols;      // along the right edge, whatever the screen
            return Object.assign({}, s, { blocks: B.ready("plasma").map(b => Object.assign({}, b, { x: Math.max(0, cols - b.w) })) });
        }
        // The new Hearth look and the Android style start with widgets down both sides (board 1), the same way
        if ((u === "desktop-rise" || u === "desktop-android") && room !== "*" && loaded && s.blocks.length === 0 && raw[B.surfaceKey(room, u)] === undefined) {
            const g = gridFor(s.density, []);
            return Object.assign({}, s, { blocks: B.sides(B.ready("rise"), g.cols, g.rows) });
        }
        return s;
    }
    // The blocks shown on ROOM's SURF, page PAGE: the room's own and those on every room ("*").
    function shown(room, surf, page) {
        void rev;
        const own = surface(room, surf).blocks, all = room === "*" ? [] : surface("*", surf).blocks;
        return B.onPage(own.concat(all), page || 0);
    }
    function pages(room, surf) { return Math.max(1, surface(room, surf).pages); }
    function page(room) { return pageOf[room] || 0; }
    function setPage(room, p) {
        const n = pages(room, "desktop");
        const o = Object.assign({}, pageOf); o[room] = (p + n) % n; pageOf = o;
    }
    function find(room, surf, id) {
        const l = surface(room, surf).blocks.concat(room === "*" ? [] : surface("*", surf).blocks);
        return l.find(b => b.id === id) || null;
    }
    function roomOf(room, surf, id) {
        return surface(room, surf).blocks.some(b => b.id === id) ? room : "*";
    }

    // Keep ROOM's SURF as BLOCKS (the whole list after an edit): only the blocks that really changed are merged in,
    // the ones taken out are removed; everything else in the file stays as it is.
    function keep(room, surf0, blocks, info) {
        const surf = on(surf0);
        if (surf !== surf0 && !info) info = { pages: Math.max(1, surface(room, surf0).pages) };   // it's yours now, even with nothing on it
        if (unreadable) { SettingsNav.toast("Your blocks file couldn't be read, so nothing was written over it"); return false; }
        const ch = {}, before = {};
        for (const b of B.surface(parsed, room, surf).blocks) before[b.id] = b;
        const now = {};
        for (const b of blocks) {
            now[b.id] = true;
            const k = B.blockKey(room, surf, b.id);
            const rec = B.entryFor(raw, k, B.record(b));
            if (JSON.stringify(rec) !== JSON.stringify(raw[k])) ch[k] = rec;
        }
        for (const id in before) if (!now[id]) ch[B.blockKey(room, surf, id)] = null;
        if (info) {
            const sk = B.surfaceKey(room, surf);
            const s = B.entryFor(raw, sk, info);
            if (JSON.stringify(s) !== JSON.stringify(raw[sk])) ch[sk] = s;
        }
        if (!Object.keys(ch).length) return true;
        const r = Object.assign({}, raw);
        for (const k in ch) { if (ch[k] === null) delete r[k]; else r[k] = ch[k]; }
        raw = r;
        writer.merge(ch);
        reparse();
        return true;
    }
    // A room's desktop from another's (Start from Desk's, a copy of Desk) or a ready-made one: only when asked.
    function copyRoom(from, to, surf0) {
        const surf = on(surf0 || "desktop"), o = B.copyRoom(raw, from, to, surf);
        for (const k in raw) if (k.indexOf("b:" + to + "|" + surf + "|") === 0 && o[k] === undefined) o[k] = null;
        applyChanges(o);
    }
    // One new block on ROOM's SURF (the app menu's "Add it as a block"): its first size, in the first free place on
    // the page you're on (a new page when that one's full), never on top of another. Returns the block, or null.
    function addBlock(room, surf, kind, cfg) {
        const t = B.info(kind);
        if (!t || unreadable) { if (unreadable) SettingsNav.toast("Your blocks file couldn't be read, so nothing was written over it"); return null; }
        const s = surface(room, surf);
        const g = gridFor(s.density, s.blocks);
        const w = t.sizes[0].w, h = t.sizes[0].h, pg = surf === "desktop" ? page(room) : 0;
        const spot = B.findSpot(s.blocks, w, h, g.cols, g.rows, pg, Math.max(1, s.pages));
        const b = { id: B.newId(Date.now(), Math.random()), kind: kind, page: spot.page, x: spot.x, y: spot.y, w: w, h: h, float: false, items: [], cfg: cfg || {}, from: null };
        return keep(room, surf, s.blocks.concat([b]), spot.newPage ? { pages: spot.page + 1 } : null) ? b : null;
    }
    function useReady(room, name) { keep(room, "desktop", B.ready(name), { pages: 1 }); }
    function applyChanges(o) {
        if (unreadable) return;
        const r = Object.assign({}, raw);
        for (const k in o) { if (o[k] === null) delete r[k]; else r[k] = o[k]; }
        raw = r;
        writer.merge(o);
        reparse();
    }
    function reparse() { parsed = B.parse(raw); rev++; }

    SettingsWriter { id: writer; path: st.path }
    FileView {
        id: file
        path: st.moveDone ? st.path : ""
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            let o = null;
            try { o = JSON.parse(text()); } catch (e) { o = null; }
            if (!o || typeof o !== "object" || Array.isArray(o)) {
                if (text().trim() !== "") { console.warn("blocks: blocks.json couldn't be read; putting back the last good copy"); st.unreadable = true; writer.repair(); }
                st.loaded = true;
                return;
            }
            st.unreadable = false;
            const r = Object.assign({}, o);
            for (const k in st.raw) if (writer.owns(k)) r[k] = st.raw[k];
            for (const k in r) if (writer.owns(k) && st.raw[k] === undefined) delete r[k];
            st.raw = r;
            st.reparse();
            st.loaded = true;
        }
        onLoadFailed: st.loaded = true     // no file yet: a new PC, nothing to show until you add a block
    }
    // The one-time move, once a session (it does nothing once everything has moved).
    readonly property string mover: decodeURIComponent(Qt.resolvedUrl("hearth_blocks_move.py").toString().replace(/^file:\/\//, ""))
    Process {
        running: true
        command: ["python3", st.mover, "run"]
        stdout: StdioCollector {
            onStreamFinished: {
                try { st.moveResult = JSON.parse(text.trim().split("\n").pop() || "{}"); } catch (e) { st.moveResult = null; }
                if (st.moveResult && st.moveResult.moved && st.moveResult.moved.length) console.info("blocks: moved " + st.moveResult.moved.join(", ") + " into blocks.json (the old files are kept)");
                if (st.moveResult && st.moveResult.error) console.warn("blocks: " + st.moveResult.error);
            }
        }
        onExited: code => { if (code !== 0) console.warn("blocks: the one-time move stopped (" + code + "); nothing was changed"); st.moveDone = true; }
    }
}
