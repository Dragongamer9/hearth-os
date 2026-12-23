// Quick settings' controls (the Mantel overhaul, desk-06 and hand-4; checklist docs/mockups/checklists/mantel-overhaul.md):
// every control, its sizes (round, a wide pill, a slider, a big square), the gallery's groups, Hearth's own set, and the
// rules for a room's set. Kept apart from Qt so test_quick_controls.py can run it with node.
//
// One block system (blocks.js): each control in a room's quick settings is a block on the "quick" surface,
// "b:<room>|quick|<control id>" = { kind: "control", x, y, w, h, cfg: { control, shape } }, and the room's own set is
// marked by "s:<room>|quick" = { own: true }. Room "*" is Every room. A room without its own set shows Every room's,
// and without that Hearth's set (DEFAULT), so nothing changes until you edit it (red flag 9). Put back Hearth's set
// removes the room's own set; nothing else in the file is touched.
.pragma library

// The four sizes, in a 4-across grid: round (a round button with its name and state), pill (wide, its state and a ›
// to its list), slider (the whole width), big (the whole width, two rows: what's playing).
var SHAPES = { round: [1, 1], pill: [2, 1], slider: [4, 1], big: [4, 2] };
var SHAPE_WORDS = { round: "Round", pill: "Wide", slider: "Slider", big: "Big" };
var COLS = 4;

var GROUPS = [
    { id: "connect", name: "Connect" },
    { id: "sound", name: "Sound and picture" },
    { id: "hearth", name: "Hearth" },
    { id: "apps", name: "From your apps" }
];

// list: the Settings page its › (or X on the controller) opens; app: the app it needs (dimmed without it);
// device: only shown where the device has it (a handheld's power limit and fan).
var CONTROLS = [
    { id: "wifi", name: "Wi-Fi", icon: "wifi", group: "connect", shapes: ["pill", "round"], list: "wifi" },
    { id: "bluetooth", name: "Bluetooth", icon: "bt", group: "connect", shapes: ["pill", "round"], list: "bluetooth" },
    { id: "link", name: "Hearth Link", icon: "link", group: "connect", shapes: ["round", "pill"], list: "link" },
    { id: "hotspot", name: "Hotspot", icon: "wave", group: "connect", shapes: ["round", "pill"], list: "hotspot" },
    { id: "vpn", name: "VPN", icon: "shield", group: "connect", shapes: ["round", "pill"], list: "vpn" },
    { id: "flight", name: "Flight mode", icon: "offline", group: "connect", shapes: ["round", "pill"], list: "wifi" },
    { id: "volume", name: "Volume", icon: "vol", group: "sound", shapes: ["slider", "round"], list: "sound" },
    { id: "mic", name: "Microphone", icon: "mic", group: "sound", shapes: ["round", "pill"], list: "sound" },
    { id: "brightness", name: "Brightness", icon: "sun", group: "sound", shapes: ["slider", "round"], list: "display" },
    { id: "night", name: "Night light", icon: "moon", group: "sound", shapes: ["round", "pill"], list: "display" },
    { id: "screens", name: "Screens", icon: "display", group: "sound", shapes: ["round", "pill"], list: "display" },
    { id: "dark", name: "Dark", icon: "moon", group: "sound", shapes: ["round", "pill"], list: "appearance" },
    { id: "capture", name: "Capture", icon: "cam", group: "sound", shapes: ["round", "pill"], list: "" },
    { id: "media", name: "Now playing", icon: "play", group: "sound", shapes: ["big", "pill"], list: "sound" },
    { id: "rooms", name: "Rooms", icon: "couch", group: "hearth", shapes: ["round", "pill"], list: "rooms" },
    { id: "gamemode", name: "Game Mode", icon: "pad", group: "hearth", shapes: ["round", "pill"], list: "gaming" },
    { id: "remote", name: "Remote Play", icon: "tv", group: "hearth", shapes: ["round", "pill"], list: "remote" },
    { id: "helper", name: "Helper", icon: "sparkle", group: "hearth", shapes: ["round", "pill"], list: "", app: "hearth-helper" },
    { id: "editdesk", name: "Edit desktop", icon: "grid", group: "hearth", shapes: ["round", "pill"], list: "" },
    { id: "performance", name: "Performance", icon: "bolt", group: "hearth", shapes: ["round", "pill"], list: "power" },
    { id: "quiet", name: "Quiet", icon: "bell-off", group: "hearth", shapes: ["round", "pill"], list: "notifications" },
    { id: "mouse", name: "Stick mouse", icon: "mouse", group: "hearth", shapes: ["round", "pill"], list: "controller" },
    { id: "keyboard", name: "Keyboard", icon: "kbd", group: "hearth", shapes: ["round", "pill"], list: "keyboard" },
    { id: "tdp", name: "Power", icon: "bolt", group: "hearth", shapes: ["pill"], list: "handheld", device: true },
    { id: "fan", name: "Fan", icon: "fan", group: "hearth", shapes: ["pill"], list: "handheld", device: true },
    { id: "music", name: "Music: play list", icon: "headphones", group: "apps", shapes: ["round", "pill"], list: "", app: "hearth-player" },
    { id: "homeserver", name: "Home server", icon: "server", group: "apps", shapes: ["round", "pill"], list: "home" },
    { id: "printercam", name: "Printer camera", icon: "printer", group: "apps", shapes: ["round", "pill"], list: "printers" },
    { id: "timer", name: "Timer", icon: "clock", group: "apps", shapes: ["round", "pill"], list: "" }
];

