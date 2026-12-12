// Hearth Settings › Gaming (a standard section): your games and stores, Remote play, game storage, the controller and
// the handheld. Game Mode is under Hearth › Game Mode (one page, Dec 9, 2026), which the first row opens. "Light mode
// while you play" is the Home server's setting, shown here too (the same key through hearth-home-server). Opening it
// only reads.
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Gaming"
    property var hhd: null            // hearth-hhd page
    property var hs: null             // hearth-home-server status
    readonly property var hsCfg: hs ? hs.settings : null
    SetJob { id: hhdJob; helper: "hearth-hhd" }
    SetJob { id: hsJob; helper: "hearth-home-server" }
    Component.onCompleted: {
        hhdJob.run(["page"], r => page.hhd = r, () => page.hhd = { running: false });
        hsJob.run(["status"], r => page.hs = r, () => {});
    }
    // Game Mode has its own page under Hearth (the owner, Dec 9, 2026: one Game Mode page; SetCategory.qml's
    // "gamemode"): which Game Mode, Start this PC in, Decky and the startup animation moved there.
    SetLinkCard {
        target: "game-mode"
        title: "Game Mode has its own page"
        sub: "Which Game Mode, what this PC starts in, Decky and the startup animation"
        value: "Open Game Mode"
    }

    SetHeader { text: "Your games" }
    SetLinkCard { target: "games" }
    SetLinkCard { target: "remote" }
    SetLinkCard { target: "storage"; title: "Game storage"; sub: "Games by size, moving games between drives, low space warning · System › Storage" }

    SetHeader { text: "Controls & performance" }
    SetLinkCard { target: "controller" }
    SetLinkCard { target: "handheld"; value: page.hhd && page.hhd.running === false ? "No handheld on this PC" : "" }
    SetSwitch {
        visible: !!page.hsCfg
        icon: "server"; title: "Light mode while you play"
        sub: "Home server jobs wait while a game runs. Sharing keeps working."
        checked: !!page.hsCfg && page.hsCfg.lightMode !== false
        onToggled: v => hsJob.run(["set", "lightMode", v ? "on" : "off"], () => hsJob.run(["status"], r => page.hs = r, () => {}), e => SettingsNav.toast(e))
    }
}
