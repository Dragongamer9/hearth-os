// "Pinned in [room chip]" with Edit, for every app menu style (the Mantel overhaul, desk-08: "the menu's five styles
// stay (Hearth, Centered, Tiles, Start, Classic) and all get these parts"). The room chip in the room's colour opens
// "Where are you?"; Edit puts a − on each of this room's pins (Done ends it); a room with nothing pinned is never an
// empty page: "Couch has nothing pinned yet", its most used apps, Pin those three, Copy Desk's.
// showPins: draw the room's pins here as icons (Tiles, Start, Classic); Centred draws them in its own grid and only
// takes the header, the edit strip and the empty card from here.
import QtQuick
import QtQuick.Layouts
import "start-pins.js" as P

ColumnLayout {
    id: rp
    property var menu: null
    property bool editing: false
    property bool showPins: true
    property real k: 1
    property int iconSize: 44
    readonly property var pins: menu ? menu.roomPins : []
    readonly property var mostUsed: menu ? menu.roomMostUsed : []
    readonly property bool empty: pins.length === 0
    readonly property color chipInk: Activities.cur && Activities.cur.color ? "white" : Theme.accentInk
    property bool allApps: false            // an "All apps ›" pill at the end of the header (Centred)
    property bool plain: false              // a whole theme's menu: just "Pinned" and "All ›", no room chip
    property bool pinsMenu: false           // …with how many pins it shows, and the folders by the power button
    property bool ember: false              // …as the ember button (Glass, board 2)
    signal launched()
    signal allAppsPicked()
    spacing: 10 * k

    RowLayout {
        Layout.fillWidth: true
        spacing: 10
        Text { text: "Pinned in"; visible: !rp.plain; color: Theme.text; font.family: Theme.font; font.pixelSize: 16 * rp.k; font.weight: Font.DemiBold }
        Text { text: "Pinned"; visible: rp.plain; color: Theme.text; font.family: Theme.font; font.pixelSize: 16 * rp.k; font.weight: Font.DemiBold }
        Rectangle {   // the room chip, in the room's colour: opens "Where are you?"
            id: chip
            visible: !rp.plain
            implicitWidth: chipRow.implicitWidth + 22 * rp.k; implicitHeight: 30 * rp.k; radius: height / 2
            color: Activities.cur && Activities.cur.color ? Activities.cur.color : Theme.accent
            Accessible.role: Accessible.Button
            Accessible.name: "Pinned in " + Activities.name + ", change room"
            transform: GelPress { pressed: chipMa.pressed; item: chip }
            Row {
                id: chipRow
                anchors.centerIn: parent
                spacing: 6
                Icon { anchors.verticalCenter: parent.verticalCenter; name: Activities.cur ? (Activities.cur.icon || "display") : "display"; size: 14 * rp.k; color: rp.chipInk }
                Text { anchors.verticalCenter: parent.verticalCenter; text: Activities.name; color: rp.chipInk; font.family: Theme.font; font.pixelSize: 14 * rp.k; font.weight: Font.DemiBold }
            }
            MouseArea { id: chipMa; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { Activities.openSwitcherFrom(chipMa); if (rp.menu) rp.menu.close(); } }
        }
        Item { Layout.fillWidth: true }
        MenuPill { visible: !rp.empty && !rp.pinsMenu; k: rp.k; label: rp.editing ? "Done" : "Edit"; lit: rp.editing; onPicked: rp.editing = !rp.editing }
        MenuPill {
            id: morePill
            readonly property var cfg: Settings.startMenu || {}
            function set(ch) { Settings.startMenu = Object.assign({}, cfg, ch); }
            visible: rp.pinsMenu; k: rp.k; label: (cfg.pins === "more" ? "Show fewer pins" : "Show more pins") + " ▾"
            onPicked: {
                const p = mapToItem(null, 0, height + 4);
                rp.menu.popMenu.popup(rp.menu.screen, p.x, p.y, { title: "" }, [
                    { label: "More pins", checked: cfg.pins === "more", run: () => set({ pins: "more" }) },
                    { label: "Pins and Recommended", checked: cfg.pins !== "more", run: () => set({ pins: "" }) },
                    { separator: true },
                    { label: "Folders by the power button", icon: "folder", sub: P.PLACES.map(x => ({ label: x.name, icon: x.icon, checked: P.placesOf(cfg.places).some(y => y.id === x.id), run: () => set({ places: P.togglePlace(cfg.places, x.id) }) })) }]);
            }
        }
        MenuPill { visible: rp.allApps && !rp.ember; k: rp.k; label: rp.plain ? "All ›" : "All apps ›"; onPicked: rp.allAppsPicked() }
        EmberButton { visible: rp.allApps && rp.ember; label: "All apps ›"; implicitHeight: 32; onClicked: rp.allAppsPicked() }
    }

    // the room's pins as icons (or, while editing, with a − on each: pressing it unpins it from this room)
    Flow {
        visible: !rp.empty && (rp.showPins || rp.editing)
        Layout.fillWidth: true
        spacing: 8 * rp.k
        Repeater {
            model: rp.pins
            delegate: Item {
                id: pc
                required property var modelData
                width: (rp.iconSize + 26) * rp.k; height: (rp.iconSize + 30) * rp.k
                Rectangle { anchors.fill: parent; radius: 14 * rp.k; color: pcMa.containsMouse ? Theme.tileOver : "transparent" }
                Column {
                    id: pcc
                    anchors.centerIn: parent
                    spacing: 4
                    transform: GelPress { pressed: pcMa.pressed; item: pcc }
                    AppIcon { anchors.horizontalCenter: parent.horizontalCenter; size: rp.iconSize * rp.k; icon: pc.modelData.icon || ""; appId: pc.modelData.id || "" }
                    Text { width: pc.width - 6; horizontalAlignment: Text.AlignHCenter; text: pc.modelData.name; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 * rp.k }
                }
                Rectangle {
                    visible: rp.editing
                    x: pc.width - width - 2; y: 0
                    width: 22 * rp.k; height: width; radius: width / 2; color: "#e5484d"
                    Accessible.name: "Unpin " + pc.modelData.name
                    Text { anchors.centerIn: parent; text: "−"; color: "white"; font.pixelSize: 15 * rp.k; font.bold: true }
                }
                MouseArea {
                    id: pcMa; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: mouse => {
                        if (rp.editing) { Activities.setMenuPin(pc.modelData.id, false); return; }
                        if (mouse.button === Qt.RightButton) rp.menu.rowMenu({ kind: "app", item: pc.modelData }, pc);
                        else { rp.menu.launch(pc.modelData); rp.launched(); }
                    }
                    onPressAndHold: rp.menu.rowMenu({ kind: "app", item: pc.modelData }, pc)
                }
            }
        }
    }

    // a room with nothing pinned: never an empty page
    Rectangle {
        visible: rp.empty
        Layout.fillWidth: true
        implicitHeight: emptyCol.implicitHeight + 32 * rp.k
        radius: 20 * rp.k
        color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
        ColumnLayout {
            id: emptyCol
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 * rp.k }
            spacing: 8
            RowLayout {
                spacing: 10
                Icon { name: Activities.cur ? (Activities.cur.icon || "couch") : "couch"; size: 20 * rp.k }
                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: Activities.name + " has nothing pinned yet"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 * rp.k; font.weight: Font.DemiBold }
            }
            Text {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: rp.mostUsed.length ? "Your most used here: " + rp.mostUsed.map(e => e.name).join(", ") + "." : "Right-click any app (X on the controller) and pick Pinned in " + Activities.name + "."
                color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 * rp.k
            }
            RowLayout {
                spacing: 8
                MenuPill { visible: rp.mostUsed.length > 0; k: rp.k; primary: true; label: rp.mostUsed.length === 3 ? "Pin those three" : rp.mostUsed.length === 1 ? "Pin it" : "Pin those"; onPicked: Activities.setMenuPins(Activities.current, rp.mostUsed.map(e => e.id)) }
                MenuPill {
                    visible: Activities.current !== "default"
                    k: rp.k
                    label: "Copy Desk's"
                    onPicked: Activities.setMenuPins(Activities.current, Activities.menuPins("default").filter(id => Activities.everyRoom.indexOf(id) < 0))
                }
            }
        }
    }
}
