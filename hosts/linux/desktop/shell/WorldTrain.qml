// One engine or car of a train (the model railroad), standing on its wheels at 0, 0 with its nose to the left.
import QtQuick

Item {
    id: wt
    property string color: "#c4402c"
    property bool engine: false
    property string label: ""
    property real k: 1
    WorldArt {
        visible: wt.engine
        x: -66 * wt.k; y: -74 * wt.k; width: 126 * wt.k; height: 80 * wt.k
        ox: -96; oy: -74; vw: 126; vh: 80
        body: !wt.engine ? "" : '<rect x="-84" y="-46" width="108" height="30" rx="6" fill="' + wt.color + '"/><rect x="-20" y="-72" width="46" height="56" rx="4" fill="' + wt.color + '"/><rect x="-13" y="-65" width="32" height="20" rx="3" fill="#cfe4e6"/><rect x="-72" y="-64" width="14" height="20" rx="2" fill="#26332d"/><rect x="-92" y="-18" width="122" height="8" fill="#26332d"/>'
            + [-72, -44, -16, 12].map(x => '<circle cx="' + x + '" cy="-6" r="11" fill="#26332d"/><circle cx="' + x + '" cy="-6" r="4" fill="#b9ab86"/>').join("") + '<circle cx="-86" cy="-36" r="6" fill="#ffe9a6"/>'
    }
    WorldArt {
        visible: !wt.engine
        x: -50 * wt.k; y: -54 * wt.k; width: 100 * wt.k; height: 58 * wt.k
        ox: -50; oy: -54; vw: 100; vh: 58
        body: wt.engine ? "" : '<rect x="-46" y="-52" width="92" height="38" rx="3" fill="' + wt.color + '"/><rect x="-50" y="-16" width="100" height="6" fill="#26332d"/><circle cx="-28" cy="-6" r="9" fill="#26332d"/><circle cx="28" cy="-6" r="9" fill="#26332d"/>'
    }
    WorldText { visible: !wt.engine; x: -43 * wt.k; width: 86 * wt.k; horizontalAlignment: Text.AlignHCenter; y: Math.round(-46 * wt.k); narrow: true; heavy: 600; size: 20 * wt.k; color: "#fff8e4"; text: wt.label }
}
