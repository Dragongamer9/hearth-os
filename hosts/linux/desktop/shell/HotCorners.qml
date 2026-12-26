// The corners of the screen (Settings › Desktop and dock › Corners of the screen, in the Mac theme's page): push the pointer into one and
// it shows every window, opens a quick note, shows the desktop, locks the screen or opens the app menu. One tiny window for each corner
// that does something, none for the others; nothing runs until the pointer is there, and never in a full-screen game.
import QtQuick
import Quickshell
import Quickshell.Wayland

Scope {
    id: hc
    required property ShellScreen screen
    readonly property var does: Settings.hotCorners && typeof Settings.hotCorners === "object" ? Settings.hotCorners : ({})
    function go(what) {
        const call = a => Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call"].concat(a));
        if (what === "windows") call(["overview", "toggle"]);
        else if (what === "menu") call(["launcher", "toggle"]);
        else if (what === "lock") call(["lock", "lock"]);
        else if (what === "desktop" && DeskState.mainBar && DeskState.mainBar.toggleShowDesktop) DeskState.mainBar.toggleShowDesktop();
        else if (what === "note") Quickshell.execDetached(["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-notes-app >/dev/null || exec notify-send -a Hearth \"No notes app here\" \"Get Hearth Notes in the Hearth Store, and this corner opens a quick note.\"; exec hearth-notes-app --page today"]);
    }
    Variants {
        model: ["tl", "tr", "bl", "br"].filter(c => ["windows", "note", "desktop", "lock", "menu"].indexOf(hc.does[c]) >= 0)
        delegate: PanelWindow {
            id: w
            required property string modelData
            screen: hc.screen
            visible: !DeskState.gameFront
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "hearth-corner"
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            implicitWidth: 2; implicitHeight: 2
            anchors { top: w.modelData[0] === "t"; bottom: w.modelData[0] === "b"; left: w.modelData[1] === "l"; right: w.modelData[1] === "r" }
            // (it goes once each time the pointer comes in, after a moment, so a flick past it does nothing)
            Timer { id: rest; interval: 180; onTriggered: hc.go(hc.does[w.modelData]) }
            MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.NoButton; onEntered: rest.restart(); onExited: rest.stop() }
        }
    }
}
