// The Start menu's pins in the taskbar theme (docs/mockups/whole-themes, the first desktop's "yours"): drag one to move
// it, drop it onto another to put them in a folder; a folder opens in place, with a name you can change, and dragging one
// out of it (or its menu) takes it out. The pins and folders: start-pins.js. Drawn by MenuCentred.qml.
// Keyboard / controller: Enter opens a pin or a folder, the Menu key (X) has Move left / right, Put with the one before,
// and Take out of the folder, so nothing needs a mouse.
import QtQuick
import QtQuick.Layouts
import "start-pins.js" as P

Item {
    id: sp
    property var menu: null
    property int page: 0
    property int cur: -1                       // the cell with the ring (MenuCentred's keys)
    property int perPage: 18
    property int cols: 6
    property int cellH: 88
    property int iconSize: 36
    // GNOME's app grid (MenuGrid.qml) gives its own apps and keeps their order itself, opens a folder in a card of its
    // own (popFolders), and draws that card's apps with a second one of these (the folder in "open", no head)
    property var apps: menu ? menu.roomPins : []
    property var keepOrder: l => Activities.setMenuPins(Activities.current, l)
    property bool popFolders: false
    property bool heads: true
    property bool pins: true                   // these are pins: Unpin in their menu
    signal folderPicked(string id)
    readonly property int headH: inside && heads ? head.height + 8 : 0
    readonly property var ids: apps.map(a => a.id)
    readonly property var folders: P.foldersOf((Settings.startMenu || {}).folders)
    readonly property var all: P.shown(ids, folders)
    property string open: ""                   // the folder that's open
    readonly property var inside: { const f = all.find(x => x.folder && x.folder.id === open); return f ? f.folder : null; }
    readonly property var cells: inside ? inside.items.map(id => ({ key: id, app: id })) : all.slice(page * perPage, page * perPage + perPage)
    readonly property int pages: inside ? 1 : Math.max(1, Math.ceil(all.length / perPage))
    property alias rep: cellRep
    property string dragKey: ""
    property point dragAt: Qt.point(0, 0)
    property string overKey: ""
    property string how: ""                    // before | on | after
    implicitHeight: headH + Math.max(1, Math.ceil(cells.length / cols)) * (cellH + 4) - 4
    onInsideChanged: if (!inside && heads) open = ""

    function appOf(id) { return apps.find(a => a.id === id) || null; }
    function setMenu(ch) { Settings.startMenu = Object.assign({}, Settings.startMenu || {}, ch); }
    function run(i) { const c = cells[i]; if (!c) return; if (c.folder) { if (popFolders) folderPicked(c.folder.id); else { open = c.folder.id; cur = 0; } } else menu.launch(appOf(c.app)); }
    function back() { if (open === "") return false; open = ""; cur = 0; return true; }
    function put(key, to, where) {
        if (key === to || key === "" || to === "") return;
        if (where === "on" && !inside) setMenu({ folders: P.together(ids, folders, key, to, "f" + Date.now().toString(36)) });
        else if (inside) {   // the order in a folder is the folder's own
            const l = P.move(inside.items, [], key, to, where === "after");
            setMenu({ folders: folders.map(f => f.id === inside.id ? { id: f.id, name: f.name, items: l.concat(f.items.filter(x => l.indexOf(x) < 0)) } : f) });
        } else keepOrder(P.move(ids, folders, key, to, where === "after"));
    }
    function options(i) {
        const c = cells[i], it = cellRep.itemAt(i); if (!c || !it) return;
        const list = [], prev = cells[i - 1], next = cells[i + 1];
        if (prev) list.push({ label: "Move left", icon: "back", run: () => put(c.key, prev.key, "before") });
        if (next) list.push({ label: "Move right", icon: "forward", run: () => put(c.key, next.key, "after") });
        if (inside) list.push({ label: "Take out of the folder", icon: "folder", run: () => setMenu({ folders: P.takeOut(folders, c.app) }) });
        else if (prev && !c.folder) list.push({ label: prev.folder ? "Put in " + prev.folder.name : "Put in a folder with " + (appOf(prev.app) || { name: "that app" }).name, icon: "folder", run: () => put(c.key, prev.key, "on") });
        if (c.folder) {
            list.push({ label: "Open", icon: "open", run: () => run(i) });
            list.push({ label: "Take the folder apart", icon: "undo", run: () => setMenu({ folders: folders.filter(f => f.id !== c.folder.id) }) });
            const p = it.mapToItem(null, it.width / 2, it.height / 2);
            menu.popMenu.popup(menu.screen, p.x, p.y, { title: c.folder.name }, list);
        } else {
            if (pins) list.push({ separator: true });
            if (pins) list.push({ label: "Unpin", icon: "unpin", run: () => Activities.setMenuPin(c.app, false) });
            menu.rowMenu({ kind: "app", item: appOf(c.app) }, it, list);
        }
    }

    // ---- a folder that's open: back, its name (press it to change it)
    RowLayout {
        id: head
        visible: !!sp.inside && sp.heads
        width: parent.width; height: 34
        spacing: 8
        Rectangle {
            implicitWidth: 34; implicitHeight: 34; radius: Theme.r(6); color: bk.containsMouse ? Theme.panel3 : "transparent"
            Accessible.role: Accessible.Button; Accessible.name: "Back to the pins"
            Icon { anchors.centerIn: parent; name: "back"; size: 18 }
            MouseArea { id: bk; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: sp.back() }
        }
        TextInput {
            id: nameF
            Layout.fillWidth: true
            text: sp.inside ? sp.inside.name : ""
            color: Theme.text; selectionColor: Theme.accent; selectByMouse: true
            font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold
            maximumLength: 40
            onEditingFinished: if (sp.inside && text.trim() !== "" && text !== sp.inside.name) sp.setMenu({ folders: P.rename(sp.folders, sp.inside.id, text) })
            Accessible.name: "The folder's name"
        }
        Icon { name: "edit"; size: 15; color: Theme.muted }
    }

    Repeater {
        id: cellRep
        model: sp.cells
        delegate: Rectangle {
            id: c
            required property var modelData
            required property int index
            readonly property var app: modelData.app ? sp.appOf(modelData.app) : null
            readonly property bool lit: sp.cur === index
            readonly property bool held: sp.dragKey === modelData.key
            readonly property bool under: sp.overKey === modelData.key && !held
            readonly property real cw: (sp.width - (sp.cols - 1) * 4) / sp.cols
            readonly property point home: Qt.point((index % sp.cols) * (cw + 4), sp.headH + Math.floor(index / sp.cols) * (sp.cellH + 4))
            x: held ? sp.dragAt.x - width / 2 : home.x
            y: held ? sp.dragAt.y - height / 2 : home.y
            z: held ? 5 : 0
            width: cw; height: sp.cellH
            radius: Theme.r(6)
            color: held ? Theme.panel3 : lit ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : ma.containsMouse || modelData.folder ? Theme.panel2 : "transparent"
            border.width: held || lit ? 2 : 0; border.color: Theme.accent
            Accessible.role: Accessible.Button
            Accessible.name: modelData.folder ? modelData.folder.name + ", a folder" : app ? app.name : ""
            // letting go here puts them together: the dashes; beside: a line
            Canvas {
                anchors.fill: parent; visible: c.under && sp.how === "on"
                onPaint: { const g = getContext("2d"); g.reset(); g.strokeStyle = String(Theme.accent); g.lineWidth = 2; g.setLineDash([5, 4]); g.beginPath(); g.roundedRect(2, 2, width - 4, height - 4, 7, 7); g.stroke(); }
            }
            Rectangle { visible: c.under && sp.how !== "on"; width: 3; height: parent.height - 16; radius: 1.5; y: 8; x: sp.how === "before" ? -3 : parent.width; color: Theme.accent }
            Column {
                anchors.centerIn: parent; spacing: 8
                Item {
                    anchors.horizontalCenter: parent.horizontalCenter; width: sp.iconSize; height: sp.iconSize
                    AppIcon { visible: !!c.app; anchors.fill: parent; size: sp.iconSize; icon: c.app ? c.app.icon || "" : ""; appId: c.app ? c.app.id || "" : "" }
                    Grid {
                        visible: !!c.modelData.folder; anchors.centerIn: parent; columns: 2; spacing: 3
                        Repeater { model: c.modelData.folder ? c.modelData.folder.items.slice(0, 4) : []; delegate: AppIcon { required property var modelData; readonly property var a: sp.appOf(modelData); size: Math.round(sp.iconSize * 0.44); icon: a ? a.icon || "" : ""; appId: a ? a.id || "" : "" } }
                    }
                }
                Text { width: c.width - 8; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: c.modelData.folder ? c.modelData.folder.name : c.app ? c.app.name : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
            }
            MouseArea {
                id: ma
                anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                preventStealing: sp.dragKey !== ""
                property point from
                onPressed: m => from = Qt.point(m.x, m.y)
                onPositionChanged: m => {
                    if (!(pressedButtons & Qt.LeftButton)) return;
                    if (sp.dragKey === "" && Math.abs(m.x - from.x) + Math.abs(m.y - from.y) < 10) return;
                    const p = mapToItem(sp, m.x, m.y);
                    sp.dragKey = c.modelData.key; sp.dragAt = p;
                    sp.overKey = ""; sp.how = "";
                    for (let i = 0; i < cellRep.count; i++) {
                        const o = cellRep.itemAt(i);
                        if (!o || o === c || p.x < o.home.x || p.x > o.home.x + o.width || p.y < o.home.y || p.y > o.home.y + o.height) continue;
                        const h = P.dropAt(p.x - o.home.x, o.width);
                        sp.overKey = o.modelData.key; sp.how = h === "on" && (sp.inside || c.modelData.folder) ? "after" : h;
                    }
                }
                onReleased: m => {
                    if (sp.dragKey === "") return;
                    const k = sp.dragKey, to = sp.overKey, h = sp.how, out = sp.inside && (sp.dragAt.y < 0 || sp.dragAt.y > sp.height || sp.dragAt.x < 0 || sp.dragAt.x > sp.width);
                    sp.dragKey = ""; sp.overKey = ""; sp.how = "";
                    if (out) sp.setMenu({ folders: P.takeOut(sp.folders, k) }); else sp.put(k, to, h);
                    from = Qt.point(-1, -1);
                }
                onCanceled: { sp.dragKey = ""; sp.overKey = ""; }
                onClicked: m => { if (from.x < 0) return; if (m.button === Qt.RightButton) sp.options(c.index); else sp.run(c.index); }
            }
        }
    }
}
