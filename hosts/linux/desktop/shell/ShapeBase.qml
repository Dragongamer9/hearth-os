// What every shape has (docs/BLOCKS.md "Making a shape"): the block's facts (knows: BlockKnows.qml), how big it's drawn
// (k: 1 as on the boards), its own settings (cfg) and the world's colors. A shape draws; BlockShape.qml gives it its
// press, its menu, its focus ring and its name for a screen reader. Parts of it that do something of their own (a row, a
// button) are its own press areas. hit: the part that takes a press (the rest of its box lets the desktop through).
import QtQuick

Item {
    id: base
    property var knows: null
    property real k: 1
    property var cfg: ({})
    property var colors: ({})
    property bool preview: false                      // drawn only: nothing in it can be pressed
    property Item hit: base
    readonly property bool ready: !!knows
    function color(name, d) { return colors && colors[name] ? colors[name] : d; }
}
