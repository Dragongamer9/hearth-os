// A station (the model railroad): its name and one line on the wall, the roof in its color, and a signal that shows how
// it's going: green, yellow while something runs, red when something waits for you, dark when it's off or can't be told.
import QtQuick
import "block-shapes.js" as S

ShapeBase {
    id: st
    readonly property color ink: color("ink", "#26332d")
    readonly property string roof: color(cfg.roof || "red", "#c4402c")
    readonly property string lamp: !knows ? "#5d6660" : knows.state === "ok" ? color("green", "#2f7a55") : knows.state === "busy" ? color("yellow", "#e0a02a") : knows.state === "wait" ? color("red", "#c4402c") : "#5d6660"
    WorldArt {
        anchors.fill: parent
        ox: -131; oy: -92; vw: 262; vh: 101
        body: '<rect x="-92" y="-62" width="184" height="62" rx="3" fill="' + st.color("cream", "#efe4c8") + '" stroke="' + st.ink + '" stroke-width="2"/><path d="M-108 -60 L-84 -91 H84 L108 -60z" fill="' + st.roof + '" stroke="' + st.ink + '" stroke-width="2"/>'
            + '<rect x="-112" y="0" width="224" height="9" rx="2" fill="#8b7a57"/><rect x="118" y="-58" width="5" height="66" fill="' + st.ink + '"/><circle cx="120" cy="-60" r="9" fill="' + st.lamp + '" stroke="' + st.ink + '" stroke-width="3"/>'
    }
    WorldText { x: 44 * st.k; width: 174 * st.k; horizontalAlignment: Text.AlignHCenter; base: 63 * st.k; narrow: true; heavy: 700; size: 27 * st.k; color: st.ink; text: st.knows ? st.knows.title : "" }
    WorldText { x: 44 * st.k; width: 174 * st.k; horizontalAlignment: Text.AlignHCenter; base: 83 * st.k; narrow: true; size: 18 * st.k; color: st.color("soft", "#5a5136"); text: st.knows ? st.knows.said : "" }
}
