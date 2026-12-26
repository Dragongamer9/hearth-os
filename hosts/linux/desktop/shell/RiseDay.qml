// The day, big. Hearth: in the fire's colors; the Android style: each letter thinner and narrower than the one before.
import QtQuick
import QtQuick.Effects

Item {
    id: rd
    property string word: ""
    property real size: 82               // the Android style's letters; Hearth's are drawn at 0.66 of it, being wider
    implicitHeight: size * 1.05
    implicitWidth: Rise.android ? letters.implicitWidth : fire.implicitWidth
    readonly property real room: width > 0 ? width : 1e6
    Accessible.name: word
    Row {
        id: letters
        visible: Rise.android
        anchors.verticalCenter: parent.verticalCenter
        transformOrigin: Item.Left; scale: Math.min(1, rd.room / Math.max(1, implicitWidth))
        spacing: -rd.size * 0.02
        Repeater {
            model: Rise.android ? rd.word.length : 0
            delegate: Text {
                required property int index
                text: rd.word.charAt(index); color: Rise.tx; font.pixelSize: rd.size; font.weight: Font.Bold
                font.family: "Hearth Soft Day " + "ABCD".charAt(Math.min(3, Math.floor(index / Math.max(1, rd.word.length - 1) * 3.99)))
            }
        }
    }
    Text {
        id: fire
        visible: !Rise.android && !masked.visible
        anchors.verticalCenter: parent.verticalCenter
        transformOrigin: Item.Left; scale: Math.min(1, rd.room / Math.max(1, implicitWidth))
        text: rd.word; color: Rise.p
        font.family: Rise.wide; font.weight: Font.Bold; font.pixelSize: rd.size * 0.66
        layer.enabled: masked.visible
    }
    // the letters cut out of the fire (on the graphics card; drawn by the processor they're the fire's middle color)
    Rectangle { id: flames; width: fire.width; height: fire.height; visible: false; layer.enabled: masked.visible
        gradient: Gradient { GradientStop { position: 0.1; color: Rise.f1 } GradientStop { position: 0.52; color: Rise.p } GradientStop { position: 0.96; color: Rise.f3 } } }
    MultiEffect { id: masked; visible: !Rise.android && GraphicsInfo.api !== GraphicsInfo.Software; anchors.verticalCenter: parent.verticalCenter; width: fire.width; height: fire.height; transformOrigin: Item.Left; scale: fire.scale
        source: flames; maskEnabled: true; maskSource: fire; maskThresholdMin: 0.4; maskSpreadAtMin: 0.6 }
}
