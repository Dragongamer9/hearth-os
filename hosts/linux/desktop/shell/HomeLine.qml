// One row in a home-server card: an optional icon, the title and the line under it, then whatever goes on the right
// (chips, a switch, buttons). A line above every row but the first; the controller's ring when picked.
import QtQuick
import QtQuick.Layouts

Item {
    id: l
    property real k: 1
    property string icon: ""
    property string title: ""
    property string sub: ""
    property bool first: false
    property bool picked: false
    property real titleSize: 20
    default property alias trailing: rightRow.data
    signal clicked()
    Layout.fillWidth: true
    implicitHeight: Math.max(texts.implicitHeight, rightRow.implicitHeight) + 2 * 12 * k
    Rectangle { visible: !l.first; anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: HomeLook.line }
    Rectangle { anchors.fill: parent; anchors.topMargin: -2 * l.k; anchors.bottomMargin: -2 * l.k; anchors.leftMargin: -12 * l.k; anchors.rightMargin: -12 * l.k; visible: l.picked; color: "transparent"; border.color: HomeLook.accent; border.width: 3 * l.k; radius: 10 * l.k }
    MouseArea { anchors.fill: parent; onClicked: l.clicked() }
    RowLayout {
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
        spacing: 14 * l.k
        Icon { visible: l.icon !== ""; name: l.icon; size: 26 * l.k; color: Theme.accent; Layout.preferredWidth: 28 * l.k }
        ColumnLayout {
            id: texts
            Layout.fillWidth: true
            spacing: 1
            Text { Layout.fillWidth: true; text: l.title; color: HomeLook.text; font.family: Theme.font; font.pixelSize: l.titleSize * l.k; elide: Text.ElideRight; textFormat: Text.StyledText }
            Text { visible: l.sub !== ""; Layout.fillWidth: true; text: l.sub; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * l.k; elide: Text.ElideRight; textFormat: Text.StyledText }
        }
        RowLayout { id: rightRow; spacing: 14 * l.k }
    }
}
