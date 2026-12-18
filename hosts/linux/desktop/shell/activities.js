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
var ICONS = ["display", "couch", "car", "pad", "moon", "tv", "home", "doc", "film", "palette", "globe", "chat", "rocket", "leaf", "steam"];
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
                    through: throughList(a.through), quick: a.quick !== false });
    }
    if (!seen[DEFAULT]) list.push({ id: DEFAULT, name: "Desk", icon: "display", color: "", line: "Mouse and keyboard", opens: [], screen: "", sink: "",
                                    reach: "all", night: false, auto: auto(null), power: "", wallpaper: "", pins: null, order: -1, recent: "own",
                                    rules: [], ask: "ask", back: "", look: {}, menuPins: null, windows: "", through: [], quick: true });
    list.sort(function (a, b) { return a.order - b.order || (a.name < b.name ? -1 : a.name > b.name ? 1 : 0); });
    var apps = {};
    for (var j in o) if (j.indexOf("app:") === 0 && typeof o[j] === "string") apps[j.slice(4)] = o[j];
    var cur = str(o.current);
    if (!list.some(function (a) { return a.id === cur; })) cur = DEFAULT;   // shown as Main; the file isn't changed
    return { current: cur, list: list, apps: apps, everyRoom: strList(o["menu:*"]) };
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
    { id: "bar", name: "Bar", keys: ["barLayout", "barEdge", "barStyle", "barSize"] },
    { id: "dock", name: "Dock", keys: ["dockFloat", "dockMode"] },
    { id: "appMenu", name: "App menu", keys: ["appMenu"] },
    { id: "rightClick", name: "Right-click menu", keys: ["menuStyle"] },
    { id: "glass", name: "Glass", keys: ["glassMaterial", "panelGlass", "glassClear", "glassTint"] },
    { id: "text", name: "Font and text", keys: ["fontFamily", "textScale"] },
    { id: "sounds", name: "Sounds", keys: ["soundSet"] }
];
function lookGroup(id) { for (var i = 0; i < LOOK_GROUPS.length; i++) if (LOOK_GROUPS[i].id === id) return LOOK_GROUPS[i]; return null; }
// The room's own values, flat ({ look: "glass", barEdge: "left" }); only keys of known groups, only values of the
// right kind (a string, number or boolean).
function lookOver(room) {
    var l = room && room.look && typeof room.look === "object" && !Array.isArray(room.look) ? room.look : {};
    var o = {};
    for (var g in l) {
        var grp = lookGroup(g);
        if (!grp || !l[g] || typeof l[g] !== "object") continue;
        for (var i = 0; i < grp.keys.length; i++) {
            var v = l[g][grp.keys[i]];
            if (typeof v === "string" || typeof v === "number" || typeof v === "boolean") o[grp.keys[i]] = v;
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
    for (var g in l) if (g !== group) o[g] = l[g];
    var grp = lookGroup(group);
    if (own && grp) {
        var v = {};
        for (var i = 0; i < grp.keys.length; i++) if (now && now[grp.keys[i]] !== undefined) v[grp.keys[i]] = now[grp.keys[i]];
        o[group] = v;
    }
    return o;
}
