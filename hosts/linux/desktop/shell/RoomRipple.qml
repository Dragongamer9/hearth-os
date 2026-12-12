// Walking into a room with its own look (the Mantel overhaul, desk-05: "Walking in changes the look with a ripple of
// glass · Reduce motion: a fade"): a ring of Liquid Glass spreads from the room chip over the screen, the new look is put
// on under it, and it clears. One shape and two short animations: light on the processor, nothing at rest, and it
// never takes a click (an empty input region).
import QtQuick
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: rp
    screen: MainScreen.screen
    visible: anim.running || done.running
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-room-ripple"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    mask: Region {}
    property var then: null
    property real r: 0
    property real fadeOut: 1
    function run(fn) {
        then = fn;
        if (Settings.reduceMotion) { fn(); then = null; fadeOut = 0.5; done.start(); return; }
        r = 0; fadeOut = 1; anim.restart();
    }
    readonly property real far: Math.hypot(width, height)
    Rectangle {
        // from the bottom-left, where the room chip is in most layouts
        x: 220 - rp.r; y: rp.height - 40 - rp.r
        width: rp.r * 2; height: width; radius: rp.r
        color: Qt.rgba(1, 1, 1, 0.10 * rp.fadeOut)
        border.width: Math.max(2, 26 * (1 - rp.r / rp.far)); border.color: Qt.rgba(1, 1, 1, 0.45 * rp.fadeOut)
        visible: !Settings.reduceMotion
    }
    Rectangle { anchors.fill: parent; color: "black"; opacity: Settings.reduceMotion ? 0.25 * rp.fadeOut : 0 }
    SequentialAnimation {
        id: anim
        NumberAnimation { target: rp; property: "r"; to: rp.far * 0.55; duration: 260; easing.type: Easing.OutCubic }
        ScriptAction { script: { if (rp.then) rp.then(); rp.then = null; } }
        ParallelAnimation {
            NumberAnimation { target: rp; property: "r"; to: rp.far; duration: 360; easing.type: Easing.OutCubic }
            NumberAnimation { target: rp; property: "fadeOut"; to: 0; duration: 360 }
        }
    }
    NumberAnimation { id: done; target: rp; property: "fadeOut"; to: 0; duration: 220 }
}
