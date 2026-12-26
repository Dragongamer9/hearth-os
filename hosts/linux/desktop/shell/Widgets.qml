// Desktop widgets and Activities (1.14; docs/WIDGETS.md): written for Hearth, as KDE Plasma has them.
//   * Widgets on the desktop, on every screen: each its own small surface above the wallpaper and the icons, under
//     every window (WidgetWindow.qml). Add widgets opens the gallery (WidgetGallery.qml); Arrange (WidgetArrange.qml)
//     moves, resizes and removes them with the keyboard or the controller. Places and settings: widgets.json
//     (WidgetStore.qml), remembered per screen and per activity, never changed by themselves.
//   * A few of them can sit in the bar instead (BarWidgets.qml: clock, weather, system monitor, battery, timer).
//   * Activities (Activities.qml, ActivitySwitcher.qml): sets of windows, wallpaper, widgets and pinned apps.
// Loaded by shell.qml by file name, so a problem here only loses widgets and activities, never the shell.
//   quickshell ipc -p <shell folder> call widgets gallery|close|arrange|done|add <type>|addBar <type>|list|count|configure <id>
//   quickshell ipc -p <shell folder> call activities switcher|close|next|previous|switchTo <id>|create <name>|current|list|wallpaper <id> <w>
import QtQuick
import Quickshell
import Quickshell.Io
import "widget-layout.js" as L
import "activities.js" as A

