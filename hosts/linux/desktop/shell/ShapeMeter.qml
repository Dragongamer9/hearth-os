// Progress (the glass years): the name, how far along, a bar that fills, and a line.
import QtQuick

ShapeBase {
    id: mt
    readonly property real p: knows ? knows.progress : -1
    property real at: Math.max(0, p)
    Behavior on at { enabled: !Theme.still && !mt.preview; NumberAnimation { duration: 500; easing.type: Easing.OutCubic } }
    Rectangle { anchors.fill: parent; radius: 12 * mt.k; color: "#12303f" }
    WorldText { x: 24 * mt.k; width: 170 * mt.k; base: 44 * mt.k; heavy: 700; size: 25 * mt.k; color: "#ffffff"; text: mt.knows ? mt.knows.title : "" }
    WorldText { anchors { right: parent.right; rightMargin: 24 * mt.k } base: 44 * mt.k; heavy: 700; size: 25 * mt.k; color: "#8fe0b0"; text: mt.knows ? mt.knows.value : "" }
    Rectangle {
        x: 24 * mt.k; y: 66 * mt.k; width: mt.width - 48 * mt.k; height: 16 * mt.k; radius: height / 2; color: "#3a5a6a"
        Rectangle { visible: mt.p >= 0; width: Math.max(height, parent.width * mt.at); height: parent.height; radius: height / 2; color: "#8fe0b0" }
    }
    WorldText { x: 24 * mt.k; width: mt.width - 48 * mt.k; base: 120 * mt.k; size: 23 * mt.k; color: "#dcebf2"; text: mt.knows ? mt.knows.said : "" }
}
