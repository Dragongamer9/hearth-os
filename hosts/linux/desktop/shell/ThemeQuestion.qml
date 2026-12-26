// "Keep this theme?" (docs/mockups/whole-themes/Switched.png): after switching, a countdown ring, Go back and Keep it.
// Nobody answers: it goes back by itself (Themes.qml). Mouse, touch, keyboard (Enter keeps, Esc goes back) and the
// controller (A, B) all answer. Not see-through, so it can be read whatever the new theme did.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: q
    screen: MainScreen.screen
    visible: Themes.trying !== null && Themes.countdown > 0
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-theme-question"
    WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    // along the bottom; at the top while a menu is open, so nothing covers it
    readonly property bool up: DeskState.menuShown || DeskState.overlayShown
    anchors { bottom: !q.up; top: q.up }
    margins { bottom: q.up ? 0 : Math.max(88, DeskState.bottomInset + 24); top: q.up ? DeskState.topInset + 12 : 0 }
    implicitWidth: Math.min(680, (screen ? screen.width : 1920) - 40)
    implicitHeight: row.implicitHeight + 40
    color: "transparent"
    onVisibleChanged: if (visible) body.forceActiveFocus()

    Rectangle {
        id: body
        anchors.fill: parent
        radius: Theme.r(16)
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 1)
        border.width: 1; border.color: Theme.line
        focus: true
        Keys.onReturnPressed: Themes.keep()
        Keys.onEnterPressed: Themes.keep()
        Keys.onEscapePressed: Themes.goBack()
        RowLayout {
            id: row
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 22 }
            spacing: 20
            Canvas {
                id: ring
                implicitWidth: 58; implicitHeight: 58
                readonly property real part: Themes.countdown / Themes.total
                onPartChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d"); c.reset(); c.lineWidth = 6;
                    c.strokeStyle = Theme.line; c.beginPath(); c.arc(29, 29, 25, 0, 2 * Math.PI); c.stroke();
                    c.strokeStyle = Theme.accent; c.beginPath(); c.arc(29, 29, 25, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * Math.min(1, part)); c.stroke();
                }
                Text { anchors.centerIn: parent; text: Themes.countdown; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.Bold }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text { Layout.fillWidth: true; text: "Keep this theme?"; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.DemiBold; elide: Text.ElideRight }
                Text { Layout.fillWidth: true; text: "It goes back to " + (Themes.fromName || "your desktop") + " by itself if you don’t answer."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.WordWrap }
            }
            SetButton { text: "Go back"; onActivated: Themes.goBack() }
            SetButton { primary: true; text: "Keep it"; onActivated: Themes.keep() }
        }
    }
}
