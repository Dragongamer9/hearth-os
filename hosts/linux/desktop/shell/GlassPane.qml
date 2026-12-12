// Liquid Glass (the owner, Dec 12, 2026: "that's what we want to recreate, is liquid glass"; "every part and every
// app"): the one glass material every Glass surface in Mantel uses (Frame.qml's "frost" kind loads this file).
//
// What it draws, back to front, all plain items (it looks the same drawn by the graphics card or the processor):
//   - the real wallpaper behind the surface, 1:1 and sharp, lined up with the wallpaper itself (a bar or a dock that
//     isn't the whole screen passes windowAt / screenSize); its colour comes from what's behind it;
//   - the lens: near the rim the wallpaper is drawn a little magnified in two thin bands (the outer one more), so the
//     thick glass edge bends what's behind it, with a hair of colour split at the very rim;
//   - a very light veil (4-10 %) that keeps words readable: darker over bright wallpaper in dark mode, lighter in
//     light mode; app windows ("body") get a more solid one, because labwc can't show the windows behind them;
//   - the specular rim: a bright thin highlight along the top-left of the rounded border, a fainter one bottom-right,
//     and a soft glow just inside.
// Nothing here animates: it draws again only when its size, place, the wallpaper or the look changes, so it costs
// nothing at rest (red flag 19). Solid (Theme.glassOff) draws none of it; Frame.qml paints a plain fill instead.
import QtQuick
import QtQuick.Window

