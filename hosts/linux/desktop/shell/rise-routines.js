.pragma library
// Routines (Routines.qml, RoutinesWindow.qml; board 5 of docs/mockups/mantel-rise and android-style): when something happens,
// your PC does a few things by itself, and puts them back after. The rules, kept apart from Qt so they can be checked without
// a screen (test_routines.py).
// A routine: { id, name ("" = named by its When), on, when: { k, v, days }, then: [{ k, v }], back }

// ---- When. lasts: it goes on until it ends (so things can be put back); ask: what else it needs to know
var WHENS = [
    { k: "unplugged", t: "The charger is unplugged", icon: "bolt", lasts: true },
    { k: "plugged", t: "The charger is plugged in", icon: "batt-charging", lasts: true },
    { k: "battery", t: "The battery is low", icon: "batt-low", lasts: true, ask: "pct", v: 20 },
    { k: "headphones", t: "Headphones connect", icon: "headphones", lasts: true },
    { k: "controller", t: "A controller connects", icon: "pad", lasts: true },
    { k: "game", t: "A game starts", icon: "pad", lasts: true },
    { k: "app", t: "An app opens", icon: "window", lasts: true, ask: "app", v: "" },
    { k: "time", t: "A time of day", icon: "clock", lasts: false, ask: "time", v: "22:30" },
    { k: "phone", t: "My phone leaves", icon: "phone", lasts: true },
    { k: "wifi", t: "A place, by its Wi-Fi", icon: "wifi", lasts: true, ask: "wifi", v: "" },
    { k: "print", t: "A 3D print finishes", icon: "printer", lasts: false },
    { k: "signin", t: "I sign in", icon: "users", lasts: false }];
// ---- Then. back: what it changes can be put back
var STEPS = [
    { k: "bright", t: "Brightness", icon: "sun", ask: "pct", v: 50, back: true },
    { k: "volume", t: "Volume", icon: "vol", ask: "pct", v: 45, back: true },
    { k: "power", t: "Power mode", icon: "batt", ask: "pick", v: "balanced", picks: [["power-saver", "Battery saver"], ["balanced", "Balanced"], ["performance", "Full speed"]], back: true },
    { k: "quiet", t: "Do Not Disturb", icon: "bell-off", ask: "onoff", v: true, back: true },
    { k: "night", t: "Night light", icon: "moon", ask: "onoff", v: true, back: true },
    { k: "dark", t: "Dark mode", icon: "contrast", ask: "onoff", v: true, back: true },
    { k: "lights", t: "Keyboard lights", icon: "bulb", ask: "color", v: "#ff3b30", back: true },
    { k: "room", t: "Go to a room", icon: "home", ask: "room", v: "", back: true },
    { k: "open", t: "Open an app", icon: "window", ask: "app", v: "" },
    { k: "music", t: "Music", icon: "music", ask: "pick", v: "play", picks: [["play", "Play"], ["pause", "Pause"]] },
    { k: "game", t: "Open Game Mode", icon: "pad" },
    { k: "say", t: "Tell me", icon: "bell", ask: "text", v: "" },
    { k: "phone", t: "Tell my phone", icon: "phone", ask: "text", v: "" },
    { k: "saves", t: "Back up game saves", icon: "sync" },
    { k: "wait", t: "Wait", icon: "clock", ask: "mins", v: 2 },
    { k: "waitwifi", t: "Wait for Wi-Fi", icon: "wifi" },
    { k: "lock", t: "Lock", icon: "lock" }];
var COLORS = [["#ff3b30", "Red"], ["#ff8a3d", "Orange"], ["#ffd166", "Yellow"], ["#34c759", "Green"], ["#3d9bff", "Blue"], ["#a45cff", "Purple"], ["#ffffff", "White"]];
var DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

