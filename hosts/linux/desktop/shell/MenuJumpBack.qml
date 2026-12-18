// "Jump back in" for every app menu style (the Mantel overhaul, desk-08): what you had last (games, files, apps,
// Settings pages) with when, from Launcher.qml's jumpBack. Right-click (X) for its options.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: jb
    property var menu: null
    property int count: 2
    property real k: 1
    property int lit: -1                    // the row with the focus ring (-1: none)
    readonly property var rows: menu ? menu.jumpBack.slice(0, count) : []
    function itemAt(i) { return rep.itemAt(i); }
    visible: rows.length > 0
    spacing: 8 * k
    Text { text: "Jump back in"; color: Theme.text; font.family: Theme.font; font.pixelSize: 16 * jb.k; font.weight: Font.DemiBold }
    Repeater {
        id: rep
        model: jb.rows
        delegate: Rectangle {
            id: jr
            required property var modelData
            required property int index
            Layout.fillWidth: true
            implicitHeight: 54 * jb.k
            radius: 18 * jb.k
            color: ja.containsMouse ? Theme.tileOver : Theme.tile
            border.width: jb.lit === index ? 2 : 1
            border.color: jb.lit === index ? Theme.accent : Theme.tileEdge
            transform: GelPress { pressed: ja.pressed; item: jr }
            RowLayout {
                anchors { fill: parent; leftMargin: 12 * jb.k; rightMargin: 12 * jb.k }
                spacing: 10
                Item {
                    implicitWidth: 30 * jb.k; implicitHeight: 30 * jb.k
                    AppIcon { anchors.centerIn: parent; visible: jr.modelData.kind === "app"; size: 30 * jb.k; icon: jr.modelData.kind === "app" ? (jr.modelData.item.icon || "") : ""; appId: jr.modelData.kind === "app" ? (jr.modelData.item.id || "") : "" }
                    Rectangle {
                        anchors.fill: parent; visible: jr.modelData.kind !== "app"; radius: 9; color: Theme.tileOver; clip: true
                        Image { anchors.fill: parent; visible: status === Image.Ready; fillMode: Image.PreserveAspectCrop; asynchronous: true; source: jr.modelData.kind === "game" ? (jr.modelData.item.icon || jr.modelData.item.cover || "") : "" }
                        Icon { anchors.centerIn: parent; size: 16 * jb.k; visible: jr.modelData.kind !== "game"; name: jr.modelData.kind === "page" ? (jr.modelData.item.icon || "gear") : jr.modelData.item.pics ? "image" : jr.modelData.item.dir ? "folder" : "file" }
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: jb.menu ? jb.menu.rowTitle(jr.modelData) : ""; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 * jb.k; font.weight: Font.DemiBold }
                    Text { Layout.fillWidth: true; text: jb.menu ? jb.menu.rowSubWhen(jr.modelData) : ""; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 * jb.k }
                }
            }
            MouseArea { id: ja; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: mouse => mouse.button === Qt.RightButton ? jb.menu.rowMenu(jr.modelData, jr) : jb.menu.openRow(jr.modelData); onPressAndHold: jb.menu.rowMenu(jr.modelData, jr) }
        }
    }
}
