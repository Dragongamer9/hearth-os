// How far along: Hearth's is the fire in a groove; the Android style's two pieces, or a wavy line for a song.
import QtQuick
import QtQuick.Shapes

Item {
    id: pg
    property real value: 0               // 0..1
    property bool second: false
    property bool song: false            // a song: a thin line with a glowing tip, or the wave
    readonly property real v: Math.max(0, Math.min(1, value))
    implicitHeight: song ? 20 : 10
    implicitWidth: 200
    readonly property real mid: height / 2
    Rectangle { visible: !pg.song && !Rise.android; anchors.fill: parent; radius: height / 2; color: Rise.a(Rise.k, 0.6) }
    Rectangle {
        visible: !pg.song; height: parent.height; radius: height / 2; width: Math.max(pg.v > 0 ? height : 0, (parent.width - (Rise.android ? 5 : 0)) * pg.v)
        color: pg.second ? Rise.t : Rise.p
        gradient: Rise.android ? null : fire
        Gradient { id: fire; orientation: Gradient.Horizontal; GradientStop { position: 0; color: Rise.f3 } GradientStop { position: 0.6; color: Rise.p } GradientStop { position: 1; color: Rise.f1 } }
    }
    Rectangle { visible: !pg.song && Rise.android; anchors.right: parent.right; height: parent.height; radius: height / 2; width: Math.max(0, (parent.width - 5) * (1 - pg.v)); color: Rise.a(Rise.p, 0.26) }
    // ---- a song
    Rectangle { visible: pg.song; x: Rise.android ? parent.width * pg.v + 8 : 0; y: pg.mid - 2; width: Math.max(0, parent.width - x); height: 4; radius: 2; color: Rise.android ? Rise.a(Rise.p, 0.3) : Rise.a(Rise.tx, 0.2) }
    Rectangle { visible: pg.song && !Rise.android; y: pg.mid - 2; height: 4; radius: 2; width: parent.width * pg.v
        gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: Rise.f3 } GradientStop { position: 0.6; color: Rise.p } GradientStop { position: 1; color: Rise.f1 } } }
    Rectangle { visible: pg.song && !Rise.android; x: parent.width * pg.v - 7; y: pg.mid - 7; width: 14; height: 14; radius: 7; color: Rise.f1; Rectangle { anchors.centerIn: parent; width: 6; height: 6; radius: 3; color: "white" } }
    Shape {
        visible: pg.song && Rise.android
        preferredRendererType: Shape.CurveRenderer
        ShapePath { strokeWidth: 4.5; strokeColor: Rise.p; fillColor: "transparent"; capStyle: ShapePath.RoundCap
            PathSvg { path: { let d = "M2 " + pg.mid; const n = Math.floor(pg.width * pg.v / 12); for (let i = 0; i < n; i++) d += " q6 " + (i % 2 ? 9 : -9) + " 12 0"; return d; } } }
    }
}
