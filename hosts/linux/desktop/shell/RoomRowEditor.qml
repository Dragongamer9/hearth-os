// What a board 1 row is changed with (Rooms, fully customizable): under the row when you press it. A change here makes
// the setting the room's own (it's kept in the room, activities.json) and is used the next time you walk in, or at once
// when you're in the room. Mantel's own settings (look, bar, glass, sleep…) are changed on their own page while you're in
// the room: from another room, "Walk into Couch and change it" walks you in and opens that page.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "activities.js" as A

ColumnLayout {
    id: ed
    property var row: null
    property var room: null
    property var host: null
    readonly property bool here: !!room && room.id === Activities.current
    readonly property var pc: room ? room.pc : ({})
    readonly property var pcLive: RoomLive.pcNow(room)
    spacing: 6
    Layout.leftMargin: 14
    Layout.rightMargin: 6
    Layout.bottomMargin: 8
    function put(ch) { Activities.put(room.id, ch); }
    function set1(k, v) { const o = {}; o[k] = v; put(o); }
    function appName(id) { void AppEntries.rev; const e = AppEntries.byId(id); return e ? e.name : String(id).replace(/\.desktop$/, ""); }
    readonly property var appOptions: { void AppEntries.rev; return (AppEntries.values || []).filter(e => e.id).map(e => ({ value: e.id, label: e.name })).sort((a, b) => a.label.localeCompare(b.label)); }
    function walkAndOpen(page) { if (!ed.here) Activities.switchTo(room.id); if (page) SettingsNav.openPage(page); }

    Loader {
        Layout.fillWidth: true
        sourceComponent: {
            const r = ed.row;
            if (!r || !ed.room) return null;
            if (r.id === "controller") return controllerC;
            if (r.id === "text") return textC;
            if (r.kind === "group") return pageC;
            switch (r.id) {
            case "blocks": return blocksC;
            case "pins": case "opens": case "startup": return appsC;
            case "windows": case "recent": case "reach": case "power": case "gameMode": case "waited": return choiceC;
            case "sink": case "mic": case "screen": case "display": case "scale": case "icons": case "kbd": case "vpn": return dropC;
            case "notify": return notifyC;
            case "cursor": return cursorC;
            case "shortcuts": return keysC;
            case "defaults": return defaultsC;
            }
            return null;
        }
    }

    // ---- Mantel's own settings: their page, in the room
    Component {
        id: pageC
        ColumnLayout {
            spacing: 6
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                   text: A.rowOwn(ed.room, ed.row.id) ? "Changed on its page while you're in " + ed.room.name + ": the change stays " + ed.room.name + "'s own."
                                                       : "Make it " + ed.room.name + "'s own above (it starts as every room's, so nothing changes), then change it on its page while you're in " + ed.room.name + "." }
            RoomPill { text: ed.here ? "Change it in Settings ›" : "Walk into " + ed.room.name + " and change it ›"; small: true; tint: ed.host.tint; solid: true; onActivated: ed.walkAndOpen(ed.row.page) }
        }
    }
    // Text size: the room's own for Hearth's apps opened in it (hearth_ui reads it), Accessibility's everywhere else
    Component {
        id: textC
        SetChoice {
            inset: true; title: "Text size in " + ed.room.name + "'s apps"
            options: A.TEXT_SIZES.filter(t => t.value > 0).map(t => ({ value: t.value, label: t.label + " (" + Math.round(t.value * 100) + " %)" }))
            current: typeof A.lookOver(ed.room).textScale === "number" ? A.lookOver(ed.room).textScale : 1
            onChosen: v => ed.put({ look: A.setRoomText(ed.room.look, v, ed.host.vals(null)) })
        }
    }
    Component {
        id: controllerC
        ColumnLayout {
            spacing: 6
            SetChoice {
                inset: true; title: "The controller in " + ed.room.name
                options: [{ value: "mouse", label: "Drives the mouse" }, { value: "steam", label: "Steam layout" }, { value: "off", label: "Off" }]
                current: (ed.pc.controller || ed.pcLive.controller).mode
                onChosen: v => ed.put({ controller: { mode: v } })
            }
            RoomPill { text: ed.here ? "Pointer speed in Settings ›" : "Walk into " + ed.room.name + " for its pointer speed ›"; small: true; onActivated: ed.walkAndOpen("controller") }
        }
    }
    Component {
        id: blocksC
        ColumnLayout {
            spacing: 6
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                   text: A.rowOwn(ed.room, "blocks") ? ed.room.name + " has its own desktop blocks." : ed.room.name + " shows Desk's desktop blocks." }
            RoomPill { text: ed.here ? "Edit " + ed.room.name + "'s desktop" : "Walk into " + ed.room.name + " and edit its desktop"; small: true; solid: true; tint: ed.host.tint
                       onActivated: { ed.walkAndOpen(""); if (SettingsNav.settingsApp) SettingsNav.settingsApp.close(); if (SettingsNav.blocks) SettingsNav.blocks.startEdit("", ""); } }
        }
    }
    // ---- a list of apps (bar and dock apps, opens when you walk in, starts with Hearth here)
    Component {
        id: appsC
        ColumnLayout {
            id: al
            readonly property string field: ed.row.id
            readonly property var ids: field === "pins" ? (ed.room.pins || []) : field === "opens" ? (ed.room.opens || []) : (ed.pc.startup || [])
            function save(l) { const o = {}; o[field] = l; ed.put(o); }
            spacing: 6
            Flow {
                Layout.fillWidth: true; spacing: 6
                Repeater {
                    model: al.ids
                    delegate: RoomPill { required property string modelData; required property int index; small: true; text: ed.appName(modelData) + "  ×"; onActivated: al.save(al.ids.filter((x, j) => j !== index)) }
                }
                Text { visible: !al.ids.length; text: al.field === "opens" ? "Nothing opens yet" : al.field === "startup" ? "Nothing starts here yet" : "Nothing pinned yet"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
            }
            SetDropdown { inset: true; title: "Add an app"; options: ed.appOptions; current: ""; onChosen: v => { if (al.ids.indexOf(v) < 0) al.save(al.ids.concat([v])); } }
        }
    }
    // ---- one choice
    Component {
        id: choiceC
        SetChoice {
            inset: true
            readonly property string id: ed.row.id
            title: ed.row.name
            options: id === "windows" ? A.WINDOWS_FROM.map(x => ({ value: x.v, label: x.t }))
                   : id === "recent" ? A.RECENT.map(x => ({ value: x, label: A.RECENT_WORDS[x] }))
                   : id === "reach" ? [{ value: "all", label: "Everyone" }, { value: "family", label: "Family only" }, { value: "none", label: "Nobody" }]
                   : id === "power" ? A.POWER.map(x => ({ value: x, label: A.POWER_WORDS[x] }))
                   : id === "gameMode" ? [{ value: "ask", label: "Asks to open" }, { value: "open", label: "Opens" }, { value: "off", label: "Stays closed" }]
                   : [{ value: "leave", label: "Shown when you leave" }, { value: "centre", label: "Only in the centre" }]
            current: id === "windows" ? ed.room.windows : id === "recent" ? A.recentMode(ed.room) : id === "reach" ? ed.room.reach
                   : id === "power" ? (ed.room.power || "balanced") : id === "gameMode" ? (ed.pc.gameMode || "off") : (ed.pc.waited || "leave")
            onChosen: v => ed.set1(id, v)
        }
    }
    // ---- one drop-down (outputs, screens, modes, scale, themes, keyboard layouts, VPNs)
    Component {
        id: dropC
        ColumnLayout {
            id: dc
            readonly property string id: ed.row.id
            readonly property string scr: RoomLive.screenFor(ed.room)
            readonly property var opts: {
                void RoomLive.outputs; void RoomLive.sinks; void RoomLive.sources; void RoomLive.iconThemes; void RoomLive.vpnNames;
                switch (id) {
                case "sink": return RoomLive.sinks.map(n => ({ value: n.name, label: RoomLive.nodeName(n) }));
                case "mic": return RoomLive.sources.map(n => ({ value: n.name, label: RoomLive.nodeName(n) }));
                case "screen": return Quickshell.screens.map(s => ({ value: s.name, label: (s.model || s.name) + " (" + s.name + ")" }));
                case "display": return RoomLive.modes(scr).map(m => ({ value: m.w + "x" + m.h + "@" + m.r, label: m.w + " × " + m.h + " · " + Math.round(m.r) + " Hz" }));
                case "scale": return [100, 125, 150, 175, 200, 250, 300].map(x => ({ value: x, label: x + " %" }));
                case "icons": return RoomLive.iconThemes.map(t => ({ value: t.id, label: t.name }));
                case "kbd": return ["us", "gb", "ca", "de", "fr", "es", "it", "pt", "br", "nl", "se", "no", "dk", "fi", "pl", "cz", "hu", "ru", "ua", "tr", "jp", "kr"].map(x => ({ value: x, label: x.toUpperCase() }));
                case "vpn": return [{ value: "", label: "Every VPN off" }].concat(RoomLive.vpnNames.map(n => ({ value: n, label: n })));
                }
                return [];
            }
            readonly property var cur: {
                switch (id) {
                case "sink": return ed.room.sink; case "mic": return ed.pc.mic || ""; case "screen": return ed.room.screen;
                case "display": { const d = ed.pc.display; return d ? d.w + "x" + d.h + "@" + d.r : ""; }
                case "scale": return ed.pc.scale || 100; case "icons": return ed.pc.icons || "";
                case "kbd": return ed.pc.kbd ? ed.pc.kbd.layouts[0].layout : ""; case "vpn": return ed.pc.vpn && ed.pc.vpn.on ? ed.pc.vpn.name : "";
                }
                return "";
            }
            spacing: 6
            SetDropdown {
                visible: dc.opts.length > 0
                inset: true
                title: dc.id === "display" ? "Resolution and refresh of " + dc.scr : dc.id === "scale" ? "Scale of " + dc.scr : ed.row.name
                options: dc.opts; current: dc.cur
                onChosen: v => {
                    switch (dc.id) {
                    case "display": { const m = /^(\d+)x(\d+)@([\d.]+)$/.exec(v); if (m) ed.put({ display: { w: +m[1], h: +m[2], r: +m[3] } }); break; }
                    case "kbd": ed.put({ kbd: { layouts: [{ layout: v, variant: "" }] } }); break;
                    case "vpn": ed.put({ vpn: { on: v !== "", name: v } }); break;
                    default: ed.set1(dc.id, v);
                    }
                }
            }
            // nothing to pick from: say why, with a way to read again (red flag 20)
            RowLayout {
                visible: dc.opts.length === 0
                Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                       text: dc.id === "vpn" ? "There's no VPN on this PC yet: add one in Network & internet › VPN." : dc.id === "mic" ? "No microphone is connected." : "Hearth couldn't read the choices for this yet." }
                RoomPill { small: true; text: dc.id === "vpn" ? "Open VPN ›" : "Read again"; onActivated: dc.id === "vpn" ? SettingsNav.openPage("vpn") : RoomLive.refresh() }
            }
            Text { visible: dc.id === "display" || dc.id === "scale"; Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                   text: "When you walk in, the screen changes and asks you to keep it; it goes back by itself after 15 seconds, so it's never left black." }
        }
    }
    Component {
        id: notifyC
        ColumnLayout {
            spacing: 4
            SetChoice { inset: true; title: "Notification sounds"; options: [{ value: "on", label: "On" }, { value: "soft", label: "Soft" }, { value: "off", label: "Off" }]
                        current: (ed.pc.notify || { sound: "on" }).sound; onChosen: v => ed.put({ notify: { sound: v, gamesQuiet: !!(ed.pc.notify && ed.pc.notify.gamesQuiet) } }) }
            SetSwitch { inset: true; title: "Quiet while a game is in front"; checked: !!(ed.pc.notify && ed.pc.notify.gamesQuiet)
                        onToggled: v => ed.put({ notify: { sound: (ed.pc.notify || { sound: "on" }).sound, gamesQuiet: v } }) }
        }
    }
    Component {
        id: cursorC
        ColumnLayout {
            spacing: 4
            readonly property var c: ed.pc.cursor || ed.pcLive.cursor
            SetDropdown { inset: true; title: "Pointer"; options: RoomLive.cursors.map(t => ({ value: t.id, label: t.name })); current: parent.c.theme
                          onChosen: v => ed.put({ cursor: { theme: v, size: parent.c.size } }) }
            SetChoice { inset: true; title: "Size"; options: [{ value: 24, label: "Small" }, { value: 32, label: "Medium" }, { value: 48, label: "Large" }, { value: 64, label: "Largest" }]
                        current: parent.c.size; onChosen: v => ed.put({ cursor: { theme: parent.c.theme, size: v } }) }
        }
    }
    Component {
        id: keysC
        ColumnLayout {
            id: kc
            readonly property var list: ed.pc.shortcuts || []
            property string keys: ""
            property string app: ""
            spacing: 4
            Repeater {
                model: kc.list
                delegate: RowLayout {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    Text { Layout.fillWidth: true; text: A.keysWords(modelData.keys) + " opens " + ed.appName(modelData.app); color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                    RoomPill { small: true; text: "Remove"; onActivated: ed.put({ shortcuts: kc.list.filter((x, j) => j !== index) }) }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                SetField { Layout.preferredWidth: 170; Layout.fillWidth: false; implicitHeight: 40; placeholder: "Super+G"; onTextChanged: kc.keys = text }
                SetDropdown { Layout.fillWidth: true; inset: true; title: "opens"; options: ed.appOptions; current: kc.app; onChosen: v => kc.app = v }
                RoomPill {
                    small: true; text: "Add"; enabled: A.keysFrom(kc.keys) !== "" && kc.app !== ""
                    onActivated: ed.put({ shortcuts: kc.list.filter(x => x.keys !== A.keysFrom(kc.keys)).concat([{ keys: A.keysFrom(kc.keys), app: kc.app }]) })
                }
            }
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                   text: kc.keys && !A.keysFrom(kc.keys) ? "Type keys like Super+G or Ctrl+Alt+T." : "On top of every room's shortcuts; a key used here wins while you're in " + ed.room.name + "." }
        }
    }
    Component {
        id: defaultsC
        ColumnLayout {
            spacing: 2
            Repeater {
                model: RoomLive.kinds.filter(k => A.DEFAULT_KINDS.indexOf(k.kind) >= 0)
                delegate: SetDropdown {
                    required property var modelData
                    Layout.fillWidth: true
                    inset: true; title: modelData.label
                    options: [{ value: "", label: "Every room's (" + (modelData.currentName || "none") + ")" }].concat((modelData.options || []).map(o => ({ value: o.id, label: o.name })))
                    current: ed.pc.defaults && ed.pc.defaults[modelData.kind] ? ed.pc.defaults[modelData.kind] : ""
                    onChosen: v => { const d = Object.assign({}, ed.pc.defaults || {}); if (v) d[modelData.kind] = v; else delete d[modelData.kind]; ed.put({ defaults: Object.keys(d).length ? d : null }); }
                }
            }
            RowLayout {
                visible: RoomLive.kinds.length === 0
                Text { Layout.fillWidth: true; text: "Hearth couldn't read the default apps yet."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                RoomPill { small: true; text: "Read again"; onActivated: RoomLive.refresh() }
            }
        }
    }
}
