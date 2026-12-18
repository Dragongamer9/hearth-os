// Rooms, fully customizable, board 4: the Rooms overview (docs/mockups/rooms-fully-custom/desk-4-overview.png). Every
// room (what all rooms share) and each room as a live card: its colours, You're here, its own settings, rules and what it
// opens, Super+N. Drag a card by its grip to reorder (Left/Right on a card with the keyboard or controller); ··· opens
// Edit room, Its settings, Walk in now, Duplicate, Export or share, Earlier/Later in the list, Remove. New room, Import
// and Export all; and the table of what's different between rooms (Show all 44).
import QtQuick
import QtQuick.Layouts
import Quickshell
import "activities.js" as A

ColumnLayout {
    id: ov
    property var host: null
    property string menuFor: ""
    property bool newOpen: false
    property bool showAll: false
    property string sureRemove: ""
    readonly property int rulesOn: Activities.rules.filter(r => r.on).length
    readonly property var diff: { void Activities.list; return A.differing(Activities.list, showAll); }
    spacing: 14
    Layout.fillWidth: true
    Component.onCompleted: if (!RoomLive.read) RoomLive.refresh()
    RoomJob { id: job }
    function exportAll() {
        const obj = { hearthrooms: 1, rooms: Activities.list.map(r => Activities.exportOf(r.id, {})) };
        const home = Quickshell.env("HOME");
        job.go(["sh", "-c", "if command -v kdialog >/dev/null; then kdialog --title 'Export every room' --getsavefilename \"$1\" '*.hearthroom'; elif command -v zenity >/dev/null; then zenity --file-selection --save --confirm-overwrite --title='Export every room' --filename=\"$1\"; else exit 3; fi", "sh", home + "/Documents/my-rooms.hearthroom"], (c, out) => {
            let path = out.trim();
            if (c === 3) path = home + "/Documents/Hearth rooms/my-rooms.hearthroom"; else if (c !== 0 || !path) return;
            job.go(["sh", "-c", "mkdir -p \"$(dirname \"$1\")\" && printf '%s' \"$HEARTH_INPUT\" > \"$1.tmp\" && mv \"$1.tmp\" \"$1\"", "sh", path], c2 => SettingsNav.toast(c2 === 0 ? "Every room is saved as " + path : "Couldn't save " + path), { HEARTH_INPUT: JSON.stringify(obj, null, 1) });
        });
    }
    function importAny() {
        job.go(["sh", "-c", "if command -v kdialog >/dev/null; then kdialog --title 'Import rooms' --getopenfilename \"$HOME/Documents\" '*.hearthroom'; elif command -v zenity >/dev/null; then zenity --file-selection --title='Import rooms' --filename=\"$HOME/Documents/\"; else exit 3; fi"], (c, out) => {
            if (c === 3) { ov.host.openRoom(Activities.current); ov.host.show("editor"); SettingsNav.toast("No file chooser here: paste a share code in Import a room"); return; }
            const path = out.trim(); if (c !== 0 || !path) return;
            job.go(["cat", path], (c2, text) => {
                let o = null; try { o = JSON.parse(text); } catch (e) { o = null; }
                const list = o && o.hearthrooms === 1 && Array.isArray(o.rooms) ? o.rooms : [o];
                let n = 0, err = "";
                for (const x of list) { const r = Activities.importRoom(x); if (r.error) err = r.error; else n++; }
                SettingsNav.toast(n ? n + " room" + (n === 1 ? "" : "s") + " came in · their rules are off until you turn them on" : err || "Nothing to bring in");
            });
        });
    }
    function everyVals() { const o = {}; for (const k of Settings.keys) o[k] = Settings.globals[k] !== undefined ? Settings.globals[k] : Settings[k]; return o; }
    function cardWords(r) {
        const n = A.ownCount(r), rl = Activities.rules.filter(x => x.room === r.id).length;
        const opens = (r.opens || []).map(id => { const e = AppEntries.byId(id); return e ? e.name : ""; }).filter(x => x);
        return n + " own setting" + (n === 1 ? "" : "s") + " · " + rl + " rule" + (rl === 1 ? "" : "s") + (opens.length ? " · opens " + opens.join(", ") : "");
    }

    // ---- title and the three buttons
    RowLayout {
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true; spacing: 2
            Text { text: "Rooms"; color: Theme.text; font.family: Theme.font; font.pixelSize: 32; font.weight: Font.Bold }
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "Each room is its own desktop and its own settings. Anything a room doesn't make its own follows Every room."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
        }
        ColumnLayout {
            spacing: 6
            Row {
                Layout.alignment: Qt.AlignRight
                spacing: 8
                RoomPill { text: "Export all…"; icon: "share"; onActivated: ov.exportAll() }
                RoomPill { text: "Import…"; icon: "open"; onActivated: ov.importAny() }
                RoomPill { text: "+ New room ⌄"; solid: true; on: ov.newOpen; onActivated: ov.newOpen = !ov.newOpen }
            }
            SetBase {
                Layout.alignment: Qt.AlignRight; flat: true
                implicitWidth: swT.implicitWidth + 16; implicitHeight: 28
                onActivated: ov.host.show("rules")
                Text { id: swT; anchors.centerIn: parent; text: "Switching by itself: " + ov.rulesOn + " rule" + (ov.rulesOn === 1 ? "" : "s") + " on ›"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
            }
        }
    }
    Flow {
        visible: ov.newOpen
        Layout.fillWidth: true; spacing: 6
        RoomPill { small: true; text: "An empty room"; onActivated: { ov.newOpen = false; ov.host.newRoom(); } }
        Repeater { model: A.READY; delegate: RoomPill { required property string modelData; small: true; icon: (A.start(modelData) || {}).icon || ""; text: modelData; onActivated: { ov.newOpen = false; ov.host.newFrom(modelData); } } }
        RoomPill { small: true; text: "A copy of " + Activities.name; onActivated: { ov.newOpen = false; const id = Activities.duplicate(Activities.current, "all"); ov.host.openRoom(id); ov.host.show("editor"); } }
    }

    // ---- the cards
    Flow {
        id: cards
        Layout.fillWidth: true
        spacing: 16
        readonly property int cw: Math.max(200, Math.min(240, (width - 16 * 6) / 7))
        // Every room
        SetBase {
            width: cards.cw; height: 268; radius: Theme.r(18)
            border.width: 2; border.color: SetStyle.tint(Theme.text, 0.25)
            onActivated: ov.host.openRoom("")
            ColumnLayout {
                anchors { fill: parent; margins: 16 }
                spacing: 6
                Icon { name: "gear"; size: 30; color: Theme.accent }
                Text { text: "Every room"; color: Theme.text; font.family: Theme.font; font.pixelSize: 20; font.weight: Font.Bold }
                Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "What rooms share: a change here reaches every room that doesn't have it as its own."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                Text { text: A.SETTINGS.length + " settings · " + ov.rulesOn + " rules on"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold }
                Item { Layout.fillHeight: true }
                RoomPill { small: true; text: "Open Every room ›"; onActivated: ov.host.openRoom("") }
            }
        }
        Repeater {
            model: Activities.list
            delegate: SetBase {
                id: card
                required property var modelData
                required property int index
                readonly property color c: A.color(modelData.color) ? modelData.color : Theme.accent
                readonly property bool here: modelData.id === Activities.current
                width: cards.cw; height: 268; radius: Theme.r(18)
                border.width: here ? 3 : 1; border.color: here ? c : SetStyle.tint(Theme.text, 0.08)
                usesLeftRight: modelData.id !== "default"
                onAdjusted: d => Activities.moveRoom(modelData.id, d)
                onActivated: { ov.host.openRoom(modelData.id); }
                property real dragX: 0
                transform: Translate { x: card.dragX }
                z: dragX !== 0 ? 5 : 0
                ColumnLayout {
                    anchors { fill: parent; margins: 10 }
                    spacing: 4
                    Rectangle {
                        Layout.fillWidth: true; implicitHeight: 112; radius: Theme.r(12)
                        gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: Qt.darker(card.c, 1.25) } GradientStop { position: 1; color: Qt.lighter(card.c, 1.1) } }
                        Rectangle { x: 10; y: 12; width: parent.width * 0.22; height: 30; radius: 6; color: Qt.rgba(1, 1, 1, 0.25) }
                        Rectangle { x: parent.width * 0.3; y: 12; width: parent.width * 0.36; height: 30; radius: 6; color: Qt.rgba(1, 1, 1, 0.25) }
                        Rectangle { x: parent.width * 0.72; y: 12; width: parent.width * 0.2; height: 62; radius: 6; color: Qt.rgba(1, 1, 1, 0.25) }
                        Rectangle { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 8 } width: parent.width * 0.7; height: 10; radius: 5; color: Qt.rgba(1, 1, 1, 0.35) }
                        Rectangle { visible: card.here; x: 8; y: 8; implicitWidth: hereT.implicitWidth + 16; implicitHeight: 24; radius: 12; color: "white"
                                    Text { id: hereT; anchors.centerIn: parent; text: "You're here"; color: "#1d1406"; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold } }
                        SetBase {
                            anchors { right: parent.right; top: parent.top; margins: 6 }
                            width: 28; height: 28; radius: 14; flat: true
                            color: Qt.rgba(0, 0, 0, 0.35)
                            onActivated: ov.menuFor = ov.menuFor === card.modelData.id ? "" : card.modelData.id
                            Text { anchors.centerIn: parent; text: "···"; color: "white"; font.pixelSize: 14; font.weight: Font.Bold }
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true; spacing: 6
                        Rectangle { width: 10; height: 10; radius: 5; color: card.c }
                        RoomGlyph { room: card.modelData; size: 22 }
                        Text { Layout.fillWidth: true; elide: Text.ElideRight; text: card.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold }
                        Rectangle { visible: A.superWords(Activities.list, card.modelData.id) !== ""; implicitWidth: supT.implicitWidth + 12; implicitHeight: 22; radius: 6; color: "white"
                                    Text { id: supT; anchors.centerIn: parent; text: A.superWords(Activities.list, card.modelData.id); color: "#1d1406"; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.DemiBold } }
                    }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: card.modelData.line || " "; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: ov.cardWords(card.modelData); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    Item { Layout.fillHeight: true }
                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        visible: card.modelData.id !== "default"
                        text: "⠿"; color: Theme.muted; font.pixelSize: 18
                        MouseArea {
                            anchors.fill: parent; anchors.margins: -10; cursorShape: Qt.SizeHorCursor
                            property real x0: 0
                            onPressed: m => x0 = mapToItem(cards, m.x, m.y).x
                            onPositionChanged: m => card.dragX = mapToItem(cards, m.x, m.y).x - x0
                            onReleased: { const steps = Math.round(card.dragX / (cards.cw + 16)); card.dragX = 0; if (steps) Activities.moveRoom(card.modelData.id, 0, Math.max(0, card.index - 1 + steps)); }
                        }
                    }
                }
                // ··· its menu
                Rectangle {
                    visible: ov.menuFor === card.modelData.id
                    x: parent.width - 30; y: 40; z: 20
                    width: 230; height: menuCol.implicitHeight + 12; radius: Theme.r(14)
                    color: SetStyle.card2; border.width: 1; border.color: SetStyle.tint(Theme.text, 0.12)
                    Column {
                        id: menuCol
                        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 6 }
                        Repeater {
                            model: [["edit", "Edit room…"], ["gear", "Its settings"], ["open", "Walk in now"], ["copy", "Duplicate"], ["share", "Export or share…"],
                                    ["back", "Earlier in the list"], ["forward", "Later in the list"], ["trash", ov.sureRemove === card.modelData.id ? "Press again to remove " + card.modelData.name : "Remove " + card.modelData.name + "…"]]
                            delegate: SetBase {
                                required property var modelData
                                required property int index
                                width: menuCol.width; height: 38; flat: true; radius: 8
                                enabled: !(card.modelData.id === "default" && (index >= 5)) && !(index === 2 && card.here)
                                opacity: enabled ? 1 : 0.4
                                onActivated: {
                                    const id = card.modelData.id;
                                    if (index !== 7) ov.menuFor = "";
                                    switch (index) {
                                    case 0: ov.host.openRoom(id); ov.host.show("editor"); break;
                                    case 1: ov.host.openRoom(id); break;
                                    case 2: Activities.switchTo(id); break;
                                    case 3: { const n = Activities.duplicate(id, "all"); ov.host.openRoom(n); ov.host.show("editor"); break; }
                                    case 4: ov.host.openRoom(id); ov.host.show("editor"); break;
                                    case 5: Activities.moveRoom(id, -1); break;
                                    case 6: Activities.moveRoom(id, 1); break;
                                    case 7: if (ov.sureRemove !== id) { ov.sureRemove = id; return; } ov.sureRemove = ""; ov.menuFor = ""; Activities.remove(id); break;
                                    }
                                }
                                RowLayout { anchors { fill: parent; leftMargin: 10 } spacing: 10; Icon { name: parent.parent.modelData[0]; size: 16; color: Theme.text } Text { text: parent.parent.modelData[1]; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 } }
                            }
                        }
                    }
                }
            }
        }
    }
    Text { text: "Drag a room by its grip to reorder (Super+1–" + Math.min(9, Activities.list.length) + " follow)"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }

    // ---- what's different between rooms
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: tbl.implicitHeight + 28
        radius: Theme.r(18); color: SetStyle.card; border.width: 1; border.color: SetStyle.tint(Theme.text, 0.08)
        ColumnLayout {
            id: tbl
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
            spacing: 4
            readonly property int nameW: 180
            readonly property int colW: Math.max(150, (width - nameW) / (Activities.list.length + 1))
            RowLayout {
                RoomCaption { Layout.fillWidth: false; text: "What's different between rooms" }
                Text { Layout.fillWidth: true; text: A.differing(Activities.list, false).length + " of " + A.SETTINGS.length + " settings that at least one room has as its own"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                RoomPill { small: true; text: ov.showAll ? "Only what's different" : "Show all " + A.SETTINGS.length; on: ov.showAll; onActivated: ov.showAll = !ov.showAll }
            }
            Flickable {
                Layout.fillWidth: true
                implicitHeight: tcol.implicitHeight
                contentWidth: tcol.implicitWidth; contentHeight: tcol.implicitHeight
                clip: true; interactive: contentWidth > width
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: tcol
                    spacing: 2
                    Row {
                        Item { width: tbl.nameW; height: 30 }
                        Item { width: tbl.colW; height: 30; Row { anchors.verticalCenter: parent.verticalCenter; spacing: 6; Icon { name: "gear"; size: 15; color: Theme.text } Text { text: "Every room"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold } } }
                        Repeater {
                            model: Activities.list
                            delegate: Item {
                                required property var modelData
                                width: tbl.colW; height: 30
                                Row { anchors.verticalCenter: parent.verticalCenter; spacing: 6; Icon { name: modelData.icon; size: 15; color: Theme.text } Text { text: modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold } }
                                Rectangle { anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } width: 10; height: 10; radius: 5; color: A.color(modelData.color) || Theme.accent }
                            }
                        }
                    }
                    Repeater {
                        model: ov.diff
                        delegate: Row {
                            id: trow
                            required property var modelData
                            required property int index
                            Rectangle { width: tbl.nameW; height: 32; color: trow.index % 2 ? "transparent" : SetStyle.tint(Theme.text, 0.03)
                                        Text { anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter } text: trow.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 } }
                            Rectangle { width: tbl.colW; height: 32; color: trow.index % 2 ? "transparent" : SetStyle.tint(Theme.text, 0.03)
                                        Text { anchors { left: parent.left; leftMargin: 6; verticalCenter: parent.verticalCenter } width: parent.width - 12; elide: Text.ElideRight; text: { void Settings.globals; void RoomLive.read; return A.rowWords(null, trow.modelData.id, { settings: ov.everyVals(), pc: RoomLive.pcNow(null), sinks: RoomLive.sinkNames, screens: RoomLive.screenNames }); }
                                               color: Theme.text; font.family: Theme.font; font.pixelSize: 13 } }
                            Repeater {
                                model: Activities.list
                                delegate: Rectangle {
                                    required property var modelData
                                    readonly property bool own: A.rowOwn(modelData, trow.modelData.id)
                                    readonly property color c: A.color(modelData.color) || Theme.accent
                                    width: tbl.colW; height: 32
                                    color: own ? SetStyle.tint(c, 0.18) : (trow.index % 2 ? "transparent" : SetStyle.tint(Theme.text, 0.03))
                                    Rectangle { visible: parent.own; width: 3; height: parent.height - 6; anchors.verticalCenter: parent.verticalCenter; radius: 2; color: parent.c }
                                    Text { anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter } width: parent.width - 14; elide: Text.ElideRight
                                           text: parent.own ? A.rowWords(parent.modelData, trow.modelData.id, { settings: Object.assign(ov.everyVals(), A.lookOver(parent.modelData)), pc: RoomLive.pcNow(parent.modelData), sinks: RoomLive.sinkNames, screens: RoomLive.screenNames }) : "same"
                                           color: parent.own ? Theme.text : Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { ov.host.openRoom(parent.modelData.id); } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
