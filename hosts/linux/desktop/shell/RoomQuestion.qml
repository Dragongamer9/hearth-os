// Rooms, fully customizable: the three questions a room can ask (docs/mockups/rooms-fully-custom; RoomAsk.qml's look),
// one at a time, nothing happening unless you answer:
//   1. Keep <room>'s display? Going back in 15 s (RoomPc.qml): the room changed the screen's resolution or scale; not
//      kept in 15 seconds it goes back by itself, so a screen is never left black (red flag 2).
//   2. Board 1's card: you changed a setting while you're in a room that doesn't have it as its own: Just in Couch,
//      In every room, Don't ask again (Settings.roomAsk; answered by Widgets.answerScope).
//   3. Open Game Mode? A room whose Game Mode is "Asks to open when you walk in".
// Mouse, touch, keyboard (Enter = the first button, Esc = the second) and the controller (A, B) all answer.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "activities.js" as A

PanelWindow {
    id: q
    readonly property string kind: RoomPc.countdown > 0 ? "display" : Settings.roomAsk ? "scope" : Activities.gameAsk ? "game" : ""
    readonly property var askRoom: Settings.roomAsk ? A.find(Activities.list, Settings.roomAsk.room) : null
    readonly property string roomName: kind === "display" ? RoomPc.keepWords : kind === "scope" ? (askRoom ? askRoom.name : "") : Activities.gameAsk
    property bool dontAsk: false
    screen: MainScreen.screen
    visible: kind !== ""
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-room-question"
    WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; right: true }
    margins { top: DeskState.topInset + 28; right: 40 }
    implicitWidth: Math.min(560, (screen ? screen.width : 1920) - 80)
    implicitHeight: col.implicitHeight + 44
    color: "transparent"
    onVisibleChanged: { dontAsk = false; if (visible) body.forceActiveFocus(); }
    onKindChanged: if (kind === "scope" || kind === "game") gone.restart()
    // the scope and Game Mode questions go away after two minutes as "In every room" / "Not now" (what already happened)
    Timer { id: gone; interval: 120000; onTriggered: q.second() }

    readonly property string title: kind === "display" ? "Keep " + roomName + "'s display? Going back in " + RoomPc.countdown + " s"
        : kind === "scope" ? "Changing a setting anywhere while you're in " + roomName
        : kind === "game" ? "Open Game Mode in " + roomName + "?" : ""
    readonly property string line: kind === "display" ? "The screen changed to " + roomName + "'s resolution and scale. If it looks wrong or stays black, wait: it goes back by itself."
        : kind === "scope" ? (Settings.roomAsk ? A.setting(Settings.roomAsk.row).name : "This setting") + " changed. Keep the change just in " + roomName + ", or in every room?"
        : kind === "game" ? roomName + " asks to open Game Mode when you walk in." : ""
    readonly property string firstWords: kind === "display" ? "Keep" : kind === "scope" ? "Just in " + roomName : "Open Game Mode"
    readonly property string secondWords: kind === "display" ? "Go back" : kind === "scope" ? "In every room" : "Not now"
    function first() {
        if (kind === "display") RoomPc.keep();
        else if (kind === "scope") SettingsNav.widgets.answerScope(true, dontAsk);
        else if (kind === "game") { Activities.gameAsk = ""; Quickshell.execDetached(["nimbus-mode", "game"]); }
    }
    function second() {
        if (kind === "display") RoomPc.goBack(false, "");
        else if (kind === "scope") SettingsNav.widgets.answerScope(false, dontAsk);
        else if (kind === "game") Activities.gameAsk = "";
    }

    Item {
        id: body
        anchors.fill: parent
        focus: true
        Keys.onReturnPressed: q.first()
        Keys.onEscapePressed: q.second()
        scale: q.visible || Settings.reduceMotion ? 1 : 0.9
        Behavior on scale { SpringAnimation { spring: 3; damping: 0.3; epsilon: 0.003 } }
        Frame { id: glassQ; anchors.fill: parent; rad: 30; solid: true; windowAt: Qt.point((q.screen ? q.screen.width : 1920) - q.width - 40, DeskState.topInset + 28); screenSize: Qt.size(q.screen ? q.screen.width : 1920, q.screen ? q.screen.height : 1080) }
        ColumnLayout {
            id: col
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 22 }
            spacing: 6
            RowLayout {
                spacing: 16
                Icon { name: q.kind === "display" ? "display" : q.kind === "game" ? "pad" : "gear"; size: 34; color: Theme.text; Layout.alignment: Qt.AlignTop }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { Layout.fillWidth: true; text: q.title; wrapMode: Text.Wrap; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.Bold }
                    Text { Layout.fillWidth: true; text: q.line; wrapMode: Text.Wrap; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 15 }
                }
            }
            RowLayout {
                Layout.topMargin: 10
                spacing: 10
                Rectangle {
                    id: firstBtn
                    implicitWidth: ft.implicitWidth + 32; implicitHeight: 40; radius: 20; color: Theme.accent
                    border.width: body.activeFocus ? 2 : 0; border.color: Theme.text
                    Text { id: ft; anchors.centerIn: parent; text: q.firstWords; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: q.first() }
                }
                Rectangle {
                    implicitWidth: st.implicitWidth + 32; implicitHeight: 40; radius: 20; color: Qt.rgba(1, 1, 1, 0.16)
                    Text { id: st; anchors.centerIn: parent; text: q.secondWords; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: q.second() }
                }
                Item { Layout.fillWidth: true }
                Item {
                    visible: q.kind === "scope"
                    implicitWidth: daRow.implicitWidth; implicitHeight: 30
                    Row {
                        id: daRow
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        Rectangle {
                            width: 20; height: 20; radius: 6
                            color: q.dontAsk ? Theme.accent : "transparent"; border.width: 2; border.color: q.dontAsk ? Theme.accent : Qt.rgba(1, 1, 1, 0.5)
                            Text { anchors.centerIn: parent; visible: q.dontAsk; text: "✓"; color: Theme.accentInk; font.pixelSize: 13; font.weight: Font.Bold }
                        }
                        Text { text: "Don't ask again"; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 14 }
                    }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: q.dontAsk = !q.dontAsk }
                }
            }
            Text {
                visible: q.kind === "scope"
                Layout.fillWidth: true; Layout.topMargin: 6
                text: "A setting that's " + q.roomName + "'s own is changed in " + q.roomName + " only, without asking. Nothing changes by itself: walking out puts every room's values back."
                wrapMode: Text.Wrap; color: Theme.text; opacity: 0.6; font.family: Theme.font; font.pixelSize: 13
            }
        }
    }
    Loader {
        active: DeskState.firebox
        source: "FireboxBlur.qml"
        onLoaded: { item.window = q; item.glass = glassQ; item.radius = Qt.binding(() => 30); }
    }
}
