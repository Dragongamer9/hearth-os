// The picture of what's playing, in the look's own shape (an arch, or a scalloped round); its app's colors when there's none.
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import "rise.js" as R

Item {
    id: ra
    property real size: 64
    property var player: null
    property bool round: false
    width: size; height: size
    implicitWidth: size; implicitHeight: size
    readonly property string outline: round ? R.scallop(size, size, 1, 0) : Rise.android ? R.scallop(size, size, 9, 0.055) : R.arch(size, size)
    Shape {
        anchors.fill: parent
        visible: pic.status !== Image.Ready
        preferredRendererType: Shape.CurveRenderer
        ShapePath { strokeWidth: -1; fillGradient: LinearGradient { x1: 0; y1: 0; x2: ra.size; y2: ra.size; GradientStop { position: 0; color: "#2b1a66" } GradientStop { position: 0.58; color: "#a2356f" } GradientStop { position: 1; color: "#ffb06a" } }
            PathSvg { path: ra.outline } }
    }
    RiseIcon { anchors.centerIn: parent; visible: pic.status !== Image.Ready; name: "music"; size: ra.size * 0.42; ink: "white" }
    Image { id: pic; anchors.fill: parent; visible: false; source: ra.player ? ra.player.trackArtUrl || "" : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize: Qt.size(ra.size * 2, ra.size * 2); layer.enabled: true }
    Item { id: cut; anchors.fill: parent; visible: false; layer.enabled: true; Shape { anchors.fill: parent; ShapePath { strokeWidth: -1; fillColor: "white"; PathSvg { path: ra.outline } } } }
    MultiEffect { anchors.fill: parent; visible: pic.status === Image.Ready; source: pic; maskEnabled: true; maskSource: cut; maskThresholdMin: 0.5; maskSpreadAtMin: 0.5 }
}
