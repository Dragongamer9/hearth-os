// Firebox's performance test (firebox.yml, .github/scripts/firebox-perf.sh): the blur demo's bright window with a bar
// sweeping across it behind a Liquid Glass panel that asks for the blur behind it, so every frame changes what's under
// the glass and the compositor has to blur again. PERF_STILL=1: nothing moves (CPU at rest). The client counts the
// frames it was given (FrameAnimation follows the compositor's frame callbacks) and prints "perf-frames <n>" every 5 s.
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    readonly property bool still: Quickshell.env("PERF_STILL") === "1"
    FloatingWindow {
        id: app
        title: "A window behind the glass"
        implicitWidth: 1100
        implicitHeight: 700
        color: "#f5f1e8"
        Repeater {
            model: 12
            Rectangle {
                required property int index
                x: index * 92; y: 0; width: 46; height: 700
                color: ["#e8505b", "#f9a03f", "#f6d743", "#4cb944", "#2e86de", "#8e44ad"][index % 6]
            }
        }
        Rectangle {
            id: bar
            width: 160; height: 700; color: "#111"
            x: 0
            NumberAnimation on x { running: !still; from: 0; to: 940; duration: 2000; loops: Animation.Infinite }
        }
        FrameAnimation {
            id: frames
            running: !still
            property int n: 0
            onTriggered: n++
        }
        Timer { interval: 5000; repeat: true; running: !still; onTriggered: console.log("perf-frames " + frames.n) }
    }
    PanelWindow {
        anchors { top: true; right: true }
        margins { top: 120; right: 220 }
        implicitWidth: 760
        implicitHeight: 460
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "firebox-perf-demo"
        color: "transparent"
        BackgroundEffect.blurRegion: Region { item: card; radius: card.radius }
        Rectangle {
            id: card
            anchors.fill: parent
            radius: 44
            color: Qt.rgba(1, 1, 1, 0.16)
            border.width: 1.5
            border.color: Qt.rgba(1, 1, 1, 0.75)
        }
    }
}
