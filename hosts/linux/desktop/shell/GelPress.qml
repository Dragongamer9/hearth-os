// Liquid Glass's gel press (the owner, Dec 12, 2026: "animations like liquid glass"): pressed, a glass control
// squishes a little (0.96 as tall, a little wider), and let go it springs back with a slight overshoot
// (Theme.springAt). Put it on a control: `transform: GelPress { pressed: area.pressed; item: theControl }`.
// Reduce motion: no squish. Frames only while it moves (red flag 19).
import QtQuick

Scale {
    id: gel
    property bool pressed: false
    property Item item: null
    // how squished: 1 pressed, 0 at rest, a little below 0 in the overshoot on the way back
    property real amount: 0
    // (for pictures and tests: a fixed amount)
    property real fixed: -2
    readonly property real shown: fixed > -2 ? fixed : amount
    origin.x: item ? item.width / 2 : 0
    origin.y: item ? item.height / 2 : 0
    xScale: 1 + 0.02 * shown
    yScale: 1 - 0.04 * shown

    property real back: 1      // the spring back's progress, 0..1
    onPressedChanged: {
        if (Theme.still) { amount = 0; return; }
        if (pressed) { springBack.stop(); squish.restart(); }
        else { squish.stop(); from = amount; back = 0; springBack.restart(); }
    }
    property real from: 1
    // (Scale takes no children: the two animations are its properties)
    property NumberAnimation squish: NumberAnimation { target: gel; property: "amount"; to: 1; duration: 90; easing.type: Easing.OutCubic }
    property NumberAnimation springBack: NumberAnimation { target: gel; property: "back"; from: 0; to: 1; duration: Theme.spring }
    onBackChanged: if (springBack.running || back >= 1) amount = from * (1 - Theme.springAt(back))
}
