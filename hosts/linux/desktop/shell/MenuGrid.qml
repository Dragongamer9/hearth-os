// GNOME's app grid (docs/mockups/whole-themes/gnome-3-yours): every app across the screen under "Type to search", in
// pages, with folders: drop one app on another to make one; it opens as a card with a name you can change (the pencil),
// and dragging an app out of the card takes it out. The order and the folders are yours (Settings.startMenu; start-pins.js).
// Keys / controller: arrows, Enter (A) opens, the Menu key (X) moves things and makes folders, Tab (LB / RB) turns the
// page, typing (Y) searches, Esc (B) back, then closed. Drawn over Launcher.qml (`menu`); loaded by file name.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "start-pins.js" as P

Item {
    id: st
    property var menu: null
    readonly property color scrim: Theme.dark ? "#2c2c30" : "#d8d8dc"
    readonly property bool wantsLive: false
    readonly property bool searching: field.text.trim() !== ""
    readonly property string query: field.text
    property int page: 0
    property int cur: 0
    property int cardCur: 0
    property string folder: ""
    readonly property var cfg: Settings.startMenu || {}
    // yours first, in your order; an app you installed since goes at the end, A to Z
    readonly property var apps: {
        const all = menu ? menu.apps : [], o = Array.isArray(cfg.order) ? cfg.order : [];
        const mine = o.map(id => all.find(a => a.id === id)).filter(a => !!a);
        return mine.concat(all.filter(a => o.indexOf(a.id) < 0));
    }
    readonly property int cols: Math.max(4, Math.min(8, Math.floor((width - 160) / 170)))
    readonly property int rowsN: Math.max(2, Math.min(4, Math.floor((height - 270) / 158)))
    readonly property var named: P.foldersOf(cfg.folders).find(f => f.id === folder) || null
    function searchText(t) { field.text = t; field.cursorPosition = t.length; field.forceActiveFocus(); }
    function focusSearch() { field.forceActiveFocus(); }
    function opened() { page = 0; cur = 0; folder = ""; field.text = ""; field.forceActiveFocus(); }
    onNamedChanged: if (!named) folder = ""

    MouseArea { anchors.fill: parent; onClicked: { if (st.folder !== "") st.folder = ""; else st.menu.close(); }
        onWheel: w => { if (!st.searching && st.folder === "") st.turn(w.angleDelta.y > 0 ? -1 : 1); } }
    function turn(d) { page = Math.max(0, Math.min(grid.pages - 1, page + d)); cur = 0; }

    Rectangle {
        id: box
        anchors.horizontalCenter: parent.horizontalCenter
        y: DeskState.topInset + 18
        width: Math.min(440, parent.width - 60); height: 46; radius: 23; color: Theme.panel3
        Icon { x: 20; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 18; color: Theme.text }
        TextInput {
            id: field
            anchors { fill: parent; leftMargin: 50; rightMargin: 20 }
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.text; selectionColor: Theme.accent; clip: true
            font.family: Theme.font; font.pixelSize: 15
            focus: true
            onTextChanged: { results.query = text; st.folder = ""; }
            Text { anchors.verticalCenter: parent.verticalCenter; visible: !field.text; text: "Type to search"; color: Theme.muted; font: field.font }
            Keys.onPressed: e => st.key(e)
        }
    }
    MenuSearch { id: results; visible: st.searching; menu: st.menu; webRow: true; anchors { top: box.bottom; topMargin: 26; bottom: parent.bottom; bottomMargin: 40 } width: Math.min(900, parent.width - 60); anchors.horizontalCenter: parent.horizontalCenter }

    StartPins {
        id: grid
        visible: !st.searching
        opacity: st.folder !== "" ? 0.35 : 1
        anchors.horizontalCenter: parent.horizontalCenter
        width: st.cols * 170
        y: box.y + box.height + Math.max(24, (st.height - DeskState.bottomInset - box.y - box.height - st.rowsN * 158 - 50) / 2)
        menu: st.menu
        apps: st.apps
        keepOrder: l => setMenu({ order: l })
        popFolders: true; pins: false
        cols: st.cols; perPage: st.cols * st.rowsN; cellH: 154; iconSize: 84
        page: st.page
        cur: SettingsNav.input === "mouse" && st.cur === 0 ? -1 : st.cur
        onFolderPicked: id => { st.folder = id; st.cardCur = 0; }
        onPagesChanged: st.page = Math.min(st.page, pages - 1)
    }
    Row {   // the pages
        visible: !st.searching && grid.pages > 1
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: DeskState.bottomInset + 26 }
        spacing: 12
        Repeater {
            model: grid.pages
            delegate: Rectangle { required property int index; width: 10; height: 10; radius: 5; color: Theme.text; opacity: index === st.page ? 1 : 0.35
                MouseArea { anchors { fill: parent; margins: -7 } cursorShape: Qt.PointingHandCursor; onClicked: { st.page = parent.index; st.cur = 0; } } }
        }
    }

    // ---- a folder, open
    Rectangle {
        visible: st.folder !== "" && !st.searching
        anchors.centerIn: parent
        width: 420; height: Math.min(parent.height - 120, cardCol.implicitHeight + 48); radius: 34; color: Theme.panel2
        MouseArea { anchors.fill: parent }
        ColumnLayout {
            id: cardCol
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 24 }
            spacing: 18
            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 12
                TextInput {
                    id: nameF
                    text: st.named ? st.named.name : ""
                    color: Theme.text; selectionColor: Theme.accent; selectByMouse: true; maximumLength: 40
                    font.family: Theme.font; font.pixelSize: 22; font.weight: Font.Bold
                    Accessible.name: "The folder's name"
                    onEditingFinished: { if (st.named && text.trim() !== "" && text !== st.named.name) grid.setMenu({ folders: P.rename(P.foldersOf(st.cfg.folders), st.folder, text) }); }
                    Keys.onReturnPressed: field.forceActiveFocus()
                    Keys.onEscapePressed: field.forceActiveFocus()
                }
                Icon { name: "edit"; size: 16; color: Theme.text; MouseArea { anchors { fill: parent; margins: -8 } cursorShape: Qt.PointingHandCursor; onClicked: { nameF.forceActiveFocus(); nameF.selectAll(); } } }
            }
            StartPins {
                id: card
                Layout.fillWidth: true; Layout.preferredHeight: implicitHeight
                menu: st.menu; apps: st.apps
                pins: false; heads: false
                open: st.folder
                cols: 3; cellH: 114; iconSize: 66
                cur: SettingsNav.input === "mouse" ? -1 : st.cardCur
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
            e.accepted = false; return;
        }
        const on = folder !== "" ? card : grid, n = on.cells.length;
        const d = { [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -on.cols, [Qt.Key_Down]: on.cols }[e.key];
        if (d !== undefined) {
            if (folder !== "") { cardCur = Math.max(0, Math.min(n - 1, cardCur + d)); return; }
            if (e.key === Qt.Key_Right && cur === n - 1 && page < grid.pages - 1) turn(1);
            else if (e.key === Qt.Key_Left && cur === 0 && page > 0) { turn(-1); cur = grid.cells.length - 1; }
            else cur = Math.max(0, Math.min(n - 1, cur + d));
            return;
        }
        switch (e.key) {
        case Qt.Key_Tab: turn(1); return;
        case Qt.Key_Backtab: turn(-1); return;
        case Qt.Key_F2: if (folder !== "") { nameF.forceActiveFocus(); nameF.selectAll(); } return;
        case Qt.Key_Return: case Qt.Key_Enter: on.run(folder !== "" ? cardCur : cur); return;
        case Qt.Key_Menu: on.options(folder !== "" ? cardCur : cur); return;
        case Qt.Key_Escape: if (folder !== "") folder = ""; else menu.close(); return;
        }
        e.accepted = false;
    }
}
