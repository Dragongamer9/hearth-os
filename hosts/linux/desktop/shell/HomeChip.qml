// A home-server page's chip: ok (green), warn (amber), n (grey) or a (orange), as on the boards. Draw-only.
import QtQuick

Rectangle {
    id: c
    property real k: 1
    property string text: ""
    property string tone: "ok"
    property real size: 16
    visible: text !== ""
    implicitWidth: t.implicitWidth + 24 * k
    implicitHeight: t.implicitHeight + 8 * k
    radius: 6 * k
    color: tone === "warn" ? HomeLook.warnBg : tone === "n" ? HomeLook.neutralBg : tone === "a" ? HomeLook.accentBg : HomeLook.okBg
    Text {
        id: t
        anchors.centerIn: parent
        text: c.text
        color: c.tone === "warn" ? HomeLook.warn : c.tone === "n" ? HomeLook.muted : c.tone === "a" ? HomeLook.accent : HomeLook.ok
        font.family: Theme.font; font.pixelSize: c.size * c.k
    }
}
