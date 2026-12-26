// The KDE Plasma theme's app menu (docs/mockups/whole-themes/kde-1-desktop): from the corner with the flame: you and the
// search along the top, the kinds of apps down the left, that kind's apps beside them (Favorites: this room's pins, as
// a grid), and Applications, Places, Sleep, Restart and Shut down along the bottom.
// Keys / controller: Up / Down (D-pad) in the kinds, Right into the apps, arrows there, Left back, Enter (A) opens, the
// Menu key (X) for options, typing (Y) searches, Tab (LB / RB) Applications or Places, Esc (B) back or closed.
// Drawn over Launcher.qml (`menu`), which has the lists, search and actions; loaded by file name.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: st
    property var menu: null
    readonly property color scrim: Qt.rgba(0, 0, 0, 0.05)
    readonly property bool wantsLive: false
    property string tab: "apps"             // apps | places
    property string zone: "kinds"           // kinds | items
    property int kind: 0
    property int cur: 0
    readonly property bool searching: field.text.trim() !== ""
    readonly property string home: Quickshell.env("HOME") || "/"
    readonly property Item glassItem: panel
    readonly property real glassRad: panel.rad

    // The kinds, as the freedesktop menus name them; one with no apps isn't shown.
    readonly property var allKinds: [
        { id: "fav", name: "Favorites", icon: "sparkle" },
        { id: "all", name: "All applications", icon: "dots9" },
        { id: "Development", name: "Development", icon: "wrench", cats: ["Development"] },
        { id: "Education", name: "Education", icon: "books", cats: ["Education", "Science"] },
        { id: "Game", name: "Games", icon: "pad", cats: ["Game"] },
        { id: "Graphics", name: "Graphics", icon: "image", cats: ["Graphics"] },
        { id: "Network", name: "Internet", icon: "globe", cats: ["Network"] },
        { id: "AudioVideo", name: "Multimedia", icon: "music", cats: ["AudioVideo", "Audio", "Video"] },
        { id: "Office", name: "Office", icon: "doc", cats: ["Office"] },
        { id: "Settings", name: "Settings", icon: "tune", cats: ["Settings"] },
        { id: "System", name: "System", icon: "bolt", cats: ["System"] },
        { id: "Utility", name: "Utilities", icon: "edit", cats: ["Utility"] },
        { id: "other", name: "Other", icon: "dot", cats: [] }
    ]
    function kindOf(a) {
        const c = a && a.categories ? Array.from(a.categories) : [];
        for (const k of allKinds) if (k.cats && k.cats.some(x => c.indexOf(x) >= 0)) return k.id;
        return "other";
    }
    readonly property var byKind: {
        const o = {};
        for (const a of menu ? menu.allApps : []) { const k = kindOf(a); (o[k] = o[k] || []).push(a); }
        return o;
    }
    readonly property var kinds: allKinds.filter(k => k.id === "fav" || k.id === "all" || (byKind[k.id] || []).length > 0)
    readonly property string kindId: (kinds[Math.min(kind, kinds.length - 1)] || { id: "fav" }).id
    readonly property var places: [
        { name: "Home", icon: "home", run: () => st.menu.openFolder(st.home) },
        { name: "Desktop", icon: "display", run: () => st.menu.openFolder(st.home + "/Desktop") },
        { name: "Documents", icon: "doc", run: () => st.menu.openFolder(st.home + "/Documents") },
        { name: "Downloads", icon: "download", run: () => st.menu.openFolder(st.home + "/Downloads") },
        { name: "Pictures", icon: "image", run: () => st.menu.openFolder(st.home + "/Pictures") },
        { name: "Music", icon: "music", run: () => st.menu.openFolder(st.home + "/Music") },
        { name: "Games", icon: "pad", run: () => { st.menu.close(); st.menu.pageRequested("games"); } },
        { name: "Your devices", icon: "link", run: () => { st.menu.close(); st.menu.pageRequested("link"); } }
    ]
    readonly property var items: !menu ? [] : tab === "places" ? places : kindId === "fav" ? (menu.roomPins.length ? menu.roomPins : menu.frequent) : kindId === "all" ? menu.allApps : byKind[kindId] || []
    readonly property bool asGrid: tab === "apps" && kindId === "fav"
    readonly property int cols: asGrid ? 4 : 1

    function searchText(t) { field.text = t; field.cursorPosition = t.length; field.forceActiveFocus(); }
    function opened() { tab = "apps"; zone = "kinds"; kind = 0; cur = 0; field.text = ""; field.forceActiveFocus(); }
    function run(i) { const e = items[i]; if (!e) return; if (tab === "places") e.run(); else menu.launch(e); }
    function options(i) { const e = items[i], it = tab === "apps" && e ? (asGrid ? grid.itemAtIndex(i) : list.itemAtIndex(i)) : null; if (it) menu.rowMenu({ kind: "app", item: e }, it); }
    function pickKind(i) { kind = Math.max(0, Math.min(kinds.length - 1, i)); cur = 0; list.positionViewAtBeginning(); }

    MouseArea { anchors.fill: parent; onClicked: st.menu.close() }

    Rectangle {
        id: panel
        readonly property real rad: Theme.r(9)
        width: Math.min(st.width - 16, 700)
        height: Math.min(st.height - DeskState.topInset - DeskState.bottomInset - 16, 548)
        readonly property point pos: st.menu ? st.menu.panelPos(width, height, "corner") : Qt.point(0, 0)
        x: pos.x; y: pos.y
        radius: rad
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, Math.max(0.93, Theme.glassAlpha))
        border.width: 1; border.color: Theme.line
        clip: true
        MouseArea { anchors.fill: parent }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 1
            spacing: 0
            // ---- you, the search, Settings
            RowLayout {
                Layout.fillWidth: true; Layout.margins: 12
                spacing: 13
                Rectangle {
                    implicitWidth: 36; implicitHeight: 36; radius: 18; color: Theme.accent
                    Text { anchors.centerIn: parent; text: st.menu ? st.menu.userName.charAt(0).toUpperCase() : ""; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold }
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 34; radius: Theme.r(5); color: Theme.panel2
                    border.width: 1; border.color: Theme.accent
                    Icon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 16; color: Theme.muted }
                    TextInput {
                        id: field
                        anchors { fill: parent; leftMargin: 37; rightMargin: 12 }
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.text; selectionColor: Theme.accent; clip: true
                        font.family: Theme.font; font.pixelSize: 14
                        focus: true
                        onTextChanged: results.query = text
                        Text { anchors.verticalCenter: parent.verticalCenter; visible: !field.text; text: "Search…"; color: Theme.muted; font: field.font }
                        Keys.onPressed: e => st.key(e)
                    }
                }
                Hot { icon: "tune"; label: ""; tip: "Settings"; onPicked: st.menu.power("settings") }
            }
            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }

            MenuSearch { id: results; visible: st.searching; menu: st.menu; webRow: true; Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 12 }

            RowLayout {
                visible: !st.searching
                Layout.fillWidth: true; Layout.fillHeight: true
                spacing: 0
                // ---- the kinds
                ListView {
                    id: kindList
                    visible: st.tab === "apps"
                    Layout.preferredWidth: 200; Layout.fillHeight: true
                    Layout.margins: 7
                    clip: true; spacing: 1
                    boundsBehavior: Flickable.StopAtBounds
                    model: st.kinds
                    currentIndex: st.kind
                    delegate: Rectangle {
                        id: kd
                        required property var modelData
                        required property int index
                        readonly property bool on: st.kind === index
                        width: ListView.view.width; height: 36; radius: Theme.r(5)
                        color: on ? Theme.accent : kma.containsMouse ? Theme.panel3 : "transparent"
                        border.width: on && st.zone === "kinds" && SettingsNav.input === "pad" ? 2 : 0; border.color: Theme.text
                        Accessible.role: Accessible.ListItem
                        Accessible.name: modelData.name
                        Row {
                            anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                            spacing: 12
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: kd.modelData.icon; size: 19; color: kd.on ? Theme.accentInk : Theme.text }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: kd.modelData.name; color: kd.on ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        }
                        MouseArea { id: kma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { st.zone = "kinds"; st.pickKind(kd.index); } }
                    }
                }
                Rectangle { visible: st.tab === "apps"; Layout.fillHeight: true; implicitWidth: 1; color: Theme.line }
                // ---- Favorites: a grid
                GridView {
                    id: grid
                    visible: st.asGrid
                    Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 12
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    cellWidth: Math.floor(width / 4); cellHeight: 106
                    model: st.asGrid ? st.items : []
                    delegate: Item {
                        id: gd
                        required property var modelData
                        required property int index
                        width: grid.cellWidth; height: grid.cellHeight
                        Rectangle {
                            anchors { fill: parent; margins: 3 }
                            radius: Theme.r(5)
                            readonly property bool lit: st.zone === "items" && st.cur === gd.index
                            color: lit || gma.containsMouse ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.2) : "transparent"
                            border.width: lit || gma.containsMouse ? 1 : 0; border.color: Theme.accent
                            Column {
                                anchors.centerIn: parent; width: parent.width - 8; spacing: 8
                                AppIcon { anchors.horizontalCenter: parent.horizontalCenter; size: 48; icon: gd.modelData.icon || ""; appId: gd.modelData.id || "" }
                                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: gd.modelData.name || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                            }
                            MouseArea { id: gma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: m => { st.zone = "items"; st.cur = gd.index; if (m.button === Qt.RightButton) st.options(gd.index); else st.run(gd.index); } }
                        }
                    }
                }
                // ---- a kind's apps, or Places: a list
                ListView {
                    id: list
                    visible: !st.asGrid
                    Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 8
                    clip: true; spacing: 1
                    boundsBehavior: Flickable.StopAtBounds
                    model: st.asGrid ? [] : st.items
                    delegate: Rectangle {
                        id: ld
                        required property var modelData
                        required property int index
                        readonly property bool lit: st.zone === "items" && st.cur === index
                        width: ListView.view.width; height: 42; radius: Theme.r(5)
                        color: lit || lma.containsMouse ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.2) : "transparent"
                        border.width: lit ? 1 : 0; border.color: Theme.accent
                        RowLayout {
                            anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                            spacing: 12
                            AppIcon { visible: st.tab === "apps"; size: 28; icon: st.tab === "apps" ? ld.modelData.icon || "" : ""; appId: st.tab === "apps" ? ld.modelData.id || "" : "" }
                            Icon { visible: st.tab === "places"; name: st.tab === "places" ? ld.modelData.icon : "dot"; size: 21; color: Theme.text }
                            Text { text: ld.modelData.name || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: st.tab === "apps" ? ld.modelData.genericName || ld.modelData.comment || "" : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                        }
                        MouseArea { id: lma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: m => { st.zone = "items"; st.cur = ld.index; if (m.button === Qt.RightButton) st.options(ld.index); else st.run(ld.index); } }
                    }
                }
            }

            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.line }
            // ---- Applications, Places; Sleep, Restart, Shut down
            RowLayout {
                Layout.fillWidth: true; Layout.margins: 8; Layout.leftMargin: 12; Layout.rightMargin: 12
                spacing: 6
                Hot { icon: "dots9"; label: "Applications"; on: st.tab === "apps"; onPicked: { st.tab = "apps"; st.zone = "kinds"; st.cur = 0; } }
                Hot { icon: "folder"; label: "Places"; on: st.tab === "places"; onPicked: { st.tab = "places"; st.zone = "items"; st.cur = 0; } }
                Item { Layout.fillWidth: true }
                Hot { icon: "sleep"; label: "Sleep"; onPicked: st.menu.power("sleep") }
                Hot { icon: "restart"; label: "Restart"; onPicked: st.menu.power("restart") }
                Hot { icon: "power"; label: "Shut down"; onPicked: st.menu.power("shutdown") }
                Hot { id: more; icon: "chevu"; label: ""; tip: "Game Mode, Lock, Log out and more"; onPicked: st.menu.powerMenu(more, true) }
            }
        }
    }

    function key(e) {
        e.accepted = true;
        if (searching) {
            switch (e.key) {
            case Qt.Key_Down: results.move(1); return;
            case Qt.Key_Up: results.move(-1); return;
            case Qt.Key_Return: case Qt.Key_Enter: results.activate(); return;
            case Qt.Key_Menu: results.options(); return;
            case Qt.Key_Tab: results.nextFilter(1); return;
            case Qt.Key_Backtab: results.nextFilter(-1); return;
            case Qt.Key_Escape: field.text = ""; return;
            }
            e.accepted = false;
            return;
        }
        const n = items.length;
        const see = () => { if (asGrid) grid.positionViewAtIndex(cur, GridView.Contain); else list.positionViewAtIndex(cur, ListView.Contain); };
        switch (e.key) {
        case Qt.Key_Tab: case Qt.Key_Backtab: tab = tab === "apps" ? "places" : "apps"; zone = tab === "apps" ? "kinds" : "items"; cur = 0; return;
        case Qt.Key_Escape: if (zone === "items" && tab === "apps") zone = "kinds"; else menu.close(); return;
        case Qt.Key_Up: if (zone === "kinds") pickKind(kind - 1); else { cur = Math.max(0, cur - cols); see(); } return;
        case Qt.Key_Down: if (zone === "kinds") pickKind(kind + 1); else { cur = Math.min(n - 1, cur + cols); see(); } return;
        case Qt.Key_Right: if (zone === "kinds") { if (n) { zone = "items"; cur = 0; } } else if (asGrid) { cur = Math.min(n - 1, cur + 1); see(); } return;
        case Qt.Key_Left: if (zone === "items") { if (asGrid && cur % cols > 0) { cur--; see(); } else if (tab === "apps") zone = "kinds"; } return;
        case Qt.Key_Return: case Qt.Key_Enter: if (zone === "kinds") { if (n) { zone = "items"; cur = 0; } } else run(cur); return;
        case Qt.Key_Menu: if (zone === "items") options(cur); return;
        }
        e.accepted = false;
    }

    component Hot: Rectangle {
        id: hb
        property string icon
        property string label
        property string tip: label
        property bool on: false
        signal picked()
        implicitWidth: hr.implicitWidth + (label === "" ? 14 : 24); implicitHeight: 34; radius: Theme.r(5)
        color: on ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22) : hma.containsMouse ? Theme.panel3 : "transparent"
        Accessible.role: Accessible.Button
        Accessible.name: tip
        Row {
            id: hr
            anchors.centerIn: parent
            spacing: 8
            Icon { anchors.verticalCenter: parent.verticalCenter; name: hb.icon; size: 18; color: Theme.text }
            Text { visible: hb.label !== ""; anchors.verticalCenter: parent.verticalCenter; text: hb.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
        }
        MouseArea { id: hma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: hb.picked() }
    }
}
