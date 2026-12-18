// A pill you can press (Rooms, fully customizable): "Every room" / "Couch" on each setting, filters, chips, buttons.
// on: filled (the room's colour when tint is given, else the accent); solid: a main button. Focus, mouse, touch and the
// controller as every Settings control (SetBase).
import QtQuick

SetBase {
    id: pill
    property string text
    property string icon: ""
    property bool on: false
    property bool solid: false
    property bool dashed: false
    property bool small: false
    property color tint: Theme.accent
    readonly property color fill: on || solid ? tint : "transparent"
    // readable words on the fill (dark on a light colour like Couch's yellow, white on a dark one)
    readonly property color ink: 0.299 * tint.r + 0.587 * tint.g + 0.114 * tint.b > 0.6 ? "#1d1406" : "#ffffff"
    implicitWidth: row.implicitWidth + (small ? 18 : 26)
    implicitHeight: small ? 28 : 36
    radius: height / 2
    color: on || solid ? fill : (hover2.containsMouse ? SetStyle.tint(Theme.text, 0.08) : SetStyle.tint(Theme.text, 0.05))
    border.width: dashed ? 1 : (on || solid ? 0 : 1)
    border.color: SetStyle.tint(Theme.text, dashed ? 0.35 : 0.12)
    opacity: enabled ? 1 : 0.45
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 6
        Icon { visible: pill.icon !== ""; name: pill.icon || "dot"; size: pill.small ? 13 : 15; color: pill.on || pill.solid ? pill.ink : Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Text {
            text: pill.text
            color: pill.on || pill.solid ? pill.ink : Theme.text
            font.family: Theme.font; font.pixelSize: pill.small ? 12 : 14; font.weight: pill.on || pill.solid ? Font.DemiBold : Font.Normal
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    MouseArea { id: hover2; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.NoButton }
}
