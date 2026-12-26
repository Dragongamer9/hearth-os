// The Mac theme's widgets (docs/mockups/whole-themes/mac-3-yours): the gallery along the bottom (search, each kind of
// widget, what it looks like in each of its sizes), a minus on every widget on the desktop, and a dashed place where the
// one in your hand would land. What it changes: DeskBlocks.qml (kept at once; Ctrl+Z takes it back).
//   Mouse and touch: drag one onto the desktop, or press it; drag the ones there to move them; right-click for its sizes.
//   Keyboard / controller: arrows, Enter (A) adds; Tab (LB / RB) between the kinds, the cards and the desktop; there Enter
//   picks one up and puts it down, Menu (X) its sizes, Delete takes it out; typing (Y) searches; Esc (B) back, then Done.
// Loaded by Blocks.qml by file name: if it can't load, Hearth's own editor opens instead.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "blocks.js" as B

PanelWindow {
    id: me
    property var blocks: null              // Blocks.qml
    property string screenName: ""
    screen: Quickshell.screens.find(s => s.name === screenName) || MainScreen.screen
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-mac-widgets"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"

    DeskBlocks { id: desk; blocks: me.blocks; screen: me.screen; topRow: true; fromLeft: true; nameOf: k => me.nameOf(k); onAdded: id => me.picked = id; onGone: id => { if (me.picked === id) { me.picked = ""; me.holding = false; } } }
    function start(pick, panel) { picked = pick; }
    function finish() { if (blocks) blocks.stopEdit(); }
    Component.onCompleted: keys.forceActiveFocus()

    readonly property var macName: ({ clock: "Clock", battery: "Batteries", printer: "3D printers", pcs: "Your devices", fixlist: "Lists", note: "Notes", photos: "Photos", media: "Music", folder: "Folders", colour: "Colors", thispc: "This PC", continue: "Games" })
    function nameOf(k) { const t = B.info(k); return macName[k] || (t ? t.name : "Widget"); }
    readonly property var first: ["calendar", "weather", "battery", "printer", "note", "fixlist", "pcs", "clock", "photos", "media", "thispc", "timer", "continue"]
    readonly property var tints: ["#ea6a7c", "#5b9df0", "#6fb96a", "#e8c552", "#ee9a4b", "#46bfa8", "#8d7bea", "#6cbbe4", "#ee6a7c", "#93a0ab"]
    property string query: ""
    property string kind: ""               // "" = all of them
    readonly property var kinds: {
        const q = query.toLowerCase().trim(), l = B.CATALOG.filter(t => !t.hidden && t.id !== "own" && !t.app);
        return first.map(id => l.find(t => t.id === id)).filter(t => !!t).concat(l.filter(t => first.indexOf(t.id) < 0))
            .filter(t => !q || (nameOf(t.id) + " " + t.name + " " + t.line).toLowerCase().indexOf(q) >= 0);
    }
    // the cards: one of each, or the one kind in every size it has
    readonly property var cards: { const t = kinds.find(x => x.id === kind); return t ? t.sizes.map(s => ({ kind: t.id, w: s.w, h: s.h })) : kinds.map(x => { const s = (x.id === "calendar" ? x.sizes.find(q => q.name === "small") : null) || (x.id === "battery" ? x.sizes.find(q => q.name === "medium") : null) || x.sizes[0]; return { kind: x.id, w: s.w, h: s.h }; }); }

    // ---- what the keys are on: the kinds, the cards, or the desktop's own
    property string zone: "cards"
    property int cardAt: 0
    property string picked: ""
    property bool holding: false
    onCardsChanged: cardAt = Math.max(0, Math.min(cardAt, cards.length - 1))
    readonly property var cur: desk.here.find(b => b.id === picked) || null
    readonly property bool ringed: SettingsNav.input !== "mouse"

    // ---- one in your hand: from the gallery, or from the desktop
    property var hand: null                // {kind, w, h, id?}
    property point handAt: Qt.point(0, 0)
    readonly property real step: desk.grid.cell + desk.grid.gap
    readonly property var land: {
        if (!hand) return null;
        const w = hand.w * step - desk.grid.gap, h = hand.h * step - desk.grid.gap;
        const x = Math.max(0, Math.min(desk.grid.cols - hand.w, Math.round((handAt.x - w / 2 - desk.grid.x0) / step))), y = Math.max(0, Math.min(desk.grid.rows - hand.h, Math.round((handAt.y - h / 2 - desk.grid.y0) / step)));
        return { x: x, y: y, w: hand.w, h: hand.h };
    }
    readonly property bool overSheet: !!hand && !hand.id && handAt.y > sheet.y && handAt.x > sheet.x && handAt.x < sheet.x + sheet.width
    function letGo() {
        const h = hand, l = land, no = overSheet;
        hand = null; BlockStore.moving = null;
        if (!h || !l || no) return;
        if (h.id) desk.move(h.id, l.x, l.y); else desk.add(h.kind, { x: l.x, y: l.y }, { w: h.w, h: h.h });
    }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: e => {
            e.accepted = true;
            const d = { [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1] }[e.key], b = me.cur;
            if (d) {
                if (me.zone === "desk") {
                    if (b && me.holding) desk.move(b.id, b.x + d[0], b.y + d[1]);
                    else { const n = B.nearest(desk.here, me.picked, d[0], d[1]); if (n === me.picked && d[1] > 0) me.zone = "cards"; else me.picked = n; }
                } else if (me.zone === "kinds") {
                    if (d[0] > 0) me.zone = "cards";
                    else if (d[1]) { const l = [""].concat(me.kinds.map(k => k.id)), i = Math.max(0, Math.min(l.length - 1, l.indexOf(me.kind) + d[1])); me.kind = l[i]; kindList.positionViewAtIndex(i, ListView.Contain); }
                } else if (d[1] < 0) { if (desk.here.length) { me.zone = "desk"; if (!b) me.picked = desk.here[0].id; } }
                else if (d[0]) { if (d[0] < 0 && me.cardAt === 0) me.zone = "kinds"; else { me.cardAt = Math.max(0, Math.min(me.cards.length - 1, me.cardAt + d[0])); cardList.positionViewAtIndex(me.cardAt, ListView.Contain); } }
            }
            else if (e.key === Qt.Key_Z && (e.modifiers & Qt.ControlModifier)) desk.undo();
            else if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) { const l = desk.here.length ? ["kinds", "cards", "desk"] : ["kinds", "cards"]; me.zone = l[(l.indexOf(me.zone) + (e.key === Qt.Key_Tab ? 1 : l.length - 1)) % l.length]; if (me.zone === "desk" && !b) me.picked = desk.here[0].id; }
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                if (me.zone === "desk") me.holding = b ? !me.holding : false;
                else if (me.zone === "kinds") me.zone = "cards";
                else { const c = me.cards[me.cardAt]; if (c) desk.add(c.kind, null, { w: c.w, h: c.h }); }
            }
            else if (e.key === Qt.Key_Menu && me.zone === "desk" && b) desk.settingsOf(b, own.itemOf(b.id) || sheet);
            else if (e.key === Qt.Key_Delete && me.zone === "desk" && b) desk.takeOut(b.id);
            else if (e.key === Qt.Key_Backspace) me.query = me.query.slice(0, -1);
            else if (e.key === Qt.Key_Escape) { if (me.holding) me.holding = false; else if (me.query !== "") me.query = ""; else if (me.kind !== "") me.kind = ""; else me.finish(); }
            else if (e.text && e.text.length === 1 && e.text >= " " && !(e.modifiers & Qt.ControlModifier)) { me.kind = ""; me.zone = "cards"; me.query += e.text; }
            else e.accepted = false;
        }
    }
    MouseArea { anchors.fill: parent; onClicked: { me.picked = ""; me.holding = false; } }

    component Words: Text { color: Theme.text; font.family: Theme.font; font.pixelSize: 15; elide: Text.ElideRight }
    component DoneB: Rectangle {
        signal picked()
        implicitWidth: 74; implicitHeight: 33; radius: 10; color: dma.containsMouse ? Qt.lighter(Theme.accent, 1.1) : Theme.accent
        Accessible.role: Accessible.Button; Accessible.name: "Done"
        Words { anchors.centerIn: parent; text: "Done"; color: Theme.accentInk; font.weight: Font.DemiBold; font.pixelSize: 14 }
        MouseArea { id: dma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: parent.picked() }
    }

    // ---- where it would land
    Canvas {
        readonly property var r: me.land && !me.overSheet ? B.rect({ x: me.land.x, y: me.land.y, w: me.land.w, h: me.land.h }, desk.grid) : null
        visible: !!r
        x: r ? r.x : 0; y: r ? r.y : 0; width: r ? r.w : 10; height: r ? r.h : 10
        onWidthChanged: requestPaint(); onHeightChanged: requestPaint(); onVisibleChanged: requestPaint()
        onPaint: { const g = getContext("2d"); g.reset(); g.strokeStyle = "rgba(255,255,255,0.8)"; g.lineWidth = 2; g.setLineDash([8, 7]); g.beginPath(); g.roundedRect(1.5, 1.5, width - 3, height - 3, 22, 22); g.stroke(); }
        Text { anchors.centerIn: parent; text: "Drop it here"; color: "white"; font.family: Theme.font; font.pixelSize: 17; style: Text.Raised; styleColor: "#60000000" }
    }

    // ---- the ones on the desktop
    Repeater {
        id: own
        function itemOf(id) { for (let i = 0; i < count; i++) if (itemAt(i) && itemAt(i).modelData === id) return itemAt(i); return null; }
        model: desk.hereKey === "" ? [] : desk.hereKey.split("|")
        delegate: Item {
            id: bx
            required property string modelData
            readonly property var block: desk.here.find(b => b.id === modelData) || null
            readonly property var r: block ? B.rect(block, desk.grid) : { x: 0, y: 0, w: 0, h: 0 }
            readonly property bool held: !!me.hand && me.hand.id === modelData
            readonly property bool lit: me.zone === "desk" && me.picked === modelData && me.ringed
            x: held ? me.handAt.x - r.w / 2 : r.x; y: held ? me.handAt.y - r.h / 2 : r.y; width: r.w; height: r.h; z: held ? 6 : 1
            Rectangle { visible: bx.lit; anchors { fill: parent; margins: -5 } radius: 26; color: "transparent"; border.width: 3; border.color: me.holding ? Theme.text : Theme.accent }
            MouseArea {
                anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton; preventStealing: true
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                property point from
                onPressed: m => { me.picked = bx.modelData; from = Qt.point(m.x, m.y); }
                onPositionChanged: m => {
                    if (!(pressedButtons & Qt.LeftButton) || !bx.block || !me.hand && Math.abs(m.x - from.x) + Math.abs(m.y - from.y) < 6) return;
                    const p = mapToItem(null, m.x, m.y);
                    me.handAt = Qt.point(p.x + bx.r.w / 2 - from.x, p.y + bx.r.h / 2 - from.y);
                    if (!me.hand) me.hand = { kind: bx.block.kind, w: bx.block.w, h: bx.block.h, id: bx.modelData };
                    BlockStore.moving = { id: bx.modelData, x: Math.round(me.handAt.x - bx.r.w / 2), y: Math.round(me.handAt.y - bx.r.h / 2), w: bx.r.w, h: bx.r.h };
                }
                onReleased: m => { if (me.hand) me.letGo(); else if (m.button === Qt.RightButton) desk.settingsOf(bx.block, bx); }
                onCanceled: { me.hand = null; BlockStore.moving = null; }
            }
            Rectangle {   // the minus
                x: -8; y: -8; width: 27; height: 27; radius: 13.5; color: "white"; border.width: 1; border.color: "#30000000"
                Accessible.role: Accessible.Button; Accessible.name: "Take " + (bx.block ? me.nameOf(bx.block.kind) : "it") + " out"
                Rectangle { anchors.centerIn: parent; width: 11; height: 2.4; radius: 1.2; color: "#1c1c1e" }
                MouseArea { anchors { fill: parent; margins: -6 } cursorShape: Qt.PointingHandCursor; onClicked: desk.takeOut(bx.modelData) }
            }
        }
    }

    // ---- the gallery
    Rectangle {
        id: sheet
        width: Math.min(1420, me.width - 32); height: Math.min(340, me.height * 0.42)
        x: Math.round((me.width - width) / 2)
        // slides down out of the way while one is on its way to the desktop
        y: me.height - Math.max(DeskState.bottomInset, 12) - 14 - height + (me.hand && !me.overSheet ? height * 0.72 : 0)
        Behavior on y { enabled: !Theme.still; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
        z: 5
        radius: 24; color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.94); border.width: 1; border.color: Theme.line
        clip: true
        MouseArea { anchors.fill: parent }
        RowLayout {
            anchors.fill: parent; spacing: 0
            ColumnLayout {
                Layout.preferredWidth: 230; Layout.maximumWidth: 230; Layout.fillHeight: true; Layout.margins: 14; Layout.topMargin: 18
                spacing: 12
                Rectangle {
                    Layout.fillWidth: true; implicitHeight: 33; radius: 9; color: Theme.panel3
                    Icon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 16; color: Theme.text }
                    Words { x: 36; width: parent.width - 44; anchors.verticalCenter: parent.verticalCenter; text: me.query === "" ? "Search widgets" : me.query; color: me.query === "" ? Theme.muted : Theme.text; font.pixelSize: 14 }
                }
                ListView {
                    id: kindList
                    Layout.fillWidth: true; Layout.fillHeight: true
                    clip: true; spacing: 3; boundsBehavior: Flickable.StopAtBounds
                    model: [{ id: "", icon: "sparkle" }].concat(me.kinds)
                    delegate: Rectangle {
                        id: kr
                        required property var modelData
                        required property int index
                        readonly property bool on: me.kind === modelData.id
                        width: ListView.view.width; height: 36; radius: 9
                        color: on ? Theme.panel3 : kma.containsMouse ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.06) : "transparent"
                        border.width: on && me.zone === "kinds" && me.ringed ? 2 : 0; border.color: Theme.accent
                        Rectangle { x: 9; anchors.verticalCenter: parent.verticalCenter; width: 24; height: 24; radius: 6; color: kr.index === 0 ? Theme.accent : me.tints[(kr.index - 1) % me.tints.length]
                            Icon { anchors.centerIn: parent; name: kr.modelData.icon; size: 15; color: "white" } }
                        Words { x: 44; width: parent.width - 52; anchors.verticalCenter: parent.verticalCenter; text: kr.index === 0 ? "All widgets" : me.nameOf(kr.modelData.id); font.weight: kr.on ? Font.DemiBold : Font.Normal }
                        MouseArea { id: kma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { me.kind = kr.modelData.id; me.zone = "kinds"; keys.forceActiveFocus(); } }
                    }
                }
            }
            Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: Theme.line }
            ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 24; Layout.topMargin: 22
                spacing: 16
                RowLayout {
                    Layout.fillWidth: true
                    Words { Layout.fillWidth: true; text: "Drag a widget onto the desktop"; font.pixelSize: 19; font.weight: Font.DemiBold }
                    DoneB { onPicked: me.finish() }
                }
                ListView {
                    id: cardList
                    Layout.fillWidth: true; Layout.fillHeight: true
                    orientation: ListView.Horizontal; spacing: 18; clip: true; boundsBehavior: Flickable.StopAtBounds
                    interactive: !me.hand
                    model: me.cards
                    delegate: Item {
                        id: cd
                        required property var modelData
                        required property int index
                        // drawn at its real size, shrunk to fit the row
                        readonly property real rw: modelData.w * me.step - desk.grid.gap
                        readonly property real rh: modelData.h * me.step - desk.grid.gap
                        readonly property real k: Math.min(1, (height - 30) / rh)
                        width: Math.max(110, rw * k); height: ListView.view.height
                        Rectangle {
                            id: pic
                            width: cd.rw; height: cd.rh; scale: cd.k; transformOrigin: Item.TopLeft
                            radius: 22; color: Theme.panel2; border.width: me.zone === "cards" && me.cardAt === cd.index && me.ringed ? 3 / cd.k : cma.containsMouse ? 2 : 1; border.color: border.width > 1 ? Theme.accent : Theme.line
                            clip: true
                            BlockFace { anchors.fill: parent; preview: true; block: ({ id: "gallery", kind: cd.modelData.kind, w: cd.modelData.w, h: cd.modelData.h, cfg: {}, items: [] }) }
                        }
                        Words { anchors { bottom: parent.bottom } width: parent.width; horizontalAlignment: Text.AlignHCenter; text: me.kind === "" ? me.nameOf(cd.modelData.kind) : B.sizeLabel(cd.modelData.kind, cd.modelData.w, cd.modelData.h); font.pixelSize: 13; color: Theme.muted }
                        MouseArea {
                            id: cma
                            anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            preventStealing: !!me.hand
                            property point from
                            onPressed: m => { from = Qt.point(m.x, m.y); me.cardAt = cd.index; me.zone = "cards"; keys.forceActiveFocus(); }
                            onPositionChanged: m => {
                                if (!pressed) return;
                                // up takes it out of the row (sideways scrolls it, for a finger)
                                if (!me.hand && (from.y - m.y > 10 || SettingsNav.input === "mouse" && Math.abs(m.x - from.x) > 14)) me.hand = { kind: cd.modelData.kind, w: cd.modelData.w, h: cd.modelData.h };
                                if (me.hand) me.handAt = mapToItem(null, m.x, m.y);
                            }
                            onReleased: { if (me.hand) me.letGo(); else desk.add(cd.modelData.kind, null, { w: cd.modelData.w, h: cd.modelData.h }); }
                            onCanceled: me.hand = null
                        }
                    }
                    Words { visible: me.cards.length === 0; anchors.centerIn: parent; text: "No widget called “" + me.query + "”"; color: Theme.muted }
                }
            }
        }
    }
    // the one in your hand
    Loader {
        active: !!me.hand && !me.hand.id
        width: me.hand ? me.hand.w * me.step - desk.grid.gap : 0; height: me.hand ? me.hand.h * me.step - desk.grid.gap : 0
        x: me.handAt.x - width / 2; y: me.handAt.y - height / 2; z: 20
        sourceComponent: Rectangle { radius: 22; color: Theme.panel2; opacity: 0.93; border.width: 1; border.color: Theme.line; clip: true
            BlockFace { anchors.fill: parent; preview: true; block: ({ id: "hand", kind: me.hand ? me.hand.kind : "clock", w: 1, h: 1, cfg: {}, items: [] }) } }
    }

    IpcHandler {
        target: "macedit"
        function state(): string { return JSON.stringify({ blocks: desk.here.length, cards: me.cards.length, kind: me.kind, picked: me.picked, undo: desk.undoList.length }); }
        function add(kind: string): void { desk.add(kind, null, me.cards.find(c => c.kind === kind)); }
        function hold(kind: string, x: int, y: int): void { const t = B.info(kind); me.handAt = Qt.point(x, y); me.hand = { kind: kind, w: t.sizes[0].w, h: t.sizes[0].h }; }
        function drop(): void { me.letGo(); }
        function undo(): void { desk.undo(); }
        function done(): void { me.finish(); }
    }
}
