// Liquid Glass (the owner, Dec 12, 2026: "that's what we want to recreate, is liquid glass"; "every part and every
// app"; "it just needs to be glass"): the one glass material every Glass surface in Mantel uses (Frame.qml's
// "frost" kind loads this file). Every surface is ONE seamless rounded shape: no inner box, no bands, no frame.
//
// On the graphics card: one shader pass (shaders/glass.frag) over the real wallpaper behind the surface, lined up
// 1:1 (a bar or a dock that isn't the whole screen passes windowAt / screenSize): the backdrop bends smoothly toward
// the rim, a light blur, a uniform veil (4-10 %) that adapts to how bright the backdrop is, the specular rim on the
// outline itself, and the rounded shape, antialiased. Windows' bodies are mostly solid (labwc can't show what's
// behind a window). The backdrop is drawn into a texture once and again only when the place, size, wallpaper or
// look changes: nothing runs at rest (red flag 19).
// Without the shader (drawn by the processor, or it couldn't load): the same rounded shape, a clear uniform fill and
// the rim. Solid (Theme.glassOff) draws none of this; Frame.qml paints a plain fill instead.
import QtQuick
import QtQuick.Window
import Quickshell

Item {
    id: gp
    property real rad: 18
    property point windowAt: Qt.point(0, 0)   // where the window is on its screen (a bar, a dock)
    property size screenSize: Qt.size(0, 0)   // its screen, when the window isn't the whole screen
    property bool solid: false                // a big panel (the menu, quick settings): a little more veil
    property bool body: false                 // an app window's body: mostly solid (labwc can't see behind windows)
    // A preview (Settings › Personalization › Glass): the glass over this item instead of the wallpaper, with these
    // values instead of the saved ones (-1: the saved ones), so the page shows a change while the slider moves.
    property Item source: null
    // On Firebox, for glass whose window asks Firebox for the blur behind it (Frame.qml's firebox, FireboxBlur.qml)
    property bool firebox: false
    property real blurValue: -1
    property real clearValue: -1
    // Liquid merge: a second glass shape in this pane (x, y, width, height; width 0 = none) that flows into the first
    // like a droplet when they come close (a selected tab's glass sliding to the next tab, dock items, chips).
    // `shape` is the first one (the whole pane by default).
    property rect shape: Qt.rect(0, 0, width, height)
    property rect twin: Qt.rect(0, 0, 0, 0)
    property real twinRad: rad
    property real mergeAt: 18

    // Settings › Personalization › Glass › Blur, 0 (clear) – 100 (frosted), as pixels: 25 is about 2.5 px (Liquid
    // Glass's light blur), 50 about 7, 100 about 20
    readonly property real blurAmount: Math.max(0, Math.min(100, blurValue >= 0 ? blurValue : Settings.glassBlur))
    readonly property real clearAmount: Settings.panelGlass === "" || clearValue >= 0 ? Math.max(0, Math.min(100, clearValue >= 0 ? clearValue : Settings.glassClear))
        : Settings.panelGlass === "clear" ? 80 : Settings.panelGlass === "frosted" ? 15 : 50
    readonly property real blurPx: 20 * Math.pow(blurAmount / 100, 1.5)
    readonly property bool gpu: GraphicsInfo.api !== GraphicsInfo.Software && GraphicsInfo.api !== GraphicsInfo.Unknown
    // On the graphics card: the real thing, one shader pass (shaders/glass.frag): smooth refraction at the rim, a
    // light blur, adaptive contrast and the specular rim. If the shader can't load (or drawing is on the processor)
    // the plain-item glass below draws instead, by itself.
    readonly property bool useShader: gpu && fx.status !== ShaderEffect.Error && (through || source !== null || picture !== "")
    // On Firebox (Hearth's compositor) the real windows behind show through, blurred by Firebox: the window asks for
    // it (BackgroundEffect, FireboxBlur.qml) and this pass draws only the veil, the rim and the glow on top. Under
    // stock labwc the backdrop is the wallpaper, drawn here.
    readonly property bool through: DeskState.firebox && firebox && source === null

    // Where this surface is in its window (and so on the screen), looked at again when it moves or changes size.
    property point at: Qt.point(0, 0)
    function place() {
        const p = gp.mapToItem(null, 0, 0);
        if (p.x !== at.x || p.y !== at.y) at = Qt.point(p.x, p.y);
        if (source) { const q = gp.mapToItem(source, 0, 0); if (q.x !== srcAt.x || q.y !== srcAt.y) srcAt = Qt.point(q.x, q.y); }
    }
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
    onShownNowChanged: if (shownNow) { checks = 0; settle.restart(); refresh(); }
    Timer { id: settle; interval: 150; repeat: true; running: gp.shownNow && gp.checks < 8; onTriggered: { gp.checks++; gp.place(); } }

    readonly property real sw: screenSize.width > 0 ? screenSize.width : (gp.Window.window ? gp.Window.window.width : 1920)
    readonly property real sh: screenSize.height > 0 ? screenSize.height : (gp.Window.window ? gp.Window.window.height : 1080)
    readonly property real ox: -at.x - windowAt.x   // the wallpaper's top-left, in this surface's coordinates
    readonly property real oy: -at.y - windowAt.y

    // The same picture the desktop shows on this screen (Wallpaper.qml: the screen's own, the slideshow, the picture of
    // the day, the light/dark pair, the activity's, then yours), live; never another stored one (the owner, Dec 12: the
    // glass showed a picture that wasn't his wallpaper)
    readonly property string screenName: gp.Window.window && gp.Window.window.screen ? gp.Window.window.screen.name : ""
    readonly property string wall: LiveWall.still(screenName) || WallShow.forScreen(screenName)   // (a live wallpaper's still picture)
    readonly property string scene: wall.startsWith("anim:") ? wall.slice(5) : ""
    // The wallpaper as a picture: a file, a built-in one, or a moving one's still picture (the moving ones drawn in
    // QML, Scene.qml, are drawn into the backdrop once).
    // An app window's body (Files) never draws a copy of the wallpaper: it can't know where on the screen the window
    // is, so the copy never lined up (the owner, Dec 12: "the moon inside the window doesn't line up with the real
    // one"). On Firebox it's the real windows behind (through); on stock labwc a mostly solid veil.
    readonly property string picture: body && !through ? "" : wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + wall.slice(8) + ".jpg")
        : wall.startsWith("/") ? "file://" + wall.split("/").map(encodeURIComponent).join("/")
        : ["lava", "aurora", "tide", "ridges", "motes"].indexOf(scene) >= 0 ? Qt.resolvedUrl("images/wall-" + scene + ".jpg") : ""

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
                asynchronous: false   // (the wallpaper is in the image cache already: no wait, no empty first backdrop)
                cache: true
                sourceSize.width: 1920
                source: gp.useShader && !gp.through && gp.source === null ? gp.picture : ""
                // (and once more a moment later: a window that isn't on screen yet drops the first one)
                onStatusChanged: {
                    if (status === Image.Ready) { gp.refresh(); gp.checks = 0; settle.restart(); }
                    if (Quickshell.env("HEARTH_CHECKS")) console.info("glass: backdrop " + status + " " + source + " at " + gp.ox + "," + gp.oy + " screen " + gp.sw + "x" + gp.sh + " size " + gp.width + "x" + gp.height);
                }
            }
        }
    }
    ShaderEffectSource {
        id: backTex
        sourceItem: !gp.useShader ? null : gp.source ? gp.source : backdrop
        // a preview's own backdrop: the part of its item around the glass, `margin` past every side
        sourceRect: gp.source ? Qt.rect(gp.srcAt.x - gp.margin, gp.srcAt.y - gp.margin, gp.width + 2 * gp.margin, gp.height + 2 * gp.margin) : Qt.rect(0, 0, 0, 0)
        hideSource: gp.source === null
        // live only for a moment after something changes (so a window that wasn't on screen yet still gets it),
        // then still: nothing is drawn again at rest (red flag 19)
        live: gp.refreshing
        smooth: true
        mipmap: true   // smaller copies for a wide blur (the shader reads them, Settings › Personalization › Glass › Blur)
    }
    property point srcAt: Qt.point(0, 0)   // where a preview's glass is on its item (place() keeps it up to date)
    readonly property string backKey: gp.srcAt.x + "," + gp.srcAt.y + "/" + gp.ox + "," + gp.oy + "/" + width + "x" + height + "/" + picture + "/" + Theme.dark + "/" + Theme.bg
    onBackKeyChanged: if (useShader) refresh()
    property bool refreshing: false
    function refresh() { refreshing = true; stillAgain.restart(); }
    Timer { id: stillAgain; interval: 1500; onTriggered: gp.refreshing = false }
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
        // Settings › Personalization › Glass › Blur: 0 (clear) to 100 (frosted), live; a window's body a little more
        property real blur: gp.blurPx + (gp.body ? 1.5 : 0)
        property real dark: Theme.dark ? 1 : 0
        // a very light veil (4-10 %): the board's clear glass; "How clear the glass is" moves it; a window's body is
        // mostly solid (labwc can't show what's behind a window)
        readonly property real clearness: gp.clearAmount
        property real veil: gp.body ? 0.62 : (gp.solid ? 0.08 : 0.05) + (50 - clearness) / 50 * 0.06
        property real tint: Settings.glassTint ? 1 : 0
        property real through: gp.through ? 1 : 0
        property point light: Qt.point(Math.cos(gp.lightAngle), Math.sin(gp.lightAngle))
        property rect shapeA: gp.shape
        property rect shapeB: gp.twin
        property real radB: Math.min(gp.twinRad, gp.twin.width / 2, gp.twin.height / 2)
        property real merge: gp.mergeAt
        property color accent: Theme.accent
        fragmentShader: "shaders/glass.frag.qsb"
        onStatusChanged: if (status === ShaderEffect.Error) console.warn("Mantel: Liquid Glass's shader couldn't load; the plain glass draws instead: " + log)
    }

    // ---- moving light (Liquid Glass): the rim's highlight comes from the top-left at rest, turns toward the pointer
    // over the glass and toward what the controller just moved to, then drifts back. Only while something moves
    // (red flag 19); Reduce motion keeps it still.
    readonly property real restAngle: Math.atan2(-1, -1)
    property real lightAngle: restAngle
    Behavior on lightAngle { enabled: !Theme.still; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
    function lightToward(x, y) {
        if (Theme.still) return;
        const a = Math.atan2(y - height / 2, x - width / 2);
        // the short way round
        let d = a - lightAngle;
        while (d > Math.PI) d -= 2 * Math.PI;
        while (d < -Math.PI) d += 2 * Math.PI;
        lightAngle = lightAngle + d;
    }
    HoverHandler {
        id: hov
        enabled: gp.useShader && !Theme.still
        onPointChanged: if (hovered) gp.lightToward(point.position.x, point.position.y)
        onHoveredChanged: if (!hovered) gp.lightAngle = gp.restAngle
    }
    readonly property Item focusNow: gp.Window.activeFocusItem
    onFocusNowChanged: {
        if (!focusNow || Theme.still || SettingsNav.input !== "pad") return;
        let it = focusNow, inside = false;
        while (it) { if (it === gp.parent) { inside = true; break; } it = it.parent; }
        if (!inside) return;
        const c = focusNow.mapToItem(gp, focusNow.width / 2, focusNow.height / 2);
        gp.lightToward(c.x, c.y);
        lightBack.restart();
    }
    Timer { id: lightBack; interval: 900; onTriggered: if (!hov.hovered) gp.lightAngle = gp.restAngle }

    // ---- the plain glass: ONE rounded shape, a clear uniform fill (the rim is drawn below, on its outline)
    Rectangle {
        anchors.fill: parent
        visible: !gp.useShader
        radius: gp.rad
        readonly property real clear: gp.clearAmount
        // (no blur without the graphics card: more blur makes it frostier instead)
        readonly property real base: gp.body ? 0.82 : (gp.solid ? 0.30 : 0.22) + (50 - clear) / 50 * 0.12 + gp.blurAmount / 100 * 0.15
        color: Settings.glassTint ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, base)
            : Theme.dark ? Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, base + 0.18) : Qt.rgba(1, 1, 1, base + 0.3)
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
