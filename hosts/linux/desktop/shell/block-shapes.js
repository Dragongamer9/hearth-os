// Shapes and worlds (the owner, Dec 23, 2026: "The goal of the blocks … was to make Every hearh device unique, your Hearth
// OS can be anything you imagine it to be"; docs/BLOCKS.md, boards docs/mockups/blocks-anything). A block is what it
// knows and what it can do (KNOWS; BlockKnows.qml fills it in, live); a shape is how it looks (SHAPES; BlockShape.qml
// draws it); a world is a folder that says which shape each block takes, where, in front of what, with which bar.
// Kept apart from Qt so it can be checked without a screen (test_blocks_shapes.py runs it with node).
.pragma library

// ---- what each kind of block knows. The fields every shape can count on (BlockKnows.qml has them all, always):
//   title     its name, or what it's about          line      one short sentence, in plain words
//   value     the one big thing (41°, 62 %)         progress  0 to 1 (-1: nothing under way)
//   state     ok | busy | wait | off | unknown      items     [{ when, title, line, done, state }]
//   time      a clock's date and time               words     lines of text (a note)
//   icon      a picture's name                      can       [{ id, label, danger }], done with act(id)
// reads: BlockReads.qml's readings it needs (each runs once however many blocks need it, and only while one is shown).
var KNOWS = {
    clock: { reads: ["time", "weather"], has: ["title", "value", "line", "time"] },
    weather: { reads: ["weather"], has: ["title", "value", "line", "items"] },
    calendar: { reads: ["events", "time"], has: ["title", "value", "line", "items", "time"] },
    pcs: { reads: ["link"], has: ["title", "value", "line", "state", "items"] },
    remote: { reads: ["link"], has: ["title", "value", "line", "state", "items"] },
    thispc: { reads: ["sample"], has: ["title", "value", "line", "progress", "items"] },
    media: { reads: [], has: ["title", "value", "line", "progress", "state"] },
    folder: { reads: [], has: ["title", "value", "line", "items"] },
    downloads: { reads: [], has: ["title", "value", "line", "items"] },
    fixlist: { reads: [], has: ["title", "value", "line", "progress", "items", "words"] },
    note: { reads: [], has: ["title", "line", "words"] },
    jump: { reads: [], has: ["title", "line", "items"] },
    "continue": { reads: ["games"], has: ["title", "line", "items"] },
    friends: { reads: ["friends"], has: ["title", "value", "line", "items"] },
    timer: { reads: [], has: ["title", "value", "line", "progress", "state"] },
    quick: { reads: ["files"], has: ["title", "value", "line", "items"] },
    drive: { reads: ["files"], has: ["title", "value", "line", "progress", "state"] },
    recent: { reads: ["files"], has: ["title", "value", "line", "items"] },
    newpics: { reads: ["files"], has: ["title", "value", "line", "state"] },
    tagged: { reads: ["files"], has: ["title", "value", "line", "items"] },
    network: { reads: ["files"], has: ["title", "value", "line", "items"] },
    bin: { reads: ["files"], has: ["title", "value", "line", "state"] },
    battery: { reads: [], has: ["title", "value", "line", "progress", "state"] },
    app: { reads: [], has: ["title", "value", "line", "state"] },
    print: { reads: ["printers"], has: ["title", "value", "line", "progress", "state", "items"] },
    jobs: { reads: ["jobs", "printers"], has: ["title", "value", "line", "progress", "state", "items"] }
};
var NONE = { reads: [], has: [] };
function knows(kind) { return Object.prototype.hasOwnProperty.call(KNOWS, kind) ? KNOWS[kind] : NONE; }
// The readings one block needs: its kind's, and what its own settings ask for (a departure board with your jobs on it).
function readsOf(kind, cfg) {
    var r = knows(kind).reads.slice();
    if (kind === "calendar" && cfg && cfg.jobs === true) r = r.concat(["jobs", "printers"]);
    return r;
}

