// Liquid Glass's morph (the owner, Dec 12, 2026: "animations like liquid glass"): one piece of glass grows out of the
// control that opened it (the Hearth orb into the menu, a bar icon into quick settings, a pill into a notification)
// and shrinks back into it, stretching and reshaping on Theme's spring instead of fading or sliding. Its contents
// fade in once it's nearly there. Reduce motion: no morph, the glass and its contents only fade.
//
//   GlassMorph { from: Qt.rect(orbX, orbY, 40, 40); fromRad: 20; rad: 28; anchors.fill: …; <contents> }
//   morph.open() / morph.close()     (or set `progress` 0..1 yourself, for pictures)
import QtQuick

Item {
    id: gm
    // where it grows from, in this item's parent's coordinates, and that control's corner radius
    property rect from: Qt.rect(width / 2 - 20, 0, 40, 40)
    property real fromRad: 20
    property real rad: 28
    property alias glass: pane
    property bool solid: false
    property point windowAt: Qt.point(0, 0)
    property size screenSize: Qt.size(0, 0)
    default property alias contents: inner.data
    // 0 = the control, 1 = the whole panel; set by open() and close(), or by hand (pictures, tests)
    property real progress: 1
    property real lin: 1        // the linear time behind it
    readonly property real k: Theme.still ? (progress > 0 ? 1 : 0) : progress
    signal closed()

    function open() {
        if (Theme.still) { progress = 1; fadeIn = 0; fade.restart(); return; }
        run.stop(); dir = 1; lin = 0; run.from = 0; run.to = 1; run.restart();
    }
    function close() {
        if (Theme.still) { progress = 0; closed(); return; }
        run.stop(); dir = -1; lin = 0; run.from = 0; run.to = 1; run.restart();
    }
    property int dir: 1
    NumberAnimation { id: run; target: gm; property: "lin"; duration: gm.dir > 0 ? Theme.spring : Theme.calm; onFinished: if (gm.dir < 0) gm.closed() }
    // opening springs (a slight overshoot), closing settles back into the control
    onLinChanged: if (run.running || lin >= 1) progress = dir > 0 ? Theme.springAt(lin) : 1 - (1 - Math.pow(1 - lin, 3))
    property real fadeIn: 1     // Reduce motion: the glass and its contents only fade in
    NumberAnimation { id: fade; target: gm; property: "fadeIn"; to: 1; duration: Theme.quick }

    function mix(a, b) { return a + (b - a) * gm.k; }
    // Glass when Glass is on (Theme.glassOn: Frame's frost is GlassPane), the look's own panel when it's off: on any
    // layout (the glass/layout split; the overhaul's every-board condition)
    Frame {
        id: pane
        // the glass's own shape on its way: from the control's box to the whole panel (overshoot stretches it a hair)
        x: gm.mix(gm.from.x - gm.x, 0); y: gm.mix(gm.from.y - gm.y, 0)
        width: Math.max(1, gm.mix(gm.from.width, gm.width)); height: Math.max(1, gm.mix(gm.from.height, gm.height))
        rad: Math.max(0, gm.mix(gm.fromRad, gm.rad))
        solid: gm.solid
        windowAt: gm.windowAt
        screenSize: gm.screenSize
        opacity: Theme.still ? gm.fadeIn : 1
    }
    Item {
        id: inner
        anchors.fill: parent
        // the contents come in over the last part of the way, and leave first on the way back
        opacity: Theme.still ? gm.fadeIn : Math.max(0, Math.min(1, (gm.k - 0.6) / 0.4))
        clip: true
    }
}
