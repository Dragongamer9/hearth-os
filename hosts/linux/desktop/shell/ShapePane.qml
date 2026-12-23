// A glass pane (the glass years): one big thing, a line, and a smaller line; the weather's has its sun or moon.
import QtQuick

ShapeBase {
    id: pn
    readonly property bool sky: !!knows && knows.kind === "weather"
    Rectangle { anchors.fill: parent; radius: 12 * pn.k; color: "#2b7ba0" }
    Rectangle { width: parent.width; height: parent.height / 2; radius: 12 * pn.k; color: "#ffffff"; opacity: 0.14 }
    Rectangle { visible: pn.sky && pn.knows.value !== ""; x: 206 * pn.k; y: 22 * pn.k; width: 60 * pn.k; height: width; radius: width / 2; color: pn.sky && pn.knows.f.night ? "#dfe9f2" : "#ffdf9b" }
    WorldText { x: 24 * pn.k; width: (pn.sky ? 176 : 252) * pn.k; base: 70 * pn.k; heavy: 600; size: 58 * pn.k; color: "#ffffff"; text: pn.knows ? pn.knows.value || "–" : "" }
    WorldText { x: 24 * pn.k; width: 252 * pn.k; base: 114 * pn.k; size: 24 * pn.k; color: "#ffffff"; text: pn.knows ? pn.knows.said : "" }
    WorldText { x: 24 * pn.k; width: 252 * pn.k; base: 146 * pn.k; size: 21 * pn.k; color: "#e2f2fa"; text: !pn.knows ? "" : pn.sky ? pn.knows.f.low || "" : pn.knows.title }
}
