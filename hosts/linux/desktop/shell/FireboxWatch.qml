// Tells you, as a notification you see right away, when Desktop Mode isn't on Firebox though "Use Firebox" is on (the
// owner, Dec 12, 2026, 4:11 pm: the reason must be somewhere he can see now, not only on the Settings page): why, in
// plain words, with Try Firebox again or Open Firebox in Settings. Once per sign-in and reason ($XDG_RUNTIME_DIR/
// hearth-firebox-told). Safe graphics (chosen at sign-in) and Use Firebox off say nothing. Read from
// `hearth-your-desktop status` (wmNow checked from the compositor's own process, red flag 18). Also starts OwnFrames.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: fw
    property var settingsApp: null
    readonly property string helper: decodeURIComponent(Qt.resolvedUrl("hearth-your-desktop").toString().replace(/^file:\/\//, ""))
    readonly property string told: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-firebox-told"
    Component.onCompleted: OwnFrames.check()
    property bool asked: false
    // After Mantel and the session's notice, and never over "How do you want your desktop?" (SettingsNav.firstStartDue)
    Timer { interval: 12000; running: !fw.asked && !SettingsNav.firstStartDue; onTriggered: { fw.asked = true; finish.running = true; } }
    // What this PC still needs after an update (the Store's Session, a Chromebook's speakers and touchscreen): the Store
    // asks for the password by itself, once (finish_setup.rs; the owner, Dec 24, 2026: "it should auto do it"). An older
    // Store without it is never started. It said so itself when it's done; otherwise Firebox's own notice follows.
    Process {
        id: finish
        command: ["sh", "-c", "hearth-store-app --help 2>/dev/null | grep -q -e --finish-setup && exec hearth-store-app --finish-setup"]
        stdout: StdioCollector { id: finished }
        onExited: if (finished.text.trim() !== "done") status.running = true
    }
    Process {
        id: status
        command: ["python3", fw.helper, "status"]
        stdout: StdioCollector { onStreamFinished: {
            let d = null; try { d = JSON.parse(text.trim()); } catch (e) { return; }
            if (!d || d.wmNow !== "labwc" || !d.firebox) return;
            const fb = d.fireboxFallback || null, kind = fb ? fb.kind : "";
            if (kind === "safe" || kind === "off") return;
            const w = fw.words(kind, fb ? fb.why : "", d.fireboxHere, d.sessionSetup || "");
            tell.command = ["sh", "-c", '[ "$(cat "$1" 2>/dev/null)" = "$2" ] && exit 0; printf "%s\\n" "$2" > "$1"; shift 2; exec "$@"',
                "sh", fw.told, kind || "untried", "notify-send", "-a", "Hearth", "-i", "dialog-information", "-A", w.act + "=" + w.label,
                "-A", "settings=Open Firebox in Settings", "-w", w.title, w.body];
            tell.running = true;
        } }
    }
    function words(kind, why, here, setup) {
        const keep = " Your settings weren't changed.";
        // The Store's Session is here and signing in doesn't use it yet: signing out and in wouldn't change that
        if (kind === "" && setup === "setup") return { title: "The Store's Session isn't used yet", body: "Its Game Mode, Desktop Mode and Firebox are on this PC, but signing in still uses the ones built into Hearth OS. Set it up once with your password; this PC restarts a minute later, or press Not now." + keep, act: "signin", label: "Set up sign-in…" };
        if (kind === "missing" || !here) return { title: "Firebox isn't on this PC yet", body: "Mantel is on its safe fallback (stock labwc). Firebox comes with the Session update in the Hearth Store." + keep, act: "store", label: "Get the Session update" };
        if (kind === "")
            return { title: "Firebox didn't start this sign-in", body: "This sign-in's session didn't try Firebox, so the glass shows only your wallpaper. Signing out and back in starts it once the Store's Session update is the one your sign-in uses." + keep, act: "settings2", label: "Why?" };
        const what = kind === "twice" ? "Firebox didn't start twice in a row, so Mantel stays on its safe fallback (stock labwc) until you try it again."
            : kind === "crashed" ? "Firebox stopped twice within a few minutes, so Mantel is on its safe fallback (stock labwc) for this sign-in."
            : kind === "failed" ? "Firebox didn't start this time, so Mantel is on its safe fallback (stock labwc). Next time it's tried again."
            : "This PC's graphics can't run Firebox" + (why ? " (" + why + ")" : "") + ", so Mantel is on stock labwc.";
        return { title: "Mantel is on its safe fallback", body: what + keep, act: "retry", label: "Try Firebox again" };
    }
    Process {
        id: tell
        stdout: StdioCollector { onStreamFinished: {
            const a = text.trim();
            if (a === "retry") Quickshell.execDetached(["python3", fw.helper, "firebox", "retry"]);
            else if (a === "signin") Quickshell.execDetached(["hearth-store-app", "--app", "part-hearth-session", "--show", "signin"]);
            else if (a === "store") Quickshell.execDetached(["hearth-store-app", "--app", "part-hearth-session"]);
            else if ((a === "settings" || a === "settings2") && fw.settingsApp) fw.settingsApp.open("firebox");
        } }
    }
}
