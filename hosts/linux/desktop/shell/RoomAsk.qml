// The walk-in question (the Mantel overhaul, desk-01 top right): a rule you turned on matched, and that room is set to
// Ask first. "The TV just turned on · Walk into Couch? Sound and picture go to the TV, Games and Music open." Walk in,
// Not now, and Always ask ▾ (Always ask · Walk in and tell me · Turn this rule off). Nothing happens unless you press;
// it goes away by itself after a minute (as Not now). Mouse, touch, keyboard (Enter, Esc) and the controller (A, B).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Services.UPower
import "activities.js" as A

PanelWindow {
    id: q
    readonly property var ask: Activities.asking
    readonly property var room: ask ? A.find(Activities.list, ask.room) : null
    screen: MainScreen.screen
    visible: !!room && !SettingsNav.blockEditor   // (not over the block editor: it waits)
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-room-ask"
    WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; right: true }
    margins { top: DeskState.topInset + 28; right: 40 }
    implicitWidth: Math.min(520, (screen ? screen.width : 1920) - 80)
    implicitHeight: col.implicitHeight + 44
    color: "transparent"
    property bool menuOpen: false
    onVisibleChanged: { menuOpen = false; if (visible) { body.forceActiveFocus(); gone.restart(); } }
    Timer { id: gone; interval: 60000; onTriggered: Activities.answer(false, "") }

    readonly property string title: !ask ? "" : ask.why === "screen" || ask.why === "tv" ? "A screen just turned on" : ask.why === "controller" ? "A controller woke up"
        : ask.why === "app" || ask.why === "game" ? "A game started" : ask.why === "wifi" ? "You're on " + (RoomSwitch.ssid || "the Wi-Fi") : ask.why === "power" ? (UPower.onBattery ? "On battery" : "Plugged in")
        : ask.why === "device" ? "A device connected" : ask.why === "dock" ? "Docked" : ask.rule ? A.condWords(ask.rule) : "It's time"
    readonly property string does: {
        if (!room) return "";
        const parts = [];
        if (room.screen || room.sink) parts.push((room.screen && room.sink ? "Sound and picture go" : room.screen ? "The picture goes" : "Sound goes") + " to " + (ask.why === "tv" || ask.why === "screen" ? "the TV" : room.screen || "its speakers"));
        const opens = (room.opens || []).map(id => { const e = AppEntries.byId(id); return e ? e.name : ""; }).filter(x => !!x);
        if (opens.length) parts.push(opens.join(" and ") + " open");
        if (room.reach === "family") parts.push("only family can reach you");
        if (room.reach === "none") parts.push("nothing comes through but warnings");
        return "Walk into " + room.name + "?" + (parts.length ? " " + parts.join(", ") + "." : "");
    }

    Item {
        id: body
        anchors.fill: parent
        focus: true
        Keys.onReturnPressed: Activities.answer(true, "")
        Keys.onEscapePressed: Activities.answer(false, "")
        scale: q.visible || Settings.reduceMotion ? 1 : 0.9
        Behavior on scale { SpringAnimation { spring: 3; damping: 0.3; epsilon: 0.003 } }
        Frame { id: askGlass; anchors.fill: parent; rad: 30; solid: true; windowAt: Qt.point((q.screen ? q.screen.width : 1920) - q.width - 40, DeskState.topInset + 28); screenSize: Qt.size(q.screen ? q.screen.width : 1920, q.screen ? q.screen.height : 1080) }
        ColumnLayout {
            id: col
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 22 }
            spacing: 6
            RowLayout {
                spacing: 16
                Icon { name: q.ask && q.ask.rule ? A.G_ICONS[q.ask.rule.when] || "clock" : q.ask && q.ask.why === "tv" ? "tv" : q.ask && q.ask.why === "controller" ? "pad" : q.ask && q.ask.why === "wifi" ? "wifi" : "clock"; size: 34; color: Theme.text; Layout.alignment: Qt.AlignTop }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    Text { text: q.title; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.Bold }
                    Text { Layout.fillWidth: true; text: q.does; wrapMode: Text.Wrap; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 15 }
                }
            }
            RowLayout {
                Layout.topMargin: 10
                spacing: 10
                Rectangle {
                    implicitWidth: wt.implicitWidth + 32; implicitHeight: 40; radius: 20; color: Theme.accent
                    Text { id: wt; anchors.centerIn: parent; text: "Walk in"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Activities.answer(true, "") }
                }
                Rectangle {
                    implicitWidth: nt.implicitWidth + 32; implicitHeight: 40; radius: 20; color: Qt.rgba(1, 1, 1, 0.16)
                    Text { id: nt; anchors.centerIn: parent; text: "Not now"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Activities.answer(false, "") }
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: "Always ask ▾"; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 14
                    MouseArea { anchors.fill: parent; anchors.margins: -8; cursorShape: Qt.PointingHandCursor; onClicked: q.menuOpen = !q.menuOpen }
                }
            }
            Column {
                visible: q.menuOpen
                Layout.fillWidth: true
                Repeater {
                    model: [["Always ask", ""], ["Walk in and tell me (Undo in the bar)", "tell"], ["Turn this rule off", "off"]]
                    delegate: Rectangle {
                        required property var modelData
                        width: parent.width; height: 38; radius: 10
                        color: mma.containsMouse ? Qt.rgba(1, 1, 1, 0.14) : "transparent"
                        Text { anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter } text: modelData[0]; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        MouseArea { id: mma; anchors.fill: parent; hoverEnabled: true; onClicked: { if (modelData[1] === "") q.menuOpen = false; else Activities.answer(modelData[1] === "tell", modelData[1]); } }
                    }
                }
            }
        }
    }
    // on Firebox: the real windows behind this glass, blurred (Liquid Glass's see-through; the glass worker's FireboxBlur)
    Loader {
        active: DeskState.firebox
        source: "FireboxBlur.qml"
        onLoaded: { item.window = q; item.glass = askGlass; item.radius = Qt.binding(() => 30); }
    }
}
