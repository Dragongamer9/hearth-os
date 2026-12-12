// The window's edges and corners resize it, with nothing drawn (the owner, Dec 12, 2026: no border): on Firebox only,
// where Mantel's windows have no frame from the desktop (WindowMove.qml). Put this last in the window, over everything:
// it takes only a 6 px strip along each side.
import QtQuick
import QtQuick.Window

Item {
    id: we
    anchors.fill: parent
    visible: DeskState.firebox && !(we.Window.window && we.Window.window.visibility === Window.Maximized)
    readonly property int e: 6
    component Edge: MouseArea {
        property int edges: 0
        hoverEnabled: true
        onPressed: if (we.Window.window) we.Window.window.startSystemResize(edges)
    }
    Edge { x: 0; y: 0; width: we.e * 2; height: we.e * 2; edges: Qt.TopEdge | Qt.LeftEdge; cursorShape: Qt.SizeFDiagCursor }
    Edge { x: we.width - we.e * 2; y: 0; width: we.e * 2; height: we.e * 2; edges: Qt.TopEdge | Qt.RightEdge; cursorShape: Qt.SizeBDiagCursor }
    Edge { x: 0; y: we.height - we.e * 2; width: we.e * 2; height: we.e * 2; edges: Qt.BottomEdge | Qt.LeftEdge; cursorShape: Qt.SizeBDiagCursor }
    Edge { x: we.width - we.e * 2; y: we.height - we.e * 2; width: we.e * 2; height: we.e * 2; edges: Qt.BottomEdge | Qt.RightEdge; cursorShape: Qt.SizeFDiagCursor }
    Edge { x: we.e * 2; y: 0; width: we.width - we.e * 4; height: we.e; edges: Qt.TopEdge; cursorShape: Qt.SizeVerCursor }
    Edge { x: we.e * 2; y: we.height - we.e; width: we.width - we.e * 4; height: we.e; edges: Qt.BottomEdge; cursorShape: Qt.SizeVerCursor }
    Edge { x: 0; y: we.e * 2; width: we.e; height: we.height - we.e * 4; edges: Qt.LeftEdge; cursorShape: Qt.SizeHorCursor }
    Edge { x: we.width - we.e; y: we.e * 2; width: we.e; height: we.height - we.e * 4; edges: Qt.RightEdge; cursorShape: Qt.SizeHorCursor }
}
