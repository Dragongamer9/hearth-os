// Settings › Appearance › Bar and dock: the bar layout (Top bar + floating dock, One main bar, or Liquid Glass: the
// Apple-style bar, menus and quick settings of the glass boards; Glass itself is its own switch in Personalization ›
// Glass, on every layout), the bar's size (Small, Medium, Large or your own, with a live preview), where the one
// main bar goes (Bottom, Top, Left, Right), the floating app menu (the dock) on or off, and auto-hide.
// A component of its own so the coming Settings redesign can move it as it is.
// Settings never change by themselves: each control writes only its own key, and only when you pick something.
// Changes apply live: shell.qml builds the bar again on its new edge.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: blp
    Layout.fillWidth: true
    spacing: 10

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10
        LayoutCard { value: "split"; label: "Top bar + floating dock"; desc: "Mantel's own: islands at the top, your apps in a dock along the bottom" }
        LayoutCard { value: "one"; label: "One main bar"; desc: "Everything in one bar, on the edge you choose" }
        LayoutCard { value: "liquid"; label: "Liquid Glass"; desc: "A floating glass pill at the bottom with the centred menu, like the glass boards" }
    }
    // Bar size (the owner, Dec 12, 2026: "there needs to be a size selection for the bar so people can set it to what
    // they want"): Small, Medium (the layout's own, 1.18.21's bar) or Large, or any height from 32 to 72 in steps of 4.
    // Every layout; the icons, text, clock and tray grow with it, and it follows the display's scale.
    SetChoice {
        objectName: "barSizeChoice"
        icon: "window"
        title: "Bar size"
        sub: Theme.barSize > 0 && Theme.barSizes.every(o => o.value !== Theme.barSize) ? "Your own: " + Theme.barSize + " px" : "Medium is the layout's own size"
        options: Theme.barSizes
        current: Theme.barSizes.some(o => o.value === Theme.barSize) ? Theme.barSize : -1
        onChosen: v => Settings.barSize = v
    }
    SetSlider {
        objectName: "barSizeSlider"
        icon: "window"; title: "Bar height"
        sub: "Fine-tune it; Medium puts it back to the layout's own"
        readonly property int shown: Theme.barSize > 0 ? Theme.barSize : blp.mediumH
        value: (Math.max(Theme.barSizeMin, Math.min(Theme.barSizeMax, shown)) - Theme.barSizeMin) / (Theme.barSizeMax - Theme.barSizeMin)
        step: 4 / (Theme.barSizeMax - Theme.barSizeMin)
        valueText: (Theme.barSize > 0 ? Theme.barSize : blp.mediumH) + " px" + (Theme.barSize > 0 ? "" : " (Medium)")
        onMoved: v => Settings.barSize = Theme.barSizeMin + Math.round(v * (Theme.barSizeMax - Theme.barSizeMin) / 4) * 4
    }
    // The preview: the bar at the size you picked, its icons, clock and tray at the same scale as the real one.
    SetPanel {
        objectName: "barSizePreview"
        Layout.fillWidth: true
        implicitHeight: Theme.barSizeMax + 28
        Rectangle {
            id: pv
            readonly property int h: Theme.barSize > 0 ? Theme.barSize : blp.mediumH
            readonly property real k: Theme.barSize > 0 ? Math.max(0.7, Math.min(1.5, h / Math.max(44, Math.min(56, blp.mediumOwn)))) : 1
            anchors.centerIn: parent
            width: Math.min(parent.width - 28, row.implicitWidth + h)
            height: h
            radius: Theme.liquid ? h / 2 : Theme.r(h / 2.4)
            color: Theme.glassy && !Theme.glassOff ? Qt.rgba(1, 1, 1, Theme.dark ? 0.12 : 0.55) : Theme.glass
            border.width: 1; border.color: Theme.glassy ? Theme.tileEdge : Theme.line
            Row {
                id: row
                anchors.centerIn: parent
                spacing: Math.round(14 * pv.k)
                Image { anchors.verticalCenter: parent.verticalCenter; width: Math.round(26 * pv.k); height: width; source: Qt.resolvedUrl("images/hearth-logo.png"); smooth: true; mipmap: true }
                Repeater {
                    model: ["files", "store", "settings"]
                    delegate: Rectangle { required property string modelData; anchors.verticalCenter: parent.verticalCenter; width: Math.round(Math.max(30, pv.h - 10) * 0.68); height: width; radius: Theme.r(width / 4); color: Theme.panel3
                        Icon { anchors.centerIn: parent; name: parent.modelData === "files" ? "folder" : parent.modelData === "store" ? "store" : "gear"; size: Math.round(parent.width * 0.6); color: Theme.text } }
                }
                Repeater {
                    model: ["wifi", "vol", "batt"]
                    delegate: Icon { required property string modelData; anchors.verticalCenter: parent.verticalCenter; name: modelData; size: Math.round(19 * pv.k); color: Theme.text }
                }
                Text { anchors.verticalCenter: parent.verticalCenter; text: Qt.formatTime(new Date(), Settings.clock24 ? "HH:mm" : "h:mm AP"); color: Theme.text; font.family: Theme.font; font.weight: Font.DemiBold; font.pixelSize: Math.round(14 * pv.k) }
            }
        }
    }
    // The Medium height for the preview: the layout's own (as Islands.qml works it out, on a 1920 px screen)
    readonly property int mediumOwn: Theme.liquid ? 80 : Theme.mainStyle === "shelf" ? 72 : Theme.barVertical ? 56 : Theme.thin ? 32 : Theme.mainStyle === "bar" ? 44 : 52
    readonly property int mediumH: mediumOwn
    SetChoice {
        visible: Theme.oneBar
        title: "Placement"
        sub: "Where the one main bar goes. Left and right stack the icons; menus open toward the screen."
        options: [{ value: "bottom", label: "Bottom" }, { value: "top", label: "Top" }, { value: "left", label: "Left" }, { value: "right", label: "Right" }]
        current: Theme.barEdge
        onChosen: v => Settings.barEdge = v
    }
    SetSwitch {
        icon: "grid"
        title: "Floating app menu"
        sub: Theme.dockFloats ? "On: the app menu button and your apps float in a dock along the bottom"
                              : "Off: the app menu button and your apps are part of the main bar"
        checked: Theme.dockFloats
        onToggled: on => Settings.dockFloat = on ? "on" : "off"
    }
    SetChoice {
        title: "Auto-hide"
        sub: Theme.oneBar || !Theme.dockFloats ? "Auto-hide: the bar (and the dock) come back when the pointer touches the edge, and leave the whole screen to your windows."
                                              : "Auto-hide: the dock comes back when the pointer touches the bottom edge."
        options: [{ value: "", label: "Look's own" }, { value: "shown", label: "Always shown" }, { value: "autohide", label: "Auto-hide" }]
        current: Settings.dockMode
        onChosen: v => Settings.dockMode = v
    }

    // A layout as a picture card: a sketch of the screen with the bar(s) in your colours.
    component LayoutCard: SetBase {
        id: card
        property string value
        property string label
        property string desc
        readonly property bool lit: (Theme.liquid ? "liquid" : Theme.oneBar ? "one" : "split") === value
        Layout.fillWidth: true
        implicitHeight: 150
        border.color: activeFocus ? Theme.accent : lit ? Qt.lighter(Theme.accent, 1.2) : "transparent"
        onActivated: Settings.barLayout = value
        Rectangle {
            id: scr
            anchors { left: parent.left; top: parent.top; margins: 10 }
            width: 150; height: 88
            radius: Theme.r(6)
            color: Theme.bg2
            border.color: Theme.line
            // Top bar + floating dock
            Rectangle { visible: card.value === "split"; x: 6; y: 5; width: parent.width - 12; height: 8; radius: 4; color: Theme.panel3 }
            Rectangle { visible: card.value === "split"; x: parent.width - 26; y: 6; width: 18; height: 6; radius: 3; color: Theme.accent }
            Rectangle { visible: card.value === "split"; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 5 } width: 64; height: 10; radius: 5; color: Theme.panel3 }
            // Liquid Glass: a floating pill at the bottom, the orb first and a dot under the open app
            Rectangle {
                visible: card.value === "liquid"
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 6 }
                width: 98; height: 16; radius: 8
                color: Qt.rgba(1, 1, 1, Theme.dark ? 0.16 : 0.6); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.7)
                Rectangle { x: 4; y: 3; width: 10; height: 10; radius: 5; color: "#f2557a" }
                Repeater { model: 4; delegate: Rectangle { required property int index; x: 22 + index * 14; y: 3; width: 10; height: 10; radius: 3; color: Theme.panel3 } }
                Rectangle { x: 26; y: 14; width: 2; height: 2; radius: 1; color: Theme.text }
            }
            // One main bar (on the edge it's on now, or the bottom)
            Rectangle {
                visible: card.value === "one"
                readonly property string e: Theme.oneBar ? Theme.barEdge : "bottom"
                readonly property bool v: e === "left" || e === "right"
                width: v ? 12 : parent.width; height: v ? parent.height : 12
                x: e === "right" ? parent.width - width : 0
                y: e === "bottom" ? parent.height - height : 0
                color: Theme.panel3
                Rectangle { width: 8; height: 8; radius: 4; x: 2; y: 2; color: Theme.flame }
                Rectangle { width: parent.v ? 8 : 16; height: parent.v ? 16 : 8; radius: 3; x: parent.v ? 2 : parent.width - 18; y: parent.v ? parent.height - 18 : 2; color: Theme.accent }
            }
        }
        ColumnLayout {
            anchors { left: scr.right; right: parent.right; top: parent.top; margins: 12; leftMargin: 14 }
            spacing: 4
            RowLayout {
                spacing: 8
                Text { text: card.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                Rectangle {
                    visible: card.lit
                    implicitWidth: inUse.implicitWidth + 14; implicitHeight: 20; radius: 10
                    color: Theme.accent
                    Text { id: inUse; anchors.centerIn: parent; text: "In use"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 10; font.bold: true }
                }
            }
            Text { Layout.fillWidth: true; text: card.desc; wrapMode: Text.WordWrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
        }
    }
}
