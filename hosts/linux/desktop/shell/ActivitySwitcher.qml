// "Where are you?" (the Mantel overhaul, boards desk-01 and hand-1; docs/ROOMS.md): every room shown live (its own
// desktop of blocks, its windows, its bar in its colour), the one you're in larger with "You are here", what walks you
// into each one, and New room with its starting points. Rooms replace the 1 2 3 4 desktops. Opens from the room in the
// bar, Super + Tab, a tap of the controller's View button, quick settings and `hearth-mantel-ipc call activities switcher`.
//   Super+Tab / Tab / ← → / LB RB   next room     1-5 (Super+1-5 while it's open)   go to that room
//   A / Enter / click   walk in (on New room: make one)     Y / F2   change this room (Settings › Hearth › Rooms)
//   X / Menu   move the window in front here     drag a window onto a room: it moves there     B / Esc   back
//   type: "Find a room, or a window in any room"
// Nothing here writes anything but what you pick.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "activities.js" as A

PanelWindow {
    id: sw
    property bool shown: false
    function open() { at = Math.max(0, rooms.findIndex(a => a.id === Activities.current)); query = ""; shown = true; }
    function close() { shown = false; dragging = null; }
    property bool editing: false               // the old Change panel (ipc "change"): now the room's page in Settings
    onEditingChanged: if (editing) { editing = false; change(); }
    Component.onCompleted: Activities.switcher = sw
    screen: MainScreen.screen
    visible: shown || fade.running
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-activities"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = sw; item.glass = backdrop; item.radius = 0; item.on = Qt.binding(() => Theme.seeThrough && sw.visible); } }

    // (a room with "In Where are you?" off isn't listed, unless you're in it: Rooms, fully customizable, board 2)
    readonly property var rooms: Activities.list.filter(a => a.inSwitcher !== false || a.id === Activities.current)
    readonly property int count: rooms.length + 1          // + New room
    property int at: 0
    readonly property var sel: at < rooms.length ? rooms[at] : null
    property string query: ""
    property var dragging: null                            // { t, title } a window being dragged onto a room
    // The handheld's row (hand-1) on a narrow or short screen; the board's row (desk-01) on a wide one. Always inside the
    // screen at any scale (red flag 16).
    readonly property bool narrow: width < 1500 || height < 820
    // (wide: every room in one row, New room under the last one, as desk-01)
    readonly property real k: narrow ? Math.max(0.7, Math.min(1, height / 800))
        : Math.max(0.5, Math.min(1.3, width / 1920, height / 1080, (width - 80) / (500 + 424 * Math.max(0, rooms.length - 1) + (rooms.length < 2 ? 424 : 0))))
    onShownChanged: if (shown) keys.forceActiveFocus()

    function colorOf(r) { return r && A.color(r.color) ? r.color : Theme.ownAccent; }
    function openIn(id) {
        void Activities.seen;
        const out = [], seen = {};
        for (const e of Activities.seen) {
            if (e.act !== id) continue;
            const entry = AppIcons.entryFor(e.t.appId);
            const name = entry ? entry.name : (e.t.title || e.t.appId || "App");
            if (seen[name]) continue;
            seen[name] = true;
            out.push(name);
        }
        return out;
    }
    // what's true right now for a room's rules (desk-01's "TV is on now"), read live
    function trueNow(r) {
        if (!r) return "";
        for (const x of r.rules || []) {
            if (!x.on) continue;
            if (x.when === "tv" && r.screen && Quickshell.screens.some(s => s.name === r.screen)) return "TV is on now";
            if (x.when === "time") { const d = new Date(); if (A.timeTrue(x, d.getDay(), Qt.formatTime(d, "HH:mm"))) return "It's time now"; }
        }
        return "";
    }
    // What a search finds: rooms by name, and windows in any room by title or app.
    readonly property var found: {
        void Activities.seen;
        const q = query.trim().toLowerCase();
        if (!q) return [];
        const out = rooms.filter(r => r.name.toLowerCase().indexOf(q) >= 0).map(r => ({ room: r, t: null, label: r.name, line: "Room" }));
        for (const e of Activities.seen) {
            const title = (e.t.title || "") + " " + (e.t.appId || "");
            if (title.toLowerCase().indexOf(q) < 0) continue;
            const r = A.find(rooms, e.act);
            out.push({ room: r, t: e.t, label: e.t.title || e.t.appId, line: "in " + (r ? r.name : "every room") });
        }
        return out.slice(0, 6);
    }
    function walkIn() {
        if (at >= rooms.length) { newRoom(""); return; }
        Activities.switchTo(sel.id);
        close();
    }
    function goTo(i) { if (i >= 0 && i < rooms.length) { at = i; walkIn(); } }
    // New room: from one of the starting points, a copy of the room you're in, or empty with the blocks you pick
    function newRoom(kind) {
        let id;
        if (kind === "copy") {
            const from = Activities.cur;
            id = Activities.create(A.freeName(rooms, from.name + " copy"), from.icon);
            Activities.put(id, { line: from.line, color: from.color });
            if (SettingsNav.blocks) SettingsNav.blocks.copyDesktop(from.id, id);
        } else {
            const p = A.start(kind) || A.nextPreset(rooms);
            id = Activities.create(A.freeName(rooms, p.name), p.icon);
            Activities.put(id, { line: p.line, color: p.color, reach: p.reach || "all" });
        }
        at = Math.max(0, rooms.findIndex(a => a.id === id));
    }
    function change() {
        const id = sel ? sel.id : Activities.current;
        close();
        SettingsNav.roomsAt = id;
        SettingsNav.openPage("rooms");
    }
    // X: the window in front goes to the picked room
    function moveFront() {
        const t = WinList.activeToplevel;
        if (!sel || !t) { SettingsNav.toast(t ? "Pick a room first" : "No window is in front to move"); return; }
        Activities.moveWindow(t, sel.id);
        SettingsNav.toast((t.title || "The window") + " → " + sel.name);
    }
    function pickFound(f) {
        if (f.room && f.room.id !== Activities.current) Activities.switchTo(f.room.id);
        if (f.t && typeof f.t.activate === "function") f.t.activate();
        close();
    }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: event => {
            const k = event.key;
            if (k === Qt.Key_Escape || k === Qt.Key_Back) { if (sw.query) sw.query = ""; else sw.close(); }
            else if (k === Qt.Key_Left || k === Qt.Key_Backtab || k === Qt.Key_PageUp) sw.at = (sw.at + sw.count - 1) % sw.count;
            else if (k === Qt.Key_Right || k === Qt.Key_Tab || k === Qt.Key_PageDown) sw.at = (sw.at + 1) % sw.count;
            else if (k === Qt.Key_Return || k === Qt.Key_Enter) { if (sw.found.length) sw.pickFound(sw.found[0]); else sw.walkIn(); }
            else if (k === Qt.Key_F2 || (k === Qt.Key_Y && !sw.query)) sw.change();
            else if (k === Qt.Key_Menu) sw.moveFront();
            else if (k >= Qt.Key_1 && k <= Qt.Key_5 && !sw.query) sw.goTo(k - Qt.Key_1);
            else if (k === Qt.Key_Backspace) sw.query = sw.query.slice(0, -1);
            else if (event.text && event.text.length === 1 && event.text >= " ") sw.query += event.text;
            else return;
            event.accepted = true;
        }
    }

    Item {
        id: stage
        anchors.fill: parent
        opacity: sw.shown ? 1 : 0
        Behavior on opacity { NumberAnimation { id: fade; duration: Theme.still ? 0 : 220; easing.type: Easing.OutCubic } }
        // Liquid Glass: the rooms rise and settle with a spring (Reduce motion: the fade alone)
        property real rise: sw.shown ? 0 : 1
        Behavior on rise { enabled: !Theme.still; SpringAnimation { spring: 2.6; damping: 0.3; epsilon: 0.005 } }
        // ... and grow out of the room chip that opened it (Activities.from), else out of the bar's edge
        readonly property point grow: Activities.from.x >= 0 && sw.screen ? Qt.point(Activities.from.x - sw.screen.x, Activities.from.y - sw.screen.y)
            : Theme.barEdge === "top" ? Qt.point(width / 2, 0) : Theme.barEdge === "left" ? Qt.point(0, height / 2) : Theme.barEdge === "right" ? Qt.point(width, height / 2) : Qt.point(width / 2, height)
        transform: GlassGrow { shown: sw.shown; ox: stage.grow.x; oy: stage.grow.y; from: 0.3 }

        Rectangle {
            id: backdrop
            anchors.fill: parent
            // On Firebox the room picker is Liquid Glass over everything: your windows behind it, blurred (lighter shade)
            // (the overhaul's board 1: the desktop shows dimmed behind the rooms; on Firebox the real windows, blurred)
            color: Qt.rgba(0.04, 0.03, 0.06, Theme.seeThrough ? 0.45 : 0.55)
            MouseArea { anchors.fill: parent; onClicked: sw.close() }
        }

        Column {
            id: head
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: (sw.narrow ? 54 : 92) * sw.k }
            spacing: 8 * sw.k
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Where are you?"
                color: "white"; font.family: Theme.font; font.pixelSize: Math.round((sw.narrow ? 32 : 46) * sw.k); font.weight: Font.Bold
            }
            Text {
                visible: !sw.narrow
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Each room is its own desktop: its blocks, its apps, its sound and picture, who can reach you"
                color: "white"; opacity: 0.85; font.family: Theme.font; font.pixelSize: Math.round(19 * sw.k)
            }
            // the search pill
            Item {
                visible: !sw.narrow || sw.query !== ""
                anchors.horizontalCenter: parent.horizontalCenter
                width: 560 * sw.k; height: 52 * sw.k
                Frame { anchors.fill: parent; rad: height / 2 }
                Icon { id: sIco; anchors { left: parent.left; leftMargin: 22 * sw.k; verticalCenter: parent.verticalCenter } name: "search"; size: 20 * sw.k; color: Theme.text }
                Text {
                    anchors { left: sIco.right; leftMargin: 12 * sw.k; right: tabBadge.left; verticalCenter: parent.verticalCenter }
                    text: sw.query || "Find a room, or a window in any room"
                    color: "white"; opacity: sw.query ? 1 : 0.75; elide: Text.ElideRight
                    font.family: Theme.font; font.pixelSize: Math.round(18 * sw.k)
                }
                Rectangle {
                    id: tabBadge
                    anchors { right: parent.right; rightMargin: 14 * sw.k; verticalCenter: parent.verticalCenter }
                    width: 36 * sw.k; height: 26 * sw.k; radius: height / 2; color: "white"
                    Text { anchors.centerIn: parent; text: "Tab"; color: "#1b1b22"; font.family: Theme.font; font.pixelSize: Math.round(13 * sw.k); font.weight: Font.Bold }
                }
                MouseArea { anchors.fill: parent; onClicked: keys.forceActiveFocus() }
            }
            // what the search found
            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 560 * sw.k
                spacing: 6
                Repeater {
                    model: sw.found
                    delegate: Rectangle {
                        required property var modelData
                        width: parent.width; height: 44 * sw.k; radius: 14
                        color: Qt.rgba(1, 1, 1, fma.containsMouse ? 0.22 : 0.12)
                        Text { anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter } text: modelData.label + "   ·   " + modelData.line; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(16 * sw.k); elide: Text.ElideRight; width: parent.width - 32 }
                        MouseArea { id: fma; anchors.fill: parent; hoverEnabled: true; onClicked: sw.pickFound(modelData) }
                    }
                }
                Text { visible: sw.query !== "" && sw.found.length === 0; text: "No room or window called that"; color: "white"; opacity: 0.7; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k) }
            }
        }

        // ---- the rooms, live
        Flickable {
            id: row
            anchors { left: parent.left; right: parent.right; top: head.bottom; topMargin: (sw.narrow ? 40 : 56) * sw.k }
            height: cards.height + 40
            contentWidth: cards.width + 2 * side
            readonly property real side: sw.narrow ? 54 * sw.k : Math.max(40, (width - cards.width) / 2)
            flickableDirection: Flickable.HorizontalFlick
            // keep the picked one in view on a narrow screen
            contentX: { const c = cards.children[sw.at]; return c && sw.narrow ? Math.max(0, Math.min(contentWidth - width, c.x)) : 0; }
            Behavior on contentX { enabled: !Theme.still; SpringAnimation { spring: 3; damping: 0.35 } }
            Row {
                id: cards
                x: row.side; y: 20
                spacing: 24 * sw.k
                Repeater {
                    model: sw.rooms
                    delegate: Item {
                        id: card
                        required property var modelData
                        required property int index
                        readonly property bool here: modelData.id === Activities.current
                        readonly property bool picked: sw.at === index
                        readonly property bool hot: sw.dragging !== null && dropArea.containsDrag
                        readonly property string now: sw.trueNow(modelData)
                        width: (here ? 500 : 400) * sw.k * (sw.narrow ? 1.05 : 1)
                        height: info.y + info.height + 18 * sw.k
                        y: (here ? 0 : 30 * sw.k) + stage.rise * 60
                        Frame { anchors.fill: parent; rad: 30 * sw.k; solid: true }
                        Rectangle {
                            anchors { fill: parent; margins: -5 }
                            radius: 34 * sw.k; color: "transparent"
                            border.width: card.here || card.picked || card.hot ? 4 : 0
                            border.color: sw.colorOf(card.modelData)
                        }
                        RoomMini {
                            id: mini
                            x: 18 * sw.k; y: 18 * sw.k
                            width: card.width - 36 * sw.k; height: width * 9 / 16
                            room: card.modelData
                        }
                        Column {
                            id: info
                            anchors { left: parent.left; right: parent.right; top: mini.bottom; leftMargin: 20 * sw.k; rightMargin: 20 * sw.k; topMargin: 14 * sw.k }
                            spacing: 6 * sw.k
                            RowLayout {
                                width: parent.width
                                spacing: 10 * sw.k
                                Rectangle { implicitWidth: 14 * sw.k; implicitHeight: 14 * sw.k; radius: width / 2; color: sw.colorOf(card.modelData) }
                                Icon { name: card.modelData.icon; size: 20 * sw.k; color: "white" }
                                Text { text: card.modelData.name; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(22 * sw.k); font.weight: Font.Bold; Layout.fillWidth: true; elide: Text.ElideRight }
                                Rectangle {
                                    visible: card.here || card.now !== ""
                                    implicitWidth: hereT.implicitWidth + 28 * sw.k; implicitHeight: 34 * sw.k; radius: height / 2
                                    color: card.here ? "white" : Qt.rgba(1, 1, 1, 0.16)
                                    Text { id: hereT; anchors.centerIn: parent; text: card.here ? "You are here" : card.now; color: card.here ? "#1b1b22" : "white"; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k); font.weight: card.here ? Font.DemiBold : Font.Normal }
                                }
                            }
                            Text {
                                width: parent.width
                                readonly property var open: sw.openIn(card.modelData.id)
                                text: open.length ? open.join(", ") : "Nothing open"
                                color: "white"; opacity: 0.85; elide: Text.ElideRight; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k)
                            }
                            Text {
                                width: parent.width
                                readonly property string rl: A.ruleLine(card.modelData)
                                readonly property bool tvOff: sw.narrow && !!card.modelData.screen && !Quickshell.screens.some(s => s.name === card.modelData.screen)
                                visible: rl !== "" || tvOff
                                text: tvOff ? "TV off: stays on this screen" : "⚡ " + rl
                                color: "white"; opacity: 0.7; elide: Text.ElideRight; font.family: Theme.font; font.pixelSize: Math.round(14 * sw.k)
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: m => { sw.at = card.index; if (m.button === Qt.RightButton) sw.change(); else sw.walkIn(); }
                        }
                        // New room under the last room (a wide screen, desk-01)
                        Loader {
                            active: !sw.narrow && card.index === sw.rooms.length - 1
                            y: card.height + 16 * sw.k
                            width: card.width
                            sourceComponent: newRoomCard
                        }
                        // a window dragged onto it moves here
                        DropArea {
                            id: dropArea
                            anchors.fill: parent
                            keys: ["hearth-window"]
                            onDropped: { if (sw.dragging) { Activities.moveWindow(sw.dragging.t, card.modelData.id); SettingsNav.toast((sw.dragging.title || "The window") + " → " + card.modelData.name); } sw.dragging = null; }
                        }
                        // the windows of this room, to drag onto another one
                        Row {
                            anchors { left: mini.left; bottom: mini.bottom; margins: 8 * sw.k }
                            spacing: 6
                            Repeater {
                                model: { void Activities.seen; return Activities.seen.filter(e => e.act === card.modelData.id).slice(0, 4); }
                                delegate: Rectangle {
                                    id: chipW
                                    required property var modelData
                                    width: Math.min(140 * sw.k, wt.implicitWidth + 20); height: 28 * sw.k; radius: 9
                                    color: Qt.rgba(0, 0, 0, 0.45); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.4)
                                    Text { id: wt; anchors.centerIn: parent; width: parent.width - 14; text: chipW.modelData.t.title || chipW.modelData.t.appId; elide: Text.ElideRight; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(12 * sw.k) }
                                    Drag.active: dragMa.drag.active
                                    Drag.keys: ["hearth-window"]
                                    Drag.hotSpot.x: width / 2
                                    Drag.hotSpot.y: height / 2
                                    MouseArea {
                                        id: dragMa
                                        anchors.fill: parent
                                        drag.target: parent
                                        onPressed: sw.dragging = { t: chipW.modelData.t, title: chipW.modelData.t.title }
                                        onReleased: { parent.Drag.drop(); parent.x = 0; parent.y = 0; }
                                    }
                                }
                            }
                        }
                    }
                }
                // New room, with its starting points (in the row on a narrow screen)
                Loader { active: sw.narrow; visible: active; sourceComponent: newRoomCard }
            }
        }
        // "Drag a window onto a room to move it there"
        Rectangle {
            visible: !sw.narrow
            anchors { horizontalCenter: parent.horizontalCenter; top: row.bottom; topMargin: 6 }
            width: dragNote.implicitWidth + 30; height: 38 * sw.k; radius: 10
            color: Qt.rgba(0, 0, 0, 0.6)
            Text { id: dragNote; anchors.centerIn: parent; textFormat: Text.StyledText; text: sw.dragging ? "Drop it on a room to move <b>" + (sw.dragging.title || "it") + "</b> there" : "Drag a window onto a room to move it there"; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k) }
        }
        // On a handheld: the picture stays here until a TV is plugged in (hand-1)
        Rectangle {
            visible: sw.narrow && !!sw.sel && !!sw.sel.screen && !Quickshell.screens.some(s => s.name === sw.sel.screen)
            x: row.side; y: Math.min(row.y + row.height + 4, hintBar.y - height - 8)   // (never under the hints on a short screen)
            width: 490 * sw.k; height: hhT.implicitHeight + 24; radius: 22
            color: Qt.rgba(1, 1, 1, 0.12); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.3)
            Text { id: hhT; anchors { fill: parent; margins: 12 } wrapMode: Text.Wrap; textFormat: Text.StyledText; text: "<b>On this handheld</b> " + (sw.sel ? sw.sel.name : "") + " keeps the picture here until a TV is plugged in, then asks to move it."; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k) }
        }
        Text {
            visible: !sw.narrow
            anchors { left: parent.left; leftMargin: 70 * sw.k; bottom: hintBar.top; bottomMargin: 18 * sw.k }
            width: 820 * sw.k; wrapMode: Text.Wrap; textFormat: Text.StyledText
            text: "<b>Rooms replace the 1 2 3 4 desktops:</b> the bar shows one thing, the room. A room can have more than one page of blocks (swipe or Super+PgDn). Nothing moves you by itself unless you turned that rule on, and every walk-in can be undone from the bar."
            color: "white"; opacity: 0.85; font.family: Theme.font; font.pixelSize: Math.round(14 * sw.k)
        }
        // the hints
        Item {
            id: hintBar
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: DeskState.bottomInset + (sw.narrow ? 14 : 30) * sw.k }
            width: hints.implicitWidth + 44; height: 54 * sw.k
            Frame { anchors.fill: parent; rad: height / 2 }
            Row {
                id: hints
                anchors.centerIn: parent
                spacing: 18 * sw.k
                Repeater {
                    model: sw.narrow ? [["LB RB", "#ffffff", "rooms"], ["A", "#3fbf6a", "walk in"], ["Y", "#f2c14e", "change"], ["X", "#3b82f6", "move window here"], ["B", "#e5484d", "back"]]
                        : [["Super Tab", "#ffffff", "next room"], ["1–5", "#ffffff", "go to a room"], ["A", "#3fbf6a", "walk in"], ["Y", "#f2c14e", "change this room"], ["X", "#3b82f6", "move the window here"], ["B", "#e5484d", "back"]]
                    delegate: Row {
                        required property var modelData
                        spacing: 8
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(28 * sw.k, kt.implicitWidth + 16); height: 28 * sw.k; radius: height / 2; color: modelData[1]
                            Text { id: kt; anchors.centerIn: parent; text: modelData[0]; color: modelData[1] === "#ffffff" ? "#1b1b22" : "white"; font.family: Theme.font; font.pixelSize: Math.round(13 * sw.k); font.weight: Font.Bold }
                        }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: modelData[2]; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(16 * sw.k) }
                    }
                }
            }
        }
    }
    Component {
        id: newRoomCard
        Item {
            id: newCard
            readonly property bool picked: sw.at === sw.rooms.length
            width: 400 * sw.k; height: nrCol.implicitHeight + 44 * sw.k
            y: sw.narrow ? 30 * sw.k + stage.rise * 60 : stage.rise * 60
            Frame { anchors.fill: parent; rad: 30 * sw.k }
            Rectangle { anchors.fill: parent; radius: 30 * sw.k; color: "transparent"; border.width: newCard.picked ? 4 : 2; border.color: newCard.picked ? "white" : Qt.rgba(1, 1, 1, 0.5) }
            Column {
                id: nrCol
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 22 * sw.k }
                spacing: 10 * sw.k
                Text { text: "+  New room"; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(22 * sw.k); font.weight: Font.Bold
                    MouseArea { anchors.fill: parent; onClicked: sw.newRoom("") } }
                Flow {
                    width: parent.width
                    spacing: 6
                    Text { text: "Start from:"; color: "white"; opacity: 0.85; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k) }
                    Repeater {
                        model: A.STARTS.map(s => s.name).concat(["a copy of " + (Activities.cur ? Activities.cur.name : "Desk")])
                        delegate: Text {
                            required property string modelData
                            required property int index
                            text: modelData + (index < A.STARTS.length ? " ·" : "")
                            color: "white"; font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k); font.underline: nma.containsMouse
                            MouseArea { id: nma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: sw.newRoom(index < A.STARTS.length ? modelData : "copy") }
                        }
                    }
                }
                Text { text: "or empty, with the blocks you pick"; color: "white"; opacity: 0.75; font.family: Theme.font; font.pixelSize: Math.round(14 * sw.k)
                    MouseArea { anchors.fill: parent; onClicked: sw.newRoom("") } }
            }
        }
    }
}
