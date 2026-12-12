// Hearth Files' Home made of blocks (the Mantel overhaul, desk-10: docs/mockups/mantel-overhaul/desk-10-inapp.png,
// checklist docs/mockups/checklists/mantel-overhaul.md). The one block system's surface "app.hearth-files.home"
// (every room's; blocks.js FILES_HOME): until you edit it, Files' own (Quick access, the drive, Recent, Downloads,
// New pictures: blocks.js READY.files). Editing Home: "Editing Home", a − on each block, the picked one ringed with a
// size grip, Undo, Done, "+ add a block here (Y on the controller)", and the gallery "Blocks for Files' Home" (Files'
// own, From other apps, Your AI), Put back Files' Home, and where Files' blocks can go. The same sizes, grips, stacks,
// undo and controller keys as the desktop (blocks.js: snapSize, sizeStep, moveTo/makeRoom, makeStack, history,
// keyAction). Nothing is written until Done, and then only what changed (BlockStore.keep: red flag 9).
// Drawn by FileManager.qml behind a Loader: if this can't load, Files' own Home (Quick access and Recent) shows.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "blocks.js" as B

Item {
    id: fh
    property var fm: null                    // the Files window (FileManager.qml)
    property var keysItem: null
    readonly property string surf: B.FILES_HOME
    readonly property var rec: { void BlockStore.rev; return BlockStore.surface("*", surf); }
    readonly property bool own: rec.blocks.length > 0 || rec.own === true
    readonly property var saved: own ? rec.blocks : B.ready("files")
    property bool editing: false
    property var draft: []
    property var hist: B.history()
    property string picked: ""               // the ringed block
    property bool holding: false             // picked up (A): the D-pad moves it
    property bool gallery: false
    property string galTab: "own"
    property int galAt: 0
    readonly property var blocks: B.fitLayout(editing ? draft : saved, cols, 60)
    readonly property int cols: 8
    readonly property real gap: 16
    // The gallery sits beside the blocks, never on top of them (desk-10: the window wide, the gallery beside it).
    // Under 1100 px the blocks step back (drawn smaller, the same layout, like the desktop's editor) to make room;
    // under 700 px (a handheld at 150 %) the gallery is a sheet on the lower half and the blocks scroll above it.
    readonly property bool galOpen: editing && gallery
    readonly property bool galBelow: galOpen && width < 700
    readonly property real side: !galOpen || galBelow ? 0 : width > 1100 ? 470 : Math.max(300, Math.min(420, width * 0.38))
    readonly property real step: side > 0 && width <= 1100 ? (width - side) / width : 1
    // 8 roomy columns from the whole width (the step back scales them, it doesn't squeeze them)
    readonly property real fullW: width - (side > 0 && width > 1100 ? side : 0)
    readonly property real cw: Math.max(40, (fullW - 28 - (cols - 1) * gap) / cols)
    readonly property real ch: Math.max(84, Math.min(124, cw * 0.95))
    // the faces read from the cell, not the window: about the board's size in a normal Files window (red flag 16)
    readonly property real faceK: Math.max(0.72, Math.min(1.0, cw / 112))
    readonly property var grid: ({ cols: cols, rows: 60 })
    readonly property var go: { void BlockStore.rev; return B.goOf(BlockStore.raw, "hearth-files"); }
    readonly property bool shown: visible && !!fm && fm.atHome

    onShownChanged: FilesHomeData.opener = shown ? (p => { if (p.indexOf("hearth:tag:") === 0) fm.runTagSearch(p.slice(11)); else fm.navigate(p, ""); }) : null
    Component.onDestruction: if (FilesHomeData.opener) FilesHomeData.opener = null

    // ---- editing
    function startEdit() { draft = B.clone(saved); hist = B.history(); picked = draft.length ? draft[0].id : ""; holding = false; editing = true; gallery = false; }
    function change(next) { hist = B.remember(hist, draft); draft = next; }
    function done() {
        if (JSON.stringify(draft) !== JSON.stringify(saved) || !own) BlockStore.keep("*", surf, draft, null);
        editing = false; gallery = false; holding = false;
    }
    function undoOne() { const u = B.undo(hist, draft); if (u) { hist = u.h; draft = u.state; } }
    function redoOne() { const u = B.redo(hist, draft); if (u) { hist = u.h; draft = u.state; } }
    function remove(id) { change(draft.filter(b => b.id !== id)); if (picked === id) picked = draft.length ? draft[0].id : ""; }
    function add(kind) {
        const t = B.info(kind);
        if (!t) return;
        const s = B.findSpot(draft, t.sizes[0].w, t.sizes[0].h, cols, 60, 0, 1);
        const b = { id: B.newId(Date.now(), Math.random()), kind: kind, page: 0, x: s.x, y: s.y, w: t.sizes[0].w, h: t.sizes[0].h, float: false, items: [], cfg: {}, from: null };
        change(draft.concat([b]));
        picked = b.id;
    }
    function putBack() { change(B.ready("files")); picked = draft.length ? draft[0].id : ""; }
    function moveBy(dx, dy) { const b = draft.find(x => x.id === picked); if (b) change(B.moveTo(draft, b.id, b.x + dx, b.y + dy, cols, 60, 0).blocks); }
    function sizeBy(dir) {
        const b = draft.find(x => x.id === picked);
        if (!b) return;
        const s = B.sizeStep(b.kind, b.w, b.h, dir);
        if (s) change(B.resize(draft, b.id, s.w, s.h, cols, 60).blocks);
    }
    function setGo(place, v) {
        const g = Object.assign({}, go); g[place] = v;
        BlockStore.applyChanges({ "go:hearth-files": g });
    }
    // keys (Files' own keys pass these on while Home shows): returns true when used
    function key(e) {
        const ctrl = (e.modifiers & Qt.ControlModifier) !== 0, shift = (e.modifiers & Qt.ShiftModifier) !== 0;
        const names = { [Qt.Key_Up]: "up", [Qt.Key_Down]: "down", [Qt.Key_Left]: "left", [Qt.Key_Right]: "right", [Qt.Key_Return]: "enter", [Qt.Key_Enter]: "enter",
                        [Qt.Key_Escape]: "escape", [Qt.Key_Delete]: "delete", [Qt.Key_Backspace]: "backspace", [Qt.Key_Menu]: "x", [Qt.Key_Z]: "z", [Qt.Key_PageUp]: "lb", [Qt.Key_PageDown]: "rb" };
        let k = names[e.key] || (e.key === Qt.Key_Y ? (ctrl ? "y-key" : "y") : "");
        if (!editing) {
            if (k === "y" && !ctrl) { startEdit(); gallery = true; return true; }
            return false;
        }
        if (gallery && galKey(k)) return true;
        const a = B.keyAction(k, holding, { shift: shift, ctrl: ctrl });
        switch (a.act) {
        case "focus": { const n = B.nearest(blocks, picked, a.dx, a.dy); if (n) picked = n; return true; }
        case "move": moveBy(a.dx, a.dy); return true;
        case "pick": holding = true; return true;
        case "drop": holding = false; return true;
        case "size": sizeBy(a.dir); return true;
        case "gallery": gallery = !gallery; galAt = 0; return true;
        case "undo": undoOne(); return true;
        case "redo": redoOne(); return true;
        case "remove": if (picked) remove(picked); return true;
        case "putback": undoOne(); holding = false; return true;
        case "done": if (gallery) gallery = false; else done(); return true;
        }
        return k !== "";
    }
    function galList() { return B.appGallery("hearth-files", galTab); }
    function galKey(k) {
        const l = galList(), tabs = ["own", "apps", "ai"];
        switch (k) {
        case "up": galAt = Math.max(0, galAt - 2); return true;
        case "down": galAt = Math.min(l.length - 1, galAt + 2); return true;
        case "left": galAt = Math.max(0, galAt - 1); return true;
        case "right": galAt = Math.min(l.length - 1, galAt + 1); return true;
        case "lb": case "rb": galTab = tabs[(tabs.indexOf(galTab) + (k === "rb" ? 1 : 2)) % 3]; galAt = 0; return true;
        case "enter": if (l[galAt]) add(l[galAt].id); return true;
        case "escape": case "y": gallery = false; return true;
        }
        return false;
    }

    Flickable {
        id: scroll
        anchors { fill: parent; rightMargin: fh.side; bottomMargin: fh.galBelow ? fh.height * 0.5 : 0 }
        contentHeight: body.height * fh.step + 40
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Item {
            id: body
            x: 14; y: 14
            width: (fh.step < 1 ? fh.width : scroll.width) - 28
            scale: fh.step
            transformOrigin: Item.TopLeft
            Behavior on scale { enabled: !Settings.reduceMotion; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
            height: head.height + 14 + area.height + (fh.editing ? addRow.height + 20 : 0)

            // ---- the head: Edit Home, or (editing) Editing Home · Undo · Done
            RowLayout {
                id: head
                width: parent.width
                height: 40
                spacing: 10
                Rectangle {
                    visible: fh.editing
                    implicitWidth: ehT.implicitWidth + 28; implicitHeight: 34; radius: 17; color: "#c8623a"
                    Text { id: ehT; anchors.centerIn: parent; text: "Editing Home"; color: "white"; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                }
                Item { Layout.fillWidth: true }
                FhPill { visible: fh.editing; label: "↶ Undo"; dim: fh.hist.past.length === 0; onPicked: fh.undoOne() }
                FhPill { visible: fh.editing; label: "Done"; strong: true; onPicked: fh.done() }
                FhPill { visible: !fh.editing; label: "Edit Home"; onPicked: fh.startEdit() }
            }

            // ---- the blocks
            Item {
                id: area
                y: head.height + 14
                width: parent.width
                height: fh.blocks.reduce((m, b) => Math.max(m, (b.y + b.h) * (fh.ch + fh.gap)), 0)
                Repeater {
                    model: fh.blocks
                    delegate: Item {
                        id: bk
                        required property var modelData
                        readonly property bool isPicked: fh.editing && fh.picked === modelData.id
                        x: modelData.x * (fh.cw + fh.gap); y: modelData.y * (fh.ch + fh.gap)
                        width: modelData.w * fh.cw + (modelData.w - 1) * fh.gap
                        height: modelData.h * fh.ch + (modelData.h - 1) * fh.gap
                        Behavior on x { enabled: !Settings.reduceMotion; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
                        Behavior on y { enabled: !Settings.reduceMotion; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
                        Rectangle {
                            id: card
                            anchors.fill: parent
                            radius: 26
                            color: Theme.tile
                            border.width: bk.isPicked ? 4 : 1
                            border.color: bk.isPicked ? "#ff8a3d" : Theme.tileEdge
                            clip: true
                            Rectangle { x: 26; width: parent.width - 52; y: 2; height: 2; radius: 1; color: Qt.rgba(1, 1, 1, 0.55) }
                            BlockFace {
                                anchors.fill: parent
                                fixedK: fh.faceK
                                block: bk.modelData
                                live: fh.shown
                                preview: fh.editing
                            }
                        }
                        // editing: press to pick, drag to move (others make room; onto the middle of another: a stack)
                        MouseArea {
                            id: mv
                            anchors.fill: parent
                            enabled: fh.editing
                            property point start
                            property point orig
                            cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                            onPressed: m => { fh.picked = bk.modelData.id; start = mapToItem(area, m.x, m.y); orig = Qt.point(bk.x, bk.y); }
                            onPositionChanged: m => { if (!pressed) return; const p = mapToItem(area, m.x, m.y); bk.x = orig.x + p.x - start.x; bk.y = orig.y + p.y - start.y; }
                            function rebind() { bk.x = Qt.binding(() => bk.modelData.x * (fh.cw + fh.gap)); bk.y = Qt.binding(() => bk.modelData.y * (fh.ch + fh.gap)); }
                            onReleased: m => {
                                const p = mapToItem(area, m.x, m.y);
                                const nx = Math.round(bk.x / (fh.cw + fh.gap)), ny = Math.round(bk.y / (fh.ch + fh.gap));
                                rebind();
                                const onto = fh.blocks.find(o => o.id !== bk.modelData.id && p.x > o.x * (fh.cw + fh.gap) + o.w * fh.cw * 0.3 && p.x < o.x * (fh.cw + fh.gap) + o.w * fh.cw * 0.7
                                                              && p.y > o.y * (fh.ch + fh.gap) + o.h * fh.ch * 0.3 && p.y < o.y * (fh.ch + fh.gap) + o.h * fh.ch * 0.7);
                                if (onto && Math.hypot(p.x - start.x, p.y - start.y) > 30) {
                                    const s = B.makeStack(fh.draft, onto.id, bk.modelData.id, B.newId(Date.now(), Math.random()));
                                    if (s) { fh.change(s); SettingsNav.toast("Made a stack: they take turns"); return; }
                                }
                                if (nx !== bk.modelData.x || ny !== bk.modelData.y) fh.change(B.moveTo(fh.draft, bk.modelData.id, nx, ny, fh.cols, 60, 0).blocks);
                            }
                        }
                        // − takes it away (Undo brings it back)
                        Rectangle {
                            visible: fh.editing
                            x: -10; y: -10
                            width: 30; height: 30; radius: 15; color: "white"
                            border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.15)
                            Accessible.role: Accessible.Button
                            Accessible.name: "Take away " + (B.info(bk.modelData.kind) || { name: "this block" }).name
                            Text { anchors.centerIn: parent; text: "−"; color: "#1b1b1b"; font.pixelSize: 18; font.bold: true }
                            MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: fh.remove(bk.modelData.id) }
                        }
                        // the size grip (the picked one): snaps to the block's own sizes; Alt: any size
                        Rectangle {
                            visible: bk.isPicked
                            x: parent.width - 30; y: parent.height - 30
                            width: 40; height: 40; radius: 20; color: "#ff8a3d"
                            Accessible.name: "Size"
                            Text { anchors.centerIn: parent; text: "⤡"; color: "white"; font.pixelSize: 18 }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.SizeFDiagCursor
                                onReleased: m => {
                                    const p = mapToItem(area, m.x, m.y);
                                    const w = (p.x - bk.x + fh.gap) / (fh.cw + fh.gap), h = (p.y - bk.y + fh.gap) / (fh.ch + fh.gap);
                                    const s = B.snapSize(bk.modelData.kind, w, h, (m.modifiers & Qt.AltModifier) !== 0, fh.grid);
                                    if (s.w !== bk.modelData.w || s.h !== bk.modelData.h) fh.change(B.resize(fh.draft, bk.modelData.id, s.w, s.h, fh.cols, 60).blocks);
                                }
                            }
                        }
                    }
                }
            }

            // ---- + add a block here (Y on the controller)
            Rectangle {
                id: addRow
                visible: fh.editing
                y: area.y + area.height + 20
                width: parent.width; height: 70; radius: 22
                color: addMa.containsMouse ? Qt.rgba(1, 1, 1, 0.08) : "transparent"
                border.width: 2; border.color: Qt.rgba(1, 1, 1, 0.35)
                Text { anchors.centerIn: parent; text: "+ add a block here (Y on the controller)"; color: Theme.text; font.family: Theme.font; font.pixelSize: 16 }
                MouseArea { id: addMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { fh.gallery = true; fh.galAt = 0; } }
            }
        }
    }

    // ---- Blocks for Files' Home
    Rectangle {
        id: gal
        visible: fh.editing && fh.gallery
        anchors { right: parent.right; bottom: parent.bottom; margins: 8 }
        width: fh.galBelow ? fh.width - 16 : fh.side - 16
        height: fh.galBelow ? fh.height * 0.5 - 16 : fh.height - 16
        radius: 30
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.94)
        border.width: 1; border.color: Theme.tileEdge
        MouseArea { anchors.fill: parent }
        Flickable {
            anchors { fill: parent; margins: 20 }
            contentHeight: galCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ColumnLayout {
                id: galCol
                width: parent.width
                spacing: 14
                Text { text: "Blocks for Files' Home"; color: Theme.text; font.family: Theme.font; font.pixelSize: 24; font.weight: Font.Bold }
                Row {
                    spacing: 8
                    Repeater {
                        model: [{ id: "own", t: "Files' own" }, { id: "apps", t: "From other apps" }, { id: "ai", t: "Your AI" }]
                        delegate: FhPill { required property var modelData; label: modelData.t; strong: fh.galTab === modelData.id; onPicked: { fh.galTab = modelData.id; fh.galAt = 0; } }
                    }
                }
                GridLayout {
                    Layout.fillWidth: true
                    columns: gal.width >= 400 ? 2 : 1
                    columnSpacing: 10; rowSpacing: 10
                    Repeater {
                        model: fh.galList()
                        delegate: Rectangle {
                            id: gcard
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            implicitHeight: 56; radius: 18
                            color: gcMa.containsMouse ? Theme.tileOver : Theme.tile
                            border.width: fh.galAt === index && SettingsNav.input !== "mouse" ? 2 : 1
                            border.color: fh.galAt === index && SettingsNav.input !== "mouse" ? Theme.accent : Theme.tileEdge
                            transform: GelPress { pressed: gcMa.pressed; item: gcard }
                            RowLayout {
                                anchors { fill: parent; leftMargin: 14; rightMargin: 10 }
                                spacing: 10
                                Icon { name: gcard.modelData.icon; size: 22 }
                                ColumnLayout {
                                    Layout.fillWidth: true; spacing: 0
                                    Text { Layout.fillWidth: true; text: gcard.modelData.name; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                                    Text { Layout.fillWidth: true; text: gcard.modelData.line; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                                }
                            }
                            MouseArea { id: gcMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { fh.galAt = gcard.index; fh.add(gcard.modelData.id); } }
                        }
                    }
                }
                Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "The same sizes, grips, stacks, undo and controller keys as the desktop. Apps put back their own Home with one press."; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                FhPill { label: "Put back Files' Home"; onPicked: fh.putBack() }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.tileEdge }
                Text { text: "WHERE FILES' BLOCKS CAN GO"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4 }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    Repeater {
                        model: B.GO_PLACES
                        delegate: FhPill { required property var modelData; readonly property bool on: fh.go[modelData.id] !== false; label: modelData.t + (on ? " ✓" : ""); dim: !on; onPicked: fh.setGo(modelData.id, !on) }
                    }
                    FhPill { readonly property bool on: fh.go.lock !== "off"; label: on ? "Lock screen: counts only" : "Lock screen: none"; dim: !on; onPicked: fh.setGo("lock", on ? "off" : "counts") }
                }
                MenuHints { visible: SettingsNav.input === "pad"; model: [{ b: "A", t: "Add" }, { b: "LB RB", t: "Kinds" }, { b: "B", t: "Back" }] }
            }
        }
    }

    component FhPill: Rectangle {
        id: fp
        property string label
        property bool strong: false
        property bool dim: false
        signal picked()
        implicitWidth: fpT.implicitWidth + 28; implicitHeight: 36; radius: 18
        color: strong ? "white" : fpMa.containsMouse ? Theme.tileOver : Theme.tile
        border.width: strong ? 0 : 1; border.color: Theme.tileEdge
        opacity: dim ? 0.6 : 1
        Accessible.role: Accessible.Button
        Accessible.name: label
        transform: GelPress { pressed: fpMa.pressed; item: fp }
        Text { id: fpT; anchors.centerIn: parent; text: fp.label; color: fp.strong ? "#1b1b1b" : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: fp.strong ? Font.DemiBold : Font.Normal }
        MouseArea { id: fpMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: fp.picked() }
    }
}
