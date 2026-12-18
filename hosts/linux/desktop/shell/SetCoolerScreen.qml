// Hearth Settings › Hearth › Cooler screen (red flag 24: its own section; board 6 of docs/mockups/cooler-screen: "The
// same choices, findable by searching cooler"): Hearth Cooler Screen's settings, from its own file
// (~/.config/nimbus/cooler-screen.json), saved only through SettingsWriter (merged, atomic, a .bak: red flag 9). On and
// Off go through the app itself (hearth-cooler-screen-app --on / --off: it makes or removes its service and turns the
// cooler's screen on or off); the faces are in the app. Without the app (a Hearth Store app): Get it. What the screen
// shows is the service's own fresh word (red flag 18). Opening the page writes nothing. Same as cats/cooler.rs.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Cooler screen"
    readonly property string file: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/cooler-screen.json"
    readonly property string statusFile: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth/cooler-screen.json"
    property var c: ({})
    property var st: ({})
    property var have: null
    property bool busy: power.running
    property string said: ""
    readonly property bool unitF: (c.unit || "F") !== "C"
    function v(k, d) { return c[k] === undefined ? d : c[k]; }
    function deg(x) { return Math.round(unitF ? x * 9 / 5 + 32 : x); }
    function hour(h) { h = h % 24; return h === 0 ? "12 AM" : h === 12 ? "12 PM" : h < 12 ? h + " AM" : (h - 12) + " PM"; }
    function change(o) { const n = Object.assign({}, page.c); for (const k in o) n[k] = o[k]; page.c = n; writer.merge(o); }

    SettingsWriter { id: writer; path: page.file; history: true }
    FileView {
        id: confFile
        path: page.file
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { page.c = JSON.parse(text() || "{}"); } catch (e) { writer.repair(); } }
    }
    FileView {
        id: statusView
        path: page.statusFile
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { const s = JSON.parse(text() || "{}"); page.st = (Date.now() - (s.at || 0) <= 6000) ? s : ({}); } catch (e) { page.st = ({}); } }
    }
    Process {
        id: probe
        running: true
        command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-cooler-screen-app >/dev/null && echo yes || echo no"]
        stdout: StdioCollector { onStreamFinished: page.have = text.trim() === "yes" }
    }
    Process {
        id: power
        property bool want: false
        command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-cooler-screen-app " + (want ? "--on" : "--off")]
        stderr: StdioCollector { onStreamFinished: page.said = text.trim() }
        onExited: (code) => { if (code === 0) page.said = ""; confFile.reload(); }
    }
    Process { id: opener; command: ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-cooler-screen-app"] }
    Process { id: getter; command: ["hearth-store-app", "--app", "cooler-screen"] }

    SetRow {
        visible: page.have === null
        icon: "display"; title: "Looking for Hearth Cooler Screen…"
    }
    SetRow {
        visible: page.have === false
        icon: "store"; title: "Hearth Cooler Screen isn't on this PC"; chevron: true
        sub: "Temperatures, the clock, game stats, a picture, music and Ithil on your cooler's own screen. Get it from the Hearth Store."
        onActivated: if (!getter.running) getter.running = true
    }
    ColumnLayout {
        visible: page.have === true
        Layout.fillWidth: true
        spacing: 6
        SetSwitch {
            Layout.fillWidth: true
            enabled: !page.busy
            icon: "display"; title: "Show faces on the cooler's screen"
            sub: !page.v("on", false) ? "Off: the cooler's screen stays dark"
                 : (page.st.error ? page.st.error
                 : (page.st.face ? "On: showing " + ({temps: "Temperatures", clock: "the Clock", game: "game stats", picture: "your picture", music: "Now playing", ithil: "Ithil"}[page.st.face] || page.st.face)
                 : "On: the cooler's screen hasn't answered yet"))
            checked: page.v("on", false)
            onToggled: on => { power.want = on; power.running = true; }
        }
        SetRow {
            Layout.fillWidth: true
            icon: "grid"; title: "Faces and the rest"; chevron: true
            sub: "What takes turns, each face's choices, While you play: in Hearth Cooler Screen"
            onActivated: if (!opener.running) opener.running = true
        }
        SetHeader { text: "Screen" }
        SetSlider {
            Layout.fillWidth: true
            icon: "display"; title: "Brightness"
            value: (page.v("brightness", 70) - 10) / 90
            step: 10 / 90
            valueText: Math.round(page.v("brightness", 70)) + "%"
            onMoved: x => page.change({ brightness: Math.round(10 + x * 90) })
        }
        SetSwitch {
            Layout.fillWidth: true
            icon: "moon"; title: "Dim at night"
            sub: page.hour(page.v("nightFrom", 22)) + " to " + page.hour(page.v("nightTo", 7)) + ", down to " + page.v("nightPct", 20) + "%"
            checked: page.v("night", true)
            onToggled: on => page.change({ night: on })
        }
        SetSwitch {
            Layout.fillWidth: true
            icon: "power"; title: "Turn off when the PC sleeps or locks"
            checked: page.v("offLocked", true)
            onToggled: on => page.change({ offLocked: on })
        }
        // Settings › Power's screen-off leaves the cooler's screen on unless you choose (hearth-screen-power, Dec 17)
        SetSwitch {
            Layout.fillWidth: true
            icon: "power"; title: "Turn off with the other screens when the PC is idle"
            sub: page.v("offIdle", false) ? "On: it goes dark with them" : "Off: it keeps showing while the others are off"
            checked: page.v("offIdle", false)
            onToggled: on => page.change({ offIdle: on })
        }
        // Steam's Game Mode (Dec 18): Hearth's gamescope leases the cooler's screen; read as Game Mode starts
        SetSwitch {
            Layout.fillWidth: true
            icon: "pad"; title: "Show the cooler screen in Game Mode"
            sub: page.v("gameMode", true) ? "On: from the next time Steam's Game Mode starts (with the Session update from the Hearth Store)" : "Off: it's dark while Steam's Game Mode runs"
            checked: page.v("gameMode", true)
            onToggled: on => page.change({ gameMode: on })
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "display"; title: "Turn the picture"; sub: "To match how the pump is mounted"
            options: [{ value: "upright", label: "Upright" }, { value: "upside-down", label: "Upside down" }]
            current: page.v("rotate", "upright")
            onChosen: x => page.change({ rotate: x })
        }
        SetHeader { text: "Warnings" }
        SetSwitch {
            Layout.fillWidth: true
            icon: "bell"; title: "Show temperatures when something gets hot"
            sub: "CPU at " + page.deg(page.v("cpuHot", 85)) + "°, GPU at " + page.deg(page.v("gpuHot", 80)) + "°, coolant at " + page.deg(page.v("coolantHot", 40)) + "°" + (page.unitF ? "F" : "C")
            checked: page.v("warn", true)
            onToggled: on => page.change({ warn: on })
        }
        SetSwitch {
            Layout.fillWidth: true
            icon: "bell"; title: "Also tell me on the desktop"
            sub: "A notification with what's hot and which app is using the most"
            checked: page.v("notify", true)
            onToggled: on => page.change({ notify: on })
        }
        SetChoice {
            Layout.fillWidth: true
            icon: "clock"; title: "Temperatures in"
            options: [{ value: "F", label: "°F" }, { value: "C", label: "°C" }]
            current: page.unitF ? "F" : "C"
            onChosen: x => page.change({ unit: x })
        }
        SetRow {
            Layout.fillWidth: true
            visible: page.said !== ""
            icon: "info"; title: "Couldn't change it"; sub: page.said; danger: true
        }
    }
}
