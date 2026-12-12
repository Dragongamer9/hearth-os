pragma Singleton

// The main screen (the owner, Dec 3, 2026: "I need my tv as my main monitor"): where the bar, the menus, notifications
// and new windows go. Your pick from Settings › Display › Make this the main screen (screens.json's "main", written by
// hearth-screens main; found again by model and serial on another port), else the first screen that isn't a cooler's
// little screen (an AIO's LCD is a monitor too). The same rules as hearth_main_screen.py, which Game Mode uses.
// Everything in Mantel asks this instead of taking the first screen. Reads only.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: ms
    readonly property var coolerRe: /nautilus\s*lcd|elite\s*lcd|lcd\s*cap|capellix|kraken|titan.*lcd|icue.*lcd|lian\s*li.*lcd|hydroshift|galahad.*lcd|aio\s*lcd|turzx|sensor\s*panel/i
    property var saved: null
    function isCooler(s) { return !!s && ms.coolerRe.test(s.model || ""); }
    function internal(s) { return /^(eDP|LVDS|DSI)/.test(s.name || ""); }
    // The screens a desktop goes on: every one but a cooler's (all of them if that's all there is).
    readonly property var desktops: { const d = Quickshell.screens.filter(s => !ms.isCooler(s)); return d.length ? d : Quickshell.screens; }
    readonly property var screen: {
        const all = Quickshell.screens;
        if (!all.length) return null;
        const usable = all.filter(s => !ms.isCooler(s));
        // Rooms (docs/ROOMS.md): the room you're in can send the picture to a screen of its own ("Picture goes to"),
        // while you're in it; your main-screen pick is kept for the other rooms. Not connected: as below.
        const rs = SettingsNav.roomScreen;
        if (rs !== "") { const r = usable.find(s => s.name === rs); if (r) return r; }
        const m = ms.saved;
        if (m) {
            if (m.model) {
                let same = usable.filter(s => (s.model || "") === m.model && (!m.serial || (s.serialNumber || "") === m.serial));
                if (!same.length) same = usable.filter(s => (s.model || "") === m.model);
                if (same.length) return same.find(s => s.name === m.name) || same[0];
            }
            const byName = usable.find(s => s.name === m.name);
            if (byName) return byName;
        }
        if (!usable.length) return all[0];
        return usable.find(s => !ms.internal(s)) || usable[0];
    }
    readonly property string name: screen ? screen.name : ""
    function isMain(s) { return !!s && s === ms.screen; }

    FileView {
        path: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/screens.json"
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            let o = null;
            try { o = JSON.parse(text()); } catch (e) { o = null; }
            // A file that can't be read: the last good pick stays (never a different screen by itself).
            if (o && typeof o === "object" && !Array.isArray(o)) ms.saved = o.main && typeof o.main === "object" ? o.main : null;
        }
        onLoadFailed: ms.saved = null
    }
}
