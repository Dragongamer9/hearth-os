// People's folders are on another part of the drive (after a move from Hearth OS on Debian) and it can't be opened: hearth-greeter shows this
// instead of the login screen (hearth-greeter-start), as the greeter's account. Missing.qml is the page; Theme is the login screen's own.
import QtQuick
import Quickshell

ShellRoot {
    FloatingWindow {
        title: "Hearth: your files can't be opened"
        color: Theme.bg
        implicitWidth: 1280
        implicitHeight: 800
        Missing { anchors.fill: parent }
    }
}
