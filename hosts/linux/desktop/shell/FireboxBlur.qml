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
    // several pieces of glass in one window (the bar's islands): [{item, radius}], each its own rounded shape
    property var items: []
    property bool on: true          // only while that window's glass is Liquid Glass
    Region { id: area; item: fb.items.length ? null : fb.glass; radius: Math.round(fb.radius) }
    Component { id: one; Region {} }
    property var made: []
    function build() {
        for (const r of made) r.destroy();
        const list = [];
        for (const it of fb.items)
            if (it && it.item) list.push(one.createObject(fb, { item: it.item, radius: Math.round(it.radius || 0) }));
        made = list;
        area.regions = list;
    }
    onItemsChanged: { build(); apply(); }
    function apply() {
        if (!fb.window) return;
        const want = fb.on && (fb.items.length ? made.length > 0 : !!fb.glass);
        fb.window.BackgroundEffect.blurRegion = want ? area : null;
    }
    onWindowChanged: apply()
    onGlassChanged: apply()
    onOnChanged: apply()
    Component.onCompleted: { if (items.length) build(); apply(); }
    Component.onDestruction: if (fb.window) fb.window.BackgroundEffect.blurRegion = null
}
