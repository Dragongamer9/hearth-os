// Changing the desktop's widgets on the desktop itself, for the whole themes' own editors (PlasmaEdit.qml, MacEdit.qml):
// what's there, adding, moving, sizing and taking out, each kept at once in the same place as Hearth's own editor
// (BlockStore.qml, blocks.js), and the last change taken back. Your windows step aside while it's open and come back.
import QtQuick
import Quickshell
import "blocks.js" as B

Item {
    id: db
    property var blocks: null              // Blocks.qml
    property var screen: null
    property var nameOf: kind => { const t = B.info(kind); return t ? t.name : "Widget"; }
    property bool topRow: false            // new ones may go in the first row (nothing lies over it)
    property bool fromLeft: false          // where new ones go: from the left (the Mac's), else the right
    signal gone(string id)
    signal added(string id)
    readonly property string room: Activities.blocksRoom
    // ---- the desktop's widgets
    readonly property var grid: blocks && screen ? blocks.gridFor(screen) : B.fit(1920, 1080, "snug", {}, null)
    readonly property int page: BlockStore.page(room)
    readonly property var all: { void BlockStore.rev; return BlockStore.surface(room, "desktop").blocks; }
    readonly property var here: B.onPage(B.fitLayout(all, grid.cols, grid.rows), page)
    readonly property string hereKey: here.map(b => b.id).join("|")
    function keep(list, pages) {
        const was = BlockStore.surface(room, "desktop");
        const before = { blocks: B.clone(was.blocks), pages: was.pages };
        if (BlockStore.keep(room, "desktop", list, { pages: Math.max(pages || 1, was.pages), density: was.density }) === false) return false;
        remember(before);
        return true;
    }
    // each of them with its place here, so a change to one never moves the rest back to another screen's places
    function drawn() { return B.fitLayout(all, grid.cols, grid.rows).map(b => { const o = Object.assign({}, b); delete o.moved; return o; }); }
    // a new one goes where you'd look for it: down the right side first, clear of the bar across the top and the list
    function free(l, w, h) {
        for (let i = 0; i <= grid.cols - w; i++) for (let y = topRow ? 0 : 1; y + h <= grid.rows; y++) {
            const x = fromLeft ? i : grid.cols - w - i;
            if (B.free(l, { page: page, x: x, y: y, w: w, h: h })) return { page: page, x: x, y: y, newPage: false };
        }
        return null;
    }
    // KIND at the square AT (or the first free place), as big as SZ (or its first size)
    function add(kind, at, sz) {
        const t = B.info(kind); if (!t) return;
        const l = drawn(), s = sz || t.sizes[0], n = BlockStore.pages(room, "desktop");
        const spot = at ? { page: page, x: Math.min(at.x, grid.cols - s.w), y: Math.min(at.y, grid.rows - s.h) } : free(l, s.w, s.h) || B.findSpot(l, s.w, s.h, grid.cols, grid.rows, page, n);
        const b = { id: B.newId(Date.now(), Math.random()), kind: kind, page: spot.page, x: Math.max(0, spot.x), y: Math.max(0, spot.y), w: s.w, h: s.h, float: false, items: [], cfg: {}, from: null };
        if (!keep(B.makeRoom(l.concat([b]), b.id, grid.cols, grid.rows).blocks, spot.page + 1)) return;
        if (spot.page !== page) BlockStore.setPage(room, spot.page);
        added(b.id);
        SettingsNav.toast(nameOf(kind) + (spot.newPage ? " is on a new page of the desktop: this one is full" : " is on the desktop"));
    }
    function move(id, x, y) { keep(B.moveTo(drawn(), id, x, y, grid.cols, grid.rows).blocks); }
    function size(id, w, h) { keep(B.resize(drawn(), id, w, h, grid.cols, grid.rows).blocks); }
    function nextSize(b) {
        const t = B.info(b.kind), l = t ? t.sizes : [], i = l.findIndex(s => s.w === b.w && s.h === b.h), s = l[(i + 1) % Math.max(1, l.length)];
        if (s && l.length > 1) size(b.id, s.w, s.h); else SettingsNav.toast(nameOf(b.kind) + " has one size here: drag the handle for your own");
    }
    function takeOut(id) {
        const b = all.find(x => x.id === id); if (!b) return;
        if (keep(drawn().filter(x => x.id !== id))) SettingsNav.toast(nameOf(b.kind) + " is taken out. Ctrl+Z brings it back");
        gone(id);
    }
    function setOne(id, ch) { keep(drawn().map(b => b.id === id ? Object.assign({}, b, ch) : b)); }
    function settingsOf(b, item) {
        if (!b || !DeskState.popMenu) return;
        const t = B.info(b.kind), p = item.mapToItem(null, 0, item.height + 4), n = BlockStore.pages(room, "desktop");
        const l = (t ? t.sizes : []).map(s => ({ label: B.sizeLabel(b.kind, s.w, s.h), checked: s.w === b.w && s.h === b.h, run: () => size(b.id, s.w, s.h) }));
        if (b.kind === "stack") l.push({ label: b.cfg.turns === false ? "Take turns by itself" : "Stop taking turns", run: () => setOne(b.id, { cfg: Object.assign({}, b.cfg, { turns: b.cfg.turns === false }) }) });
        l.push({ separator: true });
        l.push({ label: "May sit over others", checked: b.float === true, run: () => setOne(b.id, { float: !b.float }) });
        if (n > 1) l.push({ label: "Move to page " + ((b.page + 1) % n + 1), run: () => setOne(b.id, { page: (b.page + 1) % n }) });
        l.push({ separator: true });
        l.push({ label: "Take out", icon: "trash", danger: true, run: () => takeOut(b.id) });
        DeskState.popMenu.popup(screen, p.x, p.y, { title: nameOf(b.kind) }, l);
    }

    function used(kind) { return all.filter(b => b.kind === kind).length; }

    // ---- the last change taken back, whichever it was ({blocks, pages}, or an editor's own with its UNDOER)
    property var undoList: []
    property bool undoing: false
    property var undoer: st => {}
    function remember(step) { if (!undoing) undoList = undoList.concat([step]).slice(-200); }
    function undo() {
        const st = undoList[undoList.length - 1]; if (!st) { SettingsNav.toast("Nothing to take back"); return; }
        undoList = undoList.slice(0, -1); undoing = true;
        if (st.blocks) BlockStore.keep(room, "desktop", st.blocks, { pages: st.pages }); else undoer(st);
        undoing = false;
    }

    property var minimized: []
    property var front: null
    Component.onCompleted: {
        const l = WinList.toplevels.values.filter(t => !t.minimized);
        front = l.find(t => t.activated) || null; minimized = l;
        for (const t of l) t.minimized = true;
    }
    Component.onDestruction: {
        BlockStore.moving = null;
        const still = WinList.toplevels.values;
        for (const t of minimized) if (still.indexOf(t) >= 0 && t !== front) t.minimized = false;
        if (front && still.indexOf(front) >= 0) { front.minimized = false; front.activate(); }
    }
}
