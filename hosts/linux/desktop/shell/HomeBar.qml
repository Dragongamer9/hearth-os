// A home-server page's bar (the pool, a copy's progress, an app's share of the processor). Draw-only.
import QtQuick

Rectangle {
    id: b
    property real k: 1
    property real value: 0
    property color fill: HomeLook.accent
    implicitHeight: 10 * k
    radius: height / 2
    color: HomeLook.barBg
    clip: true
    Rectangle { width: parent.width * Math.max(0, Math.min(1, b.value)); height: parent.height; radius: parent.radius; color: b.fill }
}
