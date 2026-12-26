// One color of the set, in the look's own shape.
import QtQuick
import QtQuick.Shapes
import "rise.js" as R

Shape {
    id: sw
    property color tint: Rise.p
    property int size: 32
    width: size; height: size; implicitWidth: size; implicitHeight: size
    preferredRendererType: Shape.CurveRenderer
    ShapePath { strokeWidth: 1; strokeColor: Rise.a(Rise.tx, 0.15); fillColor: sw.tint; PathSvg { path: Rise.android ? R.scallop(sw.size, sw.size, 8, 0.08) : R.arch(sw.size, sw.size) } }
}