// ---- the shapes. qml: Shape<Name>.qml in this folder ("card" is BlockFace.qml, today's look). needs: the fields it can't
// do without; also: fields it uses when they're there. w, h: its own size in a world (a world is 1920 × 1080 of these).
// grow: how much bigger than the screen's own scale it may be drawn, so it stays readable on a small screen.
var FIELD_WORDS = { title: "a name", value: "a number", line: "a line of text", progress: "how far along it is", state: "how it's going", items: "a list", time: "the time", words: "words of its own" };
var SHAPES = [
    { id: "card", name: "Card", line: "Hearth's own", needs: [], w: 380, h: 220, grow: 1.25 },
    { id: "station", name: "Station", line: "a building by the track, with a signal", needs: ["title", "line"], also: ["state"], w: 262, h: 101, grow: 1.25 },
    { id: "departures", name: "Departure board", line: "a list on flaps", needs: ["items"], also: ["time"], w: 766, h: 306, grow: 1.06 },
    { id: "train", name: "Train", line: "rolls along as it gets done", needs: ["title", "progress"], also: ["items"], w: 480, h: 110, grow: 1.25 },
    { id: "dial", name: "Clock with hands", line: "round, on the wall", needs: ["time"], w: 224, h: 224, grow: 1.25 },
    { id: "pane", name: "Glass pane", line: "one big thing and a line", needs: ["value", "line"], w: 300, h: 170, grow: 1.25 },
    { id: "paper", name: "Paper note", line: "yellow, stuck on", needs: ["words"], w: 300, h: 190, grow: 1.25 },
    { id: "meter", name: "Progress", line: "a bar that fills", needs: ["title", "progress", "line"], w: 300, h: 150, grow: 1.25 },
    { id: "icon", name: "Icon", line: "a picture and its name", needs: ["title"], w: 130, h: 130, grow: 1.3 }
];
function shape(id) { for (var i = 0; i < SHAPES.length; i++) if (SHAPES[i].id === (id || "card")) return SHAPES[i]; return null; }
function shapeFile(id) { var s = shape(id); return !s ? "" : s.id === "card" ? "BlockFace.qml" : "Shape" + s.id.charAt(0).toUpperCase() + s.id.slice(1) + ".qml"; }
// Why KIND can't take this shape, in plain words ("" when it can). A stack is whatever block is showing in it.
function whyNot(shapeId, kind, name) {
    var s = shape(shapeId);
    if (!s) return "This Hearth doesn't have that shape yet";
    if (s.id === "card" || kind === "stack") return "";
    var has = knows(kind).has, miss = [];
    for (var i = 0; i < s.needs.length; i++) if (has.indexOf(s.needs[i]) < 0) miss.push(FIELD_WORDS[s.needs[i]]);
    return miss.length ? s.name + " needs " + (miss.length > 1 ? miss.slice(0, -1).join(", ") + " and " + miss[miss.length - 1] : miss[0]) + ", and " + (name || "this block") + " doesn't have " + (miss.length > 1 ? "them" : "that") : "";
}
function shapesFor(kind) { return SHAPES.filter(function (s) { return whyNot(s.id, kind) === ""; }); }

// "{value} on hand": a world's own words for what a block knows. Only the fields, never code; an unknown one is dropped, and
// when a field it asks for is empty the block's own line is said instead.
function say(words, k) {
    if (typeof words !== "string" || !words) return k.line || "";
    var miss = false;
    var o = words.replace(/\{(\w+)\}/g, function (_, f) { var v = ["title", "value", "line"].indexOf(f) >= 0 ? k[f] : ""; if (v === "" || v === undefined || v === null) miss = true; return v === undefined || v === null ? "" : String(v); });
    return miss ? k.line || "" : o;
}

// ---- small sentences every shape shares
function mins(s) {                                    // seconds → "38 min", "2 h 5 min"
    if (!(s >= 0)) return "";
    var m = Math.max(1, Math.round(s / 60));
    return m >= 60 ? Math.floor(m / 60) + " h" + (m % 60 ? " " + (m % 60) + " min" : "") : m + " min";
}
function ago(ms, now) {
    if (!(ms > 0)) return "";
    var n = new Date(now), d = new Date(ms), a = new Date(n.getFullYear(), n.getMonth(), n.getDate()).getTime(), b = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
    var days = Math.round((a - b) / 86400000);
    return days <= 0 ? "today" : days === 1 ? "yesterday" : days < 7 ? days + " days ago" : days < 14 ? "last week" : days < 60 ? Math.round(days / 7) + " weeks ago" : "a while ago";
}
function jobLine(j) {
    if (j.held) return "Paused" + (j.percent >= 0 ? " at " + j.percent + "%" : "");
    return (j.percent >= 0 ? j.percent + "%" : "running") + (j.left >= 0 ? ", in " + mins(j.left) : "");
}
// A departure board's rows, soonest first: what's coming up in your calendar and (jobs) when what's running will be done.
// events: BlockReads.events; at: now (ms). [{ when: Date | null, title, line, good, state }]
function departures(events, jobs, at) {
    var o = [], day = new Date(at), today = day.getFullYear() + "-" + ("0" + (day.getMonth() + 1)).slice(-2) + "-" + ("0" + day.getDate()).slice(-2);
    (events || []).forEach(function (e) {
        if (!e || !e.title) return;
        var s = e.start ? new Date(e.start).getTime() : NaN, end = e.end ? new Date(e.end).getTime() : s + 1800000;
        if (e.allDay || isNaN(s)) { if ((e.date || "") >= today) o.push({ at: e.date === today ? at - 1 : new Date(e.date + "T00:00").getTime(), when: null, title: e.title, line: e.location || (e.date === today ? "All day" : ""), state: "ok" }); return; }
        if (end <= at) return;
        var m = Math.round((s - at) / 60000);
        o.push({ at: s, when: s, title: e.title, line: e.location ? e.location : m <= 0 ? "Now" : m < 60 ? m + " min" : "On time", good: !e.location && m >= 60, state: m <= 0 ? "busy" : "ok" });
    });
    (jobs || []).forEach(function (j) {
        if (!(j.left >= 0)) return;
        o.push({ at: at + j.left * 1000, when: at + j.left * 1000, title: j.title + " done", line: j.held ? "Held" : mins(j.left), state: "busy", job: j.id });
    });
    o.sort(function (a, b) { return a.at - b.at; });
    return o;
}

