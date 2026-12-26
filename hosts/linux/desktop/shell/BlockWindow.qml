// One block on a room's desktop (the one block system; desk-02): its own small layer-shell surface on the Bottom layer,
// above the wallpaper and under every window (as the 1.14 widgets sit), so it takes clicks only where it is. Its glass
// is the shared Liquid Glass (Frame.qml → GlassPane.qml), lined up with the wallpaper behind it (windowAt), and shows
// the apps behind it when Firebox runs. It comes in with a soft spring (a plain fade with Reduce motion) and is still
// at rest. Hold it (or right-click it) to edit the desktop: the editor (BlockEditor.qml) takes over from there.
import QtQuick
import Quickshell
import Quickshell.Wayland
import "blocks.js" as B

PanelWindow {
    id: win
    required property var modelData          // the block's id
    property string room: "default"
    property var grid: null                   // blocks.js fit() for this screen
    property var editor: null                 // Blocks.qml (to start editing)
    readonly property string bid: modelData
    readonly property var block: { void BlockStore.rev; return BlockStore.find(win.room, "desktop", win.bid); }
    property var placed: []                   // where it's drawn on this screen (Blocks.qml: fitLayout)
    readonly property var drawn: placed.find(b => b.id === bid) || block
    readonly property var at: BlockStore.moving && BlockStore.moving.id === bid ? BlockStore.moving : drawn && grid ? B.rect(drawn, grid) : { x: 0, y: 0, w: 10, h: 10 }

    // the new Hearth look's and the Android style's clock is its own shape, with no glass round it
    readonly property bool bare: Rise.on && !!block && block.kind === "clock" && at.w < at.h * 1.9

    WlrLayershell.layer: WlrLayer.Bottom
    WlrLayershell.namespace: "hearth-block"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; left: true }
    margins { top: at.y; left: at.x }
    implicitWidth: at.w
    implicitHeight: at.h
    color: "transparent"
    visible: block !== null && !DeskState.locked && BlockStore.editing === ""

    Item {
        id: lift
        anchors.fill: parent
        // Liquid Glass coming in: a little spring from 96 % (Reduce motion: only the fade)
        scale: shown ? 1 : (Theme.still ? 1 : 0.96)
        opacity: shown ? 1 : 0
        property bool shown: false
        Component.onCompleted: shown = true
        Behavior on scale { SpringAnimation { spring: 3.2; damping: 0.32; epsilon: 0.002 } }
        Behavior on opacity { NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }

        Frame {
            id: glass
            visible: !win.bare
            anchors.fill: parent
            rad: Rise.on ? Rise.r(Rise.android ? 38 : 32) : Theme.r(Math.min(30, 12 + Math.min(win.at.w, win.at.h) / 12))
            windowAt: Qt.point(win.at.x, win.at.y)
            screenSize: Qt.size(win.screen ? win.screen.width : 1920, win.screen ? win.screen.height : 1080)
        }
        BlockFace {
            anchors.fill: parent
            block: win.block
            onCfgSet: (k, v) => {
                if (!win.block) return;
                const r = BlockStore.roomOf(win.room, "desktop", win.bid);
                const l = BlockStore.surface(r, "desktop").blocks.map(b => b.id === win.bid ? Object.assign({}, b, { cfg: Object.assign({}, b.cfg, { [k]: v }) }) : b);
                BlockStore.keep(r, "desktop", l);
            }
        }
        // hold it, or right-click it: edit this desktop (desk-03)
        TapHandler {
            acceptedButtons: Qt.LeftButton
            onLongPressed: if (win.editor) win.editor.startEdit(win.screen ? win.screen.name : "", win.bid)
        }
        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: if (win.editor) win.editor.startEdit(win.screen ? win.screen.name : "", win.bid)
        }
    }
    // on Firebox: the real windows behind this glass, blurred (Liquid Glass's see-through; the glass worker's FireboxBlur)
    Loader {
        active: DeskState.firebox
        source: "FireboxBlur.qml"
        onLoaded: { item.window = win; item.on = Qt.binding(() => !win.bare); item.glass = glass; item.radius = Qt.binding(() => glass.rad); }
    }
}