Item {
    id: gp
    property real rad: 18
    property point windowAt: Qt.point(0, 0)   // where the window is on its screen (a bar, a dock)
    property size screenSize: Qt.size(0, 0)   // its screen, when the window isn't the whole screen
    property bool solid: false                // a big panel (the menu, quick settings): a little more veil
    property bool body: false                 // an app window's body: mostly solid (labwc can't see behind windows)
    clip: true

    readonly property bool gpu: GraphicsInfo.api !== GraphicsInfo.Software && GraphicsInfo.api !== GraphicsInfo.Unknown
    // On the graphics card: the real thing, one shader pass (shaders/glass.frag): smooth refraction at the rim, a
    // light blur, adaptive contrast and the specular rim. If the shader can't load (or drawing is on the processor)
    // the plain-item glass below draws instead, by itself.
    readonly property bool useShader: gpu && fx.status !== ShaderEffect.Error && picture !== ""
    // The plain glass on the graphics card is cut to its round corners; drawn by the processor it is held inside them.
    readonly property var corners: gpu && !useShader ? Qt.createComponent("GlassMask.qml") : null
    layer.enabled: !!corners && corners.status === Component.Ready
    layer.effect: corners

    // Where this surface is in its window (and so on the screen), looked at again when it moves or changes size.
    property point at: Qt.point(0, 0)
    function place() { const p = gp.mapToItem(null, 0, 0); if (p.x !== at.x || p.y !== at.y) at = Qt.point(p.x, p.y); }
    onWidthChanged: Qt.callLater(place)
    onHeightChanged: Qt.callLater(place)
    onXChanged: Qt.callLater(place)
    onYChanged: Qt.callLater(place)
    Component.onCompleted: Qt.callLater(place)
    // A panel that slides in moves its parent, not itself: a few checks just after it's shown catch that, then
    // nothing runs at rest (red flag 19); no repaint unless the place really changed.
    property int checks: 0
    // (its window opening counts too: quick settings and the menu are windows that open and close)
    readonly property bool shownNow: visible && (gp.Window.window ? gp.Window.window.visible : true)
    onShownNowChanged: if (shownNow) { checks = 0; settle.restart(); }
    Timer { id: settle; interval: 150; repeat: true; running: gp.shownNow && gp.checks < 8; onTriggered: { gp.checks++; gp.place(); if (gp.useShader && gp.checks % 3 === 0) backTex.scheduleUpdate(); } }

    readonly property real sw: screenSize.width > 0 ? screenSize.width : (gp.Window.window ? gp.Window.window.width : 1920)
    readonly property real sh: screenSize.height > 0 ? screenSize.height : (gp.Window.window ? gp.Window.window.height : 1080)
    readonly property real ox: -at.x - windowAt.x   // the wallpaper's top-left, in this surface's coordinates
    readonly property real oy: -at.y - windowAt.y

    readonly property string wall: Theme.wall
    readonly property string scene: wall.startsWith("anim:") ? wall.slice(5) : ""
    // The wallpaper as a picture: a file, a built-in one, or a moving one's still picture. The moving ones drawn in
    // QML (Scene.qml) are drawn once, behind the middle only.
    readonly property string picture: wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + wall.slice(8) + ".jpg")
        : wall.startsWith("/") ? "file://" + wall.split("/").map(encodeURIComponent).join("/")
        : ["lava", "aurora", "tide", "ridges", "motes"].indexOf(scene) >= 0 ? Qt.resolvedUrl("images/wall-" + scene + ".jpg") : ""

    // The wallpaper at `zoom` around this surface's middle (the lens), seen through a window at (bx, by, bw, bh).
    component Band: Item {
        id: band
        property real zoom: 1
        property bool drawScene: false
        clip: true
        Item {
            x: gp.ox - band.x - sceneBox.x; y: gp.oy - band.y - sceneBox.y
            width: gp.sw; height: gp.sh
            transform: Scale {
                origin.x: gp.width / 2 - gp.ox; origin.y: gp.height / 2 - gp.oy
                xScale: band.zoom; yScale: band.zoom
            }
            Rectangle { anchors.fill: parent; color: Theme.bg }
            Loader {
                anchors.fill: parent
                active: band.drawScene && ["neon", "zen", "glass", "synth"].indexOf(gp.scene) >= 0
                source: "Scene.qml"
                onLoaded: item.name = Qt.binding(() => gp.scene)
            }
            Image {
                anchors.fill: parent
                visible: status === Image.Ready
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: true
                sourceSize.width: 1920
                source: gp.picture
            }
        }
    }

    readonly property real lensW: Math.max(0, Math.min(20, Math.min(width, height) / 4))
    readonly property bool lens: lensW >= 6 && picture !== ""

    // ---- the shader: the backdrop (the wallpaper around this surface, `margin` past every side), drawn once into a
    // texture and again only when the place, the size, the wallpaper or the look changes (nothing at rest)
    readonly property real margin: 48
    Item {
        id: backdrop
        x: -gp.margin; y: -gp.margin
        width: gp.width + 2 * gp.margin; height: gp.height + 2 * gp.margin
        clip: true
        visible: false
        Rectangle { anchors.fill: parent; color: Theme.bg }
        Item {
            x: gp.ox + gp.margin; y: gp.oy + gp.margin
            width: gp.sw; height: gp.sh
            Loader {
                anchors.fill: parent
                active: gp.useShader && ["neon", "zen", "glass", "synth"].indexOf(gp.scene) >= 0
                source: "Scene.qml"
                onLoaded: item.name = Qt.binding(() => gp.scene)
            }
            Image {
                id: backImg
                anchors.fill: parent
                visible: status === Image.Ready
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: true
                sourceSize.width: 1920
                source: gp.useShader ? gp.picture : ""
                // (and once more a moment later: a window that isn't on screen yet drops the first one)
                onStatusChanged: if (status === Image.Ready) { backTex.scheduleUpdate(); gp.checks = 0; settle.restart(); }
            }
        }
    }
    ShaderEffectSource {
        id: backTex
        sourceItem: gp.useShader ? backdrop : null
        hideSource: true
        live: false
        smooth: true
    }
    readonly property string backKey: gp.ox + "," + gp.oy + "/" + width + "x" + height + "/" + picture + "/" + Theme.dark + "/" + Theme.bg
    onBackKeyChanged: if (useShader) backTex.scheduleUpdate()
    ShaderEffect {
        id: fx
        anchors.fill: parent
        visible: gp.useShader
        property variant src: backTex
        property size size: Qt.size(width, height)
        property real margin: gp.margin
        property real rad: Math.min(gp.rad, width / 2, height / 2)
        property real edge: Math.min(28, Math.min(width, height) / 3)
        property real strength: Math.min(18, Math.min(width, height) / 6)
        property real blur: gp.body ? 4 : 2.5
        property real dark: Theme.dark ? 1 : 0
        // a very light veil (4-10 %): the board's clear glass; "How clear the glass is" moves it; a window's body is
        // mostly solid (labwc can't show what's behind a window)
        readonly property real clearness: Settings.panelGlass === "" ? Math.max(0, Math.min(100, Settings.glassClear)) : Settings.panelGlass === "clear" ? 80 : Settings.panelGlass === "frosted" ? 15 : 50
        property real veil: gp.body ? 0.62 : (gp.solid ? 0.08 : 0.05) + (50 - clearness) / 50 * 0.06
        property real tint: Settings.glassTint ? 1 : 0
        property color accent: Theme.accent
        fragmentShader: "shaders/glass.frag.qsb"
        onStatusChanged: if (status === ShaderEffect.Error) console.warn("Mantel: Liquid Glass's shader couldn't load; the plain glass draws instead: " + log)
    }

    // The wallpaper parts sit in here: on the processor held inside the round corners (no square corner past the rim)
    Item {
        id: sceneBox
        visible: !gp.useShader
        anchors.fill: parent
        anchors.margins: gp.gpu ? 0 : Math.ceil(Math.min(gp.rad, gp.width / 2, gp.height / 2) * 0.3)
        clip: true
    // the middle: sharp, 1:1
    Band { x: -sceneBox.x; y: -sceneBox.y; width: gp.width; height: gp.height; drawScene: true }
    // the lens: two thin bands along each edge, the outer one magnified more (top, bottom, left, right)
    Repeater {
        model: gp.lens ? 8 : 0
        delegate: Band {
            required property int index
            readonly property int side: index % 4                 // 0 top, 1 bottom, 2 left, 3 right
            readonly property bool outer: index >= 4
            readonly property real t: outer ? gp.lensW * 0.4 : gp.lensW
            zoom: outer ? 1.07 : 1.03
            x: (side === 3 ? gp.width - t : 0) - sceneBox.x
            y: (side === 1 ? gp.height - t : 0) - sceneBox.y
            width: side < 2 ? gp.width : t
            height: side < 2 ? t : gp.height
        }
    }
    }
    // a hair of colour split at the very rim (warm one side, cool the other), the cheap way
    Rectangle {
        visible: gp.lens && !gp.useShader
        anchors.fill: parent; anchors.margins: 1.5
        radius: Math.max(0, gp.rad - 1.5)
        color: "transparent"
        border.width: 1
        border.color: Qt.rgba(1, 0.55, 0.75, 0.16)
    }

    // the veil: very light, so the wallpaper reads through; more for a big panel; mostly solid for an app's body
    Rectangle {
        visible: !gp.useShader   // (the shader draws its own)
        anchors.fill: parent
        radius: gp.rad
        readonly property real clear: Settings.panelGlass === "" ? Math.max(0, Math.min(100, Settings.glassClear)) : Settings.panelGlass === "clear" ? 80 : Settings.panelGlass === "frosted" ? 15 : 50
        readonly property real base: gp.body ? 0.62 : (gp.solid ? 0.12 : 0.07) + (50 - clear) / 50 * 0.08
        color: Settings.glassTint ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, base * 0.9)
            : Theme.dark ? Qt.rgba(0.06, 0.06, 0.09, base) : Qt.rgba(1, 1, 1, base + 0.1)
    }
    // the soft glow inside the rim, brighter at the top
    Rectangle {
        visible: !gp.useShader
        anchors.fill: parent; anchors.margins: 1
        radius: Math.max(0, gp.rad - 1)
        color: "transparent"
        border.width: 6
        border.color: Qt.rgba(1, 1, 1, Theme.dark ? 0.05 : 0.12)
    }
    // the specular rim: bright along the top-left, fainter bottom-right
    Canvas {
        anchors.fill: parent
        readonly property string key: width + "x" + height + "/" + gp.rad + "/" + Theme.dark
        onKeyChanged: requestPaint()
        visible: !gp.useShader
        onVisibleChanged: if (visible) requestPaint()
        onPaint: {
            const c = getContext("2d"), w = width, h = height;
            c.reset();
            if (w <= 4 || h <= 4) return;
            const r = Math.max(0, Math.min(gp.rad, w / 2, h / 2) - 0.75), o = 0.75;
            c.beginPath();
            c.moveTo(o + r, o); c.lineTo(w - o - r, o); c.arcTo(w - o, o, w - o, o + r, r);
            c.lineTo(w - o, h - o - r); c.arcTo(w - o, h - o, w - o - r, h - o, r);
            c.lineTo(o + r, h - o); c.arcTo(o, h - o, o, h - o - r, r);
            c.lineTo(o, o + r); c.arcTo(o, o, o + r, o, r); c.closePath();
            const g = c.createLinearGradient(0, 0, w, h);
            g.addColorStop(0, "rgba(255,255,255,0.95)");
            g.addColorStop(Math.min(0.35, 60 / Math.max(w, h)), "rgba(255,255,255,0.45)");
            g.addColorStop(0.5, "rgba(255,255,255,0.12)");
            g.addColorStop(0.85, "rgba(255,255,255,0.22)");
            g.addColorStop(1, "rgba(255,255,255,0.55)");
            c.lineWidth = 1.4;
            c.strokeStyle = g;
            c.stroke();
        }
    }
}
