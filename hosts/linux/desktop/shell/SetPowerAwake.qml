// Hearth Settings › Power › Apps keeping it awake (1.14, KDE's "applications blocking sleep", in Hearth's look): the
// apps and services holding the screen on or the PC awake right now (logind's inhibitors through hearth-powerset),
// what each says it's doing, and Sleep anyway. Reads only; refreshed every few seconds while open.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "settings-rules.js" as R

SetPage {
    id: page
    title: "Apps keeping it awake"
    property var list: null
    // "" while the check works; why when it failed: then the page says so instead of "Nothing is keeping it awake"
    // (bug hunt #103: a failed check looked like an empty list).
    property string failed: ""
    function took(a) { page.failed = a.ok ? "" : a.why; page.replaceList("list", a.list); }
    function load() { job.run(["status"], r => page.took(R.awakeState(r)), e => page.took(R.awakeState(null, e))); }
    Component.onCompleted: load()
    Timer { interval: 6000; repeat: true; running: page.visible; onTriggered: page.load() }
    SetJob { id: job; helper: "hearth-powerset" }
    function words(i) {
        const w = [];
        if (i.what.indexOf("idle") >= 0) w.push("keeps the screen on");
        if (i.what.indexOf("sleep") >= 0) w.push(i.mode === "delay" ? "delays sleep a moment" : "keeps the PC awake");
        if (i.what.indexOf("shutdown") >= 0) w.push(i.mode === "delay" ? "delays shutting down" : "holds off shutting down");
        return w.join(", ");
    }
    readonly property var blocking: (list || []).filter(i => i.mode === "block")
    readonly property var delaying: (list || []).filter(i => i.mode !== "block")

    SetCardGroup {
        title: page.failed !== "" ? "Couldn't check what's keeping it awake" : page.list === null ? "Checking…"
            : page.blocking.length ? "Keeping it awake now" : "Nothing is keeping it awake"
        SetRow {
            visible: !!page.list && page.failed === "" && page.blocking.length === 0
            interactive: false; icon: "check"; title: "The PC can sleep and the screen can turn off on time"
            sub: "Videos, games and downloads that need it awake show up here while they do"
        }
        SetRow {
            // @noindex (only there when the check failed)
            visible: page.failed !== ""
            icon: "warn"; chevron: false; title: "Check again"
            sub: "The check didn't work (" + page.failed + "), so apps may still be keeping it awake"
            onActivated: page.load()
        }
        Repeater {
            model: page.blocking
            delegate: SetRow {
                required property var modelData
                interactive: false; chevron: false
                icon: modelData.what.indexOf("idle") >= 0 ? "display" : "sleep"
                title: modelData.who + (modelData.app && modelData.app !== modelData.who ? " (" + modelData.app + ")" : "")
                sub: (modelData.why ? modelData.why + " · " : "") + page.words(modelData)
                chip: "Blocking"; chipKind: "warn"
            }
        }
    }
    SetCardGroup {
        title: "Asking for a moment first"
        visible: page.delaying.length > 0
        Repeater {
            model: page.delaying
            delegate: SetRow {
                required property var modelData
                interactive: false; chevron: false; icon: "clock"
                title: modelData.who; sub: (modelData.why ? modelData.why + " · " : "") + page.words(modelData)
            }
        }
    }
    SetCardGroup {
        title: "Sleep anyway"
        // hearth-buttons sleep-anyway: systemctl suspend --check-inhibitors=no, written to the journal like every
        // sleep, and it says why when the PC stayed awake (bug hunt #102: the plain sleep ran in the background, could
        // be blocked or ignored just after waking, and nothing was shown).
        SetRow {
            icon: "sleep"; title: "Sleep now"; chevron: false
            sub: "Puts the PC to sleep even while apps ask to keep it awake"
            value: sleeper.busy ? "Going to sleep…" : ""
            onActivated: if (!sleeper.busy) { page.sleepSaid = ""; sleeper.run(["sleep-anyway", "Desktop Mode: Settings › Power › Apps keeping it awake"], () => {}, e => page.sleepSaid = e); }
        }
        Text {
            visible: page.sleepSaid !== ""
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.sleepSaid; color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
        }
    }
    property string sleepSaid: ""
    SetJob { id: sleeper; helper: "hearth-buttons" }
}
