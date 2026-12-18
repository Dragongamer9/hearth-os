// Liquid Glass's grow (the Mantel overhaul's every-board animations: "menus morph out of what opened them"): a panel
// grows out of the point that opened it (the click of a right-click menu, the room chip, the orb) on Theme's spring
// (springAt: a damped spring with a slight overshoot, the same curve as hearth_ui::motion::spring), and shrinks back
// into it as it closes. Reduce motion (Theme.still): no grow at all, the panel's own fade alone. It runs only while
// opening or closing, never at rest (red flag 19).
//
//   transform: GlassGrow { shown: root.shown; ox: <x in the item>; oy: <y in the item> }
import QtQuick

Scale {
    id: gg
    property bool shown: false
    property real ox: 0
    property real oy: 0
    property real from: 0.2               // how small it starts (a fraction of its size)
    property real p: shown ? 1 : 0        // linear 0..1, eased through the spring below
    Behavior on p { enabled: !Theme.still; NumberAnimation { duration: Theme.spring } }
    readonly property real k: Theme.still ? 1 : from + (1 - from) * Theme.springAt(p)
    origin.x: ox
    origin.y: oy
    xScale: k
    yScale: k
}
