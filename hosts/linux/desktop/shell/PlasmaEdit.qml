// The KDE Plasma theme's Edit Mode (docs/mockups/whole-themes/kde-3-yours): the bar across the top (Add widgets, Add
// panel, Manage desktops, Wallpaper, Global theme, Done), the widgets down the left, a frame and a handle on each widget
// on the desktop, and Panel settings by the panel. It changes the same things as Hearth's own editors: the desktop's
// blocks (BlockStore.qml, blocks.js) and the bar and panels (BarDraft.qml, BarLayout.qml). Every change is put in place
// and kept at once, as Plasma does it; Ctrl+Z takes the last one back.
//   Mouse and touch: drag a widget to move it, its first handle to size it (a press: its next size); drag one in from
//   the list, or press it. The real panel stays pressable: press or drag what's in it, − takes it out.
//   Keyboard / controller: arrows go to the nearest thing, Enter (A) presses it; on a widget it picks it up, then the
//   arrows move it and Enter puts it down; Shift+arrows size it, Menu (X) its settings, Delete takes it out; typing (Y)
//   searches the widgets; Esc (B) steps back, then Done.
// Loaded by Blocks.qml by file name: if it can't load, Hearth's own editor opens instead.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "blocks.js" as B

PanelWindow {
    id: pe
    property var blocks: null              // Blocks.qml
    property string screenName: ""
    property string panelId: "main"
    readonly property string room: Activities.blocksRoom
    screen: Quickshell.screens.find(s => s.name === screenName) || MainScreen.screen
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-plasma-edit"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    // the real panels stay pressable (their items, their −)
    Item { id: whole; anchors.fill: parent }
    Item { id: hole; x: pe.panelBox.x; y: pe.panelBox.y; width: pe.dragKind !== "" ? 0 : pe.panelBox.width; height: pe.dragKind !== "" ? 0 : pe.panelBox.height }
    mask: Region { item: whole; Region { item: hole; intersection: Intersection.Subtract } }

    property bool listShown: true
    property bool panelShown: true
    property string query: ""
    property string picked: ""             // the widget with the ring
    property bool holding: false
    property string dragKind: ""           // a widget being dragged in from the list
    property point dragAt: Qt.point(0, 0)
    property var minimized: []             // the windows put away while editing, back when it's done

    // ---- the desktop's widgets
    readonly property var grid: blocks && screen ? blocks.gridFor(screen) : B.fit(1920, 1080, "snug", {}, null)
    readonly property int page: BlockStore.page(room)
    readonly property var all: { void BlockStore.rev; return BlockStore.surface(room, "desktop").blocks; }
    readonly property var here: B.onPage(B.fitLayout(all, grid.cols, grid.rows), page)
    readonly property var cur: here.find(b => b.id === picked) || null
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
        for (let x = grid.cols - w; x >= 0; x--) for (let y = 1; y + h <= grid.rows; y++) if (B.free(l, { page: page, x: x, y: y, w: w, h: h })) return { page: page, x: x, y: y, newPage: false };
        return null;
    }
    function add(kind, at) {
        const t = B.info(kind); if (!t) return;
        const l = drawn(), s = t.sizes[0], n = BlockStore.pages(room, "desktop");
        const spot = at ? { page: page, x: Math.min(at.x, grid.cols - s.w), y: Math.min(at.y, grid.rows - s.h) } : free(l, s.w, s.h) || B.findSpot(l, s.w, s.h, grid.cols, grid.rows, page, n);
        const b = { id: B.newId(Date.now(), Math.random()), kind: kind, page: spot.page, x: Math.max(0, spot.x), y: Math.max(0, spot.y), w: s.w, h: s.h, float: false, items: [], cfg: {}, from: null };
        if (!keep(B.makeRoom(l.concat([b]), b.id, grid.cols, grid.rows).blocks, spot.page + 1)) return;
        if (spot.page !== page) BlockStore.setPage(room, spot.page);
        picked = b.id;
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
        if (picked === id) { picked = ""; holding = false; }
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

    // ---- the widgets there are, by the names Plasma's people know
    readonly property var kdeName: ({ clock: "Digital clock", thispc: "System monitor", weather: "Weather", note: "Sticky note", folder: "Folder view", media: "Media player",
        pcs: "Your devices", pager: "Pager", photos: "Picture frame", windowlist: "Window list", timer: "Timer", calc: "Calculator", colour: "Color picker" })
    readonly property var first: ["clock", "thispc", "weather", "note", "folder", "media", "pcs", "pager", "photos"]
    readonly property var tints: ["#3f8fd8", "#4aa97c", "#6cbbe4", "#e8c552", "#5ba9e3", "#ee6a7c", "#46bfa8", "#93a0ab", "#d98a4c", "#8d7bea"]
    function nameOf(kind) { const t = B.info(kind); return kdeName[kind] || (t ? t.name : "Widget"); }
    readonly property var list: {
        const q = query.toLowerCase().trim();
        const l = B.CATALOG.filter(t => !t.hidden && t.id !== "own" && !t.app);
        const o = first.map(id => l.find(t => t.id === id)).filter(t => !!t);
        return o.concat(l.filter(t => first.indexOf(t.id) < 0)).filter(t => !q || (nameOf(t.id) + " " + t.name + " " + t.line).toLowerCase().indexOf(q) >= 0);
    }
    function used(kind) { return all.filter(b => b.kind === kind).length; }

    // ---- the panel
    BarDraft {
        id: draft
        sw: pe.width; sh: pe.height
        screen: pe.screen
        scrName: pe.screen ? pe.screen.name : ""
        setSetting: (k, v) => { if (Settings[k] !== v) { pe.remember({ key: k, value: Settings[k] }); Settings[k] = v; } }
        // something in the real panel was pressed: its panel is the one Panel settings is about
        onPicking: pe.panelShown = true
        onPickedChanged: { if (blk) pe.panelId = blk.from.kind === "panel" ? blk.from.id : "main"; else if (barPicked !== "") pe.panelId = barPicked; }
        onNoteChanged: if (note !== "") SettingsNav.toast(note)
    }
    // the panel picked, whatever's picked in it
    readonly property bool mainPanel: panelId === "main" || !draft.draft.panels[panelId]
    readonly property string panelNow: mainPanel ? "main" : panelId
    function onPanel(fn) { if (draft.barPicked !== panelNow) draft.pickBar(panelNow); fn(); }
    readonly property var bar: DeskState.barOwner
    readonly property rect panelBox: {
        if (!mainPanel) return draft.panelRect(panelId);
        const b = bar; if (!b || !b.visible || b.frostAt === undefined) return draft.mainBox;
        const o = b.gapOut || 0, h = b.islandH, side = b.edge, full = b.vertical ? b.width : b.height;
        return b.vertical ? Qt.rect(b.frostAt.x + (side === "left" ? o : full - o - h), b.frostAt.y, h, b.height)
            : Qt.rect(b.frostAt.x, b.frostAt.y + (side === "top" ? o : full - o - h), b.width, h);
    }
    readonly property var look: mainPanel ? draft.mbl : BarLayout.panels.find(p => p.id === panelId) || draft.mbl
    readonly property string edgeNow: mainPanel ? (look.edge === "free" ? "free" : draft.mainEdge) : look.free ? "free" : look.edge
    readonly property string lenNow: look.len === "full" ? "full" : look.len === "fit" ? "fit" : "own"
    readonly property string hideNow: mainPanel ? (look.autoHide === "dodge" ? "dodge" : look.autoHide === "on" || (look.autoHide === "" && Theme.barAutoHide) ? "on" : "off") : look.dodge ? "dodge" : look.autoHide ? "on" : "off"
    readonly property int highNow: mainPanel ? (bar && bar.islandH ? bar.islandH : draft.mainSize) : look.size
    readonly property bool floatsNow: mainPanel ? !!bar && bar.gapOut > 0 : look.style === "floating" || look.style === "centred"
    readonly property string seeNow: look.seeWhen || (look.see > 0 ? "always" : "never")
    function setHide(v) { onPanel(() => draft.setBarKey("autoHide", mainPanel ? v : v === "off" ? "" : v === "dodge" ? "dodge" : true)); }
    function setFloats(on) { onPanel(() => mainPanel ? draft.setBarKey("floats", on ? "on" : "off") : draft.setBarKey("style", on ? "floating" : "")); }
    function setLen(v) { onPanel(() => draft.setBarLen(v === "own" ? "pct" : v)); }

    // ---- the last change taken back, whichever it was
    property var undoList: []
    property bool undoing: false
    function remember(step) { if (!undoing) undoList = undoList.concat([step]).slice(-200); }
    Connections {
        target: BarLayout
        function onChangedFrom(before, run) {
            const last = pe.undoList[pe.undoList.length - 1];
            if (run && last && last.run === run && Date.now() - last.at < 1500) { last.at = Date.now(); return; }
            pe.remember({ raw: before, run: run, at: Date.now() });
        }
    }
    function undo() {
        const st = undoList[undoList.length - 1]; if (!st) { SettingsNav.toast("Nothing to take back"); return; }
        undoList = undoList.slice(0, -1); undoing = true;
        if (st.raw) BarLayout.put(st.raw);
        else if (st.blocks) BlockStore.keep(room, "desktop", st.blocks, { pages: st.pages });
        else Settings[st.key] = st.value;
        undoing = false;
    }

    // PICK: the widget it was opened on; PANEL: opened from a panel, so Panel settings is what you see
    function start(pick, panel) { picked = pick; listShown = panel === ""; if (panel !== "") panelId = panel; }
    Component.onCompleted: {
        // your windows step aside, so the desktop is what you see
        minimized = WinList.toplevels.values.filter(t => !t.minimized);
        for (const t of minimized) t.minimized = true;
        BarLayout.editing = true; BarLayout.editor = draft;
        keys.forceActiveFocus();
    }
    Component.onDestruction: {
        BlockStore.moving = null;
        if (BarLayout.editor === draft) { BarLayout.editing = false; BarLayout.editor = null; }
        const still = WinList.toplevels.values, front = minimized.find(t => t.activated);
        for (const t of minimized) if (still.indexOf(t) >= 0) t.minimized = false;
        if (front && still.indexOf(front) >= 0) front.activate();
    }
    function finish() { if (blocks) blocks.stopEdit(); }
    function page_(id) { finish(); SettingsNav.openPage(id); }

    // ---- the keyboard and the controller: everything that can be pressed says so (Hot), arrows go to the nearest
    property var hots: []
    property Item at: null
    function centre(i) { const p = i.mapToItem(null, i.width / 2, i.height / 2); return p; }
    function go(dx, dy) {
        const l = hots.filter(i => i && i.visible && i.enabled && i.width > 0);
        if (!l.length) return;
        if (!at || l.indexOf(at) < 0) { at = l[0]; see(); return; }
        const c = centre(at); let best = null, bd = 1e9;
        for (const i of l) {
            if (i === at) continue;
            const p = centre(i), along = (p.x - c.x) * dx + (p.y - c.y) * dy, off = Math.abs((p.x - c.x) * dy) + Math.abs((p.y - c.y) * dx);
            if (along <= 4) continue;
            const d = along + off * 2.2;
            if (d < bd) { bd = d; best = i; }
        }
        if (best) { at = best; see(); }
    }
    function see() {
        if (!at) return;
        if (at.block) picked = at.block.id;
        if (at.inList) { const p = at.mapToItem(grid2, 0, 0); if (p.y < 0) flick.contentY += p.y - 8; else if (p.y + at.height > flick.height) flick.contentY += p.y + at.height - flick.height + 8; }
    }
    component Ring: Rectangle { property Item on: parent; anchors { fill: on; margins: -2 } visible: pe.at === on && SettingsNav.input !== "mouse"; radius: (on.radius || 0) + 2; color: "transparent"; border.width: 2; border.color: Theme.text; z: 9 }
    component Hot: Rectangle {
        id: hot
        property bool on: false
        property string tip: ""
        property bool inList: false
        property var block: null
        signal picked()
        Accessible.role: Accessible.Button
        Accessible.name: tip
        radius: Theme.r(5)
        color: on ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.26) : hma.containsMouse ? Theme.panel3 : "transparent"
        border.width: on ? 1 : 0; border.color: Theme.accent
        Component.onCompleted: pe.hots = pe.hots.concat([hot])
        Component.onDestruction: { if (pe.at === hot) pe.at = null; pe.hots = pe.hots.filter(i => i !== hot); }
        MouseArea { id: hma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { keys.forceActiveFocus(); hot.picked(); } }
        Ring {}
    }
    component Words: Text { color: Theme.text; font.family: Theme.font; font.pixelSize: 14; elide: Text.ElideRight }
    component Sheet: Rectangle {
        radius: Theme.r(8); color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.97)
        border.width: 1; border.color: Theme.line
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true }
    }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: e => {
            e.accepted = true;
            const d = { [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1] }[e.key];
            const b = pe.cur, onIt = !!pe.at && !!pe.at.block && !!b;
            if (d) {
                if (onIt && (e.modifiers & Qt.ShiftModifier)) pe.size(b.id, Math.max(1, b.w + d[0]), Math.max(1, b.h + d[1]));
                else if (onIt && pe.holding) pe.move(b.id, b.x + d[0], b.y + d[1]);
                else pe.go(d[0], d[1]);
            }
            else if (e.key === Qt.Key_Z && (e.modifiers & Qt.ControlModifier)) pe.undo();
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (onIt) pe.holding = !pe.holding; else if (pe.at) pe.at.picked(); }
            else if (e.key === Qt.Key_Menu && onIt) pe.settingsOf(b, pe.at);
            else if (e.key === Qt.Key_Delete && onIt) pe.takeOut(b.id);
            else if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) { const l = pe.hots.filter(i => i.visible), i = l.indexOf(pe.at); if (l.length) { pe.at = l[(i + (e.key === Qt.Key_Tab ? 1 : l.length - 1)) % l.length]; pe.see(); } }
            else if (e.key === Qt.Key_Backspace) pe.query = pe.query.slice(0, -1);
            else if (e.key === Qt.Key_Escape) { if (pe.holding) pe.holding = false; else if (pe.query !== "") pe.query = ""; else pe.finish(); }
            else if (e.text && e.text.length === 1 && e.text >= " " && !(e.modifiers & Qt.ControlModifier)) { pe.listShown = true; pe.query += e.text; }
            else e.accepted = false;
        }
    }
    MouseArea { anchors.fill: parent; onClicked: { pe.picked = ""; pe.holding = false; keys.forceActiveFocus(); } }

    // ---- each widget: a frame, and its handle beside it
    Repeater {
        model: pe.hereKey === "" ? [] : pe.hereKey.split("|")
        delegate: Item {
            id: bx
            required property string modelData
            readonly property var block: pe.here.find(b => b.id === modelData) || null
            readonly property var r: block ? B.rect(block, pe.grid) : { x: 0, y: 0, w: 0, h: 0 }
            property var live: null                  // where it is while it's dragged or sized
            readonly property var v: live || r
            readonly property bool lit: pe.picked === modelData
            x: v.x; y: v.y; width: v.w; height: v.h
            z: live ? 5 : lit ? 3 : 2
            onLiveChanged: BlockStore.moving = live ? { id: modelData, x: live.x, y: live.y, w: live.w, h: live.h } : null
            Hot {   // for the arrows; the mouse has its own below
                id: stop
                anchors { fill: parent; margins: -5 }
                radius: Theme.r(12); color: "transparent"
                border.width: bx.lit ? 3 : 2; border.color: Theme.accent
                block: bx.block
                tip: bx.block ? pe.nameOf(bx.block.kind) + (pe.holding && bx.lit ? ", picked up" : "") : ""
            }
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                preventStealing: true
                property point from
                onPressed: m => { pe.picked = bx.modelData; pe.at = stop; from = Qt.point(m.x, m.y); }
                onPositionChanged: m => {
                    if (!(pressedButtons & Qt.LeftButton) || !bx.live && Math.abs(m.x - from.x) + Math.abs(m.y - from.y) < 6) return;
                    bx.live = { x: Math.round(bx.x + m.x - from.x), y: Math.round(bx.y + m.y - from.y), w: bx.r.w, h: bx.r.h };
                }
                onReleased: m => {
                    if (!bx.live) { if (m.button === Qt.RightButton) pe.settingsOf(bx.block, bx); return; }
                    const s = pe.grid.cell + pe.grid.gap, x = Math.round((bx.live.x - pe.grid.x0) / s), y = Math.round((bx.live.y - pe.grid.y0) / s);
                    bx.live = null;
                    pe.move(bx.modelData, x, y);
                }
                onCanceled: bx.live = null
            }
            Sheet {
                readonly property bool fits: bx.v.x + bx.v.w + 50 < pe.width
                x: fits ? parent.width + 8 : -width - 8
                y: Math.max(0, topBar.y + topBar.height + 6 - bx.v.y)      // never under the bar across the top
                width: 38; height: 98
                Column {
                    anchors.centerIn: parent; spacing: 1
                    Hot {
                        width: 32; height: 30; tip: "Size: drag it, or press for its next size"
                        onPicked: if (bx.block) pe.nextSize(bx.block)
                        Rectangle { anchors.centerIn: parent; width: 11; height: 11; radius: 2; color: "transparent"; border.width: 1.6; border.color: Theme.text }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.SizeFDiagCursor
                            preventStealing: true
                            property point from
                            onPressed: m => { pe.picked = bx.modelData; from = mapToItem(null, m.x, m.y); }
                            onPositionChanged: m => { const p = mapToItem(null, m.x, m.y); if (!bx.live && Math.abs(p.x - from.x) + Math.abs(p.y - from.y) < 6) return; bx.live = { x: bx.r.x, y: bx.r.y, w: Math.max(pe.grid.cell, bx.r.w + p.x - from.x), h: Math.max(pe.grid.cell, bx.r.h + p.y - from.y) }; }
                            onReleased: {
                                if (!bx.live) { parent.picked(); return; }
                                const s = pe.grid.cell + pe.grid.gap, w = Math.round((bx.live.w + pe.grid.gap) / s), h = Math.round((bx.live.h + pe.grid.gap) / s), m = B.minSize(bx.block.kind);
                                bx.live = null;
                                pe.size(bx.modelData, Math.max(m.w, w), Math.max(m.h, h));
                            }
                            onCanceled: bx.live = null
                        }
                    }
                    Hot { id: gearB; width: 32; height: 30; tip: "Its settings"; onPicked: { pe.picked = bx.modelData; pe.settingsOf(bx.block, gearB); } Icon { anchors.centerIn: parent; name: "tune"; size: 17; color: Theme.text } }
                    Hot { width: 32; height: 30; tip: "Take it out"; onPicked: pe.takeOut(bx.modelData); Cross { anchors.centerIn: parent } }
                }
            }
        }
    }
    component Cross: Item {
        width: 11; height: 11
        Rectangle { anchors.centerIn: parent; width: 14; height: 1.6; rotation: 45; color: Theme.text; antialiasing: true }
        Rectangle { anchors.centerIn: parent; width: 14; height: 1.6; rotation: -45; color: Theme.text; antialiasing: true }
    }
    // the panel it's about
    Rectangle { visible: pe.panelShown; x: pe.panelBox.x - 4; y: pe.panelBox.y - 4; width: pe.panelBox.width + 8; height: pe.panelBox.height + 8; radius: Theme.r(12); color: "transparent"; border.width: 2; border.color: Theme.accent }

    // ---- the bar across the top
    readonly property bool topUsed: panelBox.y < 60 && panelBox.width > panelBox.height   // the panel's up there: just under it
    Rectangle {
        id: topBar
        z: 10
        readonly property bool side: pe.panelBox.height > pe.panelBox.width     // a panel down a side: beside it
        x: side && pe.panelBox.x < 60 ? pe.panelBox.x + pe.panelBox.width + 8 : 0
        y: pe.topUsed ? pe.panelBox.y + pe.panelBox.height + 8 : 0
        width: parent.width - x - (side && pe.panelBox.x > 60 ? pe.width - pe.panelBox.x + 8 : 0); height: 52
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.97)
        MouseArea { anchors.fill: parent }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
        RowLayout {
            anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
            spacing: 6
            TopB { icon: "plus"; t: "Add widgets…"; on: pe.listShown; onPicked: pe.listShown = !pe.listShown }
            TopB { icon: "columns"; t: "Add panel…"; onPicked: { const k = draft.addPanel(["clock"]); if (k) { pe.panelId = k; pe.panelShown = true; } } }
            TopB { icon: "display"; t: "Manage desktops…"; onPicked: pe.page_("rooms") }
            TopB { icon: "image"; t: "Wallpaper…"; onPicked: pe.page_("appearance") }
            TopB { icon: "contrast"; t: "Global theme…"; onPicked: pe.page_("themes") }
            Item { Layout.fillWidth: true }
            Hot {
                implicitWidth: doneR.implicitWidth + 28; implicitHeight: 34; color: Theme.accent; tip: "Done"
                onPicked: pe.finish()
                Row { id: doneR; anchors.centerIn: parent; spacing: 8
                    Icon { anchors.verticalCenter: parent.verticalCenter; name: "check"; size: 16; color: Theme.accentInk }
                    Words { anchors.verticalCenter: parent.verticalCenter; text: "Done"; color: Theme.accentInk } }
            }
        }
    }
    component TopB: Hot {
        id: tb
        property string icon
        property string t
        tip: t
        implicitWidth: tbr.implicitWidth + 28; implicitHeight: 34
        Row { id: tbr; anchors.centerIn: parent; spacing: 10
            Icon { anchors.verticalCenter: parent.verticalCenter; name: tb.icon; size: 17; color: Theme.text }
            Words { anchors.verticalCenter: parent.verticalCenter; text: tb.t; visible: pe.width > 1000 || tb.icon === "plus" } }
    }

    // ---- the widgets
    Sheet {
        id: listBox
        z: 9
        visible: pe.listShown
        x: 8 + (pe.panelBox.x < 40 && pe.panelBox.height > pe.panelBox.width ? pe.panelBox.x + pe.panelBox.width : 0)
        y: topBar.y + topBar.height + 12
        width: 330
        height: Math.min(656, pe.height - y - 12 - (pe.panelBox.y > pe.height / 2 && pe.panelBox.width > pe.panelBox.height ? pe.height - pe.panelBox.y : 0))
        ColumnLayout {
            anchors.fill: parent; spacing: 0
            RowLayout {
                Layout.fillWidth: true; Layout.margins: 8; Layout.leftMargin: 14
                Words { Layout.fillWidth: true; text: "Widgets"; font.weight: Font.DemiBold }
                Hot { implicitWidth: 30; implicitHeight: 30; tip: "Make a new widget with Describe it"; onPicked: { const b = pe.blocks; pe.finish(); if (b) Qt.callLater(() => b.say("", "")); } Icon { anchors.centerIn: parent; name: "sparkle"; size: 17; color: Theme.text } }
                Hot { implicitWidth: 30; implicitHeight: 30; tip: "Close the list"; onPicked: pe.listShown = false; Cross { anchors.centerIn: parent } }
            }
            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
            Rectangle {
                Layout.fillWidth: true; Layout.margins: 12; Layout.bottomMargin: 8
                implicitHeight: 34; radius: Theme.r(5); color: Theme.panel2; border.width: 1; border.color: Theme.accent
                Icon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 16; color: Theme.muted }
                Words { x: 36; width: parent.width - 44; anchors.verticalCenter: parent.verticalCenter; text: pe.query === "" ? "Search…" : pe.query; color: pe.query === "" ? Theme.muted : Theme.text }
            }
            Flickable {
                id: flick
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.leftMargin: 12; Layout.rightMargin: 12; Layout.bottomMargin: 10
                clip: true; contentHeight: cards.height; boundsBehavior: Flickable.StopAtBounds
                Item { id: grid2; width: parent.width; height: 1; y: flick.contentY }
                Grid {
                    id: cards
                    columns: 2; spacing: 8
                    Repeater {
                        model: pe.list
                        delegate: Hot {
                            id: cd
                            required property var modelData
                            required property int index
                            readonly property int n: pe.used(modelData.id)
                            inList: true
                            tip: pe.nameOf(modelData.id) + ": " + modelData.line
                            width: (flick.width - 8) / 2; height: 102
                            color: cma.containsMouse ? Theme.panel3 : Theme.panel2
                            border.width: 1; border.color: pe.dragKind === modelData.id ? Theme.accent : Theme.line
                            onPicked: pe.add(modelData.id)
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter; y: 15; width: 46; height: 46; radius: Theme.r(7)
                                readonly property color c: pe.tints[Math.max(0, pe.first.indexOf(cd.modelData.id) >= 0 ? pe.first.indexOf(cd.modelData.id) : cd.index) % pe.tints.length]
                                gradient: Gradient { GradientStop { position: 0; color: Qt.lighter(parent_.c, 1.12) } GradientStop { position: 1; color: parent_.c } }
                                id: parent_
                                Icon { anchors.centerIn: parent; name: cd.modelData.icon; size: 24; color: "#ffffff" }
                            }
                            Words { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 11 } width: Math.min(implicitWidth, parent.width - 10); text: pe.nameOf(cd.modelData.id) }
                            Rectangle { visible: cd.n > 0; anchors { right: parent.right; top: parent.top; margins: 6 } width: Math.max(20, nT.implicitWidth + 10); height: 20; radius: 10; color: Theme.accent
                                Text { id: nT; anchors.centerIn: parent; text: cd.n; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 11 } }
                            MouseArea {
                                id: cma
                                anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                preventStealing: pe.dragKind !== ""
                                property point from
                                onPressed: m => { from = Qt.point(m.x, m.y); keys.forceActiveFocus(); }
                                onPositionChanged: m => {
                                    if (!pressed) return;
                                    // sideways takes it out of the list (up and down scrolls it, for a finger)
                                    if (pe.dragKind === "" && Math.abs(m.x - from.x) > 10) pe.dragKind = cd.modelData.id;
                                    if (pe.dragKind !== "") pe.dragAt = mapToItem(null, m.x, m.y);
                                }
                                onReleased: {
                                    const k = pe.dragKind; pe.dragKind = "";
                                    if (k === "") { cd.picked(); return; }
                                    if (pe.dragAt.x < 344 && pe.dragAt.y > topBar.height) return;    // let go over the list: nothing
                                    pe.add(k, B.cellAt(pe.dragAt.x - ghost.width / 2 + pe.grid.cell / 2, pe.dragAt.y - ghost.height / 2 + pe.grid.cell / 2, pe.grid));
                                }
                                onCanceled: pe.dragKind = ""
                            }
                        }
                    }
                }
                Words { visible: pe.list.length === 0; width: parent.width; wrapMode: Text.WordWrap; text: "No widget called “" + pe.query + "”. The spark at the top makes one with Describe it."; color: Theme.muted }
            }
        }
    }
    // one being dragged in: as it'll be, a little askew in the hand
    Item {
        id: ghost
        readonly property var t: B.info(pe.dragKind)
        readonly property var s: t ? t.sizes[0] : { w: 3, h: 2 }
        visible: pe.dragKind !== ""
        width: s.w * (pe.grid.cell + pe.grid.gap) - pe.grid.gap; height: s.h * (pe.grid.cell + pe.grid.gap) - pe.grid.gap
        x: pe.dragAt.x - width / 2; y: pe.dragAt.y - height / 2; z: 20
        rotation: Theme.still ? 0 : -2
        Rectangle { anchors.fill: parent; radius: Theme.r(8); color: pe.dragKind === "note" ? "#ffe68a" : Theme.panel; border.width: 1; border.color: Theme.line }
        Loader { anchors.fill: parent; active: pe.dragKind !== ""; sourceComponent: BlockFace { preview: true; block: ({ id: "drag", kind: pe.dragKind, w: ghost.s.w, h: ghost.s.h, cfg: {}, items: [] }) } }
    }

    // ---- Panel settings
    Sheet {
        id: ps
        z: 9
        visible: pe.panelShown
        width: 460; height: Math.min(psCol.implicitHeight, pe.height - 80)
        x: Math.max(8, Math.min(pe.width - width - 8, pe.edgeNow === "left" ? (pe.listShown ? listBox.x + listBox.width : pe.panelBox.x + pe.panelBox.width) + 14 : pe.edgeNow === "right" ? pe.panelBox.x - width - 14 : pe.width * 0.646 - width / 2))
        y: Math.max(topBar.y + 60, Math.min(pe.height - height - 8, pe.edgeNow === "top" ? pe.panelBox.y + pe.panelBox.height + 74 : pe.edgeNow === "bottom" ? pe.panelBox.y - height - 30 : (pe.height - height) / 2))
        clip: true
        Flickable {
            anchors.fill: parent; contentHeight: psCol.implicitHeight; boundsBehavior: Flickable.StopAtBounds
            ColumnLayout {
                id: psCol
                width: parent.width; spacing: 0
                RowLayout {
                    Layout.fillWidth: true; Layout.margins: 7; Layout.leftMargin: 15
                    Words { Layout.fillWidth: true; text: pe.mainPanel ? "Panel settings" : "Panel settings: " + draft.barTitle().toLowerCase(); font.weight: Font.DemiBold }
                    Hot {
                        implicitWidth: 30; implicitHeight: 30
                        opacity: pe.mainPanel ? 0.4 : 1
                        tip: pe.mainPanel ? "The main panel stays: it has your apps and Game Mode" : "Take this panel away"
                        onPicked: { if (pe.mainPanel) { SettingsNav.toast(tip + ". Auto hide puts it out of the way"); return; } const id = pe.panelId; pe.panelId = "main"; draft.removePanel(id); }
                        Icon { anchors.centerIn: parent; name: "trash"; size: 17; color: Theme.text }
                    }
                    Hot { implicitWidth: 30; implicitHeight: 30; tip: "Close Panel settings"; onPicked: pe.panelShown = false; Cross { anchors.centerIn: parent } }
                }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
                Head { text: "Where it sits" }
                RowLayout { Layout.fillWidth: true; Layout.leftMargin: 14; Layout.rightMargin: 14; spacing: 7
                    Repeater { model: [["top", "Top"], ["left", "Left"], ["right", "Right"], ["bottom", "Bottom"]]
                        delegate: Pic { required property var modelData; t: modelData[1]; side: modelData[0]; on: pe.edgeNow === modelData[0]; onPicked: pe.onPanel(() => draft.setBarEdge(modelData[0])) } } }
                Head { text: "How long" }
                RowLayout { Layout.fillWidth: true; Layout.leftMargin: 14; Layout.rightMargin: 14; spacing: 7
                    Pic { t: "Fill"; on: pe.lenNow === "full"; onPicked: pe.setLen("full") }
                    Pic { t: "Fit"; share: 0.5; on: pe.lenNow === "fit"; onPicked: pe.setLen("fit") }
                    Pic { t: "Custom"; share: 0.62; mid: false; on: pe.lenNow === "own"; onPicked: pe.setLen("own") } }
                RowLayout {
                    visible: pe.lenNow === "own" && pe.look.len === "pct"
                    Layout.fillWidth: true; Layout.leftMargin: 26; Layout.rightMargin: 26; Layout.topMargin: 8
                    Words { text: "Length"; Layout.fillWidth: true }
                    Slide { from: 20; to: 100; value: pe.look.lenV; onMoved: v => pe.onPanel(() => draft.setBarLenV(v)) }
                    Words { text: pe.look.lenV + "%"; color: Theme.muted; Layout.preferredWidth: 38; horizontalAlignment: Text.AlignRight }
                }
                Head { text: "Hiding" }
                RowLayout { Layout.fillWidth: true; Layout.leftMargin: 14; Layout.rightMargin: 14; spacing: 7
                    Pic { t: "Always there"; on: pe.hideNow === "off"; onPicked: pe.setHide("off") }
                    Pic { t: "Auto hide"; thin: true; on: pe.hideNow === "on"; onPicked: pe.setHide("on") }
                    Pic { t: "Dodge windows"; faint: true; on: pe.hideNow === "dodge"; onPicked: pe.setHide("dodge") } }
                Rectangle {
                    Layout.fillWidth: true; Layout.margins: 14; Layout.topMargin: 12
                    implicitHeight: 174; radius: Theme.r(5); color: Theme.panel2; border.width: 1; border.color: Theme.line
                    Column {
                        anchors.fill: parent
                        Row_ { t: "Height"
                            Slide { from: 28; to: 96; value: pe.highNow; onMoved: v => pe.onPanel(() => draft.setThick(v)) }
                            Words { text: pe.highNow; Layout.preferredWidth: 26; horizontalAlignment: Text.AlignRight } }
                        Row_ { t: "Floating"
                            Hot { implicitWidth: 42; implicitHeight: 22; radius: 11; tip: "Floating, " + (pe.floatsNow ? "on" : "off"); border.width: 0; color: pe.floatsNow ? Theme.accent : Theme.panel3; onPicked: pe.setFloats(!pe.floatsNow)
                                Rectangle { width: 18; height: 18; radius: 9; y: 2; x: pe.floatsNow ? 22 : 2; color: "#ffffff"; Behavior on x { enabled: !Theme.still; NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } } } } }
                        Row_ { t: "See-through"; last: true
                            Hot {
                                id: seeB
                                readonly property var words: ({ free: "When no window touches", always: "Always", never: "Never" })
                                implicitWidth: seeR.implicitWidth + 26; implicitHeight: 32; color: Theme.panel3; tip: "See-through: " + words[pe.seeNow]
                                onPicked: { const p = mapToItem(null, 0, height + 4); if (DeskState.popMenu) DeskState.popMenu.popup(pe.screen, p.x, p.y, { title: "" }, ["free", "always", "never"].map(v => ({ label: words[v], checked: pe.seeNow === v, run: () => pe.onPanel(() => draft.setBarKey("seeWhen", v)) }))); }
                                Row { id: seeR; anchors.centerIn: parent; spacing: 9; Words { text: seeB.words[pe.seeNow] } Icon { anchors.verticalCenter: parent.verticalCenter; name: "chevd"; size: 14; color: Theme.text } }
                            } }
                    }
                }
            }
        }
    }
    component Head: Words { Layout.leftMargin: 15; Layout.topMargin: 14; Layout.bottomMargin: 7; color: Theme.muted }
    component Row_: Item {
        id: rw
        property string t
        property bool last: false
        default property alias stuff: rwR.data
        width: parent ? parent.width : 0; height: 58
        Words { x: 30; anchors.verticalCenter: parent.verticalCenter; text: rw.t; font.weight: Font.DemiBold }
        RowLayout { id: rwR; anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } spacing: 12 }
        Rectangle { visible: !rw.last; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
    }
    // a small picture of a screen with its panel
    component Pic: Hot {
        id: pc
        property string t
        property string side: "bottom"
        property real share: 1
        property bool mid: true
        property bool thin: false
        property bool faint: false
        readonly property bool down: side === "left" || side === "right"
        tip: t
        Layout.fillWidth: true; Layout.preferredWidth: 10
        implicitHeight: 75
        color: on ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.3) : Theme.panel2
        border.width: 1; border.color: on ? Theme.accent : Theme.line
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter; y: 9; width: 58; height: 34; radius: 3
            color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.14)
            Rectangle {
                color: Theme.accent; opacity: pc.faint ? 0.5 : 1
                width: pc.down ? 6 : parent.width * pc.share; height: pc.down ? parent.height : pc.thin ? 2 : 6
                x: pc.side === "right" ? parent.width - width : pc.down || !pc.mid ? 0 : (parent.width - width) / 2
                y: pc.side === "bottom" ? parent.height - height : 0
            }
        }
        Words { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 7 } text: pc.t; font.pixelSize: 13 }
    }
    component Slide: Hot {
        id: sl
        property real from: 0
        property real to: 100
        property real value: 0
        signal moved(int v)
        tip: "Slider, " + Math.round(value)
        implicitWidth: 130; implicitHeight: 24; color: "transparent"; border.width: 0
        // Enter: one step up, round to the start again
        onPicked: moved(value + 4 > to ? from : value + 4)
        readonly property real f: Math.max(0, Math.min(1, (value - from) / (to - from)))
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 5; radius: 2.5; color: Theme.panel3; Rectangle { width: parent.width * sl.f; height: 5; radius: 2.5; color: Theme.accent } }
        Rectangle { x: sl.f * (parent.width - 18); anchors.verticalCenter: parent.verticalCenter; width: 18; height: 18; radius: 9; color: "#ffffff"; border.width: 1; border.color: Theme.line }
        MouseArea {
            anchors.fill: parent; preventStealing: true
            function put(x) { const v = Math.round(sl.from + Math.max(0, Math.min(1, x / width)) * (sl.to - sl.from)); if (v !== Math.round(sl.value)) sl.moved(v); }
            onPressed: m => put(m.x)
            onPositionChanged: m => { if (pressed) put(m.x); }
        }
    }

    IpcHandler {
        target: "plasmaedit"
        function state(): string { return JSON.stringify({ blocks: pe.here.length, picked: pe.picked, list: pe.list.length, panel: pe.panelNow, edge: pe.edgeNow, len: pe.lenNow, hide: pe.hideNow, high: pe.highNow, floats: pe.floatsNow, see: pe.seeNow, undo: pe.undoList.length, box: [pe.panelBox.x, pe.panelBox.y, pe.panelBox.width, pe.panelBox.height] }); }
        function add(kind: string): void { pe.add(kind); }
        function hide(v: string): void { pe.setHide(v); }
        function edge(v: string): void { pe.onPanel(() => draft.setBarEdge(v)); }
        function undo(): void { pe.undo(); }
        function done(): void { pe.finish(); }
    }
}
