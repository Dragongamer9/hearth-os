// You (your picture, name and this PC's name), Lock, Sleep and Power ▾ along an app menu's edge, for every menu style
// (the Mantel overhaul, desk-08). Power ▾ is Launcher.qml's power menu (Game Mode first).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

RowLayout {
    id: you
    property var menu: null
    property real k: 1
    property bool showName: true
    property bool above: true               // Power ▾ opens above (bottom edge) or below (the Start screen's top)
    property string pcName: ""
    spacing: 10 * k
    Process {
        running: true
        command: ["sh", "-c", "cat /etc/hostname 2>/dev/null || hostname"]
        stdout: StdioCollector { onStreamFinished: you.pcName = text.trim() }
    }
    Rectangle {
        visible: you.showName
        implicitWidth: 38 * you.k; implicitHeight: implicitWidth; radius: implicitWidth / 2; color: Theme.accent; clip: true
        Text { anchors.centerIn: parent; text: you.menu ? you.menu.userName.charAt(0).toUpperCase() : ""; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 16 * you.k; font.bold: true }
        Image { anchors.fill: parent; visible: status === Image.Ready; source: "file://" + Quickshell.env("HOME") + "/.face"; fillMode: Image.PreserveAspectCrop; asynchronous: true }
    }
    Text { visible: you.showName; text: you.menu ? you.menu.userName : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 * you.k; font.weight: Font.DemiBold }
    Text { visible: you.showName && you.pcName !== ""; text: you.pcName; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 * you.k; elide: Text.ElideRight; Layout.maximumWidth: 180 * you.k }
    Item { Layout.fillWidth: true }
    MenuPill { k: you.k; icon: "lock"; label: "Lock"; onPicked: you.menu.power("lock") }
    MenuPill { k: you.k; icon: "sleep"; label: "Sleep"; onPicked: you.menu.power("sleep") }
    MenuPill { id: powerPill; k: you.k; icon: "power"; label: "Power ▾"; onPicked: you.menu.powerMenu(powerPill, you.above) }
}
