// The Mac theme's apps and search (docs/mockups/whole-themes/mac-2-settings): one sheet in the middle of the screen. The
// search along its top, what you type finished in grey after it; the best match, files and your other things below, in
// groups. With nothing typed, every app as a grid.
// Keys / controller: typing (Y) searches, arrows (D-pad) move, Enter (A) opens, Tab (LB / RB) the search's kinds, the
// Menu key (X) for options, Esc (B) clears, then closes. Drawn over Launcher.qml (`menu`); loaded by file name.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: st
    property var menu: null
    readonly property color scrim: "transparent"
    readonly property bool wantsLive: false
    readonly property bool searching: field.text.trim() !== ""
    readonly property string query: field.text
    property int cur: 0
    readonly property Item glassItem: panel
    readonly property real glassRad: 20
    readonly property var apps: menu ? menu.pinnedFirst : []
    readonly property string best: results.rows.length && menu ? menu.rowTitle(results.rows[0]) : ""
    // the rest of the best match's name, in grey after what you typed
    readonly property string rest: searching && best.toLowerCase().indexOf(field.text.toLowerCase()) === 0 ? best.slice(field.text.length) : ""
    readonly property int cols: Math.max(3, Math.floor(grid.width / 104))
    function searchText(t) { field.text = t; field.cursorPosition = t.length; field.forceActiveFocus(); }
    function focusSearch() { field.forceActiveFocus(); }
    function opened() { cur = 0; field.text = ""; field.forceActiveFocus(); }

    MouseArea { anchors.fill: parent; onClicked: st.menu.close() }

    Rectangle {
        id: panel
        width: Math.min(st.width - 32, 680)
        height: Math.min(st.height - DeskState.topInset - DeskState.bottomInset - 40, st.searching ? 470 : 560)
        x: (st.width - width) / 2
        y: Math.max(DeskState.topInset + 16, Math.min(st.height * 0.18, st.height - DeskState.bottomInset - height - 20))
        radius: 20
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, Math.max(0.88, Theme.glassAlpha))
        border.width: 1; border.color: Theme.line
        clip: true
        Behavior on height { enabled: !Settings.reduceMotion; NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
        MouseArea { anchors.fill: parent }
        ColumnLayout {
            anchors.fill: parent
            spacing: 0
            Item {
                Layout.fillWidth: true
                implicitHeight: 60
                Icon { x: 20; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 24; color: Theme.text }
                TextInput {
                    id: field
                    anchors { fill: parent; leftMargin: 58; rightMargin: 64 }
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.text; selectionColor: Theme.accent; clip: true
                    font.family: Theme.font; font.pixelSize: 23
                    focus: true
                    onTextChanged: { results.query = text; st.cur = 0; }
                    Text { anchors.verticalCenter: parent.verticalCenter; visible: !field.text; text: "Search apps, files and settings"; color: Theme.muted; font: field.font }
                    Text { x: field.contentWidth + 1; anchors.verticalCenter: parent.verticalCenter; visible: st.rest !== "" && field.contentWidth < field.width - 40; width: Math.max(0, field.width - x); elide: Text.ElideRight; text: st.rest; color: Theme.muted; font: field.font }
                    Keys.onPressed: e => st.key(e)
                }
                AppIcon {
                    readonly property var hit: results.rows[0] || null
                    visible: st.searching && !!hit && hit.kind === "app"
                    anchors { right: parent.right; rightMargin: 18; verticalCenter: parent.verticalCenter }
                    size: 34; icon: visible ? hit.item.icon || "" : ""; appId: visible ? hit.item.id || "" : ""
                }
                Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: Theme.line }
            }
            MenuSearch { id: results; visible: st.searching; menu: st.menu; webRow: true; preview: false; plain: true; chips: SettingsNav.input === "pad"; Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 12 }
            GridView {
                id: grid
                visible: !st.searching
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 14
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                cellWidth: Math.floor(width / st.cols); cellHeight: 104
                model: st.searching ? [] : st.apps
                delegate: Item {
                    id: gd
                    required property var modelData
                    required property int index
                    width: grid.cellWidth; height: grid.cellHeight
                    Rectangle {
                        anchors { fill: parent; margins: 3 }
                        radius: 12
                        color: gma.containsMouse || st.cur === gd.index && SettingsNav.input !== "mouse" ? Theme.panel3 : "transparent"
                        border.width: st.cur === gd.index && SettingsNav.input === "pad" ? 2 : 0; border.color: Theme.accent
                        Column {
                            anchors.centerIn: parent; width: parent.width - 6; spacing: 7
                            AppIcon { anchors.horizontalCenter: parent.horizontalCenter; size: 54; icon: gd.modelData.icon || ""; appId: gd.modelData.id || "" }
                            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: gd.modelData.name || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                        }
                        MouseArea { id: gma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: m => { st.cur = gd.index; if (m.button === Qt.RightButton) st.menu.rowMenu({ kind: "app", item: gd.modelData }, gd); else st.menu.launch(gd.modelData); } }
                    }
                }
            }
        }
    }
    function key(e) {
        e.accepted = true;
        if (searching) {
            switch (e.key) {
            case Qt.Key_Down: results.move(1); return;
            case Qt.Key_Up: results.move(-1); return;
            case Qt.Key_Right: if (rest !== "" && field.cursorPosition === field.text.length) { field.text = best; return; } break;
            case Qt.Key_Return: case Qt.Key_Enter: results.activate(); return;
            case Qt.Key_Menu: results.options(); return;
            case Qt.Key_Tab: results.nextFilter(1); return;
            case Qt.Key_Backtab: results.nextFilter(-1); return;
            case Qt.Key_Escape: field.text = ""; return;
            }
            e.accepted = false;
            return;
        }
        const n = apps.length, d = { [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -cols, [Qt.Key_Down]: cols }[e.key];
        if (d !== undefined) { cur = Math.max(0, Math.min(n - 1, cur + d)); grid.positionViewAtIndex(cur, GridView.Contain); return; }
        switch (e.key) {
        case Qt.Key_Return: case Qt.Key_Enter: if (apps[cur]) menu.launch(apps[cur]); return;
        case Qt.Key_Menu: { const it = grid.itemAtIndex(cur); if (it) menu.rowMenu({ kind: "app", item: apps[cur] }, it); return; }
        case Qt.Key_Escape: menu.close(); return;
        }
        e.accepted = false;
    }
}
