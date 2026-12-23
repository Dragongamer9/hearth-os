// An icon and its name (the glass years' desktop). cfg.art: a picture in the world's own folder; else the block's icon.
import QtQuick

ShapeBase {
    id: ic
    property url folder: ""                            // the world's folder (BlockShape.qml)
    readonly property bool art: !!cfg.art && String(folder) !== ""
    Image {
        visible: ic.art
        x: ic.width / 2 - width / 2; y: 45 * ic.k - height / 2; width: 86.4 * ic.k; height: width
        source: ic.art ? ic.folder + "/" + ic.cfg.art : ""
        sourceSize: Qt.size(Math.ceil(width * 2), Math.ceil(height * 2)); smooth: true
    }
    AppIcon { visible: !ic.art && !!ic.knows && !!ic.knows.entry; x: ic.width / 2 - width / 2; y: 12 * ic.k; size: 66 * ic.k; icon: ic.knows && ic.knows.entry ? ic.knows.icon : ""; appId: ic.knows && ic.knows.entry ? ic.knows.entry.id : "" }
    Icon { visible: !ic.art && (!ic.knows || !ic.knows.entry); x: ic.width / 2 - width / 2; y: 16 * ic.k; size: 56 * ic.k; name: ic.knows ? ic.knows.icon : ""; color: "#ffffff" }
    WorldText { width: parent.width; horizontalAlignment: Text.AlignHCenter; base: 110 * ic.k + 1; size: 22 * ic.k; color: "#90000000"; text: nm.text; x: 1 }
    WorldText { id: nm; width: parent.width; horizontalAlignment: Text.AlignHCenter; base: 110 * ic.k; size: 22 * ic.k; color: "#ffffff"; text: ic.knows ? ic.knows.title : "" }
    Rectangle {   // something waits
        visible: !!ic.knows && ic.knows.state === "wait" && ic.knows.value !== ""
        x: ic.width / 2 + 20 * ic.k; y: 4 * ic.k; height: 28 * ic.k; width: Math.max(height, n.implicitWidth + 14 * ic.k); radius: height / 2; color: "#c4543c"
        WorldText { id: n; anchors.centerIn: parent; heavy: 700; size: 18 * ic.k; color: "#ffffff"; text: ic.knows ? ic.knows.value : "" }
    }
}
