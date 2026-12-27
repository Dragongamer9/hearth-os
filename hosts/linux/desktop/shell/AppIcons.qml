pragma Singleton

// Finding an app's picture, for every part of Mantel that shows apps: the launcher, the taskbar, notifications,
// desktop shortcuts, Task Manager, Open with... (AppIcon.qml draws one.) Also matches windows to their apps.
//
// An icon is looked for, in order:
//   1. the desktop entry's Icon= as an icon name in the icon theme, with hicolor behind it, through
//      $XDG_DATA_DIRS (Flatpak's /var/lib/flatpak/exports/share and ~/.local/share/flatpak/exports/share are put
//      there by nimbus-session) and ~/.local/share/icons (AppImages, Distrobox exports), and /usr/share/pixmaps;
//   2. Icon= as a file (an absolute path, or file://), or a name with its extension left on ("foo.png");
//   3. the window's app id (on Wayland a Flatpak's app id is its Flatpak id), matched to a desktop entry by
//      id, StartupWMClass, `flatpak run <id>`, the program's name or the last part of a reverse-DNS id;
//   4. Hearth's generic app icon.
// In the Liquid Glass layout, Hearth's own icons (hearth-*) come from images/glass-icons first.
import QtQuick
import Quickshell
import "glass-icons.js" as GlassIcons
import "theme-icons.js" as ThemeIcons
import "rise-icons.js" as RiseIcons
import "icon-data.js" as IconData

