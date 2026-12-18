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
        if (g.id === "text") {
            const f = (v && v.fontFamily !== undefined ? v.fontFamily : Settings.fontFamily) || "the look's font";
            const k = v && typeof v.textScale === "number" ? v.textScale : 0;
            return (own ? "Just this room: " : "Every room: ") + f + " · " + (k > 0 ? Math.round(k * 100) + " %" : "Accessibility's text size");
        }
        const val = k => v && v[k] !== undefined ? v[k] : Settings[k];
        const first = g.keys.map(k => val(k)).filter(x => x !== "" && x !== undefined && x !== null && x !== false)[0];
        return (own ? "Just this room: " : "Every room: ") + (first === undefined ? "the look's own" : String(first));
    }
    // what a look group is in this room (its own values, or every room's) for the previews
    function lookVals(g, own) {
        const v = own ? r.look[g.id] : null, o = {};
        for (const k of g.keys) o[k] = v && v[k] !== undefined ? v[k] : (Settings.globals[k] !== undefined ? Settings.globals[k] : Settings[k]);
        return o;
    }
    function lookValue(group, key) { const g = A.lookGroup(group); const own = !!r && !!r.look && r.look[group] !== undefined; return String(lookVals(g, own)[key] || ""); }
    // Font and Sounds: Just this room keeps it in the room; Every room changes it everywhere (red flag 9: only what you pick)
    function setLookValue(group, key, v) {
        if (!r) return;
        if (r.look && r.look[group] !== undefined) {
            const l = Object.assign({}, r.look); const g = Object.assign({}, l[group]); g[key] = v; l[group] = g; set({ look: l });
            if (r.id === Activities.current) Settings[key] = v;
        } else Settings[key] = v;
    }
    function setRoomText(k) {
        if (!r) return;
        const now = { fontFamily: Settings.globals.fontFamily !== undefined && r.id !== Activities.current ? Settings.globals.fontFamily : Settings.fontFamily };
        const l = A.setRoomText(r.look, k, now);
        if (JSON.stringify(l) !== JSON.stringify(r.look)) set({ look: l });
    }
    function setLookGroup(group, own) {
        if (!r) return;
        // "Just this room" starts as what you have now (the room-wide values, or this room's own while you're in it)
        const now = {};
        for (const k of (A.lookGroup(group) || { keys: [] }).keys) now[k] = Settings.globals[k] !== undefined && r.id !== Activities.current ? Settings.globals[k] : Settings[k];
        set({ look: A.setLookGroup(r.look, group, own, now) });
    }
    // ---- desk-05's parts: the room's bar apps, who comes through, its screen read live
    readonly property var barApps: r ? (r.pins || DeskState.pins || []) : []
    function setBarApps(l) { if (r) set({ pins: l }); }
    property bool addingBar: false
    property string barFind: ""
    readonly property var barCandidates: { void AppEntries.rev; const q = barFind.toLowerCase(); return (AppEntries.values || []).filter(e => !e.noDisplay && barApps.indexOf(e.id) < 0 && (!q || e.name.toLowerCase().indexOf(q) >= 0)).sort((a, b) => a.name.localeCompare(b.name)).slice(0, 24); }
    property bool addingThrough: false
    property string throughName: ""
    function addThrough(e) { if (!r) return; if (r.through.some(x => x.kind === e.kind && (x.name || x.id) === (e.name || e.id))) return; set({ through: r.through.concat([e]) }); }
    function dropThrough(i) { if (r) set({ through: r.through.filter((x, j) => j !== i) }); }
    function toggleMentions(i) { if (r) set({ through: r.through.map((x, j) => j === i && x.kind === "app" ? Object.assign({}, x, { mentions: !x.mentions }) : x) }); }
    readonly property var scr: { const n = r && r.screen ? r.screen : ""; return (n ? Quickshell.screens.find(x => x.name === n) : null) || (n ? null : MainScreen.screen); }
    function resWords(s) { if (!s) return ""; const w = Math.round(s.width * s.devicePixelRatio), h = Math.round(s.height * s.devicePixelRatio); return (w >= 3840 ? "4K" : w >= 2560 ? "1440p" : w >= 1920 ? "1080p" : w + "×" + h) + " · text " + Math.round(s.devicePixelRatio * 100) + " %"; }
    readonly property real leftVol: { void Activities.raw; const a = r ? Activities.raw["act:" + r.id] : null; return a && typeof a.vol === "number" ? a.vol : -1; }
    property bool sureRemove: false
    Timer { id: sureRemoveTimer; interval: 4000; onTriggered: page.sureRemove = false }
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
            Layout.minimumWidth: 200   // (150 % and the 1280x800 handheld squeezed it until "Desk" was only "…" beside "here")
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
                spacing: 16
                Icon { Layout.alignment: Qt.AlignTop; Layout.topMargin: 6; name: page.r ? page.r.icon : "display"; size: 52; color: Theme.text }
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
                // its colour: one of seven, the picked one ringed (desk-05)
                Row {
                    Layout.alignment: Qt.AlignTop
                    spacing: 12
                    Repeater {
                        model: A.ROOM_COLORS
                        delegate: SetBase {
                            required property var modelData
                            readonly property bool on: page.r && (page.r.color || "") === modelData
                            width: 44; height: 44; radius: 22
                            color: "transparent"
                            Accessible.name: modelData === "" ? "The look's own colour" : "Colour " + modelData
                            onActivated: page.set({ color: modelData })
                            Rectangle {   // the ring around the picked one
                                anchors.fill: parent; radius: width / 2; color: "transparent"
                                visible: parent.on; border.width: 3; border.color: Theme.text
                            }
                            Rectangle {
                                anchors.centerIn: parent
                                width: 32; height: width; radius: width / 2
                                color: modelData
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
                SetChoice {
                    icon: "fan"; title: "Fan and power"
                    sub: page.r && page.r.power ? A.POWER_WORDS[page.r.power] + " while you're here (also from Game Mode's Quick Access)" : "As it is: this room doesn't change it"
                    options: [{ value: "", label: "As it is" }, { value: "power-saver", label: "Quiet" }, { value: "balanced", label: "Balanced" }, { value: "performance", label: "Performance" }]
                    current: page.r ? page.r.power : ""
                    onChosen: v => page.set({ power: v })
                }
            }

            // ---- Bar and dock (desk-05): this room's apps in the bar as chips, + to add; its own or Desk's
            SetCardGroup {
                title: "Bar and dock"
                Flow {
                    Layout.fillWidth: true; Layout.margins: 12
                    spacing: 10
                    Repeater {
                        model: page.barApps
                        delegate: Rectangle {
                            id: barChip
                            required property string modelData
                            readonly property var e: { void AppEntries.rev; return AppEntries.byId(modelData); }
                            width: bcRow.implicitWidth + 24; height: 46; radius: 23
                            color: Qt.rgba(1, 1, 1, 0.1); border.width: 1; border.color: Theme.line
                            Row {
                                id: bcRow; anchors.centerIn: parent; spacing: 8
                                AppIcon { anchors.verticalCenter: parent.verticalCenter; appId: barChip.modelData; icon: barChip.e ? barChip.e.icon : ""; size: 28 }
                                Text { anchors.verticalCenter: parent.verticalCenter; text: barChip.e ? barChip.e.name : page.appName(barChip.modelData); color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                                SetBase {
                                    visible: !!page.r && !!page.r.pins
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 24; height: 24; radius: 12; color: Qt.rgba(1, 1, 1, 0.14)
                                    Accessible.name: "Take " + (barChip.e ? barChip.e.name : "it") + " out of " + (page.r ? page.r.name : "") + "'s bar"
                                    onActivated: page.setBarApps(page.barApps.filter(x => x !== barChip.modelData))
                                    Text { anchors.centerIn: parent; text: "−"; color: Theme.text; font.pixelSize: 15; font.bold: true }
                                }
                            }
                        }
                    }
                    SetBase {
                        width: 46; height: 46; radius: 23; color: Qt.rgba(1, 1, 1, 0.1)
                        Accessible.name: "Add an app to " + (page.r ? page.r.name : "") + "'s bar"
                        onActivated: { if (!page.r.pins) Activities.setOwnPins(page.r.id, true); page.addingBar = !page.addingBar; }
                        Text { anchors.centerIn: parent; text: "+"; color: Theme.text; font.pixelSize: 22 }
                    }
                }
                ColumnLayout {
                    visible: page.addingBar
                    Layout.fillWidth: true; Layout.leftMargin: 12; Layout.rightMargin: 12
                    spacing: 6
                    SetField { Layout.fillWidth: true; placeholder: "Find an app"; onTextChanged: page.barFind = text }
                    Flow {
                        Layout.fillWidth: true; spacing: 8
                        Repeater {
                            model: page.barCandidates
                            delegate: SetButton { required property var modelData; text: "+ " + modelData.name; onActivated: { page.setBarApps(page.barApps.concat([modelData.id])); } }
                        }
                    }
                }
                RowLayout {
                    Layout.fillWidth: true; Layout.margins: 12
                    spacing: 10
                    SetButton { text: "Its own apps"; primary: !!page.r && !!page.r.pins; onActivated: Activities.setOwnPins(page.r.id, true) }
                    SetButton { text: "Same as Desk"; primary: !!page.r && !page.r.pins; onActivated: { Activities.setOwnPins(page.r.id, false); page.addingBar = false; } }
                    Item { Layout.fillWidth: true }
                    // the TV's own bar (desk-09's Screens › The TV): bigger icons there, for the couch
                    SetBase {
                        implicitWidth: tvT.implicitWidth + 24; implicitHeight: 40; radius: 20; color: "transparent"
                        Accessible.name: tvT.text
                        onActivated: Settings.barTv = Settings.barTv === "big" ? "" : "big"
                        Text { id: tvT; anchors.centerIn: parent; text: "Bigger icons on the TV: " + (Settings.barTv === "big" ? "on" : "off"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                    }
                }
            }

            // ---- Who can reach you (desk-05): Family only lets its people and apps through; everything else waits
            SetCardGroup {
                title: "Who can reach you"
                SetChoice {
                    icon: "bell-off"; title: page.r && page.r.reach === "family" ? "Family only" : page.r && page.r.reach === "none" ? "Nobody" : "Everyone"
                    sub: page.r && page.r.reach !== "all" ? "everything else waits ›" : "Everything comes through"
                    options: [{ value: "all", label: "Everyone" }, { value: "family", label: "Family only" }, { value: "none", label: "Nobody" }]
                    current: page.r ? page.r.reach : "all"
                    onChosen: v => page.set({ reach: v })
                }
                Flow {
                    visible: !!page.r && page.r.reach === "family"
                    Layout.fillWidth: true; Layout.margins: 12
                    spacing: 10
                    Repeater {
                        model: page.r ? page.r.through : []
                        delegate: Rectangle {
                            id: thChip
                            required property var modelData
                            required property int index
                            width: thRow.implicitWidth + 24; height: 42; radius: 21
                            color: Qt.rgba(1, 1, 1, 0.1); border.width: 1; border.color: Theme.line
                            Row {
                                id: thRow; anchors.centerIn: parent; spacing: 8
                                Icon { anchors.verticalCenter: parent.verticalCenter; name: thChip.modelData.kind === "person" ? "user" : "bell"; size: 16; color: Theme.text }
                                SetBase {
                                    anchors.verticalCenter: parent.verticalCenter
                                    implicitWidth: thT.implicitWidth; implicitHeight: 30; color: "transparent"
                                    Accessible.name: thChip.modelData.kind === "app" ? (thChip.modelData.mentions ? "Let everything from it through" : "Only mentions") : thT.text
                                    onActivated: page.toggleMentions(thChip.index)
                                    Text { id: thT; anchors.centerIn: parent; text: A.throughWords(thChip.modelData); color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                                }
                                SetBase {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 22; height: 22; radius: 11; color: Qt.rgba(1, 1, 1, 0.14)
                                    Accessible.name: "Take " + thT.text + " off"
                                    onActivated: page.dropThrough(thChip.index)
                                    Text { anchors.centerIn: parent; text: "×"; color: Theme.text; font.pixelSize: 14 }
                                }
                            }
                        }
                    }
                    SetButton { text: "+ Person or app"; onActivated: page.addingThrough = !page.addingThrough }
                }
                ColumnLayout {
                    visible: page.addingThrough && !!page.r && page.r.reach === "family"
                    Layout.fillWidth: true; Layout.leftMargin: 12; Layout.rightMargin: 12
                    spacing: 6
                    RowLayout {
                        Layout.fillWidth: true
                        SetField { id: personField; Layout.fillWidth: true; placeholder: "A person's name, as their messages show it (Mom)"; onSubmitted: t => { if (t.trim()) { page.addThrough({ kind: "person", name: t.trim() }); text = ""; } } }
                        SetButton { text: "Add person"; onActivated: { if (personField.text.trim()) { page.addThrough({ kind: "person", name: personField.text.trim() }); personField.text = ""; } } }
                    }
                    Text { text: "Or an app:"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    Flow {
                        Layout.fillWidth: true; spacing: 8
                        Repeater {
                            model: { void AppEntries.rev; return ["Hearth Helper"].concat((AppEntries.values || []).filter(e => !e.noDisplay).map(e => e.name)).filter((n, i, l) => l.indexOf(n) === i).slice(0, 30); }
                            delegate: SetButton { required property string modelData; text: "+ " + modelData; onActivated: page.addThrough({ kind: "app", id: modelData, name: modelData, mentions: false }) }
                        }
                    }
                }
                Text {
                    Layout.fillWidth: true; Layout.margins: 12; wrapMode: Text.Wrap
                    // how many waited in this room so far (read from the notification history, never remembered)
                    readonly property int waitedHere: { const n = page.r ? page.r.name : ""; return (DeskState.history || []).filter(h => h.held === true && h.room === n && new Date(h.time).getTime() > DeskState.waitSeen).length; }
                    text: "Hearth's own warnings always come through\nWhen you leave " + (page.r ? page.r.name : "") + ": \u201c" + (waitedHere > 0 ? waitedHere : "N") + " waited for you\u201d in the notification center"
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                }
            }

            // ---- Picture and sound (desk-05): the screen it sends its picture to, read live; its sound; night light
            SetCardGroup {
                title: "Picture and sound"
                SetRow {
                    icon: "tv"
                    title: page.scr ? (page.scr.model || page.scr.name) + " (" + page.scr.name + ")" : (page.r && page.r.screen ? page.r.screen : "This PC's main screen")
                    sub: page.scr ? page.resWords(page.scr) + " · " + (page.r && page.r.screen ? "the TV's own picture mode" : "as it is") : "Not connected now: the main screen is used until it is"
                    chip: page.scr ? "connected now" : "not connected"; chipKind: page.scr ? "ok" : "warn"
                }
                SetDropdown {
                    icon: "tv"; title: "Picture goes to"; sub: page.screenWords(page.r ? page.r.screen : "")
                    options: [{ value: "", label: "As it is" }].concat(Quickshell.screens.filter(s => !MainScreen.isCooler(s)).map(s => ({ value: s.name, label: (s.model || s.name) + " (" + s.name + ")" })))
                    current: page.r ? page.r.screen : ""
                    onChosen: v => page.set({ screen: v })
                }
                SetDropdown {
                    icon: "vol"; title: page.r && page.r.sink ? "Sound to " + page.sinkWords(page.r.sink).split(" · ")[0] : "Sound goes to"
                    sub: page.r && page.r.sink ? "volume as you left it" + (page.leftVol >= 0 ? ": " + Math.round(page.leftVol * 100) + " %" : " (set once you've been here)") : page.sinkWords("")
                    options: [{ value: "", label: "Where it is now" }].concat(page.sinks.map(s => ({ value: s.name, label: s.description || s.nickname || s.name })))
                    current: page.r ? page.r.sink : ""
                    onChosen: v => page.set({ sink: v })
                }
                SetSwitch {
                    icon: "moon"; title: "Night light here"
                    sub: "from " + Settings.nightFrom + " while you're here (your times in Display › Night light)"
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
                // each one with a live preview of what it is in this room (desk-05), Every room / Just this room
                Repeater {
                    model: A.LOOK_GROUPS.filter(g => g.keys.length > 0)
                    delegate: RowLayout {
                        id: lookRow
                        required property var modelData
                        readonly property bool own: !!page.r && !!page.r.look && page.r.look[modelData.id] !== undefined
                        readonly property var vals: page.lookVals(modelData, own)
                        Layout.fillWidth: true
                        spacing: 0
                        LookSwatch { Layout.leftMargin: 12; group: lookRow.modelData.id; v: lookRow.vals }
                        SetChoice {
                            Layout.fillWidth: true
                            title: lookRow.modelData.name
                            sub: page.lookWords(lookRow.modelData, lookRow.own)
                            options: [{ value: "all", label: "Every room" }, { value: "own", label: "Just this room" }]
                            current: lookRow.own ? "own" : "all"
                            onChosen: v => page.setLookGroup(lookRow.modelData.id, v === "own")
                        }
                    }
                }
                // Font and text, Sounds: picked here (the rest in Personalization while you're in the room)
                SetDropdown {
                    icon: "file"; title: "Font"
                    sub: "Mantel's own text in " + (page.r ? page.r.name : "this room")
                    options: [{ value: "", label: "The look's own" }, { value: "Inter", label: "Inter" }, { value: "Noto Sans", label: "Noto Sans" }, { value: "Cantarell", label: "Cantarell" }, { value: "DejaVu Sans", label: "DejaVu Sans" }]
                    current: page.lookValue("text", "fontFamily")
                    onChosen: v => page.setLookValue("text", "fontFamily", v)
                }
                SetDropdown {
                    icon: "file"; title: "Text size"
                    sub: "Apps you open in " + (page.r ? page.r.name : "this room") + " use it; Mantel's own text keeps its size"
                    options: A.TEXT_SIZES
                    current: page.r && page.r.look && page.r.look.text && typeof page.r.look.text.textScale === "number" ? page.r.look.text.textScale : 0
                    onChosen: v => page.setRoomText(v)
                }
                SetDropdown {
                    icon: "vol"; title: "Sounds"
                    sub: "Hearth's, the system's (freedesktop) or none, " + (page.r && page.r.look && page.r.look.sounds ? "just in this room" : "in every room")
                    options: [{ value: "", label: "Sound's own choice" }, { value: "hearth", label: "Hearth's" }, { value: "freedesktop", label: "The system's" }, { value: "off", label: "None" }]
                    current: page.lookValue("sounds", "soundSet")
                    onChosen: v => page.setLookValue("sounds", "soundSet", v)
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
                // desk-05: whether the room is in quick settings' room list (the room you're in always is)
                SetButton {
                    text: page.r && page.r.quick === false ? "Show in Quick settings" : "Shown in Quick settings ✓"
                    onActivated: { page.set({ quick: page.r.quick === false }); SettingsNav.toast(page.r.name + (page.r.quick === false ? " is in Quick settings" : " is out of Quick settings (still in Where are you?)")); }
                }
                Item { Layout.fillWidth: true }
                // Remove Couch…: press twice (it asks once more); Desk can't go
                SetButton {
                    text: page.r && page.r.id === "default" ? "Desk stays (it's where Hearth starts)" : page.sureRemove ? "Sure? Remove " + page.r.name : "Remove " + (page.r ? page.r.name : "") + "…"
                    ghost: !page.sureRemove
                    enabled: !!page.r && page.r.id !== "default"
                    opacity: enabled ? 1 : 0.6
                    onActivated: {
                        if (!page.sureRemove) { page.sureRemove = true; sureRemoveTimer.restart(); return; }
                        page.sureRemove = false;
                        const id = page.r.id; page.pick = "default"; Activities.remove(id);
                    }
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
