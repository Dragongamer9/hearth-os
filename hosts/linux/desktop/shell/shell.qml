//@ pragma UseQApplication
//@ pragma IconTheme Adwaita

// Hearth Desktop Mode: taskbar, wallpaper, app launcher, notifications, Quick Access, the Hearth menu and
// on-screen keyboard, controller support and touch gestures, on top of labwc.
// Started by labwc's autostart: quickshell -p <share>/desktop/shell
// From a terminal or a key binding: quickshell ipc -p <this folder> call <target> <function>
//   launcher toggle|open|close|section <apps|games>   quick toggle   keyboard open|close|press <button>|tap <key>|state   menu open   settings open|page <name>|close
//   tasks open|tab <processes|performance[:cpu|memory|disk|net|gpu]|startup|details|services|settings>|close|toggle   files open <path>|home|toggle|close
//   devices open|close|toggle|scan   run open|close|toggle   winx open|close|toggle (WinTools.qml)
//   searchbar toggle|open|close|key|type <text>|state (SearchBar.qml, Alt+Space)
//   resmon open|tab <pc|overview|cpu|memory|disk|network|gpu>|select <part>|close|toggle (ResourceMonitor.qml)
//   calendar toggle|open|close   notifications dnd on|off|toggle, clear   desktop menu|close, icons on|off|toggle
//   taskbar activate <1-9>|showDesktop   brightness up|down   media playPause|next|previous|stop
//   record open|close|toggle|start|stop|startStop|state (Recorder.qml)
import QtQuick
import "mac-menus.js" as MacMenus
import "activities.js" as A
import Quickshell
import Quickshell.Io
import "blocks.js" as Blk

