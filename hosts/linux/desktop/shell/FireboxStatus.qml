// Firebox's live state for Settings (Settings › Hearth › Firebox; the same words as the Rust Settings' cats/firebox.rs):
// what Desktop Mode is on right now (hearth-your-desktop status: wmNow, checked from the compositor's own process, red
// flag 18), and when it's on stock labwc, why (this sign-in's reason from nimbus-session: firebox-fallback). Wherever
// it fell back there's a way on (red flag 20): Try Firebox again (the safe start's count forgotten; your setting isn't
// written) and, from Desktop Mode, Try it now (Desktop Mode starts again: open windows close, so it says so first), or
// Get the Session update when Firebox isn't on this PC, or Set up sign-in… when it is but signing in doesn't use it. `desk` is the status; `job` the page's SetJob.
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
    readonly property var fb: desk ? desk.fireboxFallback : null
    readonly property string kind: fb ? fb.kind : ""
    // This sign-in runs the session built into Hearth OS (hearth-your-desktop's sessionSetup, live): "setup" or "get"
    readonly property string setup: desk && now === "labwc" && kind === "" && desk.sessionSetup ? desk.sessionSetup : ""
    readonly property bool canRetry: !!desk && desk.firebox && desk.fireboxHere
        && (desk.fireboxPaused || now === "labwc" && ["failed", "twice", "crashed", "gpu", "software"].indexOf(kind) >= 0)
    readonly property string title: !desk ? "Checking…"
        : now === "firebox" ? "Mantel is on Firebox"
        : now === "labwc" ? "Mantel is on stock labwc (the safe fallback)"
        : now === "" ? "Not in Desktop Mode right now" : "Mantel is on " + now
    readonly property string why: !desk ? ""
        : now === "firebox" ? "Running now, with the blur behind windows" + (desk.fireboxLight && desk.fireboxLight.light ? " (the light blur for this PC's graphics)" : "") + "."
        : now === "labwc" ? (kind === "off" ? "Because you turned Use Firebox off."
            : kind === "safe" ? "Because this sign-in uses safe graphics."
            : kind === "missing" ? "Because Firebox isn't on this PC yet: it comes with the Session update in the Hearth Store."
            : kind === "gpu" || kind === "software" ? "Because this PC's graphics can't run Firebox: " + fb.why + "."
            : kind === "failed" ? "Because Firebox didn't start this sign-in. Next time Hearth tries it again."
            : kind === "twice" ? "Because Firebox didn't start twice in a row. It stays on labwc until you try Firebox again."
            : kind === "crashed" ? "Because Firebox stopped twice within a few minutes this sign-in. Next time Hearth tries it again."
            : setup === "setup" ? "Because this PC still signs in with the session built into Hearth OS, which has no Firebox. The Hearth Store's Session is on this PC, but it isn't used until you press Set up sign-in… once."
            : setup === "get" ? "Because this PC signs in with the session built into Hearth OS, which has no Firebox: Firebox comes with the Session update in the Hearth Store."
            : "This sign-in's session didn't try Firebox (the built-in session is in use). Sign out and in again to try it.")
        : desk.firebox ? "Desktop Mode starts on Firebox" + (desk.fireboxPaused ? " once you try it again." : ", and on stock labwc if it can't.") : "Desktop Mode starts on stock labwc: you turned Firebox off."

    SetRow {
        icon: "desktops"; title: fs.title; sub: fs.why
        interactive: false
        chip: !fs.desk ? "" : fs.now === "firebox" ? "running" : fs.now === "labwc" && fs.kind !== "off" ? "fallback" : ""
        chipKind: fs.now === "firebox" ? "ok" : "warn"
    }
    SetRow {   // Try Firebox again: forgets the safe start's count; your setting isn't written
        visible: fs.canRetry
        icon: "restart"; title: "Try Firebox again"
        sub: "From the next time Desktop Mode starts. Your settings aren't changed."
        onActivated: fs.job.run(["firebox", "retry"], r => { fs.changed(r); fs.msg = "Firebox is tried again the next time Desktop Mode starts ✓"; fs.bad = false; fs.askNow = fs.now === "labwc"; },
                                e => { fs.msg = e; fs.bad = true; })
    }
    SetRow {   // ...and right now, after saying what it does
        visible: fs.askNow
        icon: "desktops"; title: "Start Desktop Mode again now"
        sub: "Your open windows close: save your work first"
        onActivated: Quickshell.execDetached(["nimbus-mode", "desktop"])
    }
    SetRow {   // here, but signing in doesn't use it yet: the Store's page with the question open (your password once)
        visible: fs.setup === "setup"
        icon: "store"; title: "Set up sign-in…"; chevron: true
        sub: "Opens Session in the Hearth Store: your password once, used from your next sign-in"
        onActivated: Quickshell.execDetached(["hearth-store-app", "--app", "part-hearth-session", "--show", "signin"])
    }
    SetRow {   // not on this PC: where to get it
        visible: !!fs.desk && (fs.kind === "missing" && fs.now === "labwc" || fs.setup === "get")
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
