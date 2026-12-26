// GNOME's Tweaks and Extensions for the GNOME theme (docs/mockups/whole-themes/gnome-3-yours): Tweaks has the fine
// settings by kind down its left side, each the same page as in Hearth Settings (one source of truth), with Appearance
// and Window title bars as GNOME has them (TweaksLook.qml); Extensions has the desktop's extra parts, each a switch that
// turns the real thing on or off, with its settings beside it. Two normal windows, loaded by file name (shell.qml).
//   quickshell ipc -p <shell folder> call tweaks open [page] | extensions | close
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Scope {
    id: gt
    property bool tweaks: false
    property bool extensions: false
    property string page: "look"
    readonly property var pages: [
        { id: "fonts", t: "Fonts", file: "SetFonts.qml" }, { id: "look", t: "Appearance", file: "TweaksLook.qml", part: "look" },
        { id: "sound", t: "Sound", file: "SetSounds.qml" }, { id: "mouse", t: "Mouse and touchpad", file: "SetMouse.qml" },
        { id: "keyboard", t: "Keyboard", file: "SetKeyboard.qml" }, { id: "windows", t: "Windows", file: "SetLookMore.qml" },
        { id: "titlebars", t: "Window title bars", file: "TweaksLook.qml", part: "titlebars" }, { id: "startup", t: "Startup apps", file: "SetAutostart.qml" }
    ]
    readonly property var now: pages.find(p => p.id === page) || pages[1]

    component RoundClose: Rectangle {
        signal picked()
        implicitWidth: 25; implicitHeight: 25; radius: 13; color: rca.containsMouse ? Theme.panel3 : Theme.panel2
        activeFocusOnTab: true
        border.width: activeFocus ? 2 : 0; border.color: Theme.accent
        Accessible.role: Accessible.Button; Accessible.name: "Close"
        Keys.onReturnPressed: picked()
        Rectangle { anchors.centerIn: parent; width: 11; height: 1.6; rotation: 45; color: Theme.text; antialiasing: true }
        Rectangle { anchors.centerIn: parent; width: 11; height: 1.6; rotation: -45; color: Theme.text; antialiasing: true }
        MouseArea { id: rca; anchors.fill: parent; hoverEnabled: true; onClicked: parent.picked() }
    }
    component Words: Text { color: Theme.text; font.family: Theme.font; font.pixelSize: 15; elide: Text.ElideRight }

    LazyLoader {
        active: gt.tweaks
        FloatingWindow {
            id: tw
            title: "Tweaks"
            readonly property var scr: MainScreen.screen
            implicitWidth: Math.min(860, (scr ? scr.width : 1920) - 40); implicitHeight: Math.min(640, (scr ? scr.height : 1080) - 80)
            color: Theme.bg
            visible: true
            onVisibleChanged: if (!visible) gt.tweaks = false
            property string find: ""
            RowLayout {
                anchors.fill: parent; spacing: 0
                Rectangle {
                    Layout.preferredWidth: 210; Layout.fillHeight: true; color: Theme.panel
                    ColumnLayout {
                        anchors { fill: parent; margins: 8 }
                        spacing: 3
                        RowLayout {
                            Layout.fillWidth: true; Layout.preferredHeight: 38
                            Icon { Layout.leftMargin: 8; name: "search"; size: 17; color: Theme.text; MouseArea { anchors { fill: parent; margins: -8 } onClicked: findF.forceActiveFocus() } }
                            TextInput {
                                id: findF
                                Layout.fillWidth: true; Layout.leftMargin: 8
                                horizontalAlignment: TextInput.AlignHCenter
                                color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold; clip: true
                                Accessible.name: "Find a tweak"
                                onTextChanged: tw.find = text.toLowerCase().trim()
                                Words { anchors.centerIn: parent; visible: !findF.text; text: findF.activeFocus ? "Find a tweak" : "Tweaks"; font.weight: Font.Bold; color: findF.activeFocus ? Theme.muted : Theme.text }
                            }
                            Icon { id: moreB; Layout.rightMargin: 8; name: "menu"; size: 17; color: Theme.text
                                MouseArea { anchors { fill: parent; margins: -8 } onClicked: { const p = moreB.mapToItem(null, 0, 24); if (DeskState.popMenu) DeskState.popMenu.popup(tw.screen || MainScreen.screen, p.x + 60, p.y + 60, { title: "" }, [
                                    { label: "Extensions", icon: "sparkle", run: () => gt.extensions = true }, { label: "All settings", icon: "tune", run: () => SettingsNav.openPage("appearance") }, { label: "Themes", icon: "contrast", run: () => SettingsNav.openPage("themes") }]); } } }
                        }
                        Repeater {
                            model: gt.pages.filter(p => !tw.find || p.t.toLowerCase().indexOf(tw.find) >= 0)
                            delegate: Rectangle {
                                id: pr
                                required property var modelData
                                readonly property bool on: gt.page === modelData.id
                                Layout.fillWidth: true; implicitHeight: 38; radius: 9
                                color: on ? Theme.panel3 : pma.containsMouse ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.06) : "transparent"
                                activeFocusOnTab: true
                                border.width: activeFocus ? 2 : 0; border.color: Theme.accent
                                Accessible.role: Accessible.Button; Accessible.name: modelData.t
                                Keys.onPressed: e => {
                                    if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Right) { gt.page = modelData.id; if (pageL.item && pageL.item.focusFirst) Qt.callLater(pageL.item.focusFirst); }
                                    else if (e.key === Qt.Key_Down) nextItemInFocusChain(true).forceActiveFocus();
                                    else if (e.key === Qt.Key_Up) nextItemInFocusChain(false).forceActiveFocus();
                                    else if (e.key === Qt.Key_Escape) gt.tweaks = false;
                                    else return;
                                    e.accepted = true;
                                }
                                Words { x: 14; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter; text: pr.modelData.t }
                                MouseArea { id: pma; anchors.fill: parent; hoverEnabled: true; onClicked: gt.page = pr.modelData.id }
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true; Layout.fillHeight: true; spacing: 0
                    Item {
                        Layout.fillWidth: true; implicitHeight: 54
                        WindowMove { anchors.fill: parent; z: -1 }
                        Words { anchors.centerIn: parent; text: gt.now.t; font.weight: Font.Bold }
                        RoundClose { anchors { right: parent.right; rightMargin: 13; verticalCenter: parent.verticalCenter } onPicked: gt.tweaks = false }
                    }
                    Loader {
                        id: pageL
                        Layout.fillWidth: true; Layout.fillHeight: true; Layout.leftMargin: 26; Layout.rightMargin: 26
                        readonly property string want: gt.now.id
                        function load() { setSource(Qt.resolvedUrl(gt.now.file), gt.now.part ? { framed: true, part: gt.now.part } : { framed: true }); }
                        onWantChanged: load()
                        Component.onCompleted: load()
                        Words { visible: pageL.status === Loader.Error; anchors.centerIn: parent; text: "This page couldn't open. It's in Settings too"; color: Theme.muted }
                    }
                }
            }
        }
    }

    // ---- Extensions: the desktop's extra parts
    readonly property var ext: Settings.themeExtras || {}
    readonly property bool extOn: ext.off !== true
    readonly property var parts: [
        { id: "dash", t: "Dash on the desktop", s: "The dash stays along the bottom", on: Theme.dockFloats, page: "bar-dock", set: v => Settings.dockFloat = v ? "on" : "none" },
        { id: "blur", t: "Blur behind panels", s: "The top bar and overview", on: Settings.panelGlass !== "solid", page: "appearance", set: v => Settings.panelGlass = v ? "" : "solid" },
        { id: "tray", t: "Tray icons", s: "Apps in the top bar", on: BarLayout.shown("tray"), page: "bar-dock", set: v => BarLayout.move("tray", 0, v ? "end" : "hidden") },
        { id: "icons", t: "Desktop icons", s: "Files on the desktop", on: DeskState.desktopIcons, page: "appearance", set: v => DeskState.setDesktopIcons(v) },
        { id: "tile", t: "Tile windows", s: DeskState.firebox ? "Open windows share the screen" : "Needs Firebox, which isn't running now", on: ext.tile === true && extOn, page: "windows",
          set: v => { if (DeskState.firebox || !v) Settings.themeExtras = Object.assign({}, Settings.themeExtras || {}, { tile: v }); else SettingsNav.toast("Tile windows needs Firebox. Settings, Hearth, Firebox says why it isn't running"); } }
    ]
    // Use extensions: off puts every one away and remembers which were on; on brings just those back
    function useAll(v) {
        if (v) { const was = ext.was || []; Settings.themeExtras = Object.assign({}, ext, { off: false, was: [] }); for (const p of parts) if (was.indexOf(p.id) >= 0 && !p.on) p.set(true); }
        else { Settings.themeExtras = Object.assign({}, ext, { off: true, was: parts.filter(p => p.on).map(p => p.id) }); for (const p of parts) if (p.on) p.set(false); }
    }
    component Switch: Rectangle {
        property bool on: false
        property string label: ""
        signal toggled()
        implicitWidth: 42; implicitHeight: 24; radius: 12; color: on ? Theme.accent : Theme.panel3
        activeFocusOnTab: true
        border.width: activeFocus ? 2 : 0; border.color: Theme.text
        Accessible.role: Accessible.CheckBox; Accessible.checked: on; Accessible.name: label
        Keys.onPressed: e => { if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { toggled(); e.accepted = true; } else if (e.key === Qt.Key_Down || e.key === Qt.Key_Up) { nextItemInFocusChain(e.key === Qt.Key_Down).forceActiveFocus(); e.accepted = true; } else if (e.key === Qt.Key_Escape) { gt.extensions = false; e.accepted = true; } }
        Rectangle { width: 20; height: 20; radius: 10; y: 2; x: parent.on ? parent.width - 22 : 2; color: "white"; Behavior on x { enabled: !Theme.still; NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } } }
        MouseArea { anchors { fill: parent; margins: -6 } cursorShape: Qt.PointingHandCursor; onClicked: parent.toggled() }
    }
    LazyLoader {
        active: gt.extensions
        FloatingWindow {
            id: ex
            title: "Extensions"
            readonly property var scr: MainScreen.screen
            implicitWidth: Math.min(480, (scr ? scr.width : 1920) - 40); implicitHeight: Math.min(530, (scr ? scr.height : 1080) - 80)
            color: Theme.bg
            visible: true
            onVisibleChanged: if (!visible) gt.extensions = false
            property string find: ""
            ColumnLayout {
                anchors.fill: parent; spacing: 0
                Item {
                    Layout.fillWidth: true; implicitHeight: 54
                    WindowMove { anchors.fill: parent; z: -1 }
                    Icon { x: 22; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 17; color: Theme.text; MouseArea { anchors { fill: parent; margins: -8 } onClicked: exF.forceActiveFocus() } }
                    TextInput {
                        id: exF
                        anchors.centerIn: parent; width: parent.width - 140; horizontalAlignment: TextInput.AlignHCenter
                        color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold; clip: true
                        Accessible.name: "Find an extension"
                        onTextChanged: ex.find = text.toLowerCase().trim()
                        Words { anchors.centerIn: parent; visible: !exF.text; text: exF.activeFocus ? "Find an extension" : "Extensions"; font.weight: Font.Bold; color: exF.activeFocus ? Theme.muted : Theme.text }
                    }
                    RoundClose { anchors { right: parent.right; rightMargin: 13; verticalCenter: parent.verticalCenter } onPicked: gt.extensions = false }
                }
                Flickable {
                    Layout.fillWidth: true; Layout.fillHeight: true; clip: true
                    contentHeight: exCol.implicitHeight + 30; boundsBehavior: Flickable.StopAtBounds
                    ColumnLayout {
                        id: exCol
                        x: 24; width: parent.width - 48; spacing: 12
                        Rectangle {
                            Layout.fillWidth: true; implicitHeight: 58; radius: 12; color: Theme.panel2
                            Column { x: 30; anchors.verticalCenter: parent.verticalCenter; Words { text: "Use extensions"; font.weight: Font.DemiBold } Words { text: "Extra parts for your desktop"; font.pixelSize: 13; color: Theme.muted } }
                            Switch { anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } label: "Use extensions"; on: gt.extOn; onToggled: gt.useAll(!gt.extOn) }
                        }
                        Words { text: "Yours"; font.weight: Font.Bold; Layout.topMargin: 4 }
                        Rectangle {
                            Layout.fillWidth: true; implicitHeight: exRows.implicitHeight; radius: 12; color: Theme.panel2; clip: true
                            opacity: gt.extOn ? 1 : 0.5
                            Column {
                                id: exRows
                                width: parent.width
                                Repeater {
                                    model: gt.parts.filter(p => !ex.find || (p.t + " " + p.s).toLowerCase().indexOf(ex.find) >= 0)
                                    delegate: Item {
                                        id: er
                                        required property var modelData
                                        required property int index
                                        width: exRows.width; height: 58
                                        Rectangle { visible: er.index > 0; width: parent.width; height: 1; color: Theme.line }
                                        Column { x: 30; width: parent.width - 150; anchors.verticalCenter: parent.verticalCenter; Words { width: parent.width; text: er.modelData.t; font.weight: Font.DemiBold } Words { width: parent.width; text: er.modelData.s; font.pixelSize: 13; color: Theme.muted } }
                                        Icon { anchors { right: sw.left; rightMargin: 16; verticalCenter: parent.verticalCenter } name: "tune"; size: 19; color: Theme.text
                                            Accessible.role: Accessible.Button; Accessible.name: er.modelData.t + ", its settings"
                                            MouseArea { anchors { fill: parent; margins: -8 } cursorShape: Qt.PointingHandCursor; onClicked: SettingsNav.openPage(er.modelData.page) } }
                                        Switch { id: sw; anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } label: er.modelData.t; on: er.modelData.on; onToggled: { if (!gt.extOn) { SettingsNav.toast("Extensions are off: Use extensions turns them on"); return; } er.modelData.set(!er.modelData.on); } }
                                    }
                                }
                            }
                        }
                        Rectangle {
                            Layout.fillWidth: true; implicitHeight: 42; radius: 12; color: gma.containsMouse ? Theme.panel3 : Theme.panel2
                            activeFocusOnTab: true; border.width: activeFocus ? 2 : 0; border.color: Theme.accent
                            Accessible.role: Accessible.Button; Accessible.name: "Get more in the Hearth Store"
                            Keys.onReturnPressed: SettingsNav.openPage("store")
                            Row { anchors.centerIn: parent; spacing: 10; Icon { anchors.verticalCenter: parent.verticalCenter; name: "download"; size: 17; color: Theme.text } Words { text: "Get more in the Hearth Store"; font.weight: Font.Bold } }
                            MouseArea { id: gma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: SettingsNav.openPage("store") }
                        }
                    }
                }
            }
        }
    }

    IpcHandler {
        target: "tweaks"
        function open(page: string): void { if (gt.pages.some(p => p.id === page)) gt.page = page; gt.tweaks = true; }
        function extensions(): void { gt.extensions = true; }
        function close(): void { gt.tweaks = false; gt.extensions = false; }
        function state(): string { return JSON.stringify({ tweaks: gt.tweaks, page: gt.page, extensions: gt.extensions, on: gt.parts.filter(p => p.on).map(p => p.id), use: gt.extOn }); }
        function use(on: bool): void { gt.useAll(on); }
    }
}
