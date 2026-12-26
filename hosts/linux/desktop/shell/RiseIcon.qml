// One of Hearth's icons in exactly the color given, on its tile when it has one (the new Hearth look and the Android
// style). tile: "" none | "on" the main color | "q" a raised piece | "t" the second color | "k" a card's.
// shape: "round" | "arch" (the look's own: Hearth's arch, the Android style's scallop) | "pill"
import QtQuick
import QtQuick.Shapes
import "icon-data.js" as IconData
import "rise.js" as R

Item {
    id: ri
    property string name: ""
    property real size: 52
    property real glyph: 0.48
    property string tile: ""
    property string shape: "arch"
    property int petals: 8
    property color ink: tile === "on" ? Rise.op : tile === "t" ? (Rise.android ? Rise.tx : Rise.t) : Rise.tx
    implicitWidth: size
    implicitHeight: size
    readonly property bool rounded: tile !== "" && (shape !== "arch")
    RiseFill { anchors.fill: parent; visible: ri.rounded; kind: ri.tile; radius: height / 2 }
    Shape {
        anchors.fill: parent
        visible: ri.tile !== "" && !ri.rounded
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: ri.tile === "t" && !Rise.android ? 1.5 : -1
            strokeColor: ri.tile === "t" && !Rise.android ? Rise.a(Rise.p, 0.6) : "transparent"
            fillColor: ri.tile === "on" ? Rise.p : ri.tile === "q" ? Rise.pc : ri.tile === "t" ? (Rise.android ? Rise.tc : Rise.mix(Rise.k, Rise.p, 0.17)) : Rise.k
            fillGradient: Rise.android || ri.tile === "t" || ri.tile === "k" ? null : ri.tile === "on" ? fire : raised
            PathSvg { path: Rise.android ? R.scallop(ri.width, ri.height, ri.petals, 0.075) : R.arch(ri.width, ri.height) }
        }
    }
    LinearGradient { id: fire; x1: 0; y1: 0; x2: 0; y2: ri.height
        GradientStop { position: 0; color: Rise.f1 } GradientStop { position: 0.45; color: Rise.p } GradientStop { position: 1; color: Rise.mix(Rise.p, Rise.f3, 0.7) } }
    LinearGradient { id: raised; x1: 0; y1: 0; x2: 0; y2: ri.height
        GradientStop { position: 0; color: Rise.pc } GradientStop { position: 1; color: Rise.mix(Rise.k, Rise.pc, 0.72) } }
    Image {
        anchors.centerIn: parent
        width: Math.round(ri.tile === "" ? ri.size : ri.size * ri.glyph); height: width
        sourceSize: Qt.size(width * 2, height * 2)
        readonly property string hex: { const t = x => ("0" + Math.round(x * 255).toString(16)).slice(-2); return "#" + t(ri.ink.r) + t(ri.ink.g) + t(ri.ink.b); }
        source: ri.name !== "" && IconData.icons[ri.name] ? "data:image/svg+xml;utf8," + encodeURIComponent(IconData.icons[ri.name].split("{c}").join(hex)) : ""
        smooth: true
    }
}
