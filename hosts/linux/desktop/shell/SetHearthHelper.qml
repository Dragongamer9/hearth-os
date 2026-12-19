// Hearth Settings › Hearth › Hearth Helper (red flag 24: its own section; board 1 of docs/mockups/hearth-helper,
// checklist docs/mockups/checklists/hearth-helper.md). Hearth Helper is a Hearth Store app (red flag 15): without it
// the page says so, with Get it. With it, every row is what the helper itself says now (red flag 18), asked through
// its own command (hearth-helper allow | admin-without-asking | setup-claude status | changes); the switches go
// through the same command, and "Before it changes anything" is its own file (~/.config/nimbus/helper.json "ask"),
// saved only through SettingsWriter (merged, atomic, a .bak: red flag 9). Opening the page writes nothing. The AIs
// that can't do the thinking yet are shown, not pressable, each saying why (red flag 17). Same as cats/helper.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Hearth Helper"
    readonly property string file: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/helper.json"
    // the helper's own command: the Store's copy first, then the one that came with Hearth
    readonly property string find: "h=\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-helper)\"; [ -x \"$h\" ] || exit 127; "
    property var c: ({})
    property var now: null              // what the helper said; null while asking
    property var have: null             // null: looking; false: not on this PC
    property string said: ""
    readonly property bool busy: act.running || status.running
    readonly property bool askPc: c.ask === "pc"
    readonly property var apps: now && now.claude && Array.isArray(now.claude.apps) ? now.claude.apps : []
    readonly property bool anyInstalled: apps.some(a => a.installed === true)
    readonly property bool allConnected: anyInstalled && apps.filter(a => a.installed === true).every(a => a.connected === true)
    // null = the helper didn't say (never shown as off)
    readonly property var allowed: now && now.allow && typeof now.allow.changes_allowed === "boolean" ? now.allow.changes_allowed : null
    readonly property var adminQuiet: now && now.admin && typeof now.admin.admin_without_asking === "boolean" ? now.admin.admin_without_asking : null
    readonly property var changeCount: now && now.changes && now.changes.readable === true && Array.isArray(now.changes.changes) ? now.changes.changes.length : null
    function changedWords(n) {
        if (n === null) return "The list couldn't be read. Nothing in it was changed";
        if (n === 0) return "Nothing yet";
        if (n === 1) return "1 change on this PC. It can be undone";
        return n + " changes on this PC, each with Undo where it can be undone";
    }
    function run(args) { if (act.running) return; act.args = args; act.running = true; }

    SettingsWriter { id: writer; path: page.file; history: true }
    FileView {
        id: confFile
        path: page.file
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { page.c = JSON.parse(text() || "{}"); } catch (e) { writer.repair(); } }
    }
    Process {
        id: status
        running: true
        command: ["sh", "-c", page.find + "printf '{\"allow\":%s,\"admin\":%s,\"claude\":%s,\"changes\":%s,\"chatgpt\":%s,\"grok\":%s}' \"$(\"$h\" allow)\" \"$(\"$h\" admin-without-asking)\" \"$(\"$h\" setup-claude status)\" \"$(\"$h\" changes)\" \"$(\"$h\" setup-chatgpt status 2>/dev/null || echo null)\" \"$(\"$h\" setup-grok status 2>/dev/null || echo null)\""]
        stdout: StdioCollector { id: statusOut }
        onExited: (code) => {
            if (code === 127) { page.have = false; page.now = null; return; }
            page.have = true;
            try { page.now = JSON.parse(statusOut.text); } catch (e) { page.now = ({}); }
        }
    }
    Process {
        id: act
        property var args: []
        command: ["sh", "-c", page.find + "exec \"$h\" \"$@\"", "hearth-helper"].concat(args)
        stdout: StdioCollector { id: actOut }
        onExited: (code) => {
            let why = "";
            try { why = JSON.parse(actOut.text).error || ""; } catch (e) {}
            page.said = code === 0 ? "" : (why || "The helper stopped with " + code);
            status.running = true;
        }
    }
    Process { id: opener; command: ["sh", "-c", page.find + "exec \"$h\""] }
    Process { id: getter; command: ["hearth-store-app", "--app", "part-hearth-helper"] }

    SetRow {
        visible: page.have === null
        icon: "help"; title: "Asking Hearth Helper…"
    }
    SetRow {
        visible: page.have === false
        icon: "store"; title: "Hearth Helper isn't on this PC"; chevron: true
        sub: "Ask why something isn't working. The helper looks, fixes it and tries it again, and asks you first. Get it from the Hearth Store."
        onActivated: if (!getter.running) getter.running = true
    }
    ColumnLayout {
        visible: page.have === true
        Layout.fillWidth: true
        spacing: 6
        SetRow {
            Layout.fillWidth: true
            icon: "info"; title: "Ask why something isn't working"
            sub: "The helper looks, fixes it and tries it again. You pick which AI does the thinking."
        }
        SetSwitch {
            Layout.fillWidth: true
            visible: page.allowed !== null
            enabled: !page.busy
            icon: "gear"; title: "Let the helper change this PC"
            sub: page.allowed ? "On: it may change things here, after asking you" : "Off: it can only look"
            checked: page.allowed === true
            onToggled: on => page.run(["allow", on ? "on" : "off"])
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.allowed === null
            icon: "gear"; title: "Let the helper change this PC"; chevron: true
            sub: "The helper didn't say. Press to ask again"
            onActivated: if (!status.running) status.running = true
        }

        SetHeader { text: "Choose your AI" }
        Repeater {
            model: page.apps
            delegate: SetRow {
                required property var modelData
                Layout.fillWidth: true
                icon: "user"; title: modelData.app || "Claude"; sub: modelData.state || ""
            }
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.apps.length === 0
            icon: "user"; title: "Claude"; sub: "The helper didn't say whether the Claude app is here"
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.apps.length > 0 && !page.anyInstalled
            icon: "link"; title: "Claude isn't on this PC"; sub: "Install the Claude app or Claude Code, then come back here"
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.anyInstalled
            enabled: !page.busy
            icon: "link"; chevron: true
            title: page.allConnected ? "Disconnect Claude" : "Connect Claude"
            sub: page.allConnected ? "Claude can use the helper now. Restart the Claude app if it was open, so it sees the helper's tools"
                                   : "Lets the Claude app and Claude Code on this PC use the helper's tools, on the plan you already have"
            onActivated: page.run(page.allConnected ? ["setup-claude", "off"] : ["setup-claude"])
        }
        // ChatGPT and Grok Build connect the way Claude does (the owner, Dec 9, 2026): where each stands is read by
        // the helper from the app's own settings file; a helper too old to know them shows no row.
        Repeater {
            model: [{ key: "chatgpt", cmd: "setup-chatgpt" }, { key: "grok", cmd: "setup-grok" }]
            delegate: ColumnLayout {
                id: aiRow
                required property var modelData
                readonly property var app: page.now && page.now[modelData.key] && Array.isArray(page.now[modelData.key].apps) ? page.now[modelData.key].apps[0] : null
                // connected, but naming another AI or giving up on a tool too soon (read by meaning, Dec 18, 2026)
                readonly property string fix: app && app.connected === true && typeof app.fix === "string" ? app.fix : ""
                Layout.fillWidth: true
                spacing: 6
                visible: !!app
                SetRow {
                    Layout.fillWidth: true
                    enabled: !page.busy && !!aiRow.app && aiRow.app.installed === true
                    icon: "link"; chevron: !!aiRow.app && aiRow.app.installed === true
                    title: !aiRow.app ? "" : aiRow.app.installed !== true ? aiRow.app.app + " isn't on this PC"
                         : aiRow.fix !== "" ? "Put " + aiRow.app.app + " right"
                         : aiRow.app.connected === true ? "Disconnect " + aiRow.app.app : "Connect " + aiRow.app.app
                    sub: !aiRow.app ? "" : aiRow.app.installed !== true ? "Install " + aiRow.app.app + " and open it once, then come back here"
                       : aiRow.fix !== "" ? aiRow.fix
                       : aiRow.app.connected === true ? aiRow.app.app + " can use the helper now: every tool Claude has, asked the same way. Restart it if it was open, so it sees the helper's tools"
                       : "Lets " + aiRow.app.app + " on this PC use every one of the helper's tools, the same as Claude (" + (aiRow.app.words || aiRow.app.state) + ")"
                    onActivated: page.run(aiRow.fix !== "" ? [aiRow.modelData.cmd] : aiRow.app.connected === true ? [aiRow.modelData.cmd, "off"] : [aiRow.modelData.cmd])
                }
                SetRow {
                    Layout.fillWidth: true
                    visible: aiRow.fix !== ""
                    enabled: !page.busy
                    icon: "link"; chevron: true
                    title: aiRow.app ? "Disconnect " + aiRow.app.app : ""
                    sub: "Stops it using the helper's tools"
                    onActivated: page.run([aiRow.modelData.cmd, "off"])
                }
            }
        }
        // The AIs that can't think for it yet: shown, not pressable, each with why (red flag 17).
        Repeater {
            model: [
                { name: "Ithil, on a PC of yours", why: "Not yet: the helper can't think with Ithil until its own window is built" },
                { name: "Another AI", why: "Not yet: adding a key or an address comes with the helper's own window" }
            ]
            delegate: SetRow {
                required property var modelData
                Layout.fillWidth: true
                enabled: false
                icon: "user"; title: modelData.name; sub: modelData.why
            }
        }

        SetHeader { text: "What it may do" }
        SetChoice {
            Layout.fillWidth: true
            enabled: !page.busy
            icon: "shield"; title: "Before it changes anything"
            sub: page.askPc ? "It asks in a window on this PC and waits for your yes"
                            : "It asks you in the chat you're in, in Claude, ChatGPT or Grok, and waits for your yes. Nothing pops up on this PC"
            options: [{ value: "chat", label: "In the AI's chat" }, { value: "pc", label: "On this PC" }]
            current: page.askPc ? "pc" : "chat"
            onChosen: x => { const n = Object.assign({}, page.c); n.ask = x; page.c = n; writer.merge({ ask: x }); }
        }
        SetRow {
            Layout.fillWidth: true
            icon: "display"; title: "How much of this PC it may use"
            sub: "The whole PC: every app, setting, file and the terminal, with the screen, mouse and keyboard"
        }
        SetSwitch {
            Layout.fillWidth: true
            visible: page.adminQuiet !== null
            enabled: !page.busy
            icon: "power"; title: "Admin changes without the password"
            sub: page.adminQuiet ? "On: after your yes in the AI's chat, the helper runs admin commands with no password. Anything else running as you on this PC can do the same"
                                 : "Off: this PC asks for the admin password each time. On would let anything running as you on this PC run admin commands too"
            checked: page.adminQuiet === true
            onToggled: on => page.run(["admin-without-asking", on ? "on" : "off"])
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.adminQuiet === null
            icon: "power"; title: "Admin changes without the password"; sub: "The helper didn't say whether this is on"
        }
        SetRow {
            Layout.fillWidth: true
            icon: "list"; title: "What the helper changed"; chevron: true
            sub: page.changedWords(page.changeCount)
            onActivated: if (!opener.running) opener.running = true
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.said !== ""
            icon: "info"; title: "That didn't happen"; sub: page.said; danger: true
        }
    }
}
