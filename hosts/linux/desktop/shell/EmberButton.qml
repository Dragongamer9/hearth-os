// An ember glass pill: the one main action on a glass surface (docs/mockups/mantel-glass, "The glass itself").
// A full pill, the accent filling it, a lit top edge. Focus is a bright ring. It takes clicks and Enter / Space.
import QtQuick

Rectangle {
    id: btn
    property string label: ""
    signal clicked()
    implicitHeight: 36
    implicitWidth: words.implicitWidth + 36
    radius: height / 2
    color: area.containsMouse ? Qt.lighter(Theme.emberFill, 1.08) : Theme.emberFill
    border.width: activeFocus ? 2 : 1
    border.color: activeFocus ? Theme.text : Theme.emberEdge
    Rectangle {   // light along the top edge
        x: parent.radius * 0.5; width: parent.width - 2 * x; y: 1; height: 2; radius: 1
        color: Qt.rgba(1, 1, 1, Theme.dark ? 0.55 : 0.85)
    }
    Text {
        id: words
        anchors.centerIn: parent
        text: btn.label
        color: Theme.accentInk
        font.family: Theme.font
        font.pixelSize: 14
        font.weight: Font.DemiBold
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: { btn.forceActiveFocus(); btn.clicked(); }
    }
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { btn.clicked(); e.accepted = true; }
    }
    Accessible.name: label
    Accessible.role: Accessible.Button
    Accessible.onPressAction: clicked()
}
