// CPU, memory, a drive or the graphics card in use. Hearth: a little fireplace whose fire is as tall as what it shows; the
// Android style: a tall card that fills up. A value that can't be read (-1) says so and has no fire.
import QtQuick
import QtQuick.Shapes
import "rise.js" as R

Item {
    id: m
    property string label: ""
    property string icon: "cpu"
    property int value: -1
    property bool second: false          // the Android style's second color
    signal pressed()
    readonly property real v: Math.max(0, Math.min(100, value)) / 100
    Accessible.role: Accessible.Button
    Accessible.name: label + (value < 0 ? " can't be read" : " " + value + " percent")
    RiseFill { anchors.fill: parent; radius: Rise.r(Rise.android ? 30 : 26); kind: "k"; visible: !Rise.android; over: ma.containsMouse }
    // ---- the Android style
    Rectangle {
        id: card
        visible: Rise.android
        anchors.fill: parent; radius: Rise.r(30); clip: true
        color: Rise.a(m.second ? Rise.tc : Rise.pc, 0.72)
        Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: Math.max(parent.radius, parent.height * m.v); radius: 22; bottomLeftRadius: 30; bottomRightRadius: 30; visible: m.value >= 0
            color: m.second ? Rise.mix(Rise.tc, Rise.t, 0.34) : Rise.mix(Rise.pc, Rise.p, 0.34); Behavior on height { NumberAnimation { duration: Theme.still ? 0 : Theme.calm } } }
        RiseIcon { x: 18; y: 18; name: m.icon; size: 26 }
        Column { x: 18; anchors { bottom: parent.bottom; bottomMargin: 14 } spacing: 0
            RiseText { text: m.label; font.pixelSize: 16; font.weight: Font.DemiBold }
            RiseText { text: m.value < 0 ? "–" : m.value + "%"; face: "digits"; font.pixelSize: 32 } }
    }
    // ---- Hearth's fireplaces
    Item {
        visible: !Rise.android
        anchors.fill: parent
        Shape {
            id: arch
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 14; bottom: num.top; bottomMargin: 6 }
            width: Math.min(112, parent.width - 20)
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: 4; strokeColor: Rise.mix(Rise.pc, Rise.tx, 0.84); fillColor: Rise.k
                fillGradient: RadialGradient { centerX: arch.width / 2; centerY: arch.height; centerRadius: Math.max(1, arch.height * (0.3 + 0.7 * m.v)); focalX: centerX; focalY: centerY
                    GradientStop { position: 0; color: Rise.mix(Rise.k, Rise.p, m.value < 0 ? 0.08 : 0.55) } GradientStop { position: 0.9; color: Rise.k } }
                PathSvg { path: { const w = arch.width - 4, h = arch.height - 4, r = Math.min(w / 2, h - 12), b = 10; return "M2 " + (r + 2) + " A" + w / 2 + " " + r + " 0 0 1 " + (w + 2) + " " + (r + 2) + " L" + (w + 2) + " " + (h + 2 - b) + " A" + b + " " + b + " 0 0 1 " + (w + 2 - b) + " " + (h + 2) + " L" + (b + 2) + " " + (h + 2) + " A" + b + " " + b + " 0 0 1 2 " + (h + 2 - b) + " Z"; } }
            }
        }
        RiseFlame { visible: m.value >= 0; anchors.horizontalCenter: arch.horizontalCenter; width: arch.width * 0.48; height: arch.height * (0.12 + 0.72 * m.v); y: arch.y + arch.height - 9 - height; Behavior on height { NumberAnimation { duration: Theme.still ? 0 : Theme.calm } } }
        RiseText { id: num; anchors { horizontalCenter: parent.horizontalCenter; bottom: lab.top; bottomMargin: -1 } text: m.value < 0 ? "–" : m.value + "%"; face: "digits"; font.pixelSize: 26 }
        RiseText { id: lab; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 10 } text: m.label; quiet: true; font.pixelSize: 15 }
    }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: m.pressed() }
}
