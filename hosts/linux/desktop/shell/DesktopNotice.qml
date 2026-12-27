// Why Desktop Mode started the way it did, shown once a few seconds after Mantel starts (1.14): 1.13's KDE Plasma or
// GNOME choice was retired (the owner, Nov 16: a choice that changes must tell the person), or KWin didn't start and
// Mantel opened on labwc (nimbus-session's safe start; twice in a row: "Use KWin again" turns it back on), or (2.0 preview)
// Firehold (Hearth's own compositor) didn't start and Mantel opened on KWin (twice: "Turn Firehold back on"), or the
// first time on Firehold, how to get out (Ctrl+Alt+Backspace), or that you left it with that key, or the lock screen is
// off (kwin-lock), or some of your own KDE settings aren't used under KWin (kwin-mine: Hearth's fixed keys,
// hearth-your-desktop's LOCKED), or Firebox (the compositor Mantel runs on) couldn't run and Mantel opened on stock
// labwc, the safe fallback (Try Firebox again: `hearth-your-desktop firebox retry`, which writes no setting; missing:
// Get the Session update), or it stopped once and started again (restarted). Earlier:
// hearth-your-desktop's LOCKED). The session leaves the
// notice (nimbus-session's desk_notice); `hearth-your-desktop notice` hands it over once and marks it as shown, and
// Settings › System › Your desktop keeps showing the last one. Controller: Up/Down and A; B closes it.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

