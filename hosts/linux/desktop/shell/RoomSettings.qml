// Rooms, fully customizable, board 1: a room's settings (docs/mockups/rooms-fully-custom/desk-1-settings.png; checklist
// docs/mockups/checklists/rooms-fully-custom.md). Every desktop and PC setting is a row (activities.js SETTINGS, 44 rows
// in ten sections), set to Every room or <room>'s own. A room's own rows have its colour as a bar on the left and ↺ to
// put them back to every room's. Filter to only what's the room's own (or only every room's), find a setting, reset the
// whole room. Pressing a row opens what it's changed with (RoomRowEditor.qml). The card under Look and desktop says what
// happens when you change a setting somewhere else while you're in the room, and sets the answer you'd like remembered.
// Every room (room null): the same rows with what every room has, each opening its own Settings page.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "activities.js" as A

ColumnLayout {
    id: rs
    property var room: null                 // the room (an activities.js room), or null for Every room
    property var host: null                 // SetRooms.qml (its view and pick)
    readonly property bool every: !room
    readonly property color tint: room && A.color(room.color) ? room.color : Theme.accent
    readonly property string rn: room ? room.name : "Every room"
    property string filter: "all"
    property string find: ""
    property string openRow: ""
    property bool sureReset: false
    readonly property int own: room ? A.ownCount(room) : 0
    spacing: 14
    Layout.fillWidth: true
    Component.onCompleted: if (!RoomLive.read) RoomLive.refresh()

    // what every room has (desktop.json's values), and this room's own on top
    function everyVals() { const o = {}; for (const k of Settings.keys) o[k] = Settings.globals[k] !== undefined ? Settings.globals[k] : Settings[k]; return o; }
    function vals(r) { return Object.assign(everyVals(), r ? A.lookOver(r) : {}); }
    function ctx(r) {
        void AppEntries.rev;
        const nm = {};
        for (const e of AppEntries.values || []) nm[e.id] = e.name;
        return { settings: vals(r), pc: RoomLive.pcNow(r), names: nm, sinks: RoomLive.sinkNames, sources: RoomLive.sourceNames, screens: RoomLive.screenNames,
                 blocks: r ? blocksWords(r.id) : "" };
    }
    function blocksWords(id) {
        const n = Object.keys(BlockStore.raw).filter(k => k.indexOf("b:" + id + "|desktop|") === 0).length;
        const s = BlockStore.raw["s:" + id + "|desktop"];
        const pages = s && typeof s.pages === "number" ? s.pages : 1;
        return n + " block" + (n === 1 ? "" : "s") + ", " + pages + " page" + (pages === 1 ? "" : "s");
    }
    function setOwn(id, on) {
        if (!room) return;
        const ch = A.setOwn(room, id, on, vals(room), RoomLive.pcNow(room));
        Activities.put(room.id, ch);      // (a key set to undefined comes out of the room: JSON leaves it out)
        if (on) openRow = id;
    }

    // ---- the room tabs (Every room, each room with a dot in its colour when it has settings of its own, + New room)
    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        Flow {
            Layout.fillWidth: true
            spacing: 8
            RoomPill { text: "Every room"; icon: "gear"; on: rs.every; onActivated: rs.host.openRoom("") }
            Repeater {
                model: Activities.list
                delegate: RoomPill {
                    required property var modelData
                    text: modelData.name; icon: modelData.icon
                    on: rs.room && rs.room.id === modelData.id
                    tint: A.color(modelData.color) ? modelData.color : Theme.accent
                    onActivated: rs.host.openRoom(modelData.id)
                    Rectangle { visible: A.ownCount(modelData) > 0 && A.color(modelData.color) !== ""; width: 8; height: 8; radius: 4; color: modelData.color; anchors { right: parent.right; top: parent.top; rightMargin: 4; topMargin: 2 } }
                }
            }
            RoomPill { text: "+ New room"; dashed: true; onActivated: rs.host.newRoom() }
        }
        RoomPill { visible: !rs.every; text: "Edit " + rs.rn + "…"; icon: "edit"; onActivated: rs.host.show("editor") }
        RoomPill { visible: !rs.every && rs.room.id !== Activities.current; text: "Walk in now"; solid: true; tint: rs.tint; onActivated: Activities.switchTo(rs.room.id) }
        Text { visible: !rs.every && rs.room.id === Activities.current; text: "You're here"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
    }

    // ---- the room's name and line, and how many settings are its own
    RowLayout {
        Layout.fillWidth: true
        spacing: 16
        RoomGlyph { room: rs.room; size: 56 }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text { text: rs.rn; color: Theme.text; font.family: Theme.font; font.pixelSize: 34; font.weight: Font.Bold }
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: rs.every ? "What rooms share: a change here reaches every room that doesn't have it as its own." : (rs.room.line ? rs.room.line + " · " : "") + "every setting can be the same as every room, or " + rs.rn + "'s own"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
        }
        Rectangle {
            visible: !rs.every
            Layout.preferredWidth: Math.min(400, rs.width * 0.32)
            implicitHeight: sumCol.implicitHeight + 24
            radius: Theme.r(16); color: SetStyle.card; border.width: 1; border.color: SetStyle.tint(rs.tint, 0.5)
            RowLayout {
                id: sumCol
                anchors { fill: parent; margins: 12 }
                spacing: 12
                Rectangle { width: 16; height: 16; radius: 8; color: rs.tint }
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 2
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: rs.own + " of " + A.SETTINGS.length + " settings are " + rs.rn + "'s own"; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: (A.SETTINGS.length - rs.own) + " follow every room · change one there, it changes here"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                }
            }
        }
    }

    // ---- find, filter, the legend and Reset
    RowLayout {
        Layout.fillWidth: true
        spacing: 10
        SetField { Layout.preferredWidth: Math.min(330, rs.width * 0.3); Layout.fillWidth: false; implicitHeight: 40; placeholder: "Find a setting in " + rs.rn; onTextChanged: rs.find = text }
        Row {
            visible: !rs.every
            spacing: 4
            RoomPill { text: "All " + A.SETTINGS.length; on: rs.filter === "all"; small: true; onActivated: rs.filter = "all" }
            RoomPill { text: rs.rn + "'s own " + rs.own; on: rs.filter === "own"; small: true; onActivated: rs.filter = "own" }
            RoomPill { text: "Every room's " + (A.SETTINGS.length - rs.own); on: rs.filter === "every"; small: true; onActivated: rs.filter = "every" }
        }
        Item { Layout.fillWidth: true }
        Row {
            visible: !rs.every
            spacing: 8
            Rectangle { width: 3; height: 18; radius: 2; color: rs.tint; anchors.verticalCenter: parent.verticalCenter }
            Text { text: rs.rn + "'s own"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
            Text { text: "↺ back to every room's"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; anchors.verticalCenter: parent.verticalCenter }
        }
        RoomPill {
            visible: !rs.every && rs.own > 0
            text: rs.sureReset ? "Press again: every setting back to every room's" : "↺ Reset " + rs.rn + "…"
            small: true
            onActivated: { if (!rs.sureReset) { rs.sureReset = true; sureTimer.restart(); return; } rs.sureReset = false; Activities.put(rs.room.id, A.resetRoom(rs.room)); SettingsNav.toast(rs.rn + " follows every room again (its name, colour, rules and windows stay)"); }
        }
        Timer { id: sureTimer; interval: 4000; onTriggered: rs.sureReset = false }
    }
    // what couldn't be done in this room (red flag 20: says why, with Try again)
    Rectangle {
        visible: !rs.every && RoomPc.problemRoom === rs.room.id && RoomPc.problems.length > 0
        Layout.fillWidth: true
        implicitHeight: probRow.implicitHeight + 20
        radius: Theme.r(14); color: SetStyle.tint(SetStyle.warn, 0.14)
        RowLayout {
            id: probRow
            anchors { fill: parent; margins: 10 }
            Icon { name: "warn"; size: 18; color: SetStyle.warn }
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: RoomPc.problems.join(" · "); color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
            RoomPill { text: "Try again"; small: true; onActivated: RoomPc.retry() }
        }
    }

    // ---- the ten sections in three columns (two on a narrow window, one at 150 % on a handheld)
    GridLayout {
        id: grid
        Layout.fillWidth: true
        columns: rs.width >= 1250 ? 3 : rs.width >= 820 ? 2 : 1
        columnSpacing: 14
        rowSpacing: 14
        readonly property var cols: rs.width >= 1250 ? [["look", "bar"], ["menus", "text", "sound", "reach"], ["display", "power", "keys", "apps"]]
                                   : rs.width >= 820 ? [["look", "bar", "menus", "text", "sound"], ["reach", "display", "power", "keys", "apps"]]
                                   : [["look", "bar", "menus", "text", "sound", "reach", "display", "power", "keys", "apps"]]
        Repeater {
            model: grid.cols
            delegate: Rectangle {
                id: colCard
                required property var modelData
                required property int index
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                Layout.preferredWidth: 1
                implicitHeight: colBody.implicitHeight + 24
                radius: Theme.r(18); color: SetStyle.card; border.width: 1; border.color: SetStyle.tint(Theme.text, 0.06)
                ColumnLayout {
                    id: colBody
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
                    spacing: 2
                    Repeater {
                        model: colCard.modelData
                        delegate: ColumnLayout {
                            id: sec
                            required property string modelData
                            readonly property var rows: A.rowsShown(rs.room, rs.every ? "all" : rs.filter, rs.find).filter(x => x.sec === modelData)
                            readonly property int ownHere: rs.room ? A.sectionRows(modelData).filter(x => A.rowOwn(rs.room, x.id)).length : 0
                            visible: rows.length > 0
                            Layout.fillWidth: true
                            spacing: 2
                            RowLayout {
                                Layout.fillWidth: true; Layout.topMargin: 8; Layout.bottomMargin: 2
                                Text { Layout.fillWidth: true; text: A.sectionName(sec.modelData).toUpperCase(); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4 }
                                Text { visible: !rs.every; text: sec.ownHere + " of " + A.sectionRows(sec.modelData).length + " " + rs.rn + "'s own"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            }
                            Repeater {
                                model: sec.rows
                                delegate: RoomSettingRow { required property var modelData; row: modelData; room: rs.room; host: rs; Layout.fillWidth: true }
                            }
                        }
                    }
                    // board 1's card, under Look and desktop
                    Rectangle {
                        visible: !rs.every && colCard.index === 0
                        Layout.fillWidth: true; Layout.topMargin: 12
                        implicitHeight: askCol.implicitHeight + 28
                        radius: Theme.r(16); color: SetStyle.tint(rs.tint, 0.10); border.width: 1; border.color: SetStyle.tint(rs.tint, 0.35)
                        ColumnLayout {
                            id: askCol
                            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
                            spacing: 8
                            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "Changing a setting anywhere while you're in " + rs.rn; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "Settings and Mantel ask once, on that setting: keep the change"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                            Flow {
                                Layout.fillWidth: true; spacing: 8
                                RoomPill { text: "Just in " + rs.rn; small: true; on: !!rs.room && rs.room.askAnswer === "here"; tint: rs.tint; onActivated: Activities.put(rs.room.id, { askAnswer: "here" }) }
                                RoomPill { text: "In every room"; small: true; on: !!rs.room && rs.room.askAnswer !== "here"; onActivated: Activities.put(rs.room.id, { askAnswer: "every" }) }
                                RoomPill { text: (rs.room && rs.room.dontAsk ? "☑" : "☐") + " Don't ask again"; small: true; onActivated: Activities.put(rs.room.id, { dontAsk: !rs.room.dontAsk }) }
                            }
                            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "A setting that's " + rs.rn + "'s own is changed in " + rs.rn + " only, without asking. Nothing changes by itself: walking out puts every room's values back."
                                   + (rs.room && rs.room.dontAsk ? " Not asking: changes go " + (rs.room.askAnswer === "here" ? "just in " + rs.rn : "to every room") + "." : ""); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                    }
                }
            }
        }
    }
}
