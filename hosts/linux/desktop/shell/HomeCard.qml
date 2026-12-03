// A home-server page's card: an optional label in capitals ("PHONES"), then what's in it. Draw-only.
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: c
    property real k: 1
    property string label: ""
    property real pad: 24
    default property alias content: col.data
    Layout.fillWidth: true
    implicitHeight: col.implicitHeight + 2 * 22 * k
    radius: 16 * k
    color: HomeLook.card
    border.color: HomeLook.line; border.width: 1
    ColumnLayout {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: c.pad * c.k; rightMargin: c.pad * c.k; topMargin: 22 * c.k }
        spacing: 0
        Text {
            visible: c.label !== ""
            Layout.bottomMargin: 12 * c.k
            text: c.label; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * c.k; font.weight: Font.Bold; font.letterSpacing: 1.4 * c.k
        }
    }
}