Scope {
    id: root
    property string galleryOn: ""          // the screen the gallery is open on
    // The Mantel overhaul: the desktop is the blocks' once the move is done (BlockStore.qml); read through SettingsNav so
    // this file never depends on the blocks loading.
    readonly property bool blocksOwn: !!SettingsNav.blocks && SettingsNav.blocks.owns === true
    readonly property string primaryName: MainScreen.name
    readonly property var screenNames: Quickshell.screens.map(s => s.name)
    function screenNamed(n) { return Quickshell.screens.find(s => s.name === n) || MainScreen.screen || null; }
    // The screen you're most likely looking at: the one with the window in front, else the main one.
    function hereName() { return primaryName; }

    // Once the blocks own the desktop, the old gallery and Arrange would add or move widgets nothing draws (red flag
    // 17): they open the one block editor (desk-03: its gallery beside the blocks) on that screen instead.
    function blocksEdit(n) { if (!blocksOwn || !SettingsNav.blocks) return false; galleryOn = ""; WidgetStore.arranging = ""; SettingsNav.blocks.startEdit(n || "", ""); return true; }
    function openGallery(n) { if (blocksEdit(n)) return; galleryOn = n || hereName(); WidgetStore.arranging = ""; }
    function closeGallery() { galleryOn = ""; }
    function startArrange(n) { if (blocksEdit(n)) return; galleryOn = ""; WidgetStore.configuring = ""; WidgetStore.arranging = n || hereName(); }
    function stopArrange() { WidgetStore.arranging = ""; }

    // Add a widget of TYPE on screen N (desktop) or to the bar, on the activity you're on, at a free place.
    function add(type, n, toBar) {
        const t = L.info(type);
        if (!t) return "";
        const scrN = n || galleryOn || hereName();
        if (toBar) {
            if (!t.bar) return "";
            const id = WidgetStore.add(type, "", "*", "bar", null, {});   // the bar is the same on every activity
            SettingsNav.toast(t.name + " is in the bar");
            return id;
        }
        const scr = screenNamed(scrN);
        const sw = scr ? scr.width : 1920, sh = scr ? scr.height : 1080;
        const ins = { top: DeskState.topInset, bottom: DeskState.bottomInset, left: DeskState.leftInset, right: DeskState.rightInset };
        const mine = L.forScreen(WidgetStore.widgets, scrN, screenNames, primaryName, Activities.current).map(w => L.shown(w, sw, sh, ins));
        const at = L.findSpot(mine, t.w, t.h, sw, sh, ins);
        const id = WidgetStore.add(type, scrN, Activities.current, "desk", { x: at.x, y: at.y, w: t.w, h: t.h }, {});
        SettingsNav.toast(t.name + " is on the desktop");
        return id;
    }
    function openActivities() { actSwitcher.open(); }
    // The taskbars' hooks (Bar, Dock, TaskStrip read them; null = every window, no "Move to activity" menu).
    function moveItems(t) {
        if (!Activities.many) return [];
        const here = Activities.actOf(t);
        return Activities.list.map(a => ({ label: a.name + (a.id === here ? " (this one)" : ""), icon: a.icon, enabled: a.id !== here,
                                           run: () => Activities.moveWindow(t, a.id) }))
            .concat([{ label: "Every activity", icon: "desktops", enabled: here !== "*", run: () => Activities.moveWindow(t, "*") }]);
    }
    Component.onCompleted: {
        SettingsNav.roomAutoWalk = (why, detail) => Activities.autoWalk(why, detail);   // Rooms: walking in by itself
        // each room's own look: a change made while you're in it is kept in the room (activities.js LOOK_GROUPS)
        Settings.roomLookSave = (k, v) => {
            const r = Activities.cur; if (!r) return;
            if (!A.groupOfKey(k)) return;
            Activities.put(r.id, { look: A.putLookKey(r.look, k, v) });
        };
        // Rooms, fully customizable: a change made in a room that doesn't have it as its own asks once (RoomQuestion.qml)
        Settings.roomAskHook = k => Activities.many ? A.askFor(Activities.cur, k, Settings.roomsOff) : null;
        Settings.roomAskAuto = () => root.answerScope(true, false);
        WidgetStore.ui = root;
        SettingsNav.widgets = root;
        SettingsNav.activityShows = t => Activities.barShows(t);   // (the bar and dock; desk-09's Open windows from ▾)
        SettingsNav.activityMoveItems = t => root.moveItems(t);
    }
    Component.onDestruction: {
        if (SettingsNav.widgets === root) SettingsNav.widgets = null;
        SettingsNav.activityShows = null;
        SettingsNav.activityMoveItems = null;
        Settings.roomLookSave = null;
        Settings.roomAskHook = null;
        Settings.applyRoom({});    // the room-wide look back, if this ever unloads
    }
    Binding { target: Theme; property: "activityWall"; value: Activities.wallpaper }
    // each room's own look, applied when you walk in (and put back when you walk out), with the glass ripple
    readonly property var roomLook: A.lookOver(Activities.cur)
    property string lookRoom: ""
    onRoomLookChanged: {
        if (!Settings.loaded || JSON.stringify(roomLook) === JSON.stringify(Settings.roomOver)) return;
        const walked = lookRoom !== "" && lookRoom !== Activities.current;   // a walk-in: the ripple; a change in the room: at once
        lookRoom = Activities.current;
        if (walked) ripple.run(() => Settings.applyRoom(root.roomLook)); else Settings.applyRoom(root.roomLook);
    }
    Connections { target: Activities; function onSwitched(id) { if (root.lookRoom === "") root.lookRoom = id; } }
    Connections { target: Settings; function onLoadedChanged() { if (Settings.loaded) { root.lookRoom = Activities.current; Settings.applyRoom(root.roomLook); } } }
    RoomRipple { id: ripple }
    Binding { target: SettingsNav; property: "activityName"; value: Activities.name }
    Binding { target: SettingsNav; property: "activityIcon"; value: Activities.cur ? Activities.cur.icon : "home" }
    Binding { target: SettingsNav; property: "activitiesMany"; value: Activities.many }
    // Rooms (docs/ROOMS.md)
    // the room's colour as the accent only while its "the accent while you're in it" is ticked (board 2)
    Binding { target: Theme; property: "roomColorSet"; value: Activities.cur && Activities.cur.colorOn.accent ? Activities.cur.color : "" }
    Binding { target: SettingsNav; property: "roomScreen"; value: Activities.roomScreen }
    Binding { target: SettingsNav; property: "roomNight"; value: Activities.roomNight }
    Binding { target: SettingsNav; property: "roomReach"; value: Activities.roomReach }
    Binding { target: SettingsNav; property: "roomThrough"; value: Activities.roomThrough }

    Binding { target: SettingsNav; property: "widgetsShown"; value: root.galleryOn !== "" || WidgetStore.arranging !== "" || WidgetStore.configuring !== "" || actSwitcher.shown }

    // ---- the widgets, the gallery and Arrange on every screen
    Variants {
        model: MainScreen.desktops
        delegate: Component {
            Scope {
                id: per
                required property ShellScreen modelData
                // (once the one-time move has put them into the blocks, Blocks.qml draws the desktop: nothing is drawn twice)
                readonly property var ids: { void WidgetStore.rev; if (root.blocksOwn) return []; return L.forScreen(WidgetStore.widgets, per.modelData.name, root.screenNames, root.primaryName, Activities.current).map(w => w.id); }
                Variants {
                    model: per.ids
                    delegate: Component { WidgetWindow { screen: per.modelData; screenName: per.modelData.name } }
                }
                WidgetGallery {
                    screen: per.modelData
                    shown: root.galleryOn === per.modelData.name
                    onAddRequested: (type, toBar) => root.add(type, per.modelData.name, toBar)
                    onCloseRequested: root.closeGallery()
                    onArrangeRequested: root.startArrange(per.modelData.name)
                }
                WidgetArrange {
                    screen: per.modelData
                    screenName: per.modelData.name
                    shown: WidgetStore.arranging === per.modelData.name
                    ids: per.ids
                    onDoneRequested: root.stopArrange()
                    onAddRequested: root.openGallery(per.modelData.name)
                }
            }
        }
    }
    ActivitySwitcher { id: actSwitcher }
    RoomPeek {}  // the room chip's peek (desk-02)
    RoomAsk {}   // the walk-in question (a rule you turned on matched; the room asks first)
    ThemeQuestion {}  // Keep this theme? (Themes.qml: goes back by itself unless you keep it)
    RoomQuestion {}   // Keep this room's display?, Just in Couch or every room?, Open Game Mode? (Rooms, fully customizable)
    Binding { target: SettingsNav; property: "roomNotify"; value: Activities.cur && Activities.cur.pc.notify ? Activities.cur.pc.notify.sound : "on" }
    Binding { target: SettingsNav; property: "roomGamesQuiet"; value: !!(Activities.cur && Activities.cur.pc.notify && Activities.cur.pc.notify.gamesQuiet) }
    Binding { target: SettingsNav; property: "roomWaited"; value: Activities.cur && Activities.cur.pc.waited ? Activities.cur.pc.waited : "leave" }
    // the one-time ask's answers
    function answerScope(justHere, dontAsk) {
        const q = Settings.roomAsk;
        Settings.roomAsk = null;
        if (!q) return;
        const r = A.find(Activities.list, q.room);
        if (!r) return;
        if (dontAsk) Activities.put(r.id, { dontAsk: true });
        if (!justHere) return;
        const grp = A.lookGroup(q.group);
        const before = Settings.groupBefore(grp ? grp.keys : [q.key], q.key, q.before);
        Activities.put(r.id, { look: A.justHere(r, q.key, q.value, before) });
        Settings.everyRoomBack(q.key, q.before);
        SettingsNav.toast(A.setting(q.row).name + " is " + r.name + "'s own now; every other room keeps what it had");
    }

    IpcHandler {
        target: "widgets"
        function gallery(): void { root.openGallery(""); }
        function close(): void { root.closeGallery(); root.stopArrange(); WidgetStore.configuring = ""; }
        function arrange(): void { root.startArrange(""); }
        function done(): void { root.stopArrange(); }
        function add(type: string): string { return root.add(type, "", false); }
        function addBar(type: string): string { return root.add(type, "", true); }
        function configure(id: string): void { WidgetStore.configuring = id; }
        function set(id: string, key: string, json: string): void { try { WidgetStore.setCfg(id, key, JSON.parse(json)); } catch (e) { console.warn("widgets: set " + key + ": " + e); } }
        function remove(id: string): void { WidgetStore.remove(id); }
        function list(): string { return JSON.stringify(WidgetStore.widgets.map(w => ({ id: w.id, type: w.type, place: w.place, screen: w.screen, activity: w.activity, x: w.x, y: w.y, w: w.w, h: w.h }))); }
        function count(): int { return WidgetStore.widgets.length; }
    }
    IpcHandler {
        target: "activities"
        function switcher(): void { actSwitcher.open(); }
        function peek(): void { Activities.openPeek(MainScreen.screen, (MainScreen.screen ? MainScreen.screen.width : 1920) / 2 - 300); }
        function close(): void { actSwitcher.close(); if (Activities.peeker) Activities.peeker.close(); }
        function change(): void { actSwitcher.open(); if (actSwitcher.sel) actSwitcher.editing = true; }   // the Change panel (X) of the one you're on
        function next(): void { Activities.step(1); }
        function previous(): void { Activities.step(-1); }
        function switchTo(id: string): void { const r = Activities.list.find(a => a.id === id || a.name === id); Activities.switchTo(r ? r.id : id); }
        function create(name: string): string { return Activities.create(name, ""); }
        function current(): string { return Activities.current; }
        // Rooms, fully customizable (board 2): a room from another of your devices (hearth-link on PEER), and one sent to it
        function exportRoom(id: string): string { const r = Activities.list.find(a => a.id === id || a.name === id); return r ? JSON.stringify(Activities.exportOf(r.id, {})) : ""; }
        function importRoom(json: string): string { let o = null; try { o = JSON.parse(json); } catch (e) { o = null; } const r = Activities.importRoom(o); if (!r.error) SettingsNav.toast(r.name + " came in from another of your devices · its rules are off until you turn them on"); return JSON.stringify(r); }
        function rules(): string { return JSON.stringify(Activities.rules); }
        // (the Rust Settings app's rooms pages ask these: couch_custom.rs)
        function exportRoomWith(id: string, ticks: string): string { const r = Activities.list.find(a => a.id === id || a.name === id); let t = null; try { t = JSON.parse(ticks); } catch (e) { t = null; } return r ? JSON.stringify(Activities.exportOf(r.id, t)) : ""; }
        function exportAll(): string { return JSON.stringify({ hearthrooms: 1, rooms: Activities.list.map(r => Activities.exportOf(r.id, {})) }); }
        function duplicate(id: string, mode: string): string { return A.find(Activities.list, id) ? Activities.duplicate(id, ["all", "settings", "empty"].indexOf(mode) >= 0 ? mode : "all") : ""; }
        function tryRule(id: string): string {
            const r = Activities.rules.find(x => x.id === id);
            if (!r) return "That rule isn't there any more";
            const s = RoomSwitch.state({});
            const w = A.tryWords(r, s, Activities.list, Activities.current);
            if (A.ruleTrue(r, s) && r.room !== Activities.current) Activities.ruleMatched({ rule: r, room: r.room, then: r.then }, r.when);
            return w;
        }
        function remove(id: string): string { if (id === "default" || !A.find(Activities.list, id)) return "no"; Activities.remove(id); return "ok"; }
        function wallpaper(id: string, w: string): void { Activities.setWallpaper(id, w); }
        // Rooms: change a room ({"color": "#f2b01e", "line": "TV · controller", "reach": "family", …}; activities.js)
        // (key value: "set Couch color #f2b01e", "set Couch night true"; a value that reads as JSON is taken as it)
        function set(id: string, key: string, value: string): string {
            const r = Activities.list.find(a => a.id === id || a.name === id);
            if (!r) return "no room " + id;
            let v = value;
            try { v = JSON.parse(value); } catch (e) {}
            const o = {}; o[key] = v;
            Activities.put(r.id, o);
            return "ok";
        }
        // New room, as "Where are you?" makes it: the next of Couch, Away, Game, Night, with its icon, line and colour.
        function newroom(): string {
            const p = A.nextPreset(Activities.list);
            const id = Activities.create(p.name, p.icon);
            Activities.put(id, { line: p.line, color: p.color });
            return p.name;
        }
        function list(): string { return JSON.stringify(Activities.list.map(a => ({ id: a.id, name: a.name, windows: Activities.windowsOn(a.id) }))); }
        // A walk-in rule's event, as the PC would send it (checks and pictures): "tv HDMI-A-2", "game", "game-end", "time"
        function event(kind: string, detail: string): string { Activities.ruleEvent({ kind: kind, detail: detail, ssid: detail, plugged: detail === "plugged" }); return JSON.stringify({ asking: Activities.asking, current: Activities.current }); }
        function answer(walkIn: bool): void { Activities.answer(walkIn, ""); }
    }
}
