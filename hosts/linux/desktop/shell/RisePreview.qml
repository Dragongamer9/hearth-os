// The real desktop in Look's pages: your wallpaper, the bar as it is now, and what it rises into, all drawn from the same
// settings as the real ones, so it changes as you change them. Nothing in it can be pressed.
import QtQuick
import QtQuick.Shapes
import Quickshell
import "rise.js" as R

Item {
    id: pv
    property bool dash: true
    clip: true
    readonly property real k: width / 1920
    readonly property int bh: Settings.riseHeight >= 56 && Settings.riseHeight <= 110 ? Settings.riseHeight : 88
    readonly property bool floats: Settings.riseCorners === ""
    Rectangle { anchors.fill: parent; color: Rise.k }
    Item {
        width: 1920; height: pv.height / pv.k; transformOrigin: Item.TopLeft; scale: pv.k
        Image { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1080; source: Theme.wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + Theme.wall.slice(8) + ".jpg") : Theme.wall.startsWith("/") ? "file://" + Theme.wall : ""; sourceSize.width: 1280; fillMode: Image.PreserveAspectCrop; asynchronous: true }
        Item {
            id: scene
            anchors.bottom: parent.bottom; width: 1920; height: 1080
            readonly property real by: 1080 - pv.bh - (pv.floats ? 22 : 0)
            readonly property real up: pv.dash ? 410 : 0
            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath { strokeWidth: -1; fillColor: Rise.a(Rise.s, Settings.reduceSeeThrough ? 1 : 0.9)
                    PathSvg { path: R.outline(1920, pv.floats ? 30 : 0, scene.by, pv.bh, 440, 1480, scene.up, Rise.r(46), false, Settings.riseCorners, Rise.pill(100) / 50) } }
                ShapePath { strokeWidth: Rise.android ? -1 : 4; strokeColor: Rise.p; fillColor: "transparent"
                    PathSvg { path: R.outline(1920, pv.floats ? 30 : 0, scene.by, pv.bh, 440, 1480, scene.up, Rise.r(46), true, Settings.riseCorners, Rise.pill(100) / 50) } }
            }
            Item {
                visible: pv.dash
                x: 470; y: scene.by - scene.up + 30; width: 980; height: 356
                Item { width: 300; height: 356; RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" } RiseClock { anchors.centerIn: parent; size: Rise.android ? 188 : 172 } }
                RiseSlider { x: 316; width: 664; implicitHeight: 56; icon: "vol"; value: 0.62; enabled: false }
                RiseSlider { x: 316; y: 74; width: 664; implicitHeight: 56; icon: "sun"; value: 0.8; enabled: false }
                Repeater { model: [["CPU", "cpu", 15], ["Memory", "drive", 41], ["Drive", "folder", 77]]; delegate: RiseMeter { required property var modelData; required property int index; x: 316 + index * 225; y: 152; width: 214; height: 204; label: modelData[0]; icon: modelData[1]; value: modelData[2]; second: index === 2; enabled: false } }
            }
            Item {
                x: pv.floats ? 30 : 0; y: scene.by; width: 1920 - 2 * x; height: pv.bh
                Row { x: 16; anchors.verticalCenter: parent.verticalCenter; spacing: 10; scale: pv.bh / 88; transformOrigin: Item.Left
                    Image { visible: !Rise.android; width: 66; height: 66; source: AppIcons.fromIcon("hearth"); sourceSize: Qt.size(132, 132) }
                    RiseIcon { visible: Rise.android; tile: "on"; size: 66; petals: 9 }
                    Repeater { model: Rise.barHas.indexOf("apps") >= 0 ? ["hearth-files", "hearth-browser", "hearth-gamestore", "hearth-settings", "hearth-notes", "hearth-player"] : []; delegate: Image { required property string modelData; anchors.verticalCenter: parent.verticalCenter; width: 54; height: 54; source: AppIcons.fromIcon(modelData); sourceSize: Qt.size(108, 108) } } }
                Item { anchors.centerIn: parent; width: 330; height: 66; scale: pv.bh / 88
                    RiseFill { anchors.fill: parent; radius: Rise.pill(66); kind: "k" }
                    Row { anchors.centerIn: parent; spacing: 16
                        RiseText { visible: Rise.barHas.indexOf("clock") >= 0; text: Qt.formatTime(new Date(), "h:mm AP").replace(/ .*/, ""); face: "digits"; font.pixelSize: 35; color: Rise.android ? Rise.tx : Rise.p }
                        RiseText { anchors.verticalCenter: parent.verticalCenter; text: Qt.formatDate(new Date(), "dddd"); font.weight: Font.Bold } } }
                Row { anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } spacing: 9; scale: pv.bh / 88; transformOrigin: Item.Right
                    RiseButton { size: 60; icon: "pad"; text: "Game Mode"; pixels: 16; enabled: false }
                    RiseButton { size: 60; kind: "k"; icon: "wifi"; enabled: false }
                    RiseIcon { anchors.verticalCenter: parent.verticalCenter; tile: "on"; size: 52; petals: 9; name: "bell" } }
            }
        }
    }
    // its round corners: the window's own color laid over them
    Shape { anchors.fill: parent; preferredRendererType: Shape.CurveRenderer
        ShapePath { strokeWidth: -1; fillColor: Rise.s; fillRule: ShapePath.OddEvenFill
            PathSvg { path: { const w = pv.width, h = pv.height, r = Rise.r(34), a = " A" + r + " " + r + " 0 0 1 "; return "M-1 -1 H" + (w + 1) + " V" + (h + 1) + " H-1 Z M" + r + " 0 H" + (w - r) + a + w + " " + r + " V" + (h - r) + a + (w - r) + " " + h + " H" + r + a + "0 " + (h - r) + " V" + r + a + r + " 0 Z"; } } } }
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
}
