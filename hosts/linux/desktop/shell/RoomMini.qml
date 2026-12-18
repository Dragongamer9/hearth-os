// A room, small and live (the Mantel overhaul: the cards in "Where are you?" desk-01/hand-1, the room chip's peek
// desk-02, Settings › Rooms desk-05): the wallpaper, the room's own blocks as glass where they really are, the windows
// open in it (over the blocks, with their names) and its bar with the room's colour. Drawn from what Hearth knows now
// (Blocks.qml's mini, Activities' windows), never from a saved picture (red flag 18). Nothing runs at rest.
import QtQuick
import "activities.js" as A

Item {
    id: m
    property var room: null                  // an activities.js room
    property bool showWindows: true
    readonly property color tint: room && A.color(room.color) ? room.color : Theme.ownAccent
    readonly property var blocks: { void Activities.seen; return room && SettingsNav.blocks ? SettingsNav.blocks.mini(room.id) : []; }
    readonly property var wins: {
        void Activities.seen;
        if (!room || !showWindows) return [];
        const out = [];
        for (const e of Activities.seen) if (e.act === room.id) out.push({ title: e.t.title || e.t.appId || "", t: e.t });
        return out.slice(0, 4);
    }
    clip: true

    Rectangle {
        id: wall
        anchors.fill: parent
        radius: Math.min(width, height) / 14
        clip: true
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.darker(m.tint, 2.6) }
            GradientStop { position: 1; color: "#120d1c" }
        }
        Image {
            anchors.fill: parent
            source: Theme.wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + Theme.wall.slice(8) + ".jpg") : Theme.wall.startsWith("/") ? "file://" + Theme.wall : ""
            sourceSize.width: 480
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            opacity: 0.85
        }
        Rectangle { anchors.fill: parent; color: m.tint; opacity: 0.16 }
        // its blocks, as glass
        Repeater {
            model: m.blocks
            delegate: Rectangle {
                required property var modelData
                x: modelData.x * wall.width; y: modelData.y * wall.height
                width: modelData.w * wall.width; height: modelData.h * wall.height
                radius: Math.min(width, height) / 7
                color: Qt.rgba(1, 1, 1, 0.16); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.42)
            }
        }
        Text {
            visible: m.blocks.length === 0 && m.wins.length === 0
            anchors.centerIn: parent
            text: "No blocks yet"
            color: "white"; opacity: 0.55; font.family: Theme.font; font.pixelSize: Math.max(10, wall.height / 12)
        }
        // its windows, stacked over the middle, each with its name
        Repeater {
            model: m.wins
            delegate: Rectangle {
                required property var modelData
                required property int index
                x: wall.width * (0.3 + index * 0.06); y: wall.height * (0.1 + index * 0.12)
                width: wall.width * 0.36; height: wall.height * 0.5
                radius: 6
                color: Qt.rgba(1, 1, 1, 0.26); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.55)
                Text {
                    x: 6; y: 4; width: parent.width - 12
                    text: modelData.title; elide: Text.ElideRight
                    color: "white"; font.family: Theme.font; font.pixelSize: Math.max(8, wall.height / 18); font.weight: Font.DemiBold
                }
            }
        }
        // its bar, with the room's colour
        Rectangle {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: wall.height * 0.04 }
            width: wall.width * 0.5; height: Math.max(5, wall.height * 0.05); radius: height / 2
            color: Qt.rgba(1, 1, 1, 0.3)
            Rectangle { x: parent.width * 0.06; anchors.verticalCenter: parent.verticalCenter; width: parent.width * 0.12; height: parent.height * 0.7; radius: height / 2; color: m.tint }
        }
    }
}
