// Main drive almost full (1.11): a pop-up when the drive Hearth OS starts from is 90% full or has under 10 GB free,
// and again, more urgently, under 3 GB. Hearth's partition holds the system and your files together, and a full one
// can stop the PC from starting properly (the login screen, the session and the next update all need room).
// "Free up space" opens Settings › Storage. Under 2 GB the 2 GB emergency reserve is freed (hearth-diskguard
// release) so there's room to clean up, and the pop-up says so. Reads the drive only; changes no setting.
// Restore points (Dec 12, 2026): when the drive is low, old restore points go by the rule in Settings › Storage ›
// Restore points (Free space for restore points automatically: on unless turned off; never while a game runs), and
// each time Hearth removed some, by that rule or the snapshot timer's, a notification says how many and how much
// space came back, with a way to the setting. The pop-up also says what they hold.
import QtQuick
import Quickshell
import Quickshell.Io

Scope {
    id: sw
    property var dialog: null                // DeskDialog
    property var openStorage: null           // () => Settings › Storage
    property var openRestorePoints: null     // () => Settings › Storage › Restore points
    property int level: 0                    // 0 fine, 1 almost full, 2 nearly full: the last level shown
    property double shownAt: 0
    readonly property double again: 6 * 3600 * 1000     // the same level again after 6 hours

    function gb(b) { return (b / 1e9).toFixed(b < 10e9 ? 1 : 0) + " GB"; }

    // 0 fine, 1 almost full (90% or under 10 GB), 2 nearly full (under 3 GB)
    // "Warn when C: is over" (Task Manager › Disk, 1.12): 80–95% or off; under 10 GB and under 3 GB always warn
    property int warnPct: 90
    // Not on a drive that's mostly empty: a small one (Hearth from scratch on a USB stick) has under 10 GB, or under 3, from the start, and it
    // said "nearly full, 7% used" at the first sign-in. On a drive of 20 GB or more under 10 GB free is always over half.
    function levelOf(free, pct, stick) {
        // (tried from the USB stick there's no drive of the PC's to warn about: only when the stick is really full)
        if (stick) return free < 5e8 ? 2 : 0;
        if (pct < 50 && free > 5e8) return 0;
        if (free < 3e9) return 2;
        if ((warnPct > 0 && pct >= warnPct) || free < 10e9) return 1;
        return 0;
    }

    Timer { interval: 600000; repeat: true; running: true; triggeredOnStart: true; onTriggered: { if (!probe.running) probe.running = true; rpw.load(); } }

    // Restore points: what they hold and Hearth's own removals (read as you, every 10 minutes like the drive).
    RestorePoints { id: rpw; autoMeasure: false; live: false; onVChanged: sw.restorePoints(v) }
    property double soonAt: 0                 // the heads-up, at most every 6 hours
    Process {
        id: soonTold
        stdout: StdioCollector { onStreamFinished: if (text.trim() === "open" && sw.openRestorePoints) sw.openRestorePoints() }
    }
    property double autoAskedAt: 0
    property double seenAt: -1                // the newest removal already told (kept in ~/.local/state/nimbus)
    readonly property string seenFile: (Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state") + "/nimbus/restore-points-seen"
    Process {
        id: seenRead
        running: true
        command: ["sh", "-c", "cat \"$1\" 2>/dev/null; true", "sh", sw.seenFile]
        stdout: StdioCollector { onStreamFinished: { const n = parseFloat(text.trim()); sw.seenAt = isNaN(n) ? Date.now() / 1000 - 86400 : n; if (rpw.v) sw.restorePoints(rpw.v); } }
    }
    function restorePoints(v) {
        if (!v || !v.available || seenAt < 0) return;
        // C: low and the rule says some can go: start it (at most every 30 minutes; the helper itself waits for games)
        if (v.autoDue && Date.now() - autoAskedAt > 30 * 60 * 1000) { autoAskedAt = Date.now(); rpw.autoStart(); }
        // The heads-up before space runs low (Dec 17, the owner's list): C: within 5 points of the line, before any
        // restore point goes, so there's time to delete old ones by choice
        if (v.soon && Date.now() - soonAt > again && !soonTold.running) {
            soonAt = Date.now();
            soonTold.command = ["notify-send", "-a", "Hearth", "-i", "drive-harddisk", "-A", "open=Restore points", "--wait",
                "C: is getting low on space", rpw.soonText()];
            soonTold.running = true;
        }
        const e = v.lastAuto;
        if (e && e.at > seenAt) {
            seenAt = e.at;
            Quickshell.execDetached(["sh", "-c", "mkdir -p \"$(dirname \"$1\")\" && printf '%s' \"$2\" > \"$1\"", "sh", seenFile, String(e.at)]);
            const n = (e.removed || []).length;
            told.command = ["notify-send", "-a", "Hearth", "-i", "drive-harddisk", "-A", "open=Restore point settings", "--wait",
                "Removed " + n + " old restore point" + (n === 1 ? "" : "s") + " to free " + gb(e.freed),
                "The ones from " + rpw.rangeText(e.removed) + ". "
                + (e.why === "cap" ? "They held more than the limit you set." : "C: was low on space.")
                + " Removed restore points can't be brought back. Settings › System › Storage › Restore points changes this."];
            told.running = true;
        }
    }
    Process {
        id: told
        stdout: StdioCollector { onStreamFinished: if (text.trim() === "open" && sw.openRestorePoints) sw.openRestorePoints() }
    }
    Timer { id: firstLook; interval: 90000; running: true; onTriggered: if (!probe.running) probe.running = true }   // once the desktop has settled
    Process {
        id: probe
        command: ["sh", "-c", "/usr/libexec/nimbus/hearth-diskguard status; echo; echo @@HEARTH@@; cat /etc/hearth/hardware.json 2>/dev/null; true"]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.split("@@HEARTH@@");
                try { const c = JSON.parse(parts[1] || "{}"); const w = c["disk.warnPct"]; sw.warnPct = w === "off" ? 0 : (parseInt(w) || 90); } catch (e) { sw.warnPct = 90; }
                sw.take(parts[0].trim());
            }
        }
    }
    // Hearth from scratch: what the start found wrong with your files' partition (early.rs), told once each start
    Process {
        id: filesSaid
        running: true
        command: ["sh", "-c", "f=/run/hearth/files-said; t=\"${XDG_RUNTIME_DIR:-/tmp}/hearth-files-said\"; [ -r $f ] && ! cmp -s $f \"$t\" && cat $f && cp $f \"$t\"; true"]
        stdout: StdioCollector { onStreamFinished: sw.filesTrouble(text) }
    }
    function filesTrouble(text) {
        const i = text.indexOf("\n"), body = text.slice(i + 1).trim();
        if (i < 1 || !body) return;
        const title = { read: "Your files can only be read", closed: "Your files couldn't be opened", mended: "Your drive had a fault, and it was put right", fault: "Your drive has a fault", full: "Your drive is full" }[text.slice(0, i)] || "Something is wrong with your drive";
        Quickshell.execDetached(["notify-send", "-a", "Hearth", "-u", text.startsWith("mended") ? "normal" : "critical", "-i", "drive-harddisk", title, body.charAt(0).toUpperCase() + body.slice(1)]);
    }
    Process { id: release; command: ["pkexec", "/usr/libexec/nimbus/hearth-diskguard", "release"] }

    function take(text) {
        let d;
        try { d = JSON.parse(text); } catch (e) { return; }
        if (!d || !d.size) return;
        const lv = levelOf(d.free, d.pct, !!d.stick);
        if (lv === 0) { level = 0; return; }
        const now = Date.now();
        if (lv <= level && now - shownAt < again) return;
        let freed = false;
        if (d.free < 2e9 && d.reserve > 0 && !release.running) { release.running = true; freed = true; }
        level = lv; shownAt = now;
        show(lv, d, freed);
    }

    function show(lv, d, freed) {
        if (d.stick) {
            Quickshell.execDetached(["notify-send", "-a", "Hearth", "-i", "drive-harddisk", "The USB stick is nearly full", gb(d.free) + " free. What you do while trying Hearth is kept on the stick. This PC's own drives aren't touched."]);
            return;
        }
        const title = lv === 2 ? "Your main drive is nearly full" : "Your main drive is almost full";
        let msg = Math.round(d.pct) + "% used, " + gb(d.free) + " free.\n\n"
            + "If the drive Hearth OS starts from fills up, your PC might not start properly. "
            + "Free up some space: Storage can clean up shader caches, old downloads and games you don't play.";
        if (freed) msg += "\n\nHearth freed 2 GB of emergency space it had set aside, so there's room to clean up.";
        if (lv === 2) msg += "\n\nSystem updates wait until there's at least 5 GB free.";
        if (rpw.v && rpw.v.warn && typeof rpw.v.held === "number")
            msg += "\n\nRestore points (Previous versions of your files) hold " + gb(rpw.v.held) + ": deleting files won't free that space. Storage › Restore points frees it.";
        Quickshell.execDetached(["notify-send", "-a", "Hearth", "-i", "drive-harddisk", "-u", lv === 2 ? "critical" : "normal", title, gb(d.free) + " free. If it fills up, your PC might not start properly."]);
        if (dialog) dialog.confirm(null, title, msg, "Free up space", () => { if (openStorage) openStorage(); });
    }
}
