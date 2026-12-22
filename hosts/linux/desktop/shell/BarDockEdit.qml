// Editing the bar and the dock (the Mantel overhaul, desk-09: docs/mockups/mantel-overhaul/desk-09-bardock.jpg,
// checklist docs/mockups/checklists/mantel-overhaul.md). One sheet of Liquid Glass over the desktop: "Bar and dock —
// drag items into the bar below, or out of it", Undo, Done; the four layouts drawn as pictures; Things for the bar as
// chips (the ones already in it dimmed) that you press or drag onto the real bar, which shows a − on each of its items
// meanwhile and where a dragged one will drop; Screens, Apps in this room, Size and feel, Hide it.
// Every change is saved at once, only that change (BarLayout.qml for the bar's items, Settings for the rest), and Undo
// takes back the last ones. Opens from the block editor's Bar & dock tab, a right-click on the bar, or
//   quickshell ipc -p <shell> call bardock open | close | state | add <id> | drag <id> | undo
// Loaded by shell.qml by file name: a problem here only loses the editor.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "widget-tools.js" as T

PanelWindow {
    id: root
    property bool shown: false
    visible: shown
    screen: MainScreen.screen
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-bardock-edit"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    // the real bar stays pressable (its − buttons): only the sheet and a dragged chip take the pointer
    mask: Region { item: root.dragging !== "" ? whole : sheet }
    Item { id: whole; anchors.fill: parent }

    function open() { shown = true; BarLayout.editing = true; undoList = []; keys.forceActiveFocus(); }
    function close() { shown = false; BarLayout.editing = false; dragging = ""; }

    // ---- Undo: the bar's items (BarLayout's own stack) and the settings changed here, newest last
    property var undoList: []
    function setS(k, v) {
        if (Settings[k] === v) return;
        undoList = undoList.concat([{ key: k, value: Settings[k], g: together }]).slice(-30);
        Settings[k] = v;
    }
    // changes made together (a layout, Describe it's answer) are one step of Undo
    property int together: 0
    property int lastTogether: 0
    function asOne(fn) { const mine = together === 0; if (mine) together = ++lastTogether; fn(); if (mine) together = 0; }
    function setMany(o) { asOne(() => { for (const k in o) setS(k, o[k]); }); }
    function barChange(fn) { undoList = undoList.concat([{ bar: true, g: together }]).slice(-30); fn(); }
    function undo() {
        if (!undoList.length) return;
        const g = undoList[undoList.length - 1].g || 0;
        do undoOne(); while (g > 0 && undoList.length && undoList[undoList.length - 1].g === g);
    }
    function undoOne() {
        const last = undoList[undoList.length - 1];
        undoList = undoList.slice(0, -1);
        if (last.bar) BarLayout.undo(); else if (last.room !== undefined) Activities.setWindowsFrom(last.room, last.windows); else Settings[last.key] = last.value;
    }
    // Open windows from ▾ (a room's own, kept in activities.json), with Undo
    function setWindowsFrom(v) {
        const r = Activities.cur;
        if (!r || r.windows === v) return;
        undoList = undoList.concat([{ room: r.id, windows: r.windows }]).slice(-30);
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
        if (inBar(th)) { SettingsNav.toast(th.fixed || th.id === "activity" ? th.t + " is always in the bar" : th.t + " is in the bar already: press its − to take it out"); return; }
        const id = th.many ? th.id + "#" + Date.now().toString(36).slice(-6) : th.id;
        barChange(() => BarLayout.editAdd(id, zone || "end", at === undefined ? 0 : at));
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
                if (!there) did.push(th.t + " isn't in the bar"); else if ((T.barItem(th.id) || {}).keep) did.push(th.t + " always stays"); else { barChange(() => BarLayout.editRemove(th.id)); did.push(th.t + " taken out"); }
            } else if (there && !zone) did.push(th.t + " is in the bar already");
            else { barChange(() => BarLayout.editAdd(th.many ? th.id + "#" + Date.now().toString(36).slice(-6) : th.id, zone || "end", zone === "start" ? -1 : 0)); did.push(th.t + (there ? " moved" : " added")); }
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
            if (e.key === Qt.Key_Escape) { root.close(); e.accepted = true; }
            else if (e.key === Qt.Key_Z && (e.modifiers & Qt.ControlModifier)) { root.undo(); e.accepted = true; }
        }
    }

    Item {
        id: sheet
        width: Math.min(root.width - 64, 1400)
        // as tall as there's room for with the real bar in sight (it's what you drag onto); more than that scrolls
        readonly property real most: root.height - DeskState.topInset - DeskState.bottomInset - (root.barAtTop ? 40 : 28)
        readonly property bool tight: root.height < 900
        height: Math.min(col.implicitHeight + 52, most)
        x: (root.width - width) / 2
        y: root.barAtTop ? DeskState.topInset + Math.max(16, Math.min(120, most - height)) : root.height - DeskState.bottomInset - height - Math.max(12, Math.min(130, most - height))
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
                Text { text: "Bar and dock"; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.weight: Font.Bold }
                Text { text: "drag items into the bar below, or out of it"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                Item { Layout.fillWidth: true }
                Pill { label: "↶ Undo"; enabled: root.undoList.length > 0; opacity: enabled ? 1 : 0.45; onPicked: root.undo() }
                Pill { label: "Done"; primary: true; onPicked: root.close() }
            }

            SayBox {
                id: sayBox
                Layout.fillWidth: true
                hint: "“move the bar to the top” · “the weather in the middle” · “hide the dock”"
                context: () => root.sayContext()
                onChanges: list => root.asOne(() => root.applySay(list))
            }

            Head { text: "LAYOUT" }
            RowLayout {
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

            Head { text: "THINGS FOR THE BAR" }
            Flow {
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
        function open(): void { root.open(); }
        function close(): void { root.close(); }
        function undo(): void { root.undo(); }
        function add(id: string): void { const th = root.things.find(t => t.id === id); if (th) root.add(th); }
        // a chip held over the bar (pictures): ID's chip at the bar's middle, the line and the hint showing
        function drag(id: string): void {
            const th = root.things.find(t => t.id === id);
            if (!th) return;
            root.dragThing = th; root.dragging = th.t;
            root.dragAt = Qt.point(root.width * 0.6, root.barAtTop ? 50 : root.height - Math.max(110, DeskState.bottomInset + 70));
        }
        function state(): string {
            return JSON.stringify({ shown: root.shown, editing: BarLayout.editing, layout: root.layoutNow, bar: BarLayout.layout, screens: Settings.barScreens, tv: Settings.barTv, hasTv: root.hasTv, windowsFrom: Activities.cur ? Activities.cur.windows : "",
                                    icon: Settings.dockIconSize, grow: Settings.dockGrow, hide: Settings.dockMode, undo: root.undoList.length,
                                    dimmed: root.things.filter(t => root.inBar(t)).map(t => t.t), overBar: root.overBar, hint: root.overBar ? root.dropHint : "" });
        }
    }

    // ------------------------------------------------------------------ building blocks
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
