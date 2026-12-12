// Firebox's "one app over another" pictures (firebox.yml): a bright app window behind (stripes and big words); in
// front of it firebox.yml opens a see-through Hearth app window (foot with app id hearth-glass-demo and a background
// with alpha), which Firebox blurs behind by itself (its automatic glass for "hearth-" app ids), at blur 15, 50 and 90.
import QtQuick
import Quickshell

ShellRoot {
    FloatingWindow {
        title: "The app behind"
        implicitWidth: 1200
        implicitHeight: 760
        color: "#f5f1e8"
        Repeater {
            model: 13
            Rectangle {
                required property int index
                x: index * 92; y: 0; width: 46; height: 760
                color: ["#e8505b", "#f9a03f", "#f6d743", "#4cb944", "#2e86de", "#8e44ad"][index % 6]
            }
        }
        Text {
            anchors.centerIn: parent
            text: "The app\nbehind"
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: 110; font.bold: true
            color: "#111"
        }
    }
}
