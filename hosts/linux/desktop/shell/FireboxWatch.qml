// Tells you, as a notification you see right away, when Desktop Mode isn't on Firebox with its effects (the owner, Dec 12,
// 2026, 4:11 pm: the reason must be somewhere he can see now, not only on the Settings page): what happened, in plain
// words, with the button that fixes it (red flag 20). Firebox is THE compositor (Dec 18, 2026: "firebox needs to
// replace Labwc"); what's told, read live from `hearth-your-desktop status` (red flag 18):
//   - this sign-in used the session built into Hearth OS, which has no Firebox, because sign-in isn't set up to use
//     the Store's Session yet (chris-hearth, Dec 18: the notice said "sign out and back in", which can't help then):
//     says so, with one button, Set up sign-in…: the Store's own Set up sign-in (`hearth-store-app --signin-setup`:
//     the same hearth-admin install, Hearth's password prompt), then says to sign out and back in once, or why not;
//   - the built-in session though sign-in is set up: sign out and back in;
//   - Firebox in safe mode (its effects off) or the emergency fallback: why, with Try Firebox again.
// Once per sign-in and reason ($XDG_RUNTIME_DIR/hearth-firebox-told holds the reason, never a placeholder). Also starts
// OwnFrames.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: fw
    property var settingsApp: null
    readonly property string helper: decodeURIComponent(Qt.resolvedUrl("hearth-your-desktop").toString().replace(/^file:\/\//, ""))
    readonly property string told: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-firebox-told"
    Component.onCompleted: OwnFrames.check()
    Timer { interval: 12000; running: true; onTriggered: status.running = true }   // after Mantel and the session's notice
    Process {
        id: status
        command: ["python3", fw.helper, "status"]
        stdout: StdioCollector { onStreamFinished: {
            let d = null; try { d = JSON.parse(text.trim()); } catch (e) { return; }
            const w = fw.words(d);
            if (!w) return;
            fw.tellOnce(w);
        } }
    }
    // What to tell for this status (null: nothing, Firebox runs with its effects or this isn't Desktop Mode).
    function words(d) {
        if (!d) return null;
        const keep = " Your settings weren't changed.";
        const fb = d.fireboxFallback || null, kind = fb ? fb.kind : "", why = fb && fb.why ? " (" + fb.why + ")" : "";
        const si = d.signin || {};
        if (d.wmNow === "firebox" && d.fireboxMode !== "safe") return null;
        if (d.wmNow === "firebox")
            return { key: "safe-" + (kind || "safe"), title: "Firebox is in safe mode",
                     body: (kind === "safe" ? "This sign-in uses safe graphics, so Firebox started without its effects"
                         : kind === "gpu" || kind === "software" ? "This PC's graphics can't run Firebox's effects well" + why + ", so Firebox started without them"
                         : kind === "crashed" ? "Firebox stopped twice within a few minutes, so it started again without its effects"
                         : kind === "twice" ? "Firebox's effects didn't start twice in a row, so it starts without them until you try again"
                         : "Firebox's effects didn't start this time, so it started without them")
                         + ": no blur behind windows, and the glass shows your wallpaper." + keep,
                     actions: kind === "safe" ? [["settings", "Open Firebox in Settings"]] : [["retry", "Try Firebox again"], ["settings", "Open Firebox in Settings"]] };
        if (d.wmNow !== "labwc") return null;
        if (!fb && !si.fromStore) {
            // The session that ran is the one built into Hearth OS: it has no Firebox at all.
            if (si.needed && si.canSetUp)
                return { key: "signin-needed", title: "Set up sign-in to start Firebox",
                         body: "This PC still signs in with the session built into Hearth OS, which doesn't have Firebox. The Session update from the Hearth Store (with Firebox) is only used once sign-in is set up for it: a one-time change that asks for your password. Signing out alone won't change it."
                               + (si.state === "refused" && si.message ? " Last time it couldn't be set up: " + si.message : ""),
                         actions: [["signin", "Set up sign-in…"]] };
            if (si.needed)
                return { key: "signin-needed-get", title: "Firebox needs the Session update",
                         body: "This PC signs in with the session built into Hearth OS, which doesn't have Firebox. Get the Session update in the Hearth Store, then set up sign-in on its page.",
                         actions: [["store", "Get the Session update"]] };
            return { key: "builtin-signedin", title: "Firebox didn't start this sign-in",
                     body: "Sign-in is set up for the Store's Session, but this sign-in still used the one built into Hearth OS (it was set up after you signed in, or the Store's Session didn't start last time). Sign out and back in once to start Firebox." + keep,
                     actions: [["settings", "Open Firebox in Settings"]] };
        }
        if (kind === "missing")
            return { key: "missing", title: "Firebox isn't on this PC yet",
                     body: "Firebox is the compositor Mantel runs on. It comes with the Session update in the Hearth Store; until then Hearth uses its emergency fallback to get you a desktop." + keep,
                     actions: [["store", "Get the Session update"]] };
        return { key: "last-" + (kind || "lastresort"), title: "Desktop Mode is on its emergency fallback",
                 body: (kind === "nogl" ? "This PC's graphics driver can't run Firebox at all" + why
                     : "Firebox didn't start, even with its effects off") + ", so Hearth started its emergency fallback to get you a desktop." + keep,
                 actions: [["retry", "Try Firebox again"], ["settings", "Open Firebox in Settings"]] };
    }
    function tellOnce(w) {
        const args = ["sh", "-c", '[ "$(cat "$1" 2>/dev/null)" = "$2" ] && exit 0; printf "%s\\n" "$2" > "$1"; shift 2; exec "$@"',
            "sh", fw.told, w.key, "notify-send", "-a", "Hearth", "-i", "dialog-information"];
        for (const a of w.actions) args.push("-A", a[0] + "=" + a[1]);
        tell.command = args.concat(["-w", w.title, w.body]);
        tell.running = true;
    }
    function act(a) {
        if (a === "retry") Quickshell.execDetached(["python3", fw.helper, "firebox", "retry"]);
        else if (a === "store") Quickshell.execDetached(["hearth-store-app", "--app", "part-hearth-session"]);
        else if (a === "settings" && fw.settingsApp) fw.settingsApp.open("firebox");
        else if (a === "signin" && !setup.running) setup.running = true;
    }
    Process {
        id: tell
        stdout: StdioCollector { onStreamFinished: fw.act(text.trim()) }
    }
    // Set up sign-in…: the Store's Session › Set up sign-in, without its window (the same signin_change: hearth-admin
    // through Hearth's password prompt, status.json's refusal reasons). A Store from before --signin-setup opens its
    // Session page with Set up sign-in asked instead (--show signin).
    Process {
        id: setup
        command: ["hearth-store-app", "--app", "part-hearth-session", "--show", "signin", "--signin-setup"]
        stdout: StdioCollector { onStreamFinished: {
            const line = text.trim().split("\n").pop();
            let r = null; try { r = JSON.parse(line); } catch (e) { return; }   // an older Store: its window says it
            done.command = r.ok
                ? ["notify-send", "-a", "Hearth", "-i", "dialog-information", "Sign-in is set up",
                   "Sign out and back in once: Firebox starts with the Store's Session from then on."]
                : ["notify-send", "-a", "Hearth", "-i", "dialog-warning", "-A", "signin=Try again", "-A", "store=Open the Session page", "-w",
                   "Sign-in wasn't set up", (r.message || "Hearth couldn't change how this PC signs in.") + " Nothing was changed."];
            done.running = true;
        } }
    }
    Process {
        id: done
        stdout: StdioCollector { onStreamFinished: fw.act(text.trim()) }
    }
}
