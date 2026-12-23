// A paper note (the glass years): its name and its lines. A list's lines are ticked with a press; a note's press opens it to
// write in (NoteEdit.qml).
import QtQuick

ShapeBase {
    id: pp
    readonly property bool list: !!knows && knows.kind === "fixlist"
    readonly property var lines: !knows ? [] : list ? knows.items : knows.words.map(w => ({ title: w, done: false }))
    readonly property int room: Math.max(1, Math.floor((height - 60 * k) / (34 * k)))
    Rectangle { anchors.fill: parent; radius: 4 * pp.k; color: "#f7e79a" }
    WorldText { x: 24 * pp.k; width: parent.width - 48 * pp.k; base: 43 * pp.k; heavy: 700; size: 25 * pp.k; color: "#4a3f12"; text: pp.knows ? pp.knows.title : "" }
    WorldText { visible: pp.lines.length === 0; x: 24 * pp.k; width: parent.width - 48 * pp.k; base: 83 * pp.k; size: 24 * pp.k; color: "#4a3f12"; opacity: 0.7; text: "Press to write" }
    Repeater {
        model: pp.lines.slice(0, pp.lines.length > pp.room ? pp.room - 1 : pp.room)
        delegate: WorldText {
            id: ln
            required property var modelData
            required property int index
            x: 24 * pp.k; width: pp.width - 48 * pp.k; base: (83 + index * 34) * pp.k; size: 24 * pp.k; color: "#4a3f12"; text: modelData.title
            font.strikeout: modelData.done === true; opacity: modelData.done ? 0.55 : 1
            Accessible.role: pp.list ? Accessible.CheckBox : Accessible.StaticText; Accessible.name: text
            MouseArea { anchors.fill: parent; enabled: pp.list && !pp.preview; cursorShape: Qt.PointingHandCursor; onClicked: pp.knows.act("tick", ln.index) }
        }
    }
    WorldText { visible: pp.lines.length > pp.room; x: 24 * pp.k; width: parent.width - 48 * pp.k; base: (83 + (pp.room - 1) * 34) * pp.k; size: 21 * pp.k; color: "#4a3f12"; opacity: 0.7; text: (pp.lines.length - pp.room + 1) + " more" }
}
