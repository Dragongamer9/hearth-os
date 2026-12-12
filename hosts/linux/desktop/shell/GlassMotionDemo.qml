// Liquid Glass's motion held still, for CI's pictures and checks only (loaded when HEARTH_CHECKS is set): the orb
// growing into the menu, a press, two shapes merging and the moving light, each at a moment you pick, so key frames
// can be pictured side by side. `quickshell ipc call glassdemo morph 0.5`, `press 1`, `merge 40`, `light 45`, `hide`.
// Also times frames while the real morph runs (`glassdemo run`): `glassdemo frames` answers the frame times.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

PanelWindow {
    id: demo
    property string what: ""
    property real at: 0
    visible: what !== ""
    color: "transparent"
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-glass-demo"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    // the orb (where the Hearth button is in Glass's top bar) growing into the menu
    readonly property rect orb: Qt.rect(width / 2 - 22, 14, 44, 44)
    Rectangle {   // the orb itself, under the glass
        visible: demo.what === "morph" || demo.what === "run"
        x: demo.orb.x; y: demo.orb.y; width: demo.orb.width; height: demo.orb.height; radius: width / 2
        color: Theme.accent; opacity: 0.85
    }
    GlassMorph {
        id: grow
        visible: demo.what === "morph" || demo.what === "run"
        x: (demo.width - width) / 2; y: 80; width: Math.min(680, demo.width - 80); height: Math.min(560, demo.height - 140)
        from: demo.orb; fromRad: 22; rad: 30; solid: true
        Text { anchors.centerIn: parent; text: "All apps"; color: Theme.text; font.family: Theme.font; font.pixelSize: 28; font.weight: Font.DemiBold }
    }
    // a press: a glass pill squished by GelPress
    GlassPane {
        id: pill
        visible: demo.what === "press"
        x: (demo.width - width) / 2; y: demo.height / 2 - 40; width: 260; height: 72; rad: 36
        transform: GelPress { item: pill; fixed: demo.what === "press" ? demo.at : -2 }
        Text { anchors.centerIn: parent; text: "Press"; color: Theme.text; font.family: Theme.font; font.pixelSize: 24 }
    }
    // liquid merge: two pieces of glass `at` pixels apart flowing together
    GlassPane {
        visible: demo.what === "merge"
        x: (demo.width - width) / 2; y: demo.height / 2 - 50; width: 120 + 120 + demo.at; height: 100; rad: 50
        shape: Qt.rect(0, 0, 120, 100)
        twin: Qt.rect(120 + demo.at, 0, 120, 100)
        twinRad: 50
        mergeAt: 28
    }
    // the moving light: the rim lit from `at` degrees
    GlassPane {
        visible: demo.what === "light"
        x: (demo.width - width) / 2; y: demo.height / 2 - 90; width: 360; height: 180; rad: 40
        lightAngle: demo.at * Math.PI / 180
    }

    // frame times while the morph runs for real (red flag 19: no lag on the Ally or the Legion Go)
    property var frames: []
    FrameAnimation {
        running: demo.what === "run" && grow.lin < 1
        onTriggered: demo.frames.push(frameTime * 1000)
    }

    IpcHandler {
        target: "glassdemo"
        function morph(p: real): void { demo.at = p; demo.what = "morph"; grow.progress = p; grow.fadeIn = 1; }
        function press(p: real): void { demo.at = p; demo.what = "press"; }
        function merge(d: real): void { demo.at = d; demo.what = "merge"; }
        function light(deg: real): void { demo.at = deg; demo.what = "light"; }
        function run(): void { demo.frames = []; demo.what = "run"; grow.progress = 0; grow.open(); }
        function frames(): string {
            const f = demo.frames.slice().sort((a, b) => a - b);
            if (!f.length) return "no frames";
            const avg = f.reduce((a, b) => a + b, 0) / f.length;
            return JSON.stringify({ frames: f.length, avgMs: Math.round(avg * 10) / 10, p95Ms: f[Math.floor(f.length * 0.95)] || f[f.length - 1], worstMs: f[f.length - 1] });
        }
        function hide(): void { demo.what = ""; }
    }
}
