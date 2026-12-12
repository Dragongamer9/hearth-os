// "Where are you?" (Rooms, docs/ROOMS.md; mockup docs/mockups/rooms/3-pick.png): one tall card per room in the room's
// colour, with what's open there, the one you're in larger with "You are here", and New room at the end. Opens from the
// room in the bar, Super + Tab, a tap of the controller's View button, Quick Access and
// `hearth-mantel-ipc call activities switcher`.
//   ← → / LB RB / D-pad   turn          A / Enter / click   walk in (on New room: make one)
//   Y / F2 / right-click  change this room (Settings › Hearth › Rooms, on it)                 B / Esc   back
// Nothing here writes anything but what you pick: walking in is a switch you asked for; New room adds one.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "activities.js" as A

PanelWindow {
    id: sw
    property bool shown: false
    function open() { at = Math.max(0, Activities.list.findIndex(a => a.id === Activities.current)); shown = true; }
    function close() { shown = false; }
    // The old Change panel (ipc "change"): now the room's page in Settings.
    property bool editing: false
    onEditingChanged: if (editing) { editing = false; change(); }
    Component.onCompleted: Activities.switcher = sw
    screen: MainScreen.screen
    visible: shown || fade.running
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-activities"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = sw; item.glass = backdrop; item.radius = 0; item.on = Qt.binding(() => Theme.seeThrough && sw.visible); } }

    readonly property var rooms: Activities.list
    readonly property int count: rooms.length + 1          // + New room
    property int at: 0
    readonly property var sel: at < rooms.length ? rooms[at] : null
    // Everything fits the screen at any scale (red flag 16): the cards' row (the one you're in 1.17 times as wide, New
    // room narrower) and their height within the space between the title and the hints.
    readonly property real k: Math.max(0.45, Math.min(1.3, width / 1280, height / 800,
                                                      (width - 120) / ((rooms.length + 0.17) * 328 + 144), (height - 120) / 900))
    onShownChanged: if (shown) keys.forceActiveFocus()

    function colorOf(r) { return r && A.color(r.color) ? r.color : Theme.ownAccent; }
    // What's open in a room: one tile per app (icon and name), from the windows Hearth keeps on it.
    function openIn(id) {
        void Activities.seen;
        const out = [], seen = {};
        for (const e of Activities.seen) {
            if (e.act !== id && e.act !== "*") continue;
            const t = e.t;
            const entry = AppIcons.entryFor(t.appId);
            const key = entry ? entry.id : (t.appId || t.title);
            if (seen[key]) continue;
            seen[key] = true;
            out.push({ appId: t.appId || "", icon: entry ? entry.icon : "", name: entry ? entry.name : (t.title || t.appId || "App") });
        }
        return out;
    }
    function walkIn() {
        if (at >= rooms.length) {
            const p = A.nextPreset(rooms);
            const id = Activities.create(p.name, p.icon);
            Activities.put(id, { line: p.line, color: p.color });
            at = Math.max(0, Activities.list.findIndex(a => a.id === id));
            return;
        }
        Activities.switchTo(sel.id);
        close();
    }
    function change() {
        const id = sel ? sel.id : Activities.current;
        close();
        SettingsNav.roomsAt = id;
        SettingsNav.openPage("rooms");
    }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: event => {
            const k = event.key;
            if (k === Qt.Key_Escape || k === Qt.Key_Back) sw.close();
            else if (k === Qt.Key_Left || k === Qt.Key_Backtab || k === Qt.Key_PageUp) sw.at = (sw.at + sw.count - 1) % sw.count;
            else if (k === Qt.Key_Right || k === Qt.Key_Tab || k === Qt.Key_PageDown) sw.at = (sw.at + 1) % sw.count;
            else if (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space) sw.walkIn();
            else if (k === Qt.Key_Menu || k === Qt.Key_F2 || k === Qt.Key_Y) sw.change();
            else return;
            event.accepted = true;
        }
    }

    Item {
        id: stage
        anchors.fill: parent
        opacity: sw.shown ? 1 : 0
        Behavior on opacity { NumberAnimation { id: fade; duration: Settings.reduceMotion ? 0 : 200; easing.type: Easing.OutCubic } }

        Rectangle {
            id: backdrop
            anchors.fill: parent
            // On Firebox the room picker is Liquid Glass over everything: your windows behind it, blurred (lighter shade)
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(0.05, 0.04, 0.04, Theme.seeThrough ? 0.5 : 0.88) }
                GradientStop { position: 1; color: Qt.rgba(0.03, 0.03, 0.05, Theme.seeThrough ? 0.6 : 0.94) }
            }
            MouseArea { anchors.fill: parent; onClicked: sw.close() }
        }

        ColumnLayout {
            anchors.centerIn: parent
            anchors.verticalCenterOffset: -24 * sw.k
            width: parent.width - 80 * sw.k
            spacing: 0
            Text {
                Layout.alignment: Qt.AlignHCenter
                text: "Where are you?"
                color: "#f4ece3"; font.family: Theme.font; font.pixelSize: Math.round(46 * sw.k); font.weight: Font.Bold
            }
            Text {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 6 * sw.k
                text: "Pick a room. Hearth sets the rest."
                color: Qt.rgba(0.95, 0.92, 0.89, 0.72); font.family: Theme.font; font.pixelSize: Math.round(17 * sw.k)
            }

            Row {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 34 * sw.k
                spacing: 28 * sw.k
                Repeater {
                    model: sw.count
                    delegate: Item {
                        id: card
                        required property int index
                        readonly property var r: index < sw.rooms.length ? sw.rooms[index] : null
                        readonly property bool here: !!r && r.id === Activities.current
                        readonly property bool picked: sw.at === index
                        readonly property color tint: r ? sw.colorOf(r) : "#888888"
                        readonly property var open: r ? sw.openIn(r.id) : []
                        readonly property real cw: (r ? 300 : 116) * sw.k
                        readonly property real ch: 470 * sw.k
                        width: cw * (here ? 1.17 : 1)
                        height: ch * (here ? 1.17 : 1)
                        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
                        Behavior on width { NumberAnimation { duration: Settings.reduceMotion ? 0 : 220; easing.type: Easing.OutCubic } }

                        Rectangle {   // the ring around the one you're in, and around the one picked with the keys
                            anchors.fill: parent
                            anchors.margins: -6 * sw.k
                            radius: face.radius + 6 * sw.k
                            color: "transparent"
                            border.width: card.here ? 3 * sw.k : card.picked ? 2 * sw.k : 0
                            border.color: card.here ? Qt.rgba(card.tint.r, card.tint.g, card.tint.b, 0.35) : Qt.rgba(1, 1, 1, 0.5)
                        }
                        Rectangle {
                            id: face
                            anchors.fill: parent
                            radius: Theme.r(26) * sw.k
                            clip: true
                            border.width: card.here ? 3 * sw.k : 1
                            border.color: card.here ? card.tint : card.r ? Qt.rgba(card.tint.r, card.tint.g, card.tint.b, 0.4) : Qt.rgba(1, 1, 1, 0.18)
                            gradient: Gradient {
                                GradientStop { position: 0; color: card.r ? Qt.rgba(card.tint.r * 0.42, card.tint.g * 0.42, card.tint.b * 0.42, 0.96) : Qt.rgba(1, 1, 1, 0.04) }
                                GradientStop { position: 0.45; color: card.r ? Qt.rgba(0.11, 0.11, 0.12, 0.96) : Qt.rgba(1, 1, 1, 0.04) }
                                GradientStop { position: 1; color: card.r ? Qt.rgba(0.1, 0.1, 0.11, 0.97) : Qt.rgba(1, 1, 1, 0.04) }
                            }

                            // New room
                            ColumnLayout {
                                visible: !card.r
                                anchors.centerIn: parent
                                spacing: 8 * sw.k
                                Icon { Layout.alignment: Qt.AlignHCenter; name: "plus"; size: 40 * sw.k; color: "#f4ece3" }
                                Text { Layout.alignment: Qt.AlignHCenter; text: "New room"; color: Qt.rgba(0.95, 0.92, 0.89, 0.75); font.family: Theme.font; font.pixelSize: Math.round(17 * sw.k) }
                            }

                            ColumnLayout {
                                visible: !!card.r
                                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 30 * sw.k }
                                spacing: 0
                                RowLayout {
                                    Layout.fillWidth: true
                                    Icon { name: card.r ? card.r.icon : "display"; size: 44 * sw.k; color: "#f4ece3" }
                                    Item { Layout.fillWidth: true }
                                    Rectangle {
                                        visible: card.here
                                        implicitWidth: hereT.implicitWidth + 30 * sw.k
                                        implicitHeight: hereT.implicitHeight + 14 * sw.k
                                        radius: height / 2
                                        color: card.tint
                                        Text {
                                            id: hereT
                                            anchors.centerIn: parent
                                            text: "You are here"
                                            color: (card.tint.r * 0.2126 + card.tint.g * 0.7152 + card.tint.b * 0.0722) > 0.45 ? "#2a1206" : "#ffffff"
                                            font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k); font.weight: Font.Bold
                                        }
                                    }
                                }
                                Text {
                                    Layout.topMargin: 18 * sw.k
                                    Layout.fillWidth: true
                                    text: card.r ? card.r.name : ""
                                    elide: Text.ElideRight
                                    color: "#f4ece3"; font.family: Theme.font; font.pixelSize: Math.round((card.here ? 60 : 52) * sw.k); font.weight: Font.Bold
                                }
                                Text {
                                    Layout.fillWidth: true
                                    visible: text !== ""
                                    text: card.r ? card.r.line : ""
                                    elide: Text.ElideRight
                                    color: Qt.rgba(0.95, 0.92, 0.89, 0.7); font.family: Theme.font; font.pixelSize: Math.round(17 * sw.k)
                                }
                                Flow {
                                    Layout.topMargin: 26 * sw.k
                                    Layout.fillWidth: true
                                    spacing: 14 * sw.k
                                    Repeater {
                                        model: card.open.slice(0, 6)
                                        delegate: Rectangle {
                                            required property var modelData
                                            width: 156 * sw.k; height: 108 * sw.k
                                            radius: Theme.r(18) * sw.k
                                            color: Qt.rgba(1, 1, 1, 0.06)
                                            border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.1)
                                            ColumnLayout {
                                                anchors { left: parent.left; bottom: parent.bottom; top: parent.top; margins: 18 * sw.k }
                                                AppIcon { size: 30 * sw.k; appId: modelData.appId; icon: modelData.icon }
                                                Item { Layout.fillHeight: true }
                                                Text {
                                                    Layout.maximumWidth: 120 * sw.k
                                                    text: modelData.name; elide: Text.ElideRight
                                                    color: "#f4ece3"; font.family: Theme.font; font.pixelSize: Math.round(17 * sw.k)
                                                }
                                            }
                                        }
                                    }
                                    Text {
                                        visible: card.open.length === 0
                                        text: "Nothing open here yet"
                                        color: Qt.rgba(0.95, 0.92, 0.89, 0.5); font.family: Theme.font; font.pixelSize: Math.round(15 * sw.k)
                                    }
                                }
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            cursorShape: Qt.PointingHandCursor
                            onEntered: sw.at = card.index
                            onClicked: mouse => { sw.at = card.index; if (mouse.button === Qt.RightButton) sw.change(); else sw.walkIn(); }
                        }
                    }
                }
            }
            // The controller's hints (and the keys that do the same)
            Row {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 44 * sw.k
                spacing: 30 * sw.k
                Repeater {
                    model: [
                        { b: ["◀", "▶"], c: ["#3a3a3e", "#3a3a3e"], t: "Turn", act: "" },
                        { b: ["A"], c: ["#2fa84f"], t: "Walk in", act: "in" },
                        { b: ["Y"], c: ["#d9a514"], t: "Change this room", act: "change" },
                        { b: ["B"], c: ["#d8434a"], t: "Back", act: "back" }
                    ]
                    delegate: Row {
                        id: hint
                        required property var modelData
                        spacing: 8 * sw.k
                        Repeater {
                            model: hint.modelData.b.length
                            delegate: Rectangle {
                                required property int index
                                width: 34 * sw.k; height: width; radius: width / 2
                                color: hint.modelData.c[index]
                                Text { anchors.centerIn: parent; text: hint.modelData.b[index]; color: "white"; font.family: Theme.font; font.pixelSize: Math.round(14 * sw.k); font.bold: true }
                            }
                        }
                        Text {
                            text: hint.modelData.t
                            height: 34 * sw.k; verticalAlignment: Text.AlignVCenter
                            color: Qt.rgba(0.95, 0.92, 0.89, 0.85); font.family: Theme.font; font.pixelSize: Math.round(18 * sw.k)
                            MouseArea {
                                anchors.fill: parent
                                enabled: hint.modelData.act !== ""
                                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                onClicked: hint.modelData.act === "in" ? sw.walkIn() : hint.modelData.act === "change" ? sw.change() : sw.close()
                            }
                        }
                    }
                }
            }
        }

    }
}