ShellRoot {
    // Wallpaper, the top islands, the dock and edge gestures on every screen (Mantel 2026).
    // The islands (Islands.qml) and the dock (Dock.qml) are loaded by file name, so a problem in either can't stop the
    // shell: if one can't load, or the screen is upright, the classic taskbar (Bar.qml: launcher, every app, the Game
    // Mode button) comes up instead, so Desktop Mode always has a working bar, launcher and Game Mode button.
    Variants {
        model: MainScreen.desktops
        delegate: Component {
            Scope {
                id: perScreen
                required property ShellScreen modelData
                readonly property bool primary: MainScreen.isMain(modelData)
                readonly property bool portrait: modelData.height > modelData.width
                Wallpaper { screen: perScreen.modelData; primary: perScreen.primary }
                // Desktop icons (main screen) and the desktop's right-click menu.
                Desktop {
                    screen: modelData
                    primary: MainScreen.isMain(modelData)
                    menu: popMenu
                    dialog: deskDialog
                    addIcons: addIconsLoader
                    settingsApp: settings
                    filesApp: files
                }
                // Made from their files here (not named as types), so a problem in either is caught: both are taken
                // away again and the classic taskbar below comes up instead.
                // Bar layout (Settings › Appearance › Bar and dock): the main bar on its edge (Theme.barEdge) and the
                // floating dock only when the floating app menu is on (Theme.dockFloats); with it off, the main bar
                // holds the apps. A layout change builds both again (live, no restart), so no space stays reserved
                // on the old edge; the classic taskbar is still the fallback for any of them.
                property var islandsWin: null
                property var dockWin: null
                property bool newFailed: false
                property string builtKey: ""
                // the bar's look and, from the desktop editor (drag and drop board 2), the main bar's own edge
                // the TV (desk-09: Screens › The TV ▾): a screen that isn't the main one and that a room sends its picture to
                readonly property bool isTv: !primary && Activities.tvScreens.indexOf(modelData.name) >= 0
                function wantKey() { return (Rise.on ? "rise|" : "") + Theme.barKey + "|" + BarLayout.mainKey + "|" + (perScreen.primary ? "" : Settings.barScreens) + "|" + (perScreen.isTv ? Settings.barTv : ""); }
                function makeNew() {
                    dropNew();
                    // Build anything: a whole-screen desktop that does what the bar and dock do (its guide, menu and
                    // Game Mode) has them away while it's drawn; they come back the moment it isn't.
                    if (perScreen.primary && ScreenLayout.hidesBars && perScreen.screenWin) { builtKey = perScreen.wantKey(); newFailed = false; return; }
                    // Bar and dock › Screens › Main only (desk-09): no bar or dock on the other screens
                    if (!perScreen.primary && Settings.barScreens === "main") { builtKey = perScreen.wantKey(); newFailed = false; return; }
                    // …and The TV › No bar: none on the TV (the picture alone, for watching)
                    if (perScreen.isTv && Settings.barTv === "none") { builtKey = perScreen.wantKey(); newFailed = false; return; }
                    const wantDock = Theme.dockFloats;
                    const ci = Qt.createComponent(Rise.on && !Theme.barVertical ? "RiseBar.qml" : "Islands.qml"), cd = wantDock ? Qt.createComponent("Dock.qml") : null;
                    if (ci.status !== Component.Ready || cd && cd.status !== Component.Ready) {
                        console.warn("Mantel: the top islands or the dock couldn't load; using the classic taskbar: " + (ci.errorString() + " " + (cd ? cd.errorString() : "")).trim());
                        newFailed = true;
                        return;
                    }
                    builtKey = perScreen.wantKey();
                    islandsWin = ci.createObject(perScreen, { screen: perScreen.modelData, primary: perScreen.primary, tvBig: perScreen.isTv && Settings.barTv === "big", menu: popMenu, edge: BarLayout.mainSide(Theme.barEdge), holdsApps: !wantDock && !Theme.appsNowhere });
                    dockWin = wantDock ? cd.createObject(perScreen, { screen: perScreen.modelData, primary: perScreen.primary, menu: popMenu }) : null;
                    if (!islandsWin || wantDock && !dockWin) {
                        console.warn("Mantel: the top islands or the dock couldn't start; using the classic taskbar");
                        dropNew();
                        newFailed = true;
                        return;
                    }
                    newFailed = false;
                    islandsWin.quickOpen = Qt.binding(() => quick.shown);
                    islandsWin.menuOpen = Qt.binding(() => launcher.shown);
                    islandsWin.calendarOpen = Qt.binding(() => calendar.shown);
                    islandsWin.launcherRequested.connect(() => launcher.toggle());
                    islandsWin.menuSearchRequested.connect(() => launcher.openMenuSearch());
                    islandsWin.menuQuery = Qt.binding(() => launcher.menuQuery);
                    if (perScreen.primary) { const w = islandsWin; launcher.barSearch = Qt.binding(() => w.menuSearchShown); }
                    islandsWin.quickRequested.connect(() => quick.toggle());
                    islandsWin.keyboardRequested.connect(() => { if (keyboard.open) pad.closeKeyboard(); else pad.openKeyboard(); });
                    islandsWin.calendarRequested.connect(() => calendar.toggle(perScreen.modelData, false));
                    islandsWin.settingsRequested.connect(page => settings.open(page));
                    if (dockWin) {
                        dockWin.keyboardOpen = Qt.binding(() => keyboard.open === true);
                        dockWin.launcherRequested.connect(() => launcher.toggle());
                    }
                }
                function dropNew() {
                    if (perScreen.primary) launcher.barSearch = false;   // the menu shows its own search field again
                    if (islandsWin) islandsWin.destroy();
                    if (dockWin) dockWin.destroy();
                    islandsWin = null;
                    dockWin = null;
                }
                // Built once your settings are read (at most a few seconds, so the bar always comes up), then again
                // whenever the layout changes (a moment after, so a few quick changes build it once).
                property bool settingsReady: Settings.loaded
                Timer { interval: 4000; running: !perScreen.settingsReady; onTriggered: perScreen.settingsReady = true }
                onSettingsReadyChanged: if (settingsReady && !portrait) makeNew()
                Connections {
                    target: Theme
                    function onBarKeyChanged() { if (perScreen.settingsReady && !perScreen.portrait && !perScreen.newFailed && perScreen.wantKey() !== perScreen.builtKey) rebuild.restart(); }
                }
                Connections {
                    target: Rise
                    function onOnChanged() { if (perScreen.settingsReady && !perScreen.portrait) { perScreen.newFailed = false; rebuild.restart(); } }
                }
                Connections {
                    target: BarLayout
                    function onMainKeyChanged() { if (perScreen.settingsReady && !perScreen.portrait && !perScreen.newFailed && perScreen.wantKey() !== perScreen.builtKey) rebuild.restart(); }
                }
                Connections {
                    target: Settings
                    function onBarScreensChanged() { if (perScreen.settingsReady && !perScreen.portrait && !perScreen.newFailed && perScreen.wantKey() !== perScreen.builtKey) rebuild.restart(); }
                    function onBarTvChanged() { if (perScreen.settingsReady && !perScreen.portrait && !perScreen.newFailed && perScreen.wantKey() !== perScreen.builtKey) rebuild.restart(); }
                }
                // a room's Picture goes to changed (this screen became, or stopped being, the TV)
                onIsTvChanged: if (settingsReady && !portrait && !newFailed && wantKey() !== builtKey) rebuild.restart()
                Timer { id: rebuild; interval: 300; onTriggered: if (!perScreen.portrait && perScreen.wantKey() !== perScreen.builtKey) perScreen.makeNew() }
                onPortraitChanged: { if (portrait) dropNew(); else if (settingsReady) makeNew(); }
                Component.onCompleted: { makeHints(); if (ScreenLayout.loaded) makeScreen(); if (!portrait && settingsReady) makeNew(); }   // the hints first: Console's strip sits at the very bottom, the dock above it
                Component.onDestruction: { dropNew(); if (hintWin) hintWin.destroy(); if (screenWin) screenWin.destroy(); }
                // The classic taskbar: upright screens, and the safe fallback.
                Loader {
                    active: perScreen.portrait || perScreen.newFailed
                    sourceComponent: Component {
                        Bar {
                            screen: perScreen.modelData
                            primary: perScreen.primary
                            menu: popMenu
                            onSettingsRequested: page => settings.open(page)
                            onLauncherRequested: launcher.toggle()
                            onQuickRequested: quick.toggle()
                            onKeyboardRequested: keyboard.open ? pad.closeKeyboard() : pad.openKeyboard()
                            onCalendarRequested: calendar.toggle(perScreen.modelData, portrait)
                        }
                    }
                }
                // Build anything (Screen.qml): your whole-screen desktop on the main screen, under the windows, made from its
                // file so a problem in it only brings Mantel's bar and dock back (ScreenLayout.failed).
                property var screenWin: null
                function makeScreen() {
                    if (screenWin) { screenWin.destroy(); screenWin = null; }
                    if (!perScreen.primary || !ScreenLayout.on || ScreenLayout.failed) return;
                    const c = Qt.createComponent("Screen.qml");
                    if (c.status !== Component.Ready) { console.warn("Mantel: your desktop (Screen.qml) couldn't load (error), the bar and dock stay: " + c.errorString()); ScreenLayout.failed = true; return; }
                    screenWin = c.createObject(perScreen, { screen: perScreen.modelData, launcher: launcher, quick: quick, settingsApp: settings, filesApp: files, powerMenu: powerMenu });
                    if (screenWin) screenWin.editRequested.connect(() => { if (SettingsNav.blocks) SettingsNav.blocks.editScreen(null, "", false); });
                    if (!screenWin) { console.warn("Mantel: your desktop (Screen.qml) couldn't start; the bar and dock stay"); ScreenLayout.failed = true; }
                }
                Connections {
                    target: ScreenLayout
                    function onLiveChanged() { perScreen.makeScreen(); if (perScreen.settingsReady && !perScreen.portrait) perScreen.makeNew(); }
                    function onScreenChanged() { if (!perScreen.screenWin && ScreenLayout.on) { perScreen.makeScreen(); if (perScreen.settingsReady && !perScreen.portrait) perScreen.makeNew(); } }
                    function onFailedChanged() { if (ScreenLayout.failed && perScreen.settingsReady && !perScreen.portrait) perScreen.makeNew(); }
                    function onHidesBarsChanged() { if (perScreen.settingsReady && !perScreen.portrait) perScreen.makeNew(); }
                    function onLoadedChanged() { if (ScreenLayout.loaded) { perScreen.makeScreen(); if (perScreen.settingsReady && !perScreen.portrait) perScreen.makeNew(); } }
                }
                // The controller's button hints (Console: always; other looks: after using the controller).
                property var hintWin: null
                function makeHints() {
                    if (!perScreen.primary) return;
                    const ch = Qt.createComponent("HintStrip.qml");
                    if (ch.status === Component.Ready) hintWin = ch.createObject(perScreen, { screen: perScreen.modelData });
                    else console.warn("Mantel: the controller hints couldn't load: " + ch.errorString());
                }
                // The corners of the screen that do something (Settings.hotCorners); by file name: a problem in it only loses the corners
                Loader { active: Object.keys(Settings.hotCorners || {}).some(k => !!Settings.hotCorners[k]); Component.onCompleted: setSource("HotCorners.qml", { screen: perScreen.modelData }) }
                EdgeSwipes {
                    screen: modelData
                    onSwiped: edge => {
                        if (edge === "right") quick.shown = true;
                        else if (edge === "left") pad.openKeyboard();
                        else launcher.shown = true;
                    }
                }
            }
        }
    }

    Launcher {
        id: launcher
        popMenu: popMenu
        dialog: deskDialog
        onSettingsRequested: settings.open("")
        onPageRequested: p => settings.open(p)
        // An app's menu (right-click, press and hold, X on the controller; the Mantel overhaul, desk-08): its name and
        // where it's from; Open, New window, the app's own actions; Pinned in [this room] ✓, Pin in every room, In the
        // dock, Add it as a block (which block), Show it in another room ›; App settings, Uninstall… (dimmed with why
        // when it came with Hearth OS). Every item does something (red flag 17).
        onMenuRequested: (entry, x, y) => {
            const ex = entry.execString || "";
            const flat = /\bflatpak\b/.test(ex), deb = /\bdistrobox\b/.test(ex) && /hearth-debian/.test(ex);
            const from = flat ? "Flathub · installed" : deb ? "Debian app · installed" : launcher.ours(entry) ? "Hearth · installed" : "Came with Hearth OS";
            const room = Activities.cur, roomName = Activities.name;
            const list = [{ label: "Open", icon: "open", quick: true, run: () => launcher.launch(entry) }];
            const acts = entry.actions ? Array.from(entry.actions).slice(0, 6) : [];
            const newWin = acts.find(a => /^new (window|empty window)$/i.test(a.name || ""));
            list.push({ label: "New window", icon: "window", run: () => { if (newWin) { newWin.execute(); launcher.shown = false; } else launcher.launch(entry); } });
            // The app's own: its .desktop actions, and a photo app's new pictures (hearth-appmenu new-pictures)
            if (/photo|image|picture|gallery/i.test((entry.id || "") + " " + (entry.name || "")) && launcher.newPics.count > 0)
                list.push({ label: "Pictures: " + launcher.newPics.count + " new", icon: "image", hint: "app's own", run: () => launcher.openFolder(launcher.newPics.path) });
            for (const a of acts) if (a !== newWin) list.push({ label: a.name, icon: "open", group: "Jump to", hint: "app's own", run: () => { a.execute(); launcher.shown = false; } });
            list.push({ separator: true });
            const inRoom = Activities.menuPinned(entry.id), every = Activities.pinnedEverywhere(entry.id);
            list.push({ label: "Pinned in " + roomName, checked: inRoom, icon: "pin", short: inRoom ? "Unpin" : "Pin", quick: true, run: () => Activities.setMenuPin(entry.id, !inRoom) });
            list.push({ label: "Pin in every room", checked: every, icon: "pin", run: () => Activities.pinEveryRoom(entry.id, !every) });
            const docked = DeskState.isPinned(entry.id);
            list.push({ label: "In the dock", checked: docked, icon: "grid", run: () => DeskState.togglePin(entry.id) });
            const blk = Blk.blockForApp(entry.id, entry.name, entry.categories ? Array.from(entry.categories).join(";") : "");
            list.push({ label: "Add it as a block", icon: "plus", hint: blk.name, quick: true, short: "Block", run: () => {
                launcher.shown = false;
                if (BlockStore.addBlock(Activities.blocksRoom, "desktop", blk.kind, blk.cfg)) SettingsNav.toast(entry.name + " is on " + roomName + "'s desktop as " + blk.name);
            } });
            const others = Activities.list.filter(r => r.id !== Activities.current);
            list.push(others.length
                ? { label: "Show it in another room", icon: "desktops", sub: others.map(r => ({ label: r.name, checked: Activities.menuPinned(entry.id, r.id), run: () => Activities.setMenuPin(entry.id, !Activities.menuPinned(entry.id, r.id), r.id) })) }
                : { label: "Show it in another room", icon: "desktops", enabled: false, hint: "make a room first", run: () => {} });
            list.push({ separator: true });
            list.push({ label: "App settings", icon: "gear", run: () => { launcher.shown = false; SettingsNav.menuEdit = entry.id; settings.open("menu-editor"); } });
            if (deb) list.push({ label: "Uninstall…", icon: "trash", danger: true, run: () => { launcher.shown = false; settings.open("apps"); } });
            else if (flat) list.push({ label: "Uninstall…", icon: "trash", danger: true, run: () => {
                const scr = launcher.screen;
                launcher.shown = false;
                deskDialog.confirm(scr, "Uninstall " + entry.name + "?", "Your files stay. An app installed for everyone on this PC is removed for everyone (it may ask for your password).",
                    "Uninstall", () => bazaar.uninstall(entry));
            } });
            else list.push({ label: "Uninstall…", icon: "trash", enabled: false, hint: "came with Hearth OS", run: () => {} });
            popMenu.popup(launcher.screen, x, y, { title: entry.name, icon: entry.icon || "", sub: from }, list);
        }
    }
    // ---- Taskbar & desktop: right-click menus, the desktop's small dialogs, the clock's calendar and notifications.
    PopMenu { id: popMenu; Component.onCompleted: DeskState.popMenu = popMenu }
    // The overview for desktop layouts where KWin's isn't there (labwc; Overview.qml, loaded by file name and only once
    // it's asked for, so a problem in it never touches the rest).
    Loader {
        id: overview
        active: false
        source: "Overview.qml"
        onLoaded: {
            item.searchRequested.connect(q => { if (q === "") launcher.shown = true; else launcher.searchFor(q); });
            item.open();
        }
        onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the overview couldn't load (Overview.qml)")
        function toggle() { if (!active) active = true; else if (item) item.toggle(); }
    }
    // What opened the older desktop editor (a Settings app from before the one editor): the bar and dock's Items and panels.
    IpcHandler {
        target: "deskedit"
        function open(screen: string): void { if (barDockEdit.item) barDockEdit.item.open("items"); }
        function close(): void { if (barDockEdit.item) barDockEdit.item.close(); }
        function shown(): bool { return !!barDockEdit.item && barDockEdit.item.shown; }
    }
    // Describe it (DescribeIt.qml, loaded the first time it's asked for)
    Loader {
        id: describe
        active: false
        source: "DescribeIt.qml"
        property string pending: "bar"
        property string ask: ""
        // an app's Describe it (AppBlocks.qml): {app, name, catalog}
        property var pendingApp: null
        onLoaded: {
            if (pendingApp) { const a = pendingApp; pendingApp = null; item.openApp(a.app, a.name, a.catalog); return; }
            item.open(pending); if (ask !== "") { item.text = ask; ask = ""; item.make(); }
        }
        onStatusChanged: if (status === Loader.Error) console.warn("Mantel: Describe it couldn't load (DescribeIt.qml)")
        function openAt(p) { pending = p || "bar"; if (!active) active = true; else if (item) item.open(pending); }
        function openApp(a, n, c) { if (item) item.openApp(a, n, c); else { pendingApp = { app: a, name: n, catalog: c }; active = true; } }
    }
    Connections { target: AppBlocksHub; function onDescribeAsked(a, n, c) { describe.openApp(a, n, c); } }
    // Every Mantel app made of blocks (AppBlocks.qml): Edit layout and its state, for the checks' pictures.
    IpcHandler {
        target: "appblocks"
        function edit(app: string): void { const b = AppBlocksHub.get(app); if (b) b.edit(""); }
        function pick(app: string, id: string): void { const b = AppBlocksHub.get(app); if (b && b.editing) b.picked = id; }
        function done(app: string): void { const b = AppBlocksHub.get(app); if (b) { b.menuShown = false; if (b.editing) b.done(); } }
        // drag and drop board 3 (AppBlocksEditor.qml): a block held at x, y (from the app's Blocks window: "action:share",
        // "pane:details", "make:button", or one already placed, by its id), let go; a part's edge held and moved; Customize
        function hold(app: string, id: string, x: real, y: real): string {
            const b = AppBlocksHub.get(app); const e = b ? b.editorItem : null; if (!e) return "";
            e.raw = Qt.point(e.sx + x * e.k, e.sy + y * e.k);
            if (id.indexOf(":") > 0) e.grabLib(id, Qt.point(x, y)); else e.grabBlock(id, Qt.point(x, y));
            return JSON.stringify({ target: e.target, note: e.note, line: e.lineX >= 0 });
        }
        function barItems(app: string, bar: string): string {
            const b = AppBlocksHub.get(app); const e = b ? b.editorItem : null; if (!e) return "[]";
            const row = b.rowOf(b.parts[bar]); const p = b.draft.parts.find(q => q.id === bar);
            if (!row || !p) return "[]";
            return JSON.stringify(e.visibleKids(row).map(v => ({ name: e.itemName(v.item), x: Math.round(v.cx), y: Math.round(p.y + p.h / 2) })));
        }
        function marks(app: string): string { const b = AppBlocksHub.get(app); return b && b.editorItem ? JSON.stringify(b.editorItem.marksNow()) : "[]"; }
        function letGo(app: string): void { const b = AppBlocksHub.get(app); if (b && b.editorItem) b.editorItem.endDrag(); }
        function size(app: string, id: string, edge: string, dx: real, dy: real): string {
            const b = AppBlocksHub.get(app); const e = b ? b.editorItem : null; if (!e) return "";
            const p = b.draft.parts.find(q => q.id === id); if (!p) return "";
            const ed = {}; ed[edge] = 1;
            const at = edge === "l" ? Qt.point(p.x, p.y + p.h / 2) : edge === "r" ? Qt.point(p.x + p.w, p.y + p.h / 2) : edge === "t" ? Qt.point(p.x + p.w / 2, p.y) : Qt.point(p.x + p.w / 2, p.y + p.h);
            e.raw = Qt.point(e.sx + (at.x + dx) * e.k, e.sy + (at.y + dy) * e.k);
            e.grabPart(id, ed, at); e.movePart(Qt.point(at.x + dx, at.y + dy));
            return JSON.stringify({ note: e.note, guides: e.guides });
        }
        // a part held over a point of the app (the others making room), let go with sizeLetGo; taken away, put back; Describe it
        function move(app: string, id: string, x: real, y: real): string {
            const b = AppBlocksHub.get(app); const e = b ? b.editorItem : null; if (!e) return "";
            const p = b.draft.parts.find(q => q.id === id); if (!p) return "";
            e.raw = Qt.point(e.sx + x * e.k, e.sy + y * e.k);
            e.grabPart(id, null, Qt.point(p.x + p.w / 2, p.y + p.h / 2)); e.movePart(Qt.point(x, y));
            return JSON.stringify({ note: e.note, landing: e.landing, parts: b.draft.parts.filter(q => !q.hidden).map(q => [q.id, q.x, q.y, q.w, q.h]) });
        }
        function takeAway(app: string, id: string): void { const b = AppBlocksHub.get(app); if (b && b.editorItem) b.editorItem.takeAway(id); }
        function putBack(app: string, id: string): void { const b = AppBlocksHub.get(app); if (b && b.editorItem) b.editorItem.putBack(id); }
        function say(app: string, text: string): void { const b = AppBlocksHub.get(app); if (!b) return; b.describeHere(); if (text !== "" && b.editorItem) b.editorItem.sayText(text); }
        function sizeLetGo(app: string): void { const b = AppBlocksHub.get(app); if (b && b.editorItem) b.editorItem.letGoPart(); }
        function customize(app: string, id: string, tab: string): void { const b = AppBlocksHub.get(app); if (b) b.customize(id, tab || "look"); }
        function look(app: string, id: string, json: string): void { const b = AppBlocksHub.get(app); if (b && b.editing) { try { b.setLook(id, JSON.parse(json)); } catch (e) {} } }
        function layers(app: string): void { const b = AppBlocksHub.get(app); if (b && b.editorItem) { b.editorItem.layersShown = !b.editorItem.layersShown; b.editorItem.startShown = false; } }
        function startFrom(app: string): void { const b = AppBlocksHub.get(app); if (b && b.editorItem) { b.editorItem.startShown = !b.editorItem.startShown; b.editorItem.layersShown = false; } }
        function keep(app: string): void { const b = AppBlocksHub.get(app); if (b) b.keepThis(); }
        function tryIt(app: string): void { const b = AppBlocksHub.get(app); if (b) b.tryIt(); }
        function goBack(app: string): void { const b = AppBlocksHub.get(app); if (b) b.goBack(); }
        function cancel(app: string): void { const b = AppBlocksHub.get(app); if (b && (b.editing || b.trying)) b.cancel(); }
        function undo(app: string): void { const b = AppBlocksHub.get(app); if (b) b.undo(); }
        function draft(app: string): string { const b = AppBlocksHub.get(app); return b && b.editing ? JSON.stringify(b.draft) : ""; }
        function partMenu(app: string, id: string): void { const b = AppBlocksHub.get(app); if (b) b.partMenu(id !== "" ? id : (b.defs.length ? b.defs[b.defs.length > 1 ? 1 : 0].id : ""), 160, 140); }
        function menus(app: string): void { const b = AppBlocksHub.get(app); if (b && b.editing) b.openMenus(); }
        function describe(app: string): void { const b = AppBlocksHub.get(app); if (b) b.describe(); }
        function open(): string { return JSON.stringify(Object.keys(AppBlocksHub.open)); }
        // the Settings page shown: its groups as blocks (AppBlocksFlow.qml)
        function flowEdit(): void { const f = AppBlocksHub.flow; if (f) f.edit(""); }
        function flowMenu(): void { const f = AppBlocksHub.flow; if (f) { f.ensureOrig(); f.menuFor = f.orig[0] || ""; f.menuAt = Qt.point(60, (f.col ? f.col.y : 0) + 30); f.menuShown = f.menuFor !== ""; } }
        function flowDone(): void { const f = AppBlocksHub.flow; if (f) f.done(); }
        function flowState(): string { const f = AppBlocksHub.flow; if (!f) return JSON.stringify({ open: false }); f.ensureOrig(); return JSON.stringify({ open: true, page: f.pid, groups: f.orig, editing: f.editing, kept: f.saved !== undefined }); }
        function state(app: string): string {
            const b = AppBlocksHub.get(app);
            if (!b) return JSON.stringify({ open: false });
            return JSON.stringify({ open: true, page: b.pageId, mode: b.mode, editing: b.editing, trying: b.trying, picked: b.picked, unreadable: b.unreadable,
                                    editor: !!b.editorItem, said: b.editorItem ? b.editorItem.said : "", customize: b.customizeFor, added: b.effAdded.map(x => x.id + ":" + x.kind + ":" + (x.in || "window")),
                                    looks: Object.keys(b.effLooks), lib: b.editorItem ? b.editorItem.lib.length : 0, bars: b.barIds, actions: b.actions.map(a => a.id),
                                    blocks: b.defs.map(d => d.id), parts: Object.keys(b.parts).filter(k => !!b.parts[k]),
                                    hidden: b.placed.filter(p => p.hidden).map(p => p.id), menus: b.menus.map(m => m.id),
                                    layoutItems: b.menuItems().map(i => i.label) });
        }
    }
    // Build anything: the first start's "How do you want your desktop?" (once, on a new install) and your desktop's IPC.
    // (edited in the Blocks editor like everything else: BlockEditor.qml's whole-screen layouts, ScreenEdit.qml)
    FirstStart {
        id: firstStart
        settingsApp: settings
        readonly property bool due: ScreenLayout.loaded && Settings.loaded && !ScreenLayout.chosen && !ScreenLayout.unreadable && Settings.defaultsGen === 2
        onDueChanged: if (due) open()
    }
    IpcHandler {
        target: "screen"
        function use(name: string): void { ScreenLayout.use(name); }
        function mantel(): void { ScreenLayout.useMantel(); }
        function firstStart(): void { firstStart.open(); }
        function guide(): void { ScreenLayout.guideAsk++; }
        // the Blocks editor on it: your desktop as it is, a ready-made one, or nothing
        function edit(): void { if (SettingsNav.blocks) SettingsNav.blocks.editScreen(null, "", false); }
        function editReady(name: string): void { if (SettingsNav.blocks) SettingsNav.blocks.editReadyScreen(name); }
        // Settings › AI › Test it › Show it: a screen your AI made, opened in the editor; nothing is kept unless Keep this
        function editJson(text: string, title: string): void { let o = null; try { o = JSON.parse(text); } catch (e) {} if (o && SettingsNav.blocks) SettingsNav.blocks.editScreen(o, title, false); }
        function editNothing(): void { if (SettingsNav.blocks) SettingsNav.blocks.editScreen(SettingsNav.blocks.noScreen, "Start from nothing", false); }
        // the lock screen's
        function editLock(): void { if (SettingsNav.blocks) SettingsNav.blocks.startEdit("", "", "", "lock"); }
        function editorSay(text: string): void { if (SettingsNav.blockEditor) SettingsNav.blockEditor.askScreen(text); }
        function editorClose(): void { if (SettingsNav.blocks) SettingsNav.blocks.stopEdit(); }
        function editorState(): string { const e = SettingsNav.blockEditor; return JSON.stringify(e ? Object.assign({ shown: true, surf: e.surf, picked: e.picked }, e.screenState() || {}) : { shown: false }); }
        function state(): string { return JSON.stringify({ on: ScreenLayout.on, from: ScreenLayout.from, chosen: ScreenLayout.chosen, failed: ScreenLayout.failed, hidesBars: ScreenLayout.hidesBars, drawn: ScreenLayout.drawn }); }
    }
    IpcHandler {
        target: "describe"
        // Describe it is part of Blocks (the owner, Dec 22): each part opens its editor with the box ready to type in.
        // (`ask` below still draws the older whole-screen one, for a feature in quick settings and the checks.)
        function open(part: string): void {
            if (["block", "blocks", "desktop", "screen", "calendar", "today"].indexOf(part) >= 0 && SettingsNav.blocks) SettingsNav.blocks.say("", part === "calendar" || part === "today" ? "today" : "");
            else if (["bar", "dock", "panel", "menu"].indexOf(part) >= 0 && barDockEdit.item) barDockEdit.item.sayOpen("");
            else describe.openAt(part);
        }
        // For checks and for apps that open it with words already typed: opens at PART and asks your AI.
        function ask(part: string, text: string): void { if (describe.item) { describe.openAt(part); describe.item.text = text; describe.item.make(); } else { describe.ask = text; describe.openAt(part); } }
        function close(): void { if (describe.item) describe.item.close(); }
        // Cancel while it waits for your AI, and what it's doing (for checks): busy, seconds waited, who's answering.
        function cancel(): void { if (describe.item) describe.item.cancel(); }
        function state(): string { return describe.item ? JSON.stringify({ shown: describe.item.shown, busy: describe.item.busy, waited: describe.item.waited, wait: describe.item.wait, line: describe.item.waitLine, error: describe.item.error }) : "{}"; }
    }
    IpcHandler {
        target: "overview"
        function toggle(): void { overview.toggle(); }
        function close(): void { if (overview.item) overview.item.close(); }
        function shown(): bool { return !!overview.item && overview.item.shown; }
    }
    DeskDialog { id: deskDialog }
    // Desktop › right-click › Add icons… (made when first opened)
    Loader { id: addIconsLoader; active: false; source: "AddIcons.qml" }
    IpcHandler {
        target: "addicons"
        function open(): void { if (DeskState.mainDesktop) DeskState.mainDesktop.showAddIcons(); }
        function press(id: string): void { const a = addIconsLoader.item; if (a) a.press(a.tiles.find(t => t.id === id)); }
        function state(): string { const a = addIconsLoader.item; return JSON.stringify(a ? { shown: a.shown, tiles: a.tiles.length, on: Object.keys(a.placed), problem: a.problem } : { shown: false }); }
        function menu(): void { if (DeskState.mainDesktop) DeskState.mainDesktop.backgroundMenu(700, 300); }
        function close(): void { if (addIconsLoader.item) addIconsLoader.item.close(); popMenu.close(); }
    }
    NotifySheet { id: calendar }   // the Mantel overhaul (desk-07, hand-5): notifications and Today in one sheet (ClockPanel.qml before it)
    Binding { target: DeskState; property: "menuShown"; value: launcher.shown || quick.shown }
    Binding { target: DeskState; property: "overlayShown"; value: popMenu.shown || deskDialog.shown || calendar.shown || (!!addIconsLoader.item && addIconsLoader.item.shown) }
    // ---- end taskbar & desktop
    Notifications {}
    SessionRestore {}
    QuickAccess {
        id: quick
        mouseOn: pad.mouseOn
        nightAvailable: night.available || night.kwin
        onMouseToggled: enable => pad.setMouse(enable)
        onKeyboardRequested: pad.openKeyboard()
        onSettingsRequested: settings.open("")
        onPageRequested: p => settings.open(p)
        onLockRequested: lockScreen.lock()
        onPowerRequested: powerMenu.open()
    }
    RadialMenu { id: radial; mouseOn: pad.mouseOn; quick: quick; launcher: launcher; power: powerMenu; onPageRequested: p => settings.open(p) }
    Keyboard { id: keyboard }
    // A Mantel from the Hearth Store runs from its own folder, but Hearth OS's shortcuts (Super, Super+V, …) and apps
    // call `quickshell ipc -p $NIMBUS_SHARE/desktop/shell`, which Quickshell finds by that folder's name
    // (<run>/quickshell/by-path/<md5 of its shell.qml>). So this copy answers to that name too: the name points at this
    // copy's own (by-shell) folder. The built-in Mantel puts its own back whenever it runs, so nothing is left wrong.
    Process {
        id: ipcAlias
        readonly property string own: Quickshell.shellDir.replace(/\/$/, "") + "/shell.qml"
        readonly property string builtIn: (Quickshell.env("NIMBUS_SHARE") || "/usr/local/share/nimbus").replace(/\/$/, "") + "/desktop/shell/shell.qml"
        command: ["sh", "-c", 'd="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/quickshell/by-path"; t=$(readlink "$d/$1") || exit 0; [ -n "$t" ] && [ "$1" != "$2" ] && ln -sfn "$t" "$d/$2"', "sh", Qt.md5(own), Qt.md5(builtIn)]
    }
    Timer { interval: 3000; running: ipcAlias.own !== ipcAlias.builtIn; onTriggered: ipcAlias.running = true }

    Help { id: help }
    SettingsApp { id: settings }
    // Mantel on KWin: a window menu's More actions › "Special window settings…" opens Window rules for that window.
    Connections {
        target: WinList
        function onWindowRulesAsked(info) { settings.openWindowRules(info); }
    }
    // ---- Bazaar (Hearth OS's app store; Hearth's own store, AppStore.qml, is archived: docs/ARCHIVED.md) and
    // clipboard history (Super+V). The IPC target "apps" (older Apps links, keybinds) opens Bazaar; "clipboard" is inside.
    Scope {
        id: bazaar
        readonly property string helper: decodeURIComponent(Qt.resolvedUrl("hearth-flatpak").toString().replace(/^file:\/\//, ""))
        property string removing: ""
        function open() { if (!opener.running) opener.running = true; }
        function uninstall(entry) {
            const m = /\bflatpak\b.*?\brun\b.*?\s([A-Za-z0-9_-]+(\.[A-Za-z0-9_-]+){2,})(\s|$)/.exec(entry.execString || "");
            const id = m ? m[1] : String(entry.id || "").replace(/\.desktop$/, "");
            if (remover.running) { SettingsNav.toast("Still removing " + removing); return; }
            removing = entry.name;
            remover.command = ["python3", helper, "remove", id];
            remover.running = true;
        }
        Process {
            id: opener
            command: ["python3", bazaar.helper, "open-bazaar"]
            stdout: StdioCollector {
                onStreamFinished: {
                    const err = text.split("\n").find(l => l.startsWith("error: "));
                    if (err) SettingsNav.toast(err.slice(7));
                }
            }
        }
        Process {
            id: remover
            stdout: StdioCollector {
                onStreamFinished: {
                    const err = text.split("\n").find(l => l.startsWith("error: "));
                    SettingsNav.toast(err ? "Couldn't uninstall " + bazaar.removing + ": " + err.slice(7) : bazaar.removing + " was uninstalled");
                }
            }
        }
        IpcHandler {
            target: "apps"
            function open(): void { bazaar.open(); }
            function page(name: string): void { bazaar.open(); }
            function app(id: string): void { bazaar.open(); }
            function toggle(): void { bazaar.open(); }
            function close(): void {}
        }
    }
    DebInstaller { id: debInstaller }
    // Clipboard history (Super+V), the volume mixer and snap layouts (Super+Z), Hearth 1.10: loaded by file name, so a
    // problem in one only loses that popup, never the shell.
    Loader { source: "Clipboard.qml" }
    Loader { source: "Mixer.qml" }
    Loader { source: "SnapLayouts.qml" }
    // Force close a frozen window (Ctrl+Alt+Esc, KWin only): loaded by file name like the rest here.
    Loader { source: "ForceClose.qml" }
    Loader { source: "ScreenSwitcher.qml" }   // Super+P (1.14)
    // Recording the screen (Recorder.qml, hearth-record) and the capture dot that shows whenever the screen is being
    // recorded or someone is connected with Remote desktop (CaptureIndicator.qml, hearth-vnc). Loaded by file name: a
    // problem in either only loses it.
    Loader { source: "Recorder.qml" }
    Loader { source: "CaptureIndicator.qml" }
    // Discord (Discord.qml): the bar's button, its small window and chooser; IPC targets "discord" and "friends". Loaded
    // separately like MediaKeys, so a problem in it only loses Discord, never the shell.
    Loader { source: "Discord.qml" }
    // "Pick your browser" (1.12): once after updating, Hearth Browser or Google Chrome. Loaded by file name like Discord.
    Loader { source: "BrowserPick.qml" }
    // ---- end Apps / clipboard
    TaskManager { id: tasks }
    // System Restore and Reliability history (docs/SYSTEM-RESTORE.md): loaded separately like Discord, so a problem in
    // either only loses that window. IPC targets "restore" and "reliability" (hearth-restore, hearth-reliability).
    Loader { source: "Restore.qml" }
    Loader { source: "Reliability.qml" }
    Loader { source: "RiseDraw.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: drawing on the screen (RiseDraw.qml) couldn't load") }
    Loader { source: "RiseLook.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the new Hearth look's settings (RiseLook.qml) couldn't load") }
    Loader { source: "Routines.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: Routines (Routines.qml) couldn't load") }
    Loader { source: "SidePanel.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the side panel (SidePanel.qml) couldn't load") }
    Loader { source: "GnomeTools.qml" }          // the GNOME theme's Tweaks and Extensions
    // 1.14: Hearth Capture (Hearth's own screenshot tool, in place of Spectacle) and Hearth's own password prompt (its
    // polkit agent; hearth-polkit-fallback starts the classic one when this isn't registered). Loaded by file name, so a
    // problem in either (or a Quickshell without its Polkit module) only loses that one.
    Loader { source: "Capture.qml" }
    // 1.14: SSH and GPG passphrases in Hearth's look (hearth-askpass, pinentry-hearth): by file name too; without it
    // they ask the classic way.
    Loader { source: "AskPass.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the SSH/GPG passphrase prompt (AskPass.qml) couldn't load; the classic askpass and pinentry ask") }
    Loader { active: Quickshell.env("HEARTH_POLKIT") !== "classic"; source: "PolkitPrompt.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the password prompt (PolkitPrompt.qml) couldn't load; the classic agent asks (hearth-polkit-fallback)") }
    // 1.11: the shell watches its own memory and CPU (hearth-shell-health) and refreshes itself only while nobody is
    // looking and none of its own windows (Settings, Task Manager, Files) is open.
    Loader { source: "ShellHealth.qml"; onLoaded: item.inUse = Qt.binding(() => settings.shown || tasks.shown || files.shown) }
    Loader { source: "SpaceWatch.qml"; onLoaded: { item.dialog = deskDialog; item.openStorage = () => settings.open("storage"); item.openRestorePoints = () => settings.open("restore-points"); } }   // 1.11: main drive almost full
    Loader { source: "StoreWatch.qml"; onLoaded: item.openStore = part => settings.open("store:" + part) }   // 1.14: app updates notice
    Loader { active: !!Quickshell.env("HEARTH_CHECKS"); source: "GlassMotionDemo.qml" }   // CI's pictures of Liquid Glass's motion only
    Loader { source: "FireboxLink.qml" }   // Liquid Glass: Settings › Personalization › Glass › Blur, for Firebox too
    Loader { source: "BatteryWatch.qml" }   // 1.11: low battery warnings, then hibernate (where proven) or a clean shutdown
    // 1.14: once the desktop has settled, tells you once if Screen power saving was turned off by itself on this laptop
    // (hearth-screen-psr notice: Alder Lake-N / Twin Lake screens can freeze with it; Settings › Display turns it back on).
    Timer { interval: 45000; running: true; onTriggered: Quickshell.execDetached(["sh", "-c", "[ -x /usr/libexec/nimbus/hearth-screen-psr ] && exec python3 /usr/libexec/nimbus/hearth-screen-psr notice >/dev/null 2>&1 || true"]) }
    // 1.14, more of KDE's System Settings (docs/SETTINGS-MORE-1.14.md): push to talk, firmware and out-of-memory notices,
    // drives and USB devices plugged in, the Welcome screen after an update, the splash after signing in. Each loaded by
    // file name, so a problem in one only loses that one; none of them can hold the desktop up.
    Loader { source: "PushToTalk.qml" }
    Loader { source: "FirmwareWatch.qml"; onLoaded: item.settings = settings }
    Loader { source: "OomWatch.qml"; onLoaded: { item.dialog = deskDialog; item.settings = settings; } }
    Loader { source: "DeviceWatch.qml"; onLoaded: { item.dialog = deskDialog; item.settings = settings; item.openFiles = p => files.open(p); } }
    Loader { source: "Welcome.qml"; onLoaded: item.settings = settings }
    Loader { source: "SigninSplash.qml" }
    Loader { source: "BtReceive.qml"; onLoaded: item.settings = settings }   // 1.14: receiving files over Bluetooth (off until you turn it on)
    Loader { source: "InkWatch.qml"; onLoaded: item.settings = settings }    // 1.14: ink or toner running low
    Loader { source: "OldFilesWatch.qml"; onLoaded: item.settings = settings }    // red flag 9: what a move put aside, never deleted by itself
    // Device Manager, the Run box (Super+R) and the Super+X menu (WinTools.qml): loaded by file name, so a problem in
    // them only loses those three, never the shell.
    Loader {
        source: "WinTools.qml"
        onLoaded: item.wire({ tasks: tasks, files: files, settings: settings, launcher: launcher, lockScreen: lockScreen })
        onStatusChanged: if (status === Loader.Error) console.warn("Mantel: Device Manager, Run and the Super+X menu (WinTools.qml) couldn't load")
    }
    // The search bar (1.14, Alt+Space, like KRunner: SearchBar.qml): loaded by file name, so a problem in it only loses
    // the bar, never the shell. IPC target "searchbar".
    Loader {
        source: "SearchBar.qml"
        onLoaded: item.wire({ launcher: launcher })
        onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the search bar (SearchBar.qml) couldn't load")
    }
    // Resource Monitor (docs/RESOURCE-MONITOR.md): loaded by file name, so a problem in it only loses that window, never
    // the shell. IPC target "resmon" (hearth-resmon).
    Loader { source: "ResourceMonitor.qml" }
    // Desktop widgets and Activities (1.14, docs/WIDGETS.md): loaded by file name, so a problem in them only loses
    // widgets and activities, never the shell. IPC targets "widgets" and "activities".
    Loader { source: "Widgets.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: desktop widgets (Widgets.qml) couldn't load") }
    // the Mantel overhaul: each room's own desktop of blocks (the one block system); a problem here only loses the blocks
    Loader { source: "Blocks.qml"; onLoaded: { item.launcher = launcher; item.quick = quick; item.filesApp = files; item.powerMenu = powerMenu; } onStatusChanged: if (status === Loader.Error) console.warn("Mantel: a room's blocks (Blocks.qml) couldn't load; the 1.14 widgets draw the desktop") }
    // Firehold (a hidden preview of the 2.0 desktop: Couch and Desk, Firehold.qml): nothing of it shows or runs until it's
    // unlocked. Loaded by file name, so a problem in it only loses Firehold, never Desktop Mode or Game Mode.
    Loader {
        source: "Firehold.qml"
        onLoaded: item.wire({ pad: pad, quick: quick, settingsApp: settings, keyboard: keyboard })
        onStatusChanged: if (status === Loader.Error) console.warn("Mantel: Firehold (Firehold.qml) couldn't load")
    }
    FileManager { id: files }
    FilesIpc { get: () => files; peek: () => files }
    VolumeOsd { id: osd }
    // 1.14: Caps Lock, Num Lock, the keyboard layout and the microphone (SystemOsd.qml), and the extra
    // panels (ExtraPanels.qml) with the bar and dock editor (BarDockEdit.qml): loaded by file name, so a problem in one only loses it.
    Loader { source: "SystemOsd.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the keyboard and microphone messages (SystemOsd.qml) couldn't load") }
    // Dwell click's ring (Settings › Accessibility, hearth-dwell): only does anything on KWin while it's turned on (Firebox draws its own).
    Loader { source: "Dwell.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: dwell click (Dwell.qml) couldn't load") }
    // The overhaul's bar and dock editor (desk-09), by file name: a problem there only loses the editor
    Loader { id: barDockEdit; source: "BarDockEdit.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: the bar and dock editor (BarDockEdit.qml) couldn't load") }
    Loader { source: "ExtraPanels.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: extra panels (ExtraPanels.qml) couldn't load") }
    // The media keys (MPRIS) and turning the screen off / sleeping when idle: loaded separately, so a Quickshell
    // without one of these services only loses that.
    Loader { source: "MediaKeys.qml" }
    Loader { source: "IdlePower.qml" }
    PowerMenu { id: powerMenu }
    // 1.14: the keyboard's lights following the accent (off unless you turn it on) and "Log out?" (Settings › Startup):
    // loaded by file name, so a problem in one only loses it (Log out then works as before).
    Loader { id: kbdLights; source: "KbdLights.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: keyboard lights (KbdLights.qml) couldn't load") }
    Loader { source: "LeaveConfirm.qml"; onStatusChanged: if (status === Loader.Error) console.warn("Mantel: Log out? (LeaveConfirm.qml) couldn't load") }
    Lock { id: lockScreen }
    LiveWelcome { id: liveWelcome; settingsApp: settings }
    SteamFallback { id: steamFallback }   // "Steam Game Mode didn't start" with "Try Steam Game Mode again"
    // Why Desktop Mode started the way it did (1.14: KDE Plasma / GNOME retired), once; loaded by file name, so a
    // problem in it never costs the shell.
    Loader { source: "DesktopNotice.qml"; onLoaded: item.settingsApp = settings }
    // Not on Firebox though Use Firebox is on: a notification saying why; and Hearth's own window frames (OwnFrames.qml)
    Loader { source: "FireboxWatch.qml"; onLoaded: item.settingsApp = settings }
    Pad {
        id: pad
        settings: settings
        tasks: tasks
        files: files
        powerMenu: powerMenu
        liveWelcome: liveWelcome
        steamFallback: steamFallback
        launcher: launcher
        quick: quick
        radial: radial
        keyboard: keyboard
        help: help
        overview: overview
    }

    // Night light: warm the screen in the evening (Settings › Display: on/off, how warm, when; Settings is the one
    // source of truth). Under labwc wlsunset does it (if installed); under KWin (HEARTH_WM=kwin) KWin's own Night
    // Light, set from the same settings by hearth-screens night (docs/SCREENS.md).
    Scope {
        id: night
        readonly property bool kwin: Quickshell.env("HEARTH_WM") === "kwin"
        property bool available: false
        Process {
            command: ["sh", "-c", "command -v wlsunset"]
            running: !night.kwin
            onExited: code => night.available = code === 0
        }
        Process {
            // (Rooms: a room with "Night light in this room" has it on while you're in it, on your times.)
            running: !night.kwin && night.available && (Settings.nightLight || SettingsNav.roomNight)
            // Sunset to sunrise at your place (-l/-L); otherwise your times; -d the fade (Settings.nightFade minutes).
            command: Settings.nightMode === "always"
                ? ["wlsunset", "-t", String(Settings.nightTemp), "-T", String(Settings.nightTemp + 1), "-S", "00:00", "-s", "00:01", "-d", "60"]
                : Settings.nightMode === "location" && Settings.nightPlace !== ""
                ? ["wlsunset", "-t", String(Settings.nightTemp), "-T", "6500", "-l", String(Settings.nightLat), "-L", String(Settings.nightLon), "-d", String(Math.max(1, Settings.nightFade) * 60)]
                : ["wlsunset", "-t", String(Settings.nightTemp), "-T", "6500", "-S", Settings.nightTo, "-s", Settings.nightFrom, "-d", String(Math.max(1, Settings.nightFade) * 60)]
        }
        // KWin: whenever one of them changes (and once Settings has loaded), KWin's Night Light is set to match.
        readonly property string want: [Settings.loaded, Settings.nightLight, Settings.nightTemp, Settings.nightMode, Settings.nightFrom, Settings.nightTo,
            Settings.nightPlace, Settings.nightLat, Settings.nightLon, Settings.nightFade].join("|")
        onWantChanged: if (kwin && Settings.loaded) kwinNight.restart()
        Timer { id: kwinNight; interval: 400; onTriggered: Quickshell.execDetached(["python3", Quickshell.shellDir + "/hearth-screens", "night",
            JSON.stringify({ nightLight: Settings.nightLight, nightTemp: Settings.nightTemp, nightMode: Settings.nightMode, nightFrom: Settings.nightFrom, nightTo: Settings.nightTo,
                             nightPlace: Settings.nightPlace, nightLat: Settings.nightLat, nightLon: Settings.nightLon, nightFade: Settings.nightFade })]) }
    }

    // Auto-brightness (Settings › Display, a laptop with a light sensor; off until turned on): hearth-screens autobright
    // reads iio-sensor-proxy while screens.json says so and ends by itself when it's turned off or can't (logged).
    // Nothing at start depends on it.
    Scope {
        id: autoBright
        property bool on: false
        FileView {
            path: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/screens.json"
            watchChanges: true
            onFileChanged: reload()
            onLoaded: { try { autoBright.on = JSON.parse(text()).autoBrightness === true; } catch (e) { autoBright.on = false; } }
            onLoadFailed: autoBright.on = false
        }
        Process { running: autoBright.on; command: ["python3", Quickshell.shellDir + "/hearth-screens", "autobright"] }
    }

    // A screen that comes back (the owner's TV, Nov 27: it sleeps or changes input, comes back at its own 4K 60 Hz and his
    // 2560 × 1440 at 120 Hz was gone): his kept screen settings are put back on it, as at the start (hearth-screens
    // restore). On unless "Put my screen settings back when the TV reconnects" is off (Settings › Display,
    // screens.json reconnectRestore). Waits 3 s for the screen to settle; never more than once every 10 s.
    Scope {
        id: reconnect
        property bool on: true
        property var names: []
        property double last: 0
        FileView {
            path: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/screens.json"
            watchChanges: true
            onFileChanged: reload()
            onLoaded: { try { reconnect.on = JSON.parse(text()).reconnectRestore !== false; } catch (e) { reconnect.on = true; } }
        }
        function seen() { const n = []; for (let i = 0; i < Quickshell.screens.length; i++) n.push(Quickshell.screens[i].name); return n; }
        Component.onCompleted: names = seen()
        Connections {
            target: Quickshell
            function onScreensChanged() {
                const now = reconnect.seen();
                const back = now.some(n => reconnect.names.indexOf(n) < 0);
                reconnect.names = now;
                if (back && reconnect.on && Date.now() - reconnect.last > 10000) settle.restart();
            }
        }
        Timer { id: settle; interval: 3000; onTriggered: { reconnect.last = Date.now(); putBack.running = true; } }
        Process { id: putBack; command: ["python3", Quickshell.shellDir + "/hearth-screens", "restore", "reconnect"] }
    }

    Component.onCompleted: {
        SettingsNav.pad = pad; SettingsNav.help = help;
        // The file index on the hearth-search in use now (this Mantel's), started again if it had crashed and the
        // system had given up on it (the owner's PC, Dec 8, 2026). Never waited for; it skips itself when indexing is off.
        Quickshell.execDetached(["python3", Quickshell.shellDir + "/hearth-search", "start"]);
        console.info("Mantel: loaded in " + (Date.now() - loadStartedAt) + " ms (" + (Quickshell.env("HEARTH_WM") || "labwc") + ")");
    }
    // 1.14: "Mantel is up", for nimbus-session's safe start on KWin (run_kwin waits for $XDG_RUNTIME_DIR/hearth-shell-up and
    // opens Mantel on labwc instead when it doesn't come): written once the shell has been running for 3 seconds.
    // How long Mantel took (the Ally's Firehold start was slower than KWin's: the log says where the time went):
    // when this file started being read, when it was all loaded, and when "up" was written.
    readonly property double loadStartedAt: Date.now()
    Timer { interval: 3000; running: true; onTriggered: { console.info("Mantel: up " + (Date.now() - loadStartedAt) + " ms after it started loading"); Quickshell.execDetached(["sh", "-c", ': > "${XDG_RUNTIME_DIR:-/tmp}/hearth-shell-up"']); Quickshell.execDetached(["sh", Quickshell.shellDir + "/hearth-mantel-answer", Quickshell.shellDir]); Quickshell.execDetached(["sh", "-c", 'python3 "$1/hearth-store-units" >/dev/null 2>&1 || true', "sh", Quickshell.shellDir]); Quickshell.execDetached(["sh", "-c", 'sh "$1/hearth-link-desktop-env" >/dev/null 2>&1 || true', "sh", Quickshell.shellDir]); } }
    // labwc's key bindings for the volume and power keys (a backup for what hearth-buttons can't read).
    IpcHandler {
        target: "buttons"
        function up(): void { Buttons.volume(1, false); }
        function down(): void { Buttons.volume(-1, false); }
        function mute(): void { Buttons.mute(false); }
        function power(): void { Buttons.power("short", false); }
    }
    IpcHandler {
        target: "lock"
        function lock(): void { lockScreen.lock(); }
        function state(): string { return JSON.stringify({ locked: lockScreen.locked }); }
    }
    // Where the keys go (checks: kwin-windows.yml types into each panel with a real keyboard).
    IpcHandler {
        target: "focus"
        function state(): string {
            return JSON.stringify({ launcher: { shown: launcher.shown, typed: launcher.typedText || "" },
                                    quick: { shown: quick.shown, current: quick.current || "" },
                                    settings: { shown: settings.shown, query: settings.query || "" } });
        }
    }
    IpcHandler {
        target: "brightness"
        function up(): void { osd.brightness(true); }
        function down(): void { osd.brightness(false); }
    }
    IpcHandler {
        target: "taskbar"
        // Super+1–9 (rooms-fully-custom board 2): with more than one room it walks into the Nth room ("Super+2 walks into
        // Couch"), and Super+Ctrl+Alt+1–9 opens the bar's Nth app; with one room (or rooms off) it's the bar's Nth app as before.
        function activate(n: int): void {
            if (Activities.many && !Settings.roomsOff && Activities.switching.superKeys !== false) { const id = A.nth(Activities.list, n); if (id) Activities.switchTo(id); return; }
            if (DeskState.mainBar) DeskState.mainBar.activateNth(n);
        }
        function app(n: int): void { if (DeskState.mainBar) DeskState.mainBar.activateNth(n); }
        function showDesktop(): void { if (DeskState.riseBar) DeskState.riseBar.toggleDash(); else if (DeskState.mainBar) DeskState.mainBar.toggleShowDesktop(); }   // Super+D: the dashboard in the new Hearth look and the Android style
    }
    // The new Hearth look's and the Android style's bar (RiseBar.qml): the dashboard, and a swell shown for pictures and checks
    IpcHandler {
        target: "rise"
        function open(): void { if (DeskState.riseBar) DeskState.riseBar.show(); }
        function close(): void { if (DeskState.riseBar) DeskState.riseBar.hide(); }
        function toggle(): void { if (DeskState.riseBar) DeskState.riseBar.toggleDash(); }
        function swell(kind: string, json: string): void { let o = {}; try { o = JSON.parse(json || "{}"); } catch (e) {} if (DeskState.riseBar) { DeskState.riseBar.started = true; DeskState.riseBar.swellFor(kind, o); } }
        function state(): string { const b = DeskState.riseBar; return JSON.stringify(b ? { open: b.open, swell: b.swell, up: Math.round(b.up), colors: Rise.c, wall: Rise.wall } : {}); }
    }
    IpcHandler {
        target: "live"
        function welcome(): void { liveWelcome.shown = true; }
        function install(): void { liveWelcome.choose(); }
        function close(): void { liveWelcome.shown = false; }
    }
    IpcHandler {
        target: "power"
        function menu(): void { powerMenu.open(); }
        function close(): void { powerMenu.shown = false; }
    }
    IpcHandler {
        target: "settings"
        function open(): void { settings.open(""); }
        function page(name: string): void { settings.open(name); }
        // Settings › Hearth › Rooms on one of its views (Rooms, fully customizable): overview | room | every | editor | rules |
        // details, on ROOM (an id or name; "" the one you're in); ROW: a board 1 row opened ("settings rooms room couch display")
        function rooms(view: string, room: string, row: string): void {
            if (row === "-") row = "";
            const r = Activities.list.find(a => a.id === room || a.name === room);
            SettingsNav.roomsAt = r ? r.id : "";
            SettingsNav.roomsRow = row;
            if (!settings.shown || settings.page !== "rooms") settings.open("rooms");
            SettingsNav.roomsView = view;
        }
        // Scroll the open page to Y px (-1: its end), so CI's pictures show what's below the fold (desk-05's Its own look)
        function scroll(y: int): string { SettingsNav.scrollTo = y; SettingsNav.scrollAt = Date.now(); return "ok"; }
        // Window rules for a window's app, as its menu's "Special window settings…" opens them (checks).
        function windowRules(wmclass: string, title: string): void { settings.openWindowRules({ wmclass: wmclass, title: title }); }
        function state(): string { return JSON.stringify({ shown: settings.shown, page: settings.page, ruleFor: SettingsNav.ruleFor }); }
        function close(): void { settings.close(); }
        function toggle(): void { settings.toggle(); }
        // One of Settings' own keys (Settings.keys), as Settings itself would change it: for scripts and CI's pictures
        // ("settings set look steam", "settings set mode light"). Anything else is refused and says so.
        function set(key: string, value: string): string {
            if (Settings.keys.indexOf(key) < 0) return "no such setting: " + key;
            let v = value;
            try { v = JSON.parse(value); } catch (e) {}
            Settings[key] = v;
            return "ok";
        }
        // 1.14: which look Settings shows, as if the controller (pad) or the mouse (mouse) was used last (checks).
        // One tap on Settings › About's version (SettingsNav.tapVersion: seven in a row unlock the hidden preview).
        function tapversion(): void { SettingsNav.tapVersion(); }
        function look(kind: string): void { if (kind === "pad") SettingsNav.padUsed(); else { SettingsNav.padAt = 0; SettingsNav.input = "mouse"; } }
    }
    IpcHandler {   // a whole theme's right-click menu (ThemeMenus.qml): "bar", "dock" or "desktop"
        target: "thememenu"
        function popup(kind: string): string { return ThemeMenus.popup(kind); }
        function hide(): void { popMenu.shown = false; }
    }
    IpcHandler {   // the Mac theme's menu bar: opens one of its menus (file, edit, view, go, window, help) and says what's in it
        target: "macmenus"
        function open(which: string): string {
            const b = DeskState.appMenus;
            if (!b || !b.mac || !b.wanted) return "not there";
            b.openMenu(which, b);
            return MacMenus.rows(which, b.macState).filter(r => r[3] !== "sep").map(r => r[0]).join(", ");
        }
    }
    IpcHandler {
        target: "tasks"
        function open(): void { tasks.open(""); }
        function tab(name: string): void { tasks.open(name); }
        function close(): void { tasks.close(); }
        function toggle(): void { tasks.toggle(); }
        function menu(): void { tasks.menu(); }
        function search(q: string): void { tasks.search(q); }
    }
    IpcHandler {
        target: "files"
        function open(path: string): void { files.open(path); }
        function home(): void { files.open(Quickshell.env("HOME")); }
        // Files' Home made of blocks (desk-10): its editor, with the gallery ("true") or without; what it shows
        function editHome(gallery: string): void { files.editHome(gallery === "true"); }
        function homeState(): string { return files.homeState(); }
        function toggle(): void { files.toggle(); }
        function close(): void { files.close(); }
    }
    IpcHandler {
        target: "launcher"
        // Super (and Super+Space): the app menu. The Hearth menu ring is for the controller (Guide) only (the owner,
        // Dec 1, 2026: "Ring is only for Controller users not keyboard and mouse users").
        function toggle(): void { launcher.toggle(); }
        function open(): void { launcher.shown = true; }
        function close(): void { launcher.shown = false; }
        // The launcher open at a section: apps or games.
        function section(name: string): void { launcher.openTab(name === "games" ? "games" : "apps"); }
        // An app's right-click menu, as from the menu (desk-08 pictures and tests): over its pinned icon when it has one.
        function appMenu(id: string): void {
            const e = launcher.apps.find(a => a.id === id);
            if (!e) return;
            const it = launcher.styled && typeof launcher.styleItem.cellFor === "function" ? launcher.styleItem.cellFor(id) : null;
            const p = it ? it.mapToItem(null, it.width / 2, it.height / 2) : Qt.point(launcher.width / 2, launcher.height / 2);
            launcher.menuRequested(e, p.x, p.y);
        }
        function closeMenus(): void { popMenu.close(); }
        // The Hearth sheet's state: the room, its pins, what Edit shows (tests)
        function sheet(): string { return JSON.stringify({ room: Activities.current, pins: Activities.menuPins(), every: Activities.everyRoom, style: launcher.style, styled: launcher.styled }); }
        function sheetEdit(on: bool): void { if (launcher.styled && launcher.styleItem.editing !== undefined) launcher.styleItem.editing = on; }
        // For checks (CI's Desktop Mode test): the ids of the apps it lists, one per line.
        function listed(): string { return launcher.apps.map(a => a.id).join("\n"); }
        // The search with this text typed (the Hearth menu; the other menus get their search field focused), and,
        // for checks, what the search plugins answer for a text (search/runners.js) as JSON.
        function query(text: string): void { launcher.searchFor(text); }
        function answers(text: string): string { return JSON.stringify(launcher.answersFor(text).map(a => ({ plugin: a.plugin, title: a.title, action: a.action }))); }
    }
    // App icons (AppIcons.qml), for checks: what an Icon= value and/or a window's app id resolve to ("" = nothing
    // found), and which desktop entry a window's app id belongs to.
    IpcHandler {
        target: "icons"
        function resolve(icon: string, appId: string): string { return AppIcons.find(icon, appId); }
        function entry(appId: string): string { const e = AppIcons.entryFor(appId); return e ? e.id + " " + (e.icon || "") : ""; }
    }
    // Mantel 2026: an auto-hide dock shown or hidden on purpose.
    IpcHandler {
        target: "dock"
        function show(): void { DeskState.dockPeek = true; }
        function hide(): void { DeskState.dockPeek = false; }
        function toggle(): void { DeskState.dockPeek = !DeskState.dockPeek; }
    }
    IpcHandler {
        target: "quick"
        function toggle(): void { quick.toggle(); }
        function edit(): void { quick.editIt(); }   // Settings › Desktop layout
    }
    IpcHandler {
        target: "keyboard"
        function open(): void { pad.openKeyboard(); }
        function close(): void { pad.closeKeyboard(); }
        // For checks (desktop-test.yml): a controller button pressed and let go (or held), a key tapped by what it
        // types ("a", "space", "bksp", "enter"...), the left stick, a setting (not saved), and what it shows.
        function press(b: string): void { keyboard.padButton(b, true); keyboard.padButton(b, false); }
        function hold(b: string, ms: int): void { keyboard.holdButton(b, ms); }
        function tap(key: string): void { keyboard.tapKey(key); }
        // the keyboard under the text, as if a text cursor were at x y (height h) on the screen (checks and pictures)
        function place(x: int, y: int, h: int): void { keyboard.at = { x: x, y: y, w: 0, h: h }; keyboard.open = true; }
        function select(key: string): void { keyboard.tapKey(key, true); }
        // a long touch on a key (its accents open), the finger slid onto accent n, lifted (types it)
        function touchhold(key: string): void { keyboard.touchHold(key); }
        function touchslide(n: int): int { return keyboard.touchSlide(n); }
        function touchlift(): int { return keyboard.touchLift(); }
        function stick(x: real, y: real): void { keyboard.padAxes(x, y, 0, 0); }
        function setting(key: string, value: string): void { keyboard.setSetting(key, value); }
        function state(): string { return keyboard.stateJson(); }
    }
    // For checks (desktop-test.yml): what the keyboard lights last did, and Log out as the menus do it
    IpcHandler {
        target: "kbdlights"
        function state(): string { const k = kbdLights.item; return JSON.stringify({ loaded: !!k, on: !!k && k.on, color: k ? k.color : "", sent: k ? k.sent : "", last: k ? k.last : "" }); }
    }
    IpcHandler {
        target: "leave"
        function logout(): void { Leave.logout(); }
        function state(): string { return JSON.stringify({ canAsk: Leave.canAsk, confirm: Settings.confirmLogout, leaveDefault: Settings.leaveDefault, power: powerMenu.shown ? (powerMenu.items[powerMenu.sel] || {}).label : "" }); }
        // the power menu as the power button opens it (its picked entry: Settings › Startup › Default leave option)
        function powermenu(): void { powerMenu.open(); }
        function powerclose(): void { powerMenu.shown = false; }
    }
    IpcHandler {
        target: "help"
        function toggle(): void { help.toggle(); }
    }
    IpcHandler {
        target: "menu"
        function open(): void { pad.openMenu(); }
        function close(): void { radial.open = false; }
    }
    // ---- taskbar & desktop
    IpcHandler {
        target: "calendar"
        function toggle(): void { calendar.toggle(MainScreen.screen, false); }
        function open(): void { calendar.open(MainScreen.screen, false); }
        function close(): void { calendar.close(); }
    }
    IpcHandler {
        target: "notifications"
        function dnd(state: string): void { DeskState.setDnd(state === "toggle" ? !DeskState.dnd : state === "on"); }
        function clear(): void { DeskState.clearHistory(); }
    }
    IpcHandler {
        target: "desktop"
        function menu(): void { if (DeskState.mainDesktop) DeskState.mainDesktop.backgroundMenu(DeskState.mainDesktop.width / 2, DeskState.mainDesktop.height / 3); }
        function icons(state: string): void { DeskState.setDesktopIcons(state === "toggle" ? !DeskState.desktopIcons : state === "on"); }
        // An icon's right-click menu (by its file name in the Desktop folder).
        function itemMenu(name: string): void {
            const d = DeskState.mainDesktop;
            const e = d ? d.entries.find(x => x.name === name) : null;
            if (e) { const c = d.cellCenter(e); d.itemMenu(e, c.x, c.y); }
        }
        function close(): void { popMenu.close(); deskDialog.cancel(); }
        // Checks only (desktop-test.yml): as if the controller was just used, so menus show their A / B hint row.
        function padseen(): void { DeskState.padSeen = Date.now(); }
    }
}
