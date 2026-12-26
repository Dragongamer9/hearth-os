// The lock screen of the new Hearth look and the Android style (boards 7 and 8): the clock and the day in two cards, what's
// playing at the top, and, once nobody has touched it for a while, the same two cards dim on black ("staying on"), moving a
// little each minute so nothing burns in. LockBlocks.qml shows it over your wallpaper, blurred. Only drawn: no keyboard, nothing
// here opens anything; the password strip is LockPassword.qml's (RiseStrip.qml).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Mpris
import "rise.js" as R

Item {
    id: rl
    property var lockedAt: new Date()
    property var privacy: ({ notifications: "names", media: true })
    readonly property real f: Math.max(0.6, Math.min(1.6, Math.min(width / 1920, height / 1080)))
    readonly property bool resting: DeskState.idle && !DeskState.screenOff
    readonly property var from: DeskState.riseBar ? DeskState.riseBar.liveData : null
    readonly property var player: privacy.media === false ? null : Mpris.players.values.find(p => p.isPlaying) || null
    readonly property int waiting: privacy.notifications === "none" ? 0 : DeskState.unseen
    SystemClock { id: clock; precision: SystemClock.Minutes }

    Rectangle { anchors.fill: parent; color: "black"; opacity: rl.resting ? 1 : 0; Behavior on opacity { NumberAnimation { duration: Theme.still ? 0 : 700 } } }

    Item {
        id: cards
        width: row.width; height: 330
        transformOrigin: Item.Top; scale: rl.f
        // (staying on: a slow walk of a few pixels, a step a minute)
        readonly property int m: clock.date.getMinutes()
        x: (rl.width - width) / 2 + (rl.resting ? (m % 7 - 3) * 6 : 0); y: rl.height * 0.2185 + (rl.resting ? (m % 5 - 2) * 6 : 0)
        opacity: rl.resting ? 0.8 : 1
        Behavior on opacity { NumberAnimation { duration: Theme.still ? 0 : 700 } }
        component Card: Rectangle {
            radius: Rise.android ? 44 : 40; height: 330
            color: rl.resting ? Rise.mix(Rise.k, Qt.rgba(0, 0, 0, 1), 0.25) : Rise.a(Rise.s, 0.82)
            border.width: Rise.android || rl.resting ? 0 : 1.5; border.color: Rise.a(Rise.tx, 0.16)
        }
        Row {
            id: row
            spacing: 22
            Card { width: Rise.android ? 330 : 300; RiseClock { anchors.centerIn: parent; size: Rise.android ? 196 : 158; plain: rl.resting } }
            Card {
                width: Rise.android ? 560 : 590
                RiseText { x: 36; y: 32; text: Qt.formatDate(clock.date, Theme.usDates ? "MMMM d" : "d MMMM"); quiet: true; font.pixelSize: 20; font.weight: Font.Bold }
                Row { anchors { right: parent.right; rightMargin: 36 } y: 32; spacing: 9; visible: !!rl.from && !!rl.from.weather.temp
                    RiseIcon { name: rl.from ? rl.from.sky : "sun"; size: 22; ink: Rise.dim }
                    RiseText { quiet: true; text: rl.from ? String(rl.from.weather.temp || "").replace(/[FC]$/, "") + ", " + String(rl.from.weather.text || "").replace(/ tonight| today/i, "").toLowerCase() : "" } }
                RiseDay { anchors { left: parent.left; right: parent.right; margins: 36 } anchors.verticalCenter: parent.verticalCenter; word: Qt.formatDate(clock.date, "dddd"); size: 158 }
                Row {
                    x: 36; anchors { bottom: parent.bottom; bottomMargin: 32 } spacing: 20
                    Row { spacing: 10; visible: !!rl.from && !!rl.from.printing; RiseIcon { name: "printer"; size: 23 } RiseText { text: rl.from && rl.from.printing ? rl.from.printing.file + ", " + rl.from.printing.pct + "%" : "" } }
                    Row { spacing: 10; visible: rl.waiting > 0; RiseIcon { name: "chat"; size: 23 } RiseText { text: rl.waiting + " waiting" } }
                    RiseText { visible: rl.waiting === 0 && !(rl.from && rl.from.printing); quiet: true; text: "Nothing waiting" }
                }
            }
        }
    }

    // what's playing: the one thing to press here, and it only steers the music
    Rectangle {
        visible: !!rl.player && !rl.resting
        anchors.horizontalCenter: parent.horizontalCenter; y: 40 * rl.f
        transformOrigin: Item.Top; scale: rl.f
        width: song.implicitWidth + 33; height: 72; radius: 36
        color: Rise.a(Rise.s, 0.82); border.width: Rise.android ? 0 : 1.5; border.color: Rise.a(Rise.tx, 0.16)
        RowLayout {
            id: song
            x: 9; anchors.verticalCenter: parent.verticalCenter; spacing: 14
            RiseArt { size: 54; player: rl.player }
            ColumnLayout { spacing: 0; Layout.maximumWidth: 320
                RiseText { Layout.maximumWidth: 320; text: rl.player ? rl.player.trackTitle || rl.player.identity : ""; font.weight: Font.Bold }
                RiseText { Layout.maximumWidth: 320; quiet: true; font.pixelSize: 15; text: rl.player ? rl.player.trackArtist || rl.player.identity : "" } }
            RiseIcon { name: "pause"; size: 26; MouseArea { anchors { fill: parent; margins: -10 } onClicked: if (rl.player && rl.player.canTogglePlaying) rl.player.togglePlaying() } }
            RiseIcon { name: "forward"; size: 24; opacity: rl.player && rl.player.canGoNext ? 1 : 0.4; MouseArea { anchors { fill: parent; margins: -10 } onClicked: if (rl.player && rl.player.canGoNext) rl.player.next() } }
        }
    }
    Row {
        visible: rl.resting
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 64 * rl.f } spacing: 12; opacity: 0.55
        RiseIcon { name: "lock"; size: 22; ink: Rise.dim }
        RiseText { text: "Touch any key"; quiet: true; font.pixelSize: 19 }
    }
}
