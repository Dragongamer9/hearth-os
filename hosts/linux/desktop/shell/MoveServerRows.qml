// Settings › Home server, after a move to Hearth OS from scratch and until every step is done: how far each part is (MoveServerLines.qml, the card's own lines).
import QtQuick
import QtQuick.Window
import QtQuick.Layouts

SetBase {
    id: ms
    Layout.fillWidth: true
    Layout.bottomMargin: 9
    interactive: false
    visible: move.server && !!move.fin && !move.fin.done && lines.lines.length > 0
    implicitHeight: col.implicitHeight + 36
    radius: SetStyle.bigRadius
    MoveHere { id: move; onKnownChanged: if (server) finish() }
    Column {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 18 }
        Text { text: "Finish moving your home server"; color: Theme.text; font.family: Theme.font; font.pixelSize: 19; font.weight: Font.DemiBold }
        Text { width: parent.width; topPadding: 4; bottomPadding: 6; text: "Most of it happens by itself. Without internet it waits, says so here, and goes on by itself."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.WordWrap }
        // (the card's lines, in Settings' own measure)
        Item {
            width: parent.width; height: lines.implicitHeight * lines.scale
            MoveServerLines { id: lines; scale: 0.78; transformOrigin: Item.TopLeft; width: parent.width / scale; move: move; on: ms.visible && ms.Window.window !== null && ms.Window.window.visible }
        }
    }
}
