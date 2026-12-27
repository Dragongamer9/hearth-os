// Mantel 2026: the dock along the bottom. Floating and rounded (most looks), attached to the edge (Steam-style,
// Zen) or Console's shelf of big tiles. Every behaviour of the classic taskbar's apps is kept:
// pinned apps first (DeskState, ~/.config/nimbus/desk.json), windows of the same app share a button; click focuses
// (again: minimizes; several windows: a list to pick from), middle-click opens another one, drag a pinned app to
// put it somewhere else, right-click (X on the controller) for the app's own actions, Pin / Unpin, Move to desktop,
// Maximize and Close. Super+1-9 open the app at that place. The grid button opens the launcher; the thin strip at
// the end shows the desktop (click again: the windows). A running app has a dot, the one in front a long accent dot.
// Auto-hide (Zen's own, or Settings › Appearance › Bar and dock): hidden until the pointer touches the bottom edge
// (the small handle), and while the on-screen keyboard is open the dock steps aside.
// Mantel on KWin only (labwc can't show another app's window or KWin's views, so these aren't there on labwc):
// resting the pointer on a running app shows live previews of its windows (KWin draws them, hearth-previews.qml),
// and the Task view button next to the app menu opens KWin's Overview (right-click: Present windows, Desktop grid).
// Loaded by shell.qml through a Loader: if this file can't load, the classic taskbar (Bar.qml) comes up instead.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

