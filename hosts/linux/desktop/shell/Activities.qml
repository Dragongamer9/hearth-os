pragma Singleton

// Activities (1.14): separate sets of windows, wallpaper, widgets and pinned apps you switch between (Main, Work,
// Games…), like KDE Plasma's, written for Hearth: it never needs KDE's activity manager (kactivitymanagerd), under
// labwc or KWin alike. The rules are in activities.js; the switcher is ActivitySwitcher.qml (Widgets.qml makes it).
//
//   ~/.config/nimbus/activities.json   which activities there are (name, icon, wallpaper, own pinned apps), the one
//                                       you're on, and apps you sent to an activity ("app:<app id>"). One key per
//                                       thing, merged in alone (SettingsWriter); only something you did writes it.
//   $XDG_RUNTIME_DIR/hearth-activities-windows.json   which open window is on which activity (KWin's window id), so
//                                       a restart of the shell keeps them; gone at sign-out like the windows.
// Switching hides (minimizes) the windows of the activity you leave and brings back the ones Hearth hid on the one you
// go to; a window you minimized yourself stays minimized. The taskbars show only the current activity's windows
// (Activities.shows(window), see docs/WIDGETS.md for the hook). Widgets carry their activity (widgets.json).
// Recent files per activity: each switch is noted (hearth-files activity-mark), so a file belongs to the activity you
// were on when you opened it; an activity has its own list ("own"), shares every one's ("all") or remembers nothing
// ("off": what's opened on it is forgotten at each switch and every minute while you're on it). See hearth_files_extras.py.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "activities.js" as A

