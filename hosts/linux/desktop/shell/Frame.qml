// An island's background in the look's own style (Mantel 2026; theme/palettes.json "frame"): plain (rounded,
// translucent), chamfer (Gaming's cut corners with a neon edge), neon (Synthwave's glowing edge), wood (Cabin's
// grain) or frost (Glass: a blurred copy of the wallpaper under a milky fill, Frost.qml). Scanlines on top for looks
// that have them. Used by the islands, the dock and the big panels. Nothing here takes clicks.
import QtQuick

Item {
    id: f
    property real rad: Theme.r(18)
    property bool lit: false               // what it opens is open: an accent edge
    property bool flat: false              // part of a full-width bar (draws nothing of its own)
    property bool solid: false             // a big panel (Quick settings, the launcher): a little less see-through
    // Where this frame's window is on its screen, and the screen's size (a bar or dock that isn't the whole screen):
    // the frost lines its copy of the wallpaper up with the real one. Unset: the window is the screen.
    property point windowAt: Qt.point(0, 0)
    property size screenSize: Qt.size(0, 0)
    readonly property string kind: flat ? "none" : Theme.frame
    readonly property color edge: lit ? Theme.accent : Theme.line
    readonly property color fill: solid ? Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, Math.max(Theme.glassAlpha, 0.9)) : Theme.glass

    // A soft shadow under every glass surface (board: "The glass itself"). It only draws; it takes no clicks.
    Repeater {
        model: f.kind === "frost" && !f.flat ? 3 : 0
        delegate: Rectangle {
            required property int index
            z: -2
            anchors.fill: parent
            anchors.topMargin: 3 + index * 2
            anchors.bottomMargin: -(5 + index * 4)
            anchors.leftMargin: -(1 + index)
            anchors.rightMargin: -(1 + index)
            radius: f.rad + index
            color: Qt.rgba(0, 0, 0, (Theme.dark ? 0.28 : 0.16) - index * 0.06)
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

    // frost (Glass; the approved boards docs/mockups/mantel-glass, "The glass itself"): the wallpaper behind, blurred
    // (Frost.qml), a thin dark base so words stay readable, a clear tint that is brighter at the top, and light on
    // the rim: bright along the top edge, faint down the sides, a little back at the bottom. All of it is plain
    // rectangles and one small drawing made again only when the size changes, so it costs nothing at rest and looks
    // the same drawn by the processor.
    Loader {
        id: frost
        anchors.fill: parent
        // Drawn by the processor, the frost can't be cut to the round corners: it is held inside them instead, so
        // no square corner shows past the rim.
        anchors.margins: item && !item.gpu ? Math.ceil(Math.min(f.rad, f.width / 2, f.height / 2) * 0.3) : 0   // (the frame's size: its own made a binding loop)
        active: f.kind === "frost" && !Theme.glassOff      // Solid: nothing is drawn behind
        source: "Frost.qml"
        onLoaded: { item.rad = Qt.binding(() => f.rad); item.windowAt = Qt.binding(() => f.windowAt); item.screenSize = Qt.binding(() => f.screenSize); }
    }
    Rectangle {                            // a light wash only: the blurred wallpaper's own colours stay rich
        anchors.fill: parent
        visible: f.kind === "frost" && (Theme.dark || Theme.glassOff)
        radius: f.rad
        // Your Panel transparency still counts (Settings › Appearance): the look's own is the board's light wash.
        // The board's glass is light: the wallpaper's own pink, blue and purple come through with a white haze (Dec 12).
        readonly property real wash: Settings.panelGlass === "solid" ? 0.5 : Settings.panelGlass === "frosted" ? 0.3 : Settings.panelGlass === "clear" ? 0.02 : 0.04
        color: Theme.glassOff ? Theme.panel : Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, f.solid ? Math.max(0.12, wash) : wash)
    }
    Rectangle {                            // the tint, and the soft glow inside: brighter along the top
        anchors.fill: parent
        visible: f.kind === "frost" && !Theme.glassOff
        radius: f.rad
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.dark ? Qt.rgba(1, 1, 1, f.solid ? 0.36 : 0.34) : Qt.rgba(1, 1, 1, f.solid ? 0.86 : Math.min(0.8, Theme.glassAlpha + 0.1)) }
            GradientStop { position: 0.22; color: Theme.dark ? Qt.rgba(1, 1, 1, f.solid ? 0.2 : 0.18) : Qt.rgba(1, 1, 1, f.solid ? 0.74 : Math.max(0.3, Theme.glassAlpha - 0.2)) }
            GradientStop { position: 1; color: Theme.dark ? Qt.rgba(1, 1, 1, f.solid ? 0.16 : 0.13) : Qt.rgba(1, 1, 1, f.solid ? 0.8 : Theme.glassAlpha) }
        }
    }
    Canvas {                               // light on the rim
        id: rim
        anchors.fill: parent
        visible: f.kind === "frost"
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
