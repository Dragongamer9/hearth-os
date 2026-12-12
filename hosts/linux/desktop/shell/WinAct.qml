pragma Singleton

// What a Mantel app window's own frame does (WindowMove.qml, WindowButtons.qml): maximize or restore.
import QtQuick
import QtQuick.Window
import Quickshell

Singleton {
    function toggleMax(w) {
        if (!w) return;
        if (w.visibility === Window.Maximized) w.showNormal(); else w.showMaximized();
    }
}
