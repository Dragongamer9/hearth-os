// Glass's frost (Frost.qml) cut to its island's round corners, on the graphics card. Its own file so a system without
// QtQuick.Effects (or drawing with the processor) only keeps the frost square under the round milky fill. Frost.qml
// loads it beside the frost and sets its source (never as a layer.effect: that crashed Mantel, Dec 12, 2026).
import QtQuick
import QtQuick.Effects

MultiEffect {
    // richer colours behind the glass (the approved boards: "makes its colours richer")
    saturation: 0.45
    brightness: 0.03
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
        radius: Math.min(height / 2, Theme.r(18))
    }
}
