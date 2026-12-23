// A drawing in a world (Hearth's own art, as on the boards): SVG parts in a box of vw × vh starting at ox, oy, sharp at any
// size and scale. Drawn once; nothing redraws it.
import QtQuick
import QtQuick.Window

Image {
    property string body: ""
    property real ox: 0
    property real oy: 0
    property real vw: 100
    property real vh: 100
    readonly property real dpr: Math.max(1, Screen.devicePixelRatio)
    source: body === "" || width <= 0 || height <= 0 ? "" : "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="' + ox + " " + oy + " " + vw + " " + vh + '">' + body + "</svg>")
    sourceSize: Qt.size(Math.max(1, Math.ceil(width * dpr)), Math.max(1, Math.ceil(height * dpr)))
    smooth: true
}