// Hearth's set (desk-06 "in use", hand-4): the room first (the header), then these. The handheld's power limit and fan
// are in it too, shown only where the device has them.
var DEFAULT = [
    ["wifi", "pill"], ["bluetooth", "pill"],
    ["link", "round"], ["quiet", "round"], ["night", "round"], ["gamemode", "round"],
    ["mouse", "round"], ["keyboard", "round"], ["capture", "round"], ["dark", "round"],
    ["volume", "slider"], ["brightness", "slider"],
    ["tdp", "pill"], ["fan", "pill"],
    ["media", "big"]
];

// A handheld's (hand-4): eight big round ones (Wi-Fi and Bluetooth round too), the sliders, the power limit and the fan,
// what's playing; Game Mode, Settings and Power are its sheet's own row along the bottom.
var DEFAULT_HAND = [
    ["wifi", "round"], ["bluetooth", "round"], ["link", "round"], ["quiet", "round"],
    ["night", "round"], ["mouse", "round"], ["keyboard", "round"], ["capture", "round"],
    ["volume", "slider"], ["brightness", "slider"],
    ["tdp", "pill"], ["fan", "pill"],
    ["media", "big"]
];

function info(id) {
    for (var i = 0; i < CONTROLS.length; i++) if (CONTROLS[i].id === id) return CONTROLS[i];
    return null;
}
function shapeOk(id, shape) { var c = info(id); return !!c && c.shapes.indexOf(shape) >= 0; }
function shapeOf(id, shape) { var c = info(id); return !c ? "" : shapeOk(id, shape) ? shape : c.shapes[0]; }
function nextShape(id, shape) {
    var c = info(id);
    if (!c) return shape;
    var i = c.shapes.indexOf(shape);
    return c.shapes[(i + 1) % c.shapes.length];
}

// [{ id, shape }] → the same, placed on the 4-across grid in order: { id, shape, x, y, w, h }. Each goes in the first
// place it fits after the one before it (so the order you see is the order kept), never overlapping.
function place(list) {
    var out = [], taken = {};
    function free(x, y, w, h) {
        if (x + w > COLS) return false;
        for (var i = x; i < x + w; i++) for (var j = y; j < y + h; j++) if (taken[i + "," + j]) return false;
        return true;
    }
    var cx = 0, cy = 0;
    for (var n = 0; n < list.length; n++) {
        var it = list[n], s = SHAPES[shapeOf(it.id, it.shape)] || SHAPES.round;
        var w = s[0], h = s[1];
        var x = cx, y = cy;
        while (!free(x, y, w, h)) { x++; if (x + w > COLS) { x = 0; y++; } }
        for (var i = x; i < x + w; i++) for (var j = y; j < y + h; j++) taken[i + "," + j] = true;
        out.push({ id: it.id, shape: shapeOf(it.id, it.shape), x: x, y: y, w: w, h: h });
        cx = x + w; cy = y;
        if (cx >= COLS) { cx = 0; cy = y + 1; }
    }
    return out;
}

