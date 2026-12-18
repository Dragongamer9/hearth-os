// Hearth Settings › Hearth › Firebox (red flag 24: its own section; the Rust Settings' cats/firebox.rs is the same page).
// Firebox is Hearth's compositor based on labwc, the one Mantel runs on since Dec 12, 2026 (the owner: "the goal is to
// move away from labwc and have the default our version Firebox"); stock labwc is only the safe fallback. The page
// shows live what Desktop Mode is on and why (FireboxStatus.qml), Use Firebox (on unless you turned it off: only
// changing it writes session.conf's HEARTH_FIREBOX, through hearth-your-desktop), Blur quality (desktop.json's
// fireboxQuality: Automatic picks the light blur on laptops, handhelds and Intel graphics), and Firebox's credits
// (labwc's authors, GPL-2.0). Opening it writes nothing.
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Firebox"
    property var desk: null
    property string msg: ""
    property bool bad: false
    SetJob { id: deskJob; helper: "hearth-your-desktop" }
    function load() { deskJob.run(["status"], r => { page.desk = r; page.bad = false; }, e => { page.msg = e; page.bad = true; }); }
    Component.onCompleted: load()
    // live while the page is open: what Desktop Mode is on can change (a fallback, a sign-in)
    Timer { interval: 5000; repeat: true; running: page.visible && !deskJob.busy; onTriggered: page.load() }

    SetCardGroup {
        title: "Right now"
        FireboxStatus { desk: page.desk; job: deskJob; onChanged: r => page.desk = r }
        SetRow {   // (red flag 20) the state couldn't be read: say so, and try again
            visible: !page.desk && page.bad
            icon: "restart"; title: "Couldn't check Firebox"
            sub: page.msg + " · Try again"
            onActivated: { page.msg = ""; page.bad = false; page.load(); }
        }
    }

    SetCardGroup {
        title: "Firebox"
        SetSwitch {
            icon: "desktops"; title: "Use Firebox"
            readonly property bool here: !!page.desk && !!page.desk.fireboxHere
            interactive: !!page.desk
            // Live (red flag 18; the Rust Settings' use_switch): on when Firebox runs now or the setting is on (no
            // HEARTH_FIREBOX line means on). Running with the setting off: on, and pressing it writes "on".
            readonly property bool runningSetOff: !!page.desk && page.desk.wmNow === "firebox" && !page.desk.firebox
            checked: !page.desk || !!page.desk.firebox || runningSetOff
            sub: !page.desk ? "Checking…"
                : runningSetOff ? "Running now, but your setting says off, so the next start uses stock labwc. Press to keep Firebox on."
                : page.desk.firebox ? "Mantel runs on Firebox, Hearth's own compositor, with the blur behind windows. If it can't start, Mantel opens on stock labwc, the safe fallback, and says why."
                : "Off: Mantel runs on stock labwc. Turn it on to use Firebox from the next time Desktop Mode starts."
            onToggled: v => { if (runningSetOff) v = true; deskJob.run(["firebox", v ? "on" : "off"], r => { page.desk = r; page.msg = v ? "Firebox is on from the next time Desktop Mode starts ✓" : "Stock labwc from the next time Desktop Mode starts ✓"; page.bad = false; },
                                        e => { page.msg = e; page.bad = true; }) }
        }
        SetChoice {
            icon: "sparkle"; title: "Blur quality"
            sub: Settings.fireboxQuality === "light" ? "Light: one blur pass, the least work for the graphics"
                : Settings.fireboxQuality === "full" ? "Full: the softest blur, on any graphics"
                : !page.desk || !page.desk.fireboxLight ? "Automatic: light on laptops, handhelds and Intel graphics, full on the rest"
                : page.desk.fireboxLight.light ? "Automatic: light on this PC (" + (page.desk.fireboxLight.why === "battery" ? "it has a battery" : "Intel graphics") + ")"
                : "Automatic: full on this PC"
            options: [{ value: "auto", label: "Automatic" }, { value: "full", label: "Full" }, { value: "light", label: "Light" }]
            current: ["auto", "full", "light"].indexOf(Settings.fireboxQuality) >= 0 ? Settings.fireboxQuality : "auto"
            onChosen: v => Settings.fireboxQuality = v
        }
        SetLinkCard {
            target: "glass"; title: "Blur and glass"
            sub: "How blurred the glass is, and Solid glass on battery (Firebox blurs nothing while the glass is solid)"
        }
        Text {
            visible: page.msg !== "" && !!page.desk
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.msg
            color: page.bad ? Theme.danger : Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
    }

    SetCardGroup {
        title: "About Firebox"
        SetRow {
            icon: "info"; interactive: false
            title: "Based on labwc"
            sub: "Firebox is labwc 0.20.3 with SceneFX (the blur) and Hearth's changes, under labwc's license (GPL-2.0). Thanks to the labwc authors. Its source is in the Hearth OS repository (hosts/firebox), and a copy of the license comes with the Session update."
        }
        SetRow {
            icon: "desktops"; interactive: false
            title: "Stock labwc stays installed"
            sub: "It's the safe fallback: if Firebox is missing, can't run on this PC's graphics, doesn't start or keeps stopping, Mantel opens on labwc and tells you. Game Mode and the sign-in screen don't use either."
        }
    }
}
