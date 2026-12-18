// The room chip's peek (the Mantel overhaul, desk-02): "Rooms", every room with its live picture and what walking in
// would do ("TV is on · would open Games, Music"), Here on yours; + New room, Change Desk…, Edit this desktop, and
// "Super+Tab for all of them" ("Where are you?"). It grows out of the chip (Liquid Glass: a spring from the chip;
// Reduce motion: a fade). Mouse, touch, keyboard (↑ ↓ Enter Esc) and the controller.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "activities.js" as A

PanelWindow {
    id: pk
    property bool shown: false
    property real fromX: 0
    function openAt(scr, x) { if (scr) screen = scr; fromX = x; at = Math.max(0, Activities.list.findIndex(a => a.id === Activities.current)); closing = false; shown = true; morph.open(); }
    // it grows out of the room chip and shrinks back into it (Liquid Glass's morph, the glass worker's GlassMorph)
    property bool closing: false
    function close() { if (!shown || closing) return; closing = true; morph.close(); }
    Component.onCompleted: Activities.peeker = pk
    screen: MainScreen.screen
    visible: shown
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-room-peek"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    onShownChanged: if (shown) panel.forceActiveFocus()

    property int at: 0
    readonly property var rooms: Activities.list
    readonly property real k: Math.max(0.75, Math.min(1.2, height / 1080 * 1.1))
    function would(r) {
        const bits = [];
        if (r.screen && Quickshell.screens.some(s => s.name === r.screen)) bits.push("TV is on");
        const opens = (r.opens || []).map(id => { const e = AppEntries.byId(id); return e ? e.name : ""; }).filter(x => !!x);
        if (opens.length) bits.push("would open " + opens.join(", "));
        const rl = A.ruleLine(r);
        if (!bits.length && rl) bits.push(rl);
        if (!bits.length) bits.push(r.line || "");
        return bits.join(" · ");
    }

    MouseArea { anchors.fill: parent; onClicked: pk.close() }
    Item {
        id: panel
        focus: true
        width: Math.min(540 * pk.k, pk.width - 32)
        height: col.implicitHeight + 36
        x: Math.max(16, Math.min(pk.width - width - 16, pk.fromX - width / 2))
        y: pk.height - DeskState.bottomInset - height - 16
        Keys.onPressed: e => {
            if (e.key === Qt.Key_Escape) pk.close();
            else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) pk.at = Math.max(0, pk.at - 1);
            else if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab) pk.at = Math.min(pk.rooms.length - 1, pk.at + 1);
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { Activities.switchTo(pk.rooms[pk.at].id); pk.close(); }
            else if (e.key === Qt.Key_Menu) { SettingsNav.roomsAt = pk.rooms[pk.at].id; pk.close(); SettingsNav.openPage("rooms"); }
            else return;
            e.accepted = true;
        }
        MouseArea { anchors.fill: parent }
        GlassMorph {
          id: morph
          anchors.fill: parent
          from: Qt.rect(pk.fromX - panel.x - 60, panel.height + 10, 120, 40)
          fromRad: 20; rad: 30; solid: true
          windowAt: Qt.point(0, 0)
          onClosed: { pk.shown = false; pk.closing = false; }
        ColumnLayout {
            id: col
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 18 }
            spacing: 10
            RowLayout {
                Text { text: "Rooms"; color: Theme.text; font.family: Theme.font; font.pixelSize: Math.round(17 * pk.k); font.weight: Font.Bold; Layout.fillWidth: true }
                Text {
                    text: "Super+Tab for all of them"; color: Theme.text; opacity: 0.8; font.family: Theme.font; font.pixelSize: Math.round(13 * pk.k)
                    MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: { pk.close(); Activities.openSwitcher(); } }
                }
            }
            Repeater {
                model: pk.rooms
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool here: modelData.id === Activities.current
                    Layout.fillWidth: true
                    implicitHeight: 80 * pk.k
                    radius: 18
                    color: here ? Qt.rgba(1, 1, 1, 0.2) : Qt.rgba(1, 1, 1, rma.containsMouse ? 0.16 : 0.08)
                    border.width: pk.at === index ? 2 : 1; border.color: pk.at === index ? Theme.accent : Qt.rgba(1, 1, 1, 0.2)
                    RowLayout {
                        anchors { fill: parent; margins: 8 }
                        spacing: 12
                        RoomMini { Layout.preferredWidth: 112 * pk.k; Layout.fillHeight: true; room: modelData }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            RowLayout {
                                Icon { name: modelData.icon; size: 16 * pk.k; color: Theme.text }
                                Text { text: modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: Math.round(16 * pk.k); font.weight: Font.Bold }
                            }
                            Text {
                                Layout.fillWidth: true; elide: Text.ElideRight
                                text: parent.parent.parent.here ? "You are here · " + Activities.windowsOn(modelData.id) + (Activities.windowsOn(modelData.id) === 1 ? " window" : " windows") : pk.would(modelData)
                                color: Theme.text; opacity: 0.8; font.family: Theme.font; font.pixelSize: Math.round(13 * pk.k)
                            }
                        }
                        Rectangle {
                            visible: parent.parent.here
                            implicitWidth: ht.implicitWidth + 26; implicitHeight: 34; radius: 17; color: "white"
                            Text { id: ht; anchors.centerIn: parent; text: "Here"; color: "#1b1b22"; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                        }
                        Icon { visible: !parent.parent.here; name: "chev"; size: 14; color: Theme.muted }
                    }
                    MouseArea { id: rma; anchors.fill: parent; hoverEnabled: true; onClicked: { Activities.switchTo(modelData.id); pk.close(); } }
                }
            }
            RowLayout {
                Layout.topMargin: 4
                spacing: 8
                Repeater {
                    model: [["+ New room", "new"], ["Change " + Activities.name + "…", "change"]]
                    delegate: Rectangle {
                        required property var modelData
                        implicitWidth: bt.implicitWidth + 28; implicitHeight: 38; radius: 19; color: Qt.rgba(1, 1, 1, bma.containsMouse ? 0.22 : 0.12)
                        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.25)
                        Text { id: bt; anchors.centerIn: parent; text: modelData[0]; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                        MouseArea { id: bma; anchors.fill: parent; hoverEnabled: true; onClicked: { pk.close(); if (modelData[1] === "new") { Activities.openSwitcher(); if (Activities.switcher) Activities.switcher.at = Activities.list.length; } else { SettingsNav.roomsAt = Activities.current; SettingsNav.openPage("rooms"); } } }
                    }
                }
                Item { Layout.fillWidth: true }
                Rectangle {
                    implicitWidth: et.implicitWidth + 28; implicitHeight: 38; radius: 19; color: Qt.rgba(1, 1, 1, ema.containsMouse ? 0.3 : 0.2)
                    Text { id: et; anchors.centerIn: parent; text: "Edit this desktop"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                    MouseArea { id: ema; anchors.fill: parent; hoverEnabled: true; onClicked: { pk.close(); if (SettingsNav.blocks) SettingsNav.blocks.startEdit("", ""); else SettingsNav.toast("The blocks couldn't load, so there's nothing to edit yet"); } }
                }
            }
        }
        }
    }
    // on Firebox: the real windows behind the peek, blurred
    Loader {
        active: DeskState.firebox
        source: "FireboxBlur.qml"
        onLoaded: { item.window = pk; item.glass = Qt.binding(() => morph.glass); item.radius = 30; }
    }
}
