// Editing the bar and the dock (the Mantel overhaul, desk-09: docs/mockups/mantel-overhaul/desk-09-bardock.jpg,
// checklist docs/mockups/checklists/mantel-overhaul.md). One sheet of Liquid Glass over the desktop: "Bar and dock —
// drag items into the bar below, or out of it", Undo, Done; the four layouts drawn as pictures; Things for the bar as
// chips (the ones already in it dimmed) that you press or drag onto the real bar, which shows a − on each of its items
// meanwhile and where a dragged one will drop; Screens, Apps in this room, Size and feel, Hide it.
// Every change is saved at once, only that change (BarLayout.qml for the bar's items, Settings for the rest), and Undo
// takes back the last ones, Redo puts them on again, Put it all back is everything since it opened.
// Items and panels (the owner, Dec 22: everything under the one edit system; it replaces the older Edit desktop, Arrange
// the bar and its panels): every bar and panel with its items, and all about the one picked (BarItemsEdit.qml,
// BarDraft.qml). In the real bar too: press an item to pick it, drag it along to move it, out of the bar to take it out,
// right-click it for its menu; the panel picked has handles on the real screen, to drag it anywhere and size it.
// Opens from the block editor's Bar & dock tab, a right-click on the bar or a panel, Settings, or
//   quickshell ipc -p <shell> call bardock open | items | panels | close | state | add <id> | drag <id> | undo | redo
//     | pick <id> | tab <name> | look <id> <json> | pickBar <main or panel id> | barSet <json> | put <id> <x> <y> <w> <h>
// Loaded by shell.qml by file name: a problem here only loses the editor.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "widget-tools.js" as T
import "desktop-edit.js" as E

