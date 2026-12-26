// What the bar shows when it swells for a moment (board 3): a new song, the volume or brightness while you change it, a
// timer, a 3D print or a download, headphones connecting, the charger. RiseBar.qml says which.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "rise.js" as R

Item {
    id: sw
    property string kind: ""
    property var live: null              // RiseLive
    property var data_: ({})             // what came with it (volume: {v, muted, bright}; job: NotifyHub's; charger…)
    signal settle()                      // settle back now

    component Two: ColumnLayout {
        property alias over: a.text
        property alias under: b.text
        spacing: 1
        Layout.fillWidth: true
        RiseText { id: a; Layout.fillWidth: true; font.pixelSize: 19; font.weight: Font.Bold }
        RiseText { id: b; Layout.fillWidth: true; quiet: true; visible: text !== "" }
    }
    Loader {
        anchors { fill: parent; leftMargin: 22; rightMargin: 22 }
        sourceComponent: sw.kind === "song" ? song : sw.kind === "volume" ? volume : sw.kind === "timer" ? timer : sw.kind === "job" ? job : sw.kind === "headphones" ? headphones : sw.kind === "charger" ? charger : null
    }
    Component {
        id: song
        RowLayout {
            spacing: 16
            RiseArt { size: 64; player: sw.live.player }
            Two { over: sw.live.song; under: sw.live.who }
            RiseIcon { tile: "on"; shape: "round"; size: 52; name: sw.live.player && sw.live.player.isPlaying ? "pause" : "play"
                Accessible.role: Accessible.Button; Accessible.name: "Play or pause"
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: if (sw.live.player && sw.live.player.canTogglePlaying) sw.live.player.togglePlaying() } }
        }
    }
    Component {
        id: volume
        RowLayout {
            spacing: 18
            RiseSlider {
                Layout.fillWidth: true; implicitHeight: 48
                icon: sw.data_.bright ? "sun" : sw.data_.muted ? "vol-mute" : "vol"; label: sw.data_.bright ? "Brightness" : "Volume"
                value: sw.data_.muted ? 0 : sw.data_.v / (sw.data_.bright ? 1 : Buttons.maxVolume)
                onMoved: v => sw.data_.bright ? sw.live.setBrightness(v) : sw.live.setVolume(v)
            }
            RiseText { text: sw.data_.muted ? "Off" : Math.round((sw.data_.v || 0) * 100); face: "digits"; font.pixelSize: 36; Layout.preferredWidth: 78; horizontalAlignment: Text.AlignRight }
        }
    }
    Component {
        id: timer
        RowLayout {
            id: tm
            spacing: 16
            property double now: Date.now()
            Timer { interval: 500; repeat: true; running: sw.visible && !!Rise.timer; onTriggered: tm.now = Date.now() }
            RiseIcon { tile: "t"; size: 62; petals: 9; name: "clock" }
            RiseText { text: Rise.timer ? R.clockLeft(Rise.timer.running ? Rise.timer.endsAt - tm.now : Rise.timer.left) : ""; face: "digits"; font.pixelSize: 52; Layout.fillWidth: true }
            RiseButton { text: "+1 min"; onClicked: if (Rise.timer) Rise.timer.add(60000) }
            RiseButton { text: Rise.timer && Rise.timer.running ? "Pause" : "Go on"; kind: "on"; onClicked: if (Rise.timer) Rise.timer.toggle() }
        }
    }
    Component {
        id: job
        RowLayout {
            spacing: 16
            RiseIcon { tile: "t"; size: 62; name: sw.data_.print ? "printer" : "download" }
            ColumnLayout {
                Layout.fillWidth: true; spacing: 9
                RowLayout {
                    RiseText { text: sw.data_.title || ""; font.pixelSize: 19; font.weight: Font.Bold; Layout.fillWidth: true }
                    RiseText { text: sw.data_.left || ""; quiet: true }
                }
                RiseProgress { Layout.fillWidth: true; value: (sw.data_.pct || 0) / 100; second: true; implicitHeight: 14 }
            }
            RiseText { text: (sw.data_.pct >= 0 ? sw.data_.pct : "–") + "%"; face: "digits"; font.pixelSize: 36 }
        }
    }
    Component {
        id: headphones
        RowLayout {
            spacing: 16
            RiseIcon { tile: "q"; size: 62; petals: 7; name: "headphones" }
            Two { over: sw.data_.name || "Headphones"; under: "Connected" }
            RiseText { visible: sw.data_.pct >= 0; text: sw.data_.pct + "%"; face: "digits"; font.pixelSize: 46 }
        }
    }
    Component {
        id: charger
        RowLayout {
            spacing: 16
            RiseIcon { tile: "on"; size: 62; petals: 10; name: "bolt" }
            Two { over: sw.data_.full ? "Full" : "Charging"; under: sw.data_.full ? "It runs from the charger now" : sw.data_.sec > 0 ? "Full in " + R.soon(sw.data_.sec) : "Working out how long" }
            RiseText { text: (sw.data_.pct || 0) + "%"; face: "digits"; font.pixelSize: 46 }
        }
    }
}
