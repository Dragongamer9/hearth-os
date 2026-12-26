// The tools in the bar while you draw on the screen (board 6): the six tools, four colors, undo, a picture of it, done.
import QtQuick
import "rise-draw.js" as D
import "rise.js" as R

Row {
    id: t
    property var draw: null
    spacing: 9
    Repeater {
        model: D.TOOLS
        delegate: RiseButton {
            required property var modelData
            readonly property bool lit: !!t.draw && (modelData.id === "spot" ? t.draw.spot : modelData.id === "zoom" ? t.draw.zoom > 1 : t.draw.tool === modelData.id)
            size: 60; radius: lit ? Rise.r(20) : Rise.pill(60); icon: modelData.icon; kind: lit ? "on" : "k"; tip: modelData.name + (lit ? ", on" : "")
            onClicked: t.draw.pick(modelData.id)
            RiseText { visible: parent.lit && parent.modelData.id === "zoom"; anchors { right: parent.right; bottom: parent.bottom; margins: 7 } text: t.draw ? t.draw.zoom + "×" : ""; font.pixelSize: 13; font.weight: Font.Bold; color: Rise.op }
        }
    }
    Item { width: 2; height: 1 }
    Repeater {
        model: D.INKS
        delegate: Item {
            required property string modelData
            readonly property bool lit: !!t.draw && t.draw.inkHex === modelData
            width: 44; height: 60
            Accessible.role: Accessible.RadioButton; Accessible.name: "Color " + modelData; Accessible.checked: lit
            RiseSwatch { visible: parent.lit; anchors.centerIn: parent; size: 44; tint: parent.modelData }
            Rectangle { visible: !parent.lit; anchors.centerIn: parent; width: 44; height: 44; radius: 22; color: parent.modelData }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: t.draw.inkHex = parent.modelData }
        }
    }
    Item { width: 2; height: 1 }
    RiseButton { size: 60; kind: "k"; icon: "undo"; tip: "Undo"; why: t.draw && t.draw.undone.length ? "" : "nothing to undo"; onClicked: t.draw.undo() }
    RiseButton { size: 60; kind: "k"; icon: "cam"; tip: "Save a picture of it"; onClicked: t.draw.save() }
    RiseButton { size: 60; kind: "k"; tip: "Done"; onClicked: t.draw.close(); Repeater { model: [45, -45]; delegate: Rectangle { required property int modelData; anchors.centerIn: parent; width: 20; height: 2.2; radius: 1; rotation: modelData; antialiasing: true; color: Rise.tx } } }
}
