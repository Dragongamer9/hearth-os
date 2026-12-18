// A room's mark (Rooms, fully customizable, board 2): its own picture, its letters, or one of the 28 icons, on its colour.
// room null: Every room's gear.
import QtQuick
import "activities.js" as A

Rectangle {
    id: g
    property var room: null
    property int size: 40
    readonly property color tint: room && A.color(room.color) ? room.color : Theme.accent
    width: size; height: size
    radius: size * 0.28
    color: room ? Qt.rgba(tint.r, tint.g, tint.b, 0.22) : SetStyle.tint(Theme.text, 0.08)
    Image {
        id: pic
        visible: !!g.room && g.room.pic !== "" && status === Image.Ready
        anchors.fill: parent; anchors.margins: 2
        source: g.room && g.room.pic ? "file://" + g.room.pic : ""
        fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true
        sourceSize: Qt.size(g.size * 2, g.size * 2)
    }
    Text {
        visible: !pic.visible && !!g.room && g.room.letters !== ""
        anchors.centerIn: parent
        text: g.room ? g.room.letters : ""
        color: Theme.text; font.family: Theme.font; font.pixelSize: g.size * 0.4; font.weight: Font.Bold
    }
    Icon {
        visible: !pic.visible && !(g.room && g.room.letters !== "")
        anchors.centerIn: parent
        name: g.room ? g.room.icon : "gear"
        size: g.size * 0.6
        color: Theme.text
    }
}
