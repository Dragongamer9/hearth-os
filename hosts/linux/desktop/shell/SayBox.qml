// Describe it, inside the editor (the owner, Dec 22, 2026: "The Describe it needs to be moved over and intigrated into
// the new blocks edit system"): one box, the same in every Blocks editor (a room's desktop and Today: BlockEditor.qml;
// the bar and dock: BarDockEdit.qml). You say what you'd like, `hearth-layout say` answers with small changes to what's
// there (plain asks at once, with no AI; the rest by your AI), and the editor puts them in place as if you had done it
// by hand: one Undo takes it back, nothing is kept until Done. A block Hearth hasn't got is made and put there too; one
// that wants to reach something asks right here first.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Rectangle {
    id: sb
    property var context: () => ({})        // what the editor has, for `hearth-layout say` (say.rs Ctx)
    property string hint: ""                 // what to say, as an example
    signal changes(var list)                 // [{op, block, where, size} | {op: "set", choice, value}]
    signal made(var block)                   // a new block, kept: put it there
    // a whole screen is asked about in its own way (ScreenEdit.qml): asker(words) → the command, its answer given back whole
    property var asker: null
    signal answered(var result)
    property bool sketches: false            // a sketch or a picture can go with the words
    property string sketch: ""
    signal sketchAsked()
    property string did: ""                  // what the editor did with it, in words
    readonly property bool busy: ask.running
    property string error: ""
    property string who: ""
    property string cant: ""
    property var asks: null                  // {title, sub, id}: what the new block wants to reach
    property int secs: 0
    property alias typing: field.activeFocus
    signal escaped()                         // Esc in an empty box: the editor takes the keys back (its own Esc closes it)
    function focusIt() { field.forceActiveFocus(); }
    function say(t) { field.text = t; make(); }
    function reset() { stop(); field.text = ""; did = ""; error = ""; cant = ""; }   // an editor opened again: nothing left over from last time
    function type(t) { field.text = t; field.cursorPosition = t.length; focusIt(); }   // these words, to go on from
    function make() {
        const t = field.text.trim();
        if (!t && !sketch || busy) return;
        error = ""; did = ""; cant = ""; asks = null; who = ""; secs = 0;
        // its own process group, so Stop ends the asking whole
        ask.command = ["setsid", "sh", "-c", 'trap "trap - TERM; kill 0" TERM; b="$1/../bin/hearth-layout"; [ -x "$b" ] || b=hearth-layout; shift; "$b" say "$@" & wait $!',
                       "sh", Quickshell.shellDir, t, JSON.stringify(sb.context())];
        if (asker) ask.command = ["setsid", "sh", "-c", 'trap "trap - TERM; kill 0" TERM; "$@" & wait $!', "sh"].concat(asker(t));
        ask.stopped = false;
        ask.running = true;
    }
    function stop() { if (busy) { ask.stopped = true; ask.running = false; did = "Stopped. Nothing was changed."; } }

    implicitHeight: col.implicitHeight + 28
    radius: 22
    color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14)
    border.width: field.activeFocus ? 2 : 1
    border.color: field.activeFocus ? Theme.accent : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5)

    Process {
        id: ask
        property bool stopped: false
        stdout: StdioCollector {
            onStreamFinished: {
                if (ask.stopped) return;
                let r = null;
                try { r = JSON.parse(text.trim().split("\n").pop() || "{}"); } catch (e) { r = null; }
                if (!r) { sb.error = "It didn't answer. Try again."; return; }
                if (r.ok !== true) { sb.error = r.error || "Nothing was changed. Say it another way."; return; }
                sb.who = r.engine || "";
                sb.cant = r.cant || "";
                if (sb.asker) { field.text = ""; sb.answered(r); return; }
                if (r["do"] && r["do"].length) sb.changes(r["do"]);
                if (r.block) {
                    keepIt.block = r.block;
                    keepIt.asks = r.asks || null;
                    keepIt.command = ScreenLayout.layoutCmd(["keep-block", JSON.stringify(r.block)]);
                    keepIt.running = true;
                } else field.text = "";
            }
        }
    }
    Process {
        id: keepIt
        property var block: null
        property var asks: null
        stderr: StdioCollector { id: keepErr }
        onExited: code => {
            if (code !== 0) { sb.error = "The new block couldn't be kept: " + (keepErr.text.trim() || "try again"); return; }
            sb.asks = asks ? Object.assign({ id: block.id }, asks) : null;
            sb.did = "";
            field.text = "";
            sb.made(block);
        }
    }
    Process { id: allowIt }
    Timer { interval: 1000; repeat: true; running: sb.busy; onTriggered: sb.secs++ }

    ColumnLayout {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
        spacing: 9
        GridLayout {
            Layout.fillWidth: true
            columns: sb.width < 620 ? 2 : 3   // (beside the blocks its name is above the box, so there's room to type)
            columnSpacing: 10; rowSpacing: 9
            Row {
                spacing: 7
                Layout.columnSpan: sb.width < 620 ? 2 : 1
                Icon { anchors.verticalCenter: parent.verticalCenter; name: "sparkle"; size: 16; color: Theme.accent }
                Text { text: "Describe it"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 38; radius: 19
                color: Qt.rgba(0, 0, 0, Theme.dark ? 0.28 : 0.06)
                clip: true
                TextInput {
                    id: field
                    anchors { left: parent.left; right: parent.right; leftMargin: 15; rightMargin: 15; verticalCenter: parent.verticalCenter }
                    color: Theme.text; font.family: Theme.font; font.pixelSize: 15
                    selectByMouse: true; maximumLength: 1000
                    onAccepted: sb.make()
                    Keys.onEscapePressed: e => { if (sb.busy) sb.stop(); else if (text) text = ""; else { focus = false; sb.escaped(); } e.accepted = true; }
                    Text { visible: !parent.text; text: "Say what you'd like changed"; color: Theme.muted; font: parent.font }
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.IBeamCursor; onPressed: m => { field.forceActiveFocus(); m.accepted = false; } }
            }
            Rectangle {
                readonly property bool can: sb.busy || field.text.trim() !== "" || sb.sketch !== ""
                implicitWidth: goT.implicitWidth + 30; implicitHeight: 38; radius: 19
                opacity: can ? 1 : 0.5
                color: sb.busy ? Qt.rgba(1, 1, 1, 0.18) : Theme.accent
                Accessible.role: Accessible.Button; Accessible.name: goT.text
                Text { id: goT; anchors.centerIn: parent; text: sb.busy ? "Stop" : "Make it"; color: sb.busy ? Theme.text : Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sb.busy ? sb.stop() : parent.can ? sb.make() : field.forceActiveFocus() }
            }
        }
        Text {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: sb.error ? Theme.text : Theme.muted   // (red on the glass couldn't be read)
            font.family: Theme.font; font.pixelSize: 13
            text: sb.busy ? (sb.secs < 3 ? "Working on it…" : "Asking your AI… " + sb.secs + " s" + (sb.secs >= 25 ? ". If it's often slow, pick a faster one in Settings › AI › Describe it uses." : ""))
                : sb.error ? sb.error
                : sb.did ? sb.did + (sb.cant ? " Left out: " + sb.cant + "." : "")
                : sb.hint
        }
        Rectangle {
            visible: sb.sketches && !sb.busy
            implicitWidth: skT.implicitWidth + 26; implicitHeight: 32; radius: 16
            color: sb.sketch ? Theme.accent : Qt.rgba(1, 1, 1, 0.14)
            Accessible.role: Accessible.Button; Accessible.name: skT.text
            Text { id: skT; anchors.centerIn: parent; text: sb.sketch ? "✓ Sketch added (press to remove)" : "Add a sketch"; color: sb.sketch ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 13 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sb.sketchAsked() }
        }
        // what a new block wants to reach: asked before it reaches anything
        RowLayout {
            Layout.fillWidth: true
            visible: sb.asks !== null
            spacing: 8
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: sb.asks ? sb.asks.title + ". " + sb.asks.sub : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
            Repeater {
                model: [{ t: "Allow", a: "always" }, { t: "No", a: "no" }]
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    implicitWidth: at.implicitWidth + 26; implicitHeight: 34; radius: 17
                    color: index === 0 ? Theme.accent : Qt.rgba(1, 1, 1, 0.16)
                    Accessible.role: Accessible.Button; Accessible.name: modelData.t
                    Text { id: at; anchors.centerIn: parent; text: modelData.t; color: index === 0 ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold }
                    MouseArea {
                        anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                        onClicked: { allowIt.command = ScreenLayout.layoutCmd(["block-allow", sb.asks.id, modelData.a]); allowIt.running = true; sb.did = modelData.a === "no" ? "It won't reach that. Settings › Your desktop › Your blocks asks again." : "Allowed. It shows in a moment."; sb.asks = null; }
                    }
                }
            }
        }
    }
}
