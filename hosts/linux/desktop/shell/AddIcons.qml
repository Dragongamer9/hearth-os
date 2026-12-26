// Desktop › right-click › Add icons… (the owner, Dec 24, 2026: "add the ability to add desktop icons on the right click
// menu"): your folders and the Trash, and every app, as tiles. Press one to put it on the desktop, press it again to take
// it off (it goes to the Trash, so nothing is lost). What's ticked is what's really in the Desktop folder now, looked at
// when this opens and after each change (hearth-desk desktop-added). Made when first opened (shell.qml's Loader).
// Mouse and touch: press. Keyboard and controller: arrows, Enter (A), Esc (B); type to search (Y on the controller).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: root
    property bool shown: false
    property var placed: ({})                // {id: true}: what's on the desktop, by app id or "place:downloads"
    property var places: []                // [{id, name, icon}] the folders this PC really has, and the Trash
    property string problem: ""
    property string busy: ""
    property int sel: 0
    readonly property string query: field.text.trim().toLowerCase()
    readonly property var apps: AppEntries.values.filter(a => !a.noDisplay && a.name !== "")
        .sort((a, b) => a.name.localeCompare(b.name)).map(a => ({ id: a.id.replace(/\.desktop$/, ""), name: a.name, icon: a.icon, words: (a.name + " " + a.genericName + " " + a.keywords.join(" ")).toLowerCase() }))
    readonly property var tiles: shown ? places.map(p => Object.assign({ words: p.name.toLowerCase() }, p)).concat(apps).filter(t => query === "" || t.words.indexOf(query) >= 0) : []
    onQueryChanged: { sel = 0; grid.positionViewAtBeginning(); }

    function open(scr) {
        if (scr) screen = scr;
        field.text = ""; problem = ""; busy = ""; sel = 0;
        look();
        shown = true;
        field.forceActiveFocus();
    }
    function close() { shown = false; }
    function look() {
        DeskState.call(["desktop-added"], (r, err) => {
            if (err || !r) { problem = err || "Hearth couldn't look in your Desktop folder"; return; }
            const m = {};
            for (const id of r.added || []) m[id] = true;
            placed = m;
            places = r.places || [];
        });
    }
    function press(t) {
        if (!t || busy !== "") return;
        busy = t.id; problem = "";
        DeskState.call([placed[t.id] ? "desktop-remove" : "desktop-add", t.id], (r, err) => {
            busy = "";
            if (err) problem = err;
            look();
        });
    }
    function move(d) { if (tiles.length) { sel = Math.max(0, Math.min(tiles.length - 1, sel + d)); grid.positionViewAtIndex(sel, GridView.Contain); } }

    visible: ScreenBack.here && shown
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-dialog"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "#80000000"
    MouseArea { anchors.fill: parent; onClicked: root.close() }

    Rectangle {
        id: card
        anchors.centerIn: parent
        width: Math.min(parent.width - 32, 760)
        height: Math.min(parent.height - 32, 640)
        radius: Theme.radius + 6
        color: Theme.panel                 // solid: what's behind never shows through the names
        border.color: Theme.line
        MouseArea { anchors.fill: parent }

        ColumnLayout {
            anchors { fill: parent; margins: 22 }
            spacing: 12
            RowLayout {
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 3
                    Text { Layout.fillWidth: true; text: "Add icons to the desktop"; color: Theme.text; font.family: Theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; elide: Text.ElideRight }
                    Text { Layout.fillWidth: true; text: "Press one to put it on the desktop. Press it again to take it off."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap }
                }
                Rectangle {
                    implicitWidth: doneText.implicitWidth + 36; implicitHeight: 40
                    radius: Theme.r(12)
                    color: Theme.accent
                    Text { id: doneText; anchors.centerIn: parent; text: "Done"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.close() }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 44
                radius: Theme.r(12)
                color: Theme.bg2
                border.color: Theme.accent
                Icon { id: glass; anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter } name: "search"; size: 18; color: Theme.muted }
                TextInput {
                    id: field
                    anchors { left: glass.right; leftMargin: 10; right: parent.right; rightMargin: 14; top: parent.top; bottom: parent.bottom }
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.accentInk
                    font.family: Theme.font; font.pixelSize: 15
                    clip: true
                    Text { anchors.fill: parent; verticalAlignment: Text.AlignVCenter; visible: field.text === ""; text: "Search apps and folders"; color: Theme.muted; font: field.font }
                    Keys.onPressed: event => {
                        switch (event.key) {
                        case Qt.Key_Escape: if (field.text !== "") field.text = ""; else root.close(); break;
                        case Qt.Key_Return: case Qt.Key_Enter: root.press(root.tiles[root.sel]); break;
                        case Qt.Key_Down: root.move(grid.perRow); break;
                        case Qt.Key_Up: root.move(-grid.perRow); break;
                        case Qt.Key_Tab: root.move(1); break;
                        case Qt.Key_Backtab: root.move(-1); break;
                        case Qt.Key_Right: if (field.cursorPosition < field.text.length) return; root.move(1); break;
                        case Qt.Key_Left: if (field.text !== "" && root.sel === 0) return; root.move(-1); break;
                        default: return;
                        }
                        event.accepted = true;
                    }
                }
            }
            // The icons are hidden: what's added wouldn't show. Your setting changes only when you press this.
            Rectangle {
                visible: !DeskState.desktopIcons
                Layout.fillWidth: true
                implicitHeight: 46
                radius: Theme.r(12)
                color: Theme.panel2
                RowLayout {
                    anchors { fill: parent; leftMargin: 14; rightMargin: 8 }
                    Text { Layout.fillWidth: true; text: "Desktop icons are hidden right now"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; elide: Text.ElideRight }
                    Rectangle {
                        implicitWidth: showText.implicitWidth + 28; implicitHeight: 32
                        radius: Theme.r(10); color: Theme.bg2; border.color: Theme.line
                        Text { id: showText; anchors.centerIn: parent; text: "Show them"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: DeskState.setDesktopIcons(true) }
                    }
                }
            }
            Text { visible: root.problem !== ""; Layout.fillWidth: true; text: root.problem; color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap }
            GridView {
                id: grid
                Layout.fillWidth: true
                Layout.fillHeight: true
                readonly property int perRow: Math.max(2, Math.floor(width / 116))
                cellWidth: Math.floor(width / perRow)
                cellHeight: 112
                clip: true
                model: root.tiles
                boundsBehavior: Flickable.StopAtBounds
                Text { anchors.centerIn: parent; visible: root.shown && grid.count === 0; text: "Nothing here is called that"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                delegate: Item {
                    id: cell
                    required property var modelData
                    required property int index
                    readonly property bool added: root.placed[modelData.id] === true
                    width: grid.cellWidth; height: grid.cellHeight
                    Rectangle {
                        anchors { fill: parent; margins: 4 }
                        radius: Theme.r(12)
                        color: cell.added ? Qt.alpha(Theme.accent, 0.16) : over.containsMouse ? Theme.panel2 : "transparent"
                        border.width: root.sel === cell.index ? 2 : 1
                        border.color: root.sel === cell.index ? Theme.accent : cell.added ? Qt.alpha(Theme.accent, 0.5) : "transparent"
                        opacity: root.busy === cell.modelData.id ? 0.5 : 1
                        AppIcon { anchors { top: parent.top; topMargin: 12; horizontalCenter: parent.horizontalCenter } icon: cell.modelData.icon; appId: cell.modelData.id; size: 44 }
                        Text {
                            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 6 }
                            height: 34
                            horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignTop
                            text: cell.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 12
                            wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                        }
                        Rectangle {
                            visible: cell.added
                            anchors { right: parent.right; top: parent.top; margins: 6 }
                            width: 20; height: 20; radius: 10; color: Theme.accent
                            Icon { anchors.centerIn: parent; name: "check"; size: 13; color: Theme.accentInk }
                        }
                        MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.sel = cell.index; root.press(cell.modelData); } }
                    }
                }
            }
            Text { Layout.fillWidth: true; text: "For a file or folder of yours: drag it from Files onto the desktop, or copy it and paste it there."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap }
        }
    }
}