function when(k) { return WHENS.filter(function (w) { return w.k === k; })[0] || null; }
function step(k) { return STEPS.filter(function (s) { return s.k === k; })[0] || null; }
function clock(v, h24) {
    var m = /^(\d\d?):(\d\d)$/.exec(v || ""); if (!m) return "";
    var h = +m[1]; if (h24) return (h < 10 ? "0" : "") + h + ":" + m[2];
    return (h % 12 || 12) + ":" + m[2] + (h < 12 ? " AM" : " PM");
}
function cap(s) { return s ? s.charAt(0).toUpperCase() + s.slice(1) : s; }
// names: { app(id), room(id), h24 }: what an app's or a room's id is called
function whenText(w, names) {
    var n = names || {}, d = when(w.k); if (!d) return "Something this version doesn't know";
    if (w.k === "battery") return "Battery under " + w.v + "%";
    if (w.k === "time") return clock(w.v, n.h24) || "A time of day";
    if (w.k === "app") return w.v ? (n.app ? n.app(w.v) : w.v) + " opens" : d.t;
    if (w.k === "wifi") return w.v ? "On the Wi-Fi " + w.v : d.t;
    return d.t;
}
function daysText(w) {
    var d = w.k === "time" && Array.isArray(w.days) ? w.days : [];
    if (!d.length || d.length === 7) return w.k === "time" ? "Every day" : "";
    var s = d.slice().sort().join("");
    return s === "12345" ? "On weekdays" : s === "06" ? "On weekends" : d.slice().sort().map(function (x) { return DAYS[x]; }).join(", ");
}
function valueText(s, names) {
    var n = names || {}, d = step(s.k); if (!d) return "";
    switch (d.ask) {
    case "pct": return s.v + "%";
    case "onoff": return s.v ? "On" : "Off";
    case "pick": return (d.picks.filter(function (p) { return p[0] === s.v; })[0] || ["", "Pick one"])[1];
    case "color": return (COLORS.filter(function (c) { return c[0] === s.v; })[0] || ["", s.v])[1];
    case "app": return s.v ? (n.app ? n.app(s.v) : s.v) : "Pick an app";
    case "room": return s.v ? (n.room ? n.room(s.v) : s.v) : "Pick a room";
    case "text": return s.v || "What it says";
    case "mins": return s.v + (+s.v === 1 ? " minute" : " minutes");
    }
    return s.k === "waitwifi" ? "Then go on" : s.k === "lock" ? "Your password opens it" : s.k === "saves" ? "Into Saved Games" : "";
}
// One step in a card's line: "Battery saver", "screen at 40%", "open Music"
function stepText(s, names) {
    var v = valueText(s, names);
    switch (s.k) {
    case "bright": return "screen at " + v;
    case "volume": return "volume " + v;
    case "power": return v.toLowerCase();
    case "quiet": return "quiet " + v.toLowerCase();
    case "night": return "night light " + v.toLowerCase();
    case "dark": return s.v ? "dark mode" : "light mode";
    case "lights": return "keyboard " + v.toLowerCase();
    case "room": return s.v ? v + " room" : "go to a room";
    case "open": return s.v ? "open " + v : "open an app";
    case "music": return s.v === "pause" ? "pause the music" : "play music";
    case "game": return "open Game Mode";
    case "say": return "tell me";
    case "phone": return "tell my phone";
    case "saves": return "back up saves";
    case "wait": return "wait " + v;
    case "waitwifi": return "wait for Wi-Fi";
    case "lock": return "lock";
    }
    return "";
}
function thenText(r, names) {
    var out = [], l = r.then;
    for (var i = 0; i < l.length; i++) {
        if (l[i].k === "wait" && l[i + 1]) { out.push(stepText(l[i + 1], names) + " after " + valueText(l[i], names)); i++; }
        else out.push(stepText(l[i], names));
    }
    return cap(out.filter(function (x) { return !!x; }).join(", ")) || "Nothing yet";
}

