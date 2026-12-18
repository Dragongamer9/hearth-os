// One program for the rooms pages (a file chooser, Hearth Link to another device): run(cmd, (code, out, err) => …).
import QtQuick
import Quickshell.Io

Process {
    id: j
    property var done: null
    property string out: ""
    property string err: ""
    function go(cmd, cb, env) { if (running) return false; done = cb; command = cmd; environment = env || ({}); out = ""; err = ""; running = true; return true; }
    stdout: StdioCollector { onStreamFinished: j.out = text }
    stderr: StdioCollector { onStreamFinished: j.err = text }
    onExited: code => { const f = j.done; j.done = null; if (f) Qt.callLater(() => f(code, j.out, j.err)); }
}
