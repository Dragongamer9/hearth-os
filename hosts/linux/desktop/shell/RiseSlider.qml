// The thick slider (volume, brightness, roundness). Hearth: an ember that glows at its tip; the Android style: two pieces
// with a bar between them. Drag, press, the wheel, or ← → with it focused; dimmed with its reason when it can't work.
import QtQuick

Item {
    id: sl
    property string icon: "vol"
    property string label: ""
    property real value: 0               // 0..1
    property string why: ""              // why it can't be moved here
    property bool focused: false
    signal moved(real v)
    implicitHeight: 52
    implicitWidth: 300
    opacity: why === "" ? 1 : 0.45
    Accessible.role: Accessible.Slider
    Accessible.name: label + (why === "" ? " " + Math.round(value * 100) + " percent" : ", " + why)
    readonly property real v: Math.max(0, Math.min(1, value))
    readonly property real at: Rise.android ? Math.max(48, (width - 22) * v) : Math.max(height, width * v)
    RiseFill { visible: !Rise.android; anchors.fill: parent; radius: Rise.pill(height); kind: "k" }
    Rectangle {
        height: parent.height; width: sl.at
        radius: Rise.android ? Rise.r(18) : Rise.pill(height)
        topRightRadius: Rise.android ? 7 : radius; bottomRightRadius: Rise.android ? 7 : radius
        color: Rise.p
        gradient: Rise.android ? null : ember
        Gradient { id: ember; orientation: Gradient.Horizontal; GradientStop { position: 0; color: Rise.f3 } GradientStop { position: 0.55; color: Rise.p } GradientStop { position: 1; color: Rise.f1 } }
    }
    Rectangle {   // the ember's tip
        visible: !Rise.android
        x: sl.at - width - 4; anchors.verticalCenter: parent.verticalCenter; width: parent.height - 16; height: width; radius: width / 2
        color: Rise.mix(Rise.f1, Qt.rgba(1, 1, 1, 1), 0.35)
        Rectangle { anchors.centerIn: parent; width: parent.width * 0.5; height: width; radius: width / 2; color: "white" }
    }
    Rectangle { visible: Rise.android; x: sl.at + 6; y: -4; width: 6; height: parent.height + 8; radius: 3; color: Rise.p }
    Rectangle { visible: Rise.android; x: sl.at + 18; width: Math.max(0, parent.width - x); height: parent.height; color: Rise.pc; radius: 18; topLeftRadius: 7; bottomLeftRadius: 7 }
    RiseIcon { x: 15; anchors.verticalCenter: parent.verticalCenter; name: sl.icon; size: 23; ink: Rise.op }
    Rectangle { anchors { fill: parent; margins: -3 } visible: sl.focused; color: "transparent"; border.width: 2; border.color: Rise.tx; radius: height / 2 }
    MouseArea {
        id: sma
        anchors.fill: parent
        enabled: sl.why === ""
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        function put(x) { sl.moved(Math.max(0, Math.min(1, x / width))); }
        onPressed: m => put(m.x)
        onPositionChanged: m => { if (pressed) put(m.x); }
        onWheel: w => sl.moved(Math.max(0, Math.min(1, sl.v + (w.angleDelta.y > 0 ? 0.05 : -0.05))))
    }
}
