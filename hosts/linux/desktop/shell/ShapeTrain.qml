// A train on a bit of track of its own: it comes in from the right and gets to the left end as the work gets done. It rolls
// only when how far along it is changes; with nothing under way it stands at the start. (In the model railroad the trains
// on the layout itself are WorldDesk.qml's.)
import QtQuick

ShapeBase {
    id: tr
    readonly property real p: knows && knows.progress >= 0 ? knows.progress : 0
    property real at: p
    Behavior on at { enabled: !Theme.still && !tr.preview; NumberAnimation { duration: 1600; easing.type: Easing.InOutQuad } }
    readonly property real gone: width - (70 + 116) * k - (width - 260 * k) * at      // where the engine's middle is
    WorldArt {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 28 * tr.k; vw: 480; vh: 28
        body: '<path d="M0 14 H480" fill="none" stroke="#6b5b41" stroke-width="28" stroke-dasharray="6 13"/><path d="M0 14 H480" fill="none" stroke="#8f9a92" stroke-width="15"/><path d="M0 14 H480" fill="none" stroke="#9fbf8f" stroke-width="8"/>'
    }
    WorldTrain { x: tr.gone; y: tr.height - 14 * tr.k; k: tr.k; engine: true; color: tr.color(tr.cfg.roof || "green", "#2f7a55") }
    WorldTrain { x: tr.gone + 110 * tr.k; y: tr.height - 14 * tr.k; k: tr.k; color: tr.color("yellow", "#e0a02a"); label: tr.knows && tr.knows.kind === "print" ? "bench" : tr.knows && tr.knows.items.length && tr.knows.items[0].job ? String(tr.knows.items[0].job.to).toLowerCase() : "" }
    WorldText { x: 4 * tr.k; width: tr.width - 8 * tr.k; y: 0; narrow: true; heavy: 600; size: 22 * tr.k; color: tr.color("ink", "#26332d"); text: tr.knows ? tr.knows.title + ": " + (tr.knows.value ? tr.knows.value + ", " : "") + tr.knows.line : "" }
}
