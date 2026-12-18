// Rooms, fully customizable, board 3: switching by itself (docs/mockups/rooms-fully-custom/desk-3-rules.png). One ordered
// list of rules for every room (the higher one wins; drag a rule by its grip, or Left/Right on it with the keyboard or
// controller), each a switch in its room's colour. The rule picked: When (nine kinds) and its details, And also (all
// must be true), Then (walk into a room: Ask first, Walk in and tell me, Just walk in), When it stops (walk back, or
// stay), Never switch while (a game, a call or sharing the screen, typing, a full-screen video), Try now, and what it
// would do right now. Switch rooms by itself and Pause for 1 hour on top; today's timeline at the bottom.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "activities.js" as A

ColumnLayout {
    id: rr
    property var host: null
    property int sel: 0
    property int alsoSel: -1
    property bool adding: false
    property bool readyOpen: false
    property bool alsoOpen: false
    property string tryWords: ""
    readonly property var rules: Activities.rules
    readonly property var sw: Activities.switching
    readonly property var r: rules.length ? rules[Math.min(sel, rules.length - 1)] : null
    readonly property var room: r ? A.find(Activities.list, r.room) : null
    readonly property color tint: room && A.color(room.color) ? room.color : Theme.accent
    readonly property bool paused: sw.pausedUntil > Date.now()
    spacing: 14
    Layout.fillWidth: true
    function setRule(ch) { if (!r) return; Activities.setRules(rules.map((x, i) => i === Math.min(sel, rules.length - 1) ? Object.assign({}, x, ch) : x)); }
    function names() { void AppEntries.rev; const o = {}; for (const e of AppEntries.values || []) o[e.id] = e.name; for (const s of Quickshell.screens) o[s.name] = "The " + (s.model || s.name) + " (" + s.name + ")"; return o; }
    function addRule(kind) {
        const id = "r" + Date.now().toString(36);
        const roomId = Activities.list.length > 1 ? Activities.list[1].id : "default";
        const base = { id: id, room: roomId, when: kind || "screen", on: false, then: "ask" };
        if (kind === "time") { base.from = "19:00"; base.days = []; }
        if (kind === "wifi") base.ssid = RoomSwitch.ssid;
        const g = A.gRule(base, 0);
        Activities.setRules(rules.concat([g]));
        sel = rules.length;
        adding = false;
    }
    function addReady(kind) {
        const g = A.readyRule(kind, Activities.list, "r" + kind + Date.now().toString(36));
        if (!g) return;
        Activities.setRules(rules.concat([g]));
        sel = rules.length;
        readyOpen = false;
        SettingsNav.toast("Added off: turn it on when it looks right");
    }
    function addAlso(kind) {
        const c = A.cond({ when: kind, from: "17:00", place: Object.keys(sw.places || {})[0] || "Home", ssid: RoomSwitch.ssid, device: RoomSwitch.devices[0] || "", plugged: false });
        setRule({ also: r.also.concat([c]) });
        alsoOpen = false;
        alsoSel = r.also.length;
    }
    function tryNow() {
        const s = RoomSwitch.state({});
        tryWords = A.tryWords(r, s, Activities.list, Activities.current);
        if (A.ruleTrue(r, s) && r.room !== Activities.current) Activities.ruleMatched({ rule: r, room: r.room, then: r.then }, r.when);
    }
    onSelChanged: { tryWords = ""; alsoSel = -1; }

    // ---- title, the master switch and Pause
    RowLayout {
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true; spacing: 2
            Text { text: "Rooms › Switching by itself"; color: Theme.text; font.family: Theme.font; font.pixelSize: 30; font.weight: Font.Bold }
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "Rules that walk you into a room, and back out. Nothing switches unless you turned that rule on."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
        }
        ColumnLayout {
            spacing: 6
            SetSwitch { Layout.preferredWidth: 300; title: "Switch rooms by itself"; checked: rr.sw.on; onToggled: v => Activities.setSwitching({ on: v }) }
            RoomPill { Layout.alignment: Qt.AlignRight; small: true; icon: "pause"; text: rr.paused ? "Paused until " + new Date(rr.sw.pausedUntil).toLocaleTimeString(Qt.locale(), "h:mm AP") + " · Resume" : "Pause for 1 hour"; on: rr.paused; tint: "#f2b01e"
                       onActivated: rr.paused ? Activities.resume() : Activities.pauseHour() }
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: rr.width >= 1100 ? 2 : 1
        columnSpacing: 20; rowSpacing: 16
        // ================= the rule list
        ColumnLayout {
            id: listCol
            Layout.fillWidth: true
            Layout.preferredWidth: 42     // (shares with the rule's card 42 : 58; never sized from its own text)
            Layout.minimumWidth: 0
            Layout.alignment: Qt.AlignTop
            spacing: 8
            RowLayout { RoomCaption { text: "Rules · the higher one wins" } Text { text: "drag a rule by its grip to change the order"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 } }
            Repeater {
                model: rr.rules
                delegate: SetBase {
                    id: ruleRow
                    required property var modelData
                    required property int index
                    readonly property var rm: A.find(Activities.list, modelData.room)
                    readonly property color c: rm && A.color(rm.color) ? rm.color : Theme.accent
                    readonly property bool picked: index === Math.min(rr.sel, rr.rules.length - 1)
                    Layout.fillWidth: true
                    implicitHeight: 58
                    radius: Theme.r(14)
                    border.width: picked ? 2 : 1; border.color: picked ? c : SetStyle.tint(Theme.text, 0.06)
                    color: picked ? SetStyle.tint(c, 0.14) : SetStyle.card
                    usesLeftRight: true
                    onAdjusted: d => { const j = index + d; if (j < 0 || j >= rr.rules.length) return; Activities.setRules(A.moveRule(rr.rules, index, j)); rr.sel = j; }
                    // A (Enter) picks the rule; on the rule that's picked it turns it on or off
                    onActivated: { if (picked) Activities.setRules(rr.rules.map((x, i) => i === index ? Object.assign({}, x, { on: !x.on }) : x)); else rr.sel = index; }
                    property real dragY: 0
                    transform: Translate { y: ruleRow.dragY }
                    RowLayout {
                        anchors { fill: parent; leftMargin: 10; rightMargin: 12 }
                        spacing: 10
                        Text { text: "⠿"; color: Theme.muted; font.pixelSize: 20
                               MouseArea {
                                   anchors.fill: parent; anchors.margins: -8; cursorShape: Qt.SizeVerCursor
                                   property real y0: 0
                                   onPressed: m => y0 = mapToItem(listCol, m.x, m.y).y
                                   onPositionChanged: m => ruleRow.dragY = mapToItem(listCol, m.x, m.y).y - y0
                                   onReleased: { const j = Math.max(0, Math.min(rr.rules.length - 1, ruleRow.index + Math.round(ruleRow.dragY / 66))); ruleRow.dragY = 0; if (j !== ruleRow.index) { Activities.setRules(A.moveRule(rr.rules, ruleRow.index, j)); rr.sel = j; } }
                               } }
                        Text { text: String(index + 1); color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                        Rectangle { width: 3; height: 34; radius: 2; color: ruleRow.c }
                        RoomGlyph { room: ruleRow.rm; size: 26 }
                        ColumnLayout {
                            Layout.fillWidth: true; spacing: 0
                            Text { Layout.fillWidth: true; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 15
                                   text: "<b>" + (ruleRow.rm ? ruleRow.rm.name : "?") + "</b>  · " + A.ruleLine2(modelData, rr.names()); textFormat: Text.StyledText }
                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: A.thenLine(modelData); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        Rectangle {
                            width: 48; height: 28; radius: 14
                            color: modelData.on ? ruleRow.c : SetStyle.tint(Theme.text, 0.2)
                            Rectangle { width: 22; height: 22; radius: 11; y: 3; x: modelData.on ? 23 : 3; color: "white"; Behavior on x { NumberAnimation { duration: Settings.reduceMotion ? 0 : Theme.quick; easing.type: Easing.OutCubic } } }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Activities.setRules(rr.rules.map((x, i) => i === ruleRow.index ? Object.assign({}, x, { on: !x.on }) : x)) }
                        }
                    }
                }
            }
            Text { visible: rr.rules.length === 0; Layout.fillWidth: true; wrapMode: Text.Wrap; text: "No rules yet: add one, or start from a ready-made one."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
            RowLayout {
                spacing: 10
                RoomPill { text: "+ Add a rule"; dashed: true; on: rr.adding; onActivated: rr.adding = !rr.adding }
                RoomPill { text: "Ready-made: Game, TV, Away, Bedtime ⌄"; on: rr.readyOpen; onActivated: rr.readyOpen = !rr.readyOpen }
            }
            Flow { visible: rr.adding; Layout.fillWidth: true; spacing: 6; Repeater { model: A.G_KINDS; delegate: RoomPill { required property string modelData; small: true; icon: A.G_ICONS[modelData]; text: A.G_WORDS[modelData]; onActivated: rr.addRule(modelData) } } }
            Flow { visible: rr.readyOpen; Layout.fillWidth: true; spacing: 6; Repeater { model: [["game", "Game: a game starts"], ["tv", "TV: a screen turns on"], ["away", "Away: off home Wi-Fi, on battery"], ["bedtime", "Bedtime: 10:30 PM – 7 AM"]]; delegate: RoomPill { required property var modelData; small: true; text: modelData[1]; onActivated: rr.addReady(modelData[0]) } } }
        }

        // ================= the rule picked
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredWidth: 58
            Layout.minimumWidth: 0
            Layout.alignment: Qt.AlignTop
            visible: !!rr.r
            implicitHeight: det.implicitHeight + 32
            radius: Theme.r(20); color: SetStyle.card; border.width: 1; border.color: SetStyle.tint(Theme.text, 0.08)
            ColumnLayout {
                id: det
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
                spacing: 10
                RowLayout {
                    RoomGlyph { room: rr.room; size: 30 }
                    Text { Layout.fillWidth: true; text: "Rule " + (Math.min(rr.sel, rr.rules.length - 1) + 1) + " · walks you into " + (rr.room ? rr.room.name : ""); color: Theme.text; font.family: Theme.font; font.pixelSize: 20; font.weight: Font.Bold }
                    RoomPill { text: "Try now"; solid: true; tint: "#ffffff"; onActivated: rr.tryNow() }
                }
                RoomCaption { text: "When" }
                GridLayout {
                    Layout.fillWidth: true
                    columns: det.width > 640 ? 3 : 2
                    columnSpacing: 8; rowSpacing: 8
                    Repeater {
                        model: A.G_KINDS
                        delegate: SetBase {
                            required property string modelData
                            readonly property bool on: !!rr.r && rr.r.when === modelData
                            Layout.fillWidth: true; implicitHeight: 42; radius: 12
                            border.width: on ? 2 : 1; border.color: on ? rr.tint : SetStyle.tint(Theme.text, 0.08)
                            color: on ? SetStyle.tint(rr.tint, 0.16) : SetStyle.card2
                            onActivated: { const g = A.gRule(Object.assign(A.ruleJson(rr.r), { when: modelData, ssid: modelData === "wifi" ? RoomSwitch.ssid : rr.r.ssid, from: modelData === "time" && !rr.r.from ? "19:00" : rr.r.from }), 0); g.id = rr.r.id; rr.setRule(g); }
                            RowLayout { anchors { fill: parent; leftMargin: 12 } spacing: 8; Icon { name: A.G_ICONS[parent.parent.modelData]; size: 16; color: Theme.text } Text { Layout.fillWidth: true; elide: Text.ElideRight; text: A.G_WORDS[parent.parent.modelData]; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 } }
                        }
                    }
                }
                RoomCond { Layout.fillWidth: true; cond: rr.r; onChanged: c => rr.setRule(c) }
                RoomCaption { text: "And also (all must be true)" }
                Flow {
                    Layout.fillWidth: true; spacing: 6
                    Repeater {
                        model: rr.r ? rr.r.also : []
                        delegate: RoomPill { required property var modelData; required property int index; small: true; on: true; tint: rr.alsoSel === index ? Qt.lighter(rr.tint, 1.2) : rr.tint
                                             text: A.alsoWords(modelData) + "  ×"
                                             onActivated: rr.alsoSel === index ? rr.setRule({ also: rr.r.also.filter((x, j) => j !== index) }) : rr.alsoSel = index }
                    }
                    RoomPill { small: true; dashed: true; text: "+ Time, day, place, Wi-Fi, device…"; on: rr.alsoOpen; onActivated: rr.alsoOpen = !rr.alsoOpen }
                }
                Text { visible: rr.alsoSel >= 0; text: "Press the chip again to take it out"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                RoomCond { visible: rr.alsoSel >= 0 && !!rr.r && rr.alsoSel < rr.r.also.length; Layout.fillWidth: true; cond: rr.r && rr.alsoSel >= 0 ? rr.r.also[rr.alsoSel] : null
                           onChanged: c => rr.setRule({ also: rr.r.also.map((x, j) => j === rr.alsoSel ? c : x) }) }
                Flow { visible: rr.alsoOpen; Layout.fillWidth: true; spacing: 6; Repeater { model: ["time", "place", "wifi", "device", "power"]; delegate: RoomPill { required property string modelData; small: true; icon: A.G_ICONS[modelData]; text: A.G_WORDS[modelData]; onActivated: rr.addAlso(modelData) } } }
                RoomCaption { text: "Then" }
                RowLayout {
                    spacing: 10
                    Text { text: "Walk into"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                    SetDropdown { Layout.preferredWidth: 260; inset: true; title: ""; options: Activities.list.map(x => ({ value: x.id, label: x.name })); current: rr.r ? rr.r.room : ""; onChosen: v => rr.setRule({ room: v }) }
                    Row { spacing: 2; Repeater { model: A.THEN; delegate: RoomPill { required property string modelData; small: true; text: A.THEN_WORDS[modelData]; on: !!rr.r && rr.r.then === modelData; tint: rr.tint; onActivated: rr.setRule({ then: modelData }) } } }
                }
                RowLayout {
                    spacing: 10
                    Text { text: "When it stops"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                    Row { spacing: 2
                          RoomPill { small: true; tint: "#ffffff"; text: "Walk back to where I was"; on: !!rr.r && rr.r.out; onActivated: rr.setRule({ out: true }) }
                          RoomPill { small: true; tint: "#ffffff"; text: "Stay in " + (rr.room ? rr.room.name : "the room"); on: !!rr.r && !rr.r.out; onActivated: rr.setRule({ out: false }) } }
                }
                RoomCaption { text: "Never switch while" }
                Flow {
                    Layout.fillWidth: true; spacing: 8
                    Repeater {
                        model: [["game", "a game is running"], ["call", "you're in a call or sharing the screen"], ["typing", "you're typing"], ["fullscreen", "a video is full screen"]]
                        delegate: RoomPill { required property var modelData; small: true; text: (rr.sw.never[modelData[0]] ? "☑ " : "☐ ") + modelData[1]
                                             onActivated: { const n = Object.assign({}, rr.sw.never); n[modelData[0]] = !n[modelData[0]]; Activities.setSwitching({ never: n }); } }
                    }
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: nowT.implicitHeight + 20
                    radius: Theme.r(12); color: SetStyle.card2
                    RowLayout {
                        id: nowT
                        anchors { fill: parent; margins: 10 }
                        Rectangle { width: 10; height: 10; radius: 5; color: SetStyle.ok }
                        Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.text; font.family: Theme.font; font.pixelSize: 14
                               text: { void RoomSwitch.ssid; void RoomSwitch.devices; void Activities.current; return rr.tryWords || (rr.r ? A.tryWords(rr.r, RoomSwitch.state({}), Activities.list, Activities.current) : ""); } }
                    }
                }
            }
        }
    }

    // ================= today with these rules
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: tl.implicitHeight + 28
        radius: Theme.r(18); color: SetStyle.card; border.width: 1; border.color: SetStyle.tint(Theme.text, 0.08)
        ColumnLayout {
            id: tl
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
            spacing: 6
            readonly property var segs: { void Activities.rules; void Activities.switching; return A.timeline(Activities.rules, Activities.list, Activities.switching, "default", new Date().getDay()); }
            readonly property real nowFrac: { const d = new Date(); return (d.getHours() * 60 + d.getMinutes()) / 1440; }
            RowLayout { RoomCaption { text: "Today with these rules" } Text { text: "Place comes from your Wi-Fi and your devices, never GPS"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 } }
            Item {
                Layout.fillWidth: true
                implicitHeight: 62
                Repeater {
                    model: tl.segs
                    delegate: Rectangle {
                        required property var modelData
                        readonly property var rm: A.find(Activities.list, modelData.room)
                        x: parent.width * modelData.from / 1440 + 1; y: 16
                        width: Math.max(2, parent.width * (modelData.until - modelData.from) / 1440 - 2); height: 34; radius: 8
                        color: rm && A.color(rm.color) ? rm.color : Theme.accent
                        Text { anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter } width: parent.width - 12; elide: Text.ElideRight; text: parent.rm ? parent.rm.name : ""; color: "white"; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold }
                    }
                }
                Rectangle { x: parent.width * tl.nowFrac; y: 10; width: 2; height: 46; color: "white" }
                Text { x: parent.width * tl.nowFrac - width / 2; y: -4; text: "now"; color: Theme.text; font.family: Theme.font; font.pixelSize: 11 }
            }
            Item {
                Layout.fillWidth: true; implicitHeight: 16
                Repeater { model: 9; delegate: Text { required property int index; x: parent.width * index / 8 - (index === 8 ? width : index === 0 ? 0 : width / 2); text: ["12 AM", "3 AM", "6 AM", "9 AM", "12 PM", "3 PM", "6 PM", "9 PM", "12 AM"][index]; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11 } }
            }
            Flow {
                Layout.fillWidth: true; spacing: 18
                Repeater {
                    model: Activities.today.filter(e => e.why)
                    delegate: Text { required property var modelData; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                                     text: new Date(modelData.at).toLocaleTimeString(Qt.locale(), "h:mm AP") + " · " + modelData.why + ", into " + (A.find(Activities.list, modelData.room) || { name: "?" }).name }
                }
                Text { visible: !Activities.today.some(e => e.why); text: "No rule has walked you anywhere yet today"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
    }
}
