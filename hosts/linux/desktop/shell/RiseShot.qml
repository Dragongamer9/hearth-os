// A still picture of the screen, for zooming in while drawing on it (RiseDraw.qml). On its own, so a Quickshell without
// screen copying only loses the zoom.
import QtQuick
import Quickshell.Wayland

ScreencopyView {
    id: v
    property var screen: null
    captureSource: screen
    live: false
    function take() { captureFrame(); }
}
