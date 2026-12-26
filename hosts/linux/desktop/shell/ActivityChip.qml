// The room you're in (Rooms, docs/ROOMS.md; mockups docs/mockups/rooms/1-desk.png and 2-couch.png): at the start of the
// bar, after the Hearth button, always. Its icon, its name and a ^, filled with the room's colour (the accent: the
// room's own colour, or yours when you picked "my own accent" or the room has none). The Mantel overhaul (desk-02): press
// it for a peek at every room (RoomPeek.qml; "Super+Tab for all of them" opens "Where are you?"), scroll on it to step
// through your rooms; after a rule walked you in by itself, "↶ Undo" sits beside it (walks you back). Down a side of the
// screen (an upright bar) only its icon shows. Rooms turned off: nothing to show.
import QtQuick
import "activities.js" as A
import QtQuick.Layouts
import QtQuick.Window

Rectangle {
    id: chip
    readonly property bool wanted: true
    // In a whole theme (docs/mockups/whole-themes) the bar is that desktop's, with no chip while you're in your main room;
    // walk into another one and it says so. Super+Tab opens your rooms in every theme.
    visible: !Settings.roomsOff && !(Theme.whole && Activities.cur && Activities.cur.id === A.DEFAULT)
    property real pillSize: 24
    property bool portrait: false
    property real tall: 0                  // in the Liquid Glass pill: as tall as what's beside it, and a pill of glass itself (its icon in the room's colour), not a solid block
    readonly property bool glass: tall > 0 && !portrait
    implicitWidth: portrait ? pillSize + 12 : row.implicitWidth + pillSize * 0.9
    implicitHeight: glass ? tall : pillSize + 8
    radius: glass ? height / 2 : Math.min(height / 2, Theme.radius)
    // the room's colour on the bar (board 2's "the bar and Where are you?"), else the accent
    readonly property color fill: Activities.cur && Activities.cur.colorOn.bar && A.color(Activities.cur.color) ? Activities.cur.color : Theme.accent
    readonly property color ink: glass ? Theme.text : 0.299 * fill.r + 0.587 * fill.g + 0.114 * fill.b > 0.6 ? "#1d1406" : "#ffffff"
    color: glass ? Qt.rgba(1, 1, 1, ma.pressed ? 0.34 : ma.containsMouse ? 0.28 : Theme.dark ? 0.16 : 0.45) : ma.pressed ? Qt.darker(fill, 1.15) : ma.containsMouse ? Qt.lighter(fill, 1.08) : fill
    border.width: chip.activeFocus ? 2 : glass ? 1 : 0
    border.color: chip.activeFocus ? Theme.text : Qt.rgba(1, 1, 1, Theme.dark ? 0.28 : 0.8)
    Behavior on color { ColorAnimation { duration: Settings.reduceMotion ? 0 : 220; easing.type: Easing.OutCubic } }
    Accessible.role: Accessible.Button
    Accessible.name: "Room: " + Activities.name + ". Press to pick a room"
    activeFocusOnTab: true
    Keys.onReturnPressed: chip.peek()
    Keys.onSpacePressed: chip.peek()
    // the peek opens above (or beside) the chip, from where it is on the screen
    function peek() { const p = chip.mapToItem(null, 0, 0); Activities.openPeek(chip.Window.window ? chip.Window.window.screen : null, p.x + chip.width / 2); }
    RowLayout {
        id: row
        anchors.centerIn: parent
        spacing: 7
        Icon { name: Activities.cur ? Activities.cur.icon : "display"; size: chip.pillSize * (chip.glass ? 0.8 : 0.72); color: chip.glass ? chip.fill : chip.ink }
        Text {
            visible: !chip.portrait
            text: Activities.name
            color: chip.ink; font.family: Theme.font; font.pixelSize: Math.round(chip.pillSize * 0.6); font.weight: Font.Bold
        }
        Icon { visible: !chip.portrait; name: "chevd"; size: chip.pillSize * 0.5; color: chip.ink }
        // a rule walked you in (Walk in and tell me): Undo, right here
        Rectangle {
            id: undoPill
            visible: !chip.portrait && SettingsNav.undoWalk !== null
            implicitWidth: undoT.implicitWidth + 16; implicitHeight: chip.pillSize * 0.85; radius: height / 2
            color: Qt.rgba(0, 0, 0, 0.18)
            Text { id: undoT; anchors.centerIn: parent; text: "↶ Undo"; color: chip.ink; font.family: Theme.font; font.pixelSize: Math.round(chip.pillSize * 0.5); font.weight: Font.DemiBold }
        }
    }
    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: m => { if (undoPill.visible && m.x >= undoPill.mapToItem(chip, 0, 0).x) SettingsNav.undoWalk(); else chip.peek(); }
        onWheel: wheel => Activities.step(wheel.angleDelta.y < 0 ? 1 : -1)
    }
}
