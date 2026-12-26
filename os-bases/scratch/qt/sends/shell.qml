// Is what a window hands to a program ever lost? Each way of doing it, many times, on a busy machine. (SENDS=how many)
import QtQuick
import Quickshell
import Quickshell.Io
ShellRoot {
    id: root
    readonly property int many: Number(Quickshell.env("SENDS") || "400")
    readonly property string word: "{\"full\":\"Sam Test\",\"name\":\"sam\",\"password\":\"quietriver42\",\"mode\":\"start\"}\n"
    property var lost: ({})
    property int left: 5
    function done(way, n, got) { console.log("SENDS " + way + ": " + n + " sent, " + got.length + " wrong" + (got.length ? " " + JSON.stringify(got.slice(0, 5)) : "")); if (--left === 0) Qt.quit(); }
    component Way: Item {
        id: w
        property string way
        property int n: 0
        property var bad: []
        property alias p: p
        property var close: () => {}
        property string cmd: "cat"
        property bool bound: false
        function next() { if (n >= root.many) { root.done(way, n, bad); return; } n++; p.input = root.word; if (!bound) p.stdinEnabled = true; p.running = true; }
        Component.onCompleted: { if (bound) p.stdinEnabled = Qt.binding(() => p.input !== ""); Qt.callLater(next); }
        Process {
            id: p
            property string input: ""
            command: ["sh", "-c", w.cmd]
            stdinEnabled: true
            onStarted: { p.write(p.input); w.close(); }
            stdout: StdioCollector { id: out }
            onExited: code => { if (out.text !== root.word) w.bad = w.bad.concat([out.text.length + "@" + w.n]); Qt.callLater(w.next); }
        }
    }
    Way { id: a; way: "closed at once"; close: () => { a.p.stdinEnabled = false; } }
    Way { id: b; way: "closed by its binding"; bound: true; close: () => { b.p.input = ""; } }
    Way { id: c; way: "closed a turn later"; close: () => { Qt.callLater(() => { c.p.stdinEnabled = false; }); } }
    Way { id: d; way: "closed 250 ms later"; close: () => { late.restart(); } Timer { id: late; interval: 250; onTriggered: d.p.stdinEnabled = false } }
    Way { id: e; way: "left open, one line read"; cmd: "head -n 1" }
}
