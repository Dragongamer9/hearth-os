// The overview for desktop layouts (docs/mockups/desktop-layouts/layouts-3-gnome-style-overview.png), where KWin's
// own Overview isn't there (labwc): "Type to search" at the top, the desktop you're on shrunk with its windows side by
// side and their names under them, the previous and the next desktops at the sides, and the dash (your pinned apps, a
// line, the app grid). Opened by the desktops pill and Task view (LayoutBlock.qml), Super+Tab when a layout has them,
// or `quickshell ipc -p <shell> call overview toggle`. Esc, a click outside or opening something closes it.
// Typing searches the windows here; Enter with nothing matching searches the app menu.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: ov
    property bool shown: false
    property string query: ""
    signal searchRequested(string text)
    visible: ScreenBack.here && shown
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    // under the main bar, which stays (GNOME-style: the bar shows over the overview)
    margins.top: DeskState.barTop
    color: "transparent"
    WlrLayershell.namespace: "hearth-overview"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    function toggle() { if (shown) close(); else open(); }
    // The picked window (arrow keys, or the controller's D-pad: Pad.qml sends it arrows, Enter and Esc here).
    property int sel: 0
    readonly property int cols: Math.max(1, Math.min(3, shownWins.length))
    function move(d) { if (shownWins.length) sel = Math.max(0, Math.min(Math.min(9, shownWins.length) - 1, sel + d)); }
    onQueryChanged: sel = 0
    function open() { query = ""; sel = Math.max(0, wins.slice(0, 9).findIndex(t => t.activated)); shown = true; keys.forceActiveFocus(); }
    function close() { shown = false; }

    readonly property var wins: (WinList.toplevels ? WinList.toplevels.values : [])
        .filter(t => !/quickshell|hearth-(launcher|overview)/i.test(t.appId || "") && (t.title || t.appId))
    readonly property var shownWins: query === "" ? wins : wins.filter(t => (String(t.title || "") + " " + String(t.appId || "")).toLowerCase().indexOf(query.toLowerCase()) >= 0)
    // The GNOME theme (docs/mockups/whole-themes/gnome-1-overview): the desktop with its own wallpaper, the next and the
    // previous one at the sides, each window with its app's icon on its lower edge; a plain grey behind it all.
    readonly property bool gnome: Settings.theme === "gnome"
    readonly property color back: Theme.dark ? "#2c2c30" : "#d8d8dc"
    readonly property string wall: {
        const f = Theme.wall;
        return f.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + f.slice(8) + ".jpg") : f.startsWith("/") ? "file://" + f : "";
    }
    component Wall: Item {
        property real rad: 26
        anchors.fill: parent
        visible: ov.gnome && ov.wall !== ""
        // round corners without a shader: a ring in the backdrop's colour over the picture's square corners
        Image { anchors.fill: parent; source: ov.gnome && ov.shown ? ov.wall : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 1600; clip: true }
        Rectangle { anchors { fill: parent; margins: -12 } color: "transparent"; border.width: 12; border.color: ov.back; radius: parent.rad + 12 }
    }
    readonly property var dash: (DeskState.pins || []).slice(0, 10).map(id => AppIcons.entryFor(id)).filter(e => !!e)

    Loader { id: deskData; active: ov.shown; visible: false; source: "DeskSwitcher.qml" }
    readonly property int deskCount: deskData.item ? deskData.item.sets.length : 1
    readonly property int deskAt: deskData.item ? Math.max(0, deskData.item.activeIndex) : 0

    Rectangle { anchors.fill: parent; color: ov.gnome ? ov.back : Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, 0.98) }
    MouseArea { anchors.fill: parent; onClicked: ov.close() }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: ov.close()
        Keys.onPressed: e => {
            const step = { [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -ov.cols, [Qt.Key_Down]: ov.cols }[e.key];
            if (step !== undefined) { ov.move(step); e.accepted = true; }
            else if (e.key === Qt.Key_Backspace) { ov.query = ov.query.slice(0, -1); e.accepted = true; }
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                if (ov.shownWins.length) { ov.shownWins[Math.min(ov.sel, ov.shownWins.length - 1)].activate(); ov.close(); }
                else if (ov.query !== "") { const q = ov.query; ov.close(); ov.searchRequested(q); }
                e.accepted = true;
            } else if (e.text && e.text.length === 1 && e.text >= " ") { ov.query += e.text; e.accepted = true; }
        }
    }

    // ---- "Type to search"
    Rectangle {
        id: search
        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: ov.gnome ? 18 : 66 }
        width: Math.min(ov.gnome ? 440 : 600, parent.width - 80); height: 46
        radius: ov.gnome ? 23 : Theme.r(23)
        color: ov.gnome ? Theme.panel3 : Qt.rgba(Theme.bg2.r, Theme.bg2.g, Theme.bg2.b, 0.9)
        border.width: ov.gnome && ov.query === "" ? 0 : 1
        border.color: ov.query !== "" ? Theme.accent : Theme.line
        Row {
            anchors { left: parent.left; leftMargin: 20; verticalCenter: parent.verticalCenter }
            spacing: 12
            Icon { name: "search"; size: 18; color: ov.gnome ? Theme.text : Theme.accent; anchors.verticalCenter: parent.verticalCenter }
            Text { text: ov.query === "" ? "Type to search" : ov.query; color: ov.query === "" ? Theme.muted : Theme.text; font.family: Theme.font; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter }
        }
    }

    // ---- the previous and the next desktops, at the sides
    Rectangle {
        visible: ov.deskAt > 0
        anchors { right: stage.left; rightMargin: ov.gnome ? 105 : 30; verticalCenter: stage.verticalCenter }
        width: ov.gnome ? stage.width : 220; height: stage.height * (ov.gnome ? 1 : 0.8); radius: ov.gnome ? 26 : Theme.r(18)
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.35)
        Wall {}
        MouseArea { anchors.fill: parent; onClicked: if (deskData.item) deskData.item.go(ov.deskAt - 1) }
    }
    Rectangle {
        visible: ov.deskAt < ov.deskCount - 1
        anchors { left: stage.right; leftMargin: ov.gnome ? 105 : 30; verticalCenter: stage.verticalCenter }
        width: ov.gnome ? stage.width : 220; height: stage.height * (ov.gnome ? 1 : 0.8); radius: ov.gnome ? 26 : Theme.r(18)
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.35)
        Wall {}
        MouseArea { anchors.fill: parent; onClicked: if (deskData.item) deskData.item.go(ov.deskAt + 1) }
    }

    // ---- the desktop you're on, shrunk: its windows side by side, their names under them
    Rectangle {
        id: stage
        anchors { horizontalCenter: parent.horizontalCenter; top: search.bottom; topMargin: ov.gnome ? 52 : 40; bottom: dashBox.top; bottomMargin: ov.gnome ? 90 : 30 }
        width: ov.gnome && ov.screen ? Math.min(parent.width - 420, height * ov.screen.width / ov.screen.height) : Math.min(parent.width - 500, height * 1.6)
        radius: ov.gnome ? 26 : Theme.r(24)
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.45)
        Wall {}
        MouseArea { anchors.fill: parent; onClicked: ov.close() }
        Flow {
            id: flow
            anchors.centerIn: parent
            width: parent.width - 120
            spacing: 50
            readonly property real cardW: Math.max(220, Math.min(560, (width - spacing) / Math.max(1, Math.min(3, ov.shownWins.length))))
            Repeater {
                model: ov.shownWins.slice(0, 9)
                Column {
                    id: card
                    required property var modelData
                    required property int index
                    readonly property bool lit: ca.containsMouse || index === ov.sel
                    spacing: 18
                    Rectangle {
                        width: flow.cardW; height: flow.cardW * 0.66
                        radius: Theme.r(10)
                        color: Theme.bg2
                        border.color: card.lit || card.modelData.activated && !ov.gnome ? Theme.accent : Theme.line
                        border.width: card.lit ? ov.gnome ? 3 : 2 : 1
                        Rectangle {   // its title bar
                            x: parent.border.width; y: x; width: parent.width - 2 * x; height: 40; radius: parent.radius - x
                            color: Theme.panel
                            Text { anchors.centerIn: parent; width: parent.width - 30; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: card.modelData.title || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        }
                        // the window itself, where the compositor can give its picture (Firebox)
                        Loader {
                            anchors { fill: parent; margins: 1 }
                            active: ov.shown && !WinList.bridged
                            sourceComponent: ScreencopyView { captureSource: card.modelData; live: false; constraintSize: Qt.size(flow.cardW, flow.cardW * 0.66) }
                            id: pic
                            readonly property bool shows: !!item && item.hasContent === true
                            visible: shows
                        }
                        AppIcon { anchors.centerIn: parent; anchors.verticalCenterOffset: ov.gnome ? parent.height / 2 - 4 : 20; visible: ov.gnome || !pic.shows; size: ov.gnome ? 56 : 64; appId: card.modelData.appId || ""; icon: ""; source: AppIcons.ofWindow(card.modelData) }
                        MouseArea { id: ca; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { card.modelData.activate(); ov.close(); } }
                    }
                    Text {
                        visible: !ov.gnome
                        readonly property var e: AppIcons.entryFor(card.modelData.appId)
                        text: e ? String(e.name) : String(card.modelData.appId || card.modelData.title || "")
                        color: Theme.muted; font.family: Theme.font; font.pixelSize: 14
                    }
                }
            }
        }
        Text { visible: ov.shownWins.length === 0; anchors.centerIn: parent; text: ov.query === "" ? "No windows open" : "No window called “" + ov.query + "”: Enter searches your apps"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
    }

    // ---- the dash: your pinned apps, a line, the app grid
    Rectangle {
        id: dashBox
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 26 }
        width: dashRow.implicitWidth + (ov.gnome ? 36 : 24); height: ov.gnome ? 88 : 76
        radius: ov.gnome ? 30 : Theme.r(20)
        color: ov.gnome ? Qt.lighter(ov.back, Theme.dark ? 1.28 : 1.06) : Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.85)
        border.width: ov.gnome ? 0 : 1; border.color: Theme.line
        Row {
            id: dashRow
            anchors.centerIn: parent
            spacing: ov.gnome ? 15 : 8
            Repeater {
                model: ov.dash
                Rectangle {
                    required property var modelData
                    width: ov.gnome ? 64 : 56; height: width; radius: Theme.r(14)
                    color: da.containsMouse ? Theme.panel3 : "transparent"
                    readonly property bool open: ov.wins.some(t => { const e = AppIcons.entryFor(t.appId); return !!e && e.id === modelData.id; })
                    Rectangle { visible: ov.gnome && parent.open; anchors { horizontalCenter: parent.horizontalCenter; top: parent.bottom; topMargin: 4 } width: 5; height: 5; radius: 2.5; color: Theme.text }
                    AppIcon { anchors.centerIn: parent; size: ov.gnome ? 60 : 44; appId: parent.modelData.id || ""; icon: parent.modelData.icon || "" }
                    MouseArea { id: da; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { parent.modelData.execute(); ov.close(); } }
                }
            }
            Rectangle { visible: ov.dash.length > 0; width: 1; height: 44; color: Theme.line; anchors.verticalCenter: parent.verticalCenter }
            Rectangle {
                width: ov.gnome ? 64 : 56; height: width; radius: Theme.r(14)
                color: ga.containsMouse ? Theme.panel3 : ov.gnome ? "transparent" : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.06)
                Icon { anchors.centerIn: parent; name: ov.gnome ? "dots9" : "grid"; size: ov.gnome ? 34 : 26 }
                MouseArea { id: ga; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { ov.close(); ov.searchRequested(""); } }
            }
        }
    }
}
