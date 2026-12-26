// Hearth Settings › Personalization › Desktop layout, the same page as the Settings app's (pers/layout.rs; the owner,
// Dec 22, 2026: it "needs to be updated and changed as well", everything under the new Blocks): Edit with Blocks (each
// place opens its editor on the desktop itself), the ready-made layouts with their pictures and yours, The bars (the main
// one and extra panels: edge, style, height, hiding), The whole desktop (app menu, dock, window buttons), Describe it…,
// Share…, Open a layout file…, Back to (the layout), Save as my own…. Your look's colours stay as they are.
// Every change is put in place at once through hearth-layout (hosts/hearth-layout: checked first, Mantel's own
// settings files merged, atomic, .bak; red flag 9), with Undo; Mantel follows its files live. Nothing is written by
// opening this page.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Desktop layout"

    property var all: []            // hearth-layout list --json
    property var draft: null        // the layout being changed (a copy of the one in use)
    property string baseId: ""      // the ready-made (or your) layout it's a copy of
    property string sel: "main"     // the selected bar: "main" or "p<n>"
    property string msg: ""
    property bool msgBad: false
    property bool naming: false

    // ---- running hearth-layout (its answer, its complaint, how it ended)
    Component {
        id: runComp
        Process {
            id: rp
            property var cb: null
            property int left: 3
            property string out: ""
            property string err: ""
            property int code: 0
            function step() { if (--left === 0) { const f = cb; cb = null; if (f) f(out, err, code); Qt.callLater(() => rp.destroy()); } }
            stdout: StdioCollector { onStreamFinished: { rp.out = text; rp.step(); } }
            stderr: StdioCollector { onStreamFinished: { rp.err = text; rp.step(); } }
            onExited: c => { rp.code = c; rp.step(); }
        }
    }
    // (hearth-layout: the Store's copy next to this Mantel, else the built-in one)
    function run(argv, cb) { if (argv[0] === "hearth-layout") argv = ScreenLayout.layoutCmd(argv.slice(1)); const p = runComp.createObject(page, { command: argv, cb: cb || null }); if (p) p.running = true; }

    function copy(o) { return JSON.parse(JSON.stringify(o)); }
    function load(keepDraft) {
        run(["hearth-layout", "list", "--json"], (out, err, code) => {
            let l = [];
            try { l = JSON.parse(out); } catch (e) { l = []; }
            page.all = l;
            if (keepDraft && page.draft) return;
            const inUse = l.find(x => x.inUse) || l.find(x => page.draft && x.id === page.draft.id);
            if (inUse) { page.baseId = inUse.id.replace(/-mine$/, ""); page.draft = copy(inUse.layout); }
            else run(["hearth-layout", "now"], o => {
                try { page.draft = JSON.parse(o); page.baseId = ""; }
                catch (e) { page.msg = "Your layouts can't be read: Hearth's layout part is missing. Get it again in the Hearth Store."; page.msgBad = true; }
            });
        });
    }
    Component.onCompleted: load(false)

    // ---- changes: the copy is put in place a moment after the last one (a few quick ones go together)
    Timer { id: commitLater; interval: 350; onTriggered: page.commit() }
    function change(fn) {
        const d = copy(draft);
        fn(d);
        if (!/-mine$/.test(d.id) && d.id !== "mine") { d.id = (d.id || "layout") + "-mine"; d.name = (baseName() || d.name) + " (your copy)"; }
        draft = d;
        commitLater.restart();
    }
    function commit() {
        run(["hearth-layout", "apply-json", JSON.stringify(draft)], (out, err, code) => {
            if (code === 0) { page.msg = ""; page.msgBad = false; load(true); }
            else { page.msg = (err || out).trim() || "That change couldn't be made"; page.msgBad = true; }
        });
    }
    function use(id) {
        run(["hearth-layout", "apply", id], (out, err, code) => {
            if (code === 0) { page.msg = ""; page.draft = null; load(false); }
            else { page.msg = (err || out).trim(); page.msgBad = true; }
        });
    }
    function startEmpty() {
        draft = { format: 1, id: "empty-mine", name: "My own layout", desktop: { barLayout: "one", barEdge: "bottom", dockFloat: "off", barStyle: "bar" },
                  bar: { start: ["menu"], centre: [], end: [], hidden: hiddenAllBut(["menu"]) }, panels: [] };
        baseId = "";
        commit();
    }
    function hiddenAllBut(keep) { return blockIds.filter(b => keep.indexOf(b) < 0); }
    function baseName() { const b = all.find(x => x.id === baseId); return b ? b.name : ""; }

    // what a bar started from empty leaves out (hosts/hearth-layout blocks.rs bar_items)
    readonly property var blockIds: ["search", "desktops", "activity", "window", "jobs", "tray", "background", "privacy", "printers", "disks", "discord",
        "keyboard", "layout", "network", "bluetooth", "volume", "battery", "notifications"]

    // ---- the bars
    readonly property var d: draft && draft.desktop ? draft.desktop : ({})
    readonly property string mainEdge: d.barLayout === "one" || d.barLayout === "liquid" ? (d.barEdge || "bottom") : "top"
    readonly property bool dockOn: d.dockFloat !== "off" && d.dockFloat !== "none" && !(d.barLayout === "liquid" && !d.dockFloat)
    readonly property var panels: draft && draft.panels ? draft.panels : []
    function addPanel(edge) {
        change(dd => { dd.panels = dd.panels || []; dd.panels.push({ edge: edge, items: ["menu", "windows", "spacer", "clock"], size: 44, autoHide: false }); });
        sel = "p" + (panels.length);
    }
    function removePanel(i) { change(dd => dd.panels.splice(i, 1)); sel = "main"; }
    readonly property var freeEdges: ["top", "left", "right", "bottom"].filter(e => e !== mainEdge && !(e === "bottom" && dockOn) && !panels.some(p => p.edge === e))

    function atEdge(e) { return ({ top: "at the top", left: "on the left", right: "on the right" })[e] || "at the bottom"; }
    // Each place Blocks edits: a press opens the editor there, on the desktop itself
    readonly property var places: [
        { icon: "desktops", t: "Your desktop", s: "The blocks in the room you're in", open: ["blocks", "editSurf", "desktop"] },
        { icon: "menu", t: "Bar and dock", s: "What's in the bar, where it is, how big", open: ["bardock", "open"] },
        { icon: "bell", t: "Today", s: "The sheet with your notifications", open: ["blocks", "editSurf", "today"] },
        { icon: "gear", t: "Quick settings", s: "Its switches and sliders", open: ["quick", "edit"] },
        { icon: "lock", t: "Lock screen", s: "What shows while it's locked", open: ["blocks", "editSurf", "lock"] }
    ]
    function edit(what) { Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call"].concat(what)); }

    // ---- the page
    Item {
        Layout.fillWidth: true
        implicitHeight: body.implicitHeight
        ColumnLayout {
            id: body
            width: parent.width
            spacing: 14

            // heading, line and the four buttons
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Text {
                    Layout.fillWidth: true
                    text: "Where the bars, the dock, the app menu and the window buttons go. Your look's colours stay as they are."
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.WordWrap
                }
                SetButton { icon: "share"; text: "Share…"; onActivated: page.share() }
                SetButton { text: "Open a layout file…"; onActivated: openFile.running = true }
                SetButton { visible: page.baseId !== "" && !!page.draft && /-mine$/.test(page.draft.id); text: "Back to " + page.baseName(); onActivated: page.use(page.baseId) }
                SetButton { icon: "sparkle"; text: "Describe it…"; onActivated: Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "describe", "open", "bar"]) }
                SetButton { primary: true; text: "Save as my own…"; onActivated: { page.naming = true; nameField.forceActiveFocus(); } }
            }
            RowLayout {
                visible: page.naming
                Layout.fillWidth: true
                SetField { id: nameField; Layout.fillWidth: true; placeholder: "A name for this layout"; onSubmitted: t => page.saveAs(t) }
                SetButton { primary: true; text: "Save"; onActivated: page.saveAs(nameField.text) }
                SetButton { ghost: true; text: "Cancel"; onActivated: page.naming = false }
            }
            Text {
                visible: page.msg !== ""
                Layout.fillWidth: true
                text: page.msg
                color: page.msgBad ? Theme.red || "#e5534b" : Theme.text; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
            }

            SetHeader { text: "Edit with Blocks" }
            Flow {
                Layout.fillWidth: true
                spacing: 12
                Repeater {
                    model: page.places
                    Rectangle {
                        id: pc
                        required property var modelData
                        width: 330; height: 66; radius: Theme.r(12)
                        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.7)
                        border.width: activeFocus ? 2 : 1
                        border.color: activeFocus || pcArea.containsMouse ? Theme.accent : Theme.line
                        activeFocusOnTab: true
                        function go() { page.edit(modelData.open); }
                        Keys.onReturnPressed: go()
                        Keys.onSpacePressed: go()
                        Icon { id: pcIcon; anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter } name: pc.modelData.icon; size: 22; color: Theme.accent }
                        Column {
                            anchors { left: pcIcon.right; leftMargin: 13; right: pcEdit.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                            spacing: 2
                            Text { width: parent.width; elide: Text.ElideRight; text: pc.modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                            Text { width: parent.width; elide: Text.ElideRight; text: pc.modelData.s; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        Text { id: pcEdit; anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } text: "Edit"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 13 }
                        MouseArea { id: pcArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pc.go() }
                    }
                }
            }
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "Hearth's apps are edited the same way: right-click any part of one and pick Edit layout."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }

            // the ready-made layouts and yours, with their pictures
            SetHeader { text: "Layouts to start from" }
            Flow {
                Layout.fillWidth: true
                spacing: 14
                Repeater {
                    model: page.all
                    Column {
                        id: lc
                        required property var modelData
                        readonly property bool on: modelData.inUse || (page.draft && page.draft.id === modelData.id + "-mine")
                        spacing: 8
                        Rectangle {
                            width: 176; height: 102; radius: Theme.r(10)
                            color: "transparent"
                            border.width: lc.on ? 2 : 1
                            border.color: lc.on ? Theme.accent : lcArea.containsMouse ? Theme.muted : Theme.line
                            LayoutMini { anchors { fill: parent; margins: 3 } lay: lc.modelData.layout }
                            MouseArea { id: lcArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: page.use(lc.modelData.id) }
                        }
                        Text {
                            text: lc.modelData.name + (lc.on ? (page.draft && /-mine$/.test(page.draft.id) && !lc.modelData.inUse ? " · your copy" : " · in use") : "") + (lc.modelData.mine ? " (yours)" : "")
                            color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: lc.on ? Font.DemiBold : Font.Normal
                            width: 176; elide: Text.ElideRight
                        }
                    }
                }
                Column {
                    spacing: 8
                    Rectangle {
                        width: 176; height: 102; radius: Theme.r(10); color: "transparent"
                        border.color: emptyArea.containsMouse ? Theme.accent : Theme.line
                        Text { anchors.centerIn: parent; text: "+"; color: Theme.muted; font.pixelSize: 30 }
                        MouseArea { id: emptyArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: page.startEmpty() }
                        Canvas {   // dashed edge
                            anchors.fill: parent
                            onPaint: { const c = getContext("2d"); c.reset(); c.setLineDash([5, 4]); c.strokeStyle = Theme.line; c.lineWidth = 1.5; c.strokeRect(1, 1, width - 2, height - 2); }
                        }
                    }
                    Text { text: "Start from empty"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                }
            }

            // the main bar and the extra panels: which one, a new one on a free edge, then its settings
            SetHeader { text: "The bars" }
            Flow {
                Layout.fillWidth: true
                spacing: 10
                SetButton { text: "The main bar"; primary: page.sel === "main"; onActivated: page.sel = "main" }
                Repeater {
                    model: page.panels
                    SetButton { required property var modelData; required property int index; text: "Panel " + page.atEdge(modelData.edge); primary: page.sel === "p" + index; onActivated: page.sel = "p" + index }
                }
                Repeater {
                    model: page.panels.length < 4 ? page.freeEdges : []
                    SetButton { required property string modelData; ghost: true; icon: "plus"; text: "Panel " + page.atEdge(modelData); onActivated: page.addPanel(modelData) }
                }
            }
            Card {
                id: thisPanel
                title: page.sel === "main" ? "The main bar" : "This panel"
                readonly property var p: page.sel === "main" ? null : page.panels[parseInt(page.sel.slice(1))]
                SetChoice {
                    inset: true; title: "Edge"
                    options: ["top", "bottom", "left", "right"].map(e => ({ value: e, label: e.charAt(0).toUpperCase() + e.slice(1) }))
                    current: thisPanel.p ? thisPanel.p.edge : page.mainEdge
                    onChosen: v => {
                        if (page.sel === "main") page.change(dd => { dd.desktop = dd.desktop || {}; if (dd.desktop.barLayout === "liquid" && v === "bottom") return; dd.desktop.barLayout = "one"; dd.desktop.barEdge = v; });
                        else { const i = parseInt(page.sel.slice(1)); page.change(dd => dd.panels[i].edge = v); }
                    }
                }
                SetChoice {
                    inset: true; title: "Style"
                    options: [{ value: "", label: "Full width" }, { value: "floating", label: "Floating" }, { value: "centred", label: "Centred", disabled: page.sel === "main" }]
                    current: thisPanel.p ? (thisPanel.p.style || "") : (page.d.barStyle === "floating" ? "floating" : "")
                    onChosen: v => {
                        if (page.sel === "main") page.change(dd => { dd.desktop = dd.desktop || {}; dd.desktop.barStyle = v === "" ? "bar" : v; });
                        else { const i = parseInt(page.sel.slice(1)); page.change(dd => dd.panels[i].style = v); }
                    }
                }
                SetSlider {
                    inset: true; title: "Height"
                    visible: page.sel !== "main"
                    value: thisPanel.p ? (thisPanel.p.size - 28) / 68 : 0.3
                    valueText: (thisPanel.p ? thisPanel.p.size : 44) + " px"
                    step: 1 / 68
                    onMoved: v => { const i = parseInt(page.sel.slice(1)); const s = Math.round(28 + v * 68); page.change(dd => dd.panels[i].size = s); }
                }
                Text { visible: page.sel === "main"; Layout.leftMargin: 16; text: "Its size: Bar and dock › Bar size."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                SetSwitch {
                    inset: true; title: "Hide until the pointer touches the edge"
                    checked: thisPanel.p ? !!thisPanel.p.autoHide : page.d.dockMode === "autohide"
                    onToggled: on => {
                        if (page.sel === "main") page.change(dd => { dd.desktop = dd.desktop || {}; dd.desktop.dockMode = on ? "autohide" : ""; });
                        else { const i = parseInt(page.sel.slice(1)); page.change(dd => dd.panels[i].autoHide = on); }
                    }
                }
                SetButton { visible: page.sel !== "main"; ghost: true; icon: "trash"; text: "Remove this panel"; onActivated: page.removePanel(parseInt(page.sel.slice(1))) }
            }
            Card {
                title: "The whole desktop"
                SetDropdown {
                    inset: true; title: "App menu"; boxWidth: 170
                    options: [{ value: "", label: "Hearth" }, { value: "start", label: "Start menu" }, { value: "centred", label: "Centred" }, { value: "tiles", label: "Tiles" }, { value: "classic", label: "Classic" }, { value: "kickoff", label: "Categories" }, { value: "spot", label: "Search" }, { value: "appgrid", label: "App grid" }]
                    current: page.d.appMenu || ""
                    onChosen: v => page.change(dd => { dd.desktop = dd.desktop || {}; dd.desktop.appMenu = v; })
                }
                SetChoice {
                    inset: true; title: "Dock"
                    options: [{ value: "none", label: "None" }, { value: "floating", label: "Floating" }, { value: "hide", label: "Hide" }]
                    current: !page.dockOn ? "none" : page.d.dockMode === "autohide" ? "hide" : "floating"
                    onChosen: v => page.change(dd => {
                        dd.desktop = dd.desktop || {};
                        if (v === "none" && dd.desktop.barLayout === "liquid") dd.desktop.dockFloat = "";
                        else if (v === "none") { dd.desktop.barLayout = "one"; dd.desktop.barEdge = dd.desktop.barEdge || "bottom"; dd.desktop.dockFloat = "off"; }
                        else { dd.desktop.dockFloat = "on"; dd.desktop.dockMode = v === "hide" ? "autohide" : ""; }
                    })
                }
                SetChoice {
                    inset: true; title: "Window buttons"
                    readonly property var wb: page.draft && page.draft.windowButtons ? page.draft.windowButtons : { side: "right", buttons: ["iconify", "max", "close"] }
                    options: [{ value: "left", label: "Left" }, { value: "right", label: "Right" }]
                    current: wb.side
                    onChosen: v => page.change(dd => { const w = dd.windowButtons || { side: "right", buttons: ["iconify", "max", "close"] }; w.side = v; w.buttons = v === "left" && w.buttons.length === 3 ? ["close", "iconify", "max"] : w.buttons.length === 3 ? ["iconify", "max", "close"] : ["close"]; dd.windowButtons = w; })
                }
                SetChoice {
                    inset: true; title: " "
                    readonly property var wb: page.draft && page.draft.windowButtons ? page.draft.windowButtons : { side: "right", buttons: ["iconify", "max", "close"] }
                    options: [{ value: "close", label: "Close" }, { value: "all", label: "All three" }]
                    current: wb.buttons.length === 1 ? "close" : "all"
                    onChosen: v => page.change(dd => { const w = dd.windowButtons || { side: "right", buttons: [] }; w.buttons = v === "close" ? ["close"] : w.side === "left" ? ["close", "iconify", "max"] : ["iconify", "max", "close"]; dd.windowButtons = w; })
                }
                Text { Layout.leftMargin: 16; Layout.bottomMargin: 6; text: "Game Mode always stays in a panel, in every layout."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
    }

    component Card: Rectangle {
        property string title
        default property alias content: cc.data
        Layout.fillWidth: true
        implicitHeight: cc.implicitHeight + 24
        radius: Theme.r(12)
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.7)
        border.color: Theme.line
        ColumnLayout {
            id: cc
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
            spacing: 8
            Text { text: parent.parent.title; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold; Layout.leftMargin: 4 }
        }
    }

    // ---- Share…, Open a layout file…, Save as my own…
    function share() {
        const f = (Quickshell.env("HOME") || "") + "/Documents/" + (draft ? draft.id : "layout") + ".hearth-layout.json";
        run(["sh", "-c", 'mkdir -p "$(dirname "$1")" && printf %s "$2" > "$1.tmp" && mv "$1.tmp" "$1" && echo "$1"', "sh", f, JSON.stringify(draft, null, 2)], (out, err, code) => {
            page.msg = code === 0 ? "Saved to share: " + out.trim() + " (anyone with Hearth OS can open it here)" : "Couldn't save it: " + err.trim();
            page.msgBad = code !== 0;
            if (code === 0) Quickshell.execDetached(["xdg-open", (Quickshell.env("HOME") || "") + "/Documents"]);
        });
    }
    function saveAs(name) {
        if (String(name).trim() === "") return;
        run(["hearth-layout", "save", String(name)], (out, err, code) => {
            page.naming = false;
            page.msg = code === 0 ? "Saved with your layouts" : (err || out).trim();
            page.msgBad = code !== 0;
            if (code === 0) load(true);
        });
    }
    Process {
        id: openFile
        command: ["sh", "-c", "if command -v kdialog >/dev/null; then kdialog --title 'Open a layout file' --getopenfilename \"$HOME\" '*.json'; elif command -v zenity >/dev/null; then zenity --file-selection --title='Open a layout file' --filename=\"$HOME/\" --file-filter='Layouts | *.json'; else exit 3; fi"]
        stdout: StdioCollector { onStreamFinished: { const f = text.trim(); if (f !== "") page.use(f); } }
    }
}