// ---- worlds: worlds/<id>/world.json (Hearth's own, beside this file) and ~/.config/nimbus/worlds/<id>/world.json (yours,
// and later the ones "say what it should be" makes). A world is only data: words, numbers, colors and pictures in its own
// folder. It names shapes from the list above and never brings code, so opening someone else's can't run anything.
var SCENE = { w: 1920, h: 1080 };
function num(v, d, a, b) { return typeof v === "number" && isFinite(v) ? Math.max(a, Math.min(b, v)) : d; }
function txt(v, n) { return typeof v === "string" ? v.replace(/[\u0000-\u001f]/g, " ").slice(0, n || 80) : ""; }
function pic(v) { return typeof v === "string" && /^[A-Za-z0-9][A-Za-z0-9_-]{0,60}\.(svg|png|jpg|jpeg|webp)$/.test(v) ? v : ""; }
function col(v, d) { return typeof v === "string" && /^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(v) ? v : d || ""; }
function track(v) { return typeof v === "string" && v.length < 1200 && /^[MmLlHhVvCcSsQqTtAaZz0-9 .,-]+$/.test(v) ? v : ""; }
function obj(v) { return !!v && typeof v === "object" && !Array.isArray(v); }
function goodId(v) { return typeof v === "string" && /^[a-z0-9][a-z0-9-]{0,39}$/.test(v); }
function plain(o) {                                    // a part's own settings: plain values only
    var r = {};
    if (obj(o)) for (var k in o) { var v = o[k]; if (/^[a-z][A-Za-z]{0,20}$/.test(k) && (typeof v === "string" && v.length <= 400 || typeof v === "number" && isFinite(v) || typeof v === "boolean")) r[k] = v; }
    return r;
}
var BARS = ["levers", "glass"];
// A world as the shell uses it, or null when the file isn't one this Hearth can show (with nothing half-read).
function parseWorld(o, id) {
    if (!obj(o) || o.format !== 1 || !goodId(id) || !txt(o.name) || !Array.isArray(o.parts)) return null;
    var w = { id: id, name: txt(o.name, 40), line: txt(o.line, 60), line2: txt(o.line2, 60), known: o.known === true, scene: pic(o.scene), picture: pic(o.picture), ground: col(o.ground, "#101418"),
              menu: ["hearth", "centred", "tiles", "start", "classic"].indexOf(o.menu) >= 0 ? o.menu : "", icons: num(o.icons, -1, -1, SCENE.w), parts: [], trains: [], colors: {} };
    var b = obj(o.bar) ? o.bar : {};
    w.bar = { look: BARS.indexOf(b.look) >= 0 ? b.look : "", h: num(b.h, 80, 40, 200), art: {} };
    if (obj(b.art)) for (var a in b.art) if (/^[A-Za-z0-9._-]{1,80}$/.test(a) && pic(b.art[a])) w.bar.art[a] = pic(b.art[a]);
    if (obj(o.colors)) for (var c in o.colors) if (/^[a-z][A-Za-z]{0,20}$/.test(c) && col(o.colors[c])) w.colors[c] = col(o.colors[c]);
    var seen = {};
    o.parts.slice(0, 60).forEach(function (p) {
        if (!obj(p) || !goodId(p.id) || seen[p.id] || !shape(p.shape) || !Object.prototype.hasOwnProperty.call(KNOWS, p.kind) || whyNot(p.shape, p.kind)) return;
        seen[p.id] = true;
        var s = shape(p.shape);
        w.parts.push({ id: p.id, kind: p.kind, shape: s.id, x: num(p.x, 0, 0, SCENE.w), y: num(p.y, 0, 0, SCENE.h), w: num(p.w, s.w, 20, SCENE.w), h: num(p.h, s.h, 20, SCENE.h), cfg: plain(p.cfg), or: Object.prototype.hasOwnProperty.call(KNOWS, p.or) && !whyNot(p.shape, p.or) ? p.or : "" });
    });
    (Array.isArray(o.trains) ? o.trains : []).slice(0, 6).forEach(function (t) {
        if (!obj(t) || !track(t.track)) return;
        w.trains.push({ what: (Array.isArray(t.what) ? t.what : []).filter(function (x) { return ["backup", "copy", "print"].indexOf(x) >= 0; }), track: track(t.track), color: col(t.color, "#c4402c"), cars: (Array.isArray(t.cars) ? t.cars : []).map(function (x) { return col(x); }).filter(String).slice(0, 4), sign: t.sign === true });
    });
    return w;
}
// Which train each running job gets: the one that carries that kind of work; each train one job, each job one train.
function trainsFor(world, jobs) {
    var used = {}, o = [];
    (world ? world.trains : []).forEach(function (t, i) {
        var j = (jobs || []).filter(function (x) { return !used[x.id] && t.what.indexOf(x.what) >= 0; })[0];
        if (j) used[j.id] = true;
        o.push({ train: i, job: j || null });
    });
    return o;
}

