pragma Singleton

// Worlds (docs/BLOCKS.md; the owner, Dec 23, 2026: "your Hearth OS can be anything you imagine it to be"): which one this
// room shows, the ones there are, and putting one on or taking it off. A world is a folder of data (block-shapes.js
// parseWorld): Hearth's own in worlds/ beside this file, yours in ~/.config/nimbus/worlds/. No code is ever read from one.
// It's kept in blocks.json only: "s:<room>|desktop": { world }, and its blocks as a surface of their own ("world.<id>"), so
// your desktop's blocks, your bar and your wallpaper settings are never changed: take the world off and they're all as they
// were (red flag 9). If a world can't be shown (its folder is gone, its bar doesn't load) it's Hearth's own desktop.
//   quickshell ipc -p <shell> call worlds list | use <id> <room|*> | off <room|*> | undo | state | plain on|off
import QtQuick
import Quickshell
import Quickshell.Io
import "blocks.js" as B
import "block-shapes.js" as S

Singleton {
    id: ws
    readonly property string here: Quickshell.shellDir + "/worlds"
    readonly property string mine: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/worlds"
    readonly property string room: Activities.blocksRoom

    // ---- which one: read straight from blocks.json the first time, so the right bar comes up at once at sign-in instead of
    // Hearth's own for a moment; BlockStore's from then on
    property var first: ({})
    FileView {
        path: BlockStore.path
        blockLoading: true
        printErrors: false
        onLoaded: { if (BlockStore.loaded) return; try { const o = JSON.parse(text()), r = {}; for (const k in o) if (/^s:[^|]+\|desktop$/.test(k)) r[k] = o[k]; ws.first = B.parse(r); } catch (e) {} }
    }
    readonly property string id: { void BlockStore.rev; return S.worldOf(BlockStore.loaded ? BlockStore.parsed : first, room); }
    // whose it is: this room's own choice, or every room's ("*")
    function ownerOf(r) { const s = BlockStore.surface(r, "desktop"); return s.world && s.world !== "plain" ? r : "*"; }
    readonly property string owner: { void BlockStore.rev; return ownerOf(room); }

    // ---- its file: yours first, then Hearth's
    property var world: null
    property string folder: ""
    property string broken: ""                         // why it can't be shown
    FileView {
        id: ownFile
        path: ws.id !== "" && S.goodId(ws.id) ? ws.mine + "/" + ws.id + "/world.json" : ""
        blockLoading: true; printErrors: false; watchChanges: true
        onFileChanged: reload()
        onLoaded: ws.take(text(), ws.mine + "/" + ws.id)
        onLoadFailed: { builtFile.path = ""; builtFile.path = ws.id !== "" ? ws.here + "/" + ws.id + "/world.json" : ""; }
    }
    FileView {
        id: builtFile
        blockLoading: true; printErrors: false
        onLoaded: ws.take(text(), ws.here + "/" + ws.id)
        onLoadFailed: if (path !== "") { ws.world = null; ws.broken = "This world isn't on this PC any more"; }
    }
    function take(text, dir) {
        let o = null;
        try { o = JSON.parse(text); } catch (e) {}
        const w = S.parseWorld(o, id);
        broken = w ? "" : "This world's file can't be read";
        if (!w) console.warn("Worlds: " + dir + "/world.json can't be shown; Hearth's own desktop stays");
        folder = w ? dir : "";
        world = w;
        barFailed = false;
    }
    onIdChanged: if (id === "") { world = null; folder = ""; broken = ""; }

    property bool plain: false                          // for now, Hearth's own (held, or while something is looked at)
    property bool barFailed: false                      // its bar couldn't load: Hearth's own bar, the world stays
    readonly property bool on: world !== null && !plain && (BlockStore.ownsDesktop || !BlockStore.loaded)
    readonly property bool bar: on && world.bar.look !== "" && !barFailed
    readonly property string key: bar ? "world:" + world.id : ""
    readonly property string surface: world ? S.surfaceOf(world.id) : ""
    function fits(scr) { return !!scr && scr.width >= scr.height; }     // (an upright screen keeps Hearth's own)
    function pic(name) { return name && folder !== "" ? "file://" + folder + "/" + name : ""; }
    // what of the shell follows the world while it shows, never written anywhere (Theme.qml: worldMenu)
    readonly property string menu: on ? world.menu : ""
    onMenuChanged: Theme.worldMenu = menu

    // ---- its blocks, with the settings of the desktop's own ones they stand for
    function desk() { return BlockStore.surface(room, "desktop").blocks.concat(room === "*" ? [] : BlockStore.surface("*", "desktop").blocks); }
    readonly property var parts: {
        void BlockStore.rev;
        if (!world) return [];
        const l = BlockStore.loaded ? BlockStore.surface(owner, surface).blocks : [];
        return full(l.length || !BlockStore.loaded || BlockStore.surface(owner, surface).pages > 1 ? l : S.seed(world, desk()));
    }
    function full(l) { const d = desk(); return l.map(b => { const t = S.twin(b, d); return t ? Object.assign({}, b, { cfg: Object.assign({}, t.cfg, b.cfg), items: t.items }) : b; }); }
    // a setting changed on a world's block: kept where it belongs (the desktop's own one, when it stands for that)
    function setCfg(id, k, v) {
        const raw = BlockStore.surface(owner, surface).blocks.find(b => b.id === id);
        if (!raw) return;
        const t = S.twin(raw, desk());
        const r = t ? BlockStore.roomOf(room, "desktop", t.id) : owner, sf = t ? "desktop" : surface, who = t ? t.id : id;
        BlockStore.keep(r, sf, BlockStore.surface(r, sf).blocks.map(b => b.id === who ? Object.assign({}, b, { cfg: Object.assign({}, b.cfg, { [k]: v }) }) : b));
    }

    // ---- putting one on, taking it off; one step of Undo, exactly back
    property var before: null                           // { key: what was there, or null }, the last change here
    property string didWhat: ""
    function use(wid, r) {
        if (BlockStore.unreadable) { SettingsNav.toast("Your blocks file couldn't be read, so nothing was changed"); return false; }
        const w = wid === "" ? null : known.find(x => x.id === wid);
        if (wid !== "" && !w) return false;
        const ch = {}, put = (k, v) => { ch[k] = v; }, set = (rm, v) => put(B.surfaceKey(rm, "desktop"), B.entryFor(BlockStore.raw, B.surfaceKey(rm, "desktop"), { world: v }));
        if (r === "*") {
            set("*", wid);                              // everywhere: rooms that had their own follow it too
            for (const rm in BlockStore.parsed.rooms) if (rm !== "*" && BlockStore.surface(rm, "desktop").world) set(rm, "");
        } else set(r, wid !== "" ? wid : BlockStore.surface("*", "desktop").world ? "plain" : "");
        // its blocks, the first time this room (or every room) has it; the ones you changed since are kept
        if (w && !BlockStore.surface(r, S.surfaceOf(wid)).blocks.length)
            for (const b of S.seed(w, r === "*" || r === room ? desk() : BlockStore.surface(r, "desktop").blocks)) put(B.blockKey(r, S.surfaceOf(wid), b.id), B.record(b));
        const was = {};
        for (const k in ch) was[k] = BlockStore.raw[k] === undefined ? null : BlockStore.raw[k];
        BlockStore.applyChanges(ch);
        before = was;
        didWhat = w ? w.name : "Hearth";
        return true;
    }
    function undo() { if (!before) return false; const b = before; before = null; BlockStore.applyChanges(b); return true; }

    // ---- the ones there are (looked for when the picker opens): [{ id, name, line, line2, known, picture, yours }]
    property var known: []
    property bool looked: false
    property var afterLook: []
    function look(then) { if (then) afterLook = afterLook.concat([then]); if (!looker.running) looker.running = true; }
    Process {
        id: looker
        command: ["sh", "-c", 'for r in "$1" "$2"; do for f in "$r"/*/world.json; do [ -f "$f" ] && [ "$(wc -c < "$f")" -lt 200000 ] || continue; printf "%s\\t" "$f"; tr "\\n\\t" "  " < "$f"; echo; done; done', "sh", ws.mine, ws.here]
        stdout: StdioCollector {
            onStreamFinished: {
                const out = [];
                for (const l of text.split("\n")) {
                    const t = l.indexOf("\t"); if (t < 0) continue;
                    const dir = l.slice(0, t).replace(/\/world\.json$/, ""), wid = dir.split("/").pop();
                    let o = null; try { o = JSON.parse(l.slice(t + 1)); } catch (e) {}
                    const w = S.parseWorld(o, wid);
                    if (w && !out.some(x => x.id === wid)) out.push(Object.assign(w, { dir: dir, pictureUrl: w.picture ? "file://" + dir + "/" + w.picture : w.scene ? "file://" + dir + "/" + w.scene : "", yours: dir.indexOf(ws.mine + "/") === 0 }));
                }
                ws.known = out.sort((a, b) => (a.known ? 0 : 1) - (b.known ? 0 : 1) || (a.name < b.name ? -1 : 1));
                ws.looked = true;
                const l = ws.afterLook; ws.afterLook = [];
                for (const f of l) f();
            }
        }
    }

    // ---- its letters (worlds/fonts: Barlow, the Barlow Project Authors, SIL Open Font License)
    readonly property bool fontsReady: fM.status === FontLoader.Ready
    function family(narrow, heavy) {
        const f = narrow ? (heavy >= 700 ? cB : heavy >= 600 ? cS : cM) : (heavy >= 700 ? fB : heavy >= 600 ? fS : fM);
        return f.status === FontLoader.Ready ? f.name : Theme.font;
    }
    FontLoader { id: fM; source: Qt.resolvedUrl("worlds/fonts/Barlow-Medium.ttf") }
    FontLoader { id: fS; source: Qt.resolvedUrl("worlds/fonts/Barlow-SemiBold.ttf") }
    FontLoader { id: fB; source: Qt.resolvedUrl("worlds/fonts/Barlow-Bold.ttf") }
    FontLoader { id: cM; source: Qt.resolvedUrl("worlds/fonts/BarlowCondensed-Medium.ttf") }
    FontLoader { id: cS; source: Qt.resolvedUrl("worlds/fonts/BarlowCondensed-SemiBold.ttf") }
    FontLoader { id: cB; source: Qt.resolvedUrl("worlds/fonts/BarlowCondensed-Bold.ttf") }

    IpcHandler {
        target: "worlds"
        function list(): string { return JSON.stringify({ looked: ws.looked, now: ws.id, owner: ws.id === "" ? "" : ws.owner, room: ws.room, broken: ws.broken, undo: ws.before !== null, did: ws.didWhat,
                                                          worlds: ws.known.map(w => ({ id: w.id, name: w.name, line: w.line, line2: w.line2, known: w.known, picture: w.pictureUrl.replace("file://", ""), yours: w.yours })) }); }
        function look(): string { ws.look(null); return "looking"; }
        function use(id: string, room: string): string { ws.look(() => { if (!ws.use(id, room === "" ? ws.room : room)) SettingsNav.toast("That world isn't on this PC"); }); return "using " + id; }
        function off(room: string): string { return ws.use("", room === "" ? ws.room : room) ? "off" : "not changed"; }
        function undo(): string { return ws.undo() ? "undone" : "nothing to undo"; }
        function plain(on: string): string { ws.plain = on === "on"; return ws.plain ? "plain" : "as it was"; }
        function pick(): void { if (SettingsNav.worldPicker) SettingsNav.worldPicker.open(); }
        function state(): string { return JSON.stringify({ id: ws.id, on: ws.on, bar: ws.bar, owner: ws.owner, room: ws.room, broken: ws.broken, folder: ws.folder, parts: ws.parts.map(p => [p.id, p.kind, p.shape]), desktop: ws.desk().length, menu: Theme.appMenu }); }
    }
}
