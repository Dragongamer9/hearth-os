// Glass's faux frost (Mantel 2026): labwc has no background blur for layer surfaces (no ext-background-effect-v1),
// so an island draws its own copy of the wallpaper, lined up with the real one, and blurs it: the copy is drawn
// small (a 24th of its size) and stretched back smoothly, which blurs it on any PC, graphics card or not, and costs
// next to nothing (Hearth's panel on KDE Plasma uses this same file). Over windows it is simply a translucent panel.
import QtQuick
import QtQuick.Window

Item {
    id: fr
    property real rad: 18
    clip: true
    readonly property bool gpu: GraphicsInfo.api !== GraphicsInfo.Software && GraphicsInfo.api !== GraphicsInfo.Unknown
    // On the graphics card the frost is cut to the island's round corners (FrostBlur.qml, QtQuick.Effects): the frost
    // (body) is drawn into a hidden picture and FrostBlur, BESIDE it, shows that picture through the round mask.
    // Never as the frost's own layer.effect: an item with a layer.effect in one of Mantel's windows is left pointing at
    // its window after Quickshell closes it (a scale change, the screen going off and on, the lid), and the next change
    // to it (place() below, every 1.5 s) crashed Mantel (SIGSEGV in QQuickItemPrivate::addToDirtyList; Dec 12, 2026,
    // issue 510: Glass restarting Mantel again and again on an Intel laptop; .github/workflows/mantel-glass-crash.yml).
    property bool cornersOn: false
    property point at: Qt.point(0, 0)
    property point windowAt: Qt.point(0, 0)   // where the window is on the screen (Frame.qml; a bar or a dock)
    property size screenSize: Qt.size(0, 0)   // the screen's size, when the window isn't the whole screen
    function place() { const p = fr.mapToItem(null, 0, 0); at = Qt.point(p.x, p.y); }
    onWidthChanged: Qt.callLater(place)
    onHeightChanged: Qt.callLater(place)
    Component.onCompleted: Qt.callLater(place)
    Timer { interval: 1500; running: fr.visible; repeat: true; onTriggered: fr.place() }

    // The same picture the desktop shows on this screen (Wallpaper.qml: the screen's own, the slideshow, the picture of
    // the day, the light/dark pair, the activity's, then yours), live; never another stored one (the owner, Dec 12: the
    // glass showed a picture that wasn't his wallpaper)
    readonly property string screenName: fr.Window.window && fr.Window.window.screen ? fr.Window.window.screen.name : ""
    readonly property string wall: LiveWall.still(screenName) || WallShow.forScreen(screenName)   // (a live wallpaper's still picture)
    readonly property string scene: wall.startsWith("anim:") ? wall.slice(5) : ""
    Item {
        id: body
        anchors.fill: parent
        layer.enabled: fr.cornersOn
        visible: !fr.cornersOn
        Item {
            id: copy
            x: -fr.at.x - fr.windowAt.x; y: -fr.at.y - fr.windowAt.y
            width: fr.screenSize.width > 0 ? fr.screenSize.width : fr.Window.window ? fr.Window.window.width : 1920
            height: fr.screenSize.height > 0 ? fr.screenSize.height : fr.Window.window ? fr.Window.window.height : 1080
            // The blur: drawn into a small picture, stretched back with smooth scaling.
            layer.enabled: true
            layer.smooth: true
            layer.textureSize: Qt.size(Math.max(8, Math.round(width / 24)), Math.max(4, Math.round(height / 24)))
            Rectangle { anchors.fill: parent; color: Theme.bg }
            Loader {
                anchors.fill: parent
                active: ["neon", "zen", "glass", "synth"].indexOf(fr.scene) >= 0
                source: "Scene.qml"
                onLoaded: item.name = Qt.binding(() => fr.scene)
            }
            Image {
                anchors.fill: parent
                visible: status === Image.Ready
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                sourceSize.width: 960
                source: fr.wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + fr.wall.slice(8) + ".jpg")
                    : fr.wall.startsWith("/") ? "file://" + fr.wall.split("/").map(encodeURIComponent).join("/")
                    : ["lava", "aurora", "tide", "ridges", "motes"].indexOf(fr.scene) >= 0 ? Qt.resolvedUrl("images/wall-" + fr.scene + ".jpg") : ""
            }
        }
    }
    // The round corners (only on the graphics card; if QtQuick.Effects can't load, the frost stays square)
    Loader {
        anchors.fill: parent
        active: fr.gpu
        source: "FrostBlur.qml"
        onLoaded: { item.source = body; fr.cornersOn = true; }
    }
}
