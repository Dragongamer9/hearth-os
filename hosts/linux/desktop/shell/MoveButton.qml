// A button on the move's cards (docs/mockups/move-from-debian): round, the main one in the accent, with a ring while it has the focus.
import QtQuick

Rectangle {
    id: b
    property string text
    property string icon
    property bool main: false
    property bool small: false
    property string off: ""                 // why it can't be pressed now ("" = it can)
    readonly property bool pick: true       // (MoveCards' arrows look for this)
    signal pressed()
    function go() { if (off === "") pressed(); }
    implicitWidth: r.implicitWidth + (small ? 56 : 76)
    implicitHeight: small ? 49 : 66
    radius: height / 2
    opacity: off === "" ? 1 : 0.5
    activeFocusOnTab: true
    color: main ? Theme.accent : over.hovered ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.12) : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.055)
    gradient: main ? fire : null
    Gradient {
        id: fire
        orientation: Gradient.Horizontal
        GradientStop { position: 0; color: Qt.colorEqual(Theme.accent, "#ff8a3d") ? "#ff7a2e" : Qt.darker(Theme.accent, 1.06) }
        GradientStop { position: 1; color: Qt.colorEqual(Theme.accent, "#ff8a3d") ? "#ffa34b" : Qt.lighter(Theme.accent, 1.1) }
    }
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.description: off
    Accessible.onPressAction: go()
    Keys.onReturnPressed: go()
    Keys.onEnterPressed: go()
    Keys.onSpacePressed: go()
    Repeater {
        // the soft light around it
        model: b.activeFocus ? 15 : 0
        Rectangle {
            required property int index
            anchors { fill: parent; margins: -(9 + index * 3) * 1; topMargin: -(3 + index * 3) * 1; bottomMargin: -(13 + index * 3) * 1 }
            radius: height / 2; color: "transparent"; border.width: 3 * 1; border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.17 * Math.pow(1 - index / 15, 2))
        }
    }
    Rectangle {
        visible: b.activeFocus
        anchors { fill: parent; margins: -6 }
        radius: height / 2; color: "transparent"; border.width: 3; border.color: Qt.lighter(Theme.accent, 1.12)
    }
    Row {
        id: r
        anchors.centerIn: parent
        spacing: 12
        Icon { visible: b.icon !== ""; name: b.icon; size: 30; color: t.color; anchors.verticalCenter: parent.verticalCenter }
        Text { id: t; text: b.text; color: b.main ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: b.small ? 19 : 23; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
    }
    HoverHandler { id: over; cursorShape: b.off === "" ? Qt.PointingHandCursor : Qt.ArrowCursor }
    TapHandler { onTapped: { b.forceActiveFocus(); b.go(); } }
}