// The set as blocks (for BlockStore.keep) and back.
function toBlocks(list) {
    return place(list).map(function (p) {
        return { id: p.id, kind: "control", page: 0, x: p.x, y: p.y, w: p.w, h: p.h, float: false, items: [], cfg: { control: p.id, shape: p.shape }, from: null };
    });
}
function fromBlocks(blocks) {
    var l = (blocks || []).filter(function (b) { return b && b.kind === "control" && b.cfg && info(b.cfg.control); })
        .slice().sort(function (a, b) { return a.y - b.y || a.x - b.x; });
    var seen = {}, out = [];
    for (var i = 0; i < l.length; i++) {
        var id = l[i].cfg.control;
        if (seen[id]) continue;
        seen[id] = true;
        out.push({ id: id, shape: shapeOf(id, l[i].cfg.shape) });
    }
    return out;
}
function defaults(hand) { return (hand ? DEFAULT_HAND : DEFAULT).map(function (d) { return { id: d[0], shape: d[1] }; }); }

// Which set a room shows: { list, from: "room" | "every" | "hearth" }. ownRoom / ownEvery: the surface records' own flag.
function pick(roomBlocks, ownRoom, everyBlocks, ownEvery, hand) {
    if (ownRoom) return { list: fromBlocks(roomBlocks), from: "room" };
    if (ownEvery) return { list: fromBlocks(everyBlocks), from: "every" };
    return { list: defaults(hand), from: "hearth" };
}

// Editing: each returns a new list (the old one is kept for Undo).
function has(list, id) { return list.some(function (x) { return x.id === id; }); }
function add(list, id, at) {
    if (!info(id) || has(list, id)) return list.slice();
    var o = list.slice(), it = { id: id, shape: info(id).shapes[0] };
    if (typeof at === "number" && at >= 0 && at <= o.length) o.splice(at, 0, it); else o.push(it);
    return o;
}
function remove(list, id) { return list.filter(function (x) { return x.id !== id; }); }
function resize(list, id) { return list.map(function (x) { return x.id === id ? { id: x.id, shape: nextShape(x.id, x.shape) } : x; }); }
function setShape(list, id, shape) { return list.map(function (x) { return x.id === id ? { id: x.id, shape: shapeOf(x.id, shape) } : x; }); }
// Its sizes, smallest first, and the next one bigger (dir 1) or smaller (-1): itself when there's none.
function sizesOf(id) {
    var c = info(id);
    return (c ? c.shapes : []).slice().sort(function (a, b) { return SHAPES[a][0] * SHAPES[a][1] - SHAPES[b][0] * SHAPES[b][1]; });
}
function stepShape(id, shape, dir) { var l = sizesOf(id), i = l.indexOf(shape); return i < 0 ? shape : l[Math.max(0, Math.min(l.length - 1, i + (dir < 0 ? -1 : 1)))]; }
// A size being dragged (in squares, w across and h down) → the control's own size nearest to it.
function nearestShape(id, w, h) {
    var l = sizesOf(id), best = l[0] || "", bd = 1e9;
    for (var i = 0; i < l.length; i++) {
        var s = SHAPES[l[i]], d = Math.abs(s[0] - w) + Math.abs(s[1] - h);
        if (d < bd) { bd = d; best = l[i]; }
    }
    return best;
}
// Dragged over control OVER (its first half: before it, its second: after it), or a new one put there; the others make room.
function moveBeside(list, id, over, after) {
    if (!info(id) || id === over) return list.slice();
    var it = null;
    for (var k = 0; k < list.length; k++) if (list[k].id === id) it = list[k];
    var o = remove(list, id), at = o.length;
    for (var i = 0; i < o.length; i++) if (o[i].id === over) at = i + (after ? 1 : 0);
    o.splice(at, 0, it || { id: id, shape: info(id).shapes[0] });
    return o;
}
// ---- Describe it in the editor (SayBox.qml, `hearth-layout say`): what there is, and its small changes put in place
var SAY_WORDS = { wifi: ["wi-fi", "wifi"], bluetooth: ["bluetooth"], link: ["hearth link"], hotspot: ["hotspot"], vpn: ["vpn"], flight: ["flight mode", "airplane mode", "plane mode"],
    volume: ["volume", "sound", "volume slider"], mic: ["microphone", "mic"], brightness: ["brightness", "brightness slider"], night: ["night light", "blue light"], screens: ["screens", "displays"],
    dark: ["dark", "dark mode", "light and dark"], capture: ["capture", "screenshot", "screenshots"], media: ["now playing", "music", "what's playing"], rooms: ["rooms"], gamemode: ["game mode"],
    remote: ["remote play"], helper: ["helper"], editdesk: ["edit desktop"], performance: ["performance", "power mode"], quiet: ["quiet", "do not disturb"], mouse: ["stick mouse", "mouse"],
    keyboard: ["keyboard", "on-screen keyboard"], tdp: ["power limit", "watts"], fan: ["fan"], music: ["music player", "play list", "playlist"], homeserver: ["home server"], printercam: ["printer camera", "printer"], timer: ["timer"] };
