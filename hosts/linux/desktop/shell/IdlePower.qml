// When Desktop Mode isn't used for a while (Hearth Settings › Power): the screen goes off (hearth-screen-power: wlopm
// under labwc, KWin's own DPMS under KWin), then the device
// goes to sleep. Apps that keep the screen on (a video playing, a game: the idle-inhibit protocol) hold both off.
// So do logind's "block" inhibitors (systemd-inhibit, and Hearth Player while it plays: "idle" keeps the screen on,
// "sleep" keeps the device awake); they're checked when the timer runs out, and again every minute while idle.
// Any key, click, touch or controller input turns the screen back on. Loaded by shell.qml (so a Quickshell
// without IdleMonitor only loses this).
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.UPower

Scope {
    id: root
    // 1.14: on battery the "On battery" times (Settings › Power › Plugged in, battery and lid), when you set them; -1
    // there means the same as plugged in. Only read here, never written.
    readonly property bool onBattery: !!UPower.onBattery
    // the lock screen staying on (Settings › Look › Lock screen; RiseLock.qml): only plugged in, and only while it's locked
    readonly property bool stays: Settings.lockStayOn && DeskState.locked && Rise.on && !onBattery
    readonly property int offMinutes: stays ? 0 : onBattery && Settings.screenOffBattery >= 0 ? Settings.screenOffBattery : Settings.screenOffMinutes
    readonly property int sleepMins: onBattery && Settings.sleepBattery >= 0 ? Settings.sleepBattery : Settings.sleepMinutes
    property bool hasWlopm: false
    property bool screenIsOff: false
    onScreenIsOffChanged: DeskState.screenOff = screenIsOff
    Process {
        running: true
        command: ["sh", Quickshell.shellDir + "/hearth-screen-power", "check"]
        onExited: code => root.hasWlopm = code === 0
    }

    function screenOff() { root.screenIsOff = true; Quickshell.execDetached(["sh", Quickshell.shellDir + "/hearth-screen-power", "off"]); }
    function sleepNow() {
        // The screen comes back on first, so it isn't dark after waking.
        if (root.screenIsOff) { root.screenIsOff = false; Quickshell.execDetached(["sh", Quickshell.shellDir + "/hearth-screen-power", "on"]); }
        Buttons.sleep("idle timer (Settings › Power)");
    }

    // ---- Hearth Player block (logind inhibitors): what's blocked right now, then do what's still allowed.
    property bool wantScreenOff: false
    property bool wantSleep: false
    Process {
        id: inhibitCheck
        command: ["busctl", "get-property", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "BlockInhibited"]
        stdout: StdioCollector {
            onStreamFinished: {
                const what = (text.match(/"([^"]*)"/) || ["", ""])[1].split(":");
                if (root.wantScreenOff && screenIdle.isIdle && what.indexOf("idle") < 0) { root.wantScreenOff = false; root.screenOff(); }
                if (root.wantSleep && sleepIdle.isIdle && what.indexOf("idle") < 0 && what.indexOf("sleep") < 0) { root.wantSleep = false; root.sleepNow(); }
            }
        }
    }
    function check() { if (!inhibitCheck.running) inhibitCheck.running = true; }
    Timer {
        interval: 60000
        repeat: true
        running: root.wantScreenOff || root.wantSleep
        onTriggered: root.check()
    }
    // ---- end of Hearth Player block

    IdleMonitor {
        id: screenIdle
        enabled: root.hasWlopm && root.offMinutes > 0
        timeout: Math.max(1, root.offMinutes) * 60
        respectInhibitors: true
        onIsIdleChanged: {
            if (isIdle) { root.wantScreenOff = true; root.check(); }
            else { root.wantScreenOff = false; if (root.screenIsOff) { root.screenIsOff = false; Quickshell.execDetached(["sh", Quickshell.shellDir + "/hearth-screen-power", "on"]); } }
        }
    }
    IdleMonitor {
        id: sleepIdle
        enabled: root.sleepMins > 0
        timeout: Math.max(1, root.sleepMins) * 60
        respectInhibitors: true
        onIsIdleChanged: {
            if (isIdle) { root.wantSleep = true; root.check(); }
            else root.wantSleep = false;
        }
    }
    // 1.14 (the owner's laptop: the shell drew the moving wallpaper all night): after 3 minutes without input the moving
    // wallpaper holds still (DeskState.idle); any input brings it back. Nothing else changes.
    // 1.16 (the rest fixes, docs/LABWC-FEDORA.md): after 30 seconds, not 3 minutes.
    IdleMonitor {
        timeout: 30
        respectInhibitors: false
        onIsIdleChanged: DeskState.idle = isIdle
    }
    // Scheduled tasks you set to run "When the PC is idle" (Task Manager › + New task, 1.12): after 10 minutes idle,
    // once per idle stretch (games and videos that keep the screen on count as busy).
    IdleMonitor {
        timeout: 600
        respectInhibitors: true
        onIsIdleChanged: if (isIdle) Quickshell.execDetached(["python3", Quickshell.shellDir + "/hearth-tasks", "task-trigger", "idle"])
    }
    // A setting changed while the screen was off: make sure it's on.
    Connections {
        target: Settings
        function onScreenOffBatteryChanged() { if (root.screenIsOff) { root.screenIsOff = false; Quickshell.execDetached(["sh", Quickshell.shellDir + "/hearth-screen-power", "on"]); } }
        function onScreenOffMinutesChanged() { if (root.screenIsOff) { root.screenIsOff = false; Quickshell.execDetached(["sh", Quickshell.shellDir + "/hearth-screen-power", "on"]); } }
    }
}
