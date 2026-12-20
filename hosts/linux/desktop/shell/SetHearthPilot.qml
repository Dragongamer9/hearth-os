// Hearth Settings › Hearth › Hearth Pilot (red flag 24: its own section; the Settings board of docs/mockups/hearth-pilot,
// checklist docs/mockups/checklists/hearth-pilot.md). Hearth Pilot is a Hearth Store app (red flag 15): without it the
// page says so, with Get it. With it, every row is Hearth Pilot's own settings file (~/.config/nimbus/pilot.json, the
// one the app reads), saved only through SettingsWriter (merged, atomic, a .bak: red flag 9); a missing key shows the
// app's own default. Opening the page writes nothing. The Claude account and the hearing downloads open the app's own
// Settings page. Same as cats/pilot.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Hearth Pilot"
    readonly property string file: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/pilot.json"
    // Hearth Pilot's command: the Store's copy first, then ~/.local/bin
    readonly property string find: "h=\"$(/usr/libexec/hearth/hearth-part path hearth-pilot /usr/libexec/hearth/apps/hearth-pilot 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-pilot)\"; [ -x \"$h\" ] || exit 127; "
    property var c: ({})
    property var have: null             // null: looking; false: not on this PC
    function pick(key, ok, d) { return ok.indexOf(c[key]) >= 0 ? c[key] : d; }
    function on(key, d) { return typeof c[key] === "boolean" ? c[key] : d; }
    function set(key, v) { const n = Object.assign({}, page.c); n[key] = v; page.c = n; const m = {}; m[key] = v; writer.merge(m); }

    SettingsWriter { id: writer; path: page.file; history: true }
    FileView {
        id: confFile
        path: page.file
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { page.c = JSON.parse(text() || "{}"); } catch (e) { writer.repair(); } }
    }
    Process {
        running: true
        command: ["sh", "-c", page.find + "exit 0"]
        onExited: (code) => page.have = code === 0
    }
    Process { id: opener; command: ["sh", "-c", page.find + "exec \"$h\" settings"] }
    Process {
        id: waker
        property string want: "off"
        command: ["sh", "-c", page.find + "exec \"$h\" wake-sync " + want]
    }
    Process { id: getter; command: ["hearth-store-app", "--app", "part-hearth-pilot"] }

    // The game brain (NVIDIA's NitroGen), as Hearth Pilot sees it now (hearth-pilot brain-state): Get shows NVIDIA's
    // license first, then the download with Cancel, Downloaded with Remove, or Get turned off with why.
    property var brain: null
    property bool brainAsk: false
    property string brainSaid: ""
    readonly property string brainIs: brain ? (brain.state || "") : ""
    Process {
        id: brainState
        running: page.have === true
        command: ["sh", "-c", page.find + "exec \"$h\" brain-state"]
        stdout: StdioCollector {
            onStreamFinished: {
                try { page.brain = JSON.parse(text.trim().split("\n").pop()); }
                // an older Hearth Pilot without the game brain: it says so, and Get stays off
                catch (e) { page.brain = { state: "old", words: "Update Hearth Pilot from the Hearth Store to get the game brain" }; }
            }
        }
    }
    Process {
        id: brainDo
        property string what: "brain-start"
        command: ["sh", "-c", page.find + "exec \"$h\" " + what]
        stderr: StdioCollector { id: brainErr }
        onExited: (code) => { page.brainSaid = code === 0 ? "" : "The game brain didn't change: " + brainErr.text.trim().split("\n").pop(); brainState.running = true; }
    }
    function brainRun(what) { if (brainDo.running) return; brainDo.what = what; brainDo.running = true; }
    Process { id: brainLicense; command: ["xdg-open", "https://huggingface.co/nvidia/NitroGen"]; onExited: (code) => { if (code !== 0) page.brainSaid = "No web browser opened. NVIDIA's license is at https://huggingface.co/nvidia/NitroGen"; } }
    // only while a download runs, to show how far it is (no timer at rest: red flag 19)
    Timer { interval: 1000; repeat: true; running: page.brainIs === "getting"; onTriggered: if (!brainState.running) brainState.running = true }

    SetRow {
        visible: page.have === null
        icon: "mic"; title: "Reading Hearth Pilot's settings…"
    }
    SetRow {
        visible: page.have === false
        icon: "store"; title: "Hearth Pilot isn't on this PC"; chevron: true
        sub: "Tell your PC what to do, by voice, and watch it do it. It plays games too. Get it from the Hearth Store."
        onActivated: if (!getter.running) getter.running = true
    }
    ColumnLayout {
        visible: page.have === true
        Layout.fillWidth: true
        spacing: 6
        SetRow {
            Layout.fillWidth: true
            icon: "info"; title: "Hold Super+Space anywhere and say what you want done"
            sub: "What you say is heard on this PC."
        }
        // The board: talking on the left, its brain and games on the right, side by side when the window is wide
        // enough, one above the other when it isn't (red flag 16). Same as cats/pilot.rs.
        GridLayout {
            Layout.fillWidth: true
            columns: page.width >= 1250 ? 2 : 1
            columnSpacing: 28
            rowSpacing: 6
            ColumnLayout {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: 6
                SetHeader { text: "Talking to it" }
                SetChoice {
                    Layout.fillWidth: true
                    icon: "rocket"; title: "Speed"; sub: "Balanced is the default. Careful waits longer between steps"
                    options: [{ value: "careful", label: "Careful" }, { value: "balanced", label: "Balanced" }, { value: "fastest", label: "Fastest" }]
                    current: page.pick("speed", ["careful", "balanced", "fastest"], "balanced")
                    onChosen: x => page.set("speed", x)
                }
                SetSwitch {
                    Layout.fillWidth: true
                    icon: "kbd"; title: "Talk with Super + Space"; sub: "Hold it while you talk. Off: Super + Space opens the launcher"
                    checked: page.on("talkKey", true)
                    onToggled: v => page.set("talkKey", v)
                }
                SetSwitch {
                    Layout.fillWidth: true
                    icon: "pad"; title: "On a controller"; sub: "Hold View + Guide to talk"
                    checked: page.on("padChord", true)
                    onToggled: v => page.set("padChord", v)
                }
                SetSwitch {
                    Layout.fillWidth: true
                    icon: "mic"; title: "Wake word"
                    sub: "Say “Pilot”, then what to do. Off by default: while it's on the microphone stays open, and what's heard stays on this PC"
                    checked: page.on("wakeWord", false)
                    // startup follows it, and the bar starts listening now (hearth-pilot wake-sync)
                    onToggled: v => { page.set("wakeWord", v); waker.want = v ? "on" : "off"; if (!waker.running) waker.running = true; }
                }
                SetChoice {
                    Layout.fillWidth: true
                    icon: "vol"; title: "Hearing"; sub: "Heard on this PC. Most accurate is the default"
                    options: [{ value: "quick", label: "Quick" }, { value: "accurate", label: "Most accurate" }]
                    current: page.pick("hearing", ["quick", "accurate"], "accurate")
                    onChosen: x => page.set("hearing", x)
                }
                SetSwitch {
                    Layout.fillWidth: true
                    icon: "vol"; title: "Say a short “done” out loud"; sub: "When a job is finished"
                    checked: page.on("sayDone", false)
                    onToggled: v => page.set("sayDone", v)
                }
                SetSwitch {
                    Layout.fillWidth: true
                    icon: "grid"; title: "Show what it reads on screen"; sub: "Green numbers over what it can press. Say “press 12”"
                    checked: page.on("showNumbers", false)
                    onToggled: v => page.set("showNumbers", v)
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: 6
                SetHeader { text: "Its brain" }
                SetChoice {
                    Layout.fillWidth: true
                    icon: "ai"; title: "Quick steps"; sub: "Ithil runs on this PC and can't look at pictures; ChatGPT uses your ChatGPT plan through Codex"
                    options: [{ value: "haiku", label: "Claude Haiku 5.5" }, { value: "chatgpt", label: "ChatGPT" }, { value: "ithil", label: "Ithil (this PC)" }]
                    current: page.pick("quickModel", ["haiku", "chatgpt", "ithil"], "haiku")
                    onChosen: x => page.set("quickModel", x)
                }
                SetChoice {
                    Layout.fillWidth: true
                    icon: "ai"; title: "Plans for bigger jobs"; sub: "Claude's fast mode costs more per plan and answers sooner"
                    options: [{ value: "opus", label: "Claude Opus 5.5 (fast)" }, { value: "chatgpt", label: "ChatGPT" }, { value: "ithil", label: "Ithil (this PC)" }]
                    current: page.pick("planModel", ["opus", "chatgpt", "ithil"], "opus")
                    onChosen: x => page.set("planModel", x)
                }
                SetRow {
                    Layout.fillWidth: true
                    icon: "key"; title: "Claude account and hearing downloads"; chevron: true
                    sub: "In Hearth Pilot's own Settings, where your key stays in your keyring"
                    onActivated: if (!opener.running) opener.running = true
                }
                SetHeader { text: "Games" }
                SetSwitch {
                    Layout.fillWidth: true
                    icon: "gaming"; title: "Play games"; sub: "Single-player only, turn by turn with Claude"
                    checked: page.on("games", true)
                    onToggled: v => page.set("games", v)
                }
                SetRow {
                    Layout.fillWidth: true
                    icon: "gaming"; title: "Game brain"
                    sub: "NVIDIA's model for real time play, downloaded to this PC for your own use (about 5 GB with what runs it). " + (page.brain ? page.brain.words : "Looking…")
                    chip: page.brainIs === "ready" ? "Downloaded ✓" : ""
                    chipKind: "ok"
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    SetButton {
                        text: page.brainIs === "ready" ? "Remove" : page.brainIs === "getting" ? "Cancel" : page.brainIs === "broken" ? "Try again" : "Get"
                        primary: page.brainIs === "not" || page.brainIs === "broken"
                        ghost: page.brainIs === "ready"
                        // off with why (the line above says it) when there's no card it can run on, an older Hearth Pilot, or still looking
                        enabled: page.brainIs === "ready" || page.brainIs === "getting" || ((page.brainIs === "not" || page.brainIs === "broken") && !page.brainAsk)
                        opacity: enabled ? 1 : 0.45
                        onActivated: page.brainIs === "ready" ? page.brainRun("brain-remove") : page.brainIs === "getting" ? page.brainRun("brain-cancel") : page.brainAsk = true
                    }
                    Rectangle {
                        visible: page.brainIs === "getting" && typeof page.brain.frac === "number"
                        Layout.fillWidth: true
                        height: 4; radius: 2; color: Theme.line
                        Rectangle { height: parent.height; radius: 2; color: Theme.accent; width: parent.width * Math.max(0, Math.min(1, page.brain && page.brain.frac || 0)) }
                    }
                }
                SetRow {
                    visible: page.brainAsk
                    Layout.fillWidth: true
                    icon: "info"; title: "NitroGen is NVIDIA's, under the NVIDIA License"
                    sub: "You may use it for non-commercial purposes only (playing and trying things on your own PC), and it may not be sold or used in a paid product. Hearth Pilot downloads it from NVIDIA's page on Hugging Face and its code from NVIDIA's GitHub, checks every file, and keeps it all in your own folder."
                }
                RowLayout {
                    visible: page.brainAsk
                    spacing: 8
                    SetButton { text: "Agree and download"; primary: true; onActivated: { page.brainAsk = false; page.brainRun("brain-start"); } }
                    SetButton { text: "Read the license"; onActivated: if (!brainLicense.running) brainLicense.running = true }
                    SetButton { text: "Not now"; ghost: true; onActivated: page.brainAsk = false }
                }
                SetRow {
                    visible: page.brainSaid !== ""
                    Layout.fillWidth: true
                    icon: "warn"; title: page.brainSaid; danger: true
                }
                SetRow {
                    Layout.fillWidth: true
                    icon: "shield"; title: "Always ask before"
                    sub: "Sending, deleting for good, buying, passwords, system settings, installing: always on"
                }
            }
        }
    }
}