PanelWindow {
    id: dock
    signal launcherRequested()
    property var menu: null
    property bool primary: false
    property bool keyboardOpen: false
    onPrimaryChanged: claim()
    Component.onCompleted: claim()
    function claim() { if (!primary) return; DeskState.mainBar = dock; DeskState.dockOwner = dock; DeskState.dockBottom = upright ? 0 : reserved; DeskState.dockLeft = side === "left" ? reserved : 0; DeskState.dockRight = side === "right" ? reserved : 0; }
    // Replaced (Settings › Appearance › Bar layout changed) or gone: its space is given back, unless a new dock
    // already took over.
    Component.onDestruction: { if (DeskState.dockOwner === dock) { DeskState.dockOwner = null; DeskState.dockBottom = 0; DeskState.dockLeft = 0; DeskState.dockRight = 0; } if (DeskState.mainBar === dock) DeskState.mainBar = null; }
    onReservedChanged: { claim(); refit(); }

    readonly property bool shelf: Theme.islandStyle === "shelf"
    readonly property bool attached: Settings.dockStyle === "attached" || (Settings.dockStyle === "" && Theme.islandStyle === "bar")
    readonly property bool compact: screen && screen.width <= 1440
    // Size and feel (desk-09): your icon size when you've set one (28–64), else the look's own
    readonly property int ownIcon: Settings.dockIconSize >= 28 ? Math.min(64, Settings.dockIconSize) : 0
    // The Mac theme's dock gets smaller when its icons wouldn't fit along the edge, as a Mac's does (never cut off)
    readonly property int fitTile: !mac || !screen ? 0 : Math.max(34, Math.floor(((upright ? screen.height - DeskState.topInset - DeskState.barBottom : screen.width) - 90) / (taskItems.length + 2)) - 8)
    readonly property int tile: mac && ownIcon ? Math.min(ownIcon + 18, fitTile) : shelf ? Math.round(Math.min(212, (screen ? screen.height : 1080) * 0.17)) : ownIcon ? ownIcon + 18 : compact ? 68 : 56
    readonly property int iconSize: mac && ownIcon ? Math.min(ownIcon, Math.max(24, tile - 18)) : shelf ? 64 : ownIcon ? ownIcon : compact ? 46 : 38
    readonly property int bodyH: shelf ? tile * 1.18 + 76 : attached ? tile + 8 : tile + 16
    readonly property int hintH: Theme.hints ? 48 : 0       // Console: the controller hints along the very bottom
    readonly property int gap: (shelf ? 24 : attached ? 0 : 10) + hintH
    readonly property bool autoHide: (Theme.dockAutoHide && !shelf) || DeskState.gameFront || dodging   // a game in front: out of its way
    // "When a window touches it": a window maximized or full screen on this screen (in this room) puts it away; it
    // keeps no space, so windows never resize as it comes and goes. A push to the edge brings it back (hover).
    readonly property bool dodging: Theme.dockDodge && !shelf && WinList.toplevels.values.some(t => !t.minimized && (t.maximized || t.fullscreen)
        && (!t.screens || t.screens.length === 0 || t.screens.indexOf(dock.screen) >= 0) && (!SettingsNav.activityShows || SettingsNav.activityShows(t)))
    readonly property bool hiddenNow: keyboardOpen || (autoHide && !hov.hovered && !DeskState.dockPeek && !holdOpen.running && !menuOpen)
    readonly property bool menuOpen: DeskState.overlayShown && menuFromDock
    property bool menuFromDock: false
    readonly property int reserved: autoHide || Theme.dockDodge || keyboardOpen ? 0 : bodyH + gap + (attached ? 0 : 2)

    // The Mac theme's "Where it sits": on the left or right it's the same dock turned on its side (stage), its icons upright
    readonly property string side: mac && (Settings.dockSide === "left" || Settings.dockSide === "right") ? Settings.dockSide : "bottom"
    readonly property bool upright: side !== "bottom"
    onSideChanged: { claim(); if (lastReserved >= 0) { remapping = true; remapTimer.restart(); } }
    anchors { bottom: true; left: side !== "right"; right: side !== "left"; top: upright }
    // The Mac theme: the icons swell under the pointer, the ones beside it a little, out over the dock's top edge
    readonly property bool mac: Settings.theme === "macos" && !shelf
    readonly property bool swells: mac && Settings.dockGrow && !Theme.still && dragFrom < 0
    readonly property int slots: taskItems.length + 2
    // SLOT's size with the pointer at X on the dock (measured from the dock at rest, so nothing shakes)
    function swell(slot, x) {
        if (!swells || !hov.hovered || hiddenNow) return 1;
        const at = slot - (slots - 1) / 2;
        const d = (x - body.width / 2) - (side === "right" ? -at : at) * (tile + 8);
        return 1 + 0.7 * Math.max(5, Math.min(100, Settings.dockGrowBy)) / 100 * Math.exp(-(d * d) / (tile * tile * 1.5));
    }
    readonly property int depth: bodyH + gap + 2 + (mac ? Math.round(tile * 0.7 * Math.max(5, Math.min(100, Settings.dockGrowBy)) / 100) : 0)
    implicitHeight: upright ? 0 : depth
    implicitWidth: upright ? depth : 0
    exclusiveZone: reserved
    // Coming back from Game Mode the shell starts before your settings are read, so the dock used to appear with
    // the look's default (not auto-hide) and reserve the bottom of the screen; labwc kept that space reserved after
    // auto-hide took over, so windows couldn't fill the screen. Now the dock waits for your settings (at most a few
    // seconds, so it always comes up), and when the space it reserves changes it is put back on screen once, which
    // makes labwc work out the free area again and re-fit maximized windows.
    property bool settingsReady: Settings.loaded
    Timer { interval: 4000; running: !dock.settingsReady; onTriggered: dock.settingsReady = true }
    property bool remapping: false
    // Off screen for a moment (not within one frame, or the compositor wouldn't see it go), then back.
    Timer { id: remapTimer; interval: 150; onTriggered: dock.remapping = false }
    visible: settingsReady && !remapping && !SettingsNav.fireholdDesk && !SettingsNav.fireholdCouch   // Firehold's Desk has its own dock (FireholdDesk.qml), its Couch none
    property int lastReserved: -1
    onSettingsReadyChanged: refit()
    function refit() {
        if (!settingsReady) return;
        if (lastReserved >= 0 && lastReserved !== reserved) { remapping = true; remapTimer.restart(); }
        lastReserved = reserved;
    }
    color: "transparent"
    WlrLayershell.namespace: "hearth-dock"
    WlrLayershell.layer: WlrLayer.Top
    // Only the dock itself (or, hidden, the handle at the bottom edge) takes clicks; the rest lets them through.
    mask: Region { item: dock.upright ? sideBox : dock.hiddenNow ? handle : dock.hintH > 0 ? whole : body }
    Item { id: whole; anchors.fill: parent }
    Item {   // on a side: where the turned dock (or, hidden, its handle) is in the window, not turned (a mask and the blur need that)
        id: sideBox
        readonly property Item of: dock.hiddenNow ? handle : body
        x: dock.side === "left" ? stage.height - of.y - of.height : of.y
        y: dock.side === "left" ? of.x : stage.width - of.x - of.width
        width: of.height; height: of.width
    }
    Timer { id: holdOpen; interval: 700 }
    Connections { target: DeskState; function onOverlayShownChanged() { if (!DeskState.overlayShown) dock.menuFromDock = false; } }

    // ------------------------------------------------------------------ apps (as the classic taskbar, Bar.qml)
    function ownWindow(t) {
        const a = t.appId || "";
        return /quickshell/i.test(a) || (a === "" && /^(Hearth Settings|Task Manager|Task Manager \(always on top\)|Files)$/.test(t.title || ""));
    }
    readonly property var taskItems: {
        const out = [], byKey = {};
        void AppEntries.rev;
        for (const id of DeskState.pins) {
            const entry = AppEntries.byId(id);
            if (!entry || byKey[id]) continue;
            byKey[id] = { key: id, id: id, entry: entry, pinned: true, own: false, windows: [] };
            out.push(byKey[id]);
        }
        for (const t of WinList.toplevels.values) {
            // Activities (SettingsNav.activityShows, from feature/widgets): only the activity you're on; without it, all.
            if (SettingsNav.activityShows) { try { if (!SettingsNav.activityShows(t)) continue; } catch (e) {} }
            const own = ownWindow(t);
            const entry = own ? null : AppIcons.entryFor(t.appId);
            let key = own ? "own:" + t.title : entry ? entry.id : "app:" + (t.appId || t.title);
            if (!Settings.taskGroup && byKey[key] && byKey[key].windows.length) { out.splice(out.indexOf(byKey[key]) + byKey[key].windows.length, 0, { key: key + "#" + (byKey[key].more = (byKey[key].more || 0) + 1), id: entry ? entry.id : "", entry: entry, pinned: false, own: own, windows: [t] }); continue; }
            if (!byKey[key]) {
                byKey[key] = { key: key, id: entry ? entry.id : "", entry: entry, pinned: false, own: own, windows: [] };
                out.push(byKey[key]);
            }
            byKey[key].windows.push(t);
        }
        // the Mac theme: the last three you opened that aren't in it (Settings.dockRecents)
        if (mac && Settings.dockRecents) {
            let n = 0;
            for (const r of DeskState.recent || []) {
                const id = String(r && r.id || r || ""), entry = n < 3 && id ? AppEntries.byId(id) : null;
                if (!entry || byKey[entry.id] || byKey[id]) continue;
                byKey[entry.id] = { key: "recent:" + entry.id, id: entry.id, entry: entry, pinned: false, own: false, windows: [] };
                out.push(byKey[entry.id]); n++;
            }
        }
        return out;
    }
    function appName(it) {
        if (it.entry) return it.entry.name;
        const w = it.windows[0];
        return w ? (w.title || w.appId) : "";
    }
    // Scrolling on an app's icon (1.14): that app's volume in the mixer, when it's playing sound and the switch is on.
    function wheelVolume(it, up) {
        if (!Settings.dockScrollVolume || !SettingsNav.mixer) return;
        const names = (it.windows || []).map(w => w.appId).concat([it.id, it.entry ? it.entry.name : "", appName(it)]);
        SettingsNav.mixer.stepFor(names, up);
    }
    function cycleApp(it) {
        const ws = it.windows;
        if (!ws.length) { if (it.entry) it.entry.execute(); return; }
        const i = ws.findIndex(w => w.activated);
        if (ws.length === 1) { if (i === 0) ws[0].minimized = true; else ws[0].activate(); }
        else ws[(i + 1) % ws.length].activate();
    }
    function focusApp(it, btn) {
        if (it.windows.length > 1 && btn && menu) windowList(btn, it);
        else cycleApp(it);
    }
    function windowList(btn, it) {
        const list = it.windows.slice(0, 12).map(w => ({
            label: w.title || appName(it), icon: "window", checked: w.activated ? true : undefined,
            run: () => { w.activate(); }
        }));
        if (it.entry && !it.own) list.push({ separator: true }, { label: "New window", icon: "plus", run: () => it.entry.execute() });
        popupAt(btn, appName(it), list);
    }
    function newInstance(it) {
        if (it.entry && !it.own) it.entry.execute();
        else if (!it.windows.length) cycleApp(it);
    }
    function activateNth(n) {
        const it = taskItems[n - 1];
        if (it) cycleApp(it);
    }
    function toggleShowDesktop() {
        const open = WinList.toplevels.values.filter(t => !t.minimized);
        if (open.length) {
            const front = open.find(t => t.activated) || null;
            DeskState.shownDesktop = { windows: open, front: front };
            open.forEach(t => t.minimized = true);
            return;
        }
        const was = DeskState.shownDesktop;
        DeskState.shownDesktop = null;
        if (!was) return;
        const still = WinList.toplevels.values;
        was.windows.filter(t => still.indexOf(t) >= 0 && t !== was.front).forEach(t => t.minimized = false);
        if (was.front && still.indexOf(was.front) >= 0) was.front.activate();
    }
    property int dragFrom: -1
    property int dragTo: -1
    readonly property int pinnedCount: taskItems.filter(t => t.pinned).length
    function dropIndexAt(scenePos) {
        let n = 0;
        for (let i = 0; i < pinnedCount; i++) {
            if (i === dragFrom) continue;
            const it = taskRepeater.itemAt(i);
            if (!it) continue;
            const c = it.mapToItem(stage, it.width / 2, it.height / 2);
            if (side === "right" ? c.x > scenePos : c.x < scenePos) n++;
        }
        return n;
    }
    function finishDrag() {
        if (dragFrom >= 0 && dragTo >= 0 && dragTo !== dragFrom) {
            const order = taskItems.filter(t => t.pinned).map(t => t.id);
            const moved = order.splice(dragFrom, 1)[0];
            order.splice(dragTo, 0, moved);
            DeskState.reorderPins(order.concat(DeskState.pins.filter(id => order.indexOf(id) < 0)));
        }
        dragFrom = -1;
        dragTo = -1;
    }
    function popupAt(item, title, list) {
        if (!menu) return;
        const p = item.mapToItem(null, item.width / 2, 0);
        menuFromDock = true;
        if (upright) {
            menu.popup(screen, side === "left" ? DeskState.barLeft + p.x + 8 : (screen ? screen.width : 1920) - dock.width + p.x - menu.cardWidth - 8, (screen ? screen.height : 1080) - dock.height + p.y - 40, { title: title }, list);
            return;
        }
        menu.popup(screen, Math.max(8, p.x - menu.cardWidth / 2), (screen ? screen.height : 1080) - dock.height + body.y - 2, { title: title, above: true }, list);
    }
    function moveToDesktop(win, n) {
        if (WinList.wmDesktops) { WinList.moveToDesktop(win, n); return; }     // KWin, Firehold: straight there, no keys typed
        win.activate();
        mover.command = ["sh", "-c", "sleep 0.25; exec wtype -M logo -M alt -k \"$0\" -m alt -m logo", String(n)];
        mover.running = true;
    }
    Process {
        id: mover
        onExited: code => { if (code === 127) SettingsNav.toast("Moving windows needs wtype. The window's title bar menu can move it too"); }
    }
    function taskMenu(btn, it) {
        if (!menu) return;
        const ws = it.windows;
        const win = ws.find(w => w.activated) || ws[0] || null;
        const list = [];
        const acts = it.entry && !it.own && it.entry.actions ? Array.from(it.entry.actions).slice(0, 6) : [];
        for (const a of acts) list.push({ label: a.name, icon: "open", group: "Jump to", run: () => a.execute() });
        if (acts.length) list.push({ separator: true });
        if (it.entry && !it.own) list.push({ label: ws.length ? "New window" : "Open", icon: ws.length ? "plus" : "open", quick: true, run: () => it.entry.execute() });
        if (it.entry && !it.own) {
            const pinned = DeskState.isPinned(it.entry.id);
            list.push({ label: pinned ? "Unpin from dock" : "Pin to dock", short: pinned ? "Unpin" : "Pin", icon: pinned ? "unpin" : "pin", quick: true, run: () => DeskState.togglePin(it.entry.id) });
        }
        if (win) {
            const sets = deskLoader.item ? deskLoader.item.sets : [];
            const count = sets.length > 1 ? sets.length : 4;
            const sub = [];
            for (let i = 0; i < count; i++) {
                const here = sets.length > 1 && sets[i].active;
                sub.push({ label: (sets.length > 1 && sets[i].name ? sets[i].name : "Desktop " + (i + 1)) + (here ? " (this one)" : ""), enabled: !here, run: () => moveToDesktop(win, i + 1) });
            }
            if (list.length) list.push({ separator: true });
            list.push({ label: "Move to desktop", icon: "desktops", group: "Window", sub: sub });
            // Move to activity › (SettingsNav.activityMoveItems, from feature/widgets; nothing with one activity).
            if (SettingsNav.activityMoveItems) {
                let acts = [];
                try { acts = SettingsNav.activityMoveItems(win) || []; } catch (e) {}
                if (acts.length) list.push({ label: "Move to activity", icon: "desktops", group: "Window", sub: acts });
            }
            if (!win.maximized) list.push({ label: "Maximize", icon: "window", group: "Window", run: () => { win.activate(); win.maximized = true; } });
            else list.push({ label: "Restore size", icon: "window", group: "Window", run: () => { win.maximized = false; } });
            list.push({ separator: true });
            if (ws.length > 1) list.push({ label: "Close all " + ws.length + " windows", short: "Close all", icon: "close", danger: true, quick: true, run: () => ws.forEach(w => w.close()) });
            else list.push({ label: "Close window", short: "Close", icon: "close", danger: true, quick: true, run: () => win.close() });
        }
        // a whole theme's own dock rows (ThemeMenus.qml: Mac's) instead of Pin to dock
        const own = ThemeMenus.dock(it.entry && !it.own ? it.entry : null, !!it.entry && !it.own && DeskState.isPinned(it.entry.id));
        if (own) { const i = list.findIndex(x => /to dock$|from dock$/.test(x.label || "")); if (i >= 0) list.splice(i, 1); if (list.length && !list[list.length - 1].separator) list.push({ separator: true }); list.push(...own); ThemeMenus.readStarts(); }
        popupAt(btn, appName(it), list);
    }
    readonly property string trashDir: (Quickshell.env("XDG_DATA_HOME") || Quickshell.env("HOME") + "/.local/share") + "/Trash/files"
    function files(path) { Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "files", "open", path]); }
    function statusLine(it) {
        const n = it.windows.length;
        return n > 1 ? n + " windows" : n === 1 ? "Running" : "";
    }

    // ------------------------------------------------------------------ the dock
    Item {
    id: stage
    anchors.centerIn: parent
    width: dock.upright ? dock.height : dock.width
    height: dock.upright ? dock.width : dock.height
    rotation: dock.side === "left" ? 90 : dock.side === "right" ? -90 : 0
    Item {   // auto-hide: the handle at the bottom edge (touch it to bring the dock up)
        id: handle
        width: 220; height: 10
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
        Rectangle { anchors.centerIn: parent; width: 80; height: 4; radius: 2; color: Theme.muted; opacity: dock.hiddenNow && !dock.keyboardOpen ? 0.6 : 0 }
        HoverHandler { onHoveredChanged: if (hovered) holdOpen.restart() }
    }

    Item {
        id: body
        readonly property real fullW: Math.min(stage.width - 24, row.implicitWidth + (dock.shelf ? 0 : 20))
        width: dock.attached ? stage.width : fullW
        height: dock.bodyH
        anchors.horizontalCenter: parent.horizontalCenter
        y: dock.hiddenNow ? stage.height + 4 : stage.height - height - dock.gap
        Behavior on y { enabled: !Settings.reduceMotion; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
        HoverHandler { id: hov; onHoveredChanged: if (!hovered) holdOpen.restart() }

        // Glass on (Theme.glassy: the material, on any look and layout): an attached dock is glass too, square (the
        // owner, Dec 12: with the Steam look and Glass on the dock stayed solid while the bar turned glass)
        Frame { id: dockFrame; anchors.fill: parent; visible: !dock.shelf && (!dock.attached || Theme.glassy); firebox: true; rad: Theme.look === "gaming" || dock.attached ? 0 : Theme.r(22) }
        // Liquid Glass on Firebox: the real windows behind the dock show through, blurred by Firebox
        Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = dock; item.glass = Qt.binding(() => dock.upright ? sideBox : body); item.radius = Qt.binding(() => dockFrame.rad); item.on = Qt.binding(() => Theme.seeThrough && dockFrame.visible && !dock.hiddenNow && dock.visible); } }
        Rectangle {   // attached to the edge: one flat strip
            anchors.fill: parent
            visible: dock.attached && !Theme.glassy
            color: Theme.glass
            Rectangle { anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: Theme.line }
        }

        ColumnLayout {
            id: row
            anchors.centerIn: parent
            spacing: 14
            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: dock.shelf ? 20 : 8
                layoutDirection: dock.side === "right" ? Qt.RightToLeft : Qt.LeftToRight   // (the first app stays at the top)

                DockButton {   // the app menu: always the Hearth flame
                    id: startMenuBtn
                    visible: !dock.shelf && Settings.theme !== "macos"      // (the Mac theme: the flame is in the menu bar)
                    tip: "Apps (Super)"
                    onClicked: dock.launcherRequested()
                    onRightClicked: if (SettingsNav.winTools) SettingsNav.winTools.winxFrom(dock.screen, startMenuBtn, "bottom")   // the Super+X menu
                    Image { anchors.centerIn: parent; width: 28; height: 28; source: Qt.resolvedUrl("images/hearth-logo.png"); smooth: true; mipmap: true }
                }
                DockButton {   // Task view (KWin): the Overview; right-click for Present windows and the Desktop grid
                    id: taskViewBtn
                    visible: !dock.shelf && WinList.kwin
                    tip: "Task view (Super+W)"
                    onClicked: WinList.effect("overview")
                    onRightClicked: dock.popupAt(taskViewBtn, "Task view", [
                        { label: "Overview", icon: "desktops", short: "Overview", run: () => WinList.effect("overview") },
                        { label: "Present windows (Ctrl+F10)", icon: "window", run: () => WinList.effect("windows") },
                        { label: "Desktop grid (Ctrl+F8)", icon: "grid", run: () => WinList.effect("grid") }])
                    Icon { anchors.centerIn: parent; name: "desktops"; size: 26 }
                }
                Rectangle { visible: !dock.shelf && Settings.theme !== "macos"; implicitWidth: 1; implicitHeight: dock.tile * 0.6; color: Theme.line }

                Repeater {
                    id: taskRepeater
                    model: dock.taskItems
                    delegate: DockButton {
                        id: task
                        slot: index
                        // Grow under the pointer (desk-09): a little bigger while the pointer is on it (Reduce motion: no growing)
                        scale: Settings.dockGrow && !Theme.still && grows ? 1.22 : 1
                        transformOrigin: Item.Bottom
                        Behavior on scale { NumberAnimation { duration: Theme.still ? 0 : 140; easing.type: Easing.OutCubic } }
                        required property var modelData
                        required property int index
                        readonly property var wins: modelData.windows
                        readonly property bool focused: wins.some(w => w.activated)
                        tip: wins.length > 1 ? dock.appName(modelData) + " · " + wins.length + " windows" : wins.length === 1 ? (wins[0].title || dock.appName(modelData)) : dock.appName(modelData)
                        label: dock.shelf ? dock.appName(modelData) : ""
                        status: dock.shelf ? dock.statusLine(modelData) : ""
                        active: focused
                        running: wins.length > 0
                        previewWins: wins
                        previewKey: modelData.key
                        count: wins.length
                        draggable: modelData.pinned
                        dropMark: dock.dragFrom >= 0 && dock.dragTo === index && dock.dragTo !== dock.dragFrom ? (dock.dragTo < dock.dragFrom ? -1 : 1) : 0
                        onClicked: dock.focusApp(modelData, task)
                        onMiddleClicked: dock.newInstance(modelData)
                        onRightClicked: dock.taskMenu(task, modelData)
                        onWheeled: up => dock.wheelVolume(modelData, up)
                        onDragStarted: { dock.dragFrom = index; dock.dragTo = index; }
                        onDragMoved: pos => dock.dragTo = dock.dropIndexAt(pos)
                        onDragEnded: dock.finishDrag()
                        AppIcon {
                            anchors.centerIn: parent
                            anchors.verticalCenterOffset: dock.shelf ? -dock.tile * 0.12 : 0
                            size: dock.iconSize
                            source: task.modelData.own ? AppIcons.own(task.wins.length ? task.wins[0].title : "") : ""
                            icon: task.modelData.entry ? (task.modelData.entry.icon || "") : ""
                            appId: task.wins.length ? (task.wins[0].appId || "") : (task.modelData.id || "")
                        }
                        // 1.14: the app's badge and progress (the Unity launcher API, or its copy's progress: NotifyHub.qml)
                        DockBadge {
                            anchors.fill: parent
                            info: !Settings.taskBadges ? null : NotifyHub.badgeFor(task.modelData.id || (task.wins.length ? task.wins[0].appId : ""))
                            iconSize: dock.iconSize
                            lift: dock.shelf ? -dock.tile * 0.12 : 0
                        }
                    }
                }

                // the Mac theme: a line, Downloads and the Trash
                Rectangle { visible: dock.mac; implicitWidth: 1; implicitHeight: dock.tile * 0.7; color: Theme.line; Layout.leftMargin: 4; Layout.rightMargin: 4 }
                DockButton {
                    id: downB
                    visible: dock.mac
                    slot: dock.slots - 2
                    tip: "Downloads"
                    onClicked: dock.files(Quickshell.env("HOME") + "/Downloads")
                    onRightClicked: dock.popupAt(downB, "Downloads", [{ label: "Open", icon: "open", run: () => dock.files(Quickshell.env("HOME") + "/Downloads") }].concat([{ separator: true }], ThemeMenus.dock(null, false) || []))
                    AppIcon { anchors.centerIn: parent; size: dock.iconSize; icon: "folder-download" }
                }
                DockButton {
                    id: trashB
                    visible: dock.mac
                    slot: dock.slots - 1
                    tip: "Trash"
                    onClicked: dock.files(dock.trashDir)
                    onRightClicked: dock.popupAt(trashB, "Trash", [{ label: "Open", icon: "open", run: () => dock.files(dock.trashDir) }].concat([{ separator: true }], ThemeMenus.dock(null, false) || []))
                    AppIcon { anchors.centerIn: parent; size: dock.iconSize; icon: "user-trash" }
                }
                DockButton {   // Console: All apps and games, the last tile
                    visible: dock.shelf
                    label: "All apps"
                    status: "and games"
                    onClicked: dock.launcherRequested()
                    Icon { anchors.centerIn: parent; anchors.verticalCenterOffset: -dock.tile * 0.12; name: "grid"; size: dock.iconSize }
                }

                // Show desktop: the thin strip at the end.
                Rectangle {
                    id: showDesk
                    visible: !dock.shelf && !dock.mac
                    implicitWidth: 8
                    implicitHeight: dock.tile * 0.62
                    radius: 3
                    color: sdArea.containsMouse ? Theme.panel3 : Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.12)
                    MouseArea { id: sdArea; anchors.fill: parent; anchors.margins: -5; hoverEnabled: true; onClicked: dock.toggleShowDesktop() }
                    PopupWindow {
                        visible: sdArea.containsMouse
                        anchor.item: showDesk
                        anchor.rect.x: Math.round(showDesk.width / 2 - implicitWidth + 8)
                        anchor.rect.y: -implicitHeight - 14
                        implicitWidth: sdTip.implicitWidth + 20
                        implicitHeight: sdTip.implicitHeight + 12
                        color: "transparent"
                        Rectangle { anchors.fill: parent; radius: Theme.r(8); color: Theme.panel2; border.color: Theme.line
                            Text { id: sdTip; anchors.centerIn: parent; text: "Show desktop (Super+D)"; color: Theme.text; font.pixelSize: 12; font.family: Theme.font } }
                    }
                }
            }
            // Console: the desktops and Show desktop under the tiles (the window title shows on the focused tile).
            RowLayout {
                visible: dock.shelf
                Layout.alignment: Qt.AlignLeft
                spacing: 14
                Rectangle {
                    visible: deskLoader.visible
                    implicitWidth: deskLoader.implicitWidth + 20; implicitHeight: 52; radius: 26
                    color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.75)
                    Loader { id: deskLoader; anchors.centerIn: parent; visible: status === Loader.Ready && !!item && item.wanted; source: "DeskSwitcher.qml"; onLoaded: { item.island = true; item.pillSize = 30; } }
                }
                Chip { icon: "desktops"; text: "Show desktop"; onPicked: dock.toggleShowDesktop() }
                Chip { icon: "window"; text: "Task Manager"; onPicked: Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "tasks", "open"]) }
            }
        }
    }

    }
    // Console: the controller's button hints, always shown, along the very bottom (HintStrip.qml's set).
    Rectangle {
        visible: dock.hintH > 0
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: dock.hintH
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.94)
        Rectangle { anchors { left: parent.left; right: parent.right; top: parent.top } height: 1; color: Theme.line }
        RowLayout {
            anchors.centerIn: parent
            spacing: 22
            Repeater {
                model: [{ b: "A", c: "#3fae5a", t: "Open" }, { b: "X", c: "#3b7de0", t: "Options" }, { b: "Y", c: "#d9a521", t: "Keyboard" },
                        { b: "☰", c: "#6c7480", t: "Apps" }, { b: "⌂", c: Theme.accent, t: "Hearth menu" }, { b: "⧉", c: "#6c7480", t: "Controls" }]
                delegate: RowLayout {
                    required property var modelData
                    spacing: 8
                    Rectangle { implicitWidth: 24; implicitHeight: 24; radius: 12; color: modelData.c
                        Text { anchors.centerIn: parent; text: modelData.b; color: "white"; font.pixelSize: 12; font.bold: true } }
                    Text { text: modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                }
            }
        }
    }

    // ------------------------------------------------------------------ building blocks
    component Chip: Rectangle {
        id: ch
        property string icon
        property string text
        signal picked()
        implicitWidth: chr.implicitWidth + 40; implicitHeight: 52; radius: 26
        color: ca.containsMouse ? Theme.panel3 : Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.75)
        RowLayout { id: chr; anchors.centerIn: parent; spacing: 10
            Icon { name: ch.icon; size: 20 }
            Text { text: ch.text; color: Theme.text; font.family: Theme.font; font.pixelSize: 17 } }
        MouseArea { id: ca; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ch.picked() }
    }

    // A count in a bubble at the top right of an app's icon, a thin progress bar across its foot, and a glow when the
    // app asks for attention (urgent). Nothing at all when the app has none.
    component DockBadge: Item {
        id: db
        property var info: null
        property real iconSize: 40
        property real lift: 0
        visible: info !== null
        Rectangle {   // urgent: a ring round the icon
            visible: !!db.info && db.info.urgent
            anchors.centerIn: parent; anchors.verticalCenterOffset: db.lift
            width: db.iconSize + 10; height: width; radius: Theme.r(width / 3)
            color: "transparent"; border.width: 2; border.color: Theme.flame
            // Only while the app asks for attention: a count or a progress bar alone used to keep this pulse (and the
            // whole dock) redrawing every frame, all the time (1.14, the owner's laptop: the shell at ~13% CPU).
            SequentialAnimation on opacity { running: db.visible && !!db.info && db.info.urgent === true && !Settings.reduceMotion; loops: Animation.Infinite; NumberAnimation { from: 1; to: 0.35; duration: 700 } NumberAnimation { from: 0.35; to: 1; duration: 700 } }
        }
        Rectangle {   // the count
            visible: !!db.info && db.info.count > 0
            x: parent.width / 2 + db.iconSize / 2 - width * 0.6
            y: parent.height / 2 + db.lift - db.iconSize / 2 - height * 0.4
            width: Math.max(18, cnt.implicitWidth + 8); height: 18; radius: 9
            color: Theme.danger
            border.color: Theme.panel; border.width: 1.5
            Text { id: cnt; anchors.centerIn: parent; text: !db.info ? "" : db.info.count > 99 ? "99+" : String(db.info.count); color: "#ffffff"; font.pixelSize: 10; font.bold: true; font.family: Theme.font }
        }
        Rectangle {   // the progress
            visible: !!db.info && db.info.progress >= 0
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height / 2 + db.lift + db.iconSize / 2 - 2
            width: db.iconSize; height: 5; radius: 2.5
            color: Qt.rgba(0, 0, 0, 0.55)
            Rectangle { x: 1; y: 1; height: parent.height - 2; radius: 2; width: (parent.width - 2) * Math.max(0, Math.min(1, db.info ? db.info.progress : 0)); color: Theme.accent }
        }
    }
    component DockButton: Item {
        id: btn
        property int slot: -1              // its place along the dock (the Mac theme's swelling)
        readonly property real mag: slot >= 0 && dock.mac ? dock.swell(slot, hov.point.position.x) : 1
        property real magNow: mag
        Behavior on magNow { enabled: dock.mac && !Theme.still; NumberAnimation { duration: 90; easing.type: Easing.OutCubic } }
        readonly property bool grows: area.containsMouse && !btn.dragging && !dock.mac
        property string tip: ""
        property string label: ""          // Console: the name under the icon
        property string status: ""         // Console: "2 windows", "Running"
        property bool active: false
        property bool running: false
        property int count: 0
        property bool draggable: false
        property int dropMark: 0
        property bool dragging: false
        property real dragOffset: 0
        property var previewWins: []       // KWin: the windows whose live previews show while the pointer rests here
        property string previewKey: ""
        readonly property bool previews: WinList.previewsReady && previewWins.length > 0 && !dock.shelf
        property bool previewShown: false
        default property alias content: inner.data
        signal clicked()
        signal middleClicked()
        signal rightClicked()
        signal dragStarted()
        signal dragMoved(real pos)
        signal dragEnded()
        signal wheeled(bool up)
        z: dragging ? 5 : 0
        transform: Translate { x: btn.dragOffset }
        // Previews: after a short rest (at once when moving over from another app's), above the dock.
        function showPreview() {
            if (!area.containsMouse || btn.dragging || !btn.previews) return;
            const top = btn.mapToItem(body, 0, 0).y;
            previewShown = WinList.preview(btn.previewWins, "bottom", top + area.mouseY, btn.width / 2 - area.mouseX, btn.previewKey);
            if (previewShown) DeskState.previewAt = Date.now();
        }
        function endPreview(now) { previewWait.stop(); if (previewShown) { previewShown = false; WinList.previewHide(now); DeskState.previewAt = Date.now(); } }
        Timer { id: previewWait; interval: Date.now() - DeskState.previewAt < 500 ? 60 : 450; onTriggered: btn.showPreview() }
        Connections {
            target: area
            function onContainsMouseChanged() { if (area.containsMouse && btn.previews) previewWait.restart(); else btn.endPreview(false); }
            function onPressed() { btn.endPreview(true); }
        }
        onPreviewWinsChanged: if (previewShown && previewWins.length === 0) endPreview(true)
        implicitWidth: dock.tile * magNow
        implicitHeight: dock.shelf ? dock.tile * 1.18 : dock.tile
        Rectangle {
            anchors.fill: parent
            radius: Theme.r(dock.shelf ? 22 : 14)
            color: dock.shelf ? (area.containsMouse ? Theme.panel3 : Qt.rgba(Theme.panel2.r, Theme.panel2.g, Theme.panel2.b, 0.9))
                : dock.mac ? "transparent" : area.containsMouse ? Theme.panel3 : btn.active ? Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.08) : "transparent"
            border.width: dock.shelf && btn.active ? 4 : 0
            border.color: Theme.accent
        }
        Item { id: holder; anchors.fill: parent; scale: btn.magNow; transformOrigin: Item.Bottom; opacity: btn.dragging ? 0.75 : 1
            Item { id: inner; anchors.fill: parent; rotation: -stage.rotation } }
        Column {
            visible: btn.label !== ""
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
            Text { width: parent.width; text: btn.label; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.DemiBold }
            Text { width: parent.width; visible: text !== ""; text: btn.status; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
        }
        Rectangle {
            visible: btn.dropMark !== 0
            color: Theme.accent
            radius: 1
            width: 3; height: parent.height - 8
            x: btn.dropMark < 0 ? -5 : parent.width + 2
            y: 4
        }
        Rectangle {   // running dot under the icon: long and lit when in front
            visible: !dock.shelf && Settings.dockDots && (btn.active || btn.running)
            readonly property int len: dock.mac ? 5 : btn.active ? 18 : btn.count > 1 ? 10 : 5
            x: (parent.width - width) / 2
            y: parent.height - height - 2
            width: len; height: dock.mac ? 5 : 4; radius: height / 2
            color: dock.mac ? Theme.text : btn.active ? Theme.accent : Theme.muted
            Behavior on width { NumberAnimation { duration: Theme.quick } }
        }
        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
            property real startPos: 0
            property bool dragged: false
            onPressed: mouse => { startPos = mouse.x; dragged = false; }
            onPositionChanged: mouse => {
                if (!btn.draggable || !(mouse.buttons & Qt.LeftButton)) return;
                const d = mouse.x - startPos;
                if (!btn.dragging && Math.abs(d) > 12) { btn.dragging = true; dragged = true; btn.dragStarted(); }
                if (btn.dragging) {
                    btn.dragOffset = d;
                    const p = area.mapToItem(stage, mouse.x, mouse.y);
                    btn.dragMoved(p.x);
                }
            }
            onReleased: { if (btn.dragging) { btn.dragging = false; btn.dragOffset = 0; btn.dragEnded(); } }
            onCanceled: { if (btn.dragging) { btn.dragging = false; btn.dragOffset = 0; btn.dragEnded(); } }
            // 1.14: scrolling on an app changes its volume (Settings › Sound › Apps' sound), one notch at a time.
            property real wheelSum: 0
            onWheel: wheel => {
                wheelSum += wheel.angleDelta.y;
                if (Math.abs(wheelSum) >= 120) { btn.wheeled(wheelSum > 0); wheelSum = 0; }
                wheel.accepted = true;
            }
            onClicked: mouse => {
                if (dragged) { dragged = false; return; }
                if (mouse.button === Qt.MiddleButton) btn.middleClicked();
                else if (mouse.button === Qt.RightButton) btn.rightClicked();
                else btn.clicked();
            }
        }
        PopupWindow {   // the hover label above the dock (KWin's live previews take its place for a running app)
            visible: area.containsMouse && btn.tip !== "" && !btn.dragging && !dock.shelf && !btn.previews
            // on a side the label is beside the icon: from the button's place in the window, which isn't turned
            readonly property point at: { void area.containsMouse; void btn.width; return dock.upright ? btn.mapToItem(null, btn.width / 2, 0) : Qt.point(0, 0); }
            anchor.item: dock.upright ? whole : btn
            anchor.rect.x: dock.upright ? Math.round(dock.side === "left" ? at.x + 14 + dock.tile * (btn.mag - 1) : at.x - 14 - implicitWidth - dock.tile * (btn.mag - 1)) : Math.round(btn.width / 2 - implicitWidth / 2)
            anchor.rect.y: dock.upright ? Math.round(at.y - implicitHeight / 2) : -implicitHeight - 14 - (dock.mac ? Math.round(dock.tile * (btn.mag - 1)) : 0)
            implicitWidth: tipBox.implicitWidth
            implicitHeight: tipBox.implicitHeight
            color: "transparent"
            // Firehold's own compositor: the app's windows' pictures above the label (WinPreviewTip.qml).
            WinPreviewTip { id: tipBox; anchors.fill: parent; text: btn.tip; shown: parent.visible; wins: WinList.firehold && WinList.pictures ? btn.previewWins : [] }
        }
    }
}
