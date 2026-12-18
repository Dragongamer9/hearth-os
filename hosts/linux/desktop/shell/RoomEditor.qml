// Rooms, fully customizable, board 2: the room editor (docs/mockups/rooms-fully-custom/desk-2-editor.png). Its name and
// line; an icon (28 to pick from, your own picture, or letters; Find an icon); any colour (twelve swatches, #hex, or the
// look's own accent) and where that colour shows; its place in the list (Super+N follows it); whether it shows in Quick
// settings, Where are you? and the app menu. Duplicate (everything, only its settings, or an empty room). Export it as a
// .hearthroom file, send it to one of your devices, or copy a share code, choosing what goes in (people and Wi-Fi names
// and places stay on this PC unless ticked). Import a room, or start from a ready-made one. Changes save as you make them.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "activities.js" as A

ColumnLayout {
    id: re
    property var room: null
    property var host: null
    readonly property color tint: room && A.color(room.color) ? room.color : Theme.accent
    readonly property string rn: room ? room.name : ""
    property string dupMode: "all"
    property var ticks: A.exportTicks(null)
    property string iconFind: ""
    property bool findingIcon: false
    property bool lettersOn: false
    property string hexText: ""
    property bool sureRemove: false
    property string note: ""
    property bool importing: false
    property string code: ""
    property var peers: []
    property bool sending: false
    spacing: 14
    Layout.fillWidth: true
    function put(ch) { if (room) Activities.put(room.id, ch); }
    function say(t) { note = t; SettingsNav.toast(t); }
    RoomJob { id: job }
    RoomJob { id: job2 }
    Component.onCompleted: job2.go(["python3", Quickshell.shellDir + "/hearth-link-settings", "status"], (c, out) => {
        try { const st = JSON.parse(out); re.peers = (st.peers || []).filter(p => !p.relation || p.relation === "mine"); } catch (e) { re.peers = []; }
    })

    // ---- the file chooser (kdialog or zenity); none: the file goes to Documents/Hearth rooms
    function chooser(save, title, start, filter) {
        const k = save ? "--getsavefilename" : "--getopenfilename";
        const z = save ? "--save --confirm-overwrite" : "";
        return ["sh", "-c", "if command -v kdialog >/dev/null; then kdialog --title \"$1\" " + k + " \"$2\" \"$3\"; elif command -v zenity >/dev/null; then zenity --file-selection " + z + " --title=\"$1\" --filename=\"$2\"; else exit 3; fi", "sh", title, start, filter];
    }
    function saveFile() {
        const obj = Activities.exportOf(room.id, ticks);
        const home = Quickshell.env("HOME");
        job.go(chooser(true, "Save " + rn + " as a file", home + "/Documents/" + A.fileName(rn), "*.hearthroom"), (c, out) => {
            let path = out.trim();
            if (c === 3) path = home + "/Documents/Hearth rooms/" + A.fileName(rn);
            else if (c !== 0 || !path) return;
            job.go(["sh", "-c", "mkdir -p \"$(dirname \"$1\")\" && printf '%s' \"$HEARTH_INPUT\" > \"$1.tmp\" && mv \"$1.tmp\" \"$1\"", "sh", path], (c2) => {
                re.say(c2 === 0 ? rn + " is saved as " + path : "Couldn't save " + path + ": check the folder is yours and has room, then Save again");
            }, { HEARTH_INPUT: JSON.stringify(obj, null, 1) });
        });
    }
    function copyCode() {
        const c = A.shareCode(Activities.exportOf(room.id, ticks));
        Quickshell.execDetached(["sh", "-c", "printf '%s' \"$1\" | wl-copy", "sh", c]);
        say("The share code is copied: paste it into Import a room on the other PC");
    }
    function sendTo(peer) {
        sending = true;
        const obj = JSON.stringify(Activities.exportOf(room.id, ticks));
        job.go(["hearth-link", "on", peer.id, "--what", "Add the room " + rn, "--", "hearth-mantel-ipc", "call", "activities", "importRoom", obj], (c, out, err) => {
            re.sending = false;
            let r = null; try { r = JSON.parse(out.trim()); } catch (e) { r = null; }
            re.say(c === 0 && r && !r.error ? rn + " is on " + peer.name + " now (as " + r.name + ")" : "Couldn't send " + rn + " to " + peer.name + ": " + ((r && r.error) || err.trim() || "its desktop isn't open") + ". Try again when it's on Mantel");
        });
    }
    // ---- import: a file, a share code, or one of your devices
    function importObj(o) {
        const r = Activities.importRoom(o);
        if (r.error) { say(r.error); return; }
        importing = false;
        say(r.name + " came in · its rules are off until you turn them on" + (r.missing.length ? " · get " + r.missing.length + " of its apps from the Hearth Store" : ""));
        host.openRoom(r.id); host.show("editor");
    }
    function importFile() {
        job.go(chooser(false, "Import a room", Quickshell.env("HOME") + "/Documents", "*.hearthroom"), (c, out) => {
            if (c === 3) { re.say("There's no file chooser on this PC: paste a share code instead"); return; }
            const path = out.trim(); if (c !== 0 || !path) return;
            job.go(["cat", path], (c2, text) => { let o = null; try { o = JSON.parse(text); } catch (e) { o = null; } if (c2 !== 0) re.say("Couldn't read " + path); else re.importObj(o); });
        });
    }
    function importFromPeer(peer) {
        job.go(["hearth-link", "on", peer.id, "--", "hearth-mantel-ipc", "call", "activities", "exportRoom", rn], (c, out, err) => {
            let o = null; try { o = JSON.parse(out.trim()); } catch (e) { o = null; }
            if (c !== 0 || !o) re.say("Couldn't bring a room from " + peer.name + ": " + (err.trim() || "its desktop isn't open") + ". Try again when it's on Mantel");
            else re.importObj(o);
        });
    }
    readonly property var iconShown: A.ROOM_ICONS.filter(i => !iconFind || i.indexOf(iconFind.toLowerCase()) >= 0)

    RowLayout {
        Layout.fillWidth: true
        Icon { name: "edit"; size: 22; color: Theme.text }
        Text { Layout.fillWidth: true; text: "Edit room · " + re.rn; color: Theme.text; font.family: Theme.font; font.pixelSize: 26; font.weight: Font.Bold }
        Text { text: "Changes save as you make them"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
    }
    GridLayout {
        Layout.fillWidth: true
        columns: re.width >= 1100 ? 2 : 1
        columnSpacing: 26; rowSpacing: 18

        // ================= left: how it looks, its place, where it shows
        ColumnLayout {
            Layout.preferredWidth: re.width >= 1100 ? 440 : -1
            Layout.fillWidth: re.width < 1100
            Layout.alignment: Qt.AlignTop
            spacing: 10
            RoomCaption { text: "How it looks" }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: width * 0.58
                radius: Theme.r(18)
                gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: Qt.darker(re.tint, 1.15) } GradientStop { position: 1; color: Qt.lighter(re.tint, 1.15) } }
                Rectangle { x: parent.width * 0.05; y: parent.height * 0.08; width: parent.width * 0.2; height: parent.height * 0.3; radius: 8; color: Qt.rgba(1, 1, 1, 0.25) }
                Rectangle { x: parent.width * 0.27; y: parent.height * 0.08; width: parent.width * 0.32; height: parent.height * 0.3; radius: 8; color: Qt.rgba(1, 1, 1, 0.25) }
                Rectangle { x: parent.width * 0.62; y: parent.height * 0.08; width: parent.width * 0.2; height: parent.height * 0.6; radius: 8; color: Qt.rgba(1, 1, 1, 0.25) }
                Rectangle { x: parent.width * 0.05; y: parent.height * 0.42; width: parent.width * 0.2; height: parent.height * 0.22; radius: 8; color: Qt.rgba(1, 1, 1, 0.25) }
                Rectangle {
                    anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: parent.height * 0.06 }
                    width: parent.width * 0.62; height: parent.height * 0.1; radius: height / 2; color: Qt.rgba(1, 1, 1, 0.3)
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        Rectangle { width: 60; height: 14; radius: 7; color: re.room && re.room.colorOn.bar ? re.tint : Qt.rgba(1, 1, 1, 0.6) }
                        Repeater { model: 5; Rectangle { width: 16; height: 14; radius: 3; color: Qt.rgba(1, 1, 1, 0.55) } }
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: prevCol.implicitHeight + 24
                radius: Theme.r(16); color: SetStyle.card; border.width: 2; border.color: re.room && re.room.colorOn.bar ? re.tint : SetStyle.tint(Theme.text, 0.1)
                ColumnLayout {
                    id: prevCol
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
                    spacing: 2
                    RowLayout { spacing: 8; Rectangle { width: 12; height: 12; radius: 6; color: re.tint } RoomGlyph { room: re.room; size: 24 } Text { text: re.rn; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.Bold } }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: (re.room && re.room.line ? re.room.line + " · " : "") + "in Where are you?"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    Text { Layout.fillWidth: true; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                           text: { const l = Activities.rules.filter(r => r.room === (re.room ? re.room.id : "") && r.on); return l.length ? "Walks in: " + l.map(r => A.condWords(r).toLowerCase()).join(" · ") + " · " + A.thenLine(l[0]).split(" · ")[0] : "No rules walk you in yet"; } }
                }
            }
            RowLayout { Text { text: "In the bar"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 } RoomPill { text: re.rn + " ⌄"; icon: re.room ? re.room.icon : ""; on: true; tint: re.room && re.room.colorOn.bar ? re.tint : Theme.accent; small: true; onActivated: Activities.openSwitcher() } }

            RoomCaption { text: "Place in the list" }
            Flow {
                Layout.fillWidth: true; spacing: 6
                Repeater {
                    model: Activities.list
                    delegate: RoomPill { required property var modelData; required property int index; small: true; icon: modelData.icon; text: String(index + 1); on: re.room && modelData.id === re.room.id; tint: re.tint
                                         onActivated: if (re.room && modelData.id !== re.room.id && re.room.id !== "default") Activities.moveRoom(re.room.id, 0, Math.max(0, index - 1)) }
                }
            }
            RowLayout {
                spacing: 10
                RoomPill { text: "◀ Earlier"; small: true; enabled: !!re.room && re.room.id !== "default" && A.placeOf(Activities.list, re.room.id) > 2; onActivated: Activities.moveRoom(re.room.id, -1) }
                RoomPill { text: "Later ▶"; small: true; enabled: !!re.room && re.room.id !== "default" && A.placeOf(Activities.list, re.room.id) < Activities.list.length; onActivated: Activities.moveRoom(re.room.id, 1) }
                Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                       text: re.room && re.room.id === "default" ? "Desk is always first: it's where Hearth starts" : (A.superWords(Activities.list, re.room ? re.room.id : "") || "Past 9: no Super key") + " walks into " + re.rn + " · or drag it in Rooms" }
            }
            RoomCaption { text: "Where it shows" }
            SetSwitch { title: "In Quick settings' rooms"; checked: !!re.room && re.room.quick; onToggled: v => re.put({ quick: v }) }
            SetSwitch { title: "In Where are you?"; checked: !!re.room && re.room.inSwitcher; onToggled: v => re.put({ inSwitcher: v }) }
            SetSwitch { title: "In the app menu's In this room"; checked: !!re.room && re.room.inMenu; onToggled: v => re.put({ inMenu: v }) }
        }

        // ================= right: name, line, icon, colour, copy and share
        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: 10
            RowLayout {
                Layout.fillWidth: true; spacing: 14
                ColumnLayout { Layout.fillWidth: true; RoomCaption { text: "Name" } SetField { id: nameF; text: re.rn; onSubmitted: t => { if (t.trim()) Activities.rename(re.room.id, t); } onTextChanged: if (text.trim() && re.room && text.trim() !== re.room.name) nameT.restart() } }
                ColumnLayout { Layout.fillWidth: true; RoomCaption { text: "Its line" } SetField { id: lineF; text: re.room ? re.room.line : ""; onTextChanged: if (re.room && text !== re.room.line) lineT.restart() } }
                Timer { id: nameT; interval: 700; onTriggered: if (nameF.text.trim()) Activities.rename(re.room.id, nameF.text) }
                Timer { id: lineT; interval: 700; onTriggered: re.put({ line: lineF.text.trim() }) }
            }
            RoomCaption { text: "Icon" }
            Flow {
                Layout.fillWidth: true; spacing: 6
                Repeater {
                    model: re.iconShown
                    delegate: SetBase {
                        required property string modelData
                        readonly property bool on: !!re.room && re.room.icon === modelData && !re.room.pic && !re.room.letters
                        implicitWidth: 44; implicitHeight: 44; radius: 12; flat: true
                        color: on ? SetStyle.tint(re.tint, 0.3) : SetStyle.tint(Theme.text, 0.06)
                        border.width: on ? 2 : 0; border.color: re.tint
                        onActivated: re.put({ icon: modelData, pic: "", letters: "" })
                        Icon { anchors.centerIn: parent; name: parent.modelData; size: 24; color: Theme.text }
                    }
                }
            }
            Flow {
                Layout.fillWidth: true; spacing: 8
                RoomPill { small: true; icon: "image"; text: re.room && re.room.pic ? "Your own picture ✓" : "Your own picture…"
                           onActivated: job.go(["sh", "-c", "if command -v kdialog >/dev/null; then kdialog --title 'A picture for the room' --getopenfilename \"$HOME/Pictures\" 'image/jpeg image/png image/webp'; elif command -v zenity >/dev/null; then zenity --file-selection --title='A picture for the room' --filename=\"$HOME/Pictures/\" --file-filter='Pictures | *.jpg *.jpeg *.png *.webp'; else exit 3; fi"],
                                               (c, out) => { if (c === 3) re.say("There's no file chooser on this PC to pick a picture with"); else if (c === 0 && out.trim()) re.put({ pic: out.trim(), letters: "" }); }) }
                RoomPill { small: true; text: "Letters: " + (re.room && re.room.letters ? re.room.letters : A.lettersFor(re.rn)); on: !!re.room && !!re.room.letters; tint: re.tint
                           onActivated: re.put(re.room.letters ? { letters: "" } : { letters: A.lettersFor(re.rn), pic: "" }) }
                RoomPill { small: true; icon: "search"; text: "Find an icon"; on: re.findingIcon; onActivated: { re.findingIcon = !re.findingIcon; if (!re.findingIcon) re.iconFind = ""; } }
                SetField { visible: re.findingIcon; implicitHeight: 36; width: 200; placeholder: "couch, moon, star…"; onTextChanged: re.iconFind = text }
            }
            RoomCaption { text: "Colour" }
            Flow {
                Layout.fillWidth: true; spacing: 8
                Repeater {
                    model: A.ROOM_SWATCHES
                    delegate: SetBase {
                        required property string modelData
                        readonly property bool on: !!re.room && re.room.color === modelData
                        implicitWidth: 34; implicitHeight: 34; radius: 17; flat: true
                        color: modelData
                        border.width: on ? 3 : 1; border.color: on ? Theme.text : SetStyle.tint(Theme.text, 0.2)
                        onActivated: re.put({ color: modelData })
                    }
                }
                SetField {
                    implicitHeight: 36; Layout.preferredWidth: 130; width: 130
                    placeholder: re.room && re.room.color ? re.room.color.toUpperCase() : "#RRGGBB"
                    onTextChanged: re.hexText = text
                    onSubmitted: t => { const c = A.hexColor(t); if (c) re.put({ color: c }); else re.say("A colour is six hex digits, like #F2B01E"); }
                }
                RoomPill { small: true; text: "The look's own accent"; on: !!re.room && !re.room.color; onActivated: re.put({ color: "" }) }
            }
            RowLayout {
                spacing: 10
                Text { text: re.rn + "'s colour shows on:"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                Repeater {
                    model: [["accent", "the accent while you're in it"], ["bar", "the bar and Where are you?"], ["frames", "window frames"]]
                    delegate: RoomPill { required property var modelData; small: true; text: (re.room && re.room.colorOn[modelData[0]] ? "☑ " : "☐ ") + modelData[1]
                                         onActivated: { const o = Object.assign({}, re.room.colorOn); o[modelData[0]] = !o[modelData[0]]; re.put({ colorOn: o }); } }
                }
            }

            // ---- Copy and share
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: share.implicitHeight + 28
                radius: Theme.r(18); color: SetStyle.card; border.width: 1; border.color: SetStyle.tint(Theme.text, 0.08)
                ColumnLayout {
                    id: share
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
                    spacing: 10
                    RoomCaption { text: "Copy and share" }
                    RowLayout {
                        spacing: 10
                        Text { text: "Duplicate"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                        Row { spacing: 2; Repeater { model: [["all", "Everything"], ["settings", "Only its settings"], ["empty", "An empty room"]]; delegate: RoomPill { required property var modelData; small: true; text: modelData[1]; on: re.dupMode === modelData[0]; tint: "#ffffff"; onActivated: re.dupMode = modelData[0] } } }
                        RoomPill { small: true; solid: true; tint: "#ffffff"; text: "Duplicate " + re.rn; onActivated: { const id = Activities.duplicate(re.room.id, re.dupMode); re.host.openRoom(id); re.host.show("editor"); } }
                    }
                    Rectangle { Layout.fillWidth: true; height: 1; color: SetStyle.tint(Theme.text, 0.08) }
                    RowLayout { Text { text: "Export or share"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold } Text { text: "what goes in:"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 } }
                    GridLayout {
                        Layout.fillWidth: true
                        columns: share.width > 700 ? 4 : 2
                        Repeater {
                            model: A.EXPORT_PARTS
                            delegate: RoomPill { required property var modelData; small: true; Layout.fillWidth: true
                                                 text: (re.ticks[modelData.id] ? "☑ " : "☐ ") + modelData.name
                                                 onActivated: { const t = Object.assign({}, re.ticks); t[modelData.id] = !t[modelData.id]; re.ticks = t; } }
                        }
                    }
                    Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; text: "People and places stay on this PC unless you tick them. Apps it uses that the other PC lacks: Get them from the Hearth Store there." }
                    Flow {
                        Layout.fillWidth: true; spacing: 8
                        RoomPill { small: true; icon: "file"; text: "Save as a file… " + A.fileName(re.rn); onActivated: re.saveFile() }
                        RoomPill { small: true; icon: "phone"; text: re.sending ? "Sending…" : "Send to a device ⌄"; enabled: !re.sending; on: sendMenu.visible; onActivated: sendMenu.visible = !sendMenu.visible }
                        RoomPill { small: true; icon: "link"; text: "Copy share code"; onActivated: re.copyCode() }
                    }
                    Flow {
                        id: sendMenu
                        visible: false
                        Layout.fillWidth: true; spacing: 6
                        Repeater { model: re.peers; delegate: RoomPill { required property var modelData; small: true; text: modelData.name; onActivated: { sendMenu.visible = false; re.sendTo(modelData); } } }
                        Text { visible: !re.peers.length; text: "None of your devices are paired yet: pair one in Your devices"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                        RoomPill { visible: !re.peers.length; small: true; text: "Your devices ›"; onActivated: SettingsNav.openPage("link") }
                    }
                    Rectangle { Layout.fillWidth: true; height: 1; color: SetStyle.tint(Theme.text, 0.08) }
                    RowLayout {
                        spacing: 10
                        Text { text: "Bring a room in:"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                        RoomPill { small: true; icon: "open"; text: "Import a room…"; on: re.importing; onActivated: re.importing = !re.importing }
                        Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "from a file, a share code or one of your devices"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    }
                    ColumnLayout {
                        visible: re.importing
                        Layout.fillWidth: true; spacing: 6
                        Flow {
                            Layout.fillWidth: true; spacing: 6
                            RoomPill { small: true; text: "A file…"; onActivated: re.importFile() }
                            Repeater { model: re.peers; delegate: RoomPill { required property var modelData; small: true; text: "From " + modelData.name; onActivated: re.importFromPeer(modelData) } }
                        }
                        RowLayout {
                            SetField { Layout.fillWidth: true; implicitHeight: 40; placeholder: "Paste a share code (HR1:…)"; onTextChanged: re.code = text }
                            RoomPill { small: true; text: "Bring it in"; enabled: re.code.trim().indexOf("HR1:") === 0
                                       onActivated: { const o = A.readShareCode(re.code); if (!o) re.say("That share code didn't read: copy it again, all of it"); else re.importObj(o); } }
                        }
                    }
                    RowLayout {
                        spacing: 8
                        Text { text: "Or start from:"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Repeater {
                            model: A.READY
                            delegate: RoomPill { required property string modelData; small: true; icon: (A.start(modelData) || {}).icon || ""; text: modelData; onActivated: re.host.newFrom(modelData) }
                        }
                    }
                }
            }
        }
    }
    Text { visible: re.note !== ""; Layout.fillWidth: true; wrapMode: Text.Wrap; text: re.note; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
    RowLayout {
        Layout.fillWidth: true
        spacing: 10
        RoomPill {
            icon: "trash"
            enabled: !!re.room && re.room.id !== "default"
            text: re.sureRemove ? "Press again to remove " + re.rn : "Remove " + re.rn + "…"
            onActivated: { if (!re.sureRemove) { re.sureRemove = true; sureT.restart(); return; } const id = re.room.id; re.sureRemove = false; re.host.show("overview"); Activities.remove(id); }
        }
        Timer { id: sureT; interval: 4000; onTriggered: re.sureRemove = false }
        Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "asks once more · Desk can't go: it's where Hearth starts"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
        RoomPill { text: "Open " + re.rn + "'s settings ›"; onActivated: re.host.show("room") }
        RoomPill { text: "Done"; solid: true; tint: re.tint; onActivated: re.host.show("overview") }
    }
}
