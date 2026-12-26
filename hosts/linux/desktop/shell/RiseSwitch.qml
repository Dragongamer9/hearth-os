// On or off, in the new Hearth look or the Android style: a check in its knob while it's on.
import QtQuick

Item {
    id: s
    property bool on: false
    property string tip: ""
    signal flipped(bool v)
    implicitWidth: 58; implicitHeight: 34
    activeFocusOnTab: true
    Accessible.role: Accessible.CheckBox; Accessible.name: tip; Accessible.checked: on
    Keys.onReturnPressed: s.flipped(!s.on)
    Keys.onSpacePressed: s.flipped(!s.on)
    RiseFill { anchors.fill: parent; radius: 17; kind: s.on ? "on" : "k" }
    Rectangle { visible: s.activeFocus; anchors { fill: parent; margins: -3 } radius: 20; color: "transparent"; border.width: 2; border.color: Rise.tx }
    Rectangle {
        width: 26; height: 26; radius: 13; y: 4; x: s.on ? 28 : 4
        color: s.on ? Rise.op : Rise.dim
        Behavior on x { NumberAnimation { duration: Theme.still ? 0 : Theme.quick; easing.type: Easing.OutCubic } }
        RiseIcon { visible: s.on; anchors.centerIn: parent; size: 16; name: "check"; ink: Rise.p }
    }
    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: s.flipped(!s.on) }
}
