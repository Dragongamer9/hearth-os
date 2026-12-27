// A round-ended button in the new Hearth look or the Android style: words, an icon, or both.
import QtQuick

Item {
    id: b
    property string text: ""
    property string icon: ""
    property string tip: text            // what a screen reader says
    property string kind: "q"            // on | q | k | none (only its words, until the pointer is on it)
    property bool quietText: false
    property int size: 46                // its height
    property int pixels: 17
    property bool focused: false
    property string why: ""              // why it can't be pressed now
    property real radius: Rise.pill(height)
    signal clicked()
    implicitHeight: size
    implicitWidth: text === "" ? size : row.implicitWidth + 44
    opacity: why === "" ? 1 : 0.45
    Accessible.role: Accessible.Button
    Accessible.name: why === "" ? tip : tip + ", " + why
    RiseFill { anchors.fill: parent; radius: b.radius; kind: b.kind; visible: b.kind !== "none" || area.containsMouse; over: area.containsMouse && b.why === "" }
    Rectangle { anchors { fill: parent; margins: -3 } visible: b.focused; color: "transparent"; border.width: 2; border.color: Rise.tx; radius: b.radius + 3 }
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 10
        RiseIcon { visible: b.icon !== ""; name: b.icon; size: Math.round(b.size * 0.46); ink: b.kind === "on" ? Rise.op : Rise.tx; anchors.verticalCenter: parent.verticalCenter }
        RiseText { visible: b.text !== ""; text: b.text; font.pixelSize: b.pixels; font.weight: b.quietText ? Font.Medium : Font.Bold; color: b.kind === "on" ? Rise.op : b.quietText ? Rise.dim : Rise.tx; anchors.verticalCenter: parent.verticalCenter }
    }
    MouseArea { id: area; anchors.fill: parent; enabled: b.why === ""; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: b.clicked() }
}
