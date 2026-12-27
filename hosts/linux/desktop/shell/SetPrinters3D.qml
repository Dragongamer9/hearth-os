// Hearth Settings › Hearth › 3D printers (red flag 24: its own section; docs/PRINTERS.md): your 3D printers, the same
// list Hearth Forge sends to and Hearth Layout's Live block shows. Everything is done by hearth_printers.py next to this
// file (finding, pairing, live state, pause/resume/cancel, the light, rename, remove, the default, slicing choices):
// the list is written only through hearth_settings_io (red flag 9), the check code goes to it on stdin and from there
// to the system's password store, never a file, and every state here is read live, with when (red flag 18). Opening
// the page writes nothing. Same as cats/printers3d.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "3D printers"
    readonly property string helper: decodeURIComponent(Qt.resolvedUrl("hearth_printers.py").toString().replace(/^file:\/\//, ""))
    property var list: null
    property var live: ({})
    property var found: null
    property bool finding: false
    property bool adding: false
    property bool pairing: false
    property var orca: null
    property string confirm: ""      // "<id>:cancel" or "<id>:remove"
    property string renaming: ""
    property string said: ""
    property double liveUntil: Date.now() + 300000
    readonly property var network: list && list.printers ? list.printers.filter(p => p.kind === "flashforge-5m") : []

    function call(args, cb, input) {
        const p = callComp.createObject(page, { command: ["python3", page.helper].concat(args), cb: cb || null, input: input || "" });
        p.running = true;
    }
    function readAll() {
        call(["list"], r => { page.list = r; if (r.ok === false) page.said = r.error || ""; look(); });
        call(["orca"], r => page.orca = r.ok === true);
    }
    function look() {
        for (const p of page.network) {
            const id = p.id;
            call(["state", id, "--camera"], r => { const n = Object.assign({}, page.live); n[id] = r; page.live = n; });
        }
    }
    function after(r) { page.said = r.ok ? "" : (r.error || "That didn't work."); readAll(); }
    function temp(c) { return (c === null || c === undefined) ? "—" : Math.round(c * 9 / 5 + 32) + " °F (" + Math.round(c) + " °C)"; }
    function dur(s) {
        if (s === null || s === undefined) return "—";
        if (s < 60) return "less than a minute";
        let h = Math.floor(s / 3600), m = Math.floor((s % 3600 + 30) / 60);
        if (m === 60) { h += 1; m = 0; }
        return h === 0 ? m + " min" : m === 0 ? h + " h" : h + " h " + m + " min";
    }
    function busy(s) { return !!s && ["printing", "paused", "heating"].indexOf(s.state) >= 0; }
    function line(s) {
        if (!s) return "Looking at it…";
        if (s.ok !== true) return s.error || "Couldn't read the printer.";
        if (busy(s)) {
            let t = s.stateText + " " + (s.progress === null || s.progress === undefined ? "—" : Math.round(s.progress)) + "%";
            if (s.layers) t += " · layer " + s.layer + " of " + s.layers;
            if (s.left !== null && s.left !== undefined) t += " · " + dur(s.left) + " left";
            return t;
        }
        return s.stateText + " · nozzle " + temp(s.nozzle) + " · bed " + temp(s.bed);
    }
    function ago(s) { if (!s || !s.checkedAt) return ""; const m = Math.floor((Date.now() - s.checkedAt) / 60000); return m < 1 ? "checked just now" : "checked " + m + " min ago"; }
    function control(id, what) { page.confirm = ""; call(["control", id, what], r => { if (r.ok && r.state) { const n = Object.assign({}, page.live); n[id] = r.state; page.live = n; page.said = r.took === false ? "The printer got it but hasn't changed yet: it shows what it's doing now." : ""; } else page.said = r.error || "That didn't work."; }); }
    function block(p) {
        const b = { format: 1, id: ("printer-" + p.id).replace(/[^a-z0-9-]/g, "").slice(0, 40), name: (p.name || "3D printer").slice(0, 40) + " camera",
                    asked: "My 3D printer's camera and how far the print is", by: "Settings › 3D printers", reach: { kind: "printer", value: p.id, what: "your 3D printer" },
                    shows: { title: "{file} · {progress}%", lines: ["{stateText} · layer {layer} of {layers}", "{leftText} left"], progress: "progress", picture: "camera", chip: "Live · " + (p.name || "").slice(0, 40) }, every: 10 };
        // Mantel's own hearth-layout first (it knows printer blocks), as ScreenLayout.layoutCmd finds it
        blocker.command = ["sh", "-c", 'l="$1/../bin/hearth-layout"; [ -x "$l" ] || l=hearth-layout; "$l" keep-block "$2" && "$l" block-allow "$3" always', "sh", Quickshell.shellDir, JSON.stringify(b), b.id];
        blocker.name = p.name || "printer";
        blocker.running = true;
    }

    Component.onCompleted: readAll()
    Timer { interval: 10000; repeat: true; running: page.visible && page.network.length > 0 && Date.now() < page.liveUntil; onTriggered: { if (Date.now() > page.liveUntil) running = false; else page.look(); } }

    Component {
        id: callComp
        Process {
            id: p
            property var cb: null
            property string input: ""
            property bool finished: false
            stdinEnabled: input !== ""
            stdout: SplitParser {
                onRead: l => {
                    if (p.finished || !l.startsWith("{")) return;
                    let r = null;
                    try { r = JSON.parse(l); } catch (e) { return; }
                    p.finished = true;
                    if (p.cb) p.cb(r);
                }
            }
            onStarted: { if (p.input !== "") { p.write(p.input); p.input = ""; } }   // the check code: sent, then stdin closes
            onExited: { if (!p.finished && p.cb) p.cb({ ok: false, error: "Hearth's printer helper stopped. Is python3 on this PC?" }); p.destroy(); }
        }
    }
    Process { id: blocker; property string name: ""; stderr: StdioCollector { onStreamFinished: if (text.trim() !== "") page.said = "The block couldn't be made: " + text.trim(); }
              onExited: (code) => { if (code === 0) page.said = "A Live block for the " + blocker.name + " is in your blocks: add it with Edit layout or Describe it."; } }
    Process { id: getOrca; command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-store-app --page flatpak:com.orcaslicer.OrcaSlicer"] }

    SetRow { visible: page.list === null; icon: "grid"; title: "Looking at your printers…" }

    ColumnLayout {
        visible: page.list !== null
        Layout.fillWidth: true
        spacing: 6

        SetHeader { text: "Your printers" }
        SetRow { visible: !(page.list && page.list.printers && page.list.printers.length > 0); Layout.fillWidth: true; icon: "grid"; title: "No printers yet"; sub: "Add yours below: Find looks for a Flashforge 5M on your network, and any other make is added by typing its name" }
        Repeater {
            model: page.list && page.list.printers ? page.list.printers : []
            delegate: ColumnLayout {
                id: card
                required property var modelData
                readonly property bool net: modelData.kind === "flashforge-5m"
                readonly property var s: page.live[modelData.id]
                readonly property bool ok: !!s && s.ok === true
                readonly property bool isDefault: page.list.default === modelData.id
                Layout.fillWidth: true
                spacing: 6

                SetRow {
                    visible: page.renaming !== card.modelData.id
                    Layout.fillWidth: true
                    icon: "grid"; title: card.modelData.name; trailing: 110
                    sub: card.net ? (card.modelData.model || "Adventurer 5M") + " · " + card.modelData.ip + " · serial " + card.modelData.serial : "Hearth Forge saves an STL for it; Hearth CAD prints it"
                    SetButton { anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } ghost: true; text: "Rename"; onActivated: page.renaming = card.modelData.id }
                }
                SetField {
                    visible: page.renaming === card.modelData.id
                    placeholder: "Its name (Enter saves, Esc keeps it)"
                    text: card.modelData.name
                    onSubmitted: t => { page.renaming = ""; page.call(["rename", card.modelData.id, t], page.after); }
                }
                SetRow {
                    Layout.fillWidth: true
                    icon: "info"; danger: card.net && !!card.s && !card.ok
                    title: !card.net ? "Right now" : (card.s && !card.ok ? "Can't reach it right now" : "Right now")
                    sub: card.net ? page.line(card.s) : "Hearth can't see this printer's state: it prints from Hearth CAD's STL"
                    value: card.ok ? page.ago(card.s) : ""
                    trailing: card.net && card.s && !card.ok ? 120 : 0
                    SetButton { visible: card.net && !!card.s && !card.ok; anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } text: "Try again"; onActivated: { page.liveUntil = Date.now() + 300000; page.readAll(); } }
                }
                SetRow { visible: card.ok && !!card.s.file; Layout.fillWidth: true; icon: "doc"; title: "File"; sub: card.ok ? card.s.file || "" : "" }
                SetRow { visible: card.ok; Layout.fillWidth: true; icon: "info"; title: "Nozzle"; sub: card.ok ? page.temp(card.s.nozzle) + " · aiming for " + page.temp(card.s.nozzleTarget) : "" }
                SetRow { visible: card.ok; Layout.fillWidth: true; icon: "info"; title: "Bed"; sub: card.ok ? page.temp(card.s.bed) + " · aiming for " + page.temp(card.s.bedTarget) : "" }
                Image {
                    visible: card.ok && !!card.s.cameraFile
                    Layout.preferredWidth: 360; Layout.preferredHeight: 202
                    source: card.ok && card.s.cameraFile ? "file://" + card.s.cameraFile + "?t=" + card.s.checkedAt : ""
                    fillMode: Image.PreserveAspectFit; asynchronous: true; cache: false
                }
                SetRow { visible: card.ok && !card.s.cameraFile; Layout.fillWidth: true; icon: "info"; title: "Camera"; sub: card.ok && card.s.camera ? "It didn't send a picture this time" : "None fitted (the 5M comes without one)" }
                SetRow {
                    visible: card.ok
                    Layout.fillWidth: true
                    icon: "list"; title: "The print"; trailing: page.confirm === card.modelData.id + ":cancel" ? 560 : 330
                    sub: page.confirm === card.modelData.id + ":cancel" ? "Cancel this print? It can't be picked up again." : page.busy(card.s) ? "Pause, resume or cancel what it's printing" : "Pause and Cancel work while it prints"
                    Row {
                        anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                        spacing: 6
                        SetButton { ghost: true; text: card.ok && card.s.state === "paused" ? "Resume" : "Pause"; enabled: page.busy(card.s); onActivated: page.control(card.modelData.id, card.s.state === "paused" ? "resume" : "pause") }
                        SetButton { visible: page.confirm === card.modelData.id + ":cancel"; ghost: true; text: "Keep printing"; onActivated: page.confirm = "" }
                        SetButton { text: page.confirm === card.modelData.id + ":cancel" ? "Cancel the print" : "Cancel print…"; enabled: page.busy(card.s); onActivated: { if (page.confirm === card.modelData.id + ":cancel") page.control(card.modelData.id, "cancel"); else page.confirm = card.modelData.id + ":cancel"; } }
                        SetButton { ghost: true; text: card.ok && card.s.light ? "Light off" : "Light on"; onActivated: page.control(card.modelData.id, card.s.light ? "light-off" : "light-on") }
                    }
                }
                SetRow {
                    visible: card.net
                    Layout.fillWidth: true
                    icon: "grid"; title: "On your desktop"; sub: "A Live block with its camera and how far the print is"; trailing: 180
                    SetButton { anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } ghost: true; text: "Make a Live block"; enabled: !blocker.running; onActivated: page.block(card.modelData) }
                }
                SetRow {
                    Layout.fillWidth: true
                    icon: "check"; title: card.isDefault ? "Your default printer" : "Default printer"; sub: card.isDefault ? "Hearth Forge offers it first" : "Hearth Forge offers the default first"
                    trailing: card.isDefault ? 0 : 200
                    SetButton { visible: !card.isDefault; anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } ghost: true; text: "Make it the default"; onActivated: page.call(["default", card.modelData.id], page.after) }
                }
                SetRow {
                    Layout.fillWidth: true
                    icon: "trash"; title: "Remove this printer"; sub: card.net ? "Its check code is cleared from this PC too" : "Hearth Forge stops offering it"
                    trailing: page.confirm === card.modelData.id + ":remove" ? 230 : 120
                    Row {
                        anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                        spacing: 6
                        SetButton { visible: page.confirm === card.modelData.id + ":remove"; ghost: true; text: "Keep it"; onActivated: page.confirm = "" }
                        SetButton { text: page.confirm === card.modelData.id + ":remove" ? "Remove it" : "Remove…"; onActivated: { if (page.confirm === card.modelData.id + ":remove") { page.confirm = ""; page.call(["remove", card.modelData.id], page.after); } else page.confirm = card.modelData.id + ":remove"; } }
                    }
                }
            }
        }
        SetRow {
            visible: page.network.length > 0 && Date.now() > page.liveUntil
            Layout.fillWidth: true
            icon: "sync"; title: "Not watching now"; sub: "It watched for 5 minutes. Look again to see what they're doing now"; trailing: 140
            SetButton { anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } text: "Look again"; onActivated: { page.liveUntil = Date.now() + 300000; page.readAll(); } }
        }

        SetHeader { text: "Add a printer" }
        SetRow { Layout.fillWidth: true; icon: "info"; title: "On the printer's screen first"; sub: "Settings › Network › turn on LAN-only mode. Its address, serial number and check code are on that same page." }
        SetRow {
            Layout.fillWidth: true
            icon: "grid"; title: "Find printers on this network"; sub: page.finding ? "Looking for 3 seconds…" : "Flashforge Adventurer 5M and 5M Pro"; trailing: 280
            Row {
                anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter }
                spacing: 6
                SetButton { primary: true; text: "Find"; enabled: !page.finding; onActivated: { page.finding = true; page.found = null; page.call(["find", "--wait", "3"], r => { page.finding = false; page.found = r; }); } }
                SetButton { ghost: true; text: "Add by address"; onActivated: { ipF.text = ""; snF.text = ""; page.adding = true; } }
            }
        }
        SetRow { Layout.fillWidth: true; icon: "grid"; title: "Another make"; sub: "Hearth Forge saves an STL for it, to print from Hearth CAD or your own slicer. Type its name, then Enter" }
        SetField { id: otherF; placeholder: "Its name"; onSubmitted: t => page.call(["add-other", t], r => { if (r.ok) otherF.text = ""; page.after(r); }) }
        SetRow {
            visible: !!page.found && (page.found.ok !== true || page.found.found.length === 0)
            Layout.fillWidth: true
            icon: "info"; title: page.found && page.found.ok !== true ? "Couldn't look" : "None answered"
            sub: page.found && page.found.ok !== true ? page.found.error || "" : "Is it on, on the same Wi-Fi, and in LAN-only mode? You can also add it by its address."
        }
        Repeater {
            model: page.found && page.found.found ? page.found.found : []
            delegate: SetRow {
                required property var modelData
                Layout.fillWidth: true
                icon: "grid"; title: modelData.name; sub: (modelData.model || "") + " · " + modelData.ip + " · serial " + (modelData.serial || "—")
                value: modelData.added ? "Already yours" : modelData.canPair ? "" : "Hearth can't pair this model yet"
                trailing: modelData.added || !modelData.canPair ? 0 : 90
                SetButton { visible: !modelData.added && modelData.canPair; anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } primary: true; text: "Add"; onActivated: { ipF.text = modelData.ip; snF.text = modelData.serial; page.adding = true; } }
            }
        }
        ColumnLayout {
            visible: page.adding
            Layout.fillWidth: true
            spacing: 6
            SetRow { Layout.fillWidth: true; icon: "globe"; title: "Address"; sub: "Settings › Network on the printer: four numbers like 192.168.1.50" }
            SetField { id: ipF; placeholder: "192.168.1.50" }
            SetRow { Layout.fillWidth: true; icon: "info"; title: "Serial number"; sub: "Settings › Network on the printer" }
            SetField { id: snF; placeholder: "SN…" }
            SetRow { Layout.fillWidth: true; icon: "grid"; title: "Name"; sub: "What Hearth calls it (it can be changed)" }
            SetField { id: nameF; placeholder: "Flashforge Adventurer 5M" }
            SetRow { Layout.fillWidth: true; icon: "shield"; title: "Check code"; sub: "Settings › Network on the printer. Kept in this PC's password store, never in a file" }
            SetField { id: codeF; placeholder: ""; secret: true; onSubmitted: pairBtn.activated() }
            Row {
                spacing: 6
                SetButton {
                    id: pairBtn
                    primary: true; text: page.pairing ? "Checking with the printer…" : "Pair"
                    enabled: !page.pairing && ipF.text.trim() !== "" && snF.text.trim() !== "" && codeF.text.trim() !== ""
                    onActivated: {
                        if (!enabled) return;
                        page.pairing = true; page.said = "";
                        page.call(["pair", "--ip", ipF.text, "--serial", snF.text, "--name", nameF.text], r => {
                            page.pairing = false;
                            if (r.ok) { page.adding = false; page.found = null; codeF.text = ""; page.said = ""; page.readAll(); }
                            else page.said = r.error || "It couldn't be added.";
                        }, codeF.text);
                    }
                }
                SetButton { ghost: true; text: "Cancel"; onActivated: { page.adding = false; codeF.text = ""; } }
            }
        }

        SetHeader { text: "Slicing for your printers" }
        SetRow {
            Layout.fillWidth: true
            icon: page.orca === false ? "store" : "check"
            title: page.orca === false ? "OrcaSlicer isn't on this PC" : "OrcaSlicer"
            sub: page.orca === null ? "Looking for it…" : page.orca ? "On this PC: Hearth Forge slices with it and the printer's own profiles" : "It's free in the Hearth Store. Hearth Forge needs it to print on a network printer"
            trailing: page.orca === false ? 100 : 0
            SetButton { visible: page.orca === false; anchors { right: parent.right; rightMargin: SetStyle.pad; verticalCenter: parent.verticalCenter } primary: true; text: "Get it"; onActivated: if (!getOrca.running) getOrca.running = true }
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "list"; title: "Filament"; sub: "OrcaSlicer's own profile for it"
            options: (page.list && page.list.filaments ? page.list.filaments : []).map(f => ({ value: f, label: f.replace("Flashforge ", "") }))
            current: page.list ? page.list.filament : ""
            onChosen: x => page.call(["set", "filament", x], page.after)
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "grid"; title: "Layers"; sub: "Finer looks smoother and takes longer"
            options: (page.list && page.list.qualities ? page.list.qualities : []).map(q => ({ value: q, label: q.replace("mm", " mm") }))
            current: page.list ? page.list.quality : ""
            onChosen: x => page.call(["set", "quality", x], page.after)
        }
        SetSwitch {
            Layout.fillWidth: true
            icon: "check"; title: "Level the bed before each print"; sub: "Adds a few minutes at the start"
            checked: !!page.list && page.list.levelFirst === true
            onToggled: on => page.call(["set", "levelFirst", on ? "true" : "false"], page.after)
        }
        SetRow { visible: page.said !== ""; Layout.fillWidth: true; icon: "info"; title: "Couldn't do that"; sub: page.said; danger: true }
    }
}
