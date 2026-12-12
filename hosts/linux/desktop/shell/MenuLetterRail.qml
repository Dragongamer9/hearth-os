// The letter rail beside All apps, for every app menu style (the Mantel overhaul, desk-08): # A–Z, press one to jump;
// a letter no app starts with is dimmed and does nothing. Hidden while All apps is sorted by Most used.
import QtQuick

Column {
    id: lr
    property var menu: null
    property real railHeight: 400
    property real k: 1
    signal jump(string letter)
    readonly property var rail: ["#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"]
    visible: !!menu && menu.sortBy === "az"
    Repeater {
        model: lr.rail
        delegate: Text {
            required property string modelData
            readonly property bool has: !!lr.menu && lr.menu.letters.indexOf(modelData) >= 0
            // never taller than the list beside it (a short screen: smaller letters, red flag 16)
            width: 18 * lr.k; height: Math.max(6, Math.min(18 * lr.k, lr.railHeight / 27))
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: modelData; color: has ? Theme.text : Theme.muted; opacity: has ? 1 : 0.4
            font.family: Theme.font; font.pixelSize: Math.min(11 * lr.k, height); font.weight: has ? Font.DemiBold : Font.Normal
            Accessible.role: Accessible.Button
            Accessible.name: "Jump to " + modelData
            MouseArea { anchors.fill: parent; enabled: parent.has; cursorShape: Qt.PointingHandCursor; onClicked: lr.jump(parent.modelData) }
        }
    }
}