function sayContext(list) {
    return { what: "quick settings", sizes: true, makes: false, choices: [],
             places: [{ id: "top", words: ["top", "first", "at the top", "to the top"] }, { id: "bottom", words: ["bottom", "last", "end", "at the bottom", "to the bottom"] }],
             kinds: CONTROLS.map(function (c) { return { id: c.id, name: c.name, words: SAY_WORDS[c.id] || [] }; }),
             blocks: list.map(function (x, i) { return { id: x.id, kind: x.id, name: info(x.id).name, at: i < list.length / 2 ? "top" : "bottom" }; }) };
}
function applySay(list, ops) {
    var l = list.slice(), did = [];
    for (var n = 0; n < ops.length; n++) {
        var o = ops[n], c = info(o.block), was = null;
        if (!c) continue;
        for (var i = 0; i < l.length; i++) if (l[i].id === o.block) was = l[i];
        if (o.op === "remove") {
            if (was) { l = remove(l, o.block); did.push(c.name + " taken out"); } else did.push(c.name + " isn't in it");
            continue;
        }
        if (!was) { l = add(l, o.block, o.where === "top" ? 0 : undefined); did.push(c.name + " added"); }
        else if (o.where) { l = move(l, o.block, o.where === "top" ? 0 : l.length); did.push(c.name + " moved to the " + o.where); }
        if (o.size) {
            var now = was ? was.shape : c.shapes[0];
            var z = o.size === "bigger" || o.size === "smaller" ? stepShape(o.block, now, o.size === "bigger" ? 1 : -1)
                : o.size === "small" ? sizesOf(o.block)[0] : o.size === "large" ? sizesOf(o.block).slice(-1)[0] : shapeOk(o.block, "pill") ? "pill" : now;
            if (z !== now) { l = setShape(l, o.block, z); did.push(c.name + " is " + SHAPE_WORDS[z].toLowerCase() + " now"); } else if (was) did.push(c.name + (o.size === "smaller" || o.size === "small" ? " is as small as it goes" : " is as big as it goes"));
        } else if (was && !o.where) did.push(c.name + " is in it already");
    }
    return { list: l, did: did };
}
function move(list, id, to) {
    var i = -1;
    for (var k = 0; k < list.length; k++) if (list[k].id === id) i = k;
    if (i < 0) return list.slice();
    var o = list.slice(), it = o.splice(i, 1)[0];
    o.splice(Math.max(0, Math.min(o.length, to)), 0, it);
    return o;
}

// The gallery: groups with their controls, filtered by "Find a control".
function gallery(query) {
    var q = (query || "").toLowerCase().trim();
    return GROUPS.map(function (g) {
        return { id: g.id, name: g.name, items: CONTROLS.filter(function (c) {
            return c.group === g.id && (!q || (c.name + " " + c.id + " " + g.name).toLowerCase().indexOf(q) >= 0);
        }) };
    }).filter(function (g) { return g.items.length > 0; });
}

// The controller's rows: the placed controls (only those shown) grouped by their grid row, left to right.
function rows(placed) {
    var by = {}, ys = [];
    for (var i = 0; i < placed.length; i++) {
        var p = placed[i];
        if (!by[p.y]) { by[p.y] = []; ys.push(p.y); }
        by[p.y].push(p);
    }
    ys.sort(function (a, b) { return a - b; });
    return ys.map(function (y) { return by[y].sort(function (a, b) { return a.x - b.x; }).map(function (p) { return p.id; }); });
}

// "4 h 10 min" from seconds.
function hm(sec) { var m = Math.round(sec / 60); return m >= 60 ? Math.floor(m / 60) + " h " + (m % 60) + " min" : m + " min"; }
// "from 9 PM" from "21:00".
function fromTime(t) {
    if (typeof t !== "string" || !/^\d\d:\d\d$/.test(t)) return "";
    var h = parseInt(t.slice(0, 2), 10), m = t.slice(3);
    return "from " + (h % 12 || 12) + (m === "00" ? "" : ":" + m) + " " + (h < 12 ? "AM" : "PM");
}
