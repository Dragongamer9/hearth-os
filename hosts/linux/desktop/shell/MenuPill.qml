// A round glass pill (the app menu's Edit, Lock, Sleep, Power ▾, A–Z ▾, Pin those three): shared by every menu style
// (the Mantel overhaul, desk-08) so they look and press alike (GelPress, red flag 19).
import QtQuick

Rectangle {
    id: pl
    property string label
    property string icon: ""
    property bool primary: false
    property bool lit: false
    property real k: 1                      // bigger on the Start screen
    signal picked()
    implicitWidth: plRow.implicitWidth + 28 * k; implicitHeight: 36 * k
    radius: height / 2
    color: primary ? Theme.accent : plMa.containsMouse || lit ? Theme.tileOver : Theme.tile
    border.width: 1; border.color: primary ? "transparent" : lit ? Theme.accent : Theme.tileEdge
    Accessible.role: Accessible.Button
    Accessible.name: label
    transform: GelPress { pressed: plMa.pressed; item: pl }
    Row {
        id: plRow
        anchors.centerIn: parent
        spacing: 6
        Icon { visible: pl.icon !== ""; anchors.verticalCenter: parent.verticalCenter; name: pl.icon; size: 14 * pl.k; color: pl.primary ? Theme.accentInk : Theme.text }
        Text { anchors.verticalCenter: parent.verticalCenter; text: pl.label; color: pl.primary ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14 * pl.k; font.weight: pl.primary ? Font.DemiBold : Font.Normal }
    }
    MouseArea { id: plMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pl.picked() }
}
