// A filled piece in the new Hearth look or the Android style: a button, a chip, a card (RiseIcon.qml's kinds). Hearth's
// has the fire's three colors and a lit top edge; the Android style's is one flat color.
import QtQuick

Rectangle {
    id: f
    property string kind: "k"            // on | q | t | k
    property bool over: false            // the pointer is on it
    readonly property color base: kind === "on" ? Rise.p : kind === "q" ? Rise.pc : kind === "t" ? (Rise.android ? Rise.tc : Rise.mix(Rise.k, Rise.p, 0.17)) : Rise.a(Rise.k, Rise.light ? 0.72 : 0.46)
    color: over ? Rise.a(Rise.mix(base, Rise.tx, 0.1), Math.max(base.a, 0.6)) : base
    gradient: Rise.android || over || kind === "k" || kind === "t" ? null : kind === "on" ? fire : raised
    border.width: Rise.android ? 0 : kind === "t" ? 1.5 : kind === "k" ? 1 : 0
    border.color: kind === "t" ? Rise.a(Rise.p, 0.6) : Rise.a(Rise.tx, 0.07)
    Gradient { id: fire; GradientStop { position: 0; color: Rise.f1 } GradientStop { position: 0.45; color: Rise.p } GradientStop { position: 1; color: Rise.mix(Rise.p, Rise.f3, 0.7) } }
    Gradient { id: raised; GradientStop { position: 0; color: Rise.mix(Rise.pc, Rise.tx, 0.04) } GradientStop { position: 1; color: Rise.mix(Rise.k, Rise.pc, 0.72) } }
    Rectangle {   // the lit top edge
        visible: !Rise.android && (f.kind === "on" || f.kind === "q")
        x: Math.min(f.radius, f.width / 2) * 0.8; width: f.width - 2 * x; y: 1; height: 1.2
        color: f.kind === "on" ? Qt.rgba(1, 1, 1, 0.55) : Qt.rgba(1, 0.925, 0.84, 0.24)
    }
}