Singleton {
    id: root

    // Hearth's generic app picture (installed as hearth-generic-app; a copy ships with the shell).
    readonly property string generic: themed("hearth-generic-app") || Qt.resolvedUrl("images/app-generic.svg")

    function themed(name) {
        if (!name) return "";
        try { return Quickshell.iconPath(name, true) || ""; } catch (e) { return ""; }
    }

    // An Icon= value as an image source, or "" when it can't be found.
    function fromIcon(icon) {
        const i = String(icon || "").trim();
        if (!i) return "";
        if (/^(file|image|qrc|data|https?):/.test(i)) return i;
        if (i.startsWith("/")) return "file://" + encodeURI(i);
        // A whole theme's own icons (theme-icons.js), for Hearth's apps and the names every app menu has
        if (Settings.iconSet === "rise") { const w = RiseIcons.url(i, Rise.c); if (w) return w; }
        else if (Settings.iconSet === "android") { const w = ThemeIcons.plain(i, Rise.c, IconData.icons); if (w) return w; }
        else if (Settings.iconSet !== "") { const w = ThemeIcons.url(i, Settings.iconSet, Theme.mode === "light", IconData.icons); if (w) return w; }
        // Glass (board 1): Hearth's own apps as white glyphs on a tile of their own colour (images/glass-icons,
        // made by branding/icons/make-icons.py). Other looks, and every other app, keep the installed icon.
        // (Liquid Glass layout only: the classic bar keeps the installed icons, as in 1.18.21, glass or not)
        if (Theme.liquid && GlassIcons.names[i]) return Qt.resolvedUrl("images/glass-icons/" + i + ".svg");
        // The Trash in Hearth's own look (Breeze's is drawn with a black box behind it here).
        if (i === "user-trash") return Qt.resolvedUrl("images/place-trash.svg");
        const t = themed(i);
        if (t) return t;
        const bare = i.replace(/\.(png|svg|svgz|xpm|ico|jpe?g)$/i, "");
        if (bare !== i) { const b = themed(bare); if (b) return b; }
        if (bare.toLowerCase() !== bare) { const l = themed(bare.toLowerCase()); if (l) return l; }
        // "foo.png" that only lives in /usr/share/pixmaps (Qt's own search there wants the bare name).
        if (bare !== i) return "file:///usr/share/pixmaps/" + encodeURI(i);
        return "";
    }

    // ------------------------------------------------------------------ windows and notifications → desktop entries
    function lower(s) { return String(s || "").toLowerCase().replace(/\.desktop$/, ""); }
    function words(e) {
        if (e.command && e.command.length !== undefined) return Array.from(e.command).map(String);
        return String(e.execString || "").split(/\s+/).filter(w => w !== "");
    }
    readonly property var index: {
        const byId = {}, byClass = {}, byFlatpak = {}, byExec = {}, byLast = {};
        const put = (map, k, e) => { if (k && !map[k]) map[k] = e; };
        for (const e of AppEntries.values) {
            const id = lower(e.id);
            if (!id) continue;
            put(byId, id, e);
            put(byClass, lower(e.startupClass), e);
            put(byLast, id.split(".").pop(), e);
            const w = words(e).filter(x => !/^[A-Za-z_][A-Za-z0-9_]*=/.test(x) && x !== "env");
            const run = w.indexOf("run");
            if (w.length && /(^|\/)flatpak$/.test(w[0]) && run > 0) {
                const fid = w.slice(run + 1).find(x => !x.startsWith("-") && !x.startsWith("@@"));
                put(byFlatpak, lower(fid), e);
            } else if (w.length) {
                put(byExec, lower(w[0].split("/").pop()), e);
            }
        }
        return { byId: byId, byClass: byClass, byFlatpak: byFlatpak, byExec: byExec, byLast: byLast };
    }

    // The desktop entry for a window's app id (or a notification's desktop-entry hint), or null.
    function entryFor(appId) {
        const raw = String(appId || "").replace(/\.desktop$/, "");
        if (!raw) return null;
        const a = raw.toLowerCase(), x = index;
        const hit = x.byId[a] || x.byClass[a] || x.byFlatpak[a] || x.byExec[a];
        if (hit) return hit;
        try { const h = AppEntries.wrap(DesktopEntries.heuristicLookup(raw)); if (h) return h; } catch (e) {}
        return x.byLast[a.split(".").pop()] || null;
    }

    // An image source for an app: its Icon= (or a window's app id) as described above, or "" when nothing fits.
    function find(icon, appId) {
        const s = fromIcon(icon);
        if (s) return s;
        if (!appId) return "";
        const e = entryFor(appId);
        if (e && e.icon && e.icon !== icon) {
            const s2 = fromIcon(e.icon);
            if (s2) return s2;
        }
        const raw = String(appId).replace(/\.desktop$/, "");
        for (const n of [raw, raw.toLowerCase(), raw.split(".").pop().toLowerCase()]) {
            const t = themed(n);
            if (t) return t;
        }
        return "";
    }
    // The same, with Hearth's generic app picture when nothing fits.
    function source(icon, appId) { return find(icon, appId) || generic; }

    // Hearth's own windows (part of this shell, so their app id is Quickshell's): their icons by window title.
    readonly property var ownIcons: ({
        "Hearth Settings": "hearth-settings", "Task Manager": "hearth-tasks", "Task Manager (always on top)": "hearth-tasks", "Files": "hearth-files",
        "Hearth Files": "hearth-files",   // Files' title in the Glass look (board 1)
        "System Restore": "hearth-restore", "Reliability history": "hearth-reliability", "Resource Monitor": "hearth-resmon"
    })
    // The icon name of one of Hearth's own windows ("" when it isn't one of them).
    function ownName(title) {
        const t = String(title || "");
        return ownIcons[t] || (/ – Files$/.test(t) ? "hearth-files" : "");
    }
    // The picture of a window that's one of Hearth's own (`source` for AppIcon), "" for any other: by app id they're all
    // Quickshell's, whose own picture (a green one) showed for Files.
    function ofWindow(t) { return t && /quickshell/i.test(t.appId || "") ? own(t.title || "") : ""; }
    function own(title) {
        const name = ownName(title);
        // (Glass: the coloured glass picture, through fromIcon)
        return (name ? fromIcon(name) : "") || fromIcon("hearth") || Qt.resolvedUrl("images/hearth-logo.png");
    }
}
