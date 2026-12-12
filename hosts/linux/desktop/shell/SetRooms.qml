// Settings › Hearth › Rooms (docs/ROOMS.md; mockup docs/mockups/rooms/4-change.png, checklist
// docs/mockups/checklists/rooms.md part 4): your rooms on the left with their colour, the one picked on the right: its
// name and line, its colour, what opens when you walk in, where picture and sound go, who can reach you, night light,
// what makes Hearth walk in for you; Walk in now, Copy this room, Remove. Under them: whose accent the desktop uses.
// Everything here is a change you make (Activities.put merges that one room's key into activities.json, Settings'
// roomAccent into settings.json); nothing is written by opening the page.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Pipewire
import "activities.js" as A

SetPage {
    id: page
    title: "Rooms"
    property string pick: SettingsNav.roomsAt !== "" ? SettingsNav.roomsAt : Activities.current
    Component.onCompleted: SettingsNav.roomsAt = ""
    readonly property var r: A.find(Activities.list, pick) || Activities.cur
    readonly property color tint: r && A.color(r.color) ? r.color : Theme.ownAccent
    property bool naming: false
    property bool addingApps: false
    PwObjectTracker { objects: Pipewire.nodes ? Pipewire.nodes.values : [] }
    readonly property var sinks: Pipewire.nodes ? Pipewire.nodes.values.filter(n => n.audio && n.isSink && !n.isStream) : []

    function set(changes) { if (r) Activities.put(r.id, changes); }
    function appName(id) { void AppEntries.rev; const e = AppEntries.byId(id); return e ? e.name : id.replace(/\.desktop$/, ""); }
    function screenWords(n) {
        if (!n) return "This PC's main screen, as it is";
        const s = Quickshell.screens.find(x => x.name === n);
        return s ? (s.model || s.name) + " (" + s.name + ") · " + s.width + "×" + s.height + (s.devicePixelRatio > 1 ? " · text bigger" : "")
                 : n + " (not connected now: the main screen is used)";
    }
    function sinkWords(n) {
        if (!n) return "Where it is now, at the PC's volume";
        const s = Activities.sinkNamed(n);
        return (s ? (s.description || s.nickname || s.name) : n + " (not connected now)") + " · volume as you left it here";
    }
    function copyRoom() {
        if (!r) return;
        const id = Activities.create(r.name + " copy", r.icon);
        Activities.put(id, { color: r.color, line: r.line, opens: r.opens, screen: r.screen, sink: r.sink, reach: r.reach, night: r.night,
                             auto: { controller: false, tv: false, time: "" }, wallpaper: r.wallpaper });
        page.pick = id;
    }
    function setRule(i, ch) { if (!r) return; const l = r.rules.map((x, j) => j === i ? Object.assign({}, x, ch) : x); set({ rules: l }); }
    function setTime(i, which, t) {
        const v = t.trim();
        if (v !== "" && !/^([01]\d|2[0-3]):[0-5]\d$/.test(v)) { SettingsNav.toast("Type a time like 19:00"); return; }
        const ch = {}; ch[which] = v; setRule(i, ch);
    }
    function toggleDay(i, d) { const x = r.rules[i]; const days = x.days.indexOf(d) >= 0 ? x.days.filter(y => y !== d) : x.days.concat([d]).sort(); setRule(i, { days: days }); }
    function addRule(kind) {
        if (!r) return;
        const n = { id: kind + Date.now().toString(36), when: kind, on: false };
        if (kind === "time") { n.from = "19:00"; n.days = []; }
        set({ rules: r.rules.concat([n]) });
        SettingsNav.toast(A.RULE_WORDS[kind] + ": added, off until you turn it on");
    }
    function dropRule(i) { if (r) set({ rules: r.rules.filter((x, j) => j !== i) }); }
    // its own look: the words under each group (what it is now in this room, or everywhere)
    function lookWords(g, own) {
        const v = own ? r.look[g.id] : null;
        const val = k => v && v[k] !== undefined ? v[k] : Settings[k];
        const first = g.keys.map(k => val(k)).filter(x => x !== "" && x !== undefined && x !== null && x !== false)[0];
        return (own ? "Just this room: " : "Every room: ") + (first === undefined ? "the look's own" : String(first));
    }
    function setLookGroup(group, own) {
        if (!r) return;
        // "Just this room" starts as what you have now (the room-wide values, or this room's own while you're in it)
        const now = {};
        for (const k of (A.lookGroup(group) || { keys: [] }).keys) now[k] = Settings.globals[k] !== undefined && r.id !== Activities.current ? Settings.globals[k] : Settings[k];
        set({ look: A.setLookGroup(r.look, group, own, now) });
    }
    function newRoom() {
        const p = A.nextPreset(Activities.list);
        const id = Activities.create(p.name, p.icon);
        Activities.put(id, { line: p.line, color: p.color });
        page.pick = id;
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 26

        // ---- your rooms
        ColumnLayout {
            Layout.preferredWidth: 230
            Layout.alignment: Qt.AlignTop
            spacing: 4
            Text { text: "HEARTH › ROOMS"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: 1.5; Layout.bottomMargin: 6 }
            Repeater {
                model: Activities.list
                delegate: SetBase {
                    id: item
                    required property var modelData
                    readonly property bool on: page.r && modelData.id === page.r.id
                    readonly property color c: A.color(modelData.color) ? modelData.color : Theme.ownAccent
                    Layout.fillWidth: true
                    implicitHeight: 46
                    radius: Math.max(6, Theme.r(12))
                    color: on ? Qt.rgba(c.r, c.g, c.b, 0.22) : "transparent"
                    Rectangle { visible: item.on; width: 3; height: parent.height - 14; radius: 2; anchors { left: parent.left; verticalCenter: parent.verticalCenter } color: item.c }
                    onActivated: { page.pick = modelData.id; page.naming = false; page.addingApps = false; }
                    RowLayout {
                        anchors { fill: parent; leftMargin: 14; rightMargin: 10 }
                        spacing: 10
                        Rectangle { width: 14; height: 14; radius: 7; color: item.c }
                        Icon { name: modelData.icon; size: 18; color: Theme.text }
                        Text { Layout.fillWidth: true; text: modelData.name; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: item.on ? Font.Bold : Font.Normal }
                        Text { visible: modelData.id === Activities.current; text: "here"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    }
                }
            }
            SetBase {
                Layout.fillWidth: true
                implicitHeight: 44
                color: "transparent"
                onActivated: page.newRoom()
                RowLayout {
                    anchors { fill: parent; leftMargin: 14 }
                    spacing: 10
                    Icon { name: "plus"; size: 16; color: Theme.muted }
                    Text { text: "New room"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 16 }
                }
            }
        }

        // ---- the room picked
        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: 0
            visible: !!page.r

            RowLayout {
                Layout.fillWidth: true
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        visible: !page.naming
                        text: page.r ? page.r.name : ""
                        color: Theme.text; font.family: Theme.font; font.pixelSize: 44; font.weight: Font.Bold
                        MouseArea { anchors.fill: parent; cursorShape: Qt.IBeamCursor; onClicked: { page.naming = true; nameField.text = page.r.name; nameField.focusInput(); } }
                    }
                    SetField {
                        id: nameField
                        visible: page.naming
                        Layout.maximumWidth: 360
                        placeholder: "Room name"
                        onSubmitted: t => { if (t.trim() !== "") Activities.rename(page.r.id, t); page.naming = false; }
                    }
                    Text {
                        text: page.r && page.r.line ? page.r.line : "Add a line under its name"
                        color: Theme.muted; font.family: Theme.font; font.pixelSize: 17
                        MouseArea { anchors.fill: parent; cursorShape: Qt.IBeamCursor; onClicked: { lineField.visible = true; lineField.text = page.r.line; lineField.focusInput(); } }
                    }
                    SetField {
                        id: lineField
                        visible: false
                        Layout.maximumWidth: 360
                        placeholder: "TV · controller"
                        onSubmitted: t => { page.set({ line: t.trim() }); visible = false; }
                    }
                }
                // its colour: one of seven, or the look's own
                Row {
                    Layout.alignment: Qt.AlignTop
                    spacing: 12
                    Repeater {
                        model: [""].concat(A.ROOM_COLORS)
                        delegate: SetBase {
                            required property var modelData
                            readonly property bool on: page.r && (page.r.color || "") === modelData
                            width: 44; height: 44; radius: 22
                            color: "transparent"
                            Accessible.name: modelData === "" ? "The look's own colour" : "Colour " + modelData
                            onActivated: page.set({ color: modelData })
                            Rectangle {
                                anchors.centerIn: parent
                                width: parent.on ? 40 : 34; height: width; radius: width / 2
                                color: modelData === "" ? Theme.ownAccent : modelData
                                border.width: parent.on ? 3 : 0
                                border.color: Theme.text
                                Text { visible: modelData === ""; anchors.centerIn: parent; text: "A"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                            }
                        }
                    }
                }
            }

            SetCardGroup {
                Layout.topMargin: 18
                SetRow {
                    icon: "pad"; title: "Opens when you walk in"; chevron: true; chevronIcon: page.addingApps ? "chevu" : "chevd"
                    sub: page.r && page.r.opens.length ? page.r.opens.map(id => page.appName(id)).join(", ") : "Nothing: the room's windows are as you left them"
                    onActivated: page.addingApps = !page.addingApps
                }
                ColumnLayout {
                    visible: page.addingApps
                    Layout.fillWidth: true
                    Layout.leftMargin: 56
                    spacing: 4
                    Repeater {
                        model: page.r ? page.r.opens : []
                        delegate: SetRow {
                            required property var modelData
                            inset: true
                            title: page.appName(modelData); sub: "Opens when you walk in"
                            chip: "Remove"; chipKind: "off"
                            onActivated: page.set({ opens: page.r.opens.filter(x => x !== modelData) })
                        }
                    }
                    SetRow {
                        inset: true
                        title: "Add the apps open in " + (page.r ? page.r.name : "") + " now"
                        sub: { const o = Activities.seen.filter(e => page.r && e.act === page.r.id).map(e => AppIcons.entryFor(e.t.appId)).filter(x => !!x); return o.length ? o.map(x => x.name).join(", ") : "None open there now: walk in, open them, and come back"; }
                        onActivated: {
                            const ids = Activities.seen.filter(e => e.act === page.r.id).map(e => AppIcons.entryFor(e.t.appId)).filter(x => !!x).map(x => x.id);
                            page.set({ opens: page.r.opens.concat(ids.filter((x, i) => ids.indexOf(x) === i && page.r.opens.indexOf(x) < 0)) });
                        }
                    }
                    SetRow {
                        inset: true
                        title: "Add your taskbar's apps"
                        sub: (DeskState.pins || []).map(id => page.appName(id)).join(", ") || "No apps pinned to the taskbar"
                        onActivated: page.set({ opens: page.r.opens.concat((DeskState.pins || []).filter(x => page.r.opens.indexOf(x) < 0)) })
                    }
                }
                SetDropdown {
                    icon: "tv"; title: "Picture goes to"; sub: page.screenWords(page.r ? page.r.screen : "")
                    options: [{ value: "", label: "As it is" }].concat(Quickshell.screens.filter(s => !MainScreen.isCooler(s)).map(s => ({ value: s.name, label: (s.model || s.name) + " (" + s.name + ")" })))
                    current: page.r ? page.r.screen : ""
                    onChosen: v => page.set({ screen: v })
                }
                SetDropdown {
                    icon: "vol"; title: "Sound goes to"; sub: page.sinkWords(page.r ? page.r.sink : "")
                    options: [{ value: "", label: "Where it is now" }].concat(page.sinks.map(s => ({ value: s.name, label: s.description || s.nickname || s.name })))
                    current: page.r ? page.r.sink : ""
                    onChosen: v => page.set({ sink: v })
                }
                SetChoice {
                    icon: "bell-off"; title: "Who can reach you"
                    sub: A.REACH_WORDS[page.r ? page.r.reach : "all"] + (page.r && page.r.reach === "family" ? " (apps you set to High in Notifications)" : "")
                    options: [{ value: "all", label: "Everyone" }, { value: "family", label: "Family only" }, { value: "none", label: "Nobody" }]
                    current: page.r ? page.r.reach : "all"
                    onChosen: v => page.set({ reach: v })
                }
                SetChoice {
                    icon: "fan"; title: "Fan and power"
                    sub: page.r && page.r.power ? A.POWER_WORDS[page.r.power] + " while you're here (also from Game Mode's Quick Access)" : "As it is: this room doesn't change it"
                    options: [{ value: "", label: "As it is" }, { value: "power-saver", label: "Quiet" }, { value: "balanced", label: "Balanced" }, { value: "performance", label: "Performance" }]
                    current: page.r ? page.r.power : ""
                    onChosen: v => page.set({ power: v })
                }
                SetSwitch {
                    icon: "moon"; title: "Night light in this room"
                    sub: "Warmer from " + Settings.nightFrom + " while you're here (your times in Display › Night light)"
                    checked: !!page.r && page.r.night
                    onToggled: on => page.set({ night: on })
                }
            }

            // ---- Walks you in when (the Mantel overhaul, desk-05; activities.js rules): each rule a switch, off until
            // you turn it on; what's true right now said beside it; Ask first or Walk in and tell me.
            SetCardGroup {
                title: "Walks you in when"
                Repeater {
                    model: page.r ? page.r.rules : []
                    delegate: ColumnLayout {
                        id: ruleItem
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        spacing: 0
                        SetSwitch {
                            Layout.fillWidth: true
                            icon: ({ controller: "pad", tv: "tv", game: "play", time: "clock", wifi: "wifi", power: "bolt" })[modelData.when] || "dot"
                            title: A.ruleWords(modelData)
                            sub: modelData.when === "controller" ? "Any controller" : modelData.when === "tv" ? (page.r.screen ? page.r.screen + (page.r.line ? " · " + page.r.line : "") : "Any screen that comes on (pick one in Picture goes to)")
                                : modelData.when === "game" ? "walks out when you're done" : modelData.when === "wifi" ? "where you are, with no GPS"
                                : modelData.when === "power" ? "walks out when it's unplugged" : modelData.until ? "walks out at " + modelData.until : ""
                            chip: modelData.when === "tv" && page.r.screen && Quickshell.screens.some(x => x.name === page.r.screen) ? "TV is on" : ""
                            checked: modelData.on
                            onToggled: on => page.setRule(index, { on: on })
                        }
                        // a time rule's times and days; a Wi-Fi rule's network
                        RowLayout {
                            visible: modelData.when === "time" || modelData.when === "wifi"
                            Layout.leftMargin: 56
                            spacing: 8
                            SetField { visible: modelData.when === "time"; Layout.preferredWidth: 110; placeholder: "19:00"; text: modelData.from; onSubmitted: t => page.setTime(index, "from", t) }
                            Text { visible: modelData.when === "time"; text: "until"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                            SetField { visible: modelData.when === "time"; Layout.preferredWidth: 110; placeholder: "(stay)"; text: modelData.until; onSubmitted: t => page.setTime(index, "until", t) }
                            Repeater {
                                model: modelData.when === "time" ? ["S", "M", "T", "W", "T", "F", "S"] : []
                                delegate: Rectangle {
                                    required property string modelData
                                    required property int index
                                    readonly property bool on: ruleItem.modelData.days.indexOf(index) >= 0
                                    implicitWidth: 30; implicitHeight: 30; radius: 15
                                    color: on ? Theme.accent : SetStyle.card2
                                    Text { anchors.centerIn: parent; text: modelData; color: parent.on ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                                    MouseArea { anchors.fill: parent; onClicked: page.toggleDay(ruleItem.index, parent.index) }
                                }
                            }
                            SetField { visible: modelData.when === "wifi"; Layout.preferredWidth: 240; placeholder: "The Wi-Fi's name"; text: modelData.ssid; onSubmitted: t => page.setRule(ruleItem.index, { ssid: t.trim() }) }
                            SetButton { text: "Take this rule out"; ghost: true; onActivated: page.dropRule(ruleItem.index) }
                        }
                    }
                }
                SetChoice {
                    icon: "plus"; title: "+ Add a rule"
                    sub: "Each one is off until you turn it on"
                    options: [{ value: "", label: "Pick one" }].concat(A.RULE_KINDS.map(k => ({ value: k, label: A.RULE_WORDS[k] })))
                    current: ""
                    onChosen: v => { if (v) page.addRule(v); }
                }
                SetChoice {
                    icon: "bell"; title: "When one matches"
                    sub: "Ask first, or Walk in and tell me (with Undo in the bar). It walks you out to the room you came from when the rule stops."
                    options: [{ value: "ask", label: "Ask first" }, { value: "tell", label: "Walk in and tell me" }]
                    current: page.r ? page.r.ask : "ask"
                    onChosen: v => page.set({ ask: v })
                }
            }

            // ---- Its own desktop (desk-05): the room's desktop of blocks, live; edit it, start from Desk's or a ready-made one
            SetCardGroup {
                title: "Its own desktop"
                RowLayout {
                    Layout.fillWidth: true
                    Layout.margins: 12
                    spacing: 18
                    RoomMini { Layout.preferredWidth: 300; Layout.preferredHeight: 169; room: page.r; showWindows: false }
                    ColumnLayout {
                        spacing: 8
                        SetButton { text: "Edit this desktop"; primary: true; onActivated: { if (SettingsNav.blocks) { SettingsNav.blocks.startEdit("", "", page.r.id); } else SettingsNav.toast("The blocks couldn't load, so there's nothing to edit yet"); } }
                        SetButton { visible: !!page.r && page.r.id !== "default"; text: "Start from Desk's"; onActivated: { if (SettingsNav.blocks) { SettingsNav.blocks.copyDesktop("default", page.r.id); SettingsNav.toast(page.r.name + " starts from Desk's desktop · Undo: Edit this desktop"); } } }
                        SetDropdown {
                            title: "Ready-made ›"
                            options: [{ value: "", label: "Pick one" }, { value: "desk", label: "Desk: clock, calendar, PCs, this PC" }, { value: "couch", label: "Couch: games, music, Remote Play" }]
                            current: ""
                            onChosen: v => { if (v && SettingsNav.blocks) SettingsNav.blocks.useReady(page.r.id, v); }
                        }
                        Text {
                            readonly property var n: { void Activities.seen; return SettingsNav.blocks && page.r ? SettingsNav.blocks.count(page.r.id) : { blocks: 0, pages: 1 }; }
                            text: n.blocks + (n.blocks === 1 ? " block" : " blocks") + " · " + n.pages + (n.pages === 1 ? " page" : " pages")
                            color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                        }
                    }
                }
            }

            // ---- Its own look (the owner, Dec 12, 7:04): each one Same in every room (the default) or Just this room
            SetCardGroup {
                title: "Its own look"
                Text {
                    Layout.fillWidth: true; Layout.margins: 12; wrapMode: Text.Wrap
                    text: "Each one: Same in every room, or Just this room (it starts as what you have now). Walking in changes the look with a ripple of glass; with Reduce motion, a fade."
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                }
                Repeater {
                    model: A.LOOK_GROUPS.filter(g => g.keys.length > 0)
                    delegate: SetChoice {
                        required property var modelData
                        readonly property bool own: !!page.r && !!page.r.look && page.r.look[modelData.id] !== undefined
                        icon: ({ look: "palette", mode: "moon", accent: "palette", wallpaper: "image", bar: "window", dock: "grid", appMenu: "menu", rightClick: "menu", glass: "eye" })[modelData.id] || "dot"
                        title: modelData.name
                        sub: page.lookWords(modelData, own)
                        options: [{ value: "all", label: "Every room" }, { value: "own", label: "Just this room" }]
                        current: own ? "own" : "all"
                        onChosen: v => page.setLookGroup(modelData.id, v === "own")
                    }
                }
                SetRow {
                    icon: "file"; title: "Font and text, and sounds"
                    sub: "The same in every room for now: apps take a new text size only after signing out, so a room can't change it as you walk in"
                }
                SetRow { icon: "palette"; title: "All of Personalization"; chevron: true; onActivated: SettingsNav.openPage("personalization") }
            }

            SetCardGroup {
                title: "This room's own"
                SetChoice {
                    icon: "palette"; title: "Icon"
                    options: ["display", "couch", "car", "pad", "moon", "tv", "home", "film"].map(i => ({ value: i, label: i === "display" ? "Desk" : i === "car" ? "Away" : i === "pad" ? "Game" : i.charAt(0).toUpperCase() + i.slice(1) }))
                    current: page.r ? page.r.icon : "display"
                    onChosen: v => Activities.setIcon(page.r.id, v)
                }
                SetSwitch {
                    icon: "pin"; title: "Its own pinned apps"
                    sub: "Off: the taskbar's pins, the same in every room"
                    checked: !!page.r && !!page.r.pins
                    onToggled: on => Activities.setOwnPins(page.r.id, on)
                }
                SetChoice {
                    icon: "clock"; title: "Recent files"
                    options: A.RECENT.map(m => ({ value: m, label: A.RECENT_WORDS[m] }))
                    current: page.r ? page.r.recent : "own"
                    onChosen: v => Activities.setRecent(page.r.id, v)
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 22
                spacing: 12
                SetButton {
                    text: page.r && page.r.id === Activities.current ? "You're here" : "Walk in now"
                    primary: true
                    enabled: !!page.r && page.r.id !== Activities.current
                    opacity: enabled ? 1 : 0.6
                    onActivated: Activities.switchTo(page.r.id)
                }
                SetButton { text: "Copy this room"; onActivated: page.copyRoom() }
                Item { Layout.fillWidth: true }
                SetButton {
                    text: page.r && page.r.id === "default" ? "Desk stays (it's where Hearth starts)" : "Remove"
                    ghost: true
                    enabled: !!page.r && page.r.id !== "default"
                    opacity: enabled ? 1 : 0.6
                    onActivated: { const id = page.r.id; page.pick = "default"; Activities.remove(id); }
                }
            }
        }
    }

    SetCardGroup {
        title: "Rooms"
        SetSwitch {
            icon: "desktops"; title: "Turn rooms off"
            sub: "One desktop for everything, as before (the 1 2 3 4 desktops come back in the bar; nothing walks you anywhere)"
            checked: Settings.roomsOff
            onToggled: on => Settings.roomsOff = on
        }
    }
    SetCardGroup {
        title: "The desktop's accent"
        SetChoice {
            icon: "palette"; title: "Accent"
            sub: Settings.roomAccent === "own" ? "Your accent everywhere (Personalisation › Colours), whatever room you're in"
                                               : "Each room's colour; a room with none keeps yours"
            options: [{ value: "", label: "Each room's colour" }, { value: "own", label: "My own accent" }]
            current: Settings.roomAccent === "own" ? "own" : ""
            onChosen: v => Settings.roomAccent = v
        }
    }
}
