pragma Singleton

// Live wallpapers (the Hearth Store's Live wallpapers, hosts/hearth-live-wallpaper, docs/LIVE-WALLPAPERS.md): which
// screens show one, its main color and a still picture of it, from the file its player keeps in the session's folder.
// The player draws on the background layer, above Mantel's own wallpaper and under the icons (the bottom layer).
// Mantel's wallpaper stays where it is, still, underneath: if the player ever stops, it's simply uncovered.
// Without the app the file is never there, and nothing here does anything.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: lw
    property var screens: ({})
    property bool there: false            // the player is running
    function on(name) { const s = lw.screens[name]; return !!s && typeof s === "object"; }
    // A still picture of it, for glass that draws what's behind it ("" while there's none yet).
    function still(name) { const s = lw.screens[name]; return s && typeof s.still === "string" ? s.still : ""; }
    // The main screen's main color ("#rrggbb"), "" for none or when "Hearth takes its colors" is off.
    readonly property string mainColor: {
        const own = MainScreen.screen && lw.screens[MainScreen.screen.name] ? [lw.screens[MainScreen.screen.name]] : [];
        const all = own.concat(Object.keys(lw.screens).sort().map(k => lw.screens[k]));
        const c = all.map(s => s && s.color).find(c => typeof c === "string" && /^#[0-9a-f]{6}$/.test(c));
        return c || "";
    }
    FileView {
        id: file
        path: (Quickshell.env("XDG_RUNTIME_DIR") || "/nonexistent") + "/hearth-live-wallpaper.json"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            let o = null;
            try { o = JSON.parse(text()); } catch (e) { o = null; }
            lw.screens = o && o.screens && typeof o.screens === "object" ? o.screens : ({});
            const first = !lw.there;
            lw.there = !!o;
            if (first && lw.there && lw.early) again.start();
        }
        onLoadFailed: { lw.screens = ({}); lw.there = false; }
    }
    // Mantel started again while one plays: Mantel's wallpaper is a new surface, above it. The player goes above again.
    property bool early: true
    Timer { interval: 5000; running: true; onTriggered: lw.early = false }
    Timer { id: again; interval: 1500; onTriggered: Quickshell.execDetached(["hearth-live-wallpaper", "restack"]) }
    // It holds still while the screen is locked or off, for as long as this runs.
    Process { running: lw.there && DeskState.locked; command: ["hearth-live-wallpaper", "hold", "locked"] }
    Process { running: lw.there && DeskState.screenOff; command: ["hearth-live-wallpaper", "hold", "off"] }
}
