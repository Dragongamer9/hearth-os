.pragma library
// The side panel's rules (SidePanel.qml, SideIthil.qml, SideTranslate.qml, SidePhone.qml; board 9 of docs/mockups/mantel-rise and
// android-style), kept apart from Qt so they can be checked without a screen (test_side_panel.py).
var TABS = [{ id: "ithil", t: "Ithil", icon: "fire" }, { id: "translate", t: "Translate", icon: "swap" }, { id: "phone", t: "Phone", icon: "phone" }];
// (the same list as hosts/hearth-layout/src/side/talk.rs)
var LANGS = [["en", "English"], ["es", "Spanish"], ["fr", "French"], ["de", "German"], ["it", "Italian"], ["pt", "Portuguese"], ["nl", "Dutch"], ["pl", "Polish"],
             ["uk", "Ukrainian"], ["ru", "Russian"], ["ar", "Arabic"], ["hi", "Hindi"], ["ja", "Japanese"], ["ko", "Korean"], ["zh", "Chinese"], ["vi", "Vietnamese"]];
// what tesseract calls them
var READS = { en: "eng", es: "spa", fr: "fra", de: "deu", it: "ita", pt: "por", nl: "nld", pl: "pol", uk: "ukr", ru: "rus", ar: "ara", hi: "hin", ja: "jpn", ko: "kor", zh: "chi_sim", vi: "vie" };
function langName(c) { for (var i = 0; i < LANGS.length; i++) if (LANGS[i][0] === c) return LANGS[i][1]; return ""; }
// Your two languages from the file; what isn't one is left as it comes
function pair(o) { o = o || {}; var f = langName(o.from) ? o.from : "en", t = langName(o.to) ? o.to : "es"; return f === t ? { from: f, to: f === "es" ? "en" : "es" } : { from: f, to: t }; }

function cap(s) { return s ? s.charAt(0).toUpperCase() + s.slice(1) : ""; }
function size(b) {
    if (b >= 1e12) return (Math.round(b / 1e11) / 10) + " TB";
    if (b >= 1e10) return Math.round(b / 1e9) + " GB";
    if (b >= 1e9) return (Math.round(b / 1e8) / 10) + " GB";
    return Math.max(1, Math.round(b / 1e6)) + " MB";
}

