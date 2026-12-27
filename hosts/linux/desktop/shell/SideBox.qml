// "Draw a box around it" (Translate what's on screen): the screen a little darker, a box drawn with the mouse, a finger or the
// keys (arrows move the corner, Enter starts and ends the box), then its place is handed back. Esc goes back to the panel.
import QtQuick
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: win
    property var sp: null
    screen: MainScreen.screen
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    visible: !sp || !sp.boxGone
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-side-box"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    property real ax: 0
    property real ay: 0
    property real bx: width / 2
    property real by: height / 2
    property bool started: false
    readonly property real l: Math.min(ax, bx)
    readonly property real t: Math.min(ay, by)
    readonly property real w: Math.abs(ax - bx)
    readonly property real h: Math.abs(ay - by)
    function start(x, y) { ax = bx = x; ay = by = y; started = true; }
    function end() {
        if (w < 12 || h < 12) { started = false; return; }
        const sx = screen ? screen.x : 0, sy = screen ? screen.y : 0;
        sp.boxed([Math.round(sx + l), Math.round(sy + t), Math.round(w), Math.round(h)].join(","));
    }
    Item {
        anchors.fill: parent
        focus: true
        Component.onCompleted: forceActiveFocus()
        Keys.onPressed: e => {
            const s = e.modifiers & Qt.ShiftModifier ? 4 : 32, d = { [Qt.Key_Left]: [-s, 0], [Qt.Key_Right]: [s, 0], [Qt.Key_Up]: [0, -s], [Qt.Key_Down]: [0, s] }[e.key];
            if (d) { win.bx = Math.max(0, Math.min(win.width, win.bx + d[0])); win.by = Math.max(0, Math.min(win.height, win.by + d[1])); }
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { if (win.started) win.end(); else win.start(win.bx, win.by); }
            else if (e.key === Qt.Key_Escape) { if (win.started) win.started = false; else win.sp.boxed(""); }
            e.accepted = true;
        }
        readonly property color dark: Qt.rgba(0.05, 0.02, 0.06, 0.5)
        Rectangle { visible: !win.started; anchors.fill: parent; color: parent.dark }
        Rectangle { visible: win.started; width: parent.width; height: win.t; color: parent.dark }
        Rectangle { visible: win.started; y: win.t + win.h; width: parent.width; height: parent.height - y; color: parent.dark }
        Rectangle { visible: win.started; y: win.t; height: win.h; width: win.l; color: parent.dark }
        Rectangle { visible: win.started; y: win.t; height: win.h; x: win.l + win.w; width: parent.width - x; color: parent.dark }
        Rectangle { visible: win.started; x: win.l - 3; y: win.t - 3; width: win.w + 6; height: win.h + 6; radius: 8; color: "transparent"; border.width: 3; border.color: Rise.p }
        Rectangle { visible: !win.started; x: win.bx - 1; y: win.by - 14; width: 2; height: 28; color: Rise.p }
        Rectangle { visible: !win.started; x: win.bx - 14; y: win.by - 1; width: 28; height: 2; color: Rise.p }
        Item {
            anchors.horizontalCenter: parent.horizontalCenter; y: 40; width: tip.implicitWidth + 48; height: 54
            Rectangle { anchors.fill: parent; radius: Rise.pill(54); color: Rise.s }
            RiseText { id: tip; anchors.centerIn: parent; font.weight: Font.DemiBold; text: "Draw a box around what to translate. Esc goes back." }
        }
        MouseArea {
            anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.CrossCursor
            onPressed: m => win.start(m.x, m.y)
            onPositionChanged: m => { if (pressed || !win.started) { win.bx = m.x; win.by = m.y; } }
            onReleased: win.end()
        }
    }
}
