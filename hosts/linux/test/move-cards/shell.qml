// Only the move's cards of Mantel over a wallpaper, or its rows in Settings (cards.sh puts this in place of Mantel's own shell.qml).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    readonly property bool rows: Quickshell.env("MOVE_ROWS") === "1"
    PanelWindow {
        WlrLayershell.layer: WlrLayer.Background
        exclusionMode: ExclusionMode.Ignore
        anchors { top: true; bottom: true; left: true; right: true }
        color: Theme.bg
        Image { visible: !rows; width: parent.width * 1.12; height: width * 9 / 16; x: -parent.width * 0.06; y: (parent.height - height) * 0.3; source: "file://" + Quickshell.env("MOVE_WALL") }
        Flickable {
            visible: rows
            anchors { fill: parent; margins: 40 }
            contentHeight: c.implicitHeight; clip: true
            ColumnLayout { id: c; width: Math.min(1000, parent.width); Loader { Layout.fillWidth: true; active: rows; sourceComponent: Component { ColumnLayout { MoveRows { id: mr } Item { implicitHeight: 24 } MoveServerRows {} } } } }
        }
    }
    Loader { active: !rows; source: "MoveCards.qml"; onStatusChanged: if (status === Loader.Error) console.warn("MoveCards.qml failed to load") }
}