Singleton {
    id: act
    readonly property string path: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/activities.json"
    readonly property string runPath: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-activities-windows.json"
    property var raw: ({})
    property var list: A.parse({}).list     // Desk alone until the file is read (and when there is none)
    property var apps: ({})
    property var everyRoom: []                // app menu pins shown in every room ("menu:*")
    property var rules: []                    // switching by itself: the one ordered list (activities.js gRule)
    property var switching: A.switching(null) // { on, pausedUntil, superKeys, places, never }
    readonly property string blocksRoom: A.blocksRoomOf(cur)   // whose desktop blocks show (board 1's Desktop blocks)
    property string current: "default"
    property bool loaded: false
    readonly property var cur: A.find(list, current) || list[0]
    readonly property string name: cur ? cur.name : "Desk"
    readonly property string wallpaper: cur ? cur.wallpaper : ""     // Theme.wall uses it ("" = the desktop's own)
    readonly property bool many: list.length > 1
    property var switcher: null            // ActivitySwitcher.qml, when Widgets.qml loaded it
    signal switched(string id)

    function openSwitcher() { from = Qt.point(-1, -1); if (switcher) switcher.open(); }
    // Where Where are you? grows out of (Liquid Glass's grow): the room chip or row that opened it, on the whole
    // desktop (mapToGlobal); (-1, -1): from the bar's edge.
    property point from: Qt.point(-1, -1)
    function openSwitcherFrom(item) {
        if (!item) { openSwitcher(); return; }
        const p = item.mapToGlobal(item.width / 2, item.height / 2);
        from = Qt.point(p.x, p.y);
        if (switcher) switcher.open();
    }
    property var peeker: null              // RoomPeek.qml (the room chip's peek, desk-02)
    function openPeek(scr, x) { if (peeker) peeker.openAt(scr, x); else openSwitcher(); }

    // ------------------------------------------------ the windows (the window bridge's WinList under KWin, else
    // labwc's foreign-toplevel list through Quickshell)
    function wins() {
        return WinList.toplevels.values;     // KWin's windows through the bridge, labwc's foreign-toplevel list otherwise
    }
    function ownWindow(t) {
        const a = t.appId || "";
        return /quickshell/i.test(a);
    }
    function setMin(t, on) {
        try {
            if (typeof t.setMinimized === "function") t.setMinimized(on);
            else if (on && typeof t.minimize === "function") t.minimize();
            else t.minimized = on;
        } catch (e) { console.warn("activities: couldn't " + (on ? "hide" : "bring back") + " " + (t.appId || t.title) + ": " + e); }
    }
    // This session's windows: [{ t, sid, key, act }] (sid: Hearth's own number for the window).
    property var seen: []
    property int nextSid: 1
    property var hidden: []                // sids Hearth hid when leaving their activity
    property var restored: ({})            // window keys → activity, from the runtime file (after a shell restart)
    property var restoredHidden: []        // window keys Hearth had hidden, from the runtime file (after a shell restart)
    function entryOf(t) { return seen.find(e => e.t === t) || null; }
    function track() {
        const now = wins().filter(t => t && !act.ownWindow(t));
        const keep = [];
        let changed = false;
        for (const t of now) {
            let e = entryOf(t);
            if (!e) {
                const key = A.winKey(t);
                e = { t: t, sid: "s" + (nextSid++), key: key, act: A.activityOf(key, t.appId || "", restored, apps, list, current) };
                // Hidden by Hearth before the shell restarted: still Hearth's to bring back on its own activity.
                if (restoredHidden.indexOf(key) >= 0 && t.minimized) hidden = hidden.concat([e.sid]);
                changed = true;
            }
            keep.push(e);
        }
        if (keep.length !== seen.length) changed = true;
        seen = keep;
        if (changed) saveRun();
    }
    function actOf(t) { const e = entryOf(t); return e ? e.act : current; }
    // The hook for the taskbars, the window list and Alt+Tab: is this window on the activity you're on?
    function shows(t) {
        if (!many) return true;
        const a = actOf(t);
        return a === "*" || a === current;
    }
    // The bar and the dock (desk-09: Open windows from ▾): this room's windows, or every room's when the room says so.
    // Alt+Tab and the window list keep shows().
    function barShows(t) { return !!cur && cur.windows === "every" || shows(t); }
    function setWindowsFrom(id, v) { put(id || current, { windows: v === "every" ? "every" : "" }); }
    // The TV (desk-09: Screens › The TV ▾): a screen some room sends its picture to (Rooms › a room › Picture goes to)
    readonly property var tvScreens: { const out = []; for (const r of list) if (r.screen && out.indexOf(r.screen) < 0) out.push(r.screen); return out; }
    function moveWindow(t, id) {
        const e = entryOf(t);
        if (!e || !A.find(list, id) && id !== "*") return;
        e.act = id;
        seen = seen.slice();
        if (id !== current && id !== "*" && !t.minimized) { setMin(t, true); hidden = hidden.concat([e.sid]); }
        else if ((id === current || id === "*") && hidden.indexOf(e.sid) >= 0) { setMin(t, false); hidden = hidden.filter(s => s !== e.sid); }
        saveRun();
    }
    // "Always open here": this app's new windows go to activity ID (a choice you made; null forgets it).
    function sendApp(appId, id) {
        if (!appId) return;
        const o = {}; o["app:" + appId] = id || null;
        writer.merge(o);
        const a = Object.assign({}, apps);
        if (id) a[appId] = id; else delete a[appId];
        apps = a;
    }
    Connections {
        target: WinList.toplevels
        function onValuesChanged() { act.track(); act.lookForGame(); }
    }
    // A missed change: looked at again every 30 s, and only while there's more than one activity (1.16: it ran every
    // 2 s all day, with only Main).
    Timer { interval: 30000; running: act.list.length > 1; repeat: true; onTriggered: act.track() }

    // ------------------------------------------------ switching
    function switchTo(id) {
        if (!A.find(list, id) || id === current) return;
        track();
        const ws = seen.map(e => ({ key: e.sid, act: e.act, minimized: e.t.minimized === true }));
        const plan = A.planSwitch(ws, current, id, hidden);
        for (const e of seen) {
            if (plan.hide.indexOf(e.sid) >= 0) setMin(e.t, true);
            else if (plan.show.indexOf(e.sid) >= 0) setMin(e.t, false);
        }
        hidden = plan.hidden;
        saveRun();
        keepVolume(current);
        const fromRoom = cur;
        SettingsNav.roomWaitedLeft = fromRoom && fromRoom.pc && fromRoom.pc.waited ? fromRoom.pc.waited : "leave";
        current = id;
        // today's switches, for board 3's timeline (this session only)
        const d0 = new Date(); d0.setHours(0, 0, 0, 0);
        today = today.filter(e => e.at >= d0.getTime()).concat([{ at: Date.now(), room: id, why: nextWhy }]);
        nextWhy = "";
        writer.merge({ current: id });
        markActivity();
        applyPins();
        walkIn(fromRoom);
        switched(id);
        SettingsNav.toast(name);
    }

    // ------------------------------------------------ Rooms: what walking in does (docs/ROOMS.md). Picture (MainScreen),
    // night light (shell.qml's night) and who can reach you (NotifyHub) follow the room by themselves while you're in it;
    // nothing of yours in Settings is changed. Here: its sound output, the volume you left it at, and its apps.
    readonly property bool roomNight: !!cur && cur.night === true
    readonly property string roomReach: cur && cur.reach ? cur.reach : "all"
    readonly property var roomThrough: cur && cur.through ? cur.through : []   // desk-05: who else comes through with Family only
    readonly property string roomScreen: cur && cur.screen ? cur.screen : ""
    PwObjectTracker { objects: [Pipewire.defaultAudioSink] }
    function sinkNamed(n) {
        if (!n || !Pipewire.nodes) return null;
        return Pipewire.nodes.values.find(x => x.audio && x.isSink && !x.isStream && x.name === n) || null;
    }
    // The volume you leave a room at is its volume next time (only once you've given it a sound output of its own:
    // a room without one shares the PC's volume as before).
    function keepVolume(id) {
        const r = A.find(list, id);
        const s = Pipewire.defaultAudioSink;
        if (!r || !r.sink || !s || !s.audio) return;
        const v = Math.round(s.audio.volume * 100) / 100;
        if (raw["act:" + id] && raw["act:" + id].vol === v) return;
        put(id, { vol: v });
    }
    function walkIn(fromRoom) {
        const r = cur;
        if (!r) return;
        // its own PC settings (board 1): keyboard, pointer, icons, shortcuts, microphone, default apps, VPN, the screen's
        // resolution and scale (with Keep or go back), the controller; and what the room you left had goes back
        RoomPc.walkIn(r, fromRoom || null);
        if (r.pc && r.pc.gameMode === "open" && !Settings.gameModeOff) Quickshell.execDetached(["nimbus-mode", "game"]);
        else if (r.pc && r.pc.gameMode === "ask" && !Settings.gameModeOff) gameAsk = r.name;
        const n = sinkNamed(r.sink);
        if (r.sink && !n) SettingsNav.toast(r.name + ": its sound output isn't connected; sound stays where it was");
        if (n) {
            Pipewire.preferredDefaultAudioSink = n;
            const v = raw["act:" + r.id] ? raw["act:" + r.id].vol : undefined;
            if (typeof v === "number" && v >= 0 && v <= 1.5) volumeLater.want = v;
        }
        // Its fan and power (board 8), when it has one of its own.
        if (A.POWER.indexOf(r.power) >= 0) Quickshell.execDetached(["python3", powerHelper, "mode", r.power]);
        // The apps that open when you walk in, unless they're already open in this room.
        void AppEntries.rev;
        const here = seen.filter(e => e.act === r.id || e.act === "*").map(e => { const en = AppIcons.entryFor(e.t.appId); return en ? en.id : ""; });
        for (const id of r.opens || []) {
            if (here.indexOf(id) >= 0) continue;
            const en = AppEntries.byId(id);
            if (en) en.execute();
        }
    }
    // ------------------------------------------------ "Walks you in when" (the Mantel overhaul, desk-05; activities.js
    // rules): each rule is a switch that's off until you turn it on (red flag 9). When an ON rule matches: Ask first (the
    // question, RoomAsk.qml: Walk in / Not now) or Walk in and tell me (with Undo in the bar). When the rule stops being
    // true (the game ends, the TV turns off, the Wi-Fi is left, unplugged, the time is over) and its "out" is on, Hearth
    // walks you back to the room you came from, if you're still in that room.
    // why: "controller" (Pad.qml), "tv" / "tv-off" (screens), "time", "game" / "game-end" (a game's window), "wifi", "power".
    property var walked: null              // { room, rule, back }: the last walk-in a rule made (for Undo and walking out)
    property var asking: null              // { room, rule, why }: the question shown now (RoomAsk.qml)
    signal askChanged()
    function ruleEvent(ev) {
        if (Settings.roomsOff) return;                         // "Turn rooms off": nothing walks you anywhere
        RoomSwitch.event(ev);
    }
    // RoomSwitch found a rule that matches (board 3's Then: Ask first, Walk in and tell me, Just walk in)
    function ruleMatched(d, why) {
        if (d.then === "ask") { asking = { room: d.room, rule: d.rule, why: why }; return; }
        walkInByRule({ room: d.room, rule: d.rule, quiet: d.then === "just" });
    }
    function walkBack() {
        const back = walked ? walked.back : "";
        console.log("rooms: the rule stopped; walking back to " + back);
        walked = null;
        if (A.find(list, back)) switchTo(back);
    }
    property var today: []                 // [{ at, room, why }]: where you walked today (board 3's timeline)
    property string nextWhy: ""            // why the next switch happens (a rule's words), for that list
    property string gameAsk: ""            // "Open Game Mode?" for a room that asks (its own Game Mode: ask)
    function walkInByRule(m) {
        const back = current;
        nextWhy = m.rule ? A.condWords(m.rule).toLowerCase() + (m.quiet ? "" : m.rule.then === "ask" ? ", it asked" : ", it told you") : "";
        switchTo(m.room);
        walked = { room: m.room, rule: m.rule, back: m.rule && m.rule.out === false ? "" : back };
        SettingsNav.undoWalk = () => { if (A.find(list, back)) switchTo(back); walked = null; SettingsNav.undoWalk = null; };
        SettingsNav.toast("Walked into " + name + " (" + A.condWords(m.rule) + ") · Undo in the bar");
        undoGone.restart();
    }
    Timer { id: undoGone; interval: 120000; onTriggered: SettingsNav.undoWalk = null }
    function answer(walkIn, always) {
        const q = asking;
        asking = null;
        if (!q) return;
        if (always === "tell") setRules(rules.map(x => x.id === q.rule.id ? Object.assign({}, x, { then: "tell" }) : x));
        if (always === "off") setRules(rules.map(x => x.id === q.rule.id ? Object.assign({}, x, { on: false }) : x));
        if (walkIn) walkInByRule({ room: q.room, rule: q.rule });
    }
    // the old entry point (Pad.qml's controller, the screens below, the time)
    function autoWalk(why, detail) { ruleEvent({ kind: why, detail: detail || "" }); }
    // a game starts or ends (a Steam game's window: steam_app_<id>), plugged in or not, the Wi-Fi network: only
    // looked at while a rule of that kind is on (nothing runs otherwise; red flag 19)
    readonly property bool wantsGame: rules.some(r => r.on && (r.when === "app" || r.also.some(c => c.when === "app")))
    property bool gameNow: false
    function lookForGame() {
        if (!wantsGame && !walked) return;
        const g = wins().some(t => t && /^steam_app_\d+/.test(t.appId || ""));
        if (g !== gameNow) gameNow = g;
        ruleEvent({ kind: "app" });
    }
    property var screenNames: []
    // The new output's volume once PipeWire has made it the default.
    Timer {
        id: volumeLater
        property real want: -1
        interval: 400
        running: want >= 0
        onTriggered: { const s = Pipewire.defaultAudioSink; if (s && s.audio) s.audio.volume = want; want = -1; }
    }
    function step(dir) { switchTo(A.step(list, current, dir)); }

    // ------------------------------------------------ making and changing activities (all from the switcher)
    function put(id, changes, isNew) {
        if (!isNew && !A.find(list, id)) return;         // an activity that isn't there (deleted, mistyped): nothing made
        const k = "act:" + id;
        const base = raw[k] && typeof raw[k] === "object" ? raw[k] : (A.find(list, id) ? { name: A.find(list, id).name, icon: A.find(list, id).icon, order: A.find(list, id).order } : {});
        const e = Object.assign({}, base, changes);
        const r = Object.assign({}, raw); r[k] = e; raw = r;
        const o = {}; o[k] = e;
        writer.merge(o);
        reparse();
    }
    // ---- Rooms, fully customizable (boards 2–4): the one rule list, switching, the order, duplicate, import, export
    function setRules(l) {
        const v = (l || []).map(A.ruleJson);
        raw = Object.assign({}, raw, { rules: v });
        writer.merge({ rules: v });
        reparse();
    }
    function setSwitching(ch) {
        const v = Object.assign({}, raw.switching && typeof raw.switching === "object" ? raw.switching : {}, ch);
        raw = Object.assign({}, raw, { switching: v });
        writer.merge({ switching: v });
        reparse();
    }
    function pauseHour() { setSwitching({ pausedUntil: Date.now() + 3600000 }); SettingsNav.toast("Switching by itself is paused for 1 hour"); }
    function resume() { setSwitching({ pausedUntil: 0 }); }
    // a new order (drag, Earlier/Later, Place in the list): only the rooms whose place changed are written
    function reorder(ids) {
        const o = A.orderOf(ids), w = {};
        const r = Object.assign({}, raw);
        for (const id in o) {
            const a = A.find(list, id); if (!a || a.order === o[id]) continue;
            const k = "act:" + id;
            r[k] = Object.assign({}, raw[k] && typeof raw[k] === "object" ? raw[k] : { name: a.name, icon: a.icon }, { order: o[id] });
            w[k] = r[k];
        }
        if (!Object.keys(w).length) return;
        raw = r; writer.merge(w); reparse();
    }
    function moveRoom(id, dir, at) { reorder(A.moved(list, id, dir, at)); }
    // Duplicate (board 2): everything, only its settings, or an empty room; its desktop blocks too with everything
    function duplicate(id, mode) {
        const src = raw["act:" + id] || {};
        const e = A.duplicate(src, list, mode);
        const nid = A.newId(Date.now(), Math.random());
        e.order = list.length + 1;
        put(nid, e, true);
        if (mode === "all" || mode === "settings") for (const sf of ["desktop", "bar", "dock", "lock", "today", "quick"]) BlockStore.copyRoom(id, nid, sf);
        if (mode === "all") setRules(rules.concat(rules.filter(r => r.room === id).map((r, i) => Object.assign({}, r, { id: nid + "-r" + i, room: nid, on: false }))));
        SettingsNav.toast(e.name + " made" + (mode === "all" ? ", its rules off until you turn them on" : ""));
        return nid;
    }
    // Import (board 2): a .hearthroom's object → the new room (its rules come in off); { error } in plain words
    function importRoom(obj) {
        const apps = AppEntries.values && AppEntries.values.length ? AppEntries.values.map(e => e.id) : null;
        const r = A.importRoom(obj, list, apps);
        if (r.error) return r;
        const nid = A.newId(Date.now(), Math.random());
        const e = Object.assign({}, r.room, { order: list.length + 1 });
        put(nid, e, true);
        const b = A.importBlocks(r.blocks, nid);
        if (Object.keys(b).length) BlockStore.applyChanges(b);
        if (r.rules.length) setRules(rules.concat(r.rules.map((x, i) => Object.assign({}, x, { id: nid + "-r" + i, room: nid, on: false }))));
        return { id: nid, name: e.name, missing: r.missing };
    }
    function exportOf(id, ticks) { return A.exportRoom(raw["act:" + id], BlockStore.raw, id, ticks, rules.filter(r => r.room === id)); }
    function create(nm, icon) {
        const id = A.newId(Date.now(), Math.random());
        put(id, { name: nm || A.newName(list), icon: icon || "desktops", wallpaper: "", order: list.reduce((m, a) => Math.max(m, a.order), 0) + 1 }, true);
        return id;
    }
    function rename(id, nm) { if (nm && nm.trim()) put(id, { name: nm.trim() }); }
    function setIcon(id, icon) { put(id, { icon: icon }); }
    function setWallpaper(id, w) { put(id, { wallpaper: w || "" }); }
    // Own pinned apps: on = start from what the taskbar shows now; off = back to the taskbar's own.
    function setOwnPins(id, on) { put(id, { pins: on ? (DeskState.pins || []).slice() : null }); }
    // ---- the app menu's pins (desk-08): this room's own, and those in every room
    // (a room with "In the app menu's In this room" off: the menu shows Desk's pins there; Rooms, fully customizable)
    function menuPins(id) { void list; void everyRoom; let r = A.find(list, id || current); if (r && r.inMenu === false) r = A.find(list, A.DEFAULT); return A.menuPinsOf(r, DeskState.deskPins, everyRoom); }
    function menuPinned(appId, id) { return menuPins(id).indexOf(appId) >= 0; }
    function pinnedEverywhere(appId) { return everyRoom.indexOf(appId) >= 0; }
    function setMenuPins(id, l) { put(id || current, { menuPins: (l || []).slice() }); }
    function setMenuPin(appId, on, id) {
        const rid = id || current;
        if (!on && everyRoom.indexOf(appId) >= 0) pinEveryRoom(appId, false);
        setMenuPins(rid, A.toggledPin(A.find(list, rid), DeskState.deskPins, everyRoom, appId, on));
    }
    function pinEveryRoom(appId, on) {
        const l = everyRoom.filter(x => x !== appId).concat(on ? [appId] : []);
        const r = Object.assign({}, raw); r["menu:*"] = l; raw = r;
        writer.merge({ "menu:*": l });
        everyRoom = l;
    }
    function remove(id) {
        if (id === "default") return;
        if (current === id) switchTo("default");
        // Its windows go to Main (and come back on screen there); its widgets stay in the file, shown on Main.
        for (const e of seen) if (e.act === id) { e.act = "default"; if (hidden.indexOf(e.sid) >= 0 && current === "default") setMin(e.t, false); }
        const r = Object.assign({}, raw); delete r["act:" + id]; raw = r;
        const o = {}; o["act:" + id] = null;
        for (const a in apps) if (apps[a] === id) o["app:" + a] = null;
        writer.merge(o);
        for (const w of WidgetStore.widgets) if (w.activity === id) WidgetStore.setActivity(w.id, "default");
        reparse();
        saveRun();
    }
    function windowsOn(id) { return seen.filter(e => e.act === id).length; }

    // ------------------------------------------------ recent files per activity (hearth-files activity-mark / -tidy)
    readonly property string powerHelper: decodeURIComponent(Qt.resolvedUrl("hearth-power").toString().replace(/^file:\/\//, ""))
    readonly property string filesHelper: decodeURIComponent(Qt.resolvedUrl("hearth-files").toString().replace(/^file:\/\//, ""))
    function markActivity() { if (many) Quickshell.execDetached(["python3", filesHelper, "activity-mark", current]); }   // only Main: nothing to note
    // "own" | "all" | "off" (A.RECENT_WORDS): a choice you make in the switcher or Settings › Recent files.
    function setRecent(id, mode) {
        if (A.RECENT.indexOf(mode) < 0) return;
        put(id, { recent: mode });
        if (mode === "off") Quickshell.execDetached(["python3", filesHelper, "activity-tidy"]);
    }
    function recentOf(id) { return A.recentMode(A.find(list, id)); }
    Timer { interval: 60000; repeat: true; running: act.loaded && act.recentOf(act.current) === "off"; onTriggered: Quickshell.execDetached(["python3", act.filesHelper, "activity-tidy"]) }

    function reparse() {
        const p = A.parse(raw);
        list = p.list;
        apps = p.apps;
        everyRoom = p.everyRoom;
        rules = p.rules;
        switching = p.switching;
        if (!A.find(list, current)) current = "default";
        applyPins();
    }
    function applyPins() {
        const a = A.find(list, current);
        DeskState.activityPins = a && a.pins ? a.pins : null;
    }
    Component.onCompleted: { DeskState.setActivityPins = l => act.put(act.current, { pins: l }); screenNames = Quickshell.screens.map(s => s.name); }

    // ------------------------------------------------ files
    SettingsWriter { id: writer; path: act.path }
    FileView {
        id: file
        path: act.path
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            let o = null;
            try { o = JSON.parse(text()); } catch (e) { o = null; }
            if (!o || typeof o !== "object" || Array.isArray(o)) {
                if (text().trim() !== "") { console.warn("activities: activities.json couldn't be read; putting back the last good copy"); writer.repair(); }
                act.loaded = true;
                return;
            }
            const r = Object.assign({}, o);
            // Keys still on their way to the file keep this session's value, and one just deleted stays deleted (a
            // reload of an earlier write mustn't bring a deleted activity back).
            for (const k in act.raw) if (writer.owns(k)) r[k] = act.raw[k];
            for (const k in r) if (writer.owns(k) && act.raw[k] === undefined) delete r[k];
            act.raw = r;
            const first = !act.loaded;
            act.reparse();
            if (first || !writer.owns("current")) {
                const p = A.parse(r);
                act.current = p.current;
                act.applyPins();
            }
            if (first) act.markActivity();       // where this session starts (its recent files go there)
            act.loaded = true;
        }
        onLoadFailed: act.loaded = true
    }
    // The session's window state, so restarting the shell keeps windows on their activities and still brings back the
    // ones it hid: { acts: { key: activity }, hidden: [key] } (KWin's ids last; labwc's app id + first title mostly do).
    // Runtime state in $XDG_RUNTIME_DIR, gone at sign-out with the windows: not a setting.
    function saveRun() {
        const m = {}, h = [];
        for (const e of seen) {
            m[e.key] = e.act;
            if (hidden.indexOf(e.sid) >= 0) h.push(e.key);
        }
        runWriter.setText(JSON.stringify({ acts: m, hidden: h }));
    }
    FileView { id: runWriter; path: act.runPath; atomicWrites: true; blockLoading: true }
    FileView {
        path: act.runPath
        blockLoading: true
        onLoaded: {
            try {
                const o = JSON.parse(text());
                if (o && typeof o === "object" && o.acts && typeof o.acts === "object") {
                    act.restored = o.acts;
                    act.restoredHidden = A.asList(o.hidden) || [];
                } else if (o && typeof o === "object") act.restored = o;    // the first version: the map alone
            } catch (e) {}
        }
    }
}
