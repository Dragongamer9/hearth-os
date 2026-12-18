// Activities' rules (Activities.qml, ActivitySwitcher.qml), kept apart so they can be checked without a screen
// (test_desktop_widgets.py runs them with node). No Qt here.
//
// An activity is its own set of windows, wallpaper, widgets and pinned apps (Work, Games…), like KDE Plasma's, but
// Hearth's own: it never needs KDE's activity manager. ~/.config/nimbus/activities.json, one top-level key each so a
// change merges in alone:
//   "current": "<id>"                          the one you're on ("default" when missing)
//   "act:<id>": { name, icon, wallpaper, pins, order, recent }
//       recent     "own" (missing too) = its own recent-files list: the files you opened while on it;
//                  "all" = every activity's recent files; "off" = files opened on it aren't remembered (1.14, like
//                  KDE's activity privacy; hearth_files_extras.py's activity_* keeps which activity was on when)
//       wallpaper  "" = the desktop's own (Settings › Appearance); else a picture or "anim:…" as Settings.wallpaper
//       pins       null/missing = the taskbar's own pins (desk.json); a list = this activity's own pinned apps
//   "app:<app id>": "<id>"                     an app's windows open on this activity (set by Move to activity, or
//                                              by "Always open here")
// "default" (Main) always exists, even with no key: Hearth with no activities file is exactly as before.
// Which window is on which activity is kept for the session in $XDG_RUNTIME_DIR/hearth-activities-windows.json, by
// the window's key (KWin's window id through WinList, else app id + title).
.pragma library

var DEFAULT = "default";
// The room editor's 28 icons (rooms-fully-custom board 2, in its order), then the older ones a room may still have.
var ROOM_ICONS = ["display", "couch", "pad", "moon", "car", "tv", "home", "doc", "film", "palette", "globe", "chat", "rocket", "leaf",
                  "headphones", "books", "coffee", "bed", "dumbbell", "music", "flask", "baby", "wrench", "plane", "tent", "mic", "cam", "star"];