PanelWindow {
    id: root
    property var settingsApp: null
    property bool shown: false
    property var notice: ({})
    property int sel: 0
    readonly property string helper: decodeURIComponent(Qt.resolvedUrl("hearth-your-desktop").toString().replace(/^file:\/\//, ""))
    readonly property var items: (notice.what === "kwin" && notice.kind === "twice"
            ? [{ icon: "check", label: "Use KWin again", sub: "From the next time Desktop Mode starts", cmd: "kwin" },
               { icon: "close", label: "Stay on labwc", sub: "Settings › System › Your desktop changes it any time", cmd: "" }]
            : notice.what === "firehold" && notice.kind === "twice"
            ? [{ icon: "check", label: "Turn Firehold back on", sub: "Always, from the next time Desktop Mode starts", cmd: "firehold" },
               { icon: "close", label: "Stay on the normal desktop", sub: "Settings › System › Your desktop changes it any time", cmd: "" }]
            : notice.what === "firebox" && ["failed", "twice", "crashed", "gpu", "software"].indexOf(notice.kind) >= 0
            ? [{ icon: "restart", label: "Try Firebox again", sub: "The next time Desktop Mode starts. Your settings aren't changed", cmd: "firebox-retry" },
               { icon: "close", label: "Stay on labwc for now", sub: "Settings › Hearth › Firebox tries it again any time", cmd: "" }]
            : notice.what === "firebox" && notice.kind === "missing"
            ? [{ icon: "store", label: "Get the Session update", sub: "Firebox comes with it, in the Hearth Store", cmd: "firebox-get" },
               { icon: "close", label: "Stay on labwc for now", sub: "Mantel works the same, without the blur behind windows", cmd: "" }]
            : notice.what === "signin"
            ? [{ icon: "store", label: "Try the Store session again", sub: "From the next sign-in; Hearth falls back to the built-in one again if it closes twice", cmd: "signin-retry" },
               { icon: "check", label: "Keep the built-in session", sub: "Desktop Mode and Game Mode work the same", cmd: "" }]
            : notice.what === "firehold" && notice.kind === "intro"
            ? [{ icon: "check", label: "Got it", sub: "Ctrl+Alt+Backspace: back to the normal desktop", cmd: "" }]
            : [{ icon: "check", label: "Got it", sub: notice.what === "kwin" ? "Mantel works the same on labwc"
                   : notice.what === "firebox" ? "Mantel is back on Firebox"
                   : notice.what === "firehold" ? "Mantel works the same on KWin"
                   : notice.what === "kwin-lock" ? "The screen won't lock until it's fixed"
                   : notice.what === "kwin-mine" ? "Your own KDE files aren't changed" : "Mantel is your desktop", cmd: "" }])
        .concat(notice.what === "signin" ? [] : [notice.what === "firebox"
            ? { icon: "desktops", label: "Open Firebox in Settings", sub: "Settings › Hearth › Firebox: what Mantel is on, and why", cmd: "settings-firebox" }
            : { icon: "desktops", label: "Open Your desktop in Settings", sub: "Settings › System › Your desktop", cmd: "settings" }])
    function pick(i) {
        shown = false;
        const c = items[i] ? items[i].cmd : "";
        if (c === "settings" && settingsApp) settingsApp.open("display");
        else if (c === "settings-firebox" && settingsApp) settingsApp.open("firebox");
        else if (c === "firebox-retry") Quickshell.execDetached(["python3", helper, "firebox", "retry"]);
        else if (c === "firebox-get") Quickshell.execDetached(["hearth-store-app", "--app", "part-hearth-session"]);
        else if (c === "signin-retry") Quickshell.execDetached(["sh", "-c", 'rm -f "${XDG_STATE_HOME:-$HOME/.local/state}/hearth/signin-crash"']);
        else if (c === "kwin") Quickshell.execDetached(["python3", helper, "wm", "kwin"]);
        else if (c === "firehold") Quickshell.execDetached(["python3", helper, "wm", "firehold"]);
        again.restart();   // the next one waiting, if there is one (KDE retired and KWin didn't start can both be)
    }
    Timer { id: again; interval: 800; onTriggered: check.running = true }
    Process {
        id: check
        command: ["python3", root.helper, "notice"]
        stdout: StdioCollector { onStreamFinished: {
            let n = {}; try { n = JSON.parse(text.trim() || "{}"); } catch (e) {}
            if (n && n.title) { root.notice = n; root.sel = 0; root.shown = true; }
        } }
    }
    // After SteamFallback's check (1.5 s), so two cards never ask at the same moment, and after "How do you want your desktop?"
    // (SettingsNav.firstStartDue): asking for the notice marks it as shown.
    property bool asked: false
    Timer { interval: 4000; running: !root.asked && !SettingsNav.firstStartDue; onTriggered: { root.asked = true; check.running = true; } }

    visible: ScreenBack.here && shown
    color: "transparent"
    anchors { top: true; bottom: true; left: true; right: true }
    exclusiveZone: -1
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "hearth-desktop-notice"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    Rectangle { anchors.fill: parent; color: Qt.rgba(0, 0, 0, 0.5) }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(parent.width - 80, 620)
        height: col.implicitHeight + 56
        radius: 24
        color: Theme.glass
        border.color: Theme.line
        focus: root.shown
        Keys.onPressed: e => {
            if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab) root.sel = (root.sel + 1) % root.items.length;
            else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) root.sel = (root.sel + root.items.length - 1) % root.items.length;
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) root.pick(root.sel);
            else if (e.key === Qt.Key_Escape) root.shown = false;
            else return;
            e.accepted = true;
        }
        ColumnLayout {
            id: col
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 28 }
            spacing: 10
            ColumnLayout {
                spacing: 4
                Layout.bottomMargin: 6
                Text { text: root.notice.title || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 26; font.weight: Font.DemiBold }
                Text { Layout.fillWidth: true; text: root.notice.sub || ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap }
            }
            Repeater {
                model: root.items
                delegate: Rectangle {
                    id: it
                    required property var modelData
                    required property int index
                    readonly property bool lit: root.sel === index
                    Layout.fillWidth: true
                    implicitHeight: 64
                    radius: 14
                    color: lit ? Theme.accent : area.containsMouse ? Theme.panel3 : Theme.panel2
                    RowLayout {
                        anchors { fill: parent; leftMargin: 18; rightMargin: 18 }
                        spacing: 14
                        Icon { name: it.modelData.icon; size: 22; color: it.lit ? Theme.accentInk : Theme.text }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: it.modelData.label; color: it.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                            Text { Layout.fillWidth: true; text: it.modelData.sub; color: it.lit ? Theme.accentInk : Theme.muted; font.family: Theme.font; font.pixelSize: 12; elide: Text.ElideRight }
                        }
                    }
                    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; onEntered: root.sel = it.index; onClicked: root.pick(it.index) }
                }
            }
        }
    }
}
