// Restore points (Dec 12, 2026): the snapshots of your files (Previous versions in Hearth Files) and what they really
// hold, read from hearth-storage-helper restore-points (a Hearth Store system part). Shared by Settings › Storage, its
// Restore points page and Hearth Files, so every place says the same. The owner's Legion Go had ~440 GB in them that
// Storage never showed, and deleting files freed nothing. Reads as you; changes go through pkexec (Hearth's polkit rule
// lets the person at the device do it). Reads again every few seconds only while sizes are being worked out or space
// is being freed (red flag 19: nothing runs at rest).
import QtQuick
import Quickshell

Item {
    id: rp
    visible: false
    property var v: null               // restore-points list
    property bool loaded: false
    property string err: ""            // the helper couldn't answer (the built-in one is older than restore points)
    property bool measureAsked: false
    property bool autoMeasure: true    // sizes not worked out yet start being worked out (once per visit)
    readonly property string helper: "/usr/libexec/nimbus/hearth-storage-helper"
    readonly property bool available: !!v && !!v.available
    readonly property var points: v && v.points ? v.points : []
    readonly property int count: v ? (v.count || 0) : 0
    readonly property bool working: !!v && (v.sizeState === "working" || (!!v.freeing && !v.freeing.done))
    readonly property bool warn: !!v && !!v.warn
    signal changed(string said)

    SetJob { id: readJob; helper: rp.helper }
    SetJob { id: admJob; helper: rp.helper; admin: true }
    // Live: every 4 s while sizes are worked out or space comes back; otherwise every 30 s while a page shows them
    // (free space and new points as they are now). SpaceWatch's copy (live: false) reads on its own 10-minute timer.
    property bool live: true
    property string askedFor: ""       // the points sizes were last asked for: a new one gets them worked out again
    Timer { interval: rp.working ? 4000 : 30000; repeat: true; running: rp.live || rp.working; onTriggered: rp.load() }
    Component.onCompleted: load()

    function load() {
        if (readJob.busy) return;
        readJob.run(["restore-points", "list"], r => {
            rp.loaded = true;
            if (r.ok === false) { rp.err = r.error || "it didn't answer"; rp.v = null; return; }
            rp.err = ""; rp.v = r;
            const these = (r.newest || "") + ":" + (r.count || 0);
            if (r.sizeState !== "unknown") rp.measureAsked = false;
            else if (rp.autoMeasure && r.available && rp.askedFor !== these) { rp.askedFor = these; rp.measureAsked = true; admJob.run(["restore-points", "measure-start"], () => rp.load(), () => {}); }
        }, e => { rp.loaded = true; rp.err = e; rp.v = null; });
    }
    function act(args, said, then) {
        admJob.run(["restore-points"].concat(args), r => {
            if (r.ok === false) rp.changed("Couldn't do that: " + (r.error || "it didn't work"));
            else rp.changed(said);
            rp.load(); if (then) then();
        }, e => { rp.changed("Couldn't do that: " + e); rp.load(); });
    }
    function del(name) { act(["delete", name], "Deleted. The space comes back in the background."); }
    function delWithOlder(name) { admJob.run(["restore-points", "delete-older", name], () => del(name), e => rp.changed("Couldn't delete them: " + e)); }
    function delOlder(name) { act(["delete-older", name], "Deleted. The space comes back in the background."); }
    function keep(name, on) { act(["keep", name, on ? "on" : "off"], on ? "Kept: it stays until you delete it" : "It's an ordinary restore point again"); }
    function set(key, value) { act(["set", key, String(value)], ""); }
    // The low-space check (SpaceWatch): free space now by the rule in Settings, in the background.
    function autoStart() { admJob.run(["restore-points", "auto-start"], () => {}, () => {}); }

    function gb(b) { b = b || 0; return b >= 1e12 ? (b / 1e12).toFixed(1) + " TB" : b > 0 && b < 1e9 ? Math.max(1, Math.round(b / 1e6)) + " MB" : Math.round(b / 1e9) + " GB"; }
    // "2026-12-12_0900" as "Dec 12, 9:00 AM"
    function date(n) {
        const m = (n || "").match(/^(\d{4})-(\d\d)-(\d\d)_(\d\d)(\d\d)$/);
        if (!m) return n || "";
        const h = parseInt(m[4]);
        return ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][parseInt(m[2]) - 1] + " " + parseInt(m[3]) + ", "
            + (h % 12 === 0 ? 12 : h % 12) + ":" + m[5] + (h < 12 ? " AM" : " PM");
    }
    function totalText() {
        if (!v) return "";
        if (!count) return "none";
        return v.sizeState === "ready" ? "about " + gb(v.total) : v.sizeState === "working" ? "Working it out…"
            : v.sizeState === "paused" ? "Waits while you play" : v.sizeState === "failed" ? "Couldn't work it out" : "Not worked out yet";
    }
    function subText() {
        if (!v) return "";
        if (!count) return "No restore points right now · " + v.retention;
        return count + " point" + (count === 1 ? "" : "s") + ", oldest " + date(v.oldest) + (v.kept ? " · " + v.kept + " kept" : "")
            + " · " + (v.timer === "off" ? "No new ones are made (snapshots are off)" : v.retention)
            + (v.sizeState === "failed" && v.why ? " · " + v.why : "");
    }
    function warnText() {
        if (!v || !v.warn) return "";
        if (typeof v.held === "number") return "Deleting files won't free space while restore points still hold them — " + gb(v.held) + " is held.";
        return "C: is low on space (" + gb(v.drive.free) + " free). Deleting files won't free space while restore points still hold them; how much they hold is being worked out.";
    }
    // The heads-up before C: gets to the line where old restore points start to go
    function soonText() {
        if (!v || !v.soon) return "";
        const head = "C: is getting low on space: " + gb(v.drive.free) + " free (" + Math.round(v.drive.freePct) + "%)."
            + (typeof v.held === "number" ? " Restore points hold about " + gb(v.held) + "." : "");
        return v.settings && v.settings.autoFree
            ? head + " Below " + v.linePct + "% free (" + gb(v.lineFree) + "), Hearth removes the oldest restore points by itself and tells you which. Delete old ones now to stay ahead of it."
            : head + " Free space for restore points automatically is off, so nothing is removed by itself: delete old ones, or turn it on below.";
    }
    // "Dec 1, 9:00 AM" or "Dec 1, 9:00 AM to Dec 3, 2:00 PM": which points went
    function rangeText(names) {
        const n = (names || []).slice().sort();
        if (!n.length) return "";
        return n.length === 1 ? date(n[0]) : date(n[0]) + " to " + date(n[n.length - 1]);
    }
    function freeingText() {
        const f = v ? v.freeing : null;
        if (!f) return "";
        const n = (f.names || []).length;
        return f.done ? "Freed " + gb(f.freed) + " from " + n + " restore point" + (n === 1 ? "" : "s") + "."
                      : "Freeing… " + gb(f.soFar) + " so far. btrfs gives the space back in the background; this updates by itself.";
    }
    function lastAutoText() {
        const e = v ? v.lastAuto : null;
        if (!e) return "";
        const n = (e.removed || []).length, days = Math.max(0, Math.floor((Date.now() / 1000 - (e.at || 0)) / 86400));
        return "Hearth removed " + n + " old restore point" + (n === 1 ? "" : "s") + " by itself " + (days === 0 ? "today" : days === 1 ? "yesterday" : days + " days ago")
            + " to free " + gb(e.freed) + " (" + (e.why === "cap" ? "they held more than the limit you set" : "C: was low on space") + "). Removed points can't be brought back.";
    }
    function freedWords(b) { return typeof b === "number" ? "Frees about " + gb(b) : "How much it frees is still being worked out"; }
    // Free space now: every point older than the newest that isn't kept, and what that frees.
    function olderThanNewest() { return points.filter(p => p.name < (v ? v.newest : "") && !p.kept && !p.protected); }
    function freeNowBytes() { const o = points.filter(p => p.name < (v ? v.newest : "")); return o.length ? o[o.length - 1].upto : null; }
}