// ---- a room's world (blocks.json "s:<room>|desktop": { world }; "" or missing: every room's, "plain": Hearth's own here).
// A world's blocks are a surface of their own, "world.<id>", so the room's own blocks are never touched: taking the world
// off shows them again exactly as they were.
function worldOf(parsed, room) {
    var get = function (r) { var s = parsed && parsed.rooms && parsed.rooms[r] && parsed.rooms[r].desktop; return s && typeof s.world === "string" ? s.world : ""; };
    var mine = get(room);
    return mine === "plain" ? "" : mine || (get("*") === "plain" ? "" : get("*"));
}
function surfaceOf(id) { return "world." + id; }
// Kinds with something of yours in them: in a world they show, and change, the one already on this room's desktop.
var YOURS = ["note", "fixlist", "folder", "photos", "timer", "print", "calendar"];
// A world's blocks for a room that has never had it. A part can say what to be instead ("or") when the desktop has that one.
function seed(world, desktop) {
    var has = function (k) { return (desktop || []).some(function (b) { return b.kind === k; }); };
    return world.parts.map(function (p) {
        var cfg = {}, kind = p.or && !has(p.kind) && has(p.or) ? p.or : p.kind;
        for (var k in p.cfg) cfg[k] = p.cfg[k];
        if (YOURS.indexOf(kind) >= 0) cfg.of = "desk";
        return { id: p.id, kind: kind, shape: p.shape, page: 0, x: p.x, y: p.y, w: p.w, h: p.h, float: true, items: [], cfg: cfg, from: null };
    });
}
// The block on the desktop a world's block stands for (its settings are the desktop's; the world only adds its own look).
function twin(b, desktop) { return b && b.cfg && b.cfg.of === "desk" ? (desktop || []).filter(function (d) { return d.kind === b.kind; })[0] || null : null; }
// The blocks of your desktop this world doesn't show (they're all still there, and can be put in it).
function waiting(desktop, inWorld) {
    var got = {};
    (inWorld || []).forEach(function (b) { got[b.kind] = true; });
    return (desktop || []).filter(function (b) { return !got[b.kind]; });
}
// Where a world's block is drawn on a screen W × H (logical pixels): its middle moves with the picture behind it (which is
// stretched to the screen), and its size follows the smaller side, a little bigger where it would be hard to read and with
// your text size, as far as its shape allows. foot: it stands on something (a station on its track), so its foot stays put.
function scaleOf(W, H, grow, text) {
    var s = Math.min(W / SCENE.w, H / SCENE.h);
    return s * Math.max(1, Math.min(grow || 1.25, Math.max(1, 0.8 / s) * Math.max(1, text || 1)));
}
function place(b, W, H, text) {
    var sh = shape(b.shape) || SHAPES[0], foot = sh.id === "station" || sh.id === "train", sx = W / SCENE.w, sy = H / SCENE.h;
    var side = !!b.cfg && b.cfg.side === "right", grow = side ? 1.1 : sh.grow;   // (gadgets down the side sit close together)
    var k = scaleOf(W, H, grow, text) * Math.min(b.w / sh.w, b.h / sh.h), w = Math.round(sh.w * k), h = Math.round(sh.h * k);
    if (sh.id === "card") { k = scaleOf(W, H, grow, text); w = Math.round(b.w * k); h = Math.round(b.h * k); }
    var x = (b.x + b.w / 2) * sx - w / 2, y = foot ? (b.y + b.h) * sy - h : (b.y + b.h / 2) * sy - h / 2;
    if (side) x = W - (SCENE.w - b.x - b.w) * scaleOf(W, H, grow, text) - w;
    return { x: Math.round(Math.max(0, Math.min(W - w, x))), y: Math.round(Math.max(0, Math.min(H - h, y))), w: w, h: h, k: w / sh.w };
}
