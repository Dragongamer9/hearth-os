// A Mantel app window's own frame on Firebox, over everything (z 10000): Minimize, Maximize and Close in line with its
// top row (`barHeight` tall, buttons `size` tall, centred in it) and the edges that resize it. Pair it with a
// `WindowMove { … z: -1 }` along the top row, under the app's own controls. Nothing on stock labwc (its title bar).
import QtQuick

Item {
    id: wc
    anchors.fill: parent
    z: 10000
    property real barHeight: 44
    property real size: 34
    property real rightMargin: 6
    property var closeWith: null
    WindowButtons {
        anchors { right: parent.right; rightMargin: wc.rightMargin; top: parent.top; topMargin: Math.max(0, (wc.barHeight - wc.size) / 2) }
        size: wc.size
        closeWith: wc.closeWith
    }
    WindowEdges {}
}
