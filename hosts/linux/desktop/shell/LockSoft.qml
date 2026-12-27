// The wallpaper behind the lock screen's blocks, softened, on the graphics card. Its own file, loaded BESIDE the picture by
// LockBlocks.qml with the picture as its source, never as the picture's own layer.effect: an item with one of those is left
// pointing at its window after Quickshell closes it, and the next change to it crashed Mantel (Frost.qml, issue 510). A lock
// screen's window is closed at every unlock. Without QtQuick.Effects the picture stays sharp.
import QtQuick
import QtQuick.Effects

MultiEffect {
    property real amount: 0              // 0..1
    blurEnabled: true
    blurMax: 48
    blur: amount
    autoPaddingEnabled: false
}
