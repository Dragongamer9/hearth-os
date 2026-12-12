// The Hearth app menu (the Mantel overhaul, desk-08: docs/mockups/mantel-overhaul/desk-08-menu.png, checklist
// docs/mockups/checklists/mantel-overhaul.md). One sheet of Liquid Glass that grows out of the Hearth orb: the search
// first ("Search apps, games, files, settings and the web", Y on the controller); Pinned in [the room you're in] with
// Edit; Jump back in (what you had last, with when); All apps A–Z grouped by letter with A–Z ▾ and a letter rail to
// jump; you (picture, name, this PC's name), Lock, Sleep and Power ▾ along the bottom. Right-click or X on an app: its
// menu (shell.qml: pinning per room, in the dock, as a block, in another room). A room with nothing pinned is never an
// empty page: "Couch has nothing pinned yet", its most used apps, Pin those three, Copy Desk's.
// Keys / controller: arrows (D-pad) move, Enter (A) opens, X (the Menu key) options, Y (or typing) searches, Tab (RB)
// moves between the pinned apps and All apps, Esc (B) goes back or closes. Drawn over Launcher.qml (`menu`), loaded by
// file name; if it can't load, Launcher's own grid shows instead.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "menu-nav.js" as Nav
import "activities.js" as A

Item {
    id: st
    property var menu: null
    readonly property color scrim: Qt.rgba(0.02, 0.02, 0.03, 0.06)
    readonly property bool wantsLive: false
    readonly property bool searching: field.text.trim() !== ""
    readonly property string query: field.text
    property string zone: "home"            // home (pins, then Jump back in) | all (All apps)
    property int cur: 0
    property bool editing: false            // Edit: a − on each pinned app
    property string sortBy: "az"            // az | used
    property string pcName: ""
    readonly property bool narrow: panel.width < 900      // a handheld at 150 %: All apps under the pins
    function focusSearch() { field.forceActiveFocus(); }
    function searchText(t) { field.text = t; field.cursorPosition = t.length; field.forceActiveFocus(); }
    function padY() { return false; }
    function opened() { zone = "home"; cur = 0; editing = false; field.text = ""; field.forceActiveFocus(); morph.open(); }
    readonly property Item glassItem: panel
    readonly property real glassRad: 34

    Process {
        running: true
        command: ["sh", "-c", "cat /etc/hostname 2>/dev/null || hostname"]
        stdout: StdioCollector { onStreamFinished: st.pcName = text.trim() }
    }

    // ---- what's shown
    readonly property var room: Activities.cur
    readonly property string roomName: Activities.name
    readonly property var pins: {
        void Activities.list; void Activities.everyRoom; void AppEntries.rev; void DeskState.deskPins;
        if (!menu) return [];
        return Activities.menuPins().map(id => menu.apps.find(a => a.id === id)).filter(Boolean);
    }
    // the room's most used (what opens there and what you opened lately), for a room with nothing pinned
    readonly property var mostUsed: {
        if (!menu) return [];
        const out = [], seen = {};
        const add = id => { const e = menu.apps.find(a => a.id === id); if (e && !seen[e.id] && out.length < 3) { seen[e.id] = true; out.push(e); } };
        for (const id of (room && room.opens) || []) add(id);
        for (const id of DeskState.recent) if (id.indexOf(":") < 0) add(id);
        for (const e of menu.pinnedFirst) add(e.id);
        return out;
    }
    // a short screen (a handheld, 150 %): two of Jump back in, so you and Power always fit (red flag 16)
    readonly property bool roomy: panel.height >= 760
    readonly property var jump: menu ? menu.jumpBack.slice(0, roomy ? 3 : 2) : []
    readonly property var allSorted: {
        if (!menu) return [];
        if (sortBy === "az") return menu.allApps;
        const rank = {}; DeskState.recent.forEach((id, i) => rank[id] = i);
        return menu.allApps.slice().sort((a, b) => (rank[a.id] !== undefined ? rank[a.id] : 9999) - (rank[b.id] !== undefined ? rank[b.id] : 9999) || (a.name < b.name ? -1 : 1));
    }
    readonly property var rail: ["#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"]
    function jumpTo(l) {
        const i = allSorted.findIndex(a => menu.letterOf(a) === l);
        if (i < 0) return;
        zone = "all"; cur = i; allList.positionViewAtIndex(i, ListView.Beginning);
    }

    MouseArea { anchors.fill: parent; onClicked: st.menu.close() }

    Item {
        id: panel
        width: Math.min(st.width - 32, 1120)
        height: Math.min(st.height - (DeskState.topInset + DeskState.bottomInset) - 24, 820)
        readonly property point pos: st.menu ? st.menu.panelPos(width, height, "centre") : Qt.point(0, 0)
        x: pos.x; y: pos.y
        MouseArea { anchors.fill: parent }
        Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = st.menu; item.glass = panel; item.radius = 34; item.on = Qt.binding(() => !!st.menu && st.menu.shown); } }

        GlassMorph {
            id: morph
            anchors.fill: parent
            // it grows out of the Hearth orb (the bar's left end, or the top bar's) and shrinks back into it
            from: DeskState.barEdge === "top" ? Qt.rect(20, -56, 44, 44) : Qt.rect(20, panel.height + 12, 44, 44)
            fromRad: 22; rad: 34; solid: true
            glass.firebox: true

            ColumnLayout {
                anchors { fill: parent; margins: 26 }
                spacing: 16

                // ---- the search, Y on the controller
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 54
                    radius: height / 2
                    color: Theme.tile
                    border.width: field.activeFocus && (st.searching || st.cur < 0) ? 2 : 1
                    border.color: field.activeFocus && (st.searching || st.cur < 0) ? Theme.accent : Theme.tileEdge
                    Icon { x: 20; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 18; color: Theme.muted }
                    TextInput {
                        id: field
                        anchors { fill: parent; leftMargin: 52; rightMargin: 60 }
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.text; selectionColor: Theme.accent
                        font.family: Theme.font; font.pixelSize: 17
                        focus: true
                        onTextChanged: { results.query = text; st.cur = 0; }
                        Text { anchors.verticalCenter: parent.verticalCenter; visible: !field.text; text: "Search apps, games, files, settings and the web"; color: Theme.muted; font: field.font; elide: Text.ElideRight; width: parent.width }
                        Keys.onPressed: e => st.key(e)
                    }
                    Rectangle {   // Y: search (the controller's Y brings the keyboard)
                        anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                        width: 28; height: 28; radius: 14; color: "#f5c518"
                        Text { anchors.centerIn: parent; text: st.searching ? "B" : "Y"; color: "#1b1b1b"; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                        MouseArea { anchors.fill: parent; anchors.margins: -6; cursorShape: Qt.PointingHandCursor; onClicked: { if (st.searching) field.text = ""; field.forceActiveFocus(); if (SettingsNav.input === "pad") Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "keyboard", "open"]); } }
                    }
                }

                MenuSearch {
                    id: results
                    webRow: true
                    visible: st.searching
                    menu: st.menu
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                }

                GridLayout {
                    visible: !st.searching
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumHeight: 0
                    clip: true
                    columns: st.narrow ? 1 : 3
                    columnSpacing: 22
                    rowSpacing: 12

                    // ================= left: Pinned in [room], Jump back in
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 14
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10
                            Text { text: "Pinned in"; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.DemiBold }
                            Rectangle {   // the room chip, in the room's colour; opens "Where are you?"
                                id: chip
                                implicitWidth: chipRow.implicitWidth + 22; implicitHeight: 30; radius: 15
                                color: Theme.accent      // (the room's colour when it has one)
                                Accessible.name: "Pinned in " + st.roomName + ", change room"
                                transform: GelPress { pressed: chipMa.pressed; item: chip }
                                Row {
                                    id: chipRow
                                    anchors.centerIn: parent
                                    spacing: 6
                                    Icon { anchors.verticalCenter: parent.verticalCenter; name: st.room ? st.room.icon : "display"; size: 14; color: Theme.accentInk }
                                    Text { anchors.verticalCenter: parent.verticalCenter; text: st.roomName; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                                }
                                MouseArea { id: chipMa; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { Activities.openSwitcherFrom(chipMa); st.menu.close(); } }
                            }
                            Item { Layout.fillWidth: true }
                            Pill { visible: st.pins.length > 0; label: st.editing ? "Done" : "Edit"; lit: st.editing; onPicked: st.editing = !st.editing }
                        }

                        // the pins: six across
                        GridLayout {
                            id: pinGrid
                            visible: st.pins.length > 0
                            Layout.fillWidth: true
                            columns: 6
                            columnSpacing: 8; rowSpacing: 8
                            Repeater {
                                id: pinRep
                                model: st.pins
                                delegate: Cell {
                                    id: pc
                                    required property var modelData
                                    required property int index
                                    Layout.fillWidth: true
                                    entry: modelData
                                    lit: st.zone === "home" && st.cur === index && SettingsNav.input !== "mouse"
                                    showMinus: st.editing
                                    onPicked: st.editing ? Activities.setMenuPin(modelData.id, false) : st.menu.launch(modelData)
                                    onOptions: st.menu.rowMenu({ kind: "app", item: modelData }, pc)
                                }
                            }
                        }

                        // a room with nothing pinned: never an empty page
                        Rectangle {
                            visible: st.pins.length === 0
                            Layout.fillWidth: true
                            implicitHeight: emptyCol.implicitHeight + 36
                            radius: 22
                            color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
                            ColumnLayout {
                                id: emptyCol
                                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 18 }
                                spacing: 8
                                RowLayout {
                                    spacing: 10
                                    Icon { name: st.room ? st.room.icon : "couch"; size: 20 }
                                    Text { text: st.roomName + " has nothing pinned yet"; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                                }
                                Text {
                                    Layout.fillWidth: true; wrapMode: Text.Wrap
                                    text: st.mostUsed.length ? "Your most used here: " + st.mostUsed.map(e => e.name).join(", ") + "." : "Right-click any app (X on the controller) and pick Pinned in " + st.roomName + "."
                                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                                }
                                RowLayout {
                                    spacing: 8
                                    Pill { visible: st.mostUsed.length > 0; primary: true; label: st.mostUsed.length === 3 ? "Pin those three" : st.mostUsed.length === 1 ? "Pin it" : "Pin those"; onPicked: Activities.setMenuPins(Activities.current, st.mostUsed.map(e => e.id)) }
                                    Pill {
                                        visible: Activities.current !== "default"
                                        label: "Copy Desk's"
                                        onPicked: Activities.setMenuPins(Activities.current, Activities.menuPins("default").filter(id => Activities.everyRoom.indexOf(id) < 0))
                                    }
                                }
                            }
                        }

                        Text { visible: st.jump.length > 0; Layout.topMargin: 8; text: "Jump back in"; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.DemiBold }
                        Repeater {
                            id: jumpRep
                            model: st.jump
                            delegate: JumpRow {
                                id: jrow
                                required property var modelData
                                required property int index
                                Layout.preferredWidth: Math.min(380, parent ? parent.width : 380)
                                row: modelData
                                lit: st.zone === "home" && st.cur === pinRep.count + index && SettingsNav.input !== "mouse"
                                onPicked: st.menu.openRow(modelData)
                                onOptions: st.menu.rowMenu(modelData, jrow)
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }

                    Rectangle { visible: !st.narrow; Layout.fillHeight: true; implicitWidth: 1; color: Theme.tileEdge }

                    // ================= right: All apps A–Z
                    ColumnLayout {
                        Layout.preferredWidth: st.narrow ? -1 : 300
                        Layout.fillWidth: st.narrow
                        Layout.fillHeight: true
                        spacing: 8
                        RowLayout {
                            Layout.fillWidth: true
                            Text { text: "All apps"; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.DemiBold }
                            Item { Layout.fillWidth: true }
                            Pill {
                                id: sortPill
                                label: (st.sortBy === "az" ? "A–Z" : "Most used") + " ▾"
                                onPicked: {
                                    const p = sortPill.mapToItem(null, 0, sortPill.height);
                                    DeskState.popMenu.popup(st.menu.screen, p.x, p.y + 4, { title: "Sort" }, [
                                        { label: "A–Z", checked: st.sortBy === "az", run: () => st.sortBy = "az" },
                                        { label: "Most used", checked: st.sortBy === "used", run: () => st.sortBy = "used" }]);
                                }
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            spacing: 4
                            ListView {
                                id: allList
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.minimumHeight: 160
                                clip: true
                                model: st.allSorted
                                currentIndex: st.zone === "all" ? st.cur : -1
                                boundsBehavior: Flickable.StopAtBounds
                                delegate: Item {
                                    id: ar
                                    required property var modelData
                                    required property int index
                                    readonly property string letter: st.menu ? st.menu.letterOf(modelData) : ""
                                    readonly property bool head: st.sortBy === "az" && (index === 0 || st.menu.letterOf(st.allSorted[index - 1]) !== letter)
                                    width: ListView.view.width
                                    height: 46
                                    Text { visible: ar.head; text: ar.letter; x: 4; anchors.verticalCenter: parent.verticalCenter; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                                    Rectangle {
                                        anchors { fill: parent; leftMargin: 26 }
                                        radius: 14
                                        color: st.zone === "all" && st.cur === ar.index ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.18) : aa.containsMouse ? Theme.tileOver : "transparent"
                                        border.width: st.zone === "all" && st.cur === ar.index && SettingsNav.input !== "mouse" ? 2 : 0; border.color: Theme.accent
                                        RowLayout {
                                            anchors { fill: parent; leftMargin: 8 }
                                            spacing: 12
                                            AppIcon { size: 34; icon: ar.modelData.icon || ""; appId: ar.modelData.id || "" }
                                            Text { Layout.fillWidth: true; text: ar.modelData.name; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                                        }
                                        MouseArea {
                                            id: aa; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                                            onClicked: mouse => { st.zone = "all"; st.cur = ar.index; if (mouse.button === Qt.RightButton) st.options(); else st.menu.launch(ar.modelData); }
                                            onPressAndHold: { st.zone = "all"; st.cur = ar.index; st.options(); }
                                        }
                                    }
                                }
                            }
                            // the letter rail: press one to jump (dimmed: no app starts with it)
                            Column {
                                visible: st.sortBy === "az"
                                Layout.alignment: Qt.AlignTop
                                Repeater {
                                    model: st.rail
                                    delegate: Text {
                                        required property string modelData
                                        readonly property bool has: !!st.menu && st.menu.letters.indexOf(modelData) >= 0
                                        width: 16; height: Math.max(12, Math.min(16, (allList.height) / 27))
                                        horizontalAlignment: Text.AlignHCenter
                                        text: modelData; color: has ? Theme.text : Theme.muted; opacity: has ? 1 : 0.4
                                        font.family: Theme.font; font.pixelSize: 11; font.weight: has ? Font.DemiBold : Font.Normal
                                        MouseArea { anchors.fill: parent; enabled: parent.has; cursorShape: Qt.PointingHandCursor; onClicked: st.jumpTo(parent.modelData) }
                                    }
                                }
                            }
                        }
                    }
                }

                // ---- you, Lock, Sleep, Power ▾
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    Rectangle {
                        implicitWidth: 40; implicitHeight: 40; radius: 20; color: Theme.accent; clip: true
                        Text { anchors.centerIn: parent; text: st.menu ? st.menu.userName.charAt(0).toUpperCase() : ""; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 17; font.bold: true }
                        Image { anchors.fill: parent; visible: status === Image.Ready; source: "file://" + Quickshell.env("HOME") + "/.face"; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                    }
                    Text { text: st.menu ? st.menu.userName : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                    Text { visible: st.pcName !== ""; text: st.pcName; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                    Item { Layout.fillWidth: true }
                    MenuHints { visible: SettingsNav.input === "pad" && st.width > 1100; model: [{ b: "A", t: "Open" }, { b: "X", t: "Options" }, { b: "Y", t: "Search" }, { b: "B", t: "Close" }] }
                    Pill { icon: "lock"; label: "Lock"; onPicked: st.menu.power("lock") }
                    Pill { icon: "sleep"; label: "Sleep"; onPicked: st.menu.power("sleep") }
                    Pill { id: powerPill; icon: "power"; label: "Power ▾"; onPicked: st.menu.powerMenu(powerPill, true) }
                }
            }
        }
    }

    // ------------------------------------------------------------------ keys (the controller types these)
    function cellFor(id) { const i = pins.findIndex(e => e.id === id); return i >= 0 ? pinRep.itemAt(i) : null; }
    function homeItems() {
        const out = [];
        for (let i = 0; i < pinRep.count; i++) out.push(pinRep.itemAt(i));
        for (let i = 0; i < jumpRep.count; i++) out.push(jumpRep.itemAt(i));
        return out;
    }
    function options() {
        if (zone === "all") { const e = allSorted[cur]; const it = allList.itemAtIndex(cur); if (e && it) menu.rowMenu({ kind: "app", item: e }, it); return; }
        const it = homeItems()[cur];
        if (!it) return;
        if (cur < pinRep.count) menu.rowMenu({ kind: "app", item: pins[cur] }, it);
        else menu.rowMenu(jump[cur - pinRep.count], it);
    }
    function activate() {
        if (zone === "all") { const e = allSorted[cur]; if (e) menu.launch(e); return; }
        if (cur < pinRep.count) { const e = pins[cur]; if (e) { if (editing) Activities.setMenuPin(e.id, false); else menu.launch(e); } }
        else { const r = jump[cur - pinRep.count]; if (r) menu.openRow(r); }
    }
    function key(e) {
        if (searching) {
            switch (e.key) {
            case Qt.Key_Down: results.move(1); break;
            case Qt.Key_Up: results.move(-1); break;
            case Qt.Key_Return: case Qt.Key_Enter: results.activate(); break;
            case Qt.Key_Menu: results.options(); break;
            case Qt.Key_Tab: results.nextFilter(1); break;
            case Qt.Key_Backtab: results.nextFilter(-1); break;
            case Qt.Key_Escape: field.text = ""; break;
            default: return;
            }
            e.accepted = true;
            return;
        }
        if (zone === "all") {
            const n = allSorted.length;
            switch (e.key) {
            case Qt.Key_Down: cur = Math.min(n - 1, cur + 1); allList.positionViewAtIndex(cur, ListView.Contain); break;
            case Qt.Key_Up: cur = Math.max(0, cur - 1); allList.positionViewAtIndex(cur, ListView.Contain); break;
            case Qt.Key_Return: case Qt.Key_Enter: activate(); break;
            case Qt.Key_Menu: options(); break;
            case Qt.Key_Tab: case Qt.Key_Backtab: case Qt.Key_Left: zone = "home"; cur = 0; break;
            case Qt.Key_Escape: menu.close(); break;
            default: return;
            }
            e.accepted = true;
            return;
        }
        const items = homeItems();
        switch (e.key) {
        case Qt.Key_Left: case Qt.Key_Right: case Qt.Key_Up: case Qt.Key_Down: {
            const dx = e.key === Qt.Key_Left ? -1 : e.key === Qt.Key_Right ? 1 : 0, dy = e.key === Qt.Key_Up ? -1 : e.key === Qt.Key_Down ? 1 : 0;
            const n = Nav.nearest(items, cur, dx, dy);
            if (n >= 0) cur = n;
            else if (dx > 0 || (dy > 0 && st.narrow)) { zone = "all"; cur = 0; }
            break;
        }
        case Qt.Key_Tab: case Qt.Key_Backtab: zone = "all"; cur = 0; break;
        case Qt.Key_Return: case Qt.Key_Enter: activate(); break;
        case Qt.Key_Menu: options(); break;
        case Qt.Key_Escape: if (editing) editing = false; else menu.close(); break;
        default: return;
        }
        e.accepted = true;
    }

    // ------------------------------------------------------------------ building blocks
    component Cell: Item {
        id: c
        property var entry: null
        property bool lit: false
        property bool showMinus: false
        signal picked()
        signal options()
        implicitHeight: st.roomy ? 104 : 94
        Rectangle {
            anchors.fill: parent; radius: 20
            color: c.lit ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : ca.containsMouse ? Theme.tileOver : "transparent"
            border.width: c.lit ? 2 : 0; border.color: Theme.accent
        }
        Column {
            id: cc
            anchors.centerIn: parent
            spacing: 8
            transform: GelPress { pressed: ca.pressed; item: cc }
            AppIcon { anchors.horizontalCenter: parent.horizontalCenter; size: 60; icon: c.entry ? (c.entry.icon || "") : ""; appId: c.entry ? (c.entry.id || "") : "" }
            Text { width: c.width - 8; horizontalAlignment: Text.AlignHCenter; text: c.entry ? c.entry.name : ""; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
        }
        Rectangle {   // Edit: − takes it out of this room's pins
            visible: c.showMinus
            x: c.width / 2 + 18; y: 4
            width: 24; height: 24; radius: 12; color: "#e5484d"
            Accessible.name: "Unpin " + (c.entry ? c.entry.name : "")
            Text { anchors.centerIn: parent; text: "−"; color: "white"; font.pixelSize: 16; font.bold: true }
        }
        MouseArea {
            id: ca; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => mouse.button === Qt.RightButton ? c.options() : c.picked()
            onPressAndHold: c.options()
        }
    }
    component JumpRow: Rectangle {
        id: jr
        property var row: null
        property bool lit: false
        signal picked()
        signal options()
        implicitHeight: 60
        radius: 20
        color: ja.containsMouse ? Theme.tileOver : Theme.tile
        border.width: lit ? 2 : 1
        border.color: lit ? Theme.accent : Theme.tileEdge
        transform: GelPress { pressed: ja.pressed; item: jr }
        RowLayout {
            anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
            spacing: 12
            Item {
                implicitWidth: 34; implicitHeight: 34
                AppIcon { anchors.centerIn: parent; visible: !!jr.row && jr.row.kind === "app"; size: 32; icon: jr.row && jr.row.kind === "app" ? (jr.row.item.icon || "") : ""; appId: jr.row && jr.row.kind === "app" ? (jr.row.item.id || "") : "" }
                Rectangle {
                    anchors.fill: parent; visible: !!jr.row && jr.row.kind !== "app"; radius: 10; color: Theme.tileOver; clip: true
                    Image { anchors.fill: parent; visible: status === Image.Ready; fillMode: Image.PreserveAspectCrop; asynchronous: true; source: jr.row && jr.row.kind === "game" ? (jr.row.item.icon || jr.row.item.cover || "") : "" }
                    Icon { anchors.centerIn: parent; size: 18; visible: !jr.row || jr.row.kind !== "game"; name: !jr.row ? "file" : jr.row.kind === "page" ? (jr.row.item.icon || "gear") : jr.row.kind === "game" ? "pad" : jr.row.item.pics ? "image" : jr.row.item.dir ? "folder" : "file" }
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { Layout.fillWidth: true; text: st.menu ? st.menu.rowTitle(jr.row) : ""; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                Text { Layout.fillWidth: true; text: st.menu ? st.menu.rowSubWhen(jr.row) : ""; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
        MouseArea { id: ja; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: mouse => mouse.button === Qt.RightButton ? jr.options() : jr.picked(); onPressAndHold: jr.options() }
    }
    component Pill: Rectangle {
        id: pl
        property string label
        property string icon: ""
        property bool primary: false
        property bool lit: false
        signal picked()
        implicitWidth: plRow.implicitWidth + 28; implicitHeight: 36
        radius: height / 2
        color: primary ? Theme.accent : plMa.containsMouse || lit ? Theme.tileOver : Theme.tile
        border.width: 1; border.color: primary ? "transparent" : lit ? Theme.accent : Theme.tileEdge
        transform: GelPress { pressed: plMa.pressed; item: pl }
        Row {
            id: plRow
            anchors.centerIn: parent
            spacing: 6
            Icon { visible: pl.icon !== ""; anchors.verticalCenter: parent.verticalCenter; name: pl.icon; size: 14; color: pl.primary ? Theme.accentInk : Theme.text }
            Text { anchors.verticalCenter: parent.verticalCenter; text: pl.label; color: pl.primary ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: pl.primary ? Font.DemiBold : Font.Normal }
        }
        MouseArea { id: plMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pl.picked() }
    }
}
