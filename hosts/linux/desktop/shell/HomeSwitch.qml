// A home-server page's switch (orange when on), with the controller's ring when picked. Click toggles.
import QtQuick

Rectangle {
    id: s
    property real k: 1
    property bool on: false
    property bool picked: false
    signal toggled()
    implicitWidth: 54 * k; implicitHeight: 30 * k; radius: 15 * k
    color: on ? HomeLook.accent : HomeLook.barBg
    border.width: picked ? 3 * k : 0; border.color: HomeLook.text
    Rectangle {
        width: 22 * s.k; height: width; radius: width / 2
        anchors.verticalCenter: parent.verticalCenter
        x: s.on ? parent.width - width - 4 * s.k : 4 * s.k
        color: s.on ? HomeLook.bg : HomeLook.muted
        Behavior on x { NumberAnimation { duration: 120 } }
    }
    MouseArea { anchors.fill: parent; onClicked: s.toggled() }
}
