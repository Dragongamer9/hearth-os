// Liquid Glass (GlassPane.qml) cut to its surface's round corners, on the graphics card. Its own file so a system
// without QtQuick.Effects (or drawing with the processor) only keeps the glass inside its corners instead.
import QtQuick
import QtQuick.Effects

MultiEffect {
    id: m
    maskEnabled: true
    maskSource: shape
    maskThresholdMin: 0.5
    maskSpreadAtMin: 1.0
    Rectangle {
        id: shape
        anchors.fill: parent
        visible: false
        layer.enabled: true
        antialiasing: true
        radius: Math.min(height / 2, m.parent && m.parent.rad !== undefined ? m.parent.rad : 18)
    }
}
