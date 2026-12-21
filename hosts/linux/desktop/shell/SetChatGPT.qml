// Hearth Settings › Hearth › AI › ChatGPT: "Let ChatGPT control this PC" (the owner, Dec 20, 2026: "get Hearth OS setup
// to were GPT can Control and do everything you can do as well"). One switch gives the ChatGPT app and Codex everything
// Claude has here: Hearth Helper's tools, Claude's other connectors on this PC (the o3de-bridge, Hearth Engine),
// internet for Codex's own commands, and Let the helper change this PC. Every row is what Hearth Helper says now
// (hearth-helper chatgpt-control status, read from ChatGPT's own files: red flag 18); the switch, Test and Remove go
// through the same command, which only adds or takes out Hearth's own part of ChatGPT's settings (red flag 9).
// Without Hearth Helper (a Store app, red flag 15) the page says so, with Get it. Same as cats/apps/chatgpt.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "ChatGPT"
    // Hearth Helper's own command: the Store's copy first, then the one that came with Hearth
    readonly property string find: "h=\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-helper)\"; [ -x \"$h\" ] || exit 127; "
    property var now: null              // what the helper said; null while asking
    property var have: null             // null: looking; false: not on this PC; "old": too old for this page
    property var did: []
    property string testWords: ""
    property var testOk: null
    property string said: ""
    readonly property bool busy: act.running || status.running || tester.running
    readonly property bool installed: now !== null && now.installed === true
    readonly property bool on: now !== null && now.on === true
    readonly property var others: now && Array.isArray(now.others) ? now.others : []
    function run(what) { if (page.busy) return; act.args = ["chatgpt-control", what]; page.testWords = ""; page.testOk = null; act.running = true; }
    function chip(state) {
        if (state === "copied") return "ChatGPT has it";
        if (state === "already") return "ChatGPT's own";
        if (state === "not copied") return "Not yet";
        return "Add it in ChatGPT";
    }

    Process {
        id: status
        running: true
        command: ["sh", "-c", page.find + "exec \"$h\" chatgpt-control status"]
        stdout: StdioCollector { id: statusOut }
        onExited: (code) => {
            if (code === 127) { page.have = false; page.now = null; return; }
            let v = null;
            try { v = JSON.parse(statusOut.text); } catch (e) {}
            if (v && typeof v.installed === "boolean") { page.have = true; page.now = v; page.said = ""; }
            else if (v && typeof v.error === "string" && v.error.indexOf("hearth-helper tools") >= 0) { page.have = "old"; page.now = null; }
            else { page.have = true; page.said = "Hearth Helper didn't say where ChatGPT stands. Press Check again"; }
        }
    }
    Process {
        id: act
        property var args: []
        command: ["sh", "-c", page.find + "exec \"$h\" \"$@\"", "hearth-helper"].concat(args)
        stdout: StdioCollector { id: actOut }
        onExited: (code) => {
            let v = null;
            try { v = JSON.parse(actOut.text); } catch (e) {}
            page.did = v && Array.isArray(v.did) ? v.did.filter(d => typeof d === "string" && d.length) : [];
            page.said = code === 0 ? "" : ((v && v.error) || "Hearth Helper stopped with " + code);
            status.running = true;
        }
    }
    Process {
        id: tester
        command: ["sh", "-c", page.find + "exec \"$h\" chatgpt-control test"]
        stdout: StdioCollector { id: testOut }
        onExited: (code) => {
            let v = null;
            try { v = JSON.parse(testOut.text); } catch (e) {}
            page.testOk = v ? v.ok === true : false;
            page.testWords = v && typeof v.words === "string" ? v.words : "The test didn't finish (Hearth Helper stopped with " + code + ")";
        }
    }
    Process { id: getter; command: ["hearth-store-app", "--app", "part-hearth-helper"] }

    SetRow {
        visible: page.have === null
        icon: "chat"; title: "Asking Hearth Helper…"
    }
    SetRow {
        visible: page.have === false || page.have === "old"
        icon: "store"; title: "Hearth Helper"; chevron: true
        sub: page.have === "old" ? "This PC's Hearth Helper is older than this page. Update it in the Hearth Store, then come back"
                                 : "Hearth Helper isn't on this PC. Get it from the Hearth Store: ChatGPT uses its tools, the same as Claude"
        onActivated: if (!getter.running) getter.running = true
    }
    ColumnLayout {
        visible: page.have === true
        Layout.fillWidth: true
        spacing: 6

        SetHeader { text: "ChatGPT" }
        SetSwitch {
            Layout.fillWidth: true
            enabled: !page.busy && page.installed
            icon: "link"; title: "Let ChatGPT control this PC"
            sub: page.now ? (page.now.words || "") : "Asking Hearth Helper…"
            checked: page.on
            onToggled: on => page.run(on ? "on" : "off")
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.now !== null && !page.installed
            icon: "info"; title: "Get ChatGPT first"
            sub: "Install the ChatGPT app or Codex and open it once (signing in is yours to do), then come back here"
        }
        SetRow {
            Layout.fillWidth: true
            visible: act.running || tester.running
            icon: "info"
            title: tester.running ? "Starting Hearth Helper the way ChatGPT does…" : "Changing ChatGPT's settings…"
        }
        Repeater {
            model: page.did
            delegate: SetRow { required property var modelData; Layout.fillWidth: true; icon: "check"; title: modelData }
        }

        SetHeader { text: "What ChatGPT gets" }
        SetRow {
            Layout.fillWidth: true
            icon: "gear"; title: "Hearth Helper's tools"
            sub: page.now && page.now.helper ? (page.now.helper.words || "") : ""
            chip: page.on ? "Connected" : "Not connected"; chipKind: page.on ? "ok" : "warn"
        }
        SetRow {
            Layout.fillWidth: true
            icon: "shield"; title: "Changing this PC"
            sub: page.now && page.now.changes_allowed ? "Allowed: it asks you before each change, and every change can be undone" : "Off: it can only look. Turning the switch on allows it"
            chip: page.now && page.now.changes_allowed ? "On" : "Off"; chipKind: page.now && page.now.changes_allowed ? "ok" : "warn"
        }
        SetRow {
            Layout.fillWidth: true
            icon: "power"; title: "Admin commands"
            sub: page.now && page.now.admin_without_asking ? "After your yes in the chat, with no password (Settings › Hearth Helper)" : "Always ask first: in the chat with a code, then this PC's password window"
        }
        SetRow {
            Layout.fillWidth: true
            icon: "wifi"; title: "Internet for Codex's own commands"
            sub: page.now && page.now.network ? (page.now.network.words || "") : ""
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.others.length === 0
            icon: "apps"; title: "Claude's other connectors"; sub: "Claude has none on this PC besides Hearth Helper"
        }
        Repeater {
            model: page.others
            delegate: SetRow {
                required property var modelData
                Layout.fillWidth: true
                icon: "apps"; title: modelData.name || ""; sub: modelData.words || ""
                chip: page.chip(modelData.state); chipKind: (modelData.state === "copied" || modelData.state === "already") ? "ok" : "warn"
            }
        }

        SetHeader { text: "Check it" }
        SetRow {
            Layout.fillWidth: true
            enabled: page.on && !page.busy
            icon: "check"; title: "Test it"; chevron: page.on
            sub: page.testWords !== "" ? page.testWords : (page.on ? "Starts Hearth Helper exactly as ChatGPT does and reads this PC's facts" : "Turn the switch on first")
            chip: page.testOk === null ? "" : (page.testOk ? "Works" : "Didn't work"); chipKind: page.testOk ? "ok" : "warn"
            onActivated: if (!page.busy && page.on) { page.testWords = ""; page.testOk = null; tester.running = true; }
        }
        SetRow {
            Layout.fillWidth: true
            enabled: page.on && !page.busy
            icon: "close"; title: "Remove it from ChatGPT"; chevron: page.on
            sub: page.on ? "Takes out only what Hearth added. Your own ChatGPT settings stay" : "Nothing of Hearth's is in ChatGPT's settings"
            onActivated: page.run("off")
        }
        SetRow {
            Layout.fillWidth: true
            enabled: !page.busy
            icon: "update"; title: "Check again"; chevron: true
            onActivated: if (!status.running) status.running = true
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.said !== ""
            icon: "warn"; title: page.said
        }
    }
}
