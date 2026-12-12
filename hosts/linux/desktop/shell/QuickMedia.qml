// Quick settings' "now playing" card (Rooms board 7, docs/mockups/rooms/rooms-7-quick.png): what's playing (MPRIS),
// its app, and previous / play-pause / next. Shown only while something has a track. Loaded by file name from
// QuickAccess.qml, so a Quickshell without the Mpris service only loses this card.
import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Mpris

Rectangle {
    id: mc
    property bool focused: false
    readonly property var player: Mpris.players.values.find(p => p.isPlaying) || Mpris.players.values[0] || null
    readonly property bool has: player !== null && (player.trackTitle || "") !== ""
    function toggle() { if (player && player.canTogglePlaying) player.togglePlaying(); }
    function step(d) { if (!player) return; if (d > 0 && player.canGoNext) player.next(); else if (d < 0 && player.canGoPrevious) player.previous(); }
    visible: has
    implicitHeight: has ? 64 : 0
    radius: Theme.r(16)
    color: Theme.panel2
    border.width: 2
    border.color: focused ? Theme.accent : "transparent"
    RowLayout {
        anchors { fill: parent; leftMargin: 16; rightMargin: 12 }
        spacing: 12
        Rectangle {
            implicitWidth: 38; implicitHeight: 38; radius: Theme.r(10); color: Theme.panel3; clip: true
            Image { anchors.fill: parent; visible: status === Image.Ready; source: mc.player ? (mc.player.trackArtUrl || "") : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true }
            Icon { anchors.centerIn: parent; visible: !mc.player || !mc.player.trackArtUrl; name: "play"; size: 18 }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text { Layout.fillWidth: true; text: mc.player ? (mc.player.trackTitle || "") : ""; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
            Text { Layout.fillWidth: true; text: mc.player ? (mc.player.trackArtist || mc.player.identity || "") : ""; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
        }
        Repeater {
            model: [{ g: "⏮", d: -1, tip: "Previous" }, { g: "", d: 0, tip: "Play or pause" }, { g: "⏭", d: 1, tip: "Next" }]
            delegate: Rectangle {
                required property var modelData
                readonly property bool can: !mc.player ? false : modelData.d < 0 ? mc.player.canGoPrevious : modelData.d > 0 ? mc.player.canGoNext : mc.player.canTogglePlaying
                implicitWidth: 34; implicitHeight: 34; radius: 17
                color: bma.containsMouse && can ? Theme.panel3 : "transparent"
                opacity: can ? 1 : 0.4
                Accessible.role: Accessible.Button
                Accessible.name: modelData.tip
                Text {
                    anchors.centerIn: parent
                    text: modelData.d === 0 ? (mc.player && mc.player.isPlaying ? "⏸" : "▶") : modelData.g
                    color: Theme.text; font.pixelSize: 15
                }
                MouseArea { id: bma; anchors.fill: parent; enabled: parent.can; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: modelData.d === 0 ? mc.toggle() : mc.step(modelData.d) }
            }
        }
    }
}
