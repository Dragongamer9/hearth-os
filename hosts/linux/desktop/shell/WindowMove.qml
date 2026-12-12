// Hearth's own window frame (the owner, Dec 12, 2026: "need to remove the ugly border and have the maximise, minimise
// and exit the same height as the file tab"): on Firebox, Mantel's app windows have no title bar or border from the
// desktop (hosts/firebox src/view.c: Firebox draws none for Mantel's own windows, app id org.quickshell), so the
// window's own top row moves it. Put this first in the top row (under its tabs and buttons): its empty parts move the
// window when dragged, a double click maximizes or restores. On stock labwc (the safe fallback) the window keeps
// labwc's title bar and this does nothing. With WindowButtons.qml and WindowEdges.qml.
import QtQuick
import QtQuick.Window

MouseArea {
    id: mv
    anchors.fill: parent
    enabled: DeskState.firebox
    acceptedButtons: Qt.LeftButton
    property point at: Qt.point(0, 0)
    property bool moved: false
    // a move starts once the pointer really moves (so a double click still maximizes)
    onPressed: e => { at = Qt.point(e.x, e.y); moved = false; }
    onPositionChanged: e => {
        if (!pressed || moved || !mv.Window.window) return;
        if (Math.abs(e.x - at.x) + Math.abs(e.y - at.y) < 4) return;
        moved = true;
        mv.Window.window.startSystemMove();
    }
    onDoubleClicked: WinAct.toggleMax(mv.Window.window)
}
