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

            SetCardGroup {
                title: "Hearth walks in for you when"
                SetSwitch {
                    icon: "pad"; title: "A controller wakes up"
                    checked: !!page.r && page.r.auto.controller
                    onToggled: on => page.set({ auto: Object.assign({}, page.r.auto, { controller: on }) })
                }
                SetSwitch {
                    icon: "tv"; title: "The TV turns on"
                    sub: page.r && page.r.screen ? "When " + page.r.screen + " comes on" : "When a screen comes on (pick one in Picture goes to)"
                    checked: !!page.r && page.r.auto.tv
                    onToggled: on => page.set({ auto: Object.assign({}, page.r.auto, { tv: on }) })
                }
                SetSwitch {
                    icon: "clock"; title: "After a time of day"
                    sub: page.r && page.r.auto.time ? "At " + page.r.auto.time : "Off"
                    checked: !!page.r && page.r.auto.time !== ""
                    onToggled: on => page.set({ auto: Object.assign({}, page.r.auto, { time: on ? (Settings.nightFrom || "21:00") : "" }) })
                }
                SetField {
                    visible: !!page.r && page.r.auto.time !== ""
                    Layout.leftMargin: 56
                    Layout.maximumWidth: 200
                    placeholder: "21:00"
                    text: page.r ? page.r.auto.time : ""
                    onSubmitted: t => { if (/^([01]\d|2[0-3]):[0-5]\d$/.test(t.trim())) page.set({ auto: Object.assign({}, page.r.auto, { time: t.trim() }) }); else SettingsNav.toast("Type a time like 21:00"); }
                }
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
