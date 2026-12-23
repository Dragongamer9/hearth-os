// Build anything's whole-screen desktop on its window: the bottom layer, under your windows; over everything while it's
// tried full screen (preview; Esc goes back). What it draws is ScreenView.qml. Loaded by shell.qml from its file, so if
// it can't be drawn Mantel's bar and dock come back.
import QtQuick
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: win
    property var launcher: null
    property var quick: null
    property var settingsApp: null
    property var filesApp: null
    property var powerMenu: null
    property alias preview: view.preview
    property bool trying: false          // made to try a layout, never yours
    signal editRequested()
    Component.onCompleted: if (!trying) ScreenLayout.drawn++
    Component.onDestruction: if (!trying) ScreenLayout.drawn--

    WlrLayershell.layer: trying ? WlrLayer.Overlay : WlrLayer.Bottom
    WlrLayershell.namespace: "hearth-screen"
    WlrLayershell.keyboardFocus: trying ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.OnDemand
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    mask: Region { item: view.takes }

    ScreenView {
        id: view
        anchors.fill: parent
        launcher: win.launcher; quick: win.quick; settingsApp: win.settingsApp; filesApp: win.filesApp; powerMenu: win.powerMenu
        onEditRequested: win.editRequested()
    }
    Rectangle {   // trying it: a way back that needs no keyboard
        visible: win.trying
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 24 }
        width: backT.implicitWidth + 44; height: 46; radius: 23
        color: Theme.accent
        Accessible.role: Accessible.Button; Accessible.name: backT.text
        Text { id: backT; anchors.centerIn: parent; text: "Back to editing"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: win.preview = null }
    }
}
