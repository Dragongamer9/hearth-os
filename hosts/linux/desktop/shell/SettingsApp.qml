// Hearth Settings: Desktop Mode's own settings app. A normal window (labwc decorates and tiles it like any app) with
// the redesign's frame (SettingsFrame.qml: your account, search and 12 categories plus Home on the left, the page on the
// right under a breadcrumb title, the controller's buttons at the bottom). Works with mouse, touch, keyboard and the
// controller. If the frame can't load, Settings falls back to a plain list of every page (SettingsSimple.qml), so it
// always opens. Opens on Home every time.
// Opened from the taskbar's Hearth menu, Quick Access, the app launcher, or:
//   quickshell ipc -p <shell folder> call settings open [page]       (page: any id in settings-pages.js, old ids too,
//                                                                     "page:part" opens at a part, e.g. keyboard:osk)
// The pages, their categories and the search are one registry: settings-pages.js (adding a page is one entry there).
import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "settings-pages.js" as Reg

Scope {
    id: app
    property bool shown: false
    // What's typed in Settings' search (the KWin checks look that keys reach the window).
    property string query: ""
    property string page: "home"
    // On the live USB, "Install Hearth" shows (System, and a banner on Home).
    property bool live: false
    Process { running: true; command: ["test", "-e", "/etc/hearth-live"]; onExited: code => app.live = code === 0 }

    // For the launcher's search (Launcher.qml) and older callers: every page as {id, icon, label}, the words each is
    // found by (its old name and category too), and each page's file.
    readonly property var pages: Reg.PAGES.filter(p => !p.hidden && (!p.live || live)).map(p => ({ id: p.id, icon: p.icon, label: p.label }))
    readonly property var keywords: {
        const o = {};
        for (const p of Reg.PAGES) o[p.id] = [p.words || "", p.old || "", (Reg.category(p.cat) || {}).label || ""].join(" ").trim();
        return o;
    }
    readonly property var files: {
        const o = {};
        for (const p of Reg.PAGES) o[p.id] = p.file;
        return o;
    }
    function groupOf(id) { const p = Reg.page(id); return p ? (Reg.category(p.cat) || {}).label || "" : ""; }

    Component.onCompleted: SettingsNav.settingsApp = app
    // 1.18 (the owner, Nov 24: the new Settings look, "Get it in"): one Settings app. When Hearth's Rust Settings
    // (hearth-settings-app, the one with the new design) is here, every way into Settings opens it at that page; this
    // QML Settings stays only as the fallback where it isn't (or if it closes right away: rustFailed, this sign-in).
    property bool rustHere: false
    property bool rustFailed: false
    Process { running: true; command: ["sh", "-c", "command -v hearth-settings-app"]; onExited: code => app.rustHere = code === 0 }
    Process {
        id: rustSettings
        property double started: 0
        property var next: null   // the page asked for while Settings was open: it opens again there, in front (never a second window)
        onExited: code => {
            if (next !== null) { const p = next; next = null; app.startRust(p); return; }
            if (code !== 0 && Date.now() - started < 3000) { app.rustFailed = true; app.openQml(command[2] || ""); }
        }
    }
    Process {       // Home server's window
        id: rustServer
        property string next: ""
        onExited: if (next !== "") { command = ["hearth-settings-app", "--page", next]; next = ""; running = true; }
    }
    function startRust(p) {
        rustSettings.command = ["hearth-settings-app", "--page", p || "home"];
        rustSettings.started = Date.now();
        rustSettings.running = true;
    }
    function open(p) {
        HearthLog.opened(p);
        if (rustHere && !rustFailed) {
            // (Home server's pages are a window of their own beside it: hearth-settings-app does that)
            const e = Reg.page(Reg.resolve(String(p || "home").split(":")[0]));
            if (e && e.cat === "hs") {
                rustServer.next = p;
                if (rustServer.running) rustServer.running = false;
                else { rustServer.command = ["hearth-settings-app", "--page", p]; rustServer.next = ""; rustServer.running = true; }
            } else if (!rustSettings.running) startRust(p);
            else if (!p) {      // only "Settings": the one that's open comes to the front, on the page it's on
                const w = WinList.toplevels.values.find(x => /hearth-settings/.test(x.appId || ""));
                if (w) w.activate(); else { rustSettings.next = "home"; rustSettings.running = false; }
            }
            else { rustSettings.next = p || "home"; rustSettings.running = false; }
            return;
        }
        openQml(p);
    }
    function openQml(p) {
        p = p || "";
        if (Reg.ALIASES[p]) p = Reg.ALIASES[p];
        // "page:part" opens the page at a part of it (SettingsNav.pageAnchor; the page or its expander goes there).
        const m = /^([\w-]+):([\w.-]+)$/.exec(p);   // (a part may have dots: an app id, menu-editor:org.kde.kcalc)
        if (m && Reg.resolve(m[1]) !== "") { SettingsNav.pageAnchor = m[2]; SettingsNav.anchorAt = Date.now(); p = m[1]; }
        const id = Reg.resolve(p);
        // A page only on the live USB stays closed elsewhere; anything unknown opens Home.
        const e = Reg.page(id);
        page = e && (!e.live || live) ? id : (shown ? page : "home");
        shown = true;
    }
    // A window's More actions › "Special window settings…" (Mantel on KWin): Window rules, for that window's app.
    function openWindowRules(info) {
        SettingsNav.ruleFor = info && (info.wmclass || info.title) ? { wmclass: String(info.wmclass || ""), title: String(info.title || "") } : null;
        open("kwin-rules");
    }
    function close() { shown = false; SettingsNav.pageAnchor = ""; SettingsNav.ruleFor = null; }
    function toggle() { if (rustHere && !rustFailed) open(""); else shown ? close() : open(""); }

    LazyLoader {
        active: app.shown
        FloatingWindow {
            // Firebox: the window's own frame (no title bar or border from the desktop; WindowChrome.qml)
            WindowMove { anchors.fill: undefined; anchors { left: parent.left; right: parent.right; top: parent.top } height: 44; z: -1 }
            WindowChrome { barHeight: 44; size: 34 }
            id: win
            title: "Hearth Settings"
            readonly property var scr: MainScreen.screen
            implicitWidth: Math.max(900, Math.min(1600, (scr ? scr.width : 1920) - 64))
            implicitHeight: Math.max(600, Math.min(990, (scr ? scr.height : 1080) - 90))
            // Liquid Glass on Firebox: the window's own background is the see-through tint, the windows behind blurred
            color: Theme.seeThrough ? Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, Theme.seeAlpha) : Theme.bg
            visible: true
            onVisibleChanged: if (!visible) app.shown = false
            Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = win; item.glass = frameLoader; item.radius = 0; item.on = Qt.binding(() => Theme.seeThrough); } }
            // Opens on Home every time (a page asked for by name, or by a notification, opens that page instead).
            Component.onCompleted: if (app.page === "") app.page = "home"
            Binding { target: app; property: "query"; value: frameLoader.item && typeof frameLoader.item.query === "string" ? frameLoader.item.query : "" }

            // The frame, loaded by file name: if it fails, the plain list instead (Settings always opens).
            // 1.14: the controller look (SettingsFrameB.qml) while a controller is what you use, the keyboard-and-mouse
            // look (SettingsFrame.qml) otherwise, switching live: the page stays open and the setting you were on stays
            // picked. If the controller look can't load, the other one stays.
            Loader {
                id: frameLoader
                anchors.fill: parent
                property bool fellBack: false
                property bool bFailed: false
                property string want: SettingsNav.input === "pad" && !bFailed ? "SettingsFrameB.qml" : "SettingsFrame.qml"
                property string keep: ""
                function focusedTitle() {
                    for (let it = frameLoader.Window.activeFocusItem; it; it = it.parent)
                        if (it.title !== undefined && typeof it.title === "string" && it.title !== "" && it.activated !== undefined) return it.title;
                    return "";
                }
                Component.onCompleted: setSource(Qt.resolvedUrl(want), { app: app })
                onWantChanged: {
                    if (fellBack) return;
                    keep = focusedTitle();
                    setSource(Qt.resolvedUrl(want), { app: app });
                }
                onStatusChanged: {
                    if (status === Loader.Ready && keep !== "" && item && item.restoreFocus) { item.restoreFocus(keep); keep = ""; }
                    if (status === Loader.Error && want === "SettingsFrameB.qml" && !bFailed) {
                        bFailed = true;
                        console.warn("Hearth Settings: the controller look didn't load; using the keyboard-and-mouse look");
                        return;
                    }
                    if (status === Loader.Error && !fellBack) {
                        fellBack = true;
                        console.warn("Hearth Settings: the new frame didn't load; using the plain list of pages");
                        setSource(Qt.resolvedUrl("SettingsSimple.qml"), { app: app });
                    }
                }
                // Typing on a real keyboard (a key nothing in the page took, with no controller button just before).
                Keys.onPressed: e => { if (Date.now() - SettingsNav.padAt > 3000) SettingsNav.input = "mouse"; e.accepted = false; }
                // The mouse or touch: back to the keyboard-and-mouse look (not while the controller moves the pointer).
                HoverHandler { onPointChanged: SettingsNav.pointerUsed() }
                TapHandler { onTapped: SettingsNav.pointerUsed() }
            }
        }
    }
}
