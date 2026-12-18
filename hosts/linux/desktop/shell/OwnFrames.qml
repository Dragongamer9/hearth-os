pragma Singleton

// Hearth's own window frames on stock labwc too (the owner, Dec 12, 2026, 4:11 pm: "either way"): Mantel's windows
// bring their own Minimize, Maximize and Close (WindowChrome.qml), and labwc is asked for no title bar or border on
// them with one window rule in this sign-in's labwc folder (`hearth-your-desktop own-frames`: HEARTH_LABWC_CONF, else
// the folder the running labwc or Firebox was started with, only when it can be written). `on` is true only once that rule is really there (or on Firebox, which
// reads own_frames from firebox.conf): until then labwc's title bar stays and the window's own buttons are hidden, so a
// window never has both or neither. A folder that can't be written keeps the title bars. Re-added if rc.xml is written
// anew (Settings › Keyboard rewrites the folder), then labwc reloads its settings (SIGHUP to its process).
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: of
    property string conf: ""        // the folder, once found
    property bool ruled: false
    property string why: ""
    readonly property bool on: DeskState.fireboxAny || ruled
    readonly property string helper: decodeURIComponent(Qt.resolvedUrl("hearth-your-desktop").toString().replace(/^file:\/\//, ""))
    function check() { run.running = false; run.running = true; }
    Component.onCompleted: check()
    Timer { id: later; interval: 1000; onTriggered: of.check() }
    FileView {
        path: of.conf !== "" ? of.conf + "/rc.xml" : ""
        watchChanges: of.conf !== ""
        onFileChanged: later.restart()
    }
    Process {
        id: run
        command: ["python3", of.helper, "own-frames"]
        stdout: StdioCollector { onStreamFinished: {
            let r = {}; try { r = JSON.parse(text.trim().split("\n")[0] || "{}"); } catch (e) {}
            if (r.on === true && r.changed === true && r.pid > 0) Quickshell.execDetached(["kill", "-HUP", String(r.pid)]);
            if (r.folder) of.conf = r.folder;
            of.ruled = r.on === true;
            of.why = r.on === true ? "" : (r.why || "");
            if (!of.ruled && of.why) console.warn("own frames: labwc keeps its title bars: " + of.why);
        } }
    }
}