PanelWindow {
    id: root
    property bool shown: false
    visible: shown
    property string onScreen: ""          // the screen it's on, when it was moved to another
    screen: Quickshell.screens.find(s => s.name === onScreen) || MainScreen.screen
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-bardock-edit"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    // the real bar stays pressable (its − buttons): only the sheet and a dragged chip take the pointer
    // (and the handles of the panel that's picked)
    mask: Region { item: root.dragging !== "" || grip.held ? whole : sheet; Region { item: grip.visible ? grip : null } Region { item: addTop.visible ? addTop : null } Region { item: addBottom.visible ? addBottom : null } Region { item: addLeft.visible ? addLeft : null } Region { item: addRight.visible ? addRight : null } }
    Item { id: whole; anchors.fill: parent }

    // the KDE Plasma theme's own Edit Mode, at PANEL's settings (PlasmaEdit.qml, through Blocks.qml); false: here
    function plasma(panel) { return !shown && !!SettingsNav.blocks && SettingsNav.blocks.plasmaEdit("", "", panel) === true; }
    property string view: "layout"        // layout | items
    function open(v) {
        if (!shown) { undoList = []; redoList = []; draft.unpick(); sheet.moved = false; }
        view = v || "layout";
        shown = true; BarLayout.editing = true; BarLayout.editor = draft;
        keys.forceActiveFocus();
    }
    function openPanels(id) {
        open("items");
        const ids = Object.keys(draft.draft.panels).sort();
        const p = id && draft.draft.panels[id] ? id : ids[0] || "";
        if (p) draft.pickBar(p); else draft.unpick();
    }
    function close() { shown = false; BarLayout.editing = false; BarLayout.editor = null; dragging = ""; draft.popup = ""; onScreen = ""; }
    BarDraft {
        id: draft
        sw: root.width; sh: root.height
        screen: root.screen
        scrName: root.screen ? root.screen.name : ""
        setSetting: (k, v) => root.setS(k, v)
        onPicking: root.view = "items"
    }

    // ---- Undo and Redo: every change to the bar and the panels (BarLayout says what it was before, the − on the real
    // bar and Describe it included) and the settings changed here, newest last
    property var undoList: []
    property var redoList: []
    property bool undoing: false
    function remember(step) { undoList = undoList.concat([Object.assign({ g: together }, step)]).slice(-200); redoList = []; }
    Connections {
        target: BarLayout
        enabled: root.shown
        function onChangedFrom(before, run) {
            if (root.undoing) return;
            const last = root.undoList[root.undoList.length - 1];
            if (run && last && last.run === run && last.g === root.together && Date.now() - last.at < 1500) { last.at = Date.now(); return; }
            root.remember({ raw: before, run: run, at: Date.now() });
        }
    }
    function setS(k, v) {
        if (Settings[k] === v) return;
        remember({ key: k, value: Settings[k] });
        Settings[k] = v;
    }
    // changes made together (a layout, Describe it's answer) are one step of Undo
    property int together: 0
    property int lastTogether: 0
    function asOne(fn) { const mine = together === 0; if (mine) together = ++lastTogether; fn(); if (mine) together = 0; }
    function setMany(o) { asOne(() => { for (const k in o) setS(k, o[k]); }); }
    // one step taken back (or put on again); what it was goes on the other list
    function goBack(step) {
        let other = null;
        undoing = true;
        if (step.raw) {
            const now = {};
            for (const k in step.raw) now[k] = BarLayout.raw[k] === undefined ? null : BarLayout.raw[k];
            BarLayout.put(step.raw);
            other = { raw: now };
        } else if (step.room !== undefined) {
            const r = Activities.list.find(x => x.id === step.room);
            other = { room: step.room, windows: r ? r.windows : "" };
            Activities.setWindowsFrom(step.room, step.windows);
        } else { other = { key: step.key, value: Settings[step.key] }; Settings[step.key] = step.value; }
        undoing = false;
        return Object.assign(other, { g: step.g });
    }
    function undo() {
        if (!undoList.length) return;
        const g = undoList[undoList.length - 1].g || 0;
        do { const st = undoList[undoList.length - 1]; undoList = undoList.slice(0, -1); redoList = redoList.concat([goBack(st)]); }
        while (g > 0 && undoList.length && undoList[undoList.length - 1].g === g);
    }
    function redo() {
        if (!redoList.length) return;
        const g = redoList[redoList.length - 1].g || 0;
        do { const st = redoList[redoList.length - 1]; redoList = redoList.slice(0, -1); undoList = undoList.concat([goBack(st)]); }
        while (g > 0 && redoList.length && redoList[redoList.length - 1].g === g);
    }
    function putAllBack() { while (undoList.length) undo(); SettingsNav.toast("The bar is as it was. Redo is here"); }
    // Open windows from ▾ (a room's own, kept in activities.json), with Undo
    function setWindowsFrom(v) {
        const r = Activities.cur;
        if (!r || r.windows === v) return;
        remember({ room: r.id, windows: r.windows });
        Activities.setWindowsFrom(r.id, v);
    }
    // The TV ▾ (Screens): its own bar, bigger for the couch, or none
    readonly property var tvChoices: [{ v: "", t: "Its own bar" }, { v: "big", t: "Bigger, for the couch" }, { v: "none", t: "No bar" }]
    readonly property bool hasTv: Activities.tvScreens.length > 0

    // ---- the four layouts (Settings › Personalization › Bar and dock keeps the same keys)
    readonly property var layouts: [
        { id: "one", t: "One bar", s: "the bar and your apps together", set: { barLayout: "one", barEdge: "bottom", barStyle: "bar", dockFloat: "off" } },
        { id: "split", t: "Bar on top, dock below", s: "like a Mac", set: { barLayout: "split", barEdge: "", barStyle: "", dockFloat: "on" } },
        { id: "dock", t: "Dock only", s: "status lives in the dock", set: { barLayout: "one", barEdge: "bottom", barStyle: "floating", dockFloat: "off" } },
        { id: "liquid", t: "Liquid Glass", s: "one floating pill of glass", set: { barLayout: "liquid", barEdge: "", barStyle: "", dockFloat: "" } },
        { id: "side", t: "Down the side", s: "for wide screens", set: { barLayout: "one", barEdge: "left", barStyle: "", dockFloat: "off" } }
    ]
    // what's in use now, the look's own included (Theme: the bar's layout, edge and style as they're drawn)
    readonly property string layoutNow: Theme.liquid ? "liquid" : Theme.oneBar ? (Theme.barEdge === "left" || Theme.barEdge === "right" ? "side" : Theme.islandStyle === "floating" ? "dock" : "one") : "split"

    // ---- Things for the bar: an item's id, or always there (fixed), or your own
    readonly property var things: [
        { t: "Hearth", icon: "home", id: "menu" }, { t: "Room", icon: "couch", id: "activity" }, { t: "Search", icon: "search", id: "search" },
        { t: "Your apps", icon: "grid", fixed: true }, { t: "Windows", icon: "window", id: "taskview" }, { t: "Tray", icon: "grid", id: "tray" },
        { t: "Wi-Fi", icon: "wifi", id: "network" }, { t: "Sound", icon: "vol", id: "volume" }, { t: "Battery", icon: "batt", id: "battery" },
        { t: "Notifications", icon: "bell", id: "notifications" }, { t: "Clock", icon: "clock", fixed: true }, { t: "Weather", icon: "cloud", id: "weather" },
        { t: "Playing", icon: "play", id: "playing" }, { t: "CPU, GPU", icon: "cpu", id: "cpugpu" }, { t: "Game Mode", icon: "pad", fixed: true },
        { t: "Show desktop", icon: "desktops", id: "showdesktop" }, { t: "Space", icon: "dot", id: "space", many: true }, { t: "Your own…", icon: "sparkle", own: true }
    ]
    function inBar(th) {
        void BarLayout.layout;
        if (th.fixed) return true;
        if (th.many || th.own) return false;
        if (th.id === "activity") return true;                 // Rooms: the room you're in is always in the bar
        return BarLayout.shown(th.id);
    }
    function add(th, zone, at) {
        if (th.own) { sayBox.focusIt(); return; }
        if (inBar(th) && !th.fixed && draft.pickById(th.id)) return;   // in it already: how it looks and what it does
        if (inBar(th)) { SettingsNav.toast(th.fixed || th.id === "activity" ? th.t + " is always in the bar" : th.t + " is in the bar already: press its − to take it out"); return; }
        const id = th.many ? th.id + "#" + Date.now().toString(36).slice(-6) : th.id;
        BarLayout.editAdd(id, zone || "end", at === undefined ? 0 : at);
    }

    // ---- Describe it, here (SayBox.qml): what the bar has, and its changes put in place with the same Undo
    function sayOpen(t) { if (!shown) open(); if (t) say(t); else sayIt(); }
    function sayIt() { Qt.callLater(sayBox.focusIt); }
    function say(t) { sayBox.say(t); }
    readonly property var sayWords: ({ menu: ["hearth button", "app menu button", "start button"], activity: ["room", "room chip"], search: ["search", "search box", "search bar"], taskview: ["task view", "windows button"], tray: ["tray", "tray icons"],
        network: ["wi-fi", "wifi", "network"], volume: ["sound", "volume"], battery: ["battery"], notifications: ["notifications", "bell"], weather: ["weather"], playing: ["playing", "music", "what's playing", "now playing"],
        cpugpu: ["cpu", "gpu", "processor", "cpu temperature", "gpu temperature", "temperatures", "temperature"], showdesktop: ["show desktop"], space: ["space", "spacer", "gap"] })
    readonly property var sayChoices: [
        { id: "edge", name: "bar", words: ["bar", "taskbar", "panel"], values: [{ id: "top", words: ["top", "to the top"] }, { id: "bottom", words: ["bottom"] }, { id: "left", words: ["left", "left side", "down the left"] }, { id: "right", words: ["right", "right side", "down the right"] }] },
        { id: "size", name: "bar", words: ["bar", "taskbar"], values: [{ id: "small", words: ["smaller", "small", "thinner", "shorter", "thin"] }, { id: "medium", words: ["medium", "normal", "normal size"] }, { id: "large", words: ["bigger", "large", "larger", "taller", "thicker", "big"] }] },
        { id: "dock", name: "dock", words: ["dock"], values: [{ id: "hide", words: ["hide", "auto hide", "autohide", "hide itself"] }, { id: "show", words: ["show", "always show", "never hide"] }, { id: "off", words: ["remove", "no", "get rid of", "off", "turn off", "take away"] }, { id: "on", words: ["add", "turn on", "floating", "bring back"] }] },
        { id: "layout", name: "layout", words: ["layout", "bar"], values: [{ id: "liquid", words: ["liquid glass", "glass pill"] }, { id: "split", words: ["like a mac", "mac", "bar on top dock below"] }, { id: "one", words: ["one bar", "like windows", "windows"] }] },
        { id: "menu", name: "app menu", words: ["app menu", "start menu", "menu"], values: [{ id: "hearth", words: ["hearth"] }, { id: "centred", words: ["centered", "centred"] }, { id: "tiles", words: ["tiles"] }, { id: "start", words: ["full screen", "fullscreen", "start screen"] }, { id: "classic", words: ["classic"] }] }
    ]
    function sayContext() {
        const ids = things.filter(th => th.id && !th.fixed && th.id !== "activity");
        const at = id => ["start", "centre", "end"].find(z => (BarLayout.layout[z] || []).some(x => T.baseId(x) === id));
        return { what: "the bar and the dock", sizes: false, makes: false, choices: sayChoices,
                 kinds: ids.map(th => ({ id: th.id, name: th.t, words: sayWords[th.id] || [] })),
                 blocks: ids.filter(th => at(th.id)).map(th => ({ id: th.id, kind: th.id, name: th.t, at: at(th.id) === "centre" ? "middle" : at(th.id) })),
                 places: [{ id: "start", words: ["start", "left", "left side", "beginning"] }, { id: "middle", words: ["middle", "center", "centre"] }, { id: "end", words: ["end", "right", "right side", "by the clock", "next to the clock"] }] };
    }
    function applySay(list) {
        const did = [];
        for (const o of list) {
            if (o.op === "set") {
                if (o.choice === "edge") { setMany(Theme.oneBar ? { barEdge: o.value } : { barLayout: "one", barEdge: o.value }); did.push("The bar is at the " + o.value); }
                else if (o.choice === "size") { setS("barSize", { small: 40, medium: 0, large: 64 }[o.value]); did.push("The bar is " + o.value); }
                else if (o.choice === "dock") {
                    if (o.value === "hide") setS("dockMode", "autohide"); else if (o.value === "show") setS("dockMode", "shown"); else setS("dockFloat", o.value === "on" ? "on" : "off");
                    did.push({ hide: "The dock hides until you point at the edge", show: "The dock stays shown", off: "The dock is gone: your apps are in the bar", on: "The dock is back" }[o.value]);
                }
                else if (o.choice === "layout") { const l = layouts.find(x => x.id === o.value); if (l) { setMany(l.set); did.push(l.t); } }
                else if (o.choice === "menu") { setS("appMenu", o.value); did.push("The app menu is " + (o.value === "start" ? "full screen" : o.value)); }
                continue;
            }
            const th = things.find(x => x.id === o.block);
            if (!th) continue;
            const there = inBar(th) && !th.many, zone = { start: "start", middle: "centre", end: "end" }[o.where] || "";
            if (o.op === "remove") {
                if (!there) did.push(th.t + " isn't in the bar"); else if ((T.barItem(th.id) || {}).keep) did.push(th.t + " always stays"); else { BarLayout.editRemove(th.id); did.push(th.t + " taken out"); }
            } else if (there && !zone) did.push(th.t + " is in the bar already");
            else { BarLayout.editAdd(th.many ? th.id + "#" + Date.now().toString(36).slice(-6) : th.id, zone || "end", zone === "start" ? -1 : 0); did.push(th.t + (there ? " moved" : " added")); }
        }
        sayBox.did = did.length ? did.join(" · ") + ". Undo takes it back." : "Nothing needed changing.";
    }

    // ---- dragging a chip onto the real bar
    property string dragging: ""             // the chip's label while it's dragged
    property var dragThing: null
    property point dragAt: Qt.point(0, 0)
    readonly property bool barAtTop: DeskState.barEdge === "top" && !DeskState.classicBar
    readonly property int barBand: Math.max(64, barAtTop ? DeskState.topInset : DeskState.bottomInset) + 110   // the bar and just above it
    readonly property bool overBar: dragging !== "" && (barAtTop ? dragAt.y < barBand : dragAt.y > height - barBand)
    readonly property string dropZone: dragAt.x < width * 0.42 ? "start" : "end"
    readonly property string dropHint: dropZone === "start" ? "Drop it after the room" : "Drop it between the apps and the tray"
    function drop() {
        if (overBar && dragThing) add(dragThing, dropZone, dropZone === "start" ? -1 : 0);
        dragging = ""; dragThing = null;
    }

    Item {
        id: keys
        focus: true
        Keys.onPressed: e => {
            const ctrl = (e.modifiers & Qt.ControlModifier) !== 0;
            if (e.key === Qt.Key_Escape) { if (draft.popup !== "") draft.popup = ""; else if (draft.picked !== "") draft.unpick(); else root.close(); e.accepted = true; }
            else if (ctrl && e.key === Qt.Key_Z) { if (e.modifiers & Qt.ShiftModifier) root.redo(); else root.undo(); e.accepted = true; }
            else if (ctrl && e.key === Qt.Key_Y) { root.redo(); e.accepted = true; }
            else if (e.key === Qt.Key_Delete && draft.blk) { draft.takeOutBlock(draft.blk); e.accepted = true; }
            else if (e.key === Qt.Key_Delete && draft.barPicked !== "" && draft.barPicked !== "main") { draft.removePanel(draft.barPicked); e.accepted = true; }
            else if (draft.blk && (e.key === Qt.Key_Left || e.key === Qt.Key_Right)) { draft.step(draft.blk, e.key === Qt.Key_Left ? -1 : 1); e.accepted = true; }
        }
    }

    Item {
        id: sheet
        width: Math.min(root.width - 64, 1400)
        // as tall as there's room for with the real bar in sight (it's what you drag onto); more than that scrolls
        readonly property real most: root.height - DeskState.topInset - DeskState.bottomInset - (root.barAtTop ? 40 : 28)
        readonly property bool tight: root.height < 900
        height: Math.min(col.implicitHeight + 52, most)
        property bool moved: false                 // by its title: then it stays where you put it
        Binding on x { when: !sheet.moved; value: (root.width - sheet.width) / 2; restoreMode: Binding.RestoreNone }
        Binding on y { when: !sheet.moved; value: sheet.homeY; restoreMode: Binding.RestoreNone }
        readonly property real homeY: root.barAtTop ? DeskState.topInset + Math.max(16, Math.min(120, most - height)) : root.height - DeskState.bottomInset - height - Math.max(12, Math.min(130, most - height))
        MouseArea { anchors.fill: parent }
        Frame { anchors.fill: parent; rad: 34; solid: true; firebox: true }   // Glass when Glass is on, the look's panel otherwise
        Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = root; item.glass = sheet; item.radius = 34; item.on = Qt.binding(() => root.shown); } }

        Flickable {
            id: flick
            anchors.fill: parent
            contentHeight: col.implicitHeight + 52
            interactive: contentHeight > height + 1
            boundsBehavior: Flickable.StopAtBounds
            clip: interactive
        ColumnLayout {
            id: col
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 26 }
            spacing: sheet.tight ? 12 : 16

            RowLayout {
                Layout.fillWidth: true
                spacing: 14
                HoverHandler { cursorShape: Qt.SizeAllCursor }
                DragHandler { target: sheet; onActiveChanged: if (active) sheet.moved = true; xAxis.minimum: 0; xAxis.maximum: root.width - sheet.width; yAxis.minimum: 0; yAxis.maximum: Math.max(0, root.height - 120) }
                Text { text: "Bar and dock"; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.weight: Font.Bold }
                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: draft.note !== "" ? draft.note : root.view === "layout" ? "drag items into the bar below, or out of it" : "press an item in the bar to pick it, drag it along or out"; color: draft.note !== "" ? Theme.text : Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                Pill { visible: Quickshell.screens.length > 1; label: "Screen: " + draft.scrName + " ▾"; onPicked: { const l = Quickshell.screens.map(s => s.name); root.onScreen = l[(l.indexOf(draft.scrName) + 1) % l.length]; } }
                Pill { label: "↶ Undo"; enabled: root.undoList.length > 0; opacity: enabled ? 1 : 0.45; onPicked: root.undo() }
                Pill { label: "↷ Redo"; enabled: root.redoList.length > 0; opacity: enabled ? 1 : 0.45; onPicked: root.redo() }
                Pill { visible: root.undoList.length > 1; label: "Put it all back"; onPicked: root.putAllBack() }
                Pill { label: "Done"; primary: true; onPicked: root.close() }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Choices {
                    model: [{ v: "layout", t: "Layout" }, { v: "items", t: "Items and panels" }]
                    value: root.view
                    onPicked: v => root.view = v
                }
                Pill { label: "Ready-made layouts ›"; onPicked: { root.close(); Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "settings", "page", "desktop-layout"]); } }
            }

            SayBox {
                id: sayBox
                onEscaped: keys.forceActiveFocus()
                Layout.fillWidth: true
                hint: "“move the bar to the top” · “the weather in the middle” · “hide the dock”"
                context: () => root.sayContext()
                onChanges: list => root.asOne(() => root.applySay(list))
            }

            Loader {   // (its own file, only while it's shown: a problem there only loses this side of the editor)
                active: root.shown && root.view === "items"
                visible: active
                Component.onCompleted: setSource("BarItemsEdit.qml", { ed: draft })
                onStatusChanged: if (status === Loader.Error) { console.warn("Mantel: the bar's Items and panels (BarItemsEdit.qml) couldn't load"); draft.say("This couldn't open. The bar is as it was"); }
                Layout.fillWidth: true
                // as tall as the sheet can be: its two sides scroll on their own
                Layout.preferredHeight: Math.max(300, sheet.most - 52 - y)
            }

            Head { visible: root.view === "layout"; text: "LAYOUT" }
            RowLayout {
                visible: root.view === "layout"
                Layout.fillWidth: true
                spacing: 14
                Repeater {
                    model: root.layouts
                    delegate: Rectangle {
                        id: lc
                        required property var modelData
                        readonly property bool on: root.layoutNow === modelData.id
                        Layout.fillWidth: true
                        implicitHeight: sheet.tight ? 118 : 176
                        radius: 24
                        color: lcMa.containsMouse ? Theme.tileOver : Theme.tile
                        border.width: on ? 3 : 1; border.color: on ? "white" : Theme.tileEdge
                        transform: GelPress { pressed: lcMa.pressed; item: lc }
                        Rectangle {   // the picture: a screen with its bar and dock
                            id: pic
                            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
                            height: sheet.tight ? 46 : 104; radius: 14
                            gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: Qt.lighter(Theme.accent, 1.2) } GradientStop { position: 1; color: "#5b6cff" } }
                            Rectangle { visible: lc.modelData.id === "split"; x: 6; y: 6; width: parent.width - 12; height: 7; radius: 3.5; color: Qt.rgba(1, 1, 1, 0.75) }
                            Rectangle {
                                visible: lc.modelData.id !== "side"
                                width: lc.modelData.id === "one" ? parent.width * 0.64 : lc.modelData.id === "liquid" ? parent.width * 0.56 : lc.modelData.id === "dock" ? parent.width * 0.48 : parent.width * 0.4
                                height: sheet.tight ? 8 : 14; radius: height / 2; x: (parent.width - width) / 2; y: parent.height - height - (sheet.tight ? 6 : 10)
                                color: Qt.rgba(1, 1, 1, 0.7)
                            }
                            Rectangle { visible: lc.modelData.id === "side"; x: 8; y: 10; width: 14; height: parent.height - 20; radius: 7; color: Qt.rgba(1, 1, 1, 0.7) }
                        }
                        Column {
                            anchors { left: parent.left; right: parent.right; top: pic.bottom; margins: 14; topMargin: 10 }
                            spacing: 2
                            Text { text: lc.modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                            Text { text: lc.modelData.s; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        MouseArea { id: lcMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.setMany(lc.modelData.set) }
                    }
                }
            }

            Head { visible: root.view === "layout"; text: "THINGS FOR THE BAR" }
            Flow {
                visible: root.view === "layout"
                Layout.fillWidth: true
                spacing: 10
                Repeater {
                    model: root.things
                    delegate: Rectangle {
                        id: tc
                        required property var modelData
                        readonly property bool there: root.inBar(modelData)
                        implicitWidth: tcRow.implicitWidth + 28; implicitHeight: 38; width: implicitWidth; height: implicitHeight
                        radius: 19
                        opacity: there ? 0.45 : 1
                        color: tcMa.containsMouse ? Theme.tileOver : Theme.tile
                        border.width: 1; border.color: Theme.tileEdge
                        Accessible.name: modelData.t + (there ? ", in the bar" : "")
                        transform: GelPress { pressed: tcMa.pressed; item: tc }
                        Row {
                            id: tcRow
                            anchors.centerIn: parent
                            spacing: 7
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: tc.modelData.icon; size: 15 }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: tc.modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        }
                        MouseArea {
                            id: tcMa
                            anchors.fill: parent
                            preventStealing: true
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            property point start
                            onPressed: m => start = Qt.point(m.x, m.y)
                            onPositionChanged: m => {
                                if (!pressed || tc.there) return;
                                const p = mapToItem(null, m.x, m.y);
                                if (root.dragging === "" && Math.hypot(m.x - start.x, m.y - start.y) > 8) { root.dragThing = tc.modelData; root.dragging = tc.modelData.t; }
                                if (root.dragging !== "") root.dragAt = p;
                            }
                            onReleased: { if (root.dragging !== "") root.drop(); }
                            onClicked: if (root.dragging === "") root.add(tc.modelData)
                        }
                    }
                }
            }

            RowLayout {
                visible: root.view === "layout"
                Layout.fillWidth: true
                spacing: 14
                Card {
                    title: "SCREENS"
                    Choices { model: [{ v: "", t: "Every screen" }, { v: "main", t: "Main only" }]; value: Settings.barScreens; onPicked: v => root.setS("barScreens", v) }
                    RowLayout {
                        Layout.fillWidth: true
                        Text { text: "The TV"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Item { Layout.fillWidth: true }
                        Drop {
                            // no TV yet: dimmed, and it says why (red flag 17)
                            on: root.hasTv && Settings.barScreens !== "main"
                            why: !root.hasTv ? "No TV yet: pick one in Settings › Hearth › Rooms › a room › Picture goes to" : "Main only: the TV has no bar. Pick Every screen first"
                            label: (root.tvChoices.find(c => c.v === Settings.barTv) || root.tvChoices[0]).t
                            choices: root.tvChoices
                            value: Settings.barTv
                            onPicked: v => root.setS("barTv", v)
                        }
                    }
                }
                Card {
                    title: "APPS IN THIS ROOM"
                    Choices {
                        model: [{ v: "own", t: Activities.name + "'s own" }, { v: "same", t: "Same in every room" }]
                        value: Activities.cur && Activities.cur.pins !== null ? "own" : "same"
                        onPicked: v => Activities.setOwnPins(Activities.current, v === "own")
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Text { text: "Open windows from"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Item { Layout.fillWidth: true }
                        Drop {
                            choices: [{ v: "", t: "This room" }, { v: "every", t: "Every room" }]
                            value: Activities.cur ? Activities.cur.windows : ""
                            label: value === "every" ? "Every room" : "This room"
                            onPicked: v => root.setWindowsFrom(v)
                        }
                    }
                }
                Card {
                    title: "SIZE AND FEEL"
                    RowLayout {
                        Layout.fillWidth: true
                        Text { text: "Icon size"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Item { Layout.fillWidth: true }
                        Rectangle {   // 28–64 px; the look's own until you move it
                            id: track
                            implicitWidth: 140; implicitHeight: 26; radius: 13
                            color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
                            readonly property int val: Settings.dockIconSize >= 28 ? Settings.dockIconSize : 38
                            Rectangle { width: Math.max(26, parent.width * (track.val - 28) / 36); height: parent.height; radius: 13; color: Qt.rgba(1, 1, 1, 0.55) }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                function setAt(x) { root.setS("dockIconSize", Math.round(28 + 36 * Math.max(0, Math.min(1, x / width)))); }
                                onPressed: m => setAt(m.x)
                                onPositionChanged: m => { if (pressed) setAt(m.x); }
                            }
                            Accessible.name: "Icon size " + track.val
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Text { text: "Grow under the pointer"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Item { Layout.fillWidth: true }
                        Rectangle {
                            implicitWidth: 50; implicitHeight: 28; radius: 14
                            color: Settings.dockGrow ? Theme.accent : Theme.tile; border.width: 1; border.color: Theme.tileEdge
                            Rectangle { width: 22; height: 22; radius: 11; y: 3; x: Settings.dockGrow ? parent.width - 25 : 3; color: "white"; Behavior on x { NumberAnimation { duration: Theme.still ? 0 : 160; easing.type: Easing.OutCubic } } }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.setS("dockGrow", !Settings.dockGrow) }
                            Accessible.name: "Grow under the pointer " + (Settings.dockGrow ? "on" : "off")
                        }
                    }
                }
                Card {
                    title: "HIDE IT"
                    Choices {
                        model: [{ v: "shown", t: "Never" }, { v: "dodge", t: "When a window touches it" }, { v: "autohide", t: "Always" }]
                        value: Theme.dockDodge ? "dodge" : Theme.dockAutoHide ? "autohide" : "shown"
                        onPicked: v => root.setS("dockMode", v)
                    }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "Games and full screen always hide it; a push to the edge brings it back."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                }
            }
        }
        }
        // more below: a thumb to drag, and the wheel or a finger anywhere
        Rectangle {
            visible: flick.interactive
            anchors { right: parent.right; rightMargin: 8 }
            y: 30 + (flick.height - 60 - height) * (flick.contentY / Math.max(1, flick.contentHeight - flick.height))
            width: 5; height: Math.max(40, (flick.height - 60) * flick.height / Math.max(1, flick.contentHeight)); radius: 2.5
            color: Qt.rgba(1, 1, 1, 0.45)
        }
    }

    // ---- an edge with nothing on it: + there for a panel
    EdgeAdd { id: addTop; edge: "top" }
    EdgeAdd { id: addBottom; edge: "bottom" }
    EdgeAdd { id: addLeft; edge: "left" }
    EdgeAdd { id: addRight; edge: "right" }

    // ---- the panel that's picked, on the real screen: drag it anywhere (let go near an edge and it goes on it), its
    // ends for how long it is, its side for how thick
    Item {
        id: grip
        readonly property string pid: draft.barPicked !== "" && draft.barPicked !== "main" && !draft.barInside && draft.barNow && (draft.barNow.screen || MainScreen.name) === draft.scrName ? draft.barPicked : ""
        readonly property rect home: { void BarLayout.panelRects; void draft.draft; return pid !== "" ? draft.panelRect(pid) : Qt.rect(0, 0, 0, 0); }
        property bool held: false
        property string how: ""             // move | len0 | len1 | thick
        property point p0: Qt.point(0, 0)
        property var box: null              // while it's held
        property var guides: []
        property string note: ""
        readonly property var r: box || ({ x: home.x, y: home.y, w: home.width, h: home.height })
        readonly property bool down: r.h > r.w
        visible: root.shown && pid !== "" && home.width > 0
        x: r.x - 22; y: r.y - 22; width: r.w + 44; height: r.h + 44
        function take(h, p) { how = h; p0 = p; box = { x: home.x, y: home.y, w: home.width, h: home.height }; held = true; }
        function drag(p, anywhere) {      // (Alt held: anywhere, nothing lines up)
            if (!held) return;
            const dx = p.x - p0.x, dy = p.y - p0.y, vert = home.height > home.width;
            const b = { x: home.x, y: home.y, w: home.width, h: home.height };
            if (how === "move") { b.x += dx; b.y += dy; }
            else if (how === "len0") { if (vert) { b.y += dy; b.h -= dy; } else { b.x += dx; b.w -= dx; } }
            else if (how === "len1") { if (vert) b.h += dy; else b.w += dx; }
            else if (vert) b.w += draft.barNow.edge === "right" && !draft.barNow.free ? -dx : dx;
            else b.h += draft.barNow.edge === "bottom" && !draft.barNow.free ? -dy : dy;
            b.w = Math.max(vert ? 28 : 60, b.w); b.h = Math.max(vert ? 60 : 28, b.h);
            guides = [];
            if (how === "move") {
                const others = Object.keys(draft.draft.panels).filter(k => k !== pid && !draft.draft.panels[k].inside).map(k => { const q = draft.panelRect(k); return { x: q.x, y: q.y, w: q.width, h: q.height, name: "the panel" }; });
                others.push({ x: draft.sw / 2, y: draft.sh / 2, w: 0, h: 0, name: "the middle" });
                const s = anywhere ? { x: b.x, y: b.y, guides: [], note: "Anywhere" } : E.snap(b, others, 8, true);
                b.x = s.x; b.y = s.y; guides = s.guides;
                note = s.note || "Let go near an edge and it goes on it";
            } else note = Math.round(b.w) + " × " + Math.round(b.h);
            b.x = Math.max(0, Math.min(root.width - b.w, b.x)); b.y = Math.max(0, Math.min(root.height - b.h, b.y));
            box = b;
        }
        function drop() { const b = box, id = pid; held = false; note = ""; guides = []; if (b && id) draft.putPanel(id, b, how === "move" || !draft.barNow.free); box = null; }
        Rectangle { x: 18; y: 18; width: grip.r.w + 8; height: grip.r.h + 8; radius: 14; color: grip.held ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.25) : "transparent"; border.width: 3; border.color: Theme.accent }
        MouseArea {
            anchors.fill: parent; anchors.margins: 22
            cursorShape: grip.held ? Qt.ClosedHandCursor : Qt.OpenHandCursor
            onPressed: m => grip.take("move", mapToItem(null, m.x, m.y))
            onPositionChanged: m => grip.drag(mapToItem(null, m.x, m.y), (m.modifiers & Qt.AltModifier) !== 0)
            onReleased: grip.drop()
            onCanceled: { grip.held = false; grip.box = null; }
        }
        Repeater {
            model: ["len0", "len1", "thick"]
            delegate: Item {   // 40 px for a finger, the grip itself smaller
                id: gh
                required property string modelData
                readonly property bool far: draft.barNow !== null && !draft.barNow.free && (draft.barNow.edge === "bottom" || draft.barNow.edge === "right")   // its free side is the one away from the edge
                width: 40; height: 40
                x: 22 + (modelData === "thick" ? (grip.down ? (far ? 0 : grip.r.w) : grip.r.w / 2) : grip.down ? grip.r.w / 2 : modelData === "len0" ? 0 : grip.r.w) - 20
                y: 22 + (modelData === "thick" ? (grip.down ? grip.r.h / 2 : far ? 0 : grip.r.h) : grip.down ? (modelData === "len0" ? 0 : grip.r.h) : grip.r.h / 2) - 20
                readonly property bool flat: (modelData === "thick") !== grip.down
                Rectangle { anchors.centerIn: parent; width: gh.flat ? 40 : 10; height: gh.flat ? 10 : 40; radius: 5; color: ghMa.containsMouse || ghMa.pressed ? Theme.accent : "#ffffff"; border.width: 1; border.color: "#30000000" }
                MouseArea {
                    id: ghMa
                    anchors.fill: parent; hoverEnabled: true
                    cursorShape: gh.flat ? Qt.SizeVerCursor : Qt.SizeHorCursor
                    onPressed: m => grip.take(gh.modelData, mapToItem(null, m.x, m.y))
                    onPositionChanged: m => { if (pressed) grip.drag(mapToItem(null, m.x, m.y)); }
                    onReleased: grip.drop()
                    onCanceled: { grip.held = false; grip.box = null; }
                }
            }
        }
    }
    Repeater {
        model: grip.guides
        delegate: Rectangle {
            required property var modelData
            color: "#ff5c9a"; opacity: 0.9
            x: modelData.x !== undefined ? modelData.x - 1 : 0; y: modelData.y !== undefined ? modelData.y - 1 : 0
            width: modelData.x !== undefined ? 2 : root.width; height: modelData.y !== undefined ? 2 : root.height
        }
    }
    Rectangle {
        visible: grip.note !== ""
        width: gnT.implicitWidth + 26; height: 34; radius: 10
        color: Qt.rgba(0.05, 0.05, 0.08, 0.88)
        x: Math.max(8, Math.min(root.width - width - 8, grip.r.x + grip.r.w / 2 - width / 2))
        y: grip.r.y + grip.r.h + 50 > root.height ? grip.r.y - 50 : grip.r.y + grip.r.h + 16
        Text { id: gnT; anchors.centerIn: parent; text: grip.note; color: "white"; font.family: Theme.font; font.pixelSize: 14 }
    }

    // ---- the dragged chip, and where it will land on the real bar
    Rectangle {
        id: ghost
        visible: root.dragging !== ""
        x: root.dragAt.x - width / 2; y: root.dragAt.y - height / 2
        width: gRow.implicitWidth + 30; height: 44; radius: 22
        rotation: Theme.still ? 0 : -3
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.85)
        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.6)
        Row {
            id: gRow
            anchors.centerIn: parent
            spacing: 8
            Icon { anchors.verticalCenter: parent.verticalCenter; name: root.dragThing ? root.dragThing.icon : "dot"; size: 16; color: Theme.accentInk }
            Text { anchors.verticalCenter: parent.verticalCenter; text: root.dragging; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
        }
    }
    Rectangle {   // the drop line on the bar
        visible: root.overBar
        width: 3; height: 52; radius: 1.5; color: "white"
        x: root.dropZone === "start" ? root.width * 0.33 : root.width * 0.58
        y: root.barAtTop ? Math.max(4, DeskState.topInset / 2 - height / 2) : root.height - Math.max(40, DeskState.bottomInset / 2) - height / 2
    }
    Rectangle {
        visible: root.overBar
        width: hint.implicitWidth + 26; height: 38; radius: 10
        color: Qt.rgba(0.05, 0.05, 0.08, 0.85)
        x: Math.min(root.width - width - 16, root.dragAt.x + 90)
        y: root.barAtTop ? DeskState.topInset + 16 : root.height - DeskState.bottomInset - height - 14
        Text { id: hint; anchors.centerIn: parent; text: root.dropHint; color: "white"; font.family: Theme.font; font.pixelSize: 14 }
    }

    IpcHandler {
        target: "bardock"
        function say(text: string): void { root.sayOpen(text); }   // Describe it, here
        function open(): void { if (!root.plasma("main")) root.open(""); }
        function items(): void { root.open("items"); draft.unpick(); }     // the bar's right-click › How its items look…
        function panels(id: string): void { if (!root.plasma(BarLayout.panels.some(p => p.id === id) ? id : "main")) root.openPanels(id); }          // a panel's right-click, Add a panel…
        function addPanel(): string { root.open("items"); return draft.addPanel(["menu", "windows", "spacer", "clock", "spacer", "status", "notifications"]); }
        function close(): void { root.close(); }
        function undo(): void { root.undo(); }
        function redo(): void { root.redo(); }
        function putBack(): void { root.putAllBack(); }
        // an item picked, a tab of everything about it, its look changed, taken out; the bar or a panel picked, its settings changed, a panel put somewhere
        function pick(id: string): bool { if (!root.shown) root.open("items"); return draft.pickById(id); }
        function tab(name: string): void { draft.tab = name; draft.popup = ""; }
        function popup(name: string): void { draft.popup = name === "none" ? "" : name; }
        function look(id: string, json: string): string {
            if (!draft.pickById(id)) return "";
            try { draft.setLook(JSON.parse(json), "ipc"); } catch (e) { return "bad json: " + e; }
            return JSON.stringify(BarLayout.lookOf(id));
        }
        function takeOut(id: string): bool { if (!draft.pickById(id)) return false; draft.takeOutBlock(draft.blk); return true; }
        function make(kind: string): string { draft.makeOwn(kind); return draft.blk ? draft.blk.id : ""; }
        function pickBar(which: string): void { if (!root.shown) root.open("items"); draft.pickBar(which); }
        function barSet(json: string): string {
            try { const o = JSON.parse(json); for (const k in o) { if (k === "edge") draft.setBarEdge(o[k]); else draft.setBarKey(k, o[k]); } } catch (e) { return "bad json: " + e; }
            return JSON.stringify(draft.barPicked === "main" ? draft.draft.bar : draft.draft.panels[draft.barPicked] || null);
        }
        function put(id: string, x: real, y: real, w: real, h: real): string { draft.putPanel(id, { x: x, y: y, w: w, h: h }, true); return JSON.stringify(draft.draft.panels[id] || null); }
        function add(id: string): void { const th = root.things.find(t => t.id === id); if (th) root.add(th); }
        // a chip held over the bar (pictures): ID's chip at the bar's middle, the line and the hint showing
        function drag(id: string): void {
            const th = root.things.find(t => t.id === id);
            if (!th) return;
            root.dragThing = th; root.dragging = th.t;
            root.dragAt = Qt.point(root.width * 0.6, root.barAtTop ? 50 : root.height - Math.max(110, DeskState.bottomInset + 70));
        }
        function state(): string {
            return JSON.stringify({ shown: root.shown, editing: BarLayout.editing, view: root.view, picked: draft.picked, panels: Object.keys(draft.draft.panels), redo: root.redoList.length, note: draft.note, layout: root.layoutNow, bar: BarLayout.layout, screens: Settings.barScreens, tv: Settings.barTv, hasTv: root.hasTv, windowsFrom: Activities.cur ? Activities.cur.windows : "",
                                    icon: Settings.dockIconSize, grow: Settings.dockGrow, hide: Settings.dockMode, undo: root.undoList.length,
                                    dimmed: root.things.filter(t => root.inBar(t)).map(t => t.t), overBar: root.overBar, hint: root.overBar ? root.dropHint : "" });
        }
    }

    // ------------------------------------------------------------------ building blocks
    component EdgeAdd: Item {
        id: ea
        property string edge: "top"
        readonly property bool down: edge === "left" || edge === "right"
        visible: root.shown && root.view === "items" && (over >= 0 || !down && side >= 140) && !grip.held && root.dragging === "" && T.panelClash(BarLayout.panels.map(p => Object.assign({}, p, { screen: p.screen || MainScreen.name })), draft.screenKey, edge, MainScreen.name, DeskState.barEdge, Theme.dockFloats) === ""
        // never over the sheet: beside it where there's room, and not there at all where there isn't (+ Add a panel is in it)
        readonly property real over: (down ? edge === "left" ? sheet.x : root.width - sheet.x - sheet.width : edge === "top" ? sheet.y : root.height - sheet.y - sheet.height) - 60
        readonly property real side: root.width - sheet.x - sheet.width - 32
        width: down ? 44 : over >= 0 ? 260 : Math.min(200, side); height: down ? 200 : 44
        x: edge === "left" ? 8 : edge === "right" ? root.width - width - 8 : over >= 0 ? (root.width - width) / 2 : sheet.x + sheet.width + 16
        y: edge === "top" ? 8 : edge === "bottom" ? root.height - height - 8 : (root.height - height) / 2
        Rectangle { anchors.fill: parent; radius: 16; color: eaMa.containsMouse ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.4) : Qt.rgba(0, 0, 0, 0.3); border.width: 2; border.color: Qt.rgba(1, 1, 1, 0.5) }
        Text { anchors.centerIn: parent; text: ea.down ? "+" : "+ a panel here"; color: "white"; font.family: Theme.font; font.pixelSize: ea.down ? 20 : 14; font.weight: Font.DemiBold }
        Accessible.role: Accessible.Button; Accessible.name: "Add a panel on the " + edge
        MouseArea { id: eaMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: draft.addPanel(["clock"], ea.edge) }
    }
    component Head: Text { color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4 }
    component Card: Rectangle {
        id: cd
        property string title
        default property alias body: cdCol.data
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.alignment: Qt.AlignTop
        Layout.preferredWidth: 1
        implicitHeight: cdCol.implicitHeight + 36
        radius: 24
        color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
        ColumnLayout {
            id: cdCol
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 18 }
            spacing: 12
            Head { text: cd.title }
        }
    }
    // a pill with ▾ that opens its choices (the TV ▾, Open windows from ▾); off: dimmed, and pressing it says why
    component Drop: Rectangle {
        id: dp
        property string label
        property var choices: []
        property string value: ""
        property bool on: true
        property string why: ""
        signal picked(string v)
        implicitWidth: dpT.implicitWidth + 30; implicitHeight: 34; radius: 17
        opacity: on ? 1 : 0.5
        color: dpMa.containsMouse && on ? Theme.tileOver : Theme.tile
        border.width: 1; border.color: Theme.tileEdge
        Accessible.role: Accessible.ComboBox
        Accessible.name: label + (on ? "" : ". " + why)
        transform: GelPress { pressed: dpMa.pressed && dp.on; item: dp }
        Text { id: dpT; anchors.centerIn: parent; text: dp.label + " ▾"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
        MouseArea {
            id: dpMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
            onClicked: {
                if (!dp.on) { SettingsNav.toast(dp.why); return; }
                const p = dp.mapToItem(null, 0, dp.height);
                DeskState.popMenu.popup(root.screen, p.x, p.y + 4, { title: "" }, dp.choices.map(c => ({ label: c.t, checked: c.v === dp.value, run: () => dp.picked(c.v) })));
            }
        }
    }
    component Choices: Flow {
        id: ch
        property var model: []
        property string value: ""
        signal picked(string v)
        Layout.fillWidth: true
        spacing: 8
        Repeater {
            model: ch.model
            delegate: Rectangle {
                id: cc
                required property var modelData
                readonly property bool on: ch.value === modelData.v
                width: ccT.implicitWidth + 28; height: 34; radius: 17
                color: on ? "white" : ccMa.containsMouse ? Theme.tileOver : Theme.tile
                border.width: on ? 0 : 1; border.color: Theme.tileEdge
                transform: GelPress { pressed: ccMa.pressed; item: cc }
                Text { id: ccT; anchors.centerIn: parent; text: cc.modelData.t; color: cc.on ? "#1b1b1b" : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: cc.on ? Font.DemiBold : Font.Normal }
                MouseArea { id: ccMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ch.picked(cc.modelData.v) }
            }
        }
    }
    component Pill: Rectangle {
        id: pl
        property string label
        property bool primary: false
        signal picked()
        implicitWidth: plT.implicitWidth + 28; implicitHeight: 36
        radius: 18
        color: primary ? Theme.accent : plMa.containsMouse ? Theme.tileOver : Theme.tile
        border.width: primary ? 0 : 1; border.color: Theme.tileEdge
        transform: GelPress { pressed: plMa.pressed; item: pl }
        Text { id: plT; anchors.centerIn: parent; text: pl.label; color: pl.primary ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
        MouseArea { id: plMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; enabled: pl.enabled; onClicked: pl.picked() }
    }
}
