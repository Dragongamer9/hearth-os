// Text in the new Hearth look or the Android style. face: "" the text's | "wide" a name | "digits" a big number;
// fire: in the fire's colors (Hearth only: the Android style keeps its main color)
import QtQuick

Text {
    property string face: ""
    property bool quiet: false
    color: quiet ? Rise.dim : Rise.tx
    font.family: face === "wide" ? Rise.wide : face === "digits" ? Rise.digits : Rise.sans
    font.weight: face !== "" ? Font.Bold : Font.Medium
    font.pixelSize: 17
    elide: Text.ElideRight
    textFormat: Text.PlainText
}
