// Personalization's top in the Windows 11 style (docs/mockups/whole-themes/windows11-3-yours.webp; the Hearth Settings
// app has the same: hosts/hearth-ui/apps/settings/src/cats/pers/win.rs): the screen as it is now, six sets to use (a
// wallpaper with dark or light), then Colors, Lock screen, Start, Taskbar, Fonts and pointer. Every one is the same
// setting as elsewhere; showing this writes nothing. The wallpapers are Hearth's own drawings. SetAppearance.qml loads
// it above its own rows.
import QtQuick
import QtQuick.Layouts
import "start-pins.js" as P

ColumnLayout {
    id: ps
    spacing: 8
    readonly property bool light: Settings.mode === "light"
    readonly property string own: Theme.ownWall.replace(/^builtin:/, "")
    readonly property string wall: Settings.wallpaper === "" ? own : Settings.wallpaper.startsWith("builtin:") ? Settings.wallpaper.slice(8) : ""
    readonly property var sets: [["cabin-heather", "dark", "Heather, dark"], ["cabin-lake", "light", "Lake, light"], ["cabin-lake", "dark", "Lake, dark"],
                                 ["cabin-ember", "dark", "Sunset, dark"], ["cabin-pine", "dark", "Pine, dark"], ["cabin-ember", "light", "Sunset, light"]]
    readonly property var accents: [["#e6b33c", "Gold"], ["#ff9a56", "Orange"], ["#ea6e5b", "Coral"], ["#e0567f", "Rose"], ["#c264c8", "Orchid"], ["#8e74e8", "Violet"],
                                    ["#5a8bec", "Blue"], ["#3aa5c8", "Teal"], ["#3dae8c", "Green"], ["#74ad4c", "Leaf"], ["#8c919d", "Gray"]]
    function pic(f) { return f === "" ? "" : f.startsWith("/") ? "file://" + f.split("/").map(encodeURIComponent).join("/") : Qt.resolvedUrl("images/wallpapers/" + f + ".jpg"); }
    function use(s) { Settings.sunset = false; Settings.mode = s[1]; Settings.wallpaper = s[0] === own ? "" : "builtin:" + s[0]; }
    function menu(ch) { Settings.startMenu = Object.assign({}, Settings.startMenu || {}, ch); }

    component Pick: Rectangle {
        id: pk
        property string name
        property bool on: false
        property color ring: Theme.accent
        signal picked()
        activeFocusOnTab: true
        color: "transparent"
        border.width: on || activeFocus ? 2 : 0
        border.color: activeFocus && !on ? Theme.muted : ring
        Accessible.role: Accessible.RadioButton
        Accessible.name: name
        Accessible.checked: on
        Keys.onReturnPressed: picked()
        Keys.onEnterPressed: picked()
        Keys.onSpacePressed: picked()
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: pk.picked() }
    }

    GridLayout {
        Layout.fillWidth: true
        Layout.bottomMargin: 8
        columns: ps.width >= 780 ? 2 : 1
        columnSpacing: 22; rowSpacing: 16
        Rectangle {   // the screen now
            Layout.preferredWidth: 300; Layout.preferredHeight: 176
            Layout.alignment: Qt.AlignTop
            radius: Theme.r(9); color: "#0d0d12"
            Image { anchors { fill: parent; margins: 6 } source: ps.pic(ps.wall !== "" ? ps.wall : Settings.wallpaper.startsWith("/") ? Settings.wallpaper : ps.own); fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 600 }
            Rectangle { anchors { horizontalCenter: parent.horizontalCenter; bottom: strip.top; bottomMargin: 3 } width: 104; height: 112; radius: 4; color: Theme.panel; opacity: 0.95 }
            Rectangle {
                id: strip
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 6 }
                height: 11; color: Theme.panel
                Rectangle { anchors.centerIn: parent; width: 76; height: 5; radius: 2.5; color: Theme.accent }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 8
            Text { text: "Pick a set to use"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
            GridLayout {
                Layout.fillWidth: true
                columns: 3; columnSpacing: 8; rowSpacing: 8
                Repeater {
                    model: ps.sets
                    delegate: Pick {
                        required property var modelData
                        name: modelData[2]
                        on: ps.wall === modelData[0] && ps.light === (modelData[1] === "light")
                        radius: Theme.r(7)
                        Layout.fillWidth: true; Layout.minimumWidth: 80; Layout.preferredHeight: 74
                        onPicked: ps.use(modelData)
                        Image { z: -1; anchors { fill: parent; margins: 4 } source: ps.pic(modelData[0]); fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 360 }
                        Rectangle { anchors { right: parent.right; bottom: parent.bottom; margins: 11 } width: 34; height: 22; radius: 3; color: modelData[1] === "light" ? "#f7f7fa" : "#211f29" }
                    }
                }
            }
        }
    }
    SetLinkCard { target: "wallpaper-more"; title: "Background"; sub: "Picture, solid color, slideshow" }
    SetChoice {
        icon: "palette"
        title: "Colors"
        sub: "Mode and accent. See-through is under Glass"
        options: [{ value: "dark", label: "Dark" }, { value: "light", label: "Light" }]
        current: ps.light ? "light" : "dark"
        onChosen: v => { Settings.sunset = false; Settings.mode = v; }
    }
    Flow {
        Layout.fillWidth: true
        Layout.leftMargin: 56; Layout.bottomMargin: 6
        spacing: 7
        Repeater {
            model: ps.accents
            delegate: Pick {
                required property var modelData
                name: modelData[1]
                on: Settings.accent.toLowerCase() === modelData[0] || (Settings.accent === "" && modelData[0] === "#ff9a56")
                ring: Theme.text
                radius: 6; width: 48; height: 48
                onPicked: { Settings.accentFrom = ""; Settings.accent = modelData[0]; }
                Rectangle {
                    z: -1
                    anchors { fill: parent; margins: 4 }
                    radius: 4; color: modelData[0]
                    Icon { visible: parent.parent.on; anchors.centerIn: parent; name: "check"; size: 18; color: "#ffffff" }
                }
            }
        }
    }
    SetRow { icon: "lock"; title: "Lock screen"; sub: "Picture, what shows on it"; chevron: true; onActivated: if (SettingsNav.blocks) SettingsNav.blocks.startEdit("", "", "", "lock") }
    SetExpander {
        icon: "grid"; title: "Start"; sub: "Pinned, recommended, folders by the power button"
        SetSwitch { title: "Show more pins"; sub: "Five rows of pins instead of Recommended"; checked: (Settings.startMenu || {}).pins === "more"; onToggled: on => ps.menu({ pins: on ? "more" : "" }) }
        Repeater {
            model: P.PLACES
            delegate: SetSwitch {
                required property var modelData
                inset: true
                title: modelData.name; sub: "By the power button"
                checked: P.placesOf((Settings.startMenu || {}).places).some(p => p.id === modelData.id)
                onToggled: ps.menu({ places: P.togglePlace((Settings.startMenu || {}).places, modelData.id) })
            }
        }
    }
    SetLinkCard { target: "bar-dock"; title: "Taskbar"; sub: "Where it sits, what's on it" }
    SetLinkCard { target: "fonts"; title: "Fonts and pointer"; sub: "For Hearth and your apps" }
    SetHeader { text: "Background and more" }
}