var ICONS = ROOM_ICONS.concat(["steam", "desktops"]);
// ---- Rooms (Mantel with rooms, Dec 10, 2026; docs/ROOMS.md, checklist docs/mockups/checklists/rooms.md): an activity
// is a room. On top of its windows, wallpaper and pins a room has a colour, a line under its name, the apps that open
// when you walk in, where picture and sound go, who can reach you, night light and what makes Hearth walk in for you:
//   color   "" = the look's own accent (so nothing changes until you pick one); else one of ROOM_COLORS
//   line    "Mouse and keyboard", "TV · controller"…
//   opens   .desktop ids opened when you walk in (none: nothing opens)
//   screen  "" = as it is; else an output name (wlr-randr / kscreen name)     sink  "" = as it is; else a PipeWire sink name
//   reach   "all" | "family" | "none" (Do Not Disturb; family = your favourite contacts and calls only)
//   night   true = night light on while you're in it
//   auto    { controller: bool, tv: bool, time: "HH:MM" or "" }: Hearth walks in for you
//   power   "" = as it is; else "power-saver" (Quiet) | "balanced" | "performance": fan and power while you're in it
//           (board 8: set from Game Mode's Quick Access or Settings › Hearth › Rooms; hearth-power mode)
//   windows "" = the bar and dock show this room's open windows (as rooms always did) | "every" = every room's
//           (the overhaul's desk-09: Bar and dock › Apps in this room › Open windows from ▾)
// The default room (id "default") is Desk until you rename it.
var ROOM_COLORS = ["#f2b01e", "#ff8a3d", "#e8344e", "#8b5cf6", "#2f6bff", "#14b8c6", "#16b97a"];
var REACH = ["all", "family", "none"];
// Open windows from ▾ (desk-09): what the bar and dock list in a room
var WINDOWS_FROM = [{ v: "", t: "This room" }, { v: "every", t: "Every room" }];
function windowsWords(v) { return v === "every" ? "Every room" : "This room"; }
var POWER = ["power-saver", "balanced", "performance"];
var POWER_WORDS = { "": "As it is", "power-saver": "Quiet", balanced: "Balanced", performance: "Performance" };
var REACH_WORDS = { all: "Everyone", family: "Family only. Everything else waits", none: "Nobody. Everything waits" };
var PRESETS = [
    { name: "Couch", icon: "couch", line: "TV · controller", color: "#f2b01e" },
    { name: "Away", icon: "car", line: "Phone and laptop", color: "#16b97a" },
    { name: "Game", icon: "pad", line: "Game Mode", color: "#e8344e" },
    { name: "Night", icon: "moon", line: "Quiet and warm", color: "#8b5cf6" }
];
function color(c) { return typeof c === "string" && /^#[0-9a-fA-F]{6}$/.test(c) ? c.toLowerCase() : ""; }
function strList(v) { var l = asList(v); return l ? l.filter(function (x) { return typeof x === "string" && x; }) : []; }
function auto(a) {
    var o = a && typeof a === "object" && !Array.isArray(a) ? a : {};
    return { controller: o.controller === true, tv: o.tv === true, time: typeof o.time === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(o.time) ? o.time : "" };
}
// The first preset whose name isn't taken (New room's suggestion), else a plain room.
function nextPreset(list) {
    var taken = {};
    for (var i = 0; i < list.length; i++) taken[list[i].name.toLowerCase()] = true;
    for (var j = 0; j < PRESETS.length; j++) if (!taken[PRESETS[j].name.toLowerCase()]) return PRESETS[j];
    return { name: newName(list), icon: "desktops", line: "", color: "" };
}
var RECENT = ["own", "all", "off"];
var RECENT_WORDS = { own: "Its own list", all: "Shared with every activity", off: "Don't remember" };
function recentMode(a) { return a && RECENT.indexOf(a.recent) >= 0 ? a.recent : "own"; }

// A list from the settings file, whatever form Qt hands it over in (a JavaScript array, or the list type a
// value stored in a QML property can come back as, where Array.isArray says false); null when it isn't one.
function asList(v) {
    if (v === null || v === undefined || typeof v === "string" || typeof v !== "object") return null;
    if (Array.isArray(v)) return v;
    if (typeof v.length !== "number") return null;
    var o = [];
    for (var i = 0; i < v.length; i++) o.push(v[i]);
    return o;
}

function str(x) { return typeof x === "string" ? x : ""; }

// ---- who can reach you in a room (desk-05): with "Family only", the people and apps on its list come through too
// ({ kind: "person", name } matched to who a message is from; { kind: "app", id, mentions } an app, or only when you're
// mentioned). Hearth's own warnings always come through (Notifications.qml's isHearthWarning), whatever the room says.
function throughList(x) {
    if (!Array.isArray(x)) return [];
    var out = [];
    for (var i = 0; i < x.length; i++) {
        var e = x[i];
        if (!e || typeof e !== "object") continue;
        if (e.kind === "person" && str(e.name).trim()) out.push({ kind: "person", name: str(e.name).trim() });
        else if (e.kind === "app" && str(e.id).trim()) out.push({ kind: "app", id: str(e.id).trim(), name: str(e.name).trim() || str(e.id).trim(), mentions: e.mentions === true });
    }
    return out;
}
// Does a notification (its app's name, who/what it's about, its text) come through this list? me: your names
// (the account's user name and real name) to find a mention.
function lets(through, appName, summary, body, me) {
    var app = String(appName || "").toLowerCase(), sum = String(summary || "").toLowerCase(), txt = (sum + " " + String(body || "")).toLowerCase();
    var mine = (me || []).map(function (m) { return String(m || "").toLowerCase(); }).filter(function (m) { return m.length > 1; });
    for (var i = 0; i < (through || []).length; i++) {
        var e = through[i];
        if (e.kind === "person") { var n = e.name.toLowerCase(); if (sum.indexOf(n) >= 0) return true; }
        else if (e.kind === "app" && (app === e.id.toLowerCase() || app === String(e.name || "").toLowerCase())) {
            if (!e.mentions) return true;
            if (/@everyone|@here|mentioned you|replied to you/.test(txt)) return true;
            for (var j = 0; j < mine.length; j++) if (txt.indexOf("@" + mine[j]) >= 0) return true;
        }
    }
    return false;
}
function throughWords(e) { return e.kind === "person" ? e.name : (e.name || e.id) + (e.mentions ? ": only mentions" : ""); }

function parse(obj) {
    var o = obj && typeof obj === "object" && !Array.isArray(obj) ? obj : {};
    var list = [], seen = {};
    for (var k in o) {
        if (k.indexOf("act:") !== 0) continue;
        var id = k.slice(4), a = o[k];
        if (!id || !a || typeof a !== "object" || Array.isArray(a)) continue;
        seen[id] = true;
        list.push({ id: id, name: str(a.name).trim() || (id === DEFAULT ? "Desk" : "Room"),
                    icon: ICONS.indexOf(a.icon) >= 0 ? a.icon : (id === DEFAULT ? "display" : "desktops"),
                    color: color(a.color), line: str(a.line).trim() || (id === DEFAULT && !str(a.name).trim() ? "Mouse and keyboard" : ""),
                    opens: strList(a.opens), screen: str(a.screen), sink: str(a.sink),
                    reach: REACH.indexOf(a.reach) >= 0 ? a.reach : "all", night: a.night === true, auto: auto(a.auto),
                    power: POWER.indexOf(a.power) >= 0 ? a.power : "",
                    wallpaper: str(a.wallpaper), pins: asList(a.pins) ? asList(a.pins).filter(function (p) { return typeof p === "string"; }) : null,
                    menuPins: asList(a.menuPins) ? strList(a.menuPins) : null,
                    order: typeof a.order === "number" ? a.order : (id === DEFAULT ? -1 : 0), recent: recentMode(a),
                    rules: rules(a), ask: askMode(a), back: str(a.back), windows: a.windows === "every" ? "every" : "",
                    look: a.look && typeof a.look === "object" && !Array.isArray(a.look) ? a.look : {},
                    through: throughList(a.through), quick: a.quick !== false,
                    pic: str(a.pic), letters: letters(a.letters), colorOn: colorOn(a.colorOn), inSwitcher: a.inSwitcher !== false, inMenu: a.inMenu !== false,
                    pc: pcOf(a), ownBlocks: a.ownBlocks !== false, dontAsk: a.dontAsk === true, askAnswer: a.askAnswer === "here" ? "here" : "every", has: Object.keys(a).filter(function (k) { return a[k] !== undefined && a[k] !== null; }) });
    }
    if (!seen[DEFAULT]) list.push({ id: DEFAULT, name: "Desk", icon: "display", color: "", line: "Mouse and keyboard", opens: [], screen: "", sink: "",
                                    reach: "all", night: false, auto: auto(null), power: "", wallpaper: "", pins: null, order: -1, recent: "own",
                                    rules: [], ask: "ask", back: "", look: {}, menuPins: null, windows: "", through: [], quick: true,
                                    pic: "", letters: "", colorOn: colorOn(null), inSwitcher: true, inMenu: true, pc: pcOf({}), ownBlocks: true, dontAsk: false, askAnswer: "every", has: [] });
    list.sort(function (a, b) { return a.order - b.order || (a.name < b.name ? -1 : a.name > b.name ? 1 : 0); });
    var apps = {};
    for (var j in o) if (j.indexOf("app:") === 0 && typeof o[j] === "string") apps[j.slice(4)] = o[j];
    var cur = str(o.current);
    if (!list.some(function (a) { return a.id === cur; })) cur = DEFAULT;   // shown as Main; the file isn't changed
    return { current: cur, list: list, apps: apps, everyRoom: strList(o["menu:*"]), switching: switching(o.switching), rules: globalRules(o, list) };
}

// The app menu's "Pinned in [room]" (the Mantel overhaul, desk-08): the room's own menu pins once you've changed them;
// before that Desk shows the taskbar's pinned apps (what the menu always showed) and any other room its own taskbar
// pins, or nothing ("Couch has nothing pinned yet"). Apps pinned in every room come after, once each.
function menuPinsOf(room, deskPins, everyRoom) {
    var own = !room ? [] : room.menuPins !== null && room.menuPins !== undefined ? room.menuPins
            : room.id === DEFAULT ? strList(deskPins) : (room.pins || []);
    var out = [], seen = {};
    var all = own.concat(strList(everyRoom));
    for (var i = 0; i < all.length; i++) if (!seen[all[i]]) { seen[all[i]] = true; out.push(all[i]); }
    return out;
}
// The room's own list with APP in or out (the every-room list isn't touched: "Pin in every room" does that).
function toggledPin(room, deskPins, everyRoom, app, on) {
    var cur = menuPinsOf(room, deskPins, []).filter(function (x) { return x !== app; });
    if (on) cur.push(app);
    return cur;
}

function find(list, id) {
    for (var i = 0; i < list.length; i++) if (list[i].id === id) return list[i];
    return null;
}

// A name for a new activity that isn't taken yet: "Work", then "Games", "Study"…, then "Activity 2"…
function newName(list) {
    var taken = {};
    for (var i = 0; i < list.length; i++) taken[list[i].name.toLowerCase()] = true;
    var ideas = ["Work", "Games", "Study", "Media", "Projects"];
    for (var j = 0; j < ideas.length; j++) if (!taken[ideas[j].toLowerCase()]) return ideas[j];
    for (var n = 2; ; n++) if (!taken["activity " + n]) return "Activity " + n;
}

function newId(now, rnd) {
    return "a" + Math.floor(now || 0).toString(36) + Math.floor((rnd || 0.5) * 46656).toString(36);
}

// The key a window is remembered by: KWin's own id (the window bridge, WinList) when there is one; otherwise the app
// id and the title it first had.
function winKey(t) {
    if (!t) return "";
    var id = t.kwinId || t.internalId || t.uuid || t.windowId || "";
    if (id) return "k:" + id;
    return "t:" + str(t.appId) + "|" + str(t.title);
}

// Which activity a window is on: what it was put on this session, else where its app's windows go, else the one you
// were on when it opened (decided once, by the caller, and kept in the session map).
function activityOf(key, appId, map, apps, list, current) {
    var a = map && map[key];
    if (a && (a === "*" || find(list, a))) return a;
    var b = apps && apps[appId];
    if (b && find(list, b)) return b;
    return current || DEFAULT;
}

// Switching FROM → TO: windows to hide and to bring back. WINDOWS: [{ key, act, minimized }]. HIDDEN: the keys of
// windows Hearth hid when leaving an activity (only those come back: a window you minimized yourself stays down).
function planSwitch(windows, from, to, hidden) {
    var hide = [], show = [], keep = {};
    var h = {};
    for (var i = 0; i < (hidden || []).length; i++) h[hidden[i]] = true;
    for (var j = 0; j < windows.length; j++) {
        var w = windows[j];
        if (w.act === "*") continue;
        if (w.act === to) {
            if (h[w.key] && w.minimized) show.push(w.key);
        } else if (!w.minimized) {
            hide.push(w.key);
            keep[w.key] = true;
        } else if (h[w.key]) {
            keep[w.key] = true;     // still hidden by Hearth (another activity's): it comes back on its own one
        }
    }
    var still = [];
    for (var k in keep) still.push(k);
    return { hide: hide, show: show, hidden: still };
}

// LB / RB (or Super+Ctrl+A / Super+Shift+Ctrl+A): the next activity in order.
function step(list, cur, dir) {
    if (!list.length) return DEFAULT;
    var i = -1;
    for (var k = 0; k < list.length; k++) if (list[k].id === cur) i = k;
    return list[((i < 0 ? 0 : i) + (dir < 0 ? -1 : 1) + list.length) % list.length].id;
}

// The pins shown in the taskbar on activity ACT: its own list, or the taskbar's own (desk.json) when it has none.
function pinsFor(list, act, deskPins) {
    var a = find(list, act);
    return a && asList(a.pins) ? asList(a.pins) : deskPins;
}

// Pin or unpin ID on an activity with its own list (a copy; never touches desk.json's).
function togglePin(pins, id, on) {
    var p = (pins || []).filter(function (x) { return x !== id; });
    if (on) p.push(id);
    return p;
}

// Session map tidy-up: windows that are gone are forgotten (KEYS: the keys of the windows open now).
function prune(map, keys) {
    var o = {}, live = {};
    for (var i = 0; i < keys.length; i++) live[keys[i]] = true;
    for (var k in map) if (live[k]) o[k] = map[k];
    return o;
}

// ---- Walk-in rules (the Mantel overhaul, board desk-05: "Walks you in when"). Each room keeps a list of rules, each a
// switch that's OFF until you turn it on (red flag 9: nothing moves you by itself unless you turned that rule on):
//   rules: [{ id, when, on, days, from, until, ssid, which, out }]
//     when   "controller" (one wakes up; which: its name, "" = any) · "tv" (a screen comes on; the room's screen, or any)
//            "game" (you start a game in Game Mode) · "time" (from HH:MM, until HH:MM or "", days: [0-6] or all)
//            "wifi" (on the network ssid) · "power" (plugged in)
//     out    walk back out to the room you came from when the rule stops being true (a game ends, the Wi-Fi is left,
//            the TV turns off, unplugged, the time is over); on by default for game, wifi, tv, power, time with until
//   ask: "ask" (Ask first: "The TV just turned on. Walk into Couch?") | "tell" (Walk in and tell me, with Undo in the bar)
// The 1.18 rooms' three switches (auto: { controller, tv, time }) read as the same rules, so nothing changes for them.
var RULE_KINDS = ["controller", "tv", "game", "time", "wifi", "power"];
var RULE_WORDS = { controller: "A controller wakes up", tv: "The TV turns on", game: "You start a game in Game Mode",
                   time: "After a time of day", wifi: "On a Wi-Fi network", power: "Plugged in" };
var ASK = ["ask", "tell"];
function hm(v) { return typeof v === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(v) ? v : ""; }
function rule(r, i) {
    var o = r && typeof r === "object" && !Array.isArray(r) ? r : {};
    if (RULE_KINDS.indexOf(o.when) < 0) return null;
    var days = (asList(o.days) || []).filter(function (d) { return typeof d === "number" && d >= 0 && d <= 6; });
    var out = typeof o.out === "boolean" ? o.out : (o.when === "game" || o.when === "wifi" || o.when === "tv" || o.when === "power" || (o.when === "time" && !!hm(o.until)));
    return { id: str(o.id) || (o.when + (i || 0)), when: o.when, on: o.on === true, days: days, from: hm(o.from), until: hm(o.until),
             ssid: str(o.ssid), which: str(o.which), out: out };
}
function rules(room) {
    var a = room && typeof room === "object" ? room : {};
    var l = (asList(a.rules) || []).map(rule).filter(function (x) { return x; });
    var have = {};
    for (var i = 0; i < l.length; i++) have[l[i].when] = true;
    var old = auto(a.auto);
    // the 1.18 switches, as rules (only when the room has no rule of that kind of its own)
    if (!have.controller && old.controller) l.push({ id: "controller", when: "controller", on: true, days: [], from: "", until: "", ssid: "", which: "", out: false });
    if (!have.tv && old.tv) l.push({ id: "tv", when: "tv", on: true, days: [], from: "", until: "", ssid: "", which: "", out: true });
    if (!have.time && old.time) l.push({ id: "time", when: "time", on: true, days: [], from: old.time, until: "", ssid: "", which: "", out: false });
    return l;
}
function askMode(room) { return room && ASK.indexOf(room.ask) >= 0 ? room.ask : "ask"; }
function minutes(t) { return t ? parseInt(t.slice(0, 2), 10) * 60 + parseInt(t.slice(3), 10) : -1; }
// Is a time rule true at DAY (0 Sunday) and NOW ("HH:MM")? From FROM until UNTIL (over midnight too); no UNTIL: only
// the minute FROM itself (walks you in then, and leaves you there).
function timeTrue(r, day, now) {
    if (r.days.length && r.days.indexOf(day) < 0) return false;
    var n = minutes(now), f = minutes(r.from), u = minutes(r.until);
    if (f < 0) return false;
    if (u < 0) return n === f;
    return f <= u ? n >= f && n < u : n >= f || n < u;
}
// An event happened (EV: { kind, detail, day, now, ssid, plugged }): the room whose ON rule it matches, first in the
// rooms' order, other than the one you're in. → { room, rule, mode } or null. Rules that are off never match.
function matchRule(list, current, ev) {
    for (var i = 0; i < list.length; i++) {
        var room = list[i];
        if (room.id === current) continue;
        var rl = room.rules || rules(room);
        for (var j = 0; j < rl.length; j++) {
            var r = rl[j];
            if (!r.on || r.when !== ev.kind) continue;
            var ok = false;
            if (r.when === "controller") ok = !r.which || r.which === ev.detail;
            else if (r.when === "tv") ok = !room.screen || room.screen === ev.detail;
            else if (r.when === "game") ok = true;
            else if (r.when === "time") ok = timeTrue(r, ev.day, ev.now);
            else if (r.when === "wifi") ok = !!r.ssid && r.ssid === ev.ssid;
            else if (r.when === "power") ok = ev.plugged === true;
            if (ok) return { room: room.id, rule: r, mode: room.ask || askMode(room) };
        }
    }
    return null;
}
// Walked in by rule WALKED ({ room, rule, back }): does EV say that rule stopped (so Hearth walks you back out to
// BACK)? Only when the rule's "out" is on, and only if you're still in that room.
function ruleStopped(walked, current, ev) {
    if (!walked || !walked.rule || !walked.rule.out || walked.room !== current) return false;
    var r = walked.rule;
    if (r.when === "game") return ev.kind === "game-end";
    if (r.when === "tv") return ev.kind === "tv-off";
    if (r.when === "wifi") return ev.kind === "wifi" && ev.ssid !== r.ssid;
    if (r.when === "power") return ev.kind === "power" && ev.plugged === false;
    if (r.when === "time") return ev.kind === "time" && !timeTrue(r, ev.day, ev.now);
    return false;
}
// A rule's line, as desk-05 shows it ("After 7 PM on Fri and Sat", "On the Wi-Fi “Home 5G”").
var DAY_WORDS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
function clock12(t) { var h = parseInt(t.slice(0, 2), 10), m = t.slice(3); return (h % 12 || 12) + (m === "00" ? "" : ":" + m) + " " + (h < 12 ? "AM" : "PM"); }
function ruleWords(r) {
    if (r.when === "time") {
        var ds = r.days.slice().sort().join(",");
        var lead = ds === "1,2,3,4,5" ? "Weekdays " : ds === "0,6" ? "Weekends " : "";
        var d = lead || !r.days.length || r.days.length === 7 ? "" : " on " + r.days.map(function (x) { return DAY_WORDS[x]; }).join(r.days.length === 2 ? " and " : ", ");
        return r.from ? lead + (r.until ? clock12(r.from) + " – " + clock12(r.until) : (lead ? "after " : "After ") + clock12(r.from)) + d : RULE_WORDS.time;
    }
    if (r.when === "wifi") return r.ssid ? "On the Wi-Fi “" + r.ssid + "”" : RULE_WORDS.wifi;
    if (r.when === "game") return "You start a game in Game Mode";
    return RULE_WORDS[r.when];
}
// The short line on a room's card in "Where are you?" ("Weekdays 8 AM – 6 PM · asks first", "You start a game · walks out after").
function ruleLine(room) {
    var l = (room.rules || rules(room)).filter(function (r) { return r.on; });
    if (!l.length) return "";
    var words = l.map(function (r) { return r.when === "game" ? "You start a game" : r.when === "tv" ? "The TV turns on" : r.when === "controller" ? "a controller wakes" : ruleWords(r); });
    var tail = l.some(function (r) { return r.out && r.when === "game"; }) ? "walks out after" : (room.ask || askMode(room)) === "ask" ? "asks first" : "walks in and tells you";
    return words.join(" · ") + " · " + tail;
}

// New room's starting points (desk-01: "Start from: Work · Study · Stream · Kids · Away · a copy of Desk").
var STARTS = [
    { name: "Work", icon: "doc", line: "Mouse and keyboard · quiet", color: "#2f6bff", reach: "family" },
    { name: "Study", icon: "leaf", line: "Focus", color: "#16b97a", reach: "none" },
    { name: "Stream", icon: "film", line: "Going live", color: "#8b5cf6", reach: "none" },
    { name: "Kids", icon: "home", line: "Their own apps", color: "#14b8c6", reach: "family" },
    { name: "Away", icon: "car", line: "Phone and laptop", color: "#16b97a", reach: "all" }
];
function start(name) {
    for (var i = 0; i < STARTS.length; i++) if (STARTS[i].name === name) return STARTS[i];
    return null;
}
// A room's name that isn't taken ("Work", then "Work 2"…).
function freeName(list, name) {
    var taken = {};
    for (var i = 0; i < list.length; i++) taken[list[i].name.toLowerCase()] = true;
    if (!taken[name.toLowerCase()]) return name;
    for (var n = 2; ; n++) if (!taken[(name + " " + n).toLowerCase()]) return name + " " + n;
}

// ---- Each room's own look (the owner, Dec 12, 7:04: "each room can have its own settings, as in looks, bar,
// wallpaper, etc."; board desk-05 "Its own look"). A room keeps only the groups you set to "Just this room":
//   look: { "<group>": { <Settings key>: value, … } }        a group missing = Same in every room (the default)
// Making a group "Just this room" copies what you have now, so nothing changes until you change it in that room.
// While you're in the room, Settings.qml shows these values and saves a change to them into the room, never into
// desktop.json; walking out puts every room-wide value back as it was (nothing is ever written by walking around).
var LOOK_GROUPS = [
    { id: "look", name: "Look", keys: ["look", "subTheme"] },
    { id: "mode", name: "Mode", keys: ["mode", "sunset", "sunsetLight", "sunsetDark"] },
    { id: "accent", name: "Accent", keys: ["accent", "roomAccent"] },
    { id: "wallpaper", name: "Wallpaper", keys: ["wallpaper"] },
    { id: "layout", name: "Layout", keys: ["barLayout", "layout"] },
    { id: "glass", name: "Glass", keys: ["glassMaterial", "panelGlass", "glassClear", "glassTint", "glassBlur", "reduceSeeThrough", "fireboxQuality"] },
    { id: "bar", name: "Bar", keys: ["barEdge", "barStyle", "barSize"] },
    { id: "autohide", name: "Auto-hide bar and dock", keys: ["dockMode"] },
    { id: "dock", name: "Dock", keys: ["dockFloat", "dockStyle"] },
    { id: "dockIcons", name: "Dock icons", keys: ["dockIconSize", "dockGrow"] },
    { id: "barClock", name: "Bar clock and status", keys: ["clockAt", "clock24", "statusPill", "barScreens", "barTv"] },
    { id: "appMenu", name: "App menu", keys: ["appMenu", "menuTiles"] },
    { id: "rightClick", name: "Right-click menu", keys: ["menuStyle"] },
    { id: "frames", name: "Window buttons and frames", keys: ["windowButtons", "frameTint"] },
    { id: "quick", name: "Quick settings", keys: ["quickHidden"] },
    { id: "font", name: "Font", keys: ["fontFamily"] },
    { id: "text", name: "Text size", keys: ["textScale"] },
    { id: "sounds", name: "System sounds", keys: ["soundSet"] },
    { id: "night", name: "Night light", keys: ["nightLight", "nightTemp", "nightMode", "nightFrom", "nightTo"] },
    { id: "sleep", name: "Screen off and sleep", keys: ["screenOffMinutes", "sleepMinutes", "screenOffBattery", "sleepBattery"] },
    { id: "lock", name: "Lock when it wakes", keys: ["lockOnWake"] },
    { id: "controller", name: "Controller", keys: ["pointerSpeed"] }
];
// Which group a Settings key belongs to ("" = none: a key no room can have as its own).
function groupOfKey(k) {
    for (var i = 0; i < LOOK_GROUPS.length; i++) if (LOOK_GROUPS[i].keys.indexOf(k) >= 0) return LOOK_GROUPS[i].id;
    return "";
}
function lookValueOk(v) {
    if (typeof v === "string" || typeof v === "number" || typeof v === "boolean") return true;
    var l = asList(v);
    return !!l && l.every(function (x) { return typeof x === "string"; });
}
// Is GROUP the room's own? Its entry in look, or (rooms made before Dec 18, when Bar held the layout and Dock the
// auto-hide, and Font and text were one group) one of its keys kept under another group's entry; Night light also when
// the room had the 1.18 "Night light here" switch on.
function groupOwn(room, group) {
    var l = room && room.look && typeof room.look === "object" && !Array.isArray(room.look) ? room.look : {};
    if (l[group] && typeof l[group] === "object") return true;
    var grp = lookGroup(group);
    if (!grp) return false;
    for (var g in l) {
        if (!l[g] || typeof l[g] !== "object") continue;
        for (var i = 0; i < grp.keys.length; i++) if (l[g][grp.keys[i]] !== undefined) return true;
    }
    return group === "night" && !!room && room.night === true;
}
function lookGroup(id) { for (var i = 0; i < LOOK_GROUPS.length; i++) if (LOOK_GROUPS[i].id === id) return LOOK_GROUPS[i]; return null; }
// The room's own values, flat ({ look: "glass", barEdge: "left" }); only keys of known groups, only values of the
// right kind (a string, number or boolean).
function lookOver(room) {
    var l = room && room.look && typeof room.look === "object" && !Array.isArray(room.look) ? room.look : {};
    var o = {};
    // the 1.18 "Night light here" switch: night light on in this room (its own Night light group wins)
    if (room && room.night === true) o.nightLight = true;
    for (var g in l) {
        if (!l[g] || typeof l[g] !== "object" || Array.isArray(l[g])) continue;
        for (var k in l[g]) {
            var v = l[g][k];
            if (!groupOfKey(k) || !lookValueOk(v)) continue;
            o[k] = asList(v) && typeof v !== "string" ? asList(v).slice() : v;
        }
    }
    return o;
}
// The room's own text size (desk-05's "Font and text: Inter · 150 %"; couch.rs set_room_text()): K > 0 makes Font and
// text Just this room (its font starts as NOW's) with that size; 0 takes the size out (Accessibility › Text size, every
// room). Apps opened in the room use it (hearth_ui::ui::text_size reads activities.json); Mantel's own text keeps its size.
// Only the room changes, never desktop.json or accessibility.json.
var TEXT_SIZES = [{ value: 0, label: "Accessibility's (every room)" }, { value: 1, label: "Default" }, { value: 1.15, label: "Larger" },
                  { value: 1.3, label: "Large" }, { value: 1.5, label: "Largest" }];
function setRoomText(look, k, now) {
    var l = look && typeof look === "object" && !Array.isArray(look) ? look : {};
    var o = {};
    for (var g in l) o[g] = l[g];
    var t = l.text && typeof l.text === "object" ? l.text : null;
    if (!t) {
        if (!(k > 0)) return o;
        t = setLookGroup(l, "text", true, now).text;
    }
    var v = {};
    for (var key in t) if (key !== "textScale") v[key] = t[key];
    if (k > 0) v.textScale = k;
    o.text = v;
    return o;
}
// "Just this room" for GROUP: the room's look with that group copied from NOW (the values you have), or taken out.
function setLookGroup(look, group, own, now) {
    var o = {};
    var l = look && typeof look === "object" && !Array.isArray(look) ? look : {};
    var grp = lookGroup(group);
    for (var g in l) {
        if (g === group) continue;
        // its keys kept under another group's entry (rooms made before Dec 18) come out with it
        if (grp && l[g] && typeof l[g] === "object" && !Array.isArray(l[g])) {
            var rest = {}, n = 0;
            for (var k in l[g]) if (grp.keys.indexOf(k) < 0) { rest[k] = l[g][k]; n++; }
            if (n || !Object.keys(l[g]).length) o[g] = rest;
        } else o[g] = l[g];
    }
    if (own && grp) {
        var v = {};
        for (var i = 0; i < grp.keys.length; i++) if (now && now[grp.keys[i]] !== undefined) v[grp.keys[i]] = now[grp.keys[i]];
        o[group] = v;
    }
    return o;
}
// A change to KEY saved into the room's own look: into its group, and out of any other group's entry it was kept under.
function putLookKey(look, k, v) {
    var g = groupOfKey(k);
    var l = look && typeof look === "object" && !Array.isArray(look) ? look : {};
    var o = {};
    for (var x in l) {
        if (!l[x] || typeof l[x] !== "object" || Array.isArray(l[x])) continue;
        var e = {};
        for (var y in l[x]) if (y !== k || x === g) e[y] = l[x][y];
        o[x] = e;
    }
    if (!g) return o;
    if (!o[g]) o[g] = {};
    o[g][k] = v;
    return o;
}

// ==================================================================================================================
// Rooms, fully customizable (the owner, Dec 18, 2026: "Rooms needs to be fully customizable"; approved 3:12 am;
// docs/mockups/rooms-fully-custom, checklist docs/mockups/checklists/rooms-fully-custom.md).
// ==================================================================================================================
// Board 2's colours: twelve swatches, any colour (#rrggbb) or "" (the look's own accent).
var ROOM_SWATCHES = ["#f2b01e", "#ff8a3d", "#e8344e", "#ff5fa2", "#8b5cf6", "#2f6bff", "#14b8c6", "#16b97a", "#8cc63f", "#a0785a", "#8a94a6", "#ffffff"];
// Where the room's colour shows (board 2): the accent while you're in it, the bar and Where are you?, window frames.
function colorOn(v) {
    var o = v && typeof v === "object" && !Array.isArray(v) ? v : {};
    return { accent: o.accent !== false, bar: o.bar !== false, frames: o.frames === true };
}
// Letters instead of an icon (one or two, upper case)
function letters(v) { return typeof v === "string" ? v.replace(/\s+/g, "").slice(0, 2).toUpperCase() : ""; }
function lettersFor(name) {
    var w = String(name || "").trim().split(/\s+/).filter(function (x) { return x; });
    return letters(w.length > 1 ? w[0].charAt(0) + w[1].charAt(0) : (w[0] || "R").slice(0, 2));
}
// A hex colour typed in ("f2b01e", "#F2B01E", "#fb1"): "#rrggbb", or "" when it isn't one.
function hexColor(t) {
    var s = String(t || "").trim().replace(/^#/, "").toLowerCase();
    if (/^[0-9a-f]{3}$/.test(s)) s = s.charAt(0) + s.charAt(0) + s.charAt(1) + s.charAt(1) + s.charAt(2) + s.charAt(2);
    return /^[0-9a-f]{6}$/.test(s) ? "#" + s : "";
}

// ---- the room's own PC settings (board 1's rows that aren't Mantel's): kept in the room, used only while you're in it,
// never written into the PC's own files. A field missing (null) = every room's (the PC's own setting).
//   display  { w, h, r }   resolution and refresh of the room's screen (Picture goes to, else the main one)
//   scale    100..300      that screen's scale, in per cent
//   mic      a PipeWire source name
//   notify   { sound: "on" | "soft" | "off", gamesQuiet: bool }        notification sounds
//   cursor   { theme, size }     pointer (theme "" = the PC's; size 24, 32, 48 or 64 px)
//   icons    an icon theme
//   kbd      { layouts: [{ layout, variant }] }                          keyboard layout
//   shortcuts [{ keys: "W-g", app: "steam.desktop" }]                   its own keyboard shortcuts (on top of every room's)
//   controller { mode: "mouse" | "steam" | "off" }   the controller drives the mouse (Hearth's controller mouse), Steam's
//            own desktop layout drives it (Hearth's steps aside), or it doesn't move the pointer at all
//   startup  [.desktop ids]   start with Hearth when you sign in here (instead of every room's start-up apps)
//   defaults { kind: .desktop id }   default apps (hearth-system's kinds: browser, video, music, image, …)
//   vpn      { on: bool, name: "" }       a VPN connection up while you're in it, or every VPN off
//   gameMode "ask" | "open" | "off"       Game Mode when you walk in
//   waited   "leave" | "centre"           what waited while Focus held it: shown when you leave, or only in the centre
var PC_FIELDS = ["display", "scale", "mic", "notify", "cursor", "icons", "kbd", "shortcuts", "controller", "startup", "defaults", "vpn", "gameMode", "waited"];
function num(v, lo, hi) { return typeof v === "number" && isFinite(v) && v >= lo && v <= hi ? v : null; }
function isObj(v) { return !!v && typeof v === "object" && !Array.isArray(v); }
function pcOf(a) {
    var o = isObj(a) ? a : {}, pc = {};
    var d = o.display;
    pc.display = isObj(d) && num(d.w, 320, 16384) && num(d.h, 200, 16384) ? { w: d.w, h: d.h, r: num(d.r, 1, 1000) || 60 } : null;
    pc.scale = num(o.scale, 50, 400);
    pc.mic = typeof o.mic === "string" && o.mic ? o.mic : null;
    pc.notify = isObj(o.notify) ? { sound: ["on", "soft", "off"].indexOf(o.notify.sound) >= 0 ? o.notify.sound : "on", gamesQuiet: o.notify.gamesQuiet === true } : null;
    pc.cursor = isObj(o.cursor) ? { theme: str(o.cursor.theme), size: [16, 24, 32, 36, 48, 64, 72, 96].indexOf(o.cursor.size) >= 0 ? o.cursor.size : 24 } : null;
    pc.icons = typeof o.icons === "string" && o.icons ? o.icons : null;
    var kl = isObj(o.kbd) ? (asList(o.kbd.layouts) || []).filter(function (x) { return isObj(x) && typeof x.layout === "string" && /^[a-z]{2,8}$/.test(x.layout); })
                                                          .map(function (x) { return { layout: x.layout, variant: str(x.variant) }; }) : [];
    pc.kbd = kl.length ? { layouts: kl } : null;
    var sc = asList(o.shortcuts);
    pc.shortcuts = sc ? sc.filter(function (x) { return isObj(x) && keysOk(x.keys) && typeof x.app === "string" && x.app; })
                          .map(function (x) { return { keys: x.keys, app: x.app }; }) : null;
    pc.controller = isObj(o.controller) ? { mode: ["mouse", "steam", "off"].indexOf(o.controller.mode) >= 0 ? o.controller.mode : "mouse" } : null;
    pc.startup = asList(o.startup) ? strList(o.startup) : null;
    if (isObj(o.defaults)) {
        var df = {}, n = 0;
        for (var k in o.defaults) if (/^[a-z]+$/.test(k) && typeof o.defaults[k] === "string" && o.defaults[k]) { df[k] = o.defaults[k]; n++; }
        pc.defaults = df;
    } else pc.defaults = null;
    pc.vpn = isObj(o.vpn) ? { on: o.vpn.on === true, name: str(o.vpn.name) } : null;
    pc.gameMode = ["ask", "open", "off"].indexOf(o.gameMode) >= 0 ? o.gameMode : null;
    pc.waited = ["leave", "centre"].indexOf(o.waited) >= 0 ? o.waited : null;
    return pc;
}
// labwc's key names: modifiers W (Super), C, A, S joined with "-", then a key ("W-g", "W-S-Return", "C-A-t")
function keysOk(k) { return typeof k === "string" && /^([WCAS]-){1,4}[A-Za-z0-9_]+$/.test(k); }
function keysWords(k) {
    if (!keysOk(k)) return "";
    var parts = k.split("-"), key = parts.pop();
    var m = { W: "Super", C: "Ctrl", A: "Alt", S: "Shift" };
    return parts.map(function (p) { return m[p]; }).concat([key.length === 1 ? key.toUpperCase() : key]).join("+");
}
// "Super+G" (as typed or picked) → "W-g"
function keysFrom(words) {
    var parts = String(words || "").split("+").map(function (x) { return x.trim(); }).filter(function (x) { return x; });
    if (parts.length < 2) return "";
    var m = { super: "W", win: "W", ctrl: "C", control: "C", alt: "A", shift: "S" }, mods = [];
    for (var i = 0; i < parts.length - 1; i++) { var x = m[parts[i].toLowerCase()]; if (!x || mods.indexOf(x) >= 0) return ""; mods.push(x); }
    var key = parts[parts.length - 1];
    key = key.length === 1 ? key.toLowerCase() : key;
    var k = mods.join("-") + "-" + key;
    return keysOk(k) ? k : "";
}

// ---- board 1: every setting a room can have as its own, in the board's sections and order (44 rows). kind:
//   "group"  a LOOK_GROUPS group (Settings.qml keys: applied by Settings.applyRoom while you're in the room)
//   "field"  a room field (the room's own when it has one; every room's when it doesn't)
//   "pc"     a PC_FIELDS entry (applied by hearth-room-pc and Activities.qml when you walk in)
//   "blocks" its own desktop blocks (blocks.js), or Desk's
var SECTIONS = [
    { id: "look", name: "Look and desktop" }, { id: "bar", name: "Bar and dock" }, { id: "menus", name: "Menus and windows" },
    { id: "text", name: "Text, icons and pointer" }, { id: "sound", name: "Sound" }, { id: "reach", name: "Who can reach you" },
    { id: "display", name: "Display" }, { id: "power", name: "Power and sleep" }, { id: "keys", name: "Controller and keys" },
    { id: "apps", name: "Apps and network" }
];
var SETTINGS = [
    { id: "look", sec: "look", name: "Look", icon: "palette", kind: "group", group: "look", page: "appearance" },
    { id: "mode", sec: "look", name: "Light or dark", icon: "moon", kind: "group", group: "mode", page: "appearance" },
    { id: "accent", sec: "look", name: "Accent", icon: "palette", kind: "group", group: "accent", page: "appearance" },
    { id: "wallpaper", sec: "look", name: "Wallpaper", icon: "image", kind: "group", group: "wallpaper", page: "appearance" },
    { id: "layout", sec: "look", name: "Layout", icon: "window", kind: "group", group: "layout", page: "desktop-layout" },
    { id: "glass", sec: "look", name: "Glass", icon: "sparkle", kind: "group", group: "glass", page: "glass" },
    { id: "blocks", sec: "look", name: "Desktop blocks", icon: "grid", kind: "blocks" },
    { id: "bar", sec: "bar", name: "Bar", icon: "menu", kind: "group", group: "bar", page: "bar-dock" },
    { id: "autohide", sec: "bar", name: "Auto-hide bar and dock", icon: "eye", kind: "group", group: "autohide", page: "bar-dock" },
    { id: "dock", sec: "bar", name: "Dock", icon: "pin", kind: "group", group: "dock", page: "bar-dock" },
    { id: "dockIcons", sec: "bar", name: "Dock icons", icon: "search", kind: "group", group: "dockIcons", page: "bar-dock" },
    { id: "pins", sec: "bar", name: "Bar and dock apps", icon: "pin", kind: "field", field: "pins" },
    { id: "barClock", sec: "bar", name: "Bar clock and status", icon: "clock", kind: "group", group: "barClock", page: "bar-dock" },
    { id: "appMenu", sec: "menus", name: "App menu", icon: "grid", kind: "group", group: "appMenu", page: "bar-dock" },
    { id: "rightClick", sec: "menus", name: "Right-click menu", icon: "mouse", kind: "group", group: "rightClick", page: "appearance" },
    { id: "frames", sec: "menus", name: "Window buttons and frames", icon: "window", kind: "group", group: "frames", page: "desktop-layout" },
    { id: "windows", sec: "menus", name: "Windows", icon: "folder", kind: "field", field: "windows" },
    { id: "quick", sec: "menus", name: "Quick settings", icon: "bolt", kind: "group", group: "quick", page: "quick" },
    { id: "font", sec: "text", name: "Font", icon: "doc", kind: "group", group: "font", page: "fonts" },
    { id: "text", sec: "text", name: "Text size", icon: "doc", kind: "group", group: "text", page: "accessibility" },
    { id: "icons", sec: "text", name: "Icon theme", icon: "grid", kind: "pc", field: "icons" },
    { id: "cursor", sec: "text", name: "Pointer", icon: "mouse", kind: "pc", field: "cursor" },
    { id: "sink", sec: "sound", name: "Sound output", icon: "vol", kind: "field", field: "sink" },
    { id: "mic", sec: "sound", name: "Microphone", icon: "mic", kind: "pc", field: "mic" },
    { id: "sounds", sec: "sound", name: "System sounds", icon: "music", kind: "group", group: "sounds", page: "sounds" },
    { id: "notify", sec: "sound", name: "Notification sounds", icon: "bell", kind: "pc", field: "notify" },
    { id: "reach", sec: "reach", name: "Focus", icon: "moon", kind: "field", field: "reach" },
    { id: "waited", sec: "reach", name: "What waited", icon: "bell", kind: "pc", field: "waited" },
    { id: "screen", sec: "display", name: "Picture goes to", icon: "tv", kind: "field", field: "screen" },
    { id: "display", sec: "display", name: "Resolution", icon: "display", kind: "pc", field: "display" },
    { id: "scale", sec: "display", name: "Scale", icon: "search", kind: "pc", field: "scale" },
    { id: "night", sec: "display", name: "Night light", icon: "sun", kind: "group", group: "night", page: "display" },
    { id: "power", sec: "power", name: "Fan and power", icon: "fan", kind: "field", field: "power" },
    { id: "sleep", sec: "power", name: "Screen off and sleep", icon: "sleep", kind: "group", group: "sleep", page: "power" },
    { id: "lock", sec: "power", name: "Lock when it wakes", icon: "lock", kind: "group", group: "lock", page: "signin" },
    { id: "controller", sec: "keys", name: "Controller", icon: "pad", kind: "pc", field: "controller", group: "controller" },
    { id: "shortcuts", sec: "keys", name: "Shortcuts", icon: "kbd", kind: "pc", field: "shortcuts" },
    { id: "kbd", sec: "keys", name: "Keyboard layout", icon: "globe", kind: "pc", field: "kbd" },
    { id: "opens", sec: "apps", name: "Opens when you walk in", icon: "rocket", kind: "field", field: "opens" },
    { id: "startup", sec: "apps", name: "Starts with Hearth here", icon: "restart", kind: "pc", field: "startup" },
    { id: "defaults", sec: "apps", name: "Default apps", icon: "open", kind: "pc", field: "defaults" },
    { id: "recent", sec: "apps", name: "Recent files", icon: "clock", kind: "field", field: "recent" },
    { id: "vpn", sec: "apps", name: "VPN", icon: "shield", kind: "pc", field: "vpn" },
    { id: "gameMode", sec: "apps", name: "Game Mode", icon: "pad", kind: "pc", field: "gameMode" }
];
function setting(id) { for (var i = 0; i < SETTINGS.length; i++) if (SETTINGS[i].id === id) return SETTINGS[i]; return null; }
function sectionRows(sec) { return SETTINGS.filter(function (s) { return s.sec === sec; }); }
// The field rows' "every room" (nothing of the room's own): what parse() gives a room without the key.
var FIELD_EMPTY = { pins: null, windows: "", sink: "", reach: "all", screen: "", power: "", opens: [], recent: "own" };
// Is setting ID the room's own?
function rowOwn(room, id) {
    var s = setting(id);
    if (!room || !s) return false;
    if (s.kind === "group") return groupOwn(room, s.group) || (id === "controller" && !!room.pc && room.pc.controller !== null);
    if (s.kind === "blocks") return room.ownBlocks !== false && room.id !== DEFAULT;
    if (s.kind === "pc") return !!room.pc && room.pc[s.field] !== null && room.pc[s.field] !== undefined || (id === "controller" && groupOwn(room, "controller"));
    if (s.field === "opens") return (room.opens || []).length > 0;
    if (s.field === "pins") return room.pins !== null && room.pins !== undefined;
    if (s.field === "reach") return (room.has || []).indexOf("reach") >= 0 || room.reach !== "all" || (room.through || []).length > 0;
    if (s.field === "recent") return (room.has || []).indexOf("recent") >= 0;
    return room[s.field] !== undefined && room[s.field] !== FIELD_EMPTY[s.field] && room[s.field] !== null;
}
function ownCount(room) { var n = 0; for (var i = 0; i < SETTINGS.length; i++) if (rowOwn(room, SETTINGS[i].id)) n++; return n; }
// The rows a filter shows (board 1: All 44 · Couch's own · Every room's), and a search over their names.
function rowsShown(room, filter, find) {
    var q = String(find || "").trim().toLowerCase();
    return SETTINGS.filter(function (s) {
        if (filter === "own" && !rowOwn(room, s.id)) return false;
        if (filter === "every" && rowOwn(room, s.id)) return false;
        return !q || s.name.toLowerCase().indexOf(q) >= 0 || sectionName(s.sec).toLowerCase().indexOf(q) >= 0;
    });
}
function sectionName(id) { for (var i = 0; i < SECTIONS.length; i++) if (SECTIONS[i].id === id) return SECTIONS[i].name; return ""; }
// Make setting ID the room's own (copying NOW: the Settings values you have, and PC: what the PC has now, so nothing
// changes until you change it) or every room's again (↺). → the changes for Activities.put (a room's keys).
//   now: Settings.qml values ({ key: value }); pcNow: { display, scale, mic, cursor, icons, kbd, … } read live
function setOwn(room, id, own, now, pcNow) {
    var s = setting(id), ch = {};
    if (!room || !s) return ch;
    if (s.kind === "group") {
        ch.look = setLookGroup(room.look, s.group, own, now);
        if (s.group === "night" && !own && room.night === true) ch.night = false;
        if (id === "controller") ch.controller = own ? (pcNow && pcNow.controller ? pcNow.controller : { mode: "mouse" }) : null;
        return ch;
    }
    if (s.kind === "blocks") { ch.ownBlocks = own; return ch; }
    if (s.kind === "pc") {
        if (!own) { ch[s.field] = null; return ch; }
        var v = pcNow && pcNow[s.field] !== undefined && pcNow[s.field] !== null ? pcNow[s.field] : PC_START[s.field];
        ch[s.field] = JSON.parse(JSON.stringify(v));
        return ch;
    }
    if (s.field === "pins") ch.pins = own ? strList(pcNow && pcNow.pins) : null;
    else if (s.field === "reach") { if (own) ch.reach = room.reach || "all"; else { ch.reach = "all"; ch.through = []; } }
    else if (s.field === "recent") ch.recent = own ? recentMode(room) : undefined;
    else if (s.field === "opens") ch.opens = own ? strList(pcNow && pcNow.opens) : [];
    else ch[s.field] = own ? (pcNow && pcNow[s.field] !== undefined ? pcNow[s.field] : room[s.field]) : FIELD_EMPTY[s.field];
    return ch;
}
// What a PC row starts as when the PC can't say (nothing read yet): the PC's own behaviour, written down.
var PC_START = { display: null, scale: 100, mic: "", notify: { sound: "on", gamesQuiet: false }, cursor: { theme: "", size: 24 },
                 icons: "", kbd: { layouts: [{ layout: "us", variant: "" }] }, shortcuts: [], controller: { mode: "mouse" },
                 startup: [], defaults: {}, vpn: { on: false, name: "" }, gameMode: "ask", waited: "leave" };
// Reset room (board 1's "Reset Couch…"): every setting back to every room's. Name, icon, colour, line, rules and its
// windows stay. → the changes for Activities.put.
function resetRoom(room) {
    var ch = { look: {}, night: false, ownBlocks: room && room.id !== DEFAULT ? false : true, pins: null, windows: "", sink: "", reach: "all", through: [],
               screen: "", power: "", opens: [], recent: undefined };
    for (var i = 0; i < PC_FIELDS.length; i++) ch[PC_FIELDS[i]] = null;
    return ch;
}

// ---- the words under each row (board 1) and in the table (board 4). v: { settings: Settings.qml values (the room's
// while you're in it, else desktop.json's), pc: the PC's own live values, names: { app id: name }, screens, sinks }.
function onOff(b) { return b ? "On" : "Off"; }
function pct(x) { return Math.round(x * 100) + " %"; }
function minWords(m) { return !m ? "never" : m >= 60 ? (m / 60) + " h" : m + " min"; }
function capital(t) { t = String(t || ""); return t.charAt(0).toUpperCase() + t.slice(1); }
var CONTROLLER_WORDS = { mouse: "Drives the mouse", steam: "Steam layout", off: "Off" };
var DEFAULT_KINDS = ["browser", "video", "music", "image", "files", "text", "email", "terminal"];
function rowWords(room, id, v) {
    var s = setting(id), set = v && v.settings ? v.settings : {}, nm = v && v.names ? v.names : {};
    var pc = room && room.pc ? room.pc : {}, live = v && v.pc ? v.pc : {};
    function app(x) { return nm[x] || String(x).replace(/\.desktop$/, ""); }
    var own = rowOwn(room, id);
    var P = own && s.kind === "pc" ? pc : live;
    switch (id) {
    case "look": return capital(set.look || "hearth") + (set.subTheme ? " · " + capital(set.subTheme) : "");
    case "mode": return set.sunset ? "Light by day, dark at night" : capital(set.mode || "dark");
    case "accent": return room && room.color && set.roomAccent !== "own" ? room.name + "'s " + colorName(room.color) : set.accent ? colorName(set.accent) : "The look's own";
    case "wallpaper": return wallWords(set.wallpaper || (room && room.wallpaper));
    case "layout": return set.barLayout === "liquid" ? "Liquid Glass" : capital(set.barLayout || set.layout || "classic");
    case "glass": return (set.glassMaterial === "on" ? "On" : "Off") + (typeof set.glassBlur === "number" ? " · blur " + set.glassBlur : "") +
                         (typeof set.panelGlass === "number" ? " · see-through " + Math.round(set.panelGlass * (set.panelGlass <= 1 ? 100 : 1)) + " %" : "");
    case "blocks": return own ? "Its own · " + (v && v.blocks ? v.blocks : "no blocks") : "Desk's";
    case "bar": return capital(set.barEdge || "bottom") + " · " + capital(set.barStyle || "medium") + (set.barSize ? ", " + set.barSize + " px" : "");
    case "autohide": return set.dockMode === "autohide" || set.dockMode === "hide" ? "Hides for windows" : "Always shown";
    case "dock": return (set.dockFloat ? "Floating" : "Along the edge") + (set.dockStyle ? " · " + capital(set.dockStyle) : "");
    case "dockIcons": return (set.dockIconSize || 48) + " px" + (set.dockGrow ? " · grow under the pointer" : "");
    case "pins": return own ? listWords((room.pins || []).map(app), "nothing pinned") : "The taskbar's";
    case "barClock": return (set.clock24 ? "24-hour" : "One line") + (set.statusPill ? " · status pill" : "") + (set.barTv ? " · bigger on the TV" : "");
    case "appMenu": return capital(set.appMenu || "centred") + (set.menuTiles ? " · tiles" : "");
    case "rightClick": return capital(set.menuStyle || "hearth");
    case "frames": return (set.windowButtons && set.windowButtons.indexOf("close,") === 0 ? "Left" : "Right") + (typeof set.frameTint === "number" ? " · tint " + Math.round(set.frameTint * (set.frameTint <= 1 ? 100 : 1)) + " %" : "");
    case "windows": return room && room.windows === "every" ? "Every room's" : "Only this room's";
    case "quick": return own ? "Its own tiles" : "Every room's tiles";
    case "font": return set.fontFamily || "The look's";
    case "text": return pct(set.textScale || 1);
    case "icons": return P.icons || "Hearth's";
    case "cursor": return P.cursor ? (P.cursor.theme || "The PC's") + " · " + (P.cursor.size >= 40 ? "Large" : P.cursor.size >= 30 ? "Medium" : "Small") : "The PC's";
    case "sink": return own ? (v && v.sinks && v.sinks[room.sink] || room.sink) : (live.sink || "As it is");
    case "mic": return P.mic ? (v && v.sources && v.sources[P.mic] || P.mic) : "As it is";
    case "sounds": return capital(set.soundSet || "hearth");
    case "notify": return P.notify ? { on: "On", soft: "Soft", off: "Off" }[P.notify.sound] + (P.notify.gamesQuiet ? " · games quiet" : "") : "On";
    case "reach": return own ? (room.reach === "family" ? "Family only" + ((room.through || []).length ? " · " + room.through.length + " come through" : "") : room.reach === "none" ? "Nobody" : "Everyone") : "Everyone";
    case "waited": return (P.waited || "leave") === "leave" ? "Shown when you leave" : "In the notification centre";
    case "screen": return own ? (v && v.screens && v.screens[room.screen] || room.screen) : "Every screen";
    case "display": return P.display ? P.display.w + " × " + P.display.h + " · " + Math.round(P.display.r) + " Hz" : "As the screen is";
    case "scale": return (P.scale || 100) + " %";
    case "night": return !set.nightLight ? "Off" : (set.nightMode === "always" ? "Always" : set.nightMode === "location" ? "Sunset to sunrise" : "From " + clock12(set.nightFrom || "19:30")) + " · warm " + (set.nightTemp || 3700) + " K";
    case "power": return own ? POWER_WORDS[room.power] : "Balanced";
    case "sleep": return minWords(set.screenOffMinutes) + " · " + minWords(set.sleepMinutes);
    case "lock": return onOff(set.lockOnWake);
    case "controller": return CONTROLLER_WORDS[P.controller ? P.controller.mode : "mouse"] + (typeof set.pointerSpeed === "number" && Math.abs(set.pointerSpeed - 1) > 0.05 ? " · " + (set.pointerSpeed > 1 ? "faster" : "slower") : "");
    case "shortcuts": return P.shortcuts && P.shortcuts.length ? keysWords(P.shortcuts[0].keys) + " opens " + app(P.shortcuts[0].app) + (P.shortcuts.length > 1 ? " · +" + (P.shortcuts.length - 1) : "") : "Every room's";
    case "kbd": return P.kbd ? P.kbd.layouts.map(function (l) { return l.layout.toUpperCase() + (l.variant ? " (" + l.variant + ")" : ""); }).join(", ") : "The PC's";
    case "opens": return own ? listWords(room.opens.map(app), "nothing") : "Nothing";
    case "startup": return P.startup ? listWords(P.startup.map(app), "nothing") : "Every room's";
    case "defaults": var k = P.defaults ? Object.keys(P.defaults) : []; return k.length ? capital(k[0]) + ": " + app(P.defaults[k[0]]) + (k.length > 1 ? " · +" + (k.length - 1) : "") : "The PC's";
    case "recent": return RECENT_WORDS[recentMode(room)];
    case "vpn": return P.vpn ? (P.vpn.on ? (P.vpn.name || "On") : "Off" + (room && own ? " in " + room.name : "")) : "As it is";
    case "gameMode": return { ask: "Asks to open when you walk in", open: "Opens when you walk in", off: "Stays closed" }[P.gameMode || "off"];
    }
    return "";
}
function listWords(l, none) { return !l.length ? capital(none) : l.length <= 2 ? l.join(", ") : l.slice(0, 2).join(", ") + " +" + (l.length - 2); }
function wallWords(w) {
    w = String(w || "");
    if (!w) return "The look's own";
    if (w.indexOf("anim:") === 0) return capital(w.slice(5)) + ", moving";
    if (w.indexOf("builtin:") === 0) return capital(w.slice(8).replace(/[-_]/g, " "));
    return w.replace(/^.*\//, "").replace(/\.[a-z]+$/i, "");
}
var COLOR_NAMES = { "#f2b01e": "yellow", "#ff8a3d": "orange", "#e8344e": "red", "#ff5fa2": "pink", "#8b5cf6": "purple", "#2f6bff": "blue",
                    "#14b8c6": "teal", "#16b97a": "green", "#8cc63f": "lime", "#a0785a": "brown", "#8a94a6": "grey", "#ffffff": "white" };
function colorName(c) { return COLOR_NAMES[String(c || "").toLowerCase()] || String(c || "").toUpperCase(); }

// ---- board 4's "What's different between rooms": the settings at least one room has as its own (all 44 with Show all).
function differing(list, all) {
    return SETTINGS.filter(function (s) { return all || list.some(function (r) { return rowOwn(r, s.id); }); });
}

// ---- the one-time ask (board 1's card): you change a Settings key while you're in a room that doesn't have it as its
// own. → null (nothing to ask: Desk, the room has it as its own, a key no room can have, rooms off, or "Don't ask again")
// or { room, key, group, row }.
// With "Don't ask again" the room's remembered answer is used without asking: auto true (Just in <room>) or null (every room).
function askFor(room, key, roomsOff) {
    if (!room || room.id === DEFAULT || roomsOff) return null;
    var g = groupOfKey(key);
    if (!g || groupOwn(room, g)) return null;
    if (room.dontAsk && room.askAnswer !== "here") return null;
    var row = null;
    for (var i = 0; i < SETTINGS.length; i++) if (SETTINGS[i].group === g) { row = SETTINGS[i]; break; }
    return row ? { room: room.id, key: key, group: g, row: row.id, auto: room.dontAsk === true } : null;
}
// "Just in Couch": the room's look with the group made its own from NOW (the values before the change, as every room has
// them) and the new value in it. desktop.json gets the old value back (the caller writes it).
function justHere(room, key, value, before) {
    var g = groupOfKey(key);
    var look = setLookGroup(room.look, g, true, before);
    look[g][key] = value;
    return look;
}

// ---- board 2: place in the list (Super+N follows it), duplicate, export, share, import, ready-made rooms
// The list in a new order (IDS): each room's "order" as the changes to merge ({ id: order }). Desk stays first.
function orderOf(ids) {
    var o = {}, n = 1;
    for (var i = 0; i < ids.length; i++) { if (ids[i] === DEFAULT) { o[DEFAULT] = -1; continue; } o[ids[i]] = n++; }
    return o;
}
// Move ID one place earlier (dir < 0) or later, or to place AT (0-based; drag to reorder). → the new order of ids.
function moved(list, id, dir, at) {
    var ids = list.map(function (r) { return r.id; }).filter(function (x) { return x !== DEFAULT; });
    var i = ids.indexOf(id);
    if (i < 0) return list.map(function (r) { return r.id; });
    ids.splice(i, 1);
    var j = typeof at === "number" ? Math.max(0, Math.min(ids.length, at)) : Math.max(0, Math.min(ids.length, i + (dir < 0 ? -1 : 1)));
    ids.splice(j, 0, id);
    return [DEFAULT].concat(ids);
}
// Super+N: the Nth room in the list (1-based; Desk is 1). "" when there isn't one.
function nth(list, n) { return n >= 1 && n <= list.length && n <= 9 ? list[n - 1].id : ""; }
function placeOf(list, id) { for (var i = 0; i < list.length; i++) if (list[i].id === id) return i + 1; return 0; }

// Duplicate (board 2): "all" everything, "settings" only its settings (no windows, rules, apps that open, pins), "empty"
// just its name, icon and colour. RAW: its activities.json entry. → the new room's entry.
var ROOM_KEYS_SETTINGS = ["look", "night", "screen", "sink", "reach", "through", "power", "windows", "recent", "ownBlocks"].concat(PC_FIELDS);
function duplicate(raw, list, mode) {
    var src = isObj(raw) ? raw : {}, o = {};
    var base = { name: freeName(list, (str(src.name) || "Room") + (mode === "empty" ? "" : " copy")), icon: src.icon, color: src.color, line: str(src.line), pic: src.pic, letters: src.letters };
    for (var k in base) if (base[k] !== undefined && base[k] !== "") o[k] = base[k];
    if (mode === "empty") return o;
    var keys = mode === "settings" ? ROOM_KEYS_SETTINGS : Object.keys(src);
    for (var i = 0; i < keys.length; i++) {
        var key = keys[i];
        if (key === "name" || key === "order" || key === "vol" || src[key] === undefined || (mode !== "settings" && key === "rules")) continue;
        o[key] = JSON.parse(JSON.stringify(src[key]));
    }
    return o;
}
// Export or share (board 2): what goes in. People ("through") and Wi-Fi names and places stay on this PC unless ticked.
var EXPORT_PARTS = [
    { id: "settings", name: "Settings and look", on: true }, { id: "wallpaper", name: "Wallpaper picture", on: true },
    { id: "blocks", name: "Desktop blocks", on: true }, { id: "apps", name: "Bar and dock apps", on: true },
    { id: "rules", name: "Walk-in rules", on: true }, { id: "shortcuts", name: "Shortcuts", on: true },
    { id: "people", name: "People in Who can reach you", on: false }, { id: "places", name: "Wi-Fi names and places", on: false }
];
function exportTicks(t) { var o = {}; for (var i = 0; i < EXPORT_PARTS.length; i++) o[EXPORT_PARTS[i].id] = t && typeof t[EXPORT_PARTS[i].id] === "boolean" ? t[EXPORT_PARTS[i].id] : EXPORT_PARTS[i].on; return o; }
// → the .hearthroom file's object: { hearthroom: 1, room: {…}, blocks: { "<surface>|<id>": record }, wallpaperFile, rules }
// RAW: the room's activities.json entry; BLOCKS: blocks.json (or null); RULES: the room's rules in the one list.
function exportRoom(raw, blocksFile, roomId, ticks, rules) {
    var t = exportTicks(ticks), src = isObj(raw) ? raw : {}, room = {};
    var always = ["name", "icon", "color", "line", "letters", "colorOn", "inSwitcher", "inMenu", "quick"];
    for (var i = 0; i < always.length; i++) if (src[always[i]] !== undefined) room[always[i]] = src[always[i]];
    if (t.settings) for (var j = 0; j < ROOM_KEYS_SETTINGS.length; j++) {
        var k = ROOM_KEYS_SETTINGS[j];
        if (src[k] === undefined || k === "through" || k === "shortcuts") continue;
        room[k] = JSON.parse(JSON.stringify(src[k]));
    }
    if (t.settings && room.look && !t.wallpaper && room.look.wallpaper) { room.look = JSON.parse(JSON.stringify(room.look)); delete room.look.wallpaper; }
    if (t.wallpaper && src.wallpaper) room.wallpaper = src.wallpaper;
    if (t.apps) { if (src.pins !== undefined) room.pins = src.pins; if (src.menuPins !== undefined) room.menuPins = src.menuPins; if (src.opens !== undefined) room.opens = src.opens; }
    if (t.shortcuts && src.shortcuts !== undefined) room.shortcuts = src.shortcuts;
    if (t.people && src.through !== undefined) room.through = src.through;
    if (!t.places) { delete room.screen; delete room.sink; delete room.mic; }
    var out = { hearthroom: 1, room: room };
    if (t.blocks && isObj(blocksFile)) {
        var b = {}, pre = "b:" + roomId + "|", spre = "s:" + roomId + "|";
        for (var key in blocksFile) {
            if (key.indexOf(pre) === 0) b["b:" + key.slice(pre.length)] = blocksFile[key];
            else if (key.indexOf(spre) === 0) b["s:" + key.slice(spre.length)] = blocksFile[key];
        }
        out.blocks = b;
    }
    if (t.rules) out.rules = (rules || []).map(function (r) {
        var c = JSON.parse(JSON.stringify(r)); delete c.room;
        if (!t.places) { if (c.when === "wifi" || c.when === "place") c.on = false; c.ssid = ""; c.place = ""; c.also = (c.also || []).filter(function (a) { return a.when !== "wifi" && a.when !== "place"; }); }
        return c;
    });
    return out;
}
// Reading a .hearthroom (a file, a share code or one of your devices) → { room, blocks, rules, missing: [app ids not
// on this PC] } or { error } in plain words. APPS: the app ids installed here.
function importRoom(obj, list, apps) {
    if (!isObj(obj) || obj.hearthroom !== 1 || !isObj(obj.room)) return { error: "That isn't a Hearth room. A room comes as a .hearthroom file or a share code starting HR1." };
    var room = JSON.parse(JSON.stringify(obj.room));
    room.name = freeName(list, str(room.name).trim() || "Room");
    var have = {}, missing = [];
    for (var i = 0; i < (apps || []).length; i++) have[apps[i]] = true;
    var ids = strList(room.pins).concat(strList(room.opens), strList(room.startup));
    for (var j = 0; j < ids.length; j++) if (apps && !have[ids[j]] && missing.indexOf(ids[j]) < 0) missing.push(ids[j]);
    var rl = asList(obj.rules) || [];
    return { room: room, blocks: isObj(obj.blocks) ? obj.blocks : {}, rules: rl.map(function (r, k) { return gRule(r, k); }).filter(function (r) { return r; }), missing: missing };
}
// The blocks of an imported room, under its new id (for blocks.json).
function importBlocks(blocks, roomId) {
    var o = {};
    for (var k in (blocks || {})) {
        if (k.indexOf("b:") === 0) o["b:" + roomId + "|" + k.slice(2)] = blocks[k];
        else if (k.indexOf("s:") === 0) o["s:" + roomId + "|" + k.slice(2)] = blocks[k];
    }
    return o;
}
// A share code: "HR1:" and the .hearthroom as base64 (UTF-8). Hearth's own: no server is involved.
var B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
function utf8(s) { return unescape(encodeURIComponent(s)); }
function fromUtf8(s) { return decodeURIComponent(escape(s)); }
function b64(s) {
    var o = "", i = 0;
    for (; i < s.length; i += 3) {
        var a = s.charCodeAt(i), b = i + 1 < s.length ? s.charCodeAt(i + 1) : NaN, c = i + 2 < s.length ? s.charCodeAt(i + 2) : NaN;
        var n = (a << 16) | ((b || 0) << 8) | (c || 0);
        o += B64.charAt(n >> 18 & 63) + B64.charAt(n >> 12 & 63) + (isNaN(b) ? "=" : B64.charAt(n >> 6 & 63)) + (isNaN(c) ? "=" : B64.charAt(n & 63));
    }
    return o;
}
function unb64(t) {
    var s = String(t).replace(/[^A-Za-z0-9+/]/g, ""), o = "";
    for (var i = 0; i < s.length; i += 4) {
        var n = (B64.indexOf(s.charAt(i)) << 18) | (B64.indexOf(s.charAt(i + 1)) << 12) | ((B64.indexOf(s.charAt(i + 2)) & 63) << 6) | (B64.indexOf(s.charAt(i + 3)) & 63);
        o += String.fromCharCode(n >> 16 & 255);
        if (i + 2 < s.length) o += String.fromCharCode(n >> 8 & 255);
        if (i + 3 < s.length) o += String.fromCharCode(n & 255);
    }
    return o;
}
function shareCode(obj) { return "HR1:" + b64(utf8(JSON.stringify(obj))); }
function readShareCode(code) {
    var c = String(code || "").trim();
    if (c.indexOf("HR1:") !== 0) return null;
    try { return JSON.parse(fromUtf8(unb64(c.slice(4)))); } catch (e) { return null; }
}
// A room's file name ("couch.hearthroom")
function fileName(name) { return (String(name || "room").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "room") + ".hearthroom"; }
// Or start from (board 2): Work, Study, Stream, Kids, Night (and the older starts)
var READY = ["Work", "Study", "Stream", "Kids", "Night"];
STARTS.push({ name: "Night", icon: "moon", line: "Quiet and warm", color: "#8b5cf6", reach: "family" });

// ---- board 3: switching by itself. ONE ordered list of rules for every room (activities.json "rules"; the higher one
// wins), each a switch that's off until you turn it on (red flag 9: only rules you made and turned on move you):
//   { id, room, on, when, …its details, also: [conditions], then: "ask" | "tell" | "just", out: true (walk back) | false (stay) }
//   when: "time" { days, from, until } · "place" { place: "home" | "away" | "<name>" } (worked out from your Wi-Fi and your
//         devices, never GPS) · "wifi" { ssid, off: true = when you're off it } · "screen" { screen: "" any | name, how: "on" |
//         "plugged" } · "controller" { which: "" any | its name } · "device" { device: its name (Bluetooth or USB) } ·
//         "app" { app: .desktop id or "steam_app_<n>" or "" any game } · "power" { plugged: true | false } ·
//         "dock" { how: "docked" | "lid" }
//   also: conditions of the same kinds that must all be true too (time, day, place, Wi-Fi, a device, power)
// "switching": { on: true, pausedUntil: <ms since 1970>, never: { game, call, typing, fullscreen } }
//   never: it never switches while a game is running, you're in a call or sharing the screen, or typing (on by default),
//   or while a video is full screen (off by default). A rule that matches then waits until that's over.
// Rooms made before Dec 18 kept their rules in each room ("Walks you in when"): until the list is saved once, they read
// as the list, in the rooms' order, each with its room's Ask first / Walk in and tell me.
var G_KINDS = ["time", "place", "wifi", "screen", "controller", "device", "app", "power", "dock"];
var G_WORDS = { time: "Time and days", place: "A place", wifi: "A Wi-Fi network", screen: "A screen turns on or plugs in",
                controller: "A controller connects", device: "A device connects", app: "An app or game opens", power: "Plugged in or on battery",
                dock: "Docked or lid closed" };
var G_ICONS = { time: "clock", place: "home", wifi: "wifi", screen: "display", controller: "pad", device: "headphones", app: "rocket", power: "bolt", dock: "window" };
var THEN = ["ask", "tell", "just"];
var THEN_WORDS = { ask: "Ask first", tell: "Walk in and tell me", just: "Just walk in" };
function switching(v) {
    var o = isObj(v) ? v : {}, n = isObj(o.never) ? o.never : {};
    var pl = {}, p = isObj(o.places) ? o.places : {};
    for (var k in p) if (/^[A-Za-z0-9 '-]{1,30}$/.test(k)) pl[k] = strList(p[k]);
    return { on: o.on !== false, pausedUntil: typeof o.pausedUntil === "number" ? o.pausedUntil : 0, superKeys: o.superKeys !== false, places: pl,
             never: { game: n.game !== false, call: n.call !== false, typing: n.typing !== false, fullscreen: n.fullscreen === true } };
}
function cond(c) {
    var o = isObj(c) ? c : {};
    if (G_KINDS.indexOf(o.when) < 0) return null;
    var days = (asList(o.days) || []).filter(function (d) { return typeof d === "number" && d >= 0 && d <= 6; });
    return { when: o.when, days: days, from: hm(o.from), until: hm(o.until), place: str(o.place), ssid: str(o.ssid), off: o.off === true,
             screen: str(o.screen), how: str(o.how) || (o.when === "dock" ? "docked" : "on"), which: str(o.which), device: str(o.device), app: str(o.app),
             plugged: o.plugged !== false };
}
function gRule(r, i) {
    var c = cond(r);
    if (!c) return null;
    c.id = str(r.id) || ("r" + (i || 0));
    c.room = str(r.room);
    c.on = r.on === true;
    c.also = (asList(r.also) || []).map(cond).filter(function (x) { return x; });
    c.then = THEN.indexOf(r.then) >= 0 ? r.then : "ask";
    c.out = typeof r.out === "boolean" ? r.out : ["app", "wifi", "screen", "power", "dock", "device", "controller"].indexOf(c.when) >= 0 || (c.when === "time" && !!c.until);
    return c;
}
// The older per-room rules, as the one list's.
var OLD_KIND = { controller: "controller", tv: "screen", game: "app", time: "time", wifi: "wifi", power: "power" };
function globalRules(o, list) {
    var l = asList(o && o.rules);
    if (l) return l.map(gRule).filter(function (r) { return r && find(list, r.room); });
    var out = [];
    for (var i = 0; i < list.length; i++) {
        var room = list[i];
        for (var j = 0; j < (room.rules || []).length; j++) {
            var x = room.rules[j];
            var g = gRule({ id: room.id + "-" + x.id, room: room.id, on: x.on, when: OLD_KIND[x.when], days: x.days, from: x.from, until: x.until,
                            ssid: x.ssid, which: x.which, screen: x.when === "tv" ? room.screen : "", plugged: true, then: room.ask === "tell" ? "tell" : "ask", out: x.out }, out.length);
            if (g) out.push(g);
        }
    }
    return out;
}
// Is condition C true now? S: the state { day, now "HH:MM", place, ssid, screens: [names on], plugged: [screen names
// plugged in], controllers: [names], devices: [names], apps: [ids open], game: bool, battery: bool, docked, lid }.
function condTrue(c, s) {
    switch (c.when) {
    case "time": return !!c.from && (c.until ? timeTrue(c, s.day, s.now) : (!c.days.length || c.days.indexOf(s.day) >= 0) && minutes(s.now) >= minutes(c.from));
    case "place": return !!c.place && s.place === c.place;
    case "wifi": return c.off ? s.ssid !== c.ssid : !!c.ssid && s.ssid === c.ssid;
    case "screen": var l = c.how === "plugged" ? (s.plugged || []) : (s.screens || []); return c.screen ? l.indexOf(c.screen) >= 0 : l.length > (s.baseScreens || 1);
    case "controller": return c.which ? (s.controllers || []).indexOf(c.which) >= 0 : (s.controllers || []).length > 0;
    case "device": return !!c.device && (s.devices || []).indexOf(c.device) >= 0;
    case "app": return c.app ? (s.apps || []).indexOf(c.app) >= 0 : s.game === true;
    case "power": return c.plugged ? s.battery !== true : s.battery === true;
    case "dock": return c.how === "lid" ? s.lid === true : s.docked === true;
    }
    return false;
}
// Does rule R match now (its When and every And also)?
function ruleTrue(r, s) {
    if (!condTrue(r, s)) return false;
    for (var i = 0; i < r.also.length; i++) if (!condTrue(r.also[i], s)) return false;
    return true;
}
// Why switching must wait now (board 3's "Never switch while"), or "".
function holdReason(sw, s) {
    var n = sw.never;
    if (n.game && s.game) return "a game is running";
    if (n.call && (s.call || s.sharing)) return "you're in a call or sharing the screen";
    if (n.typing && s.typing) return "you're typing";
    if (n.fullscreen && s.fullscreenVideo) return "a video is full screen";
    return "";
}
// What the rules say now: → { rule, room, then, hold } for the first ON rule that's true (the higher one wins), or
// null. NOWMS: the time in ms (the Pause for 1 hour). A rule for the room you're in matches too (so it stops nothing).
function decide(rules, sw, s, nowMs) {
    if (!sw.on || (sw.pausedUntil && nowMs < sw.pausedUntil)) return null;
    for (var i = 0; i < rules.length; i++) {
        var r = rules[i];
        if (!r.on || !ruleTrue(r, s)) continue;
        return { rule: r, room: r.room, then: r.then, hold: holdReason(sw, s), place: i + 1 };
    }
    return null;
}
// Try it (board 3): what rule R would do right now, in words ("Right now: the TV is off, so this rule doesn't match ·
// you'd stay in Desk").
function tryWords(r, s, list, current) {
    var room = find(list, r.room), cur = find(list, current);
    var rn = room ? room.name : "the room", cn = cur ? cur.name : "Desk";
    if (!condTrue(r, s)) return "Right now: " + notTrueWords(r, s) + ", so this rule doesn't match · you'd stay in " + cn;
    for (var i = 0; i < r.also.length; i++) if (!condTrue(r.also[i], s)) return "Right now: " + condWords(r.also[i]).toLowerCase() + " isn't true, so this rule doesn't match · you'd stay in " + cn;
    if (r.room === current) return "Right now: this rule matches · you're in " + rn + " already";
    return "Right now: this rule matches · " + (r.then === "ask" ? "Hearth would ask to walk you into " : "you'd walk into ") + rn;
}
function notTrueWords(r, s) {
    if (r.when === "screen") return (r.screen ? "the TV" : "no new screen") + " is off";
    if (r.when === "wifi") return r.off ? "you're on “" + r.ssid + "”" : "you're not on “" + (r.ssid || "a network") + "”";
    if (r.when === "time") return "it's " + clock12(s.now);
    if (r.when === "controller") return "no controller is connected";
    if (r.when === "device") return (r.device || "that device") + " isn't connected";
    if (r.when === "app") return (r.app ? "that app isn't" : "no game is") + " open";
    if (r.when === "power") return r.plugged ? "it's on battery" : "it's plugged in";
    if (r.when === "dock") return r.how === "lid" ? "the lid is open" : "it isn't docked";
    if (r.when === "place") return "you're not at " + capital(r.place || "that place");
    return "it isn't true";
}
// A condition in words (the rule list, board 3: "The TV (HDMI 2) turns on", "Off the Wi-Fi “Home 5G”", "Weekdays 8 AM – 6 PM")
function condWords(c, names) {
    var nm = names || {};
    switch (c.when) {
    case "time": return ruleWords({ when: "time", days: c.days, from: c.from, until: c.until });
    case "place": return "At " + capital(c.place || "a place");
    case "wifi": return (c.off ? "Off the Wi-Fi “" : "On the Wi-Fi “") + (c.ssid || "…") + "”";
    case "screen": return (c.screen ? (nm[c.screen] || c.screen) : "A screen") + (c.how === "plugged" ? " is plugged in" : " turns on");
    case "controller": return (c.which || "A controller") + " connects";
    case "device": return (c.device || "A device") + " connects";
    case "app": return c.app ? (nm[c.app] || c.app.replace(/\.desktop$/, "")) + " opens" : "You start a game in Game Mode";
    case "power": return c.plugged ? "Plugged in" : "On battery";
    case "dock": return c.how === "lid" ? "The lid is closed" : "Docked";
    }
    return "";
}
// The short words for an And also chip ("After 5 PM", "At Home")
function alsoWords(c) {
    if (c.when === "time") return c.until ? clock12(c.from) + " – " + clock12(c.until) : c.from ? "After " + clock12(c.from) : "Any time";
    if (c.when === "power") return c.plugged ? "Plugged in" : "On battery";
    return condWords(c);
}
function ruleLine2(r, names) {
    var w = condWords(r, names);
    for (var i = 0; i < r.also.length; i++) w += (r.also[i].when === "time" ? " " : " and ") + alsoWords(r.also[i]).replace(/^After/, "after").replace(/^On battery/, "on battery").replace(/^At /, "at ");
    return w;
}
function thenLine(r) {
    var a = r.then === "ask" ? "asks first" : r.then === "tell" ? "walks in and tells you" : "just walks in";
    return a + (r.out ? (r.when === "screen" ? " · back out when it's off" : " · back out after") : "");
}
// Today's timeline (board 3): which room you'd be in through today with these rules, from the time rules (and, for the
// rest, the room you're in now). → [{ room, from: minutes, until: minutes }], whole day, joined.
function timeline(rules, list, sw, current, day) {
    var base = current || DEFAULT, segs = [];
    for (var m = 0; m < 24 * 60; m += 15) {
        var hh = ("0" + Math.floor(m / 60)).slice(-2) + ":" + ("0" + (m % 60)).slice(-2), who = base;
        if (sw.on) for (var i = 0; i < rules.length; i++) {
            var r = rules[i];
            if (!r.on || r.when !== "time" || !find(list, r.room)) continue;
            if (r.days.length && r.days.indexOf(day) < 0) continue;
            var f = minutes(r.from), u = minutes(r.until);
            if (f < 0) continue;
            var inIt = u < 0 ? m >= f : f <= u ? m >= f && m < u : m >= f || m < u;
            if (inIt) { who = r.room; break; }
        }
        if (segs.length && segs[segs.length - 1].room === who) segs[segs.length - 1].until = m + 15;
        else segs.push({ room: who, from: m, until: m + 15 });
    }
    return segs;
}
// Ready-made rules (board 3): Game, TV, Away, Bedtime, for the rooms with those names (or the room asked for).
function readyRule(kind, list, id) {
    function room(n) { for (var i = 0; i < list.length; i++) if (list[i].name.toLowerCase() === n) return list[i].id; return list.length > 1 ? list[1].id : DEFAULT; }
    var r = kind === "game" ? { room: room("game"), when: "app", app: "", then: "just", out: true }
          : kind === "tv" ? { room: room("couch"), when: "screen", screen: "", how: "on", then: "ask", out: true }
          : kind === "away" ? { room: room("away"), when: "wifi", ssid: "", off: true, also: [{ when: "power", plugged: false }], then: "tell", out: true }
          : kind === "bedtime" ? { room: room("night"), when: "time", days: [0, 1, 2, 3, 4, 5, 6], from: "22:30", until: "07:00", then: "ask", out: true } : null;
    if (!r) return null;
    r.id = id || ("r" + kind);
    r.on = false;
    return gRule(r, 0);
}
function ruleJson(r) {
    var o = { id: r.id, room: r.room, on: r.on, when: r.when, then: r.then, out: r.out };
    var keep = { time: ["days", "from", "until"], place: ["place"], wifi: ["ssid", "off"], screen: ["screen", "how"], controller: ["which"], device: ["device"], app: ["app"], power: ["plugged"], dock: ["how"] };
    (keep[r.when] || []).forEach(function (k) { o[k] = r[k]; });
    o.also = (r.also || []).map(function (c) { var a = { when: c.when }; (keep[c.when] || []).forEach(function (k) { a[k] = c[k]; }); return a; });
    return o;
}
// The rule list with rule I moved to J (drag by its grip).
function moveRule(rules, i, j) {
    var l = rules.slice(), x = l.splice(i, 1)[0];
    if (!x) return rules.slice();
    l.splice(Math.max(0, Math.min(l.length, j)), 0, x);
    return l;
}
// Did the rule that walked you in stop (so Hearth walks you back, when its "out" is on)?
function gStopped(walked, current, s) {
    return !!walked && !!walked.rule && walked.rule.out && walked.room === current && !ruleTrue(walked.rule, s);
}
// Which rooms use the room as Desk's blocks (board 1's Desktop blocks: Every room = Desk's)
function blocksRoomOf(room) { return !room || room.ownBlocks === false ? DEFAULT : room.id; }
// The words a Super+N chip shows
function superWords(list, id) { var p = placeOf(list, id); return p >= 1 && p <= 9 ? "Super+" + p : ""; }