// ---- what's missing before it can be kept; "" when it's ready
function lacks(r) {
    var w = when(r.when.k);
    if (!w) return "Pick when it starts";
    if ((w.ask === "app" || w.ask === "wifi") && !r.when.v) return w.ask === "app" ? "Pick which app starts it" : "Pick which Wi-Fi it's for";
    if (w.ask === "time" && !/^([01]?\d|2[0-3]):[0-5]\d$/.test(r.when.v || "")) return "Pick a time";
    if (!r.then.length) return "Add a step";
    for (var i = 0; i < r.then.length; i++) {
        var s = r.then[i], d = step(s.k);
        if (!d) return "A step this version doesn't know";
        if ((d.ask === "app" || d.ask === "room" || d.ask === "text") && !String(s.v || "").trim()) return d.ask === "app" ? "Pick which app it opens" : d.ask === "room" ? "Pick which room" : "Write what it says";
    }
    return "";
}
function canBack(r) { var w = when(r.when.k); return !!w && w.lasts && r.then.some(function (s) { var d = step(s.k); return d && d.back; }); }

// What's in the file, as far as this version understands it. A routine it doesn't know is kept as it is (nothing is lost by
// opening it in an older Mantel) but never runs.
function clean(list) {
    if (!Array.isArray(list)) return [];
    var seen = {};
    return list.filter(function (r) { return r && typeof r === "object" && r.when && typeof r.when.k === "string" && Array.isArray(r.then) && r.id && !seen[r.id] && (seen[r.id] = 1); });
}
function fresh(list) { var n = 1, ids = list.map(function (r) { return r.id; }); while (ids.indexOf("r" + n) >= 0) n++; return "r" + n; }

// ---- is it so now? now: { battery (0-100, -1 none), plugged, headphones, controller, game, apps [ids], wifi, phone (true, false, null not known) }
// true | false | null (can't tell: nothing starts and nothing ends)
function active(w, now) {
    switch (w.k) {
    case "unplugged": return now.battery < 0 ? null : !now.plugged;
    case "plugged": return now.battery < 0 ? null : now.plugged;
    case "battery": return now.battery < 0 ? null : !now.plugged && now.battery < w.v;
    case "headphones": return now.headphones;
    case "controller": return now.controller;
    case "game": return now.game;
    case "app": return now.apps ? now.apps.indexOf(String(w.v).toLowerCase()) >= 0 : null;
    case "wifi": return now.wifi === null ? null : now.wifi === w.v;
    case "phone": return now.phone === null ? null : !now.phone;
    }
    return null;
}
// The next time a time routine is due after `from` (a Date), or null
function next(w, from) {
    var m = /^(\d\d?):(\d\d)$/.exec(w.v || ""); if (!m) return null;
    for (var i = 0; i < 8; i++) {
        var d = new Date(from.getFullYear(), from.getMonth(), from.getDate() + i, +m[1], +m[2]);
        if (d > from && (!w.days || !w.days.length || w.days.indexOf(d.getDay()) >= 0)) return d;
    }
    return null;
}
function dayWord(d, now, future) {
    var a = new Date(d.getFullYear(), d.getMonth(), d.getDate()), b = new Date(now.getFullYear(), now.getMonth(), now.getDate()), n = Math.round((a - b) / 86400000);
    if (n === 0) return future && d.getHours() >= 17 ? "tonight" : "today";
    if (n === -1) return "yesterday";
    if (n === 1) return "tomorrow";
    return Math.abs(n) < 7 ? ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][d.getDay()] : ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][d.getMonth()] + " " + d.getDate();
}
// The line at a card's foot
function foot(r, last, running, now, h24) {
    if (running) return "Running now";
    if (!r.on) return "Off";
    if (r.when.k === "time") { var n = next(r.when, now); if (n) return "Next: " + dayWord(n, now, true); }
    if (!last) return "Hasn't run yet";
    var d = new Date(last), t = clock(d.getHours() + ":" + (d.getMinutes() < 10 ? "0" : "") + d.getMinutes(), h24);
    return "Last: " + dayWord(d, now, false) + ", " + t;
}

