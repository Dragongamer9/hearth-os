// The glass Notes window (docs/mockups/mantel-glass, board 1): a second window, the newest note you
// actually have, and an ember glass "Ask the Helper" button. Nothing here is made up. No notes yet: you
// can write one. A note that can't be read is left as it is. Loaded by file name from shell.qml, so a
// problem here only loses this window.
//   quickshell ipc -p <shell> call glassnote open | close
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Scope {
    id: note
    property bool shown: false
    property var latest: null
    property string problem: ""
    property bool unreadable: false
    property string helperNote: ""
    property bool helperMissing: false

    function open() { shown = true; reload(); }
    function close() { shown = false; }
    function toggle() { shown ? close() : open(); }

    function reload() {
        reader.input = "{\"op\":\"read\"}\n";
        reader.running = false;
        reader.running = true;
    }
    function save() {
        const t = draft.text.trim();
        if (!t) { problem = "Type a note first."; return; }
        saver.input = JSON.stringify({ op: "save", text: t }) + "\n";
        saver.running = false;
        saver.running = true;
    }
    function ask() {
        helperNote = "";
        if (helperMissing) { store.running = false; store.running = true; return; }
        asker.running = false;
        asker.running = true;
    }

    readonly property string script: Quickshell.shellDir + "/hearth_glass_notes.py"
    readonly property string findHelper: "h=\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-helper)\"; "

    Process {
        id: reader
        property string input: ""
        command: ["python3", note.script]
        stdinEnabled: true
        onStarted: { if (input !== "") { write(input); input = ""; } }
        stdout: StdioCollector {
            onStreamFinished: {
                let r = {};
                try { r = JSON.parse(text.trim() || "{}"); } catch (e) { r = { ok: false, error: "Notes couldn't be read." }; }
                if (!r.ok) { note.problem = r.error || "Notes couldn't be read."; note.latest = null; return; }
                note.problem = r.unreadable ? "A note couldn't be read. It was left as it is." : "";
                note.unreadable = !!r.unreadable;
                note.latest = (r.notes && r.notes.length) ? r.notes[0] : null;
            }
        }
    }
    Process {
        id: saver
        property string input: ""
        command: ["python3", note.script]
        stdinEnabled: true
        onStarted: { if (input !== "") { write(input); input = ""; } }
        stdout: StdioCollector {
            onStreamFinished: {
                let r = {};
                try { r = JSON.parse(text.trim() || "{}"); } catch (e) { r = { ok: false }; }
                if (!r.ok) { note.problem = r.error || "The note couldn't be saved."; return; }
                draft.text = "";
                note.reload();
            }
        }
    }
    Process {
        id: asker
        command: ["sh", "-c", note.findHelper + "if [ -x \"$h\" ]; then exec \"$h\"; fi; echo missing"]
        stdout: StdioCollector {
            onStreamFinished: if (text.indexOf("missing") >= 0) { note.helperMissing = true; note.helperNote = "Hearth Helper isn't installed."; }
        }
    }
    Process {
        id: store
        command: ["sh", "-c", "command -v hearth-store-app >/dev/null && exec hearth-store-app --app part-hearth-helper; echo missing"]
        stdout: StdioCollector {
            onStreamFinished: if (text.indexOf("missing") >= 0) note.helperNote = "Hearth Helper isn't installed, and the Hearth Store isn't on this PC."
        }
    }

    LazyLoader {
        active: note.shown
        FloatingWindow {
            id: win
            title: "Notes"
            implicitWidth: 460
            implicitHeight: 280
            color: "transparent"
            visible: note.shown
            onVisibleChanged: if (!visible) note.shown = false
            Component.onCompleted: askBtn.forceActiveFocus()

            Loader {
                anchors.fill: parent
                z: -1
                source: "Frame.qml"
                onLoaded: item.rad = Qt.binding(() => Theme.r(22))
            }
            ColumnLayout {
                anchors { fill: parent; margins: 22 }
                spacing: 10
                Text {
                    Layout.fillWidth: true
                    text: note.latest ? note.latest.title : "No notes yet"
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: 22
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Text {
                    Layout.fillWidth: true
                    visible: !!note.latest && note.latest.body !== ""
                    text: note.latest ? note.latest.body : ""
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 14
                    wrapMode: Text.WordWrap
                    maximumLineCount: 3
                    elide: Text.ElideRight
                }
                Rectangle {
                    visible: !note.latest
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    radius: height / 2
                    color: Theme.tile
                    border.width: draft.activeFocus ? 2 : 1
                    border.color: draft.activeFocus ? Theme.accent : Theme.tileEdge
                    TextInput {
                        id: draft
                        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: 14
                        clip: true
                        onAccepted: note.save()
                        Keys.onPressed: e => { if (e.key === Qt.Key_Down) { askBtn.forceActiveFocus(); e.accepted = true; } }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: !draft.text
                            text: "Write a note, then press Enter"
                            color: Theme.muted
                            font: draft.font
                        }
                    }
                }
                Text {
                    Layout.fillWidth: true
                    visible: note.problem !== "" || note.helperNote !== ""
                    text: note.helperNote !== "" ? note.helperNote : note.problem
                    color: Theme.muted
                    wrapMode: Text.WordWrap
                    font.family: Theme.font
                    font.pixelSize: 13
                }
                Item { Layout.fillHeight: true }
                EmberButton {
                    id: askBtn
                    Layout.alignment: Qt.AlignLeft
                    label: note.helperMissing ? "Get Hearth Helper" : "Ask the Helper"
                    onClicked: note.ask()
                    Keys.onPressed: e => {
                        if (e.key === Qt.Key_Up && !note.latest) { draft.forceActiveFocus(); e.accepted = true; }
                    }
                }
            }
        }
    }
}