// ---- what was asked: is it about the drive, something this PC does itself, or for Ithil?
function aboutDrive(text) {
    var t = String(text || "").toLowerCase();
    return /\b(drive|disk|storage)\b/.test(t) && /\b(fill(s|ing|ed)?|full|taking|takes|using|uses|eating|biggest|what'?s on|what’s on|so much|room|space)\b/.test(t)
        || /\b(taking|takes|using|eating) (up )?(all |so much |the most |most of )?(my |the )?space\b/.test(t) || /\bwhere (did|has|is) (all )?my (free )?space\b/.test(t);
}
// What this PC can do itself, as steps (stepOf: rise-routines.js's), or null when any part of it isn't that: then it's Ithil's.
// Only what's told, never what's asked: "why is my screen so dark?" changes nothing.
var TOLD = /^(turn|set|make (?:it|the|my|this|everything)|dim|mute|unmute|play|pause|stop|resume|open|start|launch|go|switch|lock|put|raise|lower|brighten|screen|volume|brightness|sound|night ?light|dark mode|light mode|do not disturb|quiet|battery saver|full speed|keyboard|back up|text my phone|tell my phone|message my phone|use|bring)\b/i;
function plan(text, env, stepOf) {
    var s = String(text || "").trim().replace(/[.!]+$/, "").replace(/\s+/g, " ");
    var polite = false;
    s = s.replace(/^(hey |ok |okay )?ithil[,:]?\s+/i, "").replace(/^(please|can you|could you|would you|will you)\s+(please\s+)?/i, function () { polite = true; return ""; });
    s = s.replace(/[,]?\s+please$/i, "");
    if (/\?$/.test(s)) { if (!polite) return null; s = s.replace(/\s*\?+$/, "").replace(/[,]?\s+please$/i, ""); }
    if (!s || s.length > 200) return null;
    var out = [], parts = s.split(/\s*(?:,\s*(?:and\s+)?(?:then\s+)?|\s+and\s+then\s+|\s+then\s+|\s+and\s+)\s*/i).filter(function (x) { return !!x.trim(); });
    for (var i = 0; i < parts.length; i++) {
        var p = parts[i].trim(), t = p.toLowerCase(), st;
        if (!TOLD.test(p)) return null;
        if (/^play\b/.test(t)) {
            // some music, or quiet music: a song by name is more than the PC can find by itself
            if (/\b(quiet|calm|soft|relaxing|mellow|chill)\b/.test(t)) st = { k: "music", v: "quiet" };
            else if (/^play( (some|the|my|any))?( ?(music|something|anything|a song|songs?))?$/.test(t)) st = { k: "music", v: "play" };
            else return null;
        } else if (/^unmute\b|\b(sound|volume) (back )?on\b|\bon the sound\b/.test(t)) st = { k: "volume", v: "on" };
        else if (/\b(sound|volume) off\b|\boff the (sound|volume)\b/.test(t)) st = { k: "volume", v: 0 };
        else st = stepOf(p, env);
        if (!st || ["say", "wait", "waitwifi"].indexOf(st.k) >= 0) return null;
        if (st.k === "phone" && !st.v) return null;
        // up or down with no number: from where it is now
        if ((st.k === "bright" || st.k === "volume") && !/\d/.test(t) && !/\b(mute|full|max|off)\b/.test(t) && st.v !== "on") st = { k: st.k, by: /\b(up|raise|brighten|brighter|louder|bright)\b/.test(t) && !/\b(down|dim|dimmer|lower|quieter|darker)\b/.test(t) ? 1 : -1 };
        out.push(st);
    }
    return out.length ? out : null;
}
// Down or up from where it is, to a place you'd notice, and never the other way
function from(now, by) { return by < 0 ? Math.min(now, Math.max(5, now > 50 ? 40 : now - 15)) : Math.max(now, Math.min(100, now < 60 ? 80 : now + 20)); }

// What was really done, from what's so now. did: [{ k, v (as asked), now (as it is after), why (when it wasn't), name }]
function said(did) {
    var ok = [], no = [];
    did.forEach(function (d) {
        if (d.why) { no.push(d.why); return; }
        var n = d.now, t = "";
        switch (d.k) {
        case "bright": t = "brightness is at " + n + "%"; break;
        case "volume": t = n.m || n.v === 0 ? "the sound is off" : "the volume is at " + n.v + "%"; break;
        case "power": t = ({ "power-saver": "battery saver is on", balanced: "power is balanced", performance: "the PC is at full speed" })[n] || "the power mode is changed"; break;
        case "quiet": t = "Do Not Disturb is " + (n ? "on" : "off"); break;
        case "night": t = "the night light is " + (n.on ? "on" : "off"); break;
        case "dark": t = n.mode === "dark" ? "dark mode is on" : "light mode is on"; break;
        case "lights": t = "the keyboard has its new color"; break;
        case "room": t = "you're in " + (d.name || "that room"); break;
        case "open": t = (d.name || "the app") + " is opening"; break;
        case "music": t = d.v === "pause" ? "the music is paused" : n ? n + " is playing" : "music is playing"; break;
        case "game": t = "Game Mode is starting"; break;
        case "phone": t = "your phone has the message"; break;
        case "saves": t = "your game saves are backed up"; break;
        case "lock": t = "the PC is locked"; break;
        default: t = "that's done";
        }
        ok.push(t);
    });
    function list(l) { return l.length < 2 ? l.join("") : l.length === 2 ? l.join(", and ") : l.slice(0, -1).join(", ") + ", and " + l[l.length - 1]; }
    var a = ok.length ? cap(list(ok)) + "." : "", b = no.map(function (w) { return cap(w) + "."; }).join(" ");
    return a && b ? a + " But " + b.charAt(0).toLowerCase() + b.slice(1) : a || b;
}

// ---- the drive's answer in words, from what was measured (hearth-layout side drive)
var MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
function since(secs, now) {
    var d = new Date(secs * 1000), days = Math.floor((now - d) / 86400000);
    if (!(secs > 0) || days < 14) return "";
    return "since " + MONTHS[d.getMonth()] + (d.getFullYear() !== now.getFullYear() ? " " + d.getFullYear() : "");
}
function driveSay(r, now) {
    var s = size(r.used) + " of " + size(r.total) + " is used, " + size(r.free) + " is free.", k = r.kinds && r.kinds[0], t = r.things && r.things[0];
    if (k) s = (/^(Games|Downloads|Videos|Pictures|Documents|AI models|Containers|Apps|Apps' temporary files)$/.test(k.name) ? k.name + " take " : k.name + " takes ") + size(k.size) + ". " + s;
    if (t) { var w = since(t.changed, now); s += " The biggest single thing is " + t.title + (t.sub && t.sub !== "Home" ? " in " + t.sub.replace(/^A Steam game$/, "Steam") : "") + ", " + size(t.size) + (w ? ", not changed " + w : "") + "."; }
    if (r.cut) s += " It's a big drive, so not all of it was looked at.";
    return s;
}
// A job for her to work on by herself, rather than something to talk about: her answer comes with a button for it
function isJob(text) { return /^(please |can you |could you )?(build|fix|write|work on|code|program|create|research|look into|go through|clean up|sort out|update|finish)\b/i.test(String(text || "").trim()); }

// ---- what's kept of the chat: words only, the last 40, on this PC
function keep(list) { return list.filter(function (m) { return (m.who === "me" || m.who === "her") && m.text; }).slice(-40).map(function (m) { return { who: m.who, text: String(m.text).slice(0, 4000) }; }); }
function chat(o) { return o && Array.isArray(o.chat) ? keep(o.chat.filter(function (m) { return m && typeof m === "object"; })) : []; }

// ---- the phone: which one, and what it can really do here (its KDE Connect says; hearth-connect's state)
function phones(st) { return ((st && st.devices) || []).filter(function (d) { return d.paired && d.kind !== "desktop" && d.kind !== "laptop" && d.kind !== "tv"; }); }
function theOne(st) { var l = phones(st); return l.filter(function (d) { return d.reachable; })[0] || l[0] || null; }
// { android, notes, reply, files, sms, photo, live, why } ; live: "" when the live screen can work with it
function can(d) {
    var out = (d && d.sends) || null, takes = (d && d.takes) || null, o = { notes: false, files: false, sms: false, photo: false, apple: false, live: false, why: "" };
    if (!d) return o;
    function has(l, k) { return !!l && l.indexOf(k) >= 0; }
    o.apple = /\b(iphone|ipad)\b/i.test(d.name || "") || (!!out && out.length > 0 && !has(out, "kdeconnect.notification") && !has(out, "kdeconnect.sms.messages") && !has(out, "kdeconnect.telephony"));
    // a Hearth Connect from before it said this: what an Android phone has, unless it's named as an iPhone
    o.notes = out ? has(out, "kdeconnect.notification") : !o.apple;
    o.sms = out ? has(out, "kdeconnect.sms.messages") : !o.apple;
    o.photo = takes ? has(takes, "kdeconnect.photo.request") : !o.apple;
    o.files = takes ? has(takes, "kdeconnect.share.request") : true;
    o.live = !o.apple;
    if (o.apple) o.why = "Apple doesn't let an iPhone share its screen, its mic, its notifications or its messages with a PC like this one. Its battery and files both ways work.";
    return o;
}
// The line under its name. It's connected: how, whatever else is or isn't on this PC
function where(link, d) {
    if (d && d.reachable) return /^10\.77\./.test(d.ip || "") ? "Over Hearth Link" : "Over Wi-Fi";
    return !link ? "Looking for it" : link.installed === false ? "Phone link isn't on this PC" : !link.running ? "Phone link is off" : !d ? "No phone is linked yet" : "Not connected";
}
// What was moved isn't here any more: its card says where it is, and has nothing left to press
function moved(chat, thing, to) {
    return chat.map(function (m) {
        if (!m.cards) return m;
        var o = {}; for (var k in m) o[k] = m[k];
        o.cards = m.cards.map(function (c) { return c.thing && c.thing.files.length && c.thing.files.join("\n") === thing.files.join("\n") ? { title: c.title, sub: c.sub, big: c.big, note: "On " + to + " now.", thing: c.thing, buttons: [] } : c; });
        return o;
    });
}
function battery(d) { var b = d && d.battery; return b && typeof b.charge === "number" && b.charge >= 0 ? b.charge : -1; }
// The message to show: the newest you can answer, else the newest
function newest(d) { var l = ((d && d.notifications) || []).slice().sort(function (a, b) { return (b.time || 0) - (a.time || 0); }); return l.filter(function (n) { return !!n.replyId; })[0] || l[0] || null; }
// Which of the phones adb sees is this one: by its Wi-Fi address, else the only one there
function serialFor(d, list) {
    var ok = (list || []).filter(function (p) { return p.state === "device"; });
    var same = ok.filter(function (p) { return d && d.ip && String(p.serial).indexOf(d.ip + ":") === 0; })[0];
    return same ? same.serial : ok.length === 1 ? ok[0].serial : "";
}
function waiting(list) { return (list || []).some(function (p) { return p.state === "unauthorized"; }); }
// Pairing for the live screen, on the panel, in plain steps
var STEPS = [["On the phone, open Settings › About phone and tap Build number seven times.", "That turns on the phone's Developer options."],
             ["Open Settings › System › Developer options and turn on Wireless debugging.", "Some phones have Developer options right in Settings."],
             ["Tap Wireless debugging, then Pair device with pairing code.", "Write what it shows here:"]];

// The look's own shape glowing in a card's corner (280 across, 60 past the right edge and 80 past the bottom), cut to the card's round
// corner r: an outline in a 220 x 200 box
function glow(android, r) {
    function inside(x, y) {
        if (!android) return y >= 140 || (x - 140) * (x - 140) + (y - 140) * (y - 140) <= 19600;
        var dx = x - 140, dy = 140 - y, t = Math.atan2(dx, dy);
        return Math.sqrt(dx * dx + dy * dy) <= 140 * (1 - 0.075 + 0.075 * Math.cos(9 * t));
    }
    var L = [], R = [];
    for (var y = 0; y <= 200; y += 2) {
        var most = y > 200 - r ? 220 - r + Math.sqrt(Math.max(0, r * r - (y - 200 + r) * (y - 200 + r))) : 220, a = -1, b = -1;
        for (var x = 0; x <= most; x++) if (inside(x, y)) { if (a < 0) a = x; b = x; }
        if (a >= 0) { L.unshift(a + " " + y); R.push(b + " " + y); }
    }
    return "M" + R.concat(L).join(" L") + " Z";
}