// ---- Say it: "When I plug in my controller, open Game Mode". env: { apps: [{ id, name }], rooms: [{ id, name }], wifi }
// { r: a routine } or { say: what wasn't understood }
function find(list, words) {
    var w = words.toLowerCase().replace(/^(the|my|a|an)\s+/, "").replace(/\s+(app|room|again)$/, "").trim(), best = null, i, n;
    if (!w) return null;
    for (i = 0; i < list.length; i++) { n = list[i].name.toLowerCase(); if (n === w || n === "hearth " + w || n.replace(/^hearth /, "") === w) return list[i]; }
    for (i = 0; i < list.length; i++) { n = list[i].name.toLowerCase(); if (w.length > 2 && (n.indexOf(w) >= 0 || (n.length > 3 && w.indexOf(n) >= 0)) && (!best || n.length < best.name.length)) best = list[i]; }
    return best;
}
function timeOf(s) {
    var m = /\b(\d{1,2})(?::(\d\d))?\s*(a\.?m\.?|p\.?m\.?)?(?=$|[\s,.])/i.exec(s);
    if (/\bmidnight\b/i.test(s)) return "00:00";
    if (/\bnoon\b/i.test(s)) return "12:00";
    if (!m) return "";
    var h = +m[1], min = m[2] || "00", p = (m[3] || "").toLowerCase().charAt(0);
    if (!p && !m[2] && !/\bat\b/i.test(s)) return "";
    if (p === "p" && h < 12) h += 12;
    if (p === "a" && h === 12) h = 0;
    if (!p && h < 12 && h > 0 && /\b(night|evening|tonight)\b/i.test(s)) h += 12;
    return h > 23 || +min > 59 ? "" : (h < 10 ? "0" : "") + h + ":" + min;
}
function whenOf(s, env) {
    var t = s.toLowerCase(), m, a;
    if ((m = /batter(?:y|ies)\D*(\d{1,2})\s*(?:%|percent)?/.exec(t))) return { k: "battery", v: Math.max(5, Math.min(95, +m[1])) };
    if (/battery.*\b(low|runs? (down|out))\b|\blow battery/.test(t)) return { k: "battery", v: 20 };
    if (/\b(head(phones?|sets?)|ear(buds?|phones?)|airpods)\b/.test(t)) return { k: "headphones" };
    if (/\b(controller|gamepad|game pad)\b/.test(t)) return { k: "controller" };
    if (/\bphone\b/.test(t)) return /\b(leaves?|gone|away|goes)\b/.test(t) ? { k: "phone" } : null;
    if (/\bprint(s|ing|er)?\b/.test(t)) return { k: "print" };
    if (/\bunplug|\bon battery\b|\b(charger|power)\b.*\b(out|off|disconnect)/.test(t)) return { k: "unplugged" };
    if (/\b(plug|charg)/.test(t)) return { k: "plugged" };
    if (/\b(sign|log) ?in\b|\bstart(s)? (my|the) (pc|computer|laptop)\b|\b(pc|computer|laptop) (starts|turns on)\b/.test(t)) return { k: "signin" };
    if (/\bwi-?fi\b|\bget home\b|\bat home\b|\bhome$/.test(t)) { m = /wi-?fi (?:called |named )?["“]?([^"”]+)["”]?$/i.exec(s); return { k: "wifi", v: m ? m[1].replace(/\s+(connects?|is on)$/i, "").trim() : env.wifi || "" }; }
    if ((a = timeOf(s))) {
        var days = /\bweekdays?\b|\bwork ?days?\b/.test(t) ? [1, 2, 3, 4, 5] : /\bweekends?\b/.test(t) ? [0, 6] : [];
        ["sun", "mon", "tue", "wed", "thu", "fri", "sat"].forEach(function (d, i) { if (new RegExp("\\b" + d + "[a-z]*days?\\b|\\b" + d + "\\b").test(t) && days.indexOf(i) < 0) days.push(i); });
        return { k: "time", v: a, days: days };
    }
    if (/\b(a|any|my) game\b|\bgames?\b.*\b(start|open|launch|play)|\bgaming\b|\bplay(ing)?\b.*\bgames?\b/.test(t)) return { k: "game" };
    if ((m = /(?:open|start|launch|use)s?\s+(.+)$/i.exec(s) || /^(?:when|if)?\s*(.+?)\s+(?:opens|starts|launches|is open)$/i.exec(s))) { a = find(env.apps || [], m[1]); if (a) return { k: "app", v: a.id }; }
    return null;
}
function pctOf(t) { var m = /(\d{1,3})\s*(?:%|percent)?/.exec(t); return m ? Math.max(0, Math.min(100, +m[1])) : -1; }
function stepOf(s, env) {
    var t = s.toLowerCase().trim(), n = pctOf(t), off = /\b(off|stop|end)\b/.test(t), m, a;
    if (/\bwait\b/.test(t)) return /wi-?fi/.test(t) ? { k: "waitwifi" } : { k: "wait", v: n > 0 ? /\bhours?\b/.test(t) ? n * 60 : n : 2 };
    if ((m = /^(?:text|tell|message|notify|let) (my )?phone(?: know)?(?: that| to say|:)?\s*(.*)$/i.exec(s.trim()))) return { k: "phone", v: m[2] || env.said || "" };
    if ((m = /^(?:tell me|remind me|say|notify me|let me know)(?: that| to)?:?\s*(.*)$/i.exec(s.trim()))) return { k: "say", v: cap(m[1] || env.said || "") };
    if (/\bkeyboard\b|\blights?\b/.test(t) && !/night ?light|light mode/.test(t)) { a = COLORS.filter(function (c) { return t.indexOf(c[1].toLowerCase()) >= 0; })[0]; return a ? { k: "lights", v: a[0] } : null; }
    if (/\bnight ?light\b|\bwarm\b/.test(t)) return { k: "night", v: !off };
    if (/\b(bright(ness)?|dim|screen)\b/.test(t) && !/\bscreenshot\b/.test(t)) return n >= 0 ? { k: "bright", v: Math.max(1, n) } : /\bdim|down|dark/.test(t) ? { k: "bright", v: 30 } : /\bup\b|\bfull\b|bright/.test(t) ? { k: "bright", v: 100 } : null;
    if (/\bmute\b/.test(t)) return { k: "volume", v: 0 };
    if (/\b(volume|sound)\b/.test(t)) return n >= 0 ? { k: "volume", v: n } : /\bdown|low|quiet/.test(t) ? { k: "volume", v: 20 } : /\bup\b|loud/.test(t) ? { k: "volume", v: 80 } : null;
    if (/battery saver|save (the )?battery|power sav/.test(t)) return { k: "power", v: off ? "balanced" : "power-saver" };
    if (/full speed|performance|fast(est)?\b/.test(t)) return { k: "power", v: "performance" };
    if (/\bbalanced\b/.test(t)) return { k: "power", v: "balanced" };
    if (/do not disturb|\bquiet\b|\bsilence\b|no notifications|\bdnd\b/.test(t)) return { k: "quiet", v: !off };
    if (/\bdark\b/.test(t)) return { k: "dark", v: !off };
    if (/\blight (mode|theme)\b/.test(t)) return { k: "dark", v: false };
    if (/game mode/.test(t)) return { k: "game" };
    if (/\bsaves?\b|\bsaved games\b/.test(t)) return { k: "saves" };
    if (/\block\b/.test(t)) return { k: "lock" };
    if (/\b(pause|stop)\b/.test(t) && /\b(music|song|it|everything|playing)\b/.test(t)) return { k: "music", v: "pause" };
    if (/^(play|resume)\b/.test(t)) return { k: "music", v: "play" };
    if ((m = /\b(?:go to|switch to|walk into)\s+(.+)$/i.exec(s)) || (m = /^(.+)\s+room$/i.exec(s.trim()))) { a = find(env.rooms || [], m[1]); if (a) return { k: "room", v: a.id }; }
    if ((m = /^(?:please )?(?:open|start|launch|run)\s+(.+)$/i.exec(s.trim()))) { a = find(env.apps || [], m[1]); if (a) return { k: "open", v: a.id }; }
    return null;
}
function parse(text, env) {
    env = env || {};
    var s = String(text || "").trim().replace(/[.!]+$/, "").replace(/\s+/g, " ");
    if (!s) return { say: "Write when it starts and what it does, like “When my headphones connect, volume 45%”" };
    var a = "", b = "", m;
    if ((m = /^(when(?:ever)?|if|every|each|at|on|once|after)\b(.*?)(?:,| then )\s*(?:then\s+)?(.+)$/i.exec(s))) { a = m[1] + m[2]; b = m[3]; }
    else if ((m = /^(.+?)\s+((?:when(?:ever)?|if|every|each|at|once|after)\b.+)$/i.exec(s))) { b = m[1]; a = m[2]; }
    else return { say: "Start with when: “When I plug in my controller, open Game Mode”" };
    // "every night at 10:30, dim the screen": the words before the comma can hold commas themselves ("on Monday, Tuesday…")
    var w = whenOf(a.replace(/^(when(ever)?|if|once|after)\s+/i, ""), env);
    if (!w) return { say: "Hearth can't tell when “" + a.replace(/^(when(ever)?|if|once|after)\s+/i, "").trim() + "” is. Pick it under When." };
    var then = [], parts = b.split(/\s*(?:,\s*(?:and\s+)?(?:then\s+)?|\s+and\s+then\s+|\s+then\s+|\s+and\s+)\s*/i).filter(function (x) { return !!x.trim(); });
    for (var i = 0; i < parts.length; i++) {
        var p = parts[i], after = /^(.*?)\s*\bafter (\d+) (minutes?|hours?)\s*$/i.exec(p);
        if (after) { then.push({ k: "wait", v: +after[2] * (/hour/i.test(after[3]) ? 60 : 1) }); p = after[1]; }
        var st = stepOf(p, { apps: env.apps, rooms: env.rooms, said: whenText(w, env.names) });
        if (!st) return { say: "Hearth doesn't know how to “" + p.trim() + "”. Pick it under Then.", r: { id: "", name: "", on: true, when: w, then: then, back: true } };
        then.push(st);
    }
    var r = { id: "", name: "", on: true, when: w, then: then, back: true };
    r.back = canBack(r);
    return { r: r };
}

// ---- Ideas: nothing here is on until you take it. need: what this PC must have
var IDEAS = [
    { need: "battery", when: { k: "battery", v: 20 }, then: [{ k: "power", v: "power-saver" }, { k: "bright", v: 40 }], back: true },
    { when: { k: "headphones" }, then: [{ k: "volume", v: 45 }, { k: "music", v: "play" }], back: true },
    { when: { k: "game" }, then: [{ k: "quiet", v: true }, { k: "power", v: "performance" }], back: true },
    { when: { k: "phone" }, then: [{ k: "wait", v: 2 }, { k: "lock" }], back: false },
    { when: { k: "print" }, then: [{ k: "phone", v: "The 3D print is done" }, { k: "say", v: "The 3D print is done" }], back: false },
    { when: { k: "time", v: "22:30", days: [] }, then: [{ k: "night", v: true }, { k: "quiet", v: true }], back: false },
    { when: { k: "controller" }, then: [{ k: "game" }], back: false },
    { need: "battery", when: { k: "unplugged" }, then: [{ k: "bright", v: 50 }, { k: "power", v: "balanced" }], back: true },
    { when: { k: "signin" }, then: [{ k: "waitwifi" }, { k: "saves" }], back: false }];
