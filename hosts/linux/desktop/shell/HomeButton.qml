// A home-server page's button: plain (grey) or primary (orange), with the controller's ring when picked.
import QtQuick

Rectangle {
    id: b
    property real k: 1
    property string text: ""
    property bool primary: false
    property bool picked: false
    property real size: 18
    signal clicked()
    implicitWidth: t.implicitWidth + 40 * k
    implicitHeight: t.implicitHeight + 20 * k
    radius: 10 * k
    color: primary ? HomeLook.accent : HomeLook.neutralBg
    border.width: picked ? 3 * k : 0; border.color: HomeLook.text
    Text { id: t; anchors.centerIn: parent; text: b.text; color: b.primary ? HomeLook.accentInk : HomeLook.text; font.family: Theme.font; font.pixelSize: b.size * b.k; font.weight: Font.DemiBold }
    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: b.clicked() }
}
