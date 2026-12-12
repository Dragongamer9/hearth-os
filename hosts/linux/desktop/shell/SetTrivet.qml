// Hearth Settings › Hearth › Trivet (red flag 24: its own section; board 5 of docs/mockups/trivet): Trivet's settings
// from its own file (~/.config/nimbus/trivet.json), saved only through SettingsWriter (merged, atomic, a .bak: red flag
// 9), the same keys Trivet's own Settings tab writes. Who's signed in and whether each site's page reader works are
// what Trivet last saw (~/.local/state/hearth-trivet/sites.json, with its time: red flag 18). What only Trivet's window
// can do goes through the app itself (hearth-trivet --check / --signin / --show-box <ai> / --read-rules / --clear).
// Without the app (a Hearth Store app): Get it. Opening the page writes nothing. Same as cats/trivet.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Trivet"
    readonly property string file: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/trivet.json"
    readonly property string sitesFile: (Quickshell.env("XDG_STATE_HOME") || (Quickshell.env("HOME") + "/.local/state")) + "/hearth-trivet/sites.json"
    readonly property var ais: [{ value: "claude", label: "Claude", host: "claude.ai" }, { value: "chatgpt", label: "ChatGPT", host: "chatgpt.com" }, { value: "grok", label: "Grok", host: "grok.com" }]
    readonly property var defaultRules: ["Commit only as Dragongamer9 <Dragongamer9@users.noreply.github.com>", "No Co-authored-by, Claude-Session, “Generated with” or other attribution lines", "Build and test in GitHub Actions only; don't run cargo, npm or dotnet locally", "Never release, tag or merge to main; Dragon says when", "Never pick or bump a version number; ask Dragon", "Settings never change by themselves; every bug found gets a test"]
    property var c: ({})
    property var sites: ({})
    property var have: null
    property bool clearing: false
    property string said: ""
    readonly property bool stacked: v("layout", "side") === "stacked"
    readonly property var order: (c.spots && c.spots.length === 3) ? c.spots : ["claude", "chatgpt", "grok"]
    readonly property var rules: (c.rules && c.rules.length) ? c.rules : defaultRules
    function v(k, d) { return c[k] === undefined ? d : c[k]; }
    function change(o) { const n = Object.assign({}, page.c); for (const k in o) n[k] = o[k]; page.c = n; writer.merge(o); }
    function host(id) { const a = ais.find(x => x.value === id); return a ? a.host : id; }
    function ago(ms) { if (!ms) return "not checked yet"; const m = Math.round((Date.now() - ms) / 60000); return "checked " + (m < 1 ? "just now" : m === 1 ? "1 min ago" : m < 60 ? m + " min ago" : Math.round(m / 60) + " h ago"); }
    function accounts() {
        if (!sites.at) return "Open Trivet to sign in to each";
        const s = sites.sites || {};
        const yes = ais.filter(a => s[a.value] && s[a.value].signedIn === true).map(a => a.host);
        const no = ais.filter(a => s[a.value] && s[a.value].signedIn === false).map(a => a.host);
        let line = yes.length === 3 ? "claude.ai, chatgpt.com and grok.com signed in" : yes.length ? yes.join(" and ") + " signed in" + (no.length ? "; " + no.join(" and ") + " not" : "") : no.length ? "None signed in yet" : "Not known yet";
        return Date.now() - sites.at > 600000 ? line + " (when Trivet was last open)" : line;
    }
    function swapTo(i, id) { const o = page.order.slice(); const j = o.indexOf(id); const t = o[i]; o[i] = o[j]; o[j] = t; page.change({ spots: o }); }
    function run(args) { app.command = ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-trivet \"$@\"", "hearth-trivet"].concat(args); app.running = true; }

    SettingsWriter { id: writer; path: page.file; history: true }
    FileView {
        path: page.file
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { page.c = JSON.parse(text() || "{}"); } catch (e) { writer.repair(); } }
    }
    FileView {
        path: page.sitesFile
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { page.sites = JSON.parse(text() || "{}"); } catch (e) { page.sites = ({}); } }
    }
    Process {
        running: true
        command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-trivet >/dev/null && echo yes || echo no"]
        stdout: StdioCollector { onStreamFinished: page.have = text.trim() === "yes" }
    }
    Process {
        id: app
        stderr: StdioCollector { onStreamFinished: page.said = text.trim() }
        onExited: (code) => { if (code === 0) page.said = ""; page.clearing = false; }
    }
    Process { id: getter; command: ["hearth-store-app", "--app", "trivet"] }
    Process { id: copier; property string what: ""; command: ["sh", "-c", "printf %s \"$1\" | wl-copy", "copy", what] }

    SetRow {
        visible: page.have === null
        icon: "chat"; title: "Looking for Trivet…"
    }
    SetRow {
        visible: page.have === false
        icon: "store"; title: "Trivet isn't on this PC"; chevron: true
        sub: "Claude, ChatGPT and Grok working together in their own chats, on your own accounts. Get it from the Hearth Store."
        onActivated: if (!getter.running) getter.running = true
    }
    ColumnLayout {
        visible: page.have === true
        Layout.fillWidth: true
        spacing: 6

        SetHeader { text: page.stacked ? "Spots, top to bottom" : "Spots, left to right" }
        Repeater {
            model: 3
            delegate: SetChoice {
                required property int index
                Layout.fillWidth: true
                icon: "chat"
                title: [page.stacked ? "Top spot" : "Left spot", "Middle spot", page.stacked ? "Bottom spot" : "Right spot"][index]
                sub: ["Leads: plans the job and reviews", "Gets the code jobs first", "Gets the tests and checks"][index]
                options: page.ais
                current: page.order[index]
                onChosen: x => page.swapTo(index, x)
            }
        }
        SetRow {
            Layout.fillWidth: true
            icon: "user"; title: "Accounts"; sub: page.accounts(); trailing: 150
            SetButton { anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } ghost: true; text: "Sign in or out…"; enabled: !app.running; onActivated: page.run(["--signin"]) }
        }

        SetHeader { text: "Working together" }
        SetSwitch {
            Layout.fillWidth: true
            icon: "chat"; title: "Hand off by itself"; sub: "When one AI finishes, the next gets its part without asking you"
            checked: page.v("autoHandOff", true)
            onToggled: on => page.change({ autoHandOff: on })
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "bell"; title: "Ask me before hand-offs to"; sub: "Pauses first and shows you the message"
            options: [{ value: "nobody", label: "Nobody" }, { value: "claude", label: "Claude" }, { value: "chatgpt", label: "ChatGPT" }, { value: "grok", label: "Grok" }, { value: "everyone", label: "Everyone" }]
            current: page.v("askBefore", "nobody")
            onChosen: x => page.change({ askBefore: x })
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "list"; title: "Most hand-offs per job"; sub: "Then it stops and asks you"
            options: [4, 6, 8, 10, 12, 16, 20, 30].map(n => ({ value: n, label: String(n) }))
            current: page.v("maxHandOffs", 12)
            onChosen: x => page.change({ maxHandOffs: x })
        }
        SetSwitch {
            Layout.fillWidth: true
            icon: "kbd"; title: "When I type in a chat"; sub: "Trivet waits for that spot until I give it back"
            checked: page.v("waitWhileTyping", true)
            onToggled: on => page.change({ waitWhileTyping: on })
        }

        SetHeader { text: "Spots and chats" }
        SetChoice {
            Layout.fillWidth: true
            icon: "grid"; title: "Layout"; sub: "How the three chats sit"
            options: [{ value: "side", label: "Side by side" }, { value: "stacked", label: "Stacked" }]
            current: page.v("layout", "side")
            onChosen: x => page.change({ layout: x })
        }
        SetRow {
            Layout.fillWidth: true
            icon: "grid"; title: "Spot sizes"; sub: "Remembered as you drag the dividers"; trailing: 160
            SetButton {
                anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                ghost: true; text: "Make them even"
                onActivated: { const s = Object.assign({}, page.v("sizes", {})); s[page.stacked ? "stacked" : "side"] = [1, 1, 1]; page.change({ sizes: s }); }
            }
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "display"; title: "Popped-out spots"; sub: "Open as their own window, on the screen you left them"
            options: [{ value: "remember", label: "Remember where" }, { value: "beside", label: "Next to Trivet" }]
            current: page.v("popOut", "remember")
            onChosen: x => page.change({ popOut: x })
        }
        SetSwitch {
            Layout.fillWidth: true
            icon: "plus"; title: "Each job gets a new chat"; sub: "Starts a fresh conversation in each AI so old jobs don't mix in"
            checked: page.v("newChatPerJob", true)
            onToggled: on => page.change({ newChatPerJob: on })
        }
        SetRow {
            Layout.fillWidth: true
            icon: "trash"; title: "Clear sign-ins and chats on this PC"; sub: "Signs all three out of Trivet. Your chats stay on each AI's site"; trailing: page.clearing ? 280 : 110
            Row {
                anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                spacing: 6
                SetButton { visible: page.clearing; ghost: true; text: "Keep them"; onActivated: page.clearing = false }
                SetButton { text: page.clearing ? "Clear all three" : "Clear…"; enabled: !app.running; onActivated: { if (page.clearing) page.run(["--clear"]); else page.clearing = true; } }
            }
        }

        SetHeader { text: "House rules, sent with every job" }
        Repeater {
            model: page.rules
            delegate: SetRow {
                required property string modelData
                required property int index
                Layout.fillWidth: true
                icon: "list"; title: modelData; trailing: 170
                Row {
                    anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                    spacing: 6
                    SetButton { ghost: true; text: "Up"; enabled: index > 0; onActivated: { const r = page.rules.slice(); const t = r[index - 1]; r[index - 1] = r[index]; r[index] = t; page.change({ rules: r }); } }
                    SetButton { ghost: true; text: "Remove"; enabled: page.rules.length > 1; onActivated: { const r = page.rules.slice(); r.splice(index, 1); page.change({ rules: r }); } }
                }
            }
        }
        SetField {
            Layout.fillWidth: true
            placeholder: "Add a rule, in plain words (Enter adds it)"
            onSubmitted: t => { if (t.trim() !== "") { page.change({ rules: page.rules.concat([t.trim()]) }); text = ""; } }
        }
        SetRow {
            Layout.fillWidth: true
            icon: "doc"; title: "Read CLAUDE.md again"; trailing: 200
            sub: "From " + (page.v("rulesFrom", "") || "hearth-os CLAUDE.md") + (page.v("rulesUpdated", 0) ? " · updated " + page.ago(page.v("rulesUpdated", 0)).replace("checked ", "") : "")
            SetButton { anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } ghost: true; text: "Read CLAUDE.md again"; enabled: !app.running; onActivated: page.run(["--read-rules"]) }
        }

        SetHeader { text: "When a site changes" }
        SetRow {
            Layout.fillWidth: true
            icon: "info"; title: "Trivet stops that hand-off and tells you plainly"
            sub: "If Trivet can't find a chat's message box or read its answer, it keeps the job paused. Nothing typed is lost."
        }
        SetRow {
            Layout.fillWidth: true
            readonly property var pr: page.sites.problem || null
            icon: "warn"; trailing: 470
            title: pr ? page.host(pr.spot) + " changed" : "Example: chatgpt.com changed"
            sub: pr ? pr.what : "A new page reader comes as a Hearth Store update of Trivet; Show me the box lets you point at it once instead. Nothing has changed now."
            Row {
                anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                spacing: 6
                SetButton { primary: true; text: "Get the new page reader"; onActivated: if (!getter.running) getter.running = true }
                SetButton { ghost: true; text: "Show me the box"; enabled: !!parent.parent.pr && !app.running; onActivated: page.run(["--show-box", parent.parent.pr.spot]) }
                SetButton { ghost: true; text: "Copy the message"; enabled: !!(parent.parent.pr && parent.parent.pr.message); onActivated: { copier.what = parent.parent.pr.message; copier.running = true; } }
            }
        }
        Repeater {
            model: page.ais
            delegate: SetRow {
                required property var modelData
                readonly property var s: (page.sites.sites || {})[modelData.value] || ({})
                Layout.fillWidth: true
                icon: "globe"; title: modelData.host
                sub: s.checked ? (s.why || "") + " · " + page.ago(s.checked) : s.signedIn === false ? "signed out · when Trivet was last open" : s.box === true ? "works · when Trivet was last open" : "not checked yet"
            }
        }
        SetRow {
            Layout.fillWidth: true
            icon: "sync"; title: "Check all three now"; sub: "Opens Trivet and looks for each site's message box"; trailing: 190
            SetButton { anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } ghost: true; text: "Check all three now"; enabled: !app.running; onActivated: page.run(["--check"]) }
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.said !== ""
            icon: "info"; title: "Couldn't do that"; sub: page.said; danger: true
        }
    }
}
