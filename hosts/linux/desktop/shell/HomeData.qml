// A home-server page's data: `hearth-server-home view <page>` while the page shows (every 5 s), and its actions
// (`act(args, ok, input)`: hearth-server-home, or `actWith(program, args, …)` for hearth-server-apps and
// hearth-home-server, next to this file). What they say comes back as said(text, bad). Never writes a setting itself.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: hd
    property string page: ""
    property bool live: false
    property int every: 5000
    property var v: null
    property string error: ""
    property bool busy: actor.running
    signal said(string text, bool bad)
    function dir(f) { return decodeURIComponent(Qt.resolvedUrl(f).toString().replace(/^file:\/\//, "")); }
    function refresh() { if (page !== "" && !reader.running) reader.running = true; }
    function act(args, ok, input) { actWith("hearth-server-home", args, ok, input); }
    function actWith(prog, args, ok, input) {
        actor.okText = ok || "";
        actor.environment = input !== undefined ? ({ HEARTH_INPUT: input }) : ({});
        actor.command = ["python3", dir(prog)].concat(args);
        actor.running = true;
    }
    Process {
        id: reader
        command: ["python3", hd.dir("hearth-server-home"), "view", hd.page]
        stdout: StdioCollector {
            onStreamFinished: {
                try { const j = JSON.parse(text); if (j && j.ok === false) hd.error = j.error || "That didn't work"; else { hd.v = j; hd.error = ""; } }
                catch (e) { hd.error = "Couldn't read this page's news"; }
            }
        }
    }
    Process {
        id: actor
        property string okText: ""
        stdout: StdioCollector {
            onStreamFinished: {
                const t = text.trim();
                let j = null;
                try { j = JSON.parse(t.split("\n").pop()); } catch (e) {}
                if (t.startsWith("error: ")) hd.said(t.slice(7), true);
                else if (j && j.ok === false) hd.said(j.error || "That didn't work", true);
                else if (actor.okText !== "") hd.said(actor.okText, false);
                hd.refresh();
            }
        }
    }
    Timer { interval: hd.every; running: hd.live && hd.page !== ""; repeat: true; triggeredOnStart: true; onTriggered: hd.refresh() }
}
