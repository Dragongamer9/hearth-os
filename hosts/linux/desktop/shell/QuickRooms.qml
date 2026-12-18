// Quick settings' Rooms row (Rooms board 7, docs/mockups/rooms/rooms-7-quick.png; checklist
// docs/mockups/checklists/rooms-more.md): every room as a chip with its icon and name, outlined in its own colour; the
// one you're in filled. A tap (or A on the controller, after ◀ ▶) walks into that room, as "Where are you?" does.
// Loaded by file name from QuickAccess.qml (which never reads Activities itself), so a problem here can't stop the panel.
import QtQuick
import QtQuick.Layouts
import "activities.js" as A

ColumnLayout {
    id: qr
    property bool focused: false          // the panel's controller focus is on this row
    property int at: Math.max(0, Activities.list.findIndex(r => r.id === Activities.current))
    signal walked()
    spacing: 8
    function colorOf(r) { return r && A.color(r.color) ? r.color : Theme.ownAccent; }
    function step(d) { const n = Activities.list.length; if (n) at = (at + d + n) % n; }
    function walk() { const r = Activities.list[at]; if (!r) return; if (r.id !== Activities.current) Activities.switchTo(r.id); qr.walked(); }
    Connections { target: Activities; function onCurrentChanged() { qr.at = Math.max(0, Activities.list.findIndex(r => r.id === Activities.current)); } }

    Text { text: "ROOMS"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
    Flow {
        Layout.fillWidth: true
        spacing: 8
        Repeater {
            model: Activities.list
            delegate: Rectangle {
                id: chip
                required property var modelData
                required property int index
                readonly property bool here: modelData.id === Activities.current
                readonly property color c: qr.colorOf(modelData)
                readonly property bool ring: qr.focused && qr.at === index
                implicitWidth: row.implicitWidth + 26
                implicitHeight: 38
                radius: height / 2
                color: here ? c : ma.containsMouse ? Qt.rgba(c.r, c.g, c.b, 0.16) : Qt.rgba(c.r, c.g, c.b, 0.06)
                border.width: ring ? 3 : 2
                border.color: ring ? Theme.text : Qt.rgba(c.r, c.g, c.b, here ? 1 : 0.7)
                Behavior on color { ColorAnimation { duration: Settings.reduceMotion ? 0 : Theme.quick; easing.type: Easing.OutCubic } }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.name + (here ? ", you are here" : ", walk in")
                // Text on the room's colour: dark on light colours, white on dark ones
                readonly property color ink: here ? ((c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722) > 0.45 ? "#1b1006" : "#ffffff") : Theme.text
                Row {
                    id: row
                    anchors.centerIn: parent
                    spacing: 6
                    Icon { anchors.verticalCenter: parent.verticalCenter; name: chip.modelData.icon; size: 16; color: chip.ink }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: chip.modelData.name; color: chip.ink; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                }
                MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { qr.at = chip.index; qr.walk(); } }
            }
        }
    }
}
