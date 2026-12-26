// One flame of the fire (rise.js FLAME, the logo's own): it moves a little while it's on the screen, by sliding and
// stretching the one picture (nothing is drawn again), and stands still with Reduce motion or on battery saver.
import QtQuick
import "rise.js" as R

Image {
    id: fl
    property bool still: false
    property int beat: 0
    source: R.flameSvg(Rise.c)
    sourceSize: Qt.size(168, 254)
    fillMode: Image.Stretch
    smooth: true; mipmap: true
    transform: Scale { id: sc; origin.x: fl.width / 2; origin.y: fl.height; yScale: 1; xScale: 1 }
    readonly property bool moves: visible && !still && !Theme.still && !DeskState.locked && !DeskState.screenOff && !DeskState.idle && !DeskState.onBattery
    onMovesChanged: if (!moves) { sc.yScale = 1; sc.xScale = 1; }
    SequentialAnimation {
        running: fl.moves; loops: Animation.Infinite
        ParallelAnimation {
            NumberAnimation { target: sc; property: "yScale"; to: 1.07 - fl.beat * 0.015; duration: 620 + fl.beat * 130; easing.type: Easing.InOutSine }
            NumberAnimation { target: sc; property: "xScale"; to: 0.95; duration: 620 + fl.beat * 130; easing.type: Easing.InOutSine }
        }
        ParallelAnimation {
            NumberAnimation { target: sc; property: "yScale"; to: 0.94; duration: 700 + fl.beat * 90; easing.type: Easing.InOutSine }
            NumberAnimation { target: sc; property: "xScale"; to: 1.03; duration: 700 + fl.beat * 90; easing.type: Easing.InOutSine }
        }
    }
}
