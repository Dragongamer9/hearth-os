// What Mantel tells the one log (Hearth from scratch, os-bases/scratch/LOGS.md), as words with nothing personal in them. Pure functions, so they
// can be tried without a desktop (hosts/linux/test/test_hearth_log.py). HearthLog.qml says them.
.pragma library

var MOST = 400;

function short(t, most) {
    t = String(t === undefined || t === null ? "" : t).replace(/\s+/g, " ").trim();
    return t.length > most ? t.slice(0, most - 1) + "…" : t;
}

// A message a person sees, word for word, except names of files, windows and what somebody typed: those stand in quotation marks, or look like one.
function words(t) {
    return short(String(t === undefined || t === null ? "" : t)
        .replace(/“[^”]*”/g, "“[name]”").replace(/"[^"]*"/g, "\"[name]\"").replace(/«[^»]*»/g, "«[name]»")
        .replace(/^.{1,200}? → /, "[name] → ")
        .replace(/[^\s\/:“”"()]+\.(odt|ods|odp|docx?|xlsx?|pptx?|pdf|txt|md|csv|jpe?g|png|gif|webp|heic|bmp|svg|mp[34]|mkv|avi|mov|webm|wav|flac|ogg|opus|m4a|zip|rar|7z|gz|iso|epub|kdbx|json)\b/gi, "[file].$1"), MOST);
}

// Whose notifications are Hearth's own words. An app of Hearth's that brings somebody's messages (mail, chat, the phone) isn't among them.
function own(app) {
    return /^(hearth|hearth os|hearth settings|hearth system|hearth updates|hearth security|hearth restore|hearth (app )?store|nimbus|mantel|task manager|timer|printers|bluetooth|screenshot|recorder|capture)$/i.test(String(app || ""));
}

// Pages where a row can carry somebody's name, a network's or a device's.
function personal(page) {
    return /wifi|net|vpn|hotspot|proxy|^bt$|blue|usb|print|scan|account|user|people|family|phone|link|remote|device|drive|storage|room|vault|password|recent|share|hs|clip|discord|game|autostart|online|signin|file/i.test(String(page || ""));
}

// A row that was pressed: its title where a title is always Hearth's own.
function row(title, page) {
    var on = page ? " on " + page : "";
    return title && !personal(page) ? "pressed: " + words(title) + on : "pressed a row" + on;
}

// A button: what's on it is Hearth's own, always.
function button(text, page) {
    return "pressed: " + words(text || "a button") + (page ? " on " + page : "");
}

// A control that was changed. What was picked is said where it can't be a name of theirs.
function picked(title, value, page) {
    return "changed: " + words(title || "a setting") + (page ? " on " + page : "") + ", to " + (personal(page) && !/^(On|Off|\d+ ?%?)$/.test(String(value)) ? "another choice" : words(value));
}

// A value of Mantel's own settings (desktop.json): switches, numbers and the short words Hearth has for a choice. Anything else could be theirs (a
// picture's path, a town, words of their own): only that it changed.
function value(key, v) {
    if (typeof v === "boolean" || typeof v === "number") return String(v);
    if (typeof v !== "string") return "(a list)";
    if (v === "") return "the usual";
    if (/path|wallpaper|place|city|town|lat|lon|text|note|word|name|title|url|home|custom/i.test(String(key)) || !/^#?[A-Za-z0-9:_-]{1,32}$/.test(v)) return "(their own)";
    return v;
}

function setting(key, before, now) {
    return "a setting is saved: " + key + " was " + value(key, before) + ", now " + value(key, now);
}

// One of Hearth's helpers and what it was asked: never more than the word, since what follows can be anything.
function asked(helper, args) {
    var verb = String((args || [])[0] || "");
    return String(helper || "").replace(/^.*\//, "") + (/^[a-z][a-z0-9-]{0,30}$/.test(verb) ? " " + verb : "");
}
