// The room you're in (Rooms, docs/ROOMS.md; mockups docs/mockups/rooms/1-desk.png and 2-couch.png): at the start of the
// bar, after the Hearth button, always. Its icon, its name and a ^, filled with the room's colour (the accent: the
// room's own colour, or yours when you picked "my own accent" or the room has none). Press it for "Where are you?",
// scroll on it to step through your rooms. Down a side of the screen (an upright bar) only its icon shows.
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: chip
    readonly property bool wanted: true
    property real pillSize: 24
    property bool portrait: false
    implicitWidth: portrait ? pillSize + 12 : row.implicitWidth + pillSize * 0.9
    implicitHeight: pillSize + 8
    radius: Math.min(height / 2, Theme.radius)
    color: ma.pressed ? Qt.darker(Theme.accent, 1.15) : ma.containsMouse ? Qt.lighter(Theme.accent, 1.08) : Theme.accent
    border.width: chip.activeFocus ? 2 : 0
    border.color: Theme.text
    Behavior on color { ColorAnimation { duration: Settings.reduceMotion ? 0 : 220; easing.type: Easing.OutCubic } }
    Accessible.role: Accessible.Button
    Accessible.name: "Room: " + Activities.name + ". Press to pick a room"
    activeFocusOnTab: true
    Keys.onReturnPressed: Activities.openSwitcher()
    Keys.onSpacePressed: Activities.openSwitcher()
    RowLayout {
        id: row
        anchors.centerIn: parent
        spacing: 7
        Icon { name: Activities.cur ? Activities.cur.icon : "display"; size: chip.pillSize * 0.72; color: Theme.accentInk }
        Text {
            visible: !chip.portrait
            text: Activities.name
            color: Theme.accentInk; font.family: Theme.font; font.pixelSize: Math.round(chip.pillSize * 0.6); font.weight: Font.Bold
        }
        Icon { visible: !chip.portrait; name: "chevu"; size: chip.pillSize * 0.5; color: Theme.accentInk }
    }
    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: Activities.openSwitcher()
        onWheel: wheel => Activities.step(wheel.angleDelta.y < 0 ? 1 : -1)
    }
}
