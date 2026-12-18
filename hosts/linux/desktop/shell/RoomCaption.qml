// A small capitals caption over a part of a rooms page ("HOW IT LOOKS", "RULES · THE HIGHER ONE WINS").
import QtQuick
import QtQuick.Layouts

Text {
    Layout.fillWidth: true
    color: Theme.muted
    font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4; font.capitalization: Font.AllUppercase
}
