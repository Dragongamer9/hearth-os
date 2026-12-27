pragma Singleton

// Whole themes (the owner, Dec 25, 2026; docs/mockups/checklists/whole-themes.md): which there are, which is in use and
// the one being tried. hearth-layout does the switching (hosts/hearth-layout theme.rs: what was there is kept first,
// merged, atomic, .bak); this only runs it and reads its answer. A theme nobody keeps goes back: when the countdown
// ends, on Go back, and at Mantel's start if it crashed or the PC restarted while one was being tried (red flag 2).
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root
    property var themes: []              // [{id, name, about, mine, inUse, usedBefore, groups, layout}]
    property var groups: []              // what a theme can switch: [{id, name}]
    property var more: []                // the Hearth Store's: [{id, name, app, have, inStore}]
    property string current: "hearth"
    property var trying: null            // {to, from, left} while a new one waits for "Keep it"
    property int countdown: 0
    property bool busy: work.running
    property string problem: ""
    readonly property int total: 20      // theme.rs TRY
    readonly property string tryingName: name(trying ? trying.to : "")
    readonly property string fromName: name(trying ? trying.from : "")
    function name(id) { const t = themes.find(x => x.id === id); return t ? t.name : ""; }
    function find(id) { return themes.find(x => x.id === id) || null; }

    function start() {}                  // (shell: makes this singleton, which settles what was being tried)
    function use(id, parts) { run(["try", id].concat(parts || [])); }
    function keep() { countdown = 0; run(["keep"]); }
    function goBack() { countdown = 0; run(["back"]); }
    function save(n) { run(["save", n]); }
    function remove(id) { run(["remove", id]); }

    property var queue: []
    function run(args) { queue = queue.concat([args]); next(); }
    function next() {
        if (work.running || queue.length === 0) return;
        const a = queue[0];
        queue = queue.slice(1);
        work.said = "";
        work.what = a[0];
        work.command = ScreenLayout.layoutCmd(["theme"].concat(a));
        work.running = true;
    }
    Process {
        id: work
        property string said: ""
        property string what: ""
        stderr: StdioCollector { onStreamFinished: work.said = text.trim() }
        onExited: code => {
            // (already put back or kept from the Settings app in the same second: nothing went wrong)
            root.problem = code === 0 || work.what === "back" && work.said.startsWith("No new theme") ? "" : (said || "That didn't work. Get Mantel again in the Hearth Store, then try once more.");
            root.refresh();
            root.next();
        }
    }
    function refresh() { if (!reader.running) { reader.command = ScreenLayout.layoutCmd(["theme", "list"]); reader.running = true; } else reader.again = true; }
    Process {
        id: reader
        property bool again: false
        stdout: StdioCollector {
            onStreamFinished: {
                let o = null;
                try { o = JSON.parse(text); } catch (e) { o = null; }
                if (!o || !Array.isArray(o.themes)) return;
                root.themes = o.themes;
                root.groups = o.groups || [];
                root.more = o.more || [];
                root.current = o.theme || "hearth";
                root.trying = o.trying || null;
                if (o.problem) root.problem = o.problem;
                root.countdown = o.trying ? Math.max(1, o.trying.left) : 0;
            }
        }
        onExited: if (again) { again = false; Qt.callLater(root.refresh); }
    }
    Timer {
        interval: 1000; repeat: true
        running: root.countdown > 0
        onTriggered: { root.countdown--; if (root.countdown === 0) root.goBack(); }
    }
    // The Settings app switches themes too: its change shows here at once.
    FileView {
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/nimbus/themes/state.json"
        watchChanges: true
        printErrors: false
        onFileChanged: { reload(); root.refresh(); }
    }
    Component.onCompleted: run(["settle", "--start"])
}
