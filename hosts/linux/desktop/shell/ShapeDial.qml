// A clock with hands (the glass years). It moves once a minute; no second hand, so nothing is drawn in between.
import QtQuick

ShapeBase {
    id: dl
    readonly property var t: knows ? knows.time : new Date()
    WorldArt {
        anchors.fill: parent; ox: -112; oy: -112; vw: 224; vh: 224
        body: '<circle r="108" fill="#f4f8fa" stroke="#c9dbe4" stroke-width="8"/>' + [0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330].map(a => '<rect x="-2" y="-96" width="4" height="14" fill="#26485a" transform="rotate(' + a + ')"/>').join("")
    }
    component Hand: Rectangle {
        property real turn: 0
        property real len: 60
        x: dl.width / 2 - width / 2; y: dl.height / 2 - len * dl.k
        width: 7 * dl.k; height: len * dl.k; radius: width / 2; color: "#12303f"; antialiasing: true
        transform: Rotation { origin.x: 3.5 * dl.k; origin.y: height; angle: turn }
    }
    Hand { len: 66; turn: (dl.t.getHours() % 12) * 30 + dl.t.getMinutes() / 2 }
    Hand { len: 90; turn: dl.t.getMinutes() * 6 }
    Rectangle { anchors.centerIn: parent; width: 14 * dl.k; height: width; radius: width / 2; color: "#c4543c" }
}
