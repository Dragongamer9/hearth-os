// An island's background in the look's own style (Mantel 2026; theme/palettes.json "frame"): plain (rounded,
// translucent), chamfer (Gaming's cut corners with a neon edge), neon (Synthwave's glowing edge), wood (Cabin's
// grain) or frost (Glass: Liquid Glass, GlassPane.qml). Scanlines on top for looks
// that have them. Used by the islands, the dock and the big panels. Nothing here takes clicks.
import QtQuick

Item {
    id: f
    property real rad: Theme.r(18)
    property bool lit: false               // what it opens is open: an accent edge
    property bool flat: false              // part of a full-width bar (draws nothing of its own)
    property bool solid: false             // a big panel (Quick settings, the launcher): a little less see-through
    property bool body: false              // an app window's body (Liquid Glass: mostly solid, labwc can't see behind it)
    // On Firebox: its window asks Firebox to blur the windows behind this glass (FireboxBlur.qml), so the glass shows
    // them instead of the wallpaper. Only for windows that ask: anywhere else the glass keeps its own wallpaper.
    property bool firebox: false
    // Where this frame's window is on its screen, and the screen's size (a bar or dock that isn't the whole screen):
    // the frost lines its copy of the wallpaper up with the real one. Unset: the window is the screen.
    property point windowAt: Qt.point(0, 0)
    property size screenSize: Qt.size(0, 0)
    readonly property string kind: flat ? "none" : Theme.frame
    readonly property color edge: lit ? Theme.accent : Theme.line
    readonly property color fill: solid ? Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, Math.max(Theme.glassAlpha, 0.9)) : Theme.glass

    // A soft shadow under every glass surface (board: "The glass itself"). It only draws; it takes no clicks.
    Repeater {
        model: f.kind === "frost" && !f.flat ? 4 : 0
        delegate: Rectangle {   // (soft: wider and fainter each step, so no hard edge shows)
            required property int index
            z: -2
            anchors.fill: parent
            anchors.topMargin: 2 + index * 2
            anchors.bottomMargin: -(3 + index * 3)
            anchors.leftMargin: -(1 + index * 2)
            anchors.rightMargin: -(1 + index * 2)
            radius: f.rad + index * 2
            color: Qt.rgba(0, 0, 0, (Theme.dark ? 0.09 : 0.05) - index * 0.015)
        }
    }

    // plain, neon and the frost's milky fill
    Rectangle {
        anchors.fill: parent
        visible: f.kind === "plain" || f.kind === "neon"
        radius: f.rad
        color: f.fill
        border.width: f.kind === "neon" ? 1.5 : 1
        border.color: f.kind === "neon" ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, f.lit ? 1 : 0.8) : f.edge
    }
    Repeater {                             // neon: a soft glow outside the edge
        model: f.kind === "neon" ? 3 : 0
        delegate: Rectangle {
            required property int index
            anchors.fill: parent
            anchors.margins: -(index + 1) * 2
            radius: f.rad + (index + 1) * 2
            color: "transparent"
            border.width: 2
            border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22 - index * 0.06)
        }
    }

    // frost (the Glass look): Liquid Glass, GlassPane.qml (the wallpaper behind it sharp and lensed at the rim, a
    // very light veil, a specular rim). Solid draws a plain fill instead.
    Loader {
        id: frost
        anchors.fill: parent
        active: f.kind === "frost" && !Theme.glassOff      // Solid: nothing is drawn behind
        // Liquid Glass (the owner, Dec 12): the one glass material, GlassPane.qml
        source: "GlassPane.qml"
        onLoaded: { item.rad = Qt.binding(() => f.rad); item.windowAt = Qt.binding(() => f.windowAt); item.screenSize = Qt.binding(() => f.screenSize);
                    item.solid = Qt.binding(() => f.solid); item.body = Qt.binding(() => f.body);
                    item.firebox = Qt.binding(() => f.firebox); }
    }
    Rectangle {                            // Solid (board 8): a plain fill where the glass would be
        anchors.fill: parent
        visible: f.kind === "frost" && Theme.glassOff
        radius: f.rad
        color: Theme.panel
    }
    Canvas {                               // light on the rim
        id: rim
        anchors.fill: parent
        visible: f.kind === "frost" && (Theme.glassOff || f.lit)   // Liquid Glass draws its own rim; this one for Solid and "lit"
        readonly property string key: width + "x" + height + "/" + f.rad + "/" + f.lit + "/" + Theme.accent + "/" + Theme.dark + "/" + Theme.glassOff + "/" + Theme.line
        onKeyChanged: requestPaint()
        onVisibleChanged: if (visible) requestPaint()
        onPaint: {
            const c = getContext("2d"), w = width, h = height;
            c.reset();
            if (w <= 4 || h <= 4) return;
            const r = Math.max(0, Math.min(f.rad, w / 2, h / 2) - 0.75), o = 0.75;
            const path = () => {
                c.beginPath();
                c.moveTo(o + r, o); c.lineTo(w - o - r, o); c.arcTo(w - o, o, w - o, o + r, r);
                c.lineTo(w - o, h - o - r); c.arcTo(w - o, h - o, w - o - r, h - o, r);
                c.lineTo(o + r, h - o); c.arcTo(o, h - o, o, h - o - r, r);
                c.lineTo(o, o + r); c.arcTo(o, o, o + r, o, r); c.closePath();
            };
            path();
            c.lineWidth = 1.5;
            if (f.lit) c.strokeStyle = Theme.css(Theme.accent, 1);
            else {
                const g = c.createLinearGradient(0, 0, 0, h);
                if (Theme.glassOff) { c.strokeStyle = Theme.css(Theme.line, 1); c.stroke(); return; }
                g.addColorStop(0, "rgba(255,255,255," + (Theme.dark ? 0.78 : 1) + ")");
                g.addColorStop(Math.min(0.45, 14 / h), "rgba(255,255,255," + (Theme.dark ? 0.26 : 0.75) + ")");
                g.addColorStop(Math.max(0.55, 1 - 10 / h), "rgba(255,255,255," + (Theme.dark ? 0.14 : 0.6) + ")");
                g.addColorStop(1, "rgba(255,255,255," + (Theme.dark ? 0.34 : 0.85) + ")");
                c.strokeStyle = g;
            }
            c.stroke();
        }
    }

    // wood (Cabin)
    Rectangle {
        anchors.fill: parent
        visible: f.kind === "wood"
        radius: f.rad
        clip: true
        border.width: 1
        border.color: f.lit ? Theme.accent : (Theme.dark ? "#1a0f08" : "#8a6440")
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.dark ? "#4a2f1b" : "#d8b48a" }
            GradientStop { position: 0.55; color: Theme.dark ? "#3a2414" : "#c99f72" }
            GradientStop { position: 1; color: Theme.dark ? "#2b1a0e" : "#b98b5d" }
        }
        Repeater {
            model: Math.max(2, Math.floor(f.height / 7))
            delegate: Rectangle {
                required property int index
                x: (index * 37) % 23; y: 3 + index * 7
                width: f.width - x - (index * 17) % 31; height: 1
                radius: 1
                color: Theme.dark ? Qt.rgba(0, 0, 0, 0.22 + (index % 3) * 0.06) : Qt.rgba(0.35, 0.2, 0.08, 0.16 + (index % 3) * 0.05)
            }
        }
    }

    Rectangle {   // a big panel over wood: a darker wash so text and tiles stay easy to read
        anchors.fill: parent
        visible: f.kind === "wood" && f.solid
        radius: f.rad
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.62)
    }

    // chamfer (Gaming): cut corners and a neon edge
    Canvas {
        id: cham
        anchors.fill: parent
        visible: f.kind === "chamfer"
        readonly property string key: f.fill + "/" + f.edge + "/" + Theme.accent + "/" + width + "x" + height
        onKeyChanged: requestPaint()
        onVisibleChanged: if (visible) requestPaint()
        onPaint: {
            const c = getContext("2d"), w = width, h = height, k = Math.min(12, h / 4);
            c.reset();
            if (w <= 2 || h <= 2) return;
            c.beginPath();
            c.moveTo(k, 1); c.lineTo(w - 1, 1); c.lineTo(w - 1, h - k); c.lineTo(w - k, h - 1); c.lineTo(1, h - 1); c.lineTo(1, k); c.closePath();
            c.fillStyle = Theme.css(f.fill);
            c.fill();
            c.lineWidth = 1.5;
            c.strokeStyle = Theme.css(Theme.accent, f.lit ? 1 : 0.55);
            c.stroke();
        }
    }

    // Scanlines (Synthwave)
    Canvas {
        id: lines
        anchors.fill: parent
        visible: Theme.scanlines && f.kind !== "none"
        opacity: 0.5
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onVisibleChanged: if (visible) requestPaint()
        onPaint: {
            const c = getContext("2d");
            c.reset();
            c.fillStyle = "rgba(0,0,0,0.18)";
            for (let y = 2; y < height - 2; y += 3) c.fillRect(f.rad / 2, y, width - f.rad, 1);
        }
    }
}
