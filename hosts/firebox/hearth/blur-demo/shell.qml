// Firebox's picture test (firebox.yml): a bright app window, and a Liquid Glass panel over part of it that asks for
// the blur behind it (ext-background-effect-v1, through Quickshell's BackgroundEffect). On Firebox the window shows
// through the panel, blurred, inside the panel's rounded shape; on stock labwc the panel is just see-through.
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    // "another app": stripes, shapes and big words, so blur and its edges are easy to see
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
        Text {
            anchors.centerIn: parent
            text: "Hearth\nbehind the glass"
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 96; font.bold: true
            color: "#111"
        }
    }

    // Mantel-like glass: a layer-shell panel, a rounded clear card that asks for the blur behind it
    PanelWindow {
        id: glass
        anchors { top: true; right: true }
        margins { top: 120; right: 220 }
        implicitWidth: 760
        implicitHeight: 460
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "firebox-blur-demo"
        color: "transparent"
        BackgroundEffect.blurRegion: Region { item: card; radius: card.radius }
        Rectangle {
            id: card
            anchors.fill: parent
            radius: 44
            color: Qt.rgba(1, 1, 1, 0.16)
            border.width: 1.5
            border.color: Qt.rgba(1, 1, 1, 0.75)
            Text {
                anchors.centerIn: parent
                text: "Liquid Glass on Firebox"
                font.pixelSize: 40; font.bold: true
                color: "white"
                style: Text.Outline; styleColor: Qt.rgba(0, 0, 0, 0.25)
            }
        }
    }
}
