pragma Singleton

// What Hearth Files' own blocks show (the Mantel overhaul, desk-10), read once for all of them: `hearth-files
// home-blocks` (hearth_files_home.py) every minute while one is on screen, never while none is (red flag 19).
// open(path): Files' Home opens it in its own window (Files sets `opener` while its Home is shown); anywhere else a
// Files window opens there.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: fd
    property var data: ({})
    property bool failed: false
    property int watchers: 0
    property var opener: null
    readonly property string backend: decodeURIComponent(Qt.resolvedUrl("hearth-files").toString().replace(/^file:\/\//, ""))
    function watch(on) { watchers = Math.max(0, watchers + (on ? 1 : -1)); }
    function refresh() { if (!reader.running) reader.running = true; }
    function open(path) {
        if (!path) return;
        if (opener) { opener(path); return; }
        Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "files", "open", path]);
    }
    function picturesSeen() { Quickshell.execDetached(["python3", backend, "pictures-seen"]); }
    function emptyBin(done) { binEmpty.done = done || null; binEmpty.running = true; }
    Process {
        id: reader
        command: ["python3", fd.backend, "home-blocks"]
        stdout: StdioCollector {
            onStreamFinished: {
                try { fd.data = JSON.parse(text); fd.failed = false; } catch (e) { fd.failed = true; }
            }
        }
        onExited: code => { if (code !== 0) fd.failed = true; }
    }
    Process {
        id: binEmpty
        property var done: null
        command: ["python3", fd.backend, "empty-trash"]
        onExited: code => { if (binEmpty.done) binEmpty.done(code === 0); fd.refresh(); }
    }
    Timer { interval: 60000; repeat: true; triggeredOnStart: true; running: fd.watchers > 0; onTriggered: fd.refresh() }
}
