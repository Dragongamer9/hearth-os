// Mantel on Firebox (Hearth's compositor, hosts/firebox): asks Firebox to blur the real windows behind one piece of
// Liquid Glass (ext-background-effect-v1, through Quickshell's BackgroundEffect), in the glass's own rounded shape;
// GlassPane then draws only its veil, rim and glow on top. Loaded by a window only on Firebox
// (`Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; … }`), so a Quickshell without BackgroundEffect
// (older than 0.3) never reads this file and nothing else changes under stock labwc.
import QtQuick
import Quickshell
import Quickshell.Wayland

Item {
    id: fb
    property var window: null      // the PanelWindow the glass is in
    property Item glass: null       // the piece of glass (its frame)
    property real radius: 0
    property bool on: true          // only while that window's glass is Liquid Glass
    Region { id: area; item: fb.glass; radius: Math.round(fb.radius) }
    function apply() { if (fb.window) fb.window.BackgroundEffect.blurRegion = fb.on && fb.glass ? area : null; }
    onWindowChanged: apply()
    onGlassChanged: apply()
    onOnChanged: apply()
    Component.onCompleted: apply()
    Component.onDestruction: if (fb.window) fb.window.BackgroundEffect.blurRegion = null
}
