// The volume bar that shows for a moment when the volume buttons are pressed (Desktop Mode); also the brightness
// keys' bar (`quickshell ipc ... call brightness up|down`, brightnessctl).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Io

PanelWindow {
    id: root
    property real volume: 0
    property bool muted: false
    property bool showing: false
    property bool bright: false          // showing the brightness, not the volume
    visible: ScreenBack.here && (showing || card.opacity > 0)
    color: "transparent"
    anchors { top: true }
    margins.top: 28
    implicitWidth: 360
    implicitHeight: 64
    exclusiveZone: 0
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-osd"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    mask: Region {}                      // clicks go through

    readonly property bool inBar: DeskState.riseBar !== null && Rise.swellOff.indexOf("volume") < 0   // the bar swells for it instead
    function show(v, m) { if (inBar) return; bright = false; volume = v; muted = m; showing = true; hide.restart(); }
    // Brightness, 0-100 (from brightnessctl after the change).
    function showBrightness(pct) { if (inBar) { DeskState.riseBar.brightnessSaid(pct / 100); return; } bright = true; volume = pct / 100; muted = false; showing = true; hide.restart(); }
    function brightness(up) { brightProc.command = ["brightnessctl", "-m", "-c", "backlight", "set", up ? "5%+" : "5%-"]; brightProc.running = true; }
    Process {
        id: brightProc
        stdout: StdioCollector {
            onStreamFinished: { const f = text.trim().split(","); if (f.length >= 4) root.showBrightness(parseInt(f[3])); }
        }
    }
    Timer { id: hide; interval: 1500; onTriggered: root.showing = false }
    Connections { target: Buttons; function onOsd(v, m) { root.show(v, m); } }

    Rectangle {
        id: card
        anchors.fill: parent
        radius: height / 2
        color: Theme.frame === "frost" && !Theme.glassOff ? "transparent" : Theme.glass
        border.color: Theme.frame === "frost" && !Theme.glassOff ? "transparent" : Theme.line
        opacity: root.showing ? 1 : 0
        // Liquid Glass: the shared material, lined up with the wallpaper (this window sits at the top middle)
        Loader {
            z: -1; anchors.fill: parent; active: Theme.frame === "frost" && !Theme.glassOff; source: "Frame.qml"
            onLoaded: {
                // Files' window: a binding, so Firebox stays the real windows behind and stock labwc keeps the lined-up wallpaper
                item.firebox = Qt.binding(() => DeskState.firebox);
                item.rad = Qt.binding(() => card.radius);
                item.windowAt = Qt.binding(() => root.screen ? Qt.point(Math.round((root.screen.width - root.width) / 2), root.margins.top) : Qt.point(0, 0));
                item.screenSize = Qt.binding(() => root.screen ? Qt.size(root.screen.width, root.screen.height) : Qt.size(0, 0));
            }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.quick } }
        RowLayout {
            anchors { fill: parent; leftMargin: 20; rightMargin: 22 }
            spacing: 14
            Icon { name: root.bright ? "sun" : root.muted || root.volume <= 0 ? "vol-mute" : "vol"; size: 22 }
            Item {
                Layout.fillWidth: true
                implicitHeight: 6
                Rectangle { anchors.fill: parent; radius: 3; color: Theme.panel3 }
                Rectangle {
                    height: parent.height; radius: 3
                    width: root.muted ? 0 : parent.width * Math.min(1, root.volume / (root.bright ? 1 : Buttons.maxVolume))
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: Theme.ember }
                        GradientStop { position: 1; color: root.volume > 1 && !root.bright ? Theme.danger : Theme.flame }
                    }
                }
                Rectangle {                  // where 100% is, when it can go past it
                    visible: Buttons.maxVolume > 1 && !root.bright
                    x: parent.width / Buttons.maxVolume - 1; y: -4
                    width: 2; height: parent.height + 8; radius: 1
                    color: Qt.rgba(1, 1, 1, 0.5)
                }
            }
            Text {
                Layout.preferredWidth: 52
                horizontalAlignment: Text.AlignRight
                text: root.muted ? "Muted" : Math.round(root.volume * 100) + "%"
                color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold
            }
        }
    }
    // This window is only the bar at the top, so the glass above lines its wallpaper up (windowAt). On Firebox the
    // real desktop behind the bar shows through, blurred.
    Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = root; item.glass = card; item.radius = Qt.binding(() => card.radius); item.on = Qt.binding(() => Theme.seeThrough && root.visible); } }
}
