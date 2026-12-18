// Firebox's live state for Settings (Settings › Hearth › Firebox; the same words as the Rust Settings' cats/firebox.rs):
// what Desktop Mode is on right now (hearth-your-desktop status: wmNow, checked from the compositor's own process, and
// fireboxMode: full, safe or the emergency fallback; red flag 18), and why when it isn't Firebox with its effects
// (this sign-in's reason from nimbus-session: firebox-fallback). Firebox is THE compositor (Dec 18, 2026); wherever it
// fell back there's a way on (red flag 20): Try Firebox again (the safe start's counts forgotten; nothing is written)
// and, from Desktop Mode, Start Desktop Mode again now (open windows close, so it says so first); Set up sign-in… when
// this sign-in used the session built into Hearth OS (no Firebox) because sign-in isn't set up for the Store's Session
// (the Store's own Set up sign-in, on its Session page); Get the Session update when Firebox isn't on this PC.
// `desk` is the status; `job` the page's SetJob.
import QtQuick
import QtQuick.Layouts
import Quickshell

ColumnLayout {
    id: fs
    property var desk: null
    property var job: null
    property string msg: ""
    property bool bad: false
    property bool askNow: false
    signal changed(var status)
    Layout.fillWidth: true
    spacing: 8

    readonly property string now: !desk ? "" : (desk.wmNow || "")
    readonly property string mode: !desk ? "" : (desk.fireboxMode || "")
    readonly property var fb: desk ? desk.fireboxFallback : null
    readonly property string kind: fb ? fb.kind : ""
    readonly property var si: desk && desk.signin ? desk.signin : ({})
    // this sign-in used the session built into Hearth OS (it has no Firebox): no reason from a Firebox session at all
    readonly property bool builtin: now === "labwc" && !fb && !si.fromStore
    readonly property bool canRetry: !!desk && desk.fireboxHere && !builtin
        && (desk.fireboxPaused || mode === "safe" && kind !== "safe" || now === "labwc" && ["failed", "twice", "crashed", "gpu", "software", "nogl", "lastresort"].indexOf(kind) >= 0)
    readonly property string title: !desk ? "Checking…"
        : mode === "full" ? "Mantel is on Firebox"
        : mode === "safe" ? "Firebox is in safe mode (effects off)"
        : now === "labwc" ? (builtin ? "This sign-in didn't start Firebox" : "Desktop Mode is on its emergency fallback")
        : now === "" ? "Not in Desktop Mode right now" : "Mantel is on " + now
    readonly property string why: !desk ? ""
        : mode === "full" ? "Running now, with the blur behind windows" + (desk.fireboxLight && desk.fireboxLight.light ? " (the light blur for this PC's graphics)" : "") + "."
        : mode === "safe" ? (kind === "safe" ? "Because this sign-in uses safe graphics."
            : kind === "gpu" || kind === "software" ? "Because this PC's graphics can't run its effects well: " + fb.why + "."
            : kind === "crashed" ? "Because Firebox stopped twice within a few minutes this sign-in. Next time it starts with its effects again."
            : kind === "twice" ? "Because its effects didn't start twice in a row. It stays in safe mode until you try again."
            : "Because its effects didn't start this sign-in. Next time Hearth tries them again.") + " The glass shows your wallpaper."
        : now === "labwc" ? (builtin
            ? (si.needed ? "This PC still signs in with the session built into Hearth OS, which doesn't have Firebox. The Store's Session (with Firebox) is used only once sign-in is set up for it; signing out alone won't change it."
                : "Sign-in is set up for the Store's Session, but this sign-in used the built-in one. Sign out and back in once to start Firebox.")
            : kind === "missing" ? "Because Firebox isn't on this PC yet: it comes with the Session update in the Hearth Store."
            : kind === "nogl" ? "Because this PC's graphics driver can't run Firebox at all: " + fb.why + "."
            : "Because Firebox didn't start, even with its effects off. Try it again, or send logs so it can be fixed.")
        : "Desktop Mode starts on Firebox, and in safe mode if its effects can't run."

    SetRow {
        icon: "desktops"; title: fs.title; sub: fs.why
        interactive: false
        chip: !fs.desk ? "" : fs.mode === "full" ? "running" : fs.mode === "safe" ? "safe mode" : fs.now === "labwc" ? "fallback" : ""
        chipKind: fs.mode === "full" ? "ok" : "warn"
    }
    SetRow {   // the built-in session (no Firebox) because sign-in isn't set up: the Store's Set up sign-in
        visible: fs.builtin && !!fs.si.needed
        icon: "store"; title: "Set up sign-in…"; chevron: true
        sub: (fs.si.canSetUp ? "On the Session page in the Hearth Store: asks for your password once, then sign out and back in"
            : "Get the Session update in the Hearth Store first, then set up sign-in on its page")
            + (fs.si.state === "refused" && fs.si.message ? ". Last time: " + fs.si.message : "")
        onActivated: Quickshell.execDetached(fs.si.canSetUp ? ["hearth-store-app", "--app", "part-hearth-session", "--show", "signin"]
                                                            : ["hearth-store-app", "--app", "part-hearth-session"])
    }
    SetRow {   // Try Firebox again: forgets the safe start's counts; nothing is written
        visible: fs.canRetry
        icon: "restart"; title: "Try Firebox again"
        sub: "With its effects, from the next time Desktop Mode starts. Your settings aren't changed."
        onActivated: fs.job.run(["firebox", "retry"], r => { fs.changed(r); fs.msg = "Firebox is tried with its effects the next time Desktop Mode starts ✓"; fs.bad = false; fs.askNow = !!fs.now; },
                                e => { fs.msg = e; fs.bad = true; })
    }
    SetRow {   // ...and right now, after saying what it does
        visible: fs.askNow
        icon: "desktops"; title: "Start Desktop Mode again now"
        sub: "Your open windows close: save your work first"
        onActivated: Quickshell.execDetached(["nimbus-mode", "desktop"])
    }
    SetRow {   // not on this PC: where to get it
        visible: !!fs.desk && fs.kind === "missing" && fs.now === "labwc"
        icon: "store"; title: "Get the Session update"; chevron: true
        sub: "Firebox comes with it, in the Hearth Store"
        onActivated: Quickshell.execDetached(["hearth-store-app", "--app", "part-hearth-session"])
    }
    Text {
        visible: fs.msg !== ""
        Layout.fillWidth: true; Layout.leftMargin: 4
        text: fs.msg
        color: fs.bad ? Theme.danger : Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
    }
}
