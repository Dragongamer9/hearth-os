pragma Singleton

// The right-click menus of the whole themes (docs/mockups/whole-themes/*-3-yours): each theme's taskbar, dock and
// desktop have the menu that desktop has, every row doing what it says with the same settings as everywhere else.
// Each function gives a PopMenu list, or null where the theme keeps Mantel's own menu.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: tm
    readonly property string theme: Settings.theme
    function ipc(...a) { Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call"].concat(a)); }
    function open(page) { SettingsNav.openPage(page); }

    // ---- the bar itself (between its items)
    readonly property string edge: { const e = BarLayout.mainBar.edge; return e !== "" ? e : Theme.barEdge; }
    function setEdge(e) {
        // your own place for the bar, when you've set one, else the setting
        if (BarLayout.ownBar && BarLayout.raw.bar.edge) BarLayout.put({ bar: Object.assign({}, BarLayout.raw.bar, { edge: e }) });
        else Settings.barEdge = e;
    }
    function bar() {
        if (theme === "windows11") return [
            { label: "Task Manager", icon: "bolt", run: () => tm.ipc("tasks", "open") },
            { label: "Move the taskbar", icon: "columns", sub: [["bottom", "Bottom"], ["top", "Top"], ["left", "Left"], ["right", "Right"]].map(e => ({ label: e[1], checked: tm.edge === e[0], run: () => tm.setEdge(e[0]) })) },
            { label: "Icon size", icon: "dots9", sub: Theme.barSizes.map(s => ({ label: s.label, checked: Settings.barSize === s.value, run: () => Settings.barSize = s.value })) },
            { separator: true },
            { label: "Taskbar settings", icon: "tune", run: () => tm.open("bar-dock") }];
        if (theme === "plasma") return [
            { label: "Add widgets…", icon: "plus", run: () => tm.ipc("blocks", "edit") },
            { label: "Panel settings…", icon: "tune", run: () => tm.ipc("bardock", "open") },
            { label: "Add panel", icon: "columns", run: () => tm.ipc("bardock", "addPanel") },
            { separator: true },
            { label: "Enter Edit Mode", icon: "edit", run: () => tm.ipc("blocks", "edit") }];
        return null;
    }

    // ---- an icon in the dock: Mac's own rows, after what the app offers. PINNED, ENTRY: the app's
    function dock(entry, pinned) {
        if (theme !== "macos") return null;
        const list = [];
        if (entry) {
            list.push({ label: "Keep in the dock", icon: "plus", checked: pinned, run: () => DeskState.togglePin(entry.id) });
            list.push({ label: "Open when I sign in", icon: "forward", checked: tm.startsBy(entry.id) !== null, run: () => tm.toggleStart(entry) });
            list.push({ separator: true });
        }
        list.push({ label: Settings.dockGrow ? "Turn off growing" : "Turn on growing", icon: "window", run: () => Settings.dockGrow = !Settings.dockGrow });
        list.push({ label: Theme.dockAutoHide ? "Always show it" : "Hide by itself", icon: "chevd", run: () => Settings.dockMode = Theme.dockAutoHide ? "shown" : "autohide" });
        list.push({ label: "Where it sits", icon: "display", sub: [["left", "On the left"], ["", "At the bottom"], ["right", "On the right"]].map(e => ({ label: e[1], checked: Settings.dockSide === e[0], run: () => Settings.dockSide = e[0] })) });
        list.push({ separator: true });
        list.push({ label: "Dock settings…", icon: "tune", run: () => tm.open("bar-dock") });
        return list;
    }
    // what starts when you sign in, read when a dock menu could need it and again after a change (hearth-autostart)
    property var starts: []
    readonly property string startHelper: decodeURIComponent(Qt.resolvedUrl("hearth-autostart").toString().replace(/^file:\/\//, ""))
    function fileOf(id) { return String(id || "").replace(/\.desktop$/, "") + ".desktop"; }
    function startsBy(id) { return starts.find(s => s.file === fileOf(id) && s.on) || null; }
    function toggleStart(entry) {
        const f = fileOf(entry.id), has = starts.find(s => s.file === f), on = startsBy(entry.id) !== null;
        change.said = on ? entry.name + " won't open by itself any more" : entry.name + " opens when you sign in";
        change.command = ["python3", startHelper].concat(on ? (has.yours ? ["remove", f] : ["set", f, "off"]) : has ? ["set", f, "on"] : ["add-app", f]);
        change.running = true;
    }
    Process {
        id: change
        property string said: ""
        stdout: StdioCollector { id: changeOut }
        onExited: code => { SettingsNav.toast(code === 0 ? change.said : "That didn't work: " + (changeOut.text.trim().replace(/^error: /, "") || "try again in Settings › Apps › Autostart")); tm.readStarts(); }
    }
    Process {
        id: startRead
        command: ["python3", tm.startHelper, "list"]
        stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop()); if (Array.isArray(r.items)) tm.starts = r.items; } catch (e) {} } }
    }
    function readStarts() { if (!startRead.running) startRead.running = true; }
    onThemeChanged: if (theme === "macos") readStarts()
    Component.onCompleted: if (theme === "macos") readStarts()

    // ---- the desktop: GNOME's three
    function desktop() {
        if (theme !== "gnome") return null;
        const list = [
            { label: "Change the background…", icon: "image", run: () => tm.open("appearance") },
            { label: "Display settings", icon: "display", run: () => tm.open("display") },
            { label: "Settings", icon: "tune", run: () => { if (SettingsNav.settingsApp) SettingsNav.settingsApp.open("home"); } }];
        return list;
    }

    // pictures and checks (shell.qml's "thememenu"): a menu where it would open
    function popup(kind) {
        const s = MainScreen.screen, l = kind === "bar" ? bar() : kind === "desktop" ? desktop() : dock(AppIcons.entryFor((DeskState.pins || [])[0]), true);
        if (!l || !DeskState.popMenu) return "Mantel's own";
        if (kind === "desktop") DeskState.popMenu.popup(s, 1480, 470, { title: "" }, l);
        else DeskState.popMenu.popup(s, kind === "bar" ? s.width - 330 : s.width / 2, s.height - Math.max(DeskState.bottomInset, 48), { title: "", above: true }, l);
        return l.filter(x => !x.separator).map(x => x.label).join(", ");
    }
}
