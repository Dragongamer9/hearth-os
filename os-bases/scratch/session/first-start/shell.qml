// The first start of a PC nobody has an account on yet: hearth-greeter shows this instead of the login screen
// (hearth-greeter-start), as the greeter's account. First.qml is the page; the rest of this folder is the login screen's own
// (Chip, Theme, Nav, the on-screen keyboard), copied in when the system is built.
import QtQuick
import Quickshell

ShellRoot {
    FloatingWindow {
        title: "Hearth first start"
        color: Theme.bg
        implicitWidth: 1280
        implicitHeight: 800
        First { anchors.fill: parent }
    }
}
