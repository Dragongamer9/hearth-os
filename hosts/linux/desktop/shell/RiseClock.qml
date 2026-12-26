// The big clock (the dashboard, the lock screen, a widget). Hearth: the time in an arch over a fire in a fireplace. The
// Android style: four big round digits, their colors crossing.
import QtQuick
import QtQuick.Shapes
import Quickshell
import "rise.js" as R

Item {
    id: rc
    property real size: 196              // a digit's height on the board
    property date now: clock.date
    property bool plain: false           // the lock screen staying on: no glow
    readonly property string hh: { const h = now.getHours(); return String(Settings.clock24 ? h : (h + 11) % 12 + 1); }
    readonly property string mm: ("0" + now.getMinutes()).slice(-2)
    implicitWidth: Rise.android ? Math.round(size * 1.19) : Math.round(size * 1.16)
    implicitHeight: Rise.android ? Math.round(size * 1.58) : Math.round(size * 1.9)
    SystemClock { id: clock; precision: SystemClock.Minutes }
    Accessible.name: hh + ":" + mm

    Loader { anchors.fill: parent; sourceComponent: Rise.android ? digits : fireplace }
    Component {
        id: digits
        Item {
            readonly property string four: ("0" + rc.hh).slice(-2) + rc.mm
            Repeater {
                model: 4
                delegate: Text {
                    required property int index
                    x: (index % 2) * rc.size * 0.58; y: Math.floor(index / 2) * rc.size * 0.77 - rc.size * 0.12
                    z: index
                    text: parent.four.charAt(index)
                    color: index === 1 || index === 2 ? Rise.p : Rise.tx
                    font.family: Rise.digits; font.weight: Font.Bold; font.pixelSize: rc.size
                    style: Text.Outline; styleColor: rc.plain ? "#000000" : Rise.s
                    lineHeight: 0.82
                }
            }
        }
    }
    Component {
        id: fireplace
        Item {
            id: fp
            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: Math.max(3, rc.size * 0.024); strokeColor: Rise.mix(Rise.pc, Rise.tx, 0.84); fillColor: Rise.k
                    fillGradient: RadialGradient { centerX: fp.width / 2; centerY: fp.height; centerRadius: fp.height * 0.7; focalX: centerX; focalY: centerY
                        GradientStop { position: 0; color: Rise.mix(Rise.k, Rise.p, rc.plain ? 0.2 : 0.46) } GradientStop { position: 0.85; color: Rise.k } }
                    PathSvg { path: { const w = fp.width - 4, h = fp.height - 4, r = w / 2, b = 12; return "M2 " + (r + 2) + " A" + r + " " + r + " 0 0 1 " + (w + 2) + " " + (r + 2) + " L" + (w + 2) + " " + (h - b) + " A" + b + " " + b + " 0 0 1 " + (w + 2 - b) + " " + (h + 2) + " L" + (b + 2) + " " + (h + 2) + " A" + b + " " + b + " 0 0 1 2 " + (h - b) + " Z"; } }
                }
            }
            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                y: rc.size * 0.24
                spacing: -rc.size * 0.1
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: rc.hh; color: Rise.tx; font.family: Rise.digits; font.weight: Font.Bold; font.pixelSize: rc.size * 0.5; font.letterSpacing: -rc.size * 0.017 }
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: rc.mm; color: Rise.p; font.family: Rise.digits; font.weight: Font.Bold; font.pixelSize: rc.size * 0.5; font.letterSpacing: -rc.size * 0.017 }
            }
            Rectangle {   // the log
                x: fp.width * 0.16; width: fp.width * 0.68; height: rc.size * 0.09; radius: height / 2; y: fp.height - rc.size * 0.16
                gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: "#3a2115" } GradientStop { position: 0.5; color: "#7a4526" } GradientStop { position: 1; color: "#3a2115" } }
            }
            Repeater {
                model: [[0.2, 0.17, 0.4], [0.375, 0.25, 0.62], [0.63, 0.17, 0.36]]
                delegate: RiseFlame { required property var modelData; required property int index; x: fp.width * modelData[0]; width: fp.width * modelData[1]; height: rc.size * modelData[2]; y: fp.height - rc.size * 0.1 - height; still: rc.plain; beat: index }
            }
        }
    }
}
