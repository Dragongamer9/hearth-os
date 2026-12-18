// One of board 1's rows (Rooms, fully customizable): the setting's icon, name and what it is (with "every room's" when it
// follows every room), Every room | <room> and, when it's the room's own, the room-colour bar and ↺. Pressing the row
// opens its editor under it (RoomRowEditor.qml). In Every room, the row opens the setting's own page.
import QtQuick
import QtQuick.Layouts
import "activities.js" as A

ColumnLayout {
    id: sr
    property var row: null
    property var room: null
    property var host: null            // RoomSettings.qml
    readonly property bool own: !!room && A.rowOwn(room, row.id)
    readonly property bool opened: host && host.openRow === row.id
    readonly property color tint: room && A.color(room.color) ? room.color : Theme.accent
    readonly property string words: { void Activities.list; void Settings.globals; void RoomLive.read; void RoomLive.outputs; return host ? A.rowWords(room, row.id, host.ctx(room)) : ""; }
    spacing: 0

    SetBase {
        id: line
        Layout.fillWidth: true
        implicitHeight: 48
        flat: true
        radius: Theme.r(10)
        color: sr.opened ? SetStyle.tint(sr.tint, 0.14) : sr.own ? SetStyle.tint(sr.tint, 0.07) : "transparent"
        onActivated: {
            if (!sr.room) { if (sr.row.page) SettingsNav.openPage(sr.row.page); else sr.host.openRow = sr.host.openRow === sr.row.id ? "" : sr.row.id; return; }
            sr.host.openRow = sr.opened ? "" : sr.row.id;
        }
        Rectangle { visible: sr.own; width: 3; radius: 2; anchors { left: parent.left; top: parent.top; bottom: parent.bottom; topMargin: 6; bottomMargin: 6 } color: sr.tint }
        RowLayout {
            anchors { fill: parent; leftMargin: 12; rightMargin: 6 }
            spacing: 10
            Icon { name: sr.row.icon; size: 18; color: sr.own ? sr.tint : Theme.text }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Text { Layout.fillWidth: true; text: sr.row.name; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                Text { Layout.fillWidth: true; text: sr.words + (sr.room && !sr.own ? " · every room's" : ""); elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
            Row {
                visible: !!sr.room
                spacing: 0
                RoomPill { text: "Every room"; small: true; on: !sr.own; tint: "#ffffff"; enabled: sr.row.id !== "blocks" || sr.room.id !== "default"; onActivated: sr.host.setOwn(sr.row.id, false) }
                RoomPill { text: sr.room ? sr.room.name : ""; small: true; on: sr.own; tint: sr.tint; onActivated: sr.host.setOwn(sr.row.id, true) }
            }
            SetBase {
                visible: sr.own
                implicitWidth: 28; implicitHeight: 28; radius: 14
                flat: true
                onActivated: sr.host.setOwn(sr.row.id, false)
                Text { anchors.centerIn: parent; text: "↺"; color: Theme.text; font.pixelSize: 16 }
            }
            Item { visible: !!sr.room && !sr.own; implicitWidth: 28 }
        }
    }
    Loader {
        Layout.fillWidth: true
        active: sr.opened
        visible: active
        sourceComponent: RoomRowEditor { row: sr.row; room: sr.room; host: sr.host }
    }
}
