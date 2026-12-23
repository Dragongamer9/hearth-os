// Words in a world, in its own letters (Barlow, or Barlow Condensed with narrow: true; worlds/fonts). base: where the
// letters stand, as on the boards.
import QtQuick

Text {
    property real size: 20
    property int heavy: 500
    property bool narrow: false
    property real base: -1
    font.family: Worlds.family(narrow, heavy)
    font.weight: heavy >= 700 ? Font.Bold : Worlds.fontsReady ? Font.Normal : heavy >= 600 ? Font.DemiBold : Font.Medium
    font.pixelSize: Math.max(1, Math.round(size))
    textFormat: Text.PlainText
    elide: Text.ElideRight
    y: base >= 0 ? Math.round(base - baselineOffset) : 0
}
