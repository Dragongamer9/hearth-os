// The "Centred" app menu (Settings › Appearance › Bar and dock › App menu): a centred panel over the dock or the
// bottom bar. The overhaul's desk-08 parts (shared with every style): the search first with Y; Pinned in [room] with
// Edit (this room's own pins, in pages of 18; MenuRoomPins.qml) or the empty room's card; Jump back in; All apps with
// A–Z ▾ and a letter rail; you with this PC's name, Lock, Sleep and Power ▾ along the bottom.
// Keys / controller: arrows (D-pad) move, Enter (A) opens, Esc (B) goes back or closes, the Menu key (X) for options,
// typing (Y brings the keyboard) searches, Tab / Shift+Tab (RB / LB) turn the page or change the search filter.
// Drawn over Launcher.qml (`menu`), which has the lists, search and actions; loaded by file name.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "menu-nav.js" as Nav
import "start-pins.js" as P

Item {
    id: st
    property var menu: null
    // (Glass: the board's desktop stays bright behind the menu, the bar and its icons too)
    readonly property color scrim: win ? Qt.rgba(0.02, 0.02, 0.03, 0.04) : Theme.liquid ? Qt.rgba(0.02, 0.02, 0.03, 0.06) : Qt.rgba(0.02, 0.02, 0.03, 0.35)
    readonly property bool wantsLive: false
    property string view: "home"            // home | all
    property int page: 0
    property bool allRec: false             // Recommended's More
    property int cur: 0                     // the item with the focus ring (home: pinned then recommended; all: the list)
    readonly property bool searching: field.text.trim() !== ""
    // Mantel refreshed (board 12): two rows of six, "Jump back in", the board's search words
    readonly property bool refreshed: Theme.lookBar.tiles === true && !win
    // The centered-taskbar theme (docs/mockups/whole-themes, the first desktop): a smaller sheet, three rows of six pins with no tiles,
    // Recommended, and only you and Power along the bottom (Lock, Sleep and the rest are in Power's menu).
    readonly property bool win: Theme.taskbarTheme
    // Glass (board 2): one see-through sheet, the icons as their own coloured tiles, four "Jump back in" glass cards,
    // and you (picture, name, this PC's name) with lock and power as round glass buttons.
    readonly property bool glass: Theme.liquid && Theme.clearTiles
    property string pcName: ""
    // Glass on a short screen (a 1920x1080 handheld at 150 % is 720 tall): smaller cells so every row fits (red flag 16)
    readonly property bool roomy: panel.height >= 760
    readonly property int pad: win ? 30 : glass && !roomy ? 18 : 26
    Process {
        running: true
        command: ["sh", "-c", "cat /etc/hostname 2>/dev/null || hostname"]
        stdout: StdioCollector { onStreamFinished: st.pcName = text.trim() }
    }
    readonly property int perPage: refreshed ? 12 : 18
    readonly property bool more: win && (Settings.startMenu || {}).pins === "more"     // Show more pins: five rows, no Recommended
    readonly property bool folderOpen: win && startPins.open !== ""
    // Glass: Jump back in (real things you had lately, Launcher.qml jumpBack); the other menus: Recommended
    // desk-08 (every style gets the overhaul menu's parts): Jump back in, and this room's own pins (Pinned in [room])
    readonly property var recList: !menu ? [] : menu.jumpBack
    readonly property var recShown: !menu || more || folderOpen ? [] : win && allRec ? menu.recommended.concat(menu.jumpBack.filter(x => !menu.recommended.some(y => menu.rowTitle(y) === menu.rowTitle(x)))) : recList
    readonly property var pinned: menu ? menu.roomPins : []
    readonly property int pages: win ? startPins.pages : Math.max(1, Math.ceil(pinned.length / perPage))
    readonly property var pageApps: pinned.slice(page * perPage, page * perPage + perPage)
    function searchText(t) { field.text = t; field.cursorPosition = t.length; field.forceActiveFocus(); }   // (the "launcher query" IPC)
    function opened() { view = "home"; allRec = false; startPins.open = ""; page = 0; cur = 0; field.text = ""; field.forceActiveFocus(); }
    // the glass sheet and its corners (Launcher.qml asks Firebox to blur what's behind it, on Firebox)
    readonly property Item glassItem: panel
    readonly property real glassRad: st.glass ? 34 : Theme.r(18)

    MouseArea { anchors.fill: parent; onClicked: st.menu.close() }

    Item {
        id: panel
        width: Math.min(st.width - 32, st.win ? 650 : 860)
        height: Math.min(st.height - (DeskState.topInset + DeskState.bottomInset) - 24, st.win ? 640 : 820)
        readonly property point pos: st.menu ? st.menu.panelPos(width, height, "centre") : Qt.point(0, 0)
        x: pos.x; y: pos.y
        MouseArea { anchors.fill: parent }
        Rectangle { anchors.fill: parent; radius: Theme.r(18); color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.97); border.color: Theme.line; visible: frame.status !== Loader.Ready }
        Loader { id: frame; anchors.fill: parent; source: "Frame.qml"; onLoaded: { item.solid = true; item.firebox = Qt.binding(() => DeskState.firebox);   /* (Glass too: labwc cannot blur windows behind it, so a thinner sheet let their words show through) */ item.rad = Qt.binding(() => st.glass ? 34 : Theme.r(18)); } }

        ColumnLayout {
            anchors { fill: parent; margins: st.pad; bottomMargin: 0 }
            spacing: st.glass && !st.roomy ? 8 : 14
            clip: true

            // ---- search
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: st.glass ? 54 : st.win ? 38 : 48
                radius: st.glass || st.win ? height / 2 : Theme.r(24)
                color: st.glass ? Theme.tile : Qt.rgba(Theme.bg2.r, Theme.bg2.g, Theme.bg2.b, 0.85)
                border.width: (st.glass || st.win) && !(field.activeFocus && (st.searching || st.cur < 0)) ? 1 : 2
                border.color: field.activeFocus && (st.searching || st.cur < 0) ? Theme.accent : st.glass ? Theme.tileEdge : Theme.line
                Icon { x: 18; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 18; color: Theme.muted }
                TextInput {
                    id: field
                    anchors { fill: parent; leftMargin: 48; rightMargin: 52 }
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.text; selectionColor: Theme.accent
                    font.family: Theme.font; font.pixelSize: st.win ? 14 : 16
                    focus: true
                    onTextChanged: { results.query = text; st.cur = 0; }
                    Text { anchors.verticalCenter: parent.verticalCenter; visible: !field.text && !st.win; text: "Search apps, games, files, settings and the web"; color: Theme.muted; font: field.font }
                    Text { anchors.verticalCenter: parent.verticalCenter; visible: !field.text && st.win; text: "Search for apps, settings, and documents"; color: Theme.muted; font: field.font }
                    Keys.onPressed: e => st.key(e)
                }
                MenuHints { visible: !st.win || SettingsNav.input === "pad"; anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } model: [{ b: st.searching ? "B" : "Y", t: "" }] }
            }

            // ---- search results
            MenuSearch {
                id: results
                webRow: true
                visible: st.searching
                menu: st.menu
                Layout.fillWidth: true
                Layout.fillHeight: true
            }

            // ---- Pinned in [room] with Edit (desk-08: MenuRoomPins.qml; the pins themselves are this grid)
            MenuRoomPins {
                id: roomPins
                visible: !st.searching && st.view === "home" && !(st.win && (st.allRec || st.folderOpen))
                Layout.fillWidth: true
                menu: st.menu
                showPins: false
                pinsMenu: st.win
                allApps: true
                plain: st.win
                ember: st.glass   // board 2: the ember "All apps ›"
                onAllAppsPicked: { st.view = "all"; st.cur = 0; }
            }
            StartPins {
                id: startPins
                visible: st.win && !st.searching && st.view === "home" && !st.allRec && !roomPins.empty
                Layout.fillWidth: true
                Layout.preferredHeight: implicitHeight
                menu: st.win ? st.menu : null
                page: st.page; perPage: st.more ? 30 : 18
                cur: st.cur
            }
            GridLayout {
                id: grid
                visible: !st.win && !st.searching && st.view === "home" && !roomPins.editing
                Layout.fillWidth: true
                columns: 6
                rowSpacing: 4
                columnSpacing: 4
                Repeater {
                    id: pinRep
                    model: st.view === "home" && !st.win ? st.pageApps : []
                    delegate: Cell {
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        entry: modelData
                        lit: st.cur === index
                        onPicked: roomPins.editing ? Activities.setMenuPin(modelData.id, false) : st.menu.launch(modelData)
                        onOptions: { st.cur = index; st.options(); }
                    }
                }
            }
            Row {   // page dots
                visible: !st.searching && st.view === "home" && st.pages > 1 && !st.allRec
                Layout.alignment: Qt.AlignHCenter
                spacing: 6
                Repeater {
                    model: st.pages
                    delegate: Rectangle {
                        required property int index
                        width: index === st.page ? 18 : 7; height: 7; radius: 3.5
                        color: index === st.page ? Theme.accent : Theme.muted
                        MouseArea { anchors.fill: parent; anchors.margins: -4; onClicked: { st.page = index; st.cur = 0; } }
                    }
                }
            }

            // ---- Recommended
            RowLayout {
                visible: !st.searching && st.view === "home" && recRep.count > 0
                Layout.fillWidth: true
                Layout.topMargin: 4
                Text { text: "Jump back in"; visible: !st.win; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                Text { text: "Recommended"; visible: st.win; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                Item { Layout.fillWidth: true }
                MenuPill { visible: st.win; label: st.allRec ? "‹ Back" : "More ›"; onPicked: { st.allRec = !st.allRec; st.cur = 0; } }
            }
            GridLayout {
                visible: !st.searching && st.view === "home"
                Layout.fillWidth: true
                columns: 2
                rowSpacing: st.glass ? 12 : 2
                columnSpacing: st.glass ? 14 : 12
                Repeater {
                    id: recRep
                    model: st.view === "home" ? st.recShown : []
                    delegate: RecRow {
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        row: modelData
                        lit: st.cur === st.pinCount + index
                        onPicked: st.menu.openRow(modelData)
                        onOptions: { st.cur = st.pinCount + index; st.options(); }
                    }
                }
            }
            Item { visible: !st.searching && st.view === "home"; Layout.fillHeight: true }

            // ---- All apps (A–Z)
            RowLayout {
                visible: !st.searching && st.view === "all"
                Layout.fillWidth: true
                Text { text: "All apps"; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                Item { Layout.fillWidth: true }
                MenuSortPill { menu: st.menu }
                SmallButton { label: "‹ Back"; onPicked: { st.view = "home"; st.cur = 0; } }
            }
            RowLayout {
                visible: !st.searching && st.view === "all"
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 4
            ListView {
                id: allList
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: st.view === "all" && st.menu ? st.menu.allApps : []
                currentIndex: st.cur
                boundsBehavior: Flickable.StopAtBounds
                delegate: Item {
                    id: ar
                    required property var modelData
                    required property int index
                    readonly property bool head: st.menu.letterHead(st.menu.allApps, index)
                    width: ListView.view.width
                    height: (head ? 30 : 0) + 46
                    Text { visible: ar.head; text: st.menu.letterOf(ar.modelData); x: 10; y: 6; color: Theme.accent; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                    Rectangle {
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                        height: 46; radius: Theme.r(8)
                        color: st.cur === ar.index ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : aa.containsMouse ? Theme.panel2 : "transparent"
                        border.width: st.cur === ar.index ? 2 : 0; border.color: Theme.accent
                        RowLayout {
                            anchors { fill: parent; leftMargin: 12 }
                            spacing: 12
                            AppIcon { size: 28; icon: ar.modelData.icon || ""; appId: ar.modelData.id || "" }
                            Text { Layout.fillWidth: true; text: ar.modelData.name; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        }
                        MouseArea {
                            id: aa; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: mouse => { st.cur = ar.index; if (mouse.button === Qt.RightButton) st.options(); else st.menu.launch(ar.modelData); }
                        }
                    }
                }
            }

            // the letter rail: press one to jump (desk-08)
            MenuLetterRail {
                Layout.alignment: Qt.AlignTop
                menu: st.menu
                railHeight: allList.height
                onJump: l => { const i = st.menu.letterIndex(l); if (i >= 0) { st.cur = i; allList.positionViewAtIndex(i, ListView.Beginning); } }
            }
            }

            // ---- you, hints, Settings and Power
            Rectangle {
                Layout.fillWidth: true
                Layout.leftMargin: -st.pad; Layout.rightMargin: -st.pad
                implicitHeight: st.glass ? (st.roomy ? 84 : 60) : st.win ? 62 : 66
                color: st.glass ? "transparent" : Qt.rgba(Theme.bg2.r, Theme.bg2.g, Theme.bg2.b, 0.45)
                radius: Theme.r(18)
                Rectangle { visible: !st.glass; anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: Theme.line }
                RowLayout {
                    anchors { fill: parent; leftMargin: st.pad; rightMargin: 20 }
                    spacing: 12
                    Rectangle {
                        implicitWidth: st.glass ? 46 : st.win ? 33 : 36; implicitHeight: implicitWidth; radius: implicitWidth / 2; color: Theme.accent
                        clip: true
                        Text { anchors.centerIn: parent; text: st.menu ? st.menu.userName.charAt(0).toUpperCase() : ""; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: st.glass ? 19 : 16; font.bold: true }
                        // Glass: your picture (~/.face, as the lock screen shows it); the letter without one
                        Image { anchors.fill: parent; visible: status === Image.Ready; source: "file://" + Quickshell.env("HOME") + "/.face"; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                    }
                    Text { text: st.menu ? st.menu.userName : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: st.glass ? 17 : 15; font.weight: Font.DemiBold }
                    Text { visible: st.pcName !== "" && !st.win; text: st.pcName; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
                    Item { Layout.fillWidth: true }
                    MenuHints { visible: st.width > 1100 && !st.win && (!st.glass || SettingsNav.input === "pad"); model: [{ b: "A", t: "Open" }, { b: "B", t: "Close" }, { b: "X", t: "Options" }, { b: "Y", t: "Search" }] }
                    RowLayout {   // (the taskbar theme has these in Power's menu)
                    visible: !st.win
                    spacing: 12
                    RoundButton { visible: !st.glass; icon: "gear"; tip: "Settings"; onPicked: st.menu.power("settings") }   // (Glass: Settings is pinned, and found by search)
                    // desk-08: Lock, Sleep, Power ▾ (as the Hearth menu)
                    // (Glass, board 2: as round glass buttons, Sleep beside them)
                    MenuPill { visible: !st.glass; icon: "lock"; label: "Lock"; onPicked: st.menu.power("lock") }
                    MenuPill { visible: !st.glass; icon: "sleep"; label: "Sleep"; onPicked: st.menu.power("sleep") }
                    MenuPill { id: powerBtn; visible: !st.glass; icon: "power"; label: "Power ▾"; onPicked: st.menu.powerMenu(powerBtn, true) }
                    }
                    // the folders by the power button (right-click one, or Pinned's menu, for which)
                    Repeater {
                        model: st.win ? P.placesOf((Settings.startMenu || {}).places) : []
                        delegate: RoundButton { required property var modelData; icon: modelData.icon; tip: modelData.name; onPicked: modelData.id === "settings" ? st.menu.power("settings") : st.menu.openFolder(Quickshell.env("HOME") + modelData.dir) }
                    }
                    RoundButton { visible: st.glass; icon: "lock"; tip: "Lock"; onPicked: st.menu.power("lock") }
                    RoundButton { visible: st.glass; icon: "sleep"; tip: "Sleep"; onPicked: st.menu.power("sleep") }
                    RoundButton { id: powerRound; visible: st.glass || st.win; icon: "power"; tip: "Power ▾"; onPicked: st.menu.powerMenu(powerRound, true) }
                }
            }
        }
    }

    // ------------------------------------------------------------------ keys (the controller types these)
    readonly property int pinCount: win ? (allRec ? 0 : startPins.cells.length) : pinRep.count
    function navItems() {
        const out = [];
        const pins = win ? startPins.rep : pinRep;
        for (let i = 0; i < pinCount; i++) out.push(pins.itemAt(i));
        for (let i = 0; i < recRep.count; i++) out.push(recRep.itemAt(i));
        return out;
    }
    function options() {
        if (view === "all") { const e = menu.allApps[cur]; const it = allList.itemAtIndex(cur); if (e && it) menu.rowMenu({ kind: "app", item: e }, it); return; }
        const items = navItems(), it = items[cur];
        if (!it) return;
        if (win && cur < pinCount) startPins.options(cur);
        else if (cur < pinCount) menu.rowMenu({ kind: "app", item: pageApps[cur] }, it);
        else menu.rowMenu(recShown[cur - pinCount], it);
    }
    function activate() {
        if (view === "all") { const e = menu.allApps[cur]; if (e) menu.launch(e); return; }
        if (win && cur < pinCount) startPins.run(cur);
        else if (cur < pinCount) { const e = pageApps[cur]; if (e) { if (roomPins.editing) Activities.setMenuPin(e.id, false); else menu.launch(e); } }
        else { const r = recShown[cur - pinCount]; if (r) menu.openRow(r); }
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
        if (view === "all") {
            const n = menu.allApps.length;
            switch (e.key) {
            case Qt.Key_Down: cur = Math.min(n - 1, cur + 1); allList.positionViewAtIndex(cur, ListView.Contain); break;
            case Qt.Key_Up: cur = Math.max(0, cur - 1); allList.positionViewAtIndex(cur, ListView.Contain); break;
            case Qt.Key_Return: case Qt.Key_Enter: activate(); break;
            case Qt.Key_Menu: options(); break;
            case Qt.Key_Escape: case Qt.Key_Left: view = "home"; cur = 0; break;
            default: return;
            }
            e.accepted = true;
            return;
        }
        const items = navItems();
        switch (e.key) {
        case Qt.Key_Left: case Qt.Key_Right: case Qt.Key_Up: case Qt.Key_Down: {
            const dx = e.key === Qt.Key_Left ? -1 : e.key === Qt.Key_Right ? 1 : 0, dy = e.key === Qt.Key_Up ? -1 : e.key === Qt.Key_Down ? 1 : 0;
            const n = Nav.nearest(items, cur, dx, dy);
            if (n >= 0) cur = n;
            else if (dx !== 0 && cur < pinCount && pages > 1) { page = (page + dx + pages) % pages; cur = 0; }
            break;
        }
        case Qt.Key_Tab: page = (page + 1) % pages; cur = 0; break;
        case Qt.Key_Backtab: page = (page - 1 + pages) % pages; cur = 0; break;
        case Qt.Key_Return: case Qt.Key_Enter: activate(); break;
        case Qt.Key_Menu: options(); break;
        case Qt.Key_Escape: if (startPins.back()) {} else if (allRec) { allRec = false; cur = 0; } else if (roomPins.editing) roomPins.editing = false; else menu.close(); break;
        default: return;
        }
        e.accepted = true;
    }

    // ------------------------------------------------------------------ building blocks
    component Cell: Rectangle {
        id: c
        property var entry: null
        property bool lit: false
        signal picked()
        signal options()
        implicitHeight: st.glass ? (st.roomy ? 126 : 86) : st.refreshed ? 112 : st.win ? 88 : 96
        radius: Theme.r(st.refreshed ? 14 : 10)
        color: lit ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : ca.containsMouse ? Theme.panel2 : "transparent"
        border.width: lit ? 2 : 0
        border.color: Theme.accent
        Column {
            anchors.centerIn: parent
            spacing: 8
            Rectangle {   // Mantel refreshed (board 12): each app's icon sits in its own rounded tile (Glass: the icon is the tile)
                anchors.horizontalCenter: parent.horizontalCenter
                width: st.glass ? (st.roomy ? 64 : 46) : st.refreshed ? 60 : st.win ? 36 : 40; height: width; radius: Theme.r(14)
                color: st.refreshed && !st.glass ? Theme.panel2 : "transparent"; border.width: st.refreshed && !st.glass ? 1 : 0; border.color: Theme.line
                AppIcon { anchors.centerIn: parent; size: st.glass ? (st.roomy ? 64 : 46) : st.refreshed || st.win ? 36 : 40; icon: c.entry ? (c.entry.icon || "") : ""; appId: c.entry ? (c.entry.id || "") : "" }
            }
            Text { width: c.width - 10; horizontalAlignment: Text.AlignHCenter; text: c.entry ? c.entry.name : ""; elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap; color: Theme.text; font.family: Theme.font; font.pixelSize: st.glass ? 14 : 12 }
        }
        MouseArea { id: ca; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: mouse => mouse.button === Qt.RightButton ? c.options() : c.picked() }
    }
    component RecRow: Rectangle {
        id: rr
        property var row: null
        property bool lit: false
        signal picked()
        signal options()
        implicitHeight: st.glass ? (st.roomy ? 70 : 54) : 58
        // Glass: each one is a clear-glass card; Liquid Glass's concentric corners (the sheet's 34 less its padding)
        radius: st.glass ? Math.max(10, 34 - st.pad) : Theme.r(10)
        color: lit ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) : ra.containsMouse ? (st.glass ? Theme.tileOver : Theme.panel2) : st.glass ? Theme.tile : "transparent"
        border.width: lit ? 2 : st.glass ? 1 : 0
        border.color: lit || !st.glass ? Theme.accent : Theme.tileEdge
        RowLayout {
            anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
            spacing: 12
            Item {
                implicitWidth: 40; implicitHeight: 40
                AppIcon { anchors.centerIn: parent; visible: !!rr.row && rr.row.kind === "app"; size: 36; icon: rr.row && rr.row.kind === "app" ? (rr.row.item.icon || "") : ""; appId: rr.row && rr.row.kind === "app" ? (rr.row.item.id || "") : "" }
                Rectangle {
                    anchors.fill: parent; visible: !!rr.row && rr.row.kind !== "app"; radius: Theme.r(8); color: st.glass ? Theme.tileOver : Theme.panel3; clip: true
                    Image { anchors.fill: parent; visible: status === Image.Ready; fillMode: Image.PreserveAspectCrop; asynchronous: true; source: rr.row && rr.row.kind === "game" ? (rr.row.item.icon || rr.row.item.cover || "") : "" }
                    Icon { anchors.centerIn: parent; size: 18; visible: !rr.row || rr.row.kind !== "game"; name: !rr.row ? "file" : rr.row.kind === "page" ? (rr.row.item.icon || "gear") : rr.row.kind === "game" ? "pad" : rr.row.item.pics ? "image" : rr.row.item.dir ? "folder" : "file" }
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { Layout.fillWidth: true; text: st.menu ? st.menu.rowTitle(rr.row) : ""; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                Text { Layout.fillWidth: true; text: st.menu ? (st.glass ? st.menu.rowSubWhen(rr.row) : st.menu.rowSub(rr.row)) : ""; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
        MouseArea { id: ra; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: mouse => mouse.button === Qt.RightButton ? rr.options() : rr.picked() }
    }
    component SmallButton: Rectangle {
        id: sb
        property string label
        signal picked()
        implicitWidth: sbt.implicitWidth + 24; implicitHeight: 30
        radius: Theme.r(8)
        color: sba.containsMouse ? Theme.panel3 : Theme.panel2
        Text { id: sbt; anchors.centerIn: parent; text: sb.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
        MouseArea { id: sba; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: sb.picked() }
    }
    component RoundButton: Rectangle {
        id: rb
        property string icon
        property string tip
        signal picked()
        implicitWidth: st.glass ? 48 : 42; implicitHeight: implicitWidth
        radius: st.glass ? width / 2 : Theme.r(12)
        color: st.glass ? (rba.containsMouse ? Theme.tileOver : Theme.tile) : rba.containsMouse ? Theme.panel3 : st.win ? "transparent" : Theme.panel2
        border.width: st.glass ? 1 : 0
        border.color: Theme.tileEdge
        Icon { anchors.centerIn: parent; name: rb.icon; size: 20 }
        MouseArea { id: rba; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: rb.picked() }
    }
}
