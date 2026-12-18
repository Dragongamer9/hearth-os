// The window's own Minimize, Maximize and Close (the owner, Dec 12, 2026: "have the maximise, minimise and exit the
// same height as the file tab"): in line with the window's top row (Hearth Files' tabs, another app's header), as tall
// as `size`. Only once the desktop draws no title bar for Mantel's windows (OwnFrames.on: Firebox, or labwc with the
// own-frames rule); until then its title bar has them and these are hidden (never doubled, never missing). Close closes the window as the title
// bar's did (the app's own onVisibleChanged), or calls `closeWith` when the app gives one.
import QtQuick
import QtQuick.Window

Row {
    id: wb
    property real size: 38
    property var closeWith: null
    visible: OwnFrames.on
    spacing: 2
    readonly property bool maxed: wb.Window.window ? wb.Window.window.visibility === Window.Maximized : false
    Repeater {
        model: ["min", "max", "close"]
        delegate: Rectangle {
            id: b
            required property string modelData
            width: Math.round(wb.size * 1.2); height: wb.size
            radius: Theme.r(9)
            color: !hov.containsMouse ? "transparent" : modelData === "close" ? "#c42b1c" : Theme.panel2
            activeFocusOnTab: false
            Accessible.role: Accessible.Button
            Accessible.name: modelData === "min" ? "Minimize" : modelData === "max" ? (wb.maxed ? "Restore" : "Maximize") : "Close"
            readonly property color ink: hov.containsMouse && modelData === "close" ? "white" : Theme.text
            Rectangle { visible: b.modelData === "min"; anchors.centerIn: parent; width: 11; height: 1.5; color: b.ink }
            Rectangle {
                visible: b.modelData === "max"; anchors.centerIn: parent; width: 10; height: 10; radius: 2
                color: "transparent"; border.width: 1.5; border.color: b.ink
            }
            Rectangle {   // restore: a second square behind
                visible: b.modelData === "max" && wb.maxed; x: parent.width / 2 - 2; y: parent.height / 2 - 8; width: 10; height: 10; radius: 2
                color: "transparent"; border.width: 1.5; border.color: b.ink; z: -1
            }
            Repeater {   // close: a plain ✕, drawn like the other two (the same weight)
                model: b.modelData === "close" ? [45, -45] : []
                delegate: Rectangle { required property int modelData; anchors.centerIn: parent; width: 13; height: 1.5; color: b.ink; rotation: modelData; antialiasing: true }
            }
            MouseArea {
                id: hov
                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    const w = wb.Window.window;
                    if (!w) return;
                    if (b.modelData === "min") w.showMinimized();
                    else if (b.modelData === "max") WinAct.toggleMax(w);
                    else if (typeof wb.closeWith === "function") wb.closeWith();
                    else w.close();
                }
            }
        }
    }
}
