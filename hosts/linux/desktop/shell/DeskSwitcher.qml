// Virtual desktops on the taskbar: one small button per desktop (labwc's <desktops> in rc.xml), the one you're
// on lit. Click to switch, scroll to step through them. Super+Ctrl+Left/Right switch from the keyboard.
// Loaded by Bar.qml through a Loader: it needs Quickshell 0.3's WindowManager module and a labwc with the
// ext-workspace protocol (0.8.3+); without them it stays empty and the taskbar simply doesn't show it.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.WindowManager

Item {
    id: root
    property bool portrait: false
    property bool island: false        // Mantel 2026's islands: round pills, the one you're on long and lit, no box
    property real pillSize: 24
    // The desktops, in order: [{ name, active, set }] (set: the Windowset, for activate()).
    // On KWin (HEARTH_WM=kwin) and Firehold's own compositor the desktops come from WinList (KWin's hearthwindows
    // script, Firehold's window IPC), not ext-workspace.
    readonly property var sets: {
        if (WinList.wmDesktops) return WinList.desktops.map(d => ({ name: d.name || "", active: d.active === true, set: null }));
        const all = Array.from(WindowManager.windowsets || []).filter(w => w && w.shouldDisplay !== false);
        all.sort((a, b) => {
            const ca = a.coordinates || [], cb = b.coordinates || [];
            for (let i = 0; i < Math.max(ca.length, cb.length); i++) if ((ca[i] || 0) !== (cb[i] || 0)) return (ca[i] || 0) - (cb[i] || 0);
            // No coordinates (labwc doesn't send them): by name, numbers in order ("Desktop 2" before "Desktop 10"),
            // so the first desktop is the first button and the one you start on isn't shown as "3".
            return String(a.name || "").localeCompare(String(b.name || ""), undefined, { numeric: true });
        });
        return all.map(w => ({ name: w.name || "", active: w.active, set: w }));
    }
    readonly property int activeIndex: sets.findIndex(s => s.active)
    function go(i) {
        if (WinList.wmDesktops) { WinList.goDesktop(i + 1); return; }
        const s = sets[i];
        if (s && s.set.canActivate !== false) s.set.activate();
    }

    // Rooms replace the 1 2 3 4 desktops (the Mantel overhaul, Dec 12): the bar shows the room; with rooms turned off
    // (Settings › Hearth › Rooms) the desktops come back as before.
    // KDE Plasma's pager (its whole theme): small screens, two rows, the one you're on filled; there with rooms on too
    readonly property bool pager: Settings.theme === "plasma" && island
    readonly property bool wanted: sets.length > 1 && (Settings.roomsOff === true || pager)
    implicitWidth: wanted ? grid.implicitWidth + 8 : 0
    implicitHeight: wanted ? grid.implicitHeight + 8 : 0

    Rectangle {
        anchors.fill: parent
        visible: !root.island
        radius: 10
        color: Theme.bg2
        border.color: Theme.line
    }
    GridLayout {
        id: grid
        anchors.centerIn: parent
        flow: root.portrait && !root.pager ? GridLayout.TopToBottom : GridLayout.LeftToRight
        rows: root.pager || root.portrait ? -1 : 1
        columns: root.pager ? Math.max(1, Math.ceil(root.sets.length / 2)) : root.portrait ? 1 : -1
        rowSpacing: 3
        columnSpacing: 3
        Repeater {
            model: root.sets
            delegate: Rectangle {
                id: pill
                required property var modelData
                required property int index
                implicitWidth: root.pager ? (root.portrait ? 19 : 27) : root.island && modelData.active ? root.pillSize * 1.7 : root.pillSize
                implicitHeight: root.pager ? (root.portrait ? 13 : 19) : root.pillSize
                radius: root.pager ? 2 : root.island ? Theme.r(root.pillSize / 2) : 7
                color: modelData.active ? Theme.accent : pa.containsMouse ? Theme.panel3 : root.pager ? Theme.panel2 : root.island ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.07) : "transparent"
                Behavior on implicitWidth { NumberAnimation { duration: Theme.quick } }
                Text {
                    anchors.centerIn: parent
                    visible: !root.pager
                    text: pill.index + 1
                    color: pill.modelData.active ? Theme.accentInk : Theme.muted
                    font.family: Theme.font
                    font.pixelSize: 12
                    font.bold: pill.modelData.active
                }
                MouseArea {
                    id: pa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.go(pill.index)
                }
            }
        }
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.NoButton
        onWheel: w => {
            const n = root.sets.length;
            if (n > 1 && w.angleDelta.y !== 0) root.go(Math.max(0, Math.min(n - 1, root.activeIndex + (w.angleDelta.y > 0 ? -1 : 1))));
        }
    }
}
