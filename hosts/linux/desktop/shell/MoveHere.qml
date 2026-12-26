// Hearth OS from scratch beside the Hearth OS on Debian it came from (os-bases/scratch/MOVE-FROM-DEBIAN.md): what's asked of it and
// what's true now, for the card after signing in (MoveCards.qml) and Settings' rows (MoveRows.qml, MoveServerRows.qml). Everything is asked
// from hearth-move when it's needed; nothing is remembered here. On every other PC the one file isn't there and nothing runs.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: mv
    visible: false
    // Pictures and tests: another place for the files and another hearth-move.
    readonly property string root: Quickshell.env("HEARTH_MOVE_ROOT") || ""
    readonly property string tool: Quickshell.env("HEARTH_MOVE") || "/bin/hearth-move"
    property bool there: false             // people's folders are the other Hearth's: there are two
    property bool server: false            // a home server came along (its note is there)
    property bool known: false             // both files were looked for
    property var st: null                  // hearth-move status: {beside, first, homes}
    property var fin: null                 // hearth-move finish --state: {lines, steps, done}
    property string error: ""
    readonly property bool busy: job.busy
    readonly property bool choose: !!st && st.beside === true        // both are on this PC
    readonly property bool kept: choose && st.first === true         // this one starts first
    signal looked()

    FileView { path: mv.root + "/data/system/home.json"; printErrors: false; onLoaded: { mv.there = true; mv.read(1); } onLoadFailed: mv.read(1) }
    FileView { path: mv.root + "/data/system/server-finish.json"; printErrors: false; onLoaded: { mv.server = true; mv.read(2); } onLoadFailed: mv.read(2) }
    property int seen: 0
    function read(n) { seen |= n; if (seen === 3) known = true; }

    SetJob { id: job; helper: mv.tool; admin: mv.root === "" }
    function status() { if (there) job.run(["status"], r => { mv.st = r; mv.error = ""; mv.looked(); }, e => { mv.error = mv.words(e); mv.looked(); }); }
    function finish() { if (server && !job.busy) job.run(["finish", "--state"], r => { mv.fin = r; mv.looked(); }, e => { mv.error = mv.words(e); mv.looked(); }); }
    function keep(done) { error = ""; job.run(["keep"], () => { mv.status(); if (done) done(); }, e => mv.error = "It couldn't be kept: " + e + "."); }
    // (the one from before starts first again, and then the PC restarts into it)
    function back() { error = ""; job.run(["back"], () => { restart.running = true; }, e => mv.error = "Going back didn't work: " + e + "."); }
    readonly property bool going: restart.running
    function words(e) { return e.charAt(0).toUpperCase() + e.slice(1) + "."; }
    Process {
        id: restart
        command: mv.root === "" ? ["systemctl", "reboot"] : ["sh", "-c", ": > \"$0/restarted\"", mv.root]
        onExited: code => { if (code !== 0) mv.error = "The Hearth from before starts next, but this PC didn't restart. Restart it from the power menu."; }
    }
}
