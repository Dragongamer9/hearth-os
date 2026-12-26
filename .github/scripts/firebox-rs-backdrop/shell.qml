// The wallpaper of the side by side test (firebox-rs-test.py): many colors, none of them a test window's, so a picture
// of an empty desktop is never one flat color and a blank one can be told apart from it.
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    Variants {
        model: Quickshell.screens
        PanelWindow {
            required property var modelData
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Background
            WlrLayershell.namespace: "test-backdrop"
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0; color: "#3a2f4a" }
                    GradientStop { position: 1; color: "#8a6a50" }
                }
            }
            Repeater {
                model: 24
                Rectangle {
                    required property int index
                    x: (index % 6) * parent.width / 6 + 20; y: Math.floor(index / 6) * parent.height / 4 + 20
                    width: 90; height: 60; color: Qt.hsva(index / 24, 0.25, 0.75, 1)
                }
            }
        }
    }
}
