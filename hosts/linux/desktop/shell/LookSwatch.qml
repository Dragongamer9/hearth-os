// A small live picture of one of a room's look settings (Settings › Hearth › Rooms › a room › Its own look, the Mantel
// overhaul's desk-05): what that setting is in the room right now, drawn from its values (v), never a saved picture.
// Look, Mode, Accent, Wallpaper, Bar, Dock, App menu, Right-click menu, Glass, Font and text, Sounds.
import QtQuick

Rectangle {
    id: sw
    property string group: ""
    property var v: ({})
    implicitWidth: 64; implicitHeight: 42
    radius: 10
    clip: true
    readonly property string modeV: String(v.mode || "")
    color: group === "mode" ? (modeV === "light" ? "#f2f2f5" : modeV === "dark" ? "#1b1b22" : Theme.bg)
         : group === "accent" ? (/^#[0-9a-fA-F]{6}$/.test(String(v.accent || "")) ? v.accent : Theme.accent)
         : Qt.rgba(1, 1, 1, 0.08)
    border.width: 1; border.color: Theme.line
    Accessible.role: Accessible.Graphic
    Accessible.name: group + " preview"

    // Mode: sunset is a warm gradient
    Rectangle {
        visible: sw.group === "mode" && (sw.v.sunset === true || sw.modeV === "sunset")
        anchors.fill: parent; radius: parent.radius
        gradient: Gradient { GradientStop { position: 0; color: "#ff9a4a" } GradientStop { position: 1; color: "#5b2a86" } }
    }
    // Wallpaper: the picture itself
    Image {
        visible: sw.group === "wallpaper"
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        sourceSize.width: 128; sourceSize.height: 84
        readonly property string w: (String(sw.v.wallpaper || "") || Theme.wall).replace(/^builtin:/, "")
        source: !visible || !w ? "" : w.indexOf("/") === 0 ? "file://" + w : w.indexOf("file:") === 0 ? w : Qt.resolvedUrl("images/wallpapers/" + w + (/\.(jpg|png|webp)$/.test(w) ? "" : ".jpg"))
    }
    // Look and Glass: a glass tile over the wallpaper's colours (clearer with more clarity)
    Rectangle {
        visible: sw.group === "look" || sw.group === "glass"
        anchors { fill: parent; margins: 7 }
        radius: 7
        color: Qt.rgba(1, 1, 1, sw.group === "glass" ? Math.max(0.08, 0.5 - (Number(sw.v.glassClear) || 60) / 200) : 0.28)
        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.6)
        Text { anchors.centerIn: parent; visible: sw.group === "look"; text: String(sw.v.look || "Aa").slice(0, 5); color: "white"; font.family: Theme.font; font.pixelSize: 10; font.weight: Font.DemiBold }
    }
    // Bar: a strip on its edge
    Rectangle {
        visible: sw.group === "bar"
        readonly property string edge: String(sw.v.barEdge || "bottom")
        x: edge === "right" ? parent.width - 9 : 3
        y: edge === "top" ? 3 : edge === "bottom" || edge === "" ? parent.height - 9 : 3
        width: edge === "left" || edge === "right" ? 6 : parent.width - 6
        height: edge === "left" || edge === "right" ? parent.height - 6 : 6
        radius: 3; color: Theme.accent
    }
    // Dock: a pill along the bottom (or none)
    Rectangle {
        visible: sw.group === "dock" && String(sw.v.dockMode || "") !== "off"
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 4 }
        width: 34; height: 8; radius: 4; color: Qt.rgba(1, 1, 1, 0.75)
    }
    // App menu: tiles or a list
    Grid {
        id: menuGrid
        visible: sw.group === "appMenu"
        anchors.centerIn: parent
        columns: String(sw.v.appMenu || "") === "tiles" || String(sw.v.appMenu || "") === "start" ? 3 : 1
        spacing: 3
        Repeater { model: menuGrid.columns === 3 ? 6 : 3; delegate: Rectangle { width: menuGrid.columns === 3 ? 10 : 34; height: menuGrid.columns === 3 ? 10 : 5; radius: 2; color: Qt.rgba(1, 1, 1, 0.7) } }
    }
    // Right-click menu: a small menu
    Column {
        visible: sw.group === "rightClick"
        anchors.centerIn: parent
        spacing: 3
        Repeater { model: 3; delegate: Rectangle { width: String(sw.v.menuStyle || "") === "compact" ? 26 : 36; height: 5; radius: 2; color: Qt.rgba(1, 1, 1, 0.7) } }
    }
    // Font and text: Aa in that font
    Text {
        visible: sw.group === "text"
        anchors.centerIn: parent
        text: "Aa"; color: Theme.text
        font.family: String(sw.v.fontFamily || "") || Theme.font; font.pixelSize: Math.round(18 * (typeof sw.v.textScale === "number" && sw.v.textScale > 0 ? Math.min(1.5, sw.v.textScale) : 1)); font.weight: Font.DemiBold
    }
    // Sounds: on or off
    Icon {
        visible: sw.group === "sounds"
        anchors.centerIn: parent
        name: String(sw.v.soundSet || "") === "off" ? "vol-mute" : "vol"; size: 20; color: Theme.text
    }
}
