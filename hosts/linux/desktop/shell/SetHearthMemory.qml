// Hearth Settings › Hearth › Memory › Hearth Memory (red flag 24; checklist docs/mockups/checklists/hearth-memory.md):
// Hearth Memory's main switches, from its own file (~/.config/nimbus/memory.json), saved only through SettingsWriter
// (merged, atomic, a .bak: red flag 9), then put in place by the app itself (hearth-memory-app --apply: the card tier
// and the graphics limit, through its helper). What's shown is the helper's live status (red flag 18). Without the app
// (a Hearth Store app): Get it; without its helper: Set up opens the app. Opening the page writes nothing. Same as
// cats/hmem.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Hearth Memory"
    readonly property string file: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/memory.json"
    readonly property string rootBin: "/usr/libexec/hearth-memory/hearth-memory-root"
    property var c: ({})
    property var st: null
    property var have: null
    property bool busy: applier.running || writer.busy
    property string said: ""
    function v(k, d) { return c[k] === undefined ? d : c[k]; }
    function gb(b) { const g = (b || 0) / 1073741824; return (g >= 10 || Math.abs(g - Math.round(g)) < 0.05 ? Math.round(g) : g.toFixed(1)) + " GB"; }
    function change(o) { const n = Object.assign({}, page.c); for (const k in o) n[k] = o[k]; page.c = n; writer.merge(o); }
    readonly property var card: st ? (st.card || {}) : ({})
    readonly property var lim: st ? (st.limit || {}) : ({})
    function cardLine() {
        if (!st) return "Needs Hearth Memory's helper: Set up in Hearth Memory (the administrator's password, once)";
        if (!card.supported) return card.why || "This device can't";
        if (card.paused) return "Turned itself off: " + card.paused + " Turn it back on in Hearth Memory.";
        if (card.running) return "On: " + gb(card.used) + " of the RAM's overflow on the card (up to " + (card.gb || 4) + " GB, never more than half its spare memory)";
        if (v("on", false) && card.on) return card.waiting ? "Waiting: " + card.waiting : "Starting";
        return "Off";
    }
    function limitLine() {
        if (!st) return "Needs Hearth Memory's helper";
        if (!lim.supported) return lim.why || "Nothing to set on this device";
        const set = lim.gb || 0, now = lim.nowGb || 0, what = lim.kind === "apu" ? "Graphics may use" : "Games may borrow";
        if (set === 0 && now === 0) return "Linux's own limit (" + gb(lim.gttNow) + " now)";
        if (set === now) return what + " up to " + set + " GB of RAM; the old setting is in the boot menu as \"Hearth OS (memory as before)\"";
        if (set === 0) return "Linux's own limit again after a restart";
        return what + " up to " + set + " GB after a restart (Hearth never restarts by itself)";
    }

    SettingsWriter { id: writer; path: page.file; history: true; onSaved: { applier.running = true; } }
    FileView {
        id: confFile
        path: page.file
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { page.c = JSON.parse(text() || "{}"); } catch (e) { writer.repair(); } }
    }
    Process {
        id: probe
        running: true
        command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-memory-app >/dev/null && echo yes || echo no"]
        stdout: StdioCollector { onStreamFinished: page.have = text.trim() === "yes" }
    }
    Process {
        id: status
        running: true
        command: ["sh", "-c", "[ -f \"$1\" ] && exec python3 -I \"$1\" status || echo null", "sh", page.rootBin]
        stdout: StdioCollector { onStreamFinished: { try { page.st = JSON.parse(text.trim() || "null"); } catch (e) { page.st = null; } } }
    }
    Process {
        id: applier
        command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-memory-app --apply"]
        stdout: StdioCollector {
            onStreamFinished: {
                try { const r = JSON.parse(text.trim().split("\n").pop() || "{}"); page.said = r.ok ? (r.said || "") : "Saved, but not put in place: " + (r.error || "Hearth Memory's helper didn't answer"); }
                catch (e) { page.said = ""; }
                status.running = true;
            }
        }
    }
    Process { id: opener; property string pg: "this"; command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-memory-app --page \"$1\"", "sh", pg] }
    Process { id: getter; command: ["hearth-store-app", "--app", "memory"] }
    function open(pg) { if (!opener.running) { opener.pg = pg; opener.running = true; } }

    SetRow {
        visible: page.have === null
        icon: "cpu"; title: "Looking for Hearth Memory…"
    }
    SetRow {
        visible: page.have === false
        icon: "store"; title: "Hearth Memory isn't on this PC"; chevron: true
        sub: "The RAM and the graphics memory lending each other what they aren't using, the graphics limit on handhelds, and your devices helping each other. Get it from the Hearth Store."
        onActivated: if (!getter.running) getter.running = true
    }
    ColumnLayout {
        visible: page.have === true
        Layout.fillWidth: true
        spacing: 6
        SetSwitch {
            Layout.fillWidth: true
            enabled: !page.busy
            icon: "cpu"; title: "Hearth Memory"
            sub: page.v("on", false) ? "On" : "Off until you turn it on; off puts everything back (a graphics limit after a restart)"
            checked: page.v("on", false)
            onToggled: on => page.change({ on: on })
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.st === null
            icon: "shield"; title: "Set up Hearth Memory's helper"; chevron: true
            sub: "Borrowing between the card and the RAM and the graphics limit run as the system: installed once with the administrator's password, in Hearth Memory"
            onActivated: page.open("this")
        }
        SetHeader { text: "Borrowing" }
        SetSwitch {
            Layout.fillWidth: true
            enabled: !page.busy && !!page.card.supported
            icon: "drive"; title: "RAM may borrow from the card"
            sub: page.cardLine()
            checked: !!page.card.supported && page.v("ramFromCard", false)
            onToggled: on => page.change({ ramFromCard: on })
        }
        SetChoice {
            Layout.fillWidth: true
            visible: !!page.card.supported
            icon: "drive"; title: "Up to"; sub: "Only memory the card isn't using"
            options: [{ value: 2, label: "2 GB" }, { value: 4, label: "4 GB" }, { value: 6, label: "6 GB" }, { value: 8, label: "8 GB" }]
            current: page.v("ramFromCardGb", 4)
            onChosen: x => page.change({ ramFromCardGb: x })
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.lim.kind === "apu"
            icon: "pad"; title: "Graphics may use up to"; chevron: true
            sub: page.limitLine()
            onActivated: page.open("this")
        }
        SetSwitch {
            Layout.fillWidth: true
            visible: page.lim.kind !== "apu"
            enabled: !page.busy && !!page.lim.supported
            icon: "pad"; title: "Games may borrow RAM"
            sub: page.limitLine()
            checked: !!page.lim.supported && page.v("gamesBorrow", false)
            onToggled: on => page.change({ gamesBorrow: on })
        }
        SetChoice {
            Layout.fillWidth: true
            visible: page.lim.kind === "card" && !!page.lim.supported
            icon: "pad"; title: "Up to"; sub: "Used from the next start"
            options: [{ value: 4, label: "4 GB" }, { value: 8, label: "8 GB" }, { value: 12, label: "12 GB" }]
            current: page.v("gamesBorrowGb", 8)
            onChosen: x => page.change({ gamesBorrowGb: x })
        }
        SetSwitch {
            Layout.fillWidth: true
            enabled: !page.busy
            icon: "ai"; title: "AI models may use both"
            sub: "Ithil, Forge and Colibri split models too big for the card; off keeps Forge's whole on the card"
            checked: page.v("aiBoth", true)
            onToggled: on => page.change({ aiBoth: on })
        }
        SetHeader { text: "Your devices" }
        SetRow {
            Layout.fillWidth: true
            icon: "link"; title: "Send heavy work to"; chevron: true
            sub: page.v("sendTo", "") ? page.v("sendTo", "") + ": Hearth Forge makes its models there" : "Nowhere: done on this device"
            onActivated: page.open("devices")
        }
        SetRow {
            Layout.fillWidth: true
            icon: "grid"; title: "Everything else"; chevron: true
            sub: "The last 10 minutes, what happened, games told the real amount: in Hearth Memory"
            onActivated: page.open("this")
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.said !== ""
            icon: "info"; title: page.said.indexOf("Saved, but") === 0 ? "Couldn't put it in place" : "Done"; sub: page.said; danger: page.said.indexOf("Saved, but") === 0
        }
    }
}
