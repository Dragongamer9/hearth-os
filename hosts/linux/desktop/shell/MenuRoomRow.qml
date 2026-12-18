// "In this room" (Rooms board 6, docs/mockups/rooms/rooms-6-menu.png; checklist docs/mockups/checklists/rooms-more.md):
// the row at the top of the Centred app menu, above Pinned. The room you're in (its icon and name in its colour),
// "Change ›" (opens "Where are you?"), and the apps that belong to the room: the ones open in it first (pressing one
// brings its window back), then the ones that open when you walk in, then the room's own pinned apps. Up to six.
// Every look keeps its own shapes: this row only takes the accent (the room's colour, or yours: Theme.accent).
// Loaded by file name from MenuCentred.qml (a problem here never stops the menu); Activities is only read here.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: rr
    property var menu: null
    property int cur: -1                    // the menu's focus ring, when it's on one of these tiles
    property bool compact: false
    signal picked()
    spacing: compact ? 6 : 10

    // [{ entry, name, icon, appId, win }] (win: an open window in this room, brought back instead of opening another)
    readonly property var apps: {
        void Activities.seen; void Activities.current; void AppEntries.rev;
        const r = Activities.cur, out = [], seen = {};
        const add = (entry, win, appId) => {
            const key = entry ? entry.id : appId;
            if (!key || seen[key] || out.length >= 6) return;
            seen[key] = true;
            out.push({ entry: entry, win: win, appId: appId || (entry ? entry.id : ""), icon: entry ? (entry.icon || "") : "", name: entry ? entry.name : (win && win.title ? win.title : appId) });
        };
        for (const e of Activities.seen) {
            if (e.act !== Activities.current && e.act !== "*") continue;
            if (!e.t || !e.t.appId) continue;
            add(AppIcons.entryFor(e.t.appId), e.t, e.t.appId);
        }
        for (const id of (r && r.opens) || []) add(AppEntries.byId(id), null, id);
        for (const id of (r && r.pins) || []) add(AppEntries.byId(id), null, id);
        return out.filter(a => a.entry || a.win);
    }
    readonly property int count: rep.count
    function itemAt(i) { return rep.itemAt(i); }
    function open(i) {
        const a = apps[i];
        if (!a) return;
        if (a.win) { try { if (a.win.minimized) a.win.minimized = false; a.win.activate(); } catch (e) { console.warn("menu: couldn't bring back " + a.name + ": " + e); } if (menu) menu.close(); }
        else if (menu) menu.launch(a.entry);
    }
    function options(i, item) { const a = apps[i]; if (a && a.entry && menu) menu.rowMenu({ kind: "app", item: a.entry }, item); }

    // ---- IN THIS ROOM [room] ............ Change ›
    RowLayout {
        Layout.fillWidth: true
        spacing: 10
        Text { text: "IN THIS ROOM"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4 }
        Rectangle {
            implicitWidth: chipRow.implicitWidth + 18; implicitHeight: 24; radius: 12
            color: Theme.accent
            Accessible.name: "You are in " + Activities.name
            Row {
                id: chipRow
                anchors.centerIn: parent
                spacing: 5
                Icon { anchors.verticalCenter: parent.verticalCenter; name: Activities.cur ? Activities.cur.icon : "display"; size: 13; color: Theme.accentInk }
                Text { anchors.verticalCenter: parent.verticalCenter; text: Activities.name; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Bold }
            }
        }
        Item { Layout.fillWidth: true }
        Text {
            text: "Change ›"
            color: changeMa.containsMouse ? Theme.text : Theme.muted
            font.family: Theme.font; font.pixelSize: 13
            Accessible.role: Accessible.Button
            Accessible.name: "Change the room"
            MouseArea {
                id: changeMa; anchors.fill: parent; anchors.margins: -6; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: { Activities.openSwitcherFrom(changeMa); if (rr.menu) rr.menu.close(); }
            }
        }
    }

    // ---- the room's apps, on a band in the room's colour
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: rr.compact ? 92 : 116
        radius: Theme.r(16)
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, Theme.dark ? 0.12 : 0.10)
        border.width: 1
        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
        RowLayout {
            anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
            spacing: 4
            visible: rep.count > 0
            Repeater {
                id: rep
                model: rr.apps
                delegate: Item {
                    id: tile
                    required property var modelData
                    required property int index
                    readonly property bool lit: rr.cur === index
                    Layout.fillWidth: true
                    Layout.maximumWidth: (parent.width) / 6
                    implicitHeight: rr.compact ? 84 : 106
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.name + (modelData.win ? ", open in this room" : "")
                    Column {
                        anchors.centerIn: parent
                        spacing: rr.compact ? 4 : 7
                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: rr.compact ? 48 : 60; height: width; radius: Theme.r(14)
                            color: tile.lit || tma.containsMouse ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22) : Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.55)
                            border.width: tile.lit ? 3 : 2
                            border.color: tile.lit ? Theme.text : Theme.accent
                            AppIcon { anchors.centerIn: parent; size: rr.compact ? 28 : 36; icon: tile.modelData.icon; appId: tile.modelData.appId }
                        }
                        Text {
                            width: tile.width - 4
                            horizontalAlignment: Text.AlignHCenter
                            text: tile.modelData.name
                            elide: Text.ElideRight
                            color: Theme.text; font.family: Theme.font; font.pixelSize: 12
                        }
                    }
                    MouseArea {
                        id: tma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: mouse => mouse.button === Qt.RightButton ? rr.options(tile.index, tile) : rr.open(tile.index)
                    }
                }
            }
            Item { Layout.fillWidth: true; visible: rep.count < 6 }
        }
        Text {
            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 18 }
            visible: rep.count === 0
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            text: "Nothing open in " + Activities.name + " yet. What you open here, and the apps " + Activities.name + " opens when you walk in, show up here."
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
        }
    }
}
