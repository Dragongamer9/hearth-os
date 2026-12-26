pragma Singleton

// The new Hearth look and the Android style (rise.js; docs/mockups/checklists/mantel-rise.md, android-style.md): which
// one is on, its colors, its type and its shapes, for the bar (RiseBar.qml), the dashboard and everything else drawn
// in them. Nothing here is saved: the colors are worked out from the wallpaper on show each time it changes.
import QtQuick
import Quickshell
import "rise.js" as R

Singleton {
    id: rise
    readonly property bool on: R.IDS.indexOf(Settings.theme) >= 0
    readonly property bool android: Settings.theme === "android"
    readonly property string style: android ? "android" : "rise"
    // The colors: "Colors and wallpaper" switched with the theme means from your wallpaper (or an accent you pick);
    // left out, your look's own accent, so your colors stay yours.
    readonly property bool ownColors: Settings.look === "_rise" || Settings.look === "_android"
    property string found: ""            // the wallpaper's main color (RiseBar.qml's WallAccent)
    property string foundFor: ""         // …and the wallpaper it was read from
    property string wall: ""             // the wallpaper on show (RiseBar.qml: WallShow's)
    property string lookAccent: ""       // the look's accent (Theme.qml), used when the look isn't one of these
    readonly property bool light: Settings.sunset ? sunsetLight : Settings.mode === "light"
    property bool sunsetLight: false     // (Theme.qml says, it knows the hours)
    readonly property bool follows: !/^#[0-9a-fA-F]{6}$/.test(Settings.accent || "")
    readonly property var c: R.colors(style, ownColors ? wall : "/", foundFor === wall ? found : "", ownColors ? Settings.accent : lookAccent, light)
    readonly property color p: c.p
    readonly property color op: c.op
    readonly property color pc: c.pc
    readonly property color s: c.s
    readonly property color k: c.k
    readonly property color t: c.t
    readonly property color tc: c.tc
    readonly property color tx: c.tx
    readonly property color dim: c.dim
    readonly property color f1: c.f1
    readonly property color f3: c.f3
    function a(col, o) { return Qt.rgba(col.r, col.g, col.b, o); }
    function mix(x, y, o) { return Qt.rgba(x.r + (y.r - x.r) * o, x.g + (y.g - x.g) * o, x.b + (y.b - x.b) * o, 1); }

    // ---- type (tools/make-theme-fonts.py): loaded only when one of these looks is on
    readonly property url fonts: Qt.resolvedUrl("../fonts/")
    readonly property var files: !on ? [] : android ? ["HearthSoft-Regular", "HearthSoft-Medium", "HearthSoft-SemiBold", "HearthSoft-Bold", "HearthSoftWide-Bold", "HearthSoftDigits-Bold", "HearthSoftDayA-Bold", "HearthSoftDayB-Bold", "HearthSoftDayC-Bold", "HearthSoftDayD-Bold"]
        : ["HearthSans-Regular", "HearthSans-Medium", "HearthSans-SemiBold", "HearthSans-Bold", "HearthWide-Bold", "HearthDigits-Bold"]
    Instantiator { model: rise.files; delegate: FontLoader { required property string modelData; source: rise.fonts + modelData + ".ttf" } }
    readonly property string sans: android ? "Hearth Soft" : "Hearth Sans"
    readonly property string wide: android ? "Hearth Soft Wide" : "Hearth Wide"          // a page's or a card's name
    readonly property string digits: android ? "Hearth Soft Digits" : "Hearth Digits"    // big numbers

    // ---- your choices (Settings › Personalization › Look; missing = as drawn)
    readonly property string opens: ["press", "key"].indexOf(Settings.riseOpens) >= 0 ? Settings.riseOpens : "point"
    readonly property var swellOff: Array.isArray(Settings.swellOff) ? Settings.swellOff : []

    // ---- the timer that's running, wherever it was started: { endsAt, left, running, add(ms), toggle(), stop() }
    property var timer: null
}
