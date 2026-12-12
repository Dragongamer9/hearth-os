// Liquid Glass's spring as an animation you can put anywhere, Behaviors included:
//   Behavior on width { GlassSpring {} }      NumberAnimation-like: target, property, from, to work as usual
// The same curve as Theme.springAt and hearth_ui::motion::spring (Theme.springCurve, a Bézier fitted to it), over
// Theme.spring ms: damped, about 4 % overshoot, settled at the end. Reduce motion: no motion (the value is there at
// once); fades stay a fade where you use one. Frames only while it runs (red flag 19).
import QtQuick

NumberAnimation {
    duration: Theme.still ? 0 : Theme.spring
    easing.type: Easing.BezierSpline
    easing.bezierCurve: Theme.springCurve
}
