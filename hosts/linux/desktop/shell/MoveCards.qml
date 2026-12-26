// The first thing after signing in to Hearth OS from scratch on a PC that also has the Hearth OS on Debian it came from
// (docs/mockups/move-from-debian/3-keep-or-go-back.png): keep using this one, go back, or look around first. Asked once each time somebody signs in
// for as long as the other one still starts first. Then, on a home server that moved, how far its parts are (6-finish-home-server.png), until every one is
// there. shell.qml loads this by its file name; on every other PC MoveHere finds nothing and it stays empty.
// Mouse, keyboard, touch or controller: arrows or Tab move, Enter / A picks, Esc / B looks around first (or closes).
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

PanelWindow {
    id: w
    property string page: ""                 // "" | keep | kept | finish
    readonly property bool shown: page !== ""
    // Still to be asked, or not known yet: Mantel's other first questions wait for it (SettingsNav.firstStartDue).
    readonly property bool due: shown || waiting !== "" || !move.known || seen.running
    visible: ScreenBack.here && shown
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-move"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: Theme.dark ? Qt.rgba(0.04, 0.027, 0.02, 0.5) : Qt.rgba(0, 0, 0, 0.35)

    MoveHere { id: move; onKnownChanged: seen.running = there || server }
    // What was already asked since somebody signed in (Mantel may start again in between): in the folder that goes when they sign out.
    readonly property string marks: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-move-asked"
    property var asked: []
    Process {
        id: seen
        command: ["sh", "-c", "cat \"$0\" 2>/dev/null; true", w.marks]
        stdout: StdioCollector { id: seenOut }
        onExited: { w.asked = seenOut.text.split("\n"); w.start(); }
    }
    function mark(what) { asked = asked.concat([what]); Quickshell.execDetached(["sh", "-c", "echo \"$1\" >> \"$0\"", marks, what]); }
    property string waiting: ""              // what an answer from hearth-move is for
    function start() {
        if (move.there && asked.indexOf("keep") < 0) { waiting = "keep"; move.status(); }
        else server();
    }
    function server() {
        if (move.server && asked.indexOf("finish") < 0) { waiting = "finish"; move.finish(); }
        else page = "";
    }
    Connections {
        target: move
        function onLooked() {
            const was = w.waiting;
            w.waiting = "";
            if (was === "keep") { if (move.choose && !move.kept) w.open("keep"); else w.server(); }
            else if (was === "finish") { if (move.fin && !move.fin.done && move.fin.lines && move.fin.lines.length) w.open("finish"); else w.page = ""; }
        }
    }
    function open(p) { page = p; Qt.callLater(focusFirst); }
    function focusFirst() {
        const b = page === "keep" ? look : page === "kept" ? done : page === "finish" ? (lines.first() || close) : null;
        if (b) b.forceActiveFocus();
    }
    // Look around first / Close: what comes next, or the desktop.
    function next() {
        if (move.busy && page === "keep") return;
        const was = page === "kept" ? "keep" : page;
        if (was !== "") mark(was);
        if (was === "keep") { page = ""; server(); } else page = "";
    }
    function buttons(at) {
        let v = [];
        for (const c of at.children) {
            if (!c.visible) continue;
            if (c.pick === true) v.push(c); else v = v.concat(buttons(c));
        }
        return v;
    }
    function step(d) {
        const v = buttons(card), i = v.findIndex(b => b.activeFocus);
        if (v.length) v[i < 0 ? 0 : Math.max(0, Math.min(v.length - 1, i + d))].forceActiveFocus();
    }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onPressed: e => {
            if (e.key === Qt.Key_Escape) w.next();
            else if (e.key === Qt.Key_Left || e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) w.step(-1);
            else if (e.key === Qt.Key_Right || e.key === Qt.Key_Down || e.key === Qt.Key_Tab) w.step(1);
            else return;
            e.accepted = true;
        }
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: e => e.accepted = true }

        Rectangle {
            id: card
            readonly property bool server: w.page === "finish"
            anchors.centerIn: parent
            // (a little above the middle, as drawn, and never past the edge)
            anchors.verticalCenterOffset: -Math.max(0, Math.min(parent.height * (server ? 0.055 : 0.03), (parent.height - height * fit) / 2 - 12))
            width: server ? 1100 : 1000
            height: body.implicitHeight + (server ? 96 : 104)
            // As drawn, or smaller where that doesn't fit.
            readonly property real fit: Math.min(1, (w.width - 32) / width, (w.height - 24) / height)
            scale: fit * (Theme.still ? 1 : w.shown ? 1 : 0.97)
            opacity: Theme.still || w.shown ? 1 : 0
            Behavior on opacity { enabled: !Theme.still; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
            radius: 22
            color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.95)
            border.width: 1; border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.3)

            component Say: Text { width: parent.width; wrapMode: Text.WordWrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 22; lineHeight: 1.24 }
            Column {
                id: body
                anchors { left: parent.left; right: parent.right; leftMargin: 60; rightMargin: 60; verticalCenter: parent.verticalCenter }
                Row {
                    spacing: 22
                    Image { width: 74; height: 74; source: "images/hearth-mark.svg"; sourceSize: Qt.size(148, 148); anchors.verticalCenter: parent.verticalCenter; visible: Theme.dark }
                    Image { width: 74; height: 74; source: Theme.logo; anchors.verticalCenter: parent.verticalCenter; visible: !Theme.dark; fillMode: Image.PreserveAspectFit; mipmap: true }
                    Column {
                        spacing: 6
                        Text { text: "THIS IS THE NEW HEARTH"; color: Qt.colorEqual(Theme.accent, "#ff8a3d") && Theme.dark ? "#ffae52" : Theme.accent; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold; font.letterSpacing: 2.7 }
                        Text {
                            text: w.page === "finish" ? "Finish moving your home server" : w.page === "kept" ? "This one stays" : "Is everything here?"
                            color: Theme.text; font.family: Theme.font; font.pixelSize: 44; font.weight: Font.Bold; font.letterSpacing: -1.1
                            Accessible.role: Accessible.Heading; Accessible.name: text
                        }
                    }
                }

                // ---- keep it, or go back
                Column {
                    visible: w.page === "keep"
                    width: parent.width
                    Say { topPadding: 12; text: "Look around first: screen, sound, Wi-Fi, your controller, a game. Your files are the same ones as before." }
                    Item { width: 1; height: 26 }
                    MoveLine {
                        width: parent.width; kind: "mid"
                        title: move.st && move.st.first === false ? "Right now, the next start is the Hearth from before" : "This PC doesn't say which Hearth starts next"
                        text: "It stays that way until you choose. Nothing is decided by itself."
                    }
                    MoveLine { width: parent.width; line: false; title: "Nothing is taken away"; text: "The Hearth from before stays on this PC, also after “Keep using this one”" }
                    Item { width: 1; height: 34 }
                    Flow {
                        width: parent.width; spacing: 18
                        MoveButton { main: true; text: "Keep using this one"; off: move.busy || move.going ? "One moment" : ""; onPressed: move.keep(() => w.open("kept")) }
                        MoveButton { icon: "goback"; text: "Go back"; off: move.busy || move.going ? "One moment" : ""; onPressed: move.back() }
                        MoveButton { id: look; text: "Look around first"; off: move.busy || move.going ? "One moment" : ""; onPressed: w.next() }
                    }
                    Say {
                        topPadding: 30; font.pixelSize: 18
                        color: move.error !== "" ? Theme.danger : Theme.muted
                        text: move.error !== "" ? move.error : move.going ? "Restarting into the Hearth from before…" : "“Go back” restarts into the Hearth from before. Both buttons are also in Settings › Updates, for as long as both are on this PC."
                        Accessible.role: move.error !== "" ? Accessible.AlertMessage : Accessible.StaticText; Accessible.name: text
                    }
                }
                // ---- kept
                Column {
                    visible: w.page === "kept"
                    width: parent.width
                    Say { topPadding: 12; text: "It starts from now on. The Hearth from before stays on this PC: “Go back” is in Settings › Updates." }
                    Item { width: 1; height: 34 }
                    MoveButton { id: done; main: true; text: "Done"; onPressed: w.next() }
                }
                // ---- the home server
                Column {
                    visible: w.page === "finish"
                    width: parent.width
                    Say { topPadding: 12; text: move.fin && move.fin.done ? "Everything is here. There's nothing left to do." : "Most of it happens by itself. You can close this and use your PC." }
                    Item { width: 1; height: 22 }
                    MoveServerLines { id: lines; width: parent.width; move: move; on: w.page === "finish"; onNeedsChanged: if (w.page === "finish" && !close.activeFocus) Qt.callLater(w.focusFirst) }
                    Item { width: 1; height: 30 }
                    Row {
                        width: parent.width; spacing: 18
                        MoveButton { id: close; text: "Close"; onPressed: w.next() }
                        Say {
                            width: parent.width - close.width - 18; font.pixelSize: 18; anchors.verticalCenter: parent.verticalCenter
                            text: "It's also in Settings › Home server until every step is done.\nWithout internet it waits, says so here, and goes on by itself."
                        }
                    }
                }
            }
        }
    }
    IpcHandler {
        target: "move"
        // (the same two pages again, for the checks. Not "show": that word is one of the command's own)
        function ask(page: string): void { if (page === "finish" ? move.server : move.there) { w.waiting = page; if (page === "finish") move.finish(); else move.status(); } }
        function close(): void { w.next(); }
        function state(): string {
            const f = w.buttons(card).find(b => b.activeFocus);
            return JSON.stringify({ page: w.page, focus: f ? f.text : "", buttons: w.buttons(card).filter(b => b.off === "").map(b => b.text),
                // (where each is, as a part of the screen: for a test's pretend finger)
                spots: w.buttons(card).map(b => { const p = b.mapToItem(null, b.width / 2, b.height / 2); return [b.text, p.x / w.width, p.y / w.height]; }), error: move.error, going: move.going, busy: move.busy,
                there: move.there, server: move.server, kept: move.kept, lines: lines.lines.map(l => l.title), link: !!lines.login, said: lines.said, fit: card.fit, w: w.width, h: w.height, ch: card.height });
        }
    }
}
