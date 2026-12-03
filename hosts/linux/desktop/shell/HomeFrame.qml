// A home-server page, full screen as on the boards (docs/mockups/home-server): the PC's name and Server mode with the
// clock along the top, the page's icon, title and line with what sits on its right (a chip or a button), what's on
// the page, and the controller's keys along the bottom with B back to the dashboard. Draw-only: the page says what
// the keys do (keys: [[letter, text, name]]); a click on one sends its name.
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: f
    property real k: 1
    property string host: ""
    property string icon: "dot"
    property string title: ""
    property string sub: ""
    property var keys: []
    property string back: "Back to the dashboard"
    default property alias content: body.data
    property alias corner: cornerRow.data
    signal pressed(string name)
    color: HomeLook.bg

    property date now: new Date()
    Timer { interval: 15000; running: f.visible; repeat: true; triggeredOnStart: true; onTriggered: f.now = new Date() }

    // The top: the PC, Server mode, the time.
    RowLayout {
        id: top
        anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: 48 * f.k; rightMargin: 48 * f.k; topMargin: 18 * f.k }
        spacing: 14 * f.k
        Icon { name: "server"; size: 26 * f.k; color: Theme.accent }
        Text { text: f.host; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 28 * f.k; font.weight: Font.Bold }
        Rectangle {
            implicitWidth: pillRow.implicitWidth + 16 * f.k; implicitHeight: pillRow.implicitHeight + 4 * f.k
            radius: 6 * f.k; color: "transparent"; border.color: "#6b4a2a"; border.width: 1
            Row { id: pillRow; anchors.centerIn: parent; spacing: 4 * f.k
                Icon { name: "server"; size: 13 * f.k; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
                Text { text: "Server mode"; color: HomeLook.accent; font.family: Theme.font; font.pixelSize: 14 * f.k } }
        }
        Item { Layout.fillWidth: true }
        Text { text: Qt.formatTime(f.now, "h:mm AP"); color: HomeLook.text; font.family: Theme.font; font.pixelSize: 26 * f.k; font.weight: Font.Bold }
        Text { Layout.leftMargin: 10 * f.k; text: Qt.formatDate(f.now, "ddd d MMM"); color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 20 * f.k }
    }
    // The page's title.
    RowLayout {
        id: head
        anchors { left: parent.left; right: parent.right; top: top.bottom; leftMargin: 48 * f.k; rightMargin: 48 * f.k; topMargin: 26 * f.k }
        spacing: 18 * f.k
        Rectangle {
            implicitWidth: 58 * f.k; implicitHeight: 58 * f.k; radius: 12 * f.k; color: HomeLook.iconBg
            Icon { anchors.centerIn: parent; name: f.icon; size: 30 * f.k; color: Theme.accent }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2 * f.k
            Text { text: f.title; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 40 * f.k; font.weight: Font.Bold }
            Text { Layout.fillWidth: true; text: f.sub; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 19 * f.k; elide: Text.ElideRight }
        }
        RowLayout { id: cornerRow; spacing: 12 * f.k; Layout.alignment: Qt.AlignVCenter }
    }
    // What's on the page.
    Item {
        id: body
        anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: foot.top; leftMargin: 48 * f.k; rightMargin: 48 * f.k; topMargin: 24 * f.k; bottomMargin: 18 * f.k }
    }
    // The keys.
    Rectangle {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 58 * f.k
        color: "transparent"
        Rectangle { anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: HomeLook.line }
        RowLayout {
            anchors { fill: parent; leftMargin: 48 * f.k; rightMargin: 48 * f.k }
            spacing: 30 * f.k
            Repeater {
                model: f.keys
                delegate: Item {
                    id: kk
                    required property var modelData
                    implicitWidth: kr.implicitWidth; implicitHeight: kr.implicitHeight
                    Row {
                        id: kr
                        spacing: 6 * f.k
                        Rectangle {
                            width: Math.max(26 * f.k, kt.implicitWidth + 10 * f.k); height: 26 * f.k; radius: 13 * f.k
                            color: "transparent"; border.color: HomeLook.keyLine; border.width: 1.5
                            anchors.verticalCenter: parent.verticalCenter
                            Text { id: kt; anchors.centerIn: parent; text: kk.modelData[0]; color: HomeLook.keyLine; font.family: Theme.font; font.pixelSize: (kk.modelData[0] === "☰" ? 16 : 14) * f.k; font.weight: Font.DemiBold }
                        }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: kk.modelData[1]; color: HomeLook.keyLine; font.family: Theme.font; font.pixelSize: 19 * f.k }
                    }
                    MouseArea { anchors.fill: parent; onClicked: f.pressed(kk.modelData[2]) }
                }
            }
            Item { Layout.fillWidth: true }
            Item {
                implicitWidth: br.implicitWidth; implicitHeight: br.implicitHeight
                Row {
                    id: br
                    spacing: 6 * f.k
                    Rectangle { width: 26 * f.k; height: width; radius: width / 2; color: "transparent"; border.color: HomeLook.keyLine; border.width: 1.5; anchors.verticalCenter: parent.verticalCenter
                        Text { anchors.centerIn: parent; text: "B"; color: HomeLook.keyLine; font.pixelSize: 14 * f.k; font.weight: Font.DemiBold } }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: f.back; color: HomeLook.keyLine; font.family: Theme.font; font.pixelSize: 19 * f.k }
                }
                MouseArea { anchors.fill: parent; onClicked: f.pressed("b") }
            }
        }
    }
}
