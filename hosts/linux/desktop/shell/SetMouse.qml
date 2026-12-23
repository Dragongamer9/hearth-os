// Hearth Settings › Mouse & touchpad: pointer speed, acceleration, natural scrolling, left-handed buttons, and for a
// touchpad tap to click, scrolling with two fingers or the edge, and ignoring it while you type. Saved by
// hearth-system to ~/.config/nimbus/pointer.json and put in Desktop Mode's labwc settings (labwc reloads them).
// With Mantel on KWin the same file is put on KWin's devices (hearth-kwin-settings pointer-apply), and a few more of
// KWin's own show (scroll speed, middle-click, tap-and-drag, how the touchpad clicks, its gestures): under labwc
// they're shown greyed, as needing Mantel on KWin. The controller's pointer speed is on the Controller page.
// Middle-click paste is kwinrc's [Wayland] EnablePrimarySelection, written through hearth-kwin-settings: Firebox turns it
// on or off at once (hosts/firebox/src/input/middle-paste.c), KWin when it starts.
// Touchpad gestures and hot corners are Firebox's (gestures.json, through hearth-gestures), greyed with why elsewhere.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: "Mouse & touchpad"
    property var st: null                // hearth-system pointer
    property var mouse: ({})
    property var pad: ({})
    property string message: ""
    property bool messageBad: false
    function say(t, bad) { message = t; messageBad = !!bad; }
    Component.onCompleted: job.run(["pointer"], r => { page.st = r; page.mouse = r.mouse || {}; page.pad = r.touchpad || {}; })
    SetJob { id: job; helper: "hearth-system" }
    KwinSettings { id: kw }
    function change(dev, key, value) {
        const o = Object.assign({}, dev === "mouse" ? mouse : pad);
        o[key] = value;
        if (dev === "mouse") mouse = o; else pad = o;
        later.restart();
    }
    // Sliders move in small steps: save once they stop.
    Timer {
        id: later
        interval: 600
        onTriggered: job.run(["pointer-set"], r => page.say(r.reloaded ? "" : "Saved. It's used from the next time you sign in to Desktop Mode."),
            e => page.say(e, true), JSON.stringify({ mouse: page.mouse, touchpad: page.pad }), "save")
    }

    SetCardGroup {
        title: "Mouse" + (job.what === "save" ? " · saving…" : "")
        SetSlider {
            icon: "mouse"; title: "Pointer speed"
            value: ((page.mouse.speed || 0) + 1) / 2
            valueText: Math.round(value * 100) + "%"
            onMoved: v => page.change("mouse", "speed", Math.round((v * 2 - 1) * 100) / 100)
        }
        SetSwitch {
            icon: "mouse"; title: "Mouse acceleration"
            sub: "The pointer goes further when you move the mouse quickly. Off is steadier for games"
            checked: page.mouse.accel !== "flat"
            onToggled: v => page.change("mouse", "accel", v ? "adaptive" : "flat")
        }
        SetSwitch {
            icon: "mouse"; title: "Natural scrolling"
            sub: "The page moves the way the wheel turns, like on a phone"
            checked: !!page.mouse.natural
            onToggled: v => page.change("mouse", "natural", v)
        }
        SetSwitch {
            icon: "mouse"; title: "Left-handed"
            sub: "Swaps the left and right buttons"
            checked: !!page.mouse.leftHanded
            onToggled: v => { page.change("mouse", "leftHanded", v); page.change("touchpad", "leftHanded", v); }
        }
        SetSlider {
            icon: "mouse"; title: "Scroll speed"
            sub: "How far each turn of the wheel scrolls"
            value: ((page.mouse.scrollSpeed || 1) - 0.2) / 2.8
            valueText: (page.mouse.scrollSpeed || 1).toFixed(1) + "×"
            onMoved: v => page.change("mouse", "scrollSpeed", Math.round((0.2 + v * 2.8) * 10) / 10)
        }
        SetSwitch {
            icon: "mouse"; title: "Middle-click with both buttons"
            sub: "Pressing left and right together is a middle click"
            checked: !!page.mouse.middle
            onToggled: v => page.change("mouse", "middle", v)
        }
        SetSwitch {
            enabled: kw.middlePaste; opacity: kw.middlePaste ? 1 : 0.45
            icon: "mouse"; title: "Paste with the middle button"
            sub: "Select text, then click the middle button (the wheel) to paste it." + (kw.atOnce ? "" : kw.middlePaste ? " Used from the next time you sign in" : " Turning it off needs Firebox, Hearth's desktop")
            checked: kw.b("kwinrc", "Wayland", "EnablePrimarySelection", true)
            onToggled: v => {
                kw.set("kwinrc", "Wayland", "EnablePrimarySelection", v);
                page.say(kw.atOnce ? "" : "Saved. Middle-click paste is " + (v ? "on" : "off") + " from the next time you sign in to Desktop Mode.");
            }
        }
    }
    SetCardGroup {
        title: "Touchpad"
        visible: !!page.st
        Text {
            visible: !!page.st && !page.st.hasTouchpad
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: "No touchpad is connected. These are used when one is."
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
        SetSlider {
            visible: !!page.st
            icon: "mouse"; title: "Touchpad speed"
            value: ((page.pad.speed || 0) + 1) / 2
            valueText: Math.round(value * 100) + "%"
            onMoved: v => page.change("touchpad", "speed", Math.round((v * 2 - 1) * 100) / 100)
        }
        SetSwitch {
            visible: !!page.st
            icon: "mouse"; title: "Tap to click"
            sub: "Tap with one finger to click, two fingers to right-click"
            checked: page.pad.tap !== false
            onToggled: v => page.change("touchpad", "tap", v)
        }
        SetSwitch {
            visible: !!page.st
            icon: "mouse"; title: "Natural scrolling"
            sub: "Content moves with your fingers"
            checked: !!page.pad.natural
            onToggled: v => page.change("touchpad", "natural", v)
        }
        SetChoice {
            visible: !!page.st
            icon: "mouse"; title: "Scroll with"
            options: [{ value: "twofinger", label: "Two fingers" }, { value: "edge", label: "The right edge" }]
            current: page.pad.scroll || "twofinger"
            onChosen: v => page.change("touchpad", "scroll", v)
        }
        SetSlider {
            visible: !!page.st
            icon: "mouse"; title: "Touchpad scroll speed"
            sub: "How far two fingers scroll"
            value: ((page.pad.scrollSpeed || 1) - 0.2) / 2.8
            valueText: (page.pad.scrollSpeed || 1).toFixed(1) + "×"
            onMoved: v => page.change("touchpad", "scrollSpeed", Math.round((0.2 + v * 2.8) * 10) / 10)
        }
        SetSwitch {
            visible: !!page.st
            icon: "mouse"; title: "Touchpad acceleration"
            sub: "The pointer goes further when you move quickly"
            checked: page.pad.accel !== "flat"
            onToggled: v => page.change("touchpad", "accel", v ? "adaptive" : "flat")
        }
        SetSwitch {
            visible: !!page.st
            icon: "mouse"; title: "Tap and drag"
            sub: "Tap, then keep the finger down to drag"
            checked: page.pad.tapDrag !== false
            onToggled: v => page.change("touchpad", "tapDrag", v)
        }
        SetChoice {
            visible: !!page.st
            icon: "mouse"; title: "Pressing the touchpad down"
            sub: "Right-click with the bottom-right corner, or with two fingers anywhere"
            options: [{ value: "areas", label: "Corners" }, { value: "fingers", label: "Fingers" }]
            current: page.pad.click || "areas"
            onChosen: v => page.change("touchpad", "click", v)
        }
        SetSwitch {
            visible: !!page.st
            icon: "kbd"; title: "Ignore the touchpad while typing"
            checked: page.pad.dwt !== false
            onToggled: v => page.change("touchpad", "dwt", v)
        }
        Text {
            visible: page.message !== ""
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.message; color: page.messageBad ? Theme.danger : Theme.flame
            font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
        }
    }
    // ---- Touchpad gestures (Firebox; KWin's own are built into KWin, so shown, not changed)
    SetJob { id: gjob; helper: "hearth-gestures" }
    property var gs: null                // hearth-gestures status
    property string gproblem: ""
    readonly property bool glive: !!gs && !!gs.live
    readonly property string gneeds: gproblem !== "" ? gproblem : "Needs Firebox, Hearth's desktop. This desktop isn't running on it now"
    Timer { running: true; interval: 1; onTriggered: gjob.run(["status"], r => page.gs = r, e => page.gproblem = e) }
    function gset(changes) {
        gjob.run(["set"], r => { page.gs = r; page.gproblem = ""; },
            e => { page.gproblem = e; gjob.run(["status"], r => page.gs = r); }, JSON.stringify(changes));      // what's really set
        const o = Object.assign({}, gs);
        o.set = Object.assign({}, gs.set, changes);
        gs = o;
    }
    readonly property var gOnce: [
        { value: "overview", label: "All windows" }, { value: "show_desktop", label: "Show the desktop" }, { value: "rooms", label: "Where are you? (rooms)" },
        { value: "app_menu", label: "App menu" }, { value: "quick", label: "Quick settings" }, { value: "notifications", label: "Notifications" },
        { value: "keyboard", label: "On-screen keyboard" }, { value: "play", label: "Play or pause" }, { value: "lock", label: "Lock" }, { value: "none", label: "Nothing" }]
    readonly property var gSwipe: [{ value: "desktops", label: "Switch desktops" }, { value: "windows", label: "Switch windows" }].concat(gOnce, [{ value: "app", label: "Leave it to the app" }])
    readonly property var gPinch: gOnce.concat([{ value: "app", label: "Leave it to the app" }])
    SetCardGroup {
        title: "Touchpad gestures"
        visible: !kw.live && (page.gs !== null || page.gproblem !== "")
        Text {
            visible: !page.glive || page.gproblem !== ""
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.gneeds
            color: page.gproblem !== "" ? Theme.danger : Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
        Repeater {
            model: [["swipe3Up", "Three fingers up"], ["swipe3Down", "Three fingers down"], ["swipe3Left", "Three fingers left"], ["swipe3Right", "Three fingers right"],
                    ["swipe4Up", "Four fingers up"], ["swipe4Down", "Four fingers down"], ["swipe4Left", "Four fingers left"], ["swipe4Right", "Four fingers right"],
                    ["pinchIn", "Pinch three or four fingers together"], ["pinchOut", "Spread three or four fingers"]]
            delegate: RowLayout {
                id: grow
                required property var modelData
                Layout.fillWidth: true
                spacing: 12
                opacity: page.glive ? 1 : 0.45
                GesturePic { Layout.alignment: Qt.AlignTop; Layout.topMargin: 6; gesture: grow.modelData[0] }
                SetDropdown {
                    enabled: page.glive
                    title: grow.modelData[1]
                    options: grow.modelData[0].startsWith("pinch") ? page.gPinch : page.gSwipe
                    current: page.gs && page.gs.set ? page.gs.set[grow.modelData[0]] : ""
                    onChosen: v => page.gset({ [grow.modelData[0]]: v })
                }
            }
        }
        SetSwitch {
            enabled: page.glive; opacity: page.glive ? 1 : 0.45
            icon: "grid"; title: "On a touchscreen too"
            sub: "The same with three or four fingers on the screen, except over a full-screen app"
            checked: !page.gs || !page.gs.set || page.gs.set.touchscreen !== false
            onToggled: v => page.gset({ touchscreen: v })
        }
    }
    SetCardGroup {
        title: "Touchpad gestures"
        visible: !!page.st && kw.live
        SetRow {
            interactive: false
            icon: "grid"; title: "Four fingers up: overview · down: desktop grid"
            sub: "Turning the overview off in Window effects turns these off"
        }
        SetRow {
            interactive: false
            icon: "desktops"; title: "Three or four fingers sideways: next or previous desktop"
            sub: "Three fingers up or down move between rows of desktops"
        }
    }
    // ---- Hot corners (the pointer resting in a corner of the screen)
    SetCardGroup {
        title: "Hot corners"
        visible: !kw.live && page.gs !== null
        Text {
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.glive ? "Rest the pointer in a corner of the screen for a moment. Not while you drag something, and not over a full-screen game." : page.gneeds
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
        Repeater {
            model: [["TopLeft", "Top left"], ["TopRight", "Top right"], ["BottomLeft", "Bottom left"], ["BottomRight", "Bottom right"]]
            delegate: SetDropdown {
                required property var modelData
                readonly property string key: "corner" + modelData[0]
                readonly property var s: page.gs && page.gs.set ? page.gs.set : ({})
                enabled: page.glive; opacity: page.glive ? 1 : 0.45
                icon: "window"; title: modelData[1]
                // the apps are read only once the list is opened, or when one is chosen
                options: page.gOnce.slice(0, -1).concat([{ value: "screen_off", label: "Turn the screen off" }],
                    open ? page.cornerApps() : s[key] === "start_app" ? [page.cornerApp(s[key + "App"])] : [], [{ value: "none", label: "Nothing" }])
                current: s[key] === "start_app" ? "app:" + s[key + "App"] : (s[key] || "none")
                onChosen: v => page.gset(String(v).startsWith("app:") ? { [key]: "start_app", [key + "App"]: v.slice(4) } : { [key]: v })
            }
        }
    }
    function cornerApp(id) { const e = AppIcons.entryFor(id); return { value: "app:" + id, label: "Open " + (e && e.name ? e.name : id) }; }
    function cornerApps() {
        return AppEntries.values.filter(e => !e.noDisplay && /^[A-Za-z0-9._+][A-Za-z0-9._+-]*$/.test(e.id)).sort((a, b) => a.name.localeCompare(b.name))
            .map((e, i) => ({ value: "app:" + e.id, label: "Open " + e.name, head: i === 0 ? "Open an app" : "" }));
    }
}
