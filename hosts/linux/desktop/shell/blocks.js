// The ONE block system (the Mantel overhaul, approved Dec 12, 2026; docs/BLOCKS.md, checklist
// docs/mockups/checklists/mantel-overhaul.md). The desktop, the bar and dock, the lock screen, Game Mode, Today, quick
// settings and apps' pages are all made of the same blocks: one format, one catalog, one grid, one set of keys, one
// undo/redo, per room. Kept apart from Qt so it can be checked without a screen (test_blocks.py runs it with node).
//
// The file: ~/.config/nimbus/blocks.json, one top-level key per block so a change merges in alone (SettingsWriter →
// hearth_settings_io.py: locked, atomic, a .bak kept; a file that can't be read is never written over):
//   "b:<room>|<surface>|<id>": { kind, page, x, y, w, h, float, items, cfg, from }
//        x, y, w, h   in grid squares (the grid fits each screen: fit())
//        float        true: may sit over other blocks (nothing else ever overlaps)
//        items        a smart stack's blocks ([{ kind, cfg }]), taking turns (turn())
//        from         where the one-time move found it ({ file, key }), kept so nothing is ever lost
//   "s:<room>|<surface>": { pages, density, turns }   pages: how many; density: "snug" | "roomy"
//   "moved": { "<old file>": "<when>" }               the one-time move (hearth-blocks-move) and what it moved
// surface: desktop, bar, dock, lock, gamemode.home|library|quick, today, quick, app.<app id>.<page>
// room: an activities.js room id ("default" is Desk).
.pragma library

var SURFACES = ["desktop", "bar", "dock", "lock", "gamemode.home", "gamemode.library", "gamemode.quick", "today", "quick"];
var EDITING = [
    { id: "desktop", name: "Desktop" }, { id: "bardock", name: "Bar & dock" }, { id: "lock", name: "Lock screen" },
    { id: "gamemode.home", name: "Game Mode" }, { id: "app", name: "An app" }
];
var KINDS = [
    { id: "suggested", name: "Suggested" }, { id: "info", name: "Info" }, { id: "media", name: "Media" }, { id: "games", name: "Games" },
    { id: "apps", name: "Apps" }, { id: "hearth", name: "Hearth" }, { id: "people", name: "People" }, { id: "ai", name: "Your AI" }
];
// Sizes in squares. Every block has its own; the grip snaps to the nearest (Alt: any size).
var S = { small: [2, 2], medium: [3, 2], wide: [4, 2], large: [4, 3], tall: [2, 3], xwide: [8, 2], strip: [6, 1], chip: [1, 1], pill: [2, 1], bar: [4, 1], wide5: [5, 2] };
function sz(names) { return names.map(function (n) { return { name: n, w: S[n][0], h: S[n][1] }; }); }
var SIZE_WORDS = { small: "Small", medium: "Medium", wide: "Wide", large: "Large", tall: "Tall", xwide: "Wide", strip: "Strip", chip: "Chip", pill: "Wide", bar: "Slider", wide5: "Wide" };

// A kind's own sizes, smallest first (Small 2x2, Medium 3x2, Wide 4x2, Large 4x3, as desk-04's chips show them); the
// catalog keeps its default size first, so this sorts a copy by area, then width.
function sizesInOrder(kind) {
    var t = info(kind);
    return (t ? t.sizes : []).slice().sort(function (a, b) { return a.w * a.h - b.w * b.h || a.w - b.w; });
}
// The catalog. kind: the gallery's kind; sizes: its own; min: the smallest it can be read at; widget: the 1.14
// desktop widget it grew from (its QML draws it until the block has its own); legacy: Build anything's block names.
var CATALOG = [
    { id: "clock", name: "Clock and weather", line: "the time, the date and the sky", icon: "clock", kind: "info", sizes: sz(["medium", "wide", "large", "small"]), widget: "clock", legacy: ["clock"] },
    { id: "weather", name: "Weather", line: "now, the next hours, five days", icon: "cloud", kind: "info", sizes: sz(["small", "medium", "tall", "large"]), widget: "weather", legacy: ["weather"] },
    { id: "calendar", name: "Calendar", line: "up next, the month", icon: "calendar", kind: "info", sizes: sz(["medium", "wide", "large", "small"]), widget: "calendar" },
    { id: "pcs", name: "Your PCs", line: "on, asleep, away", icon: "display", kind: "hearth", sizes: sz(["medium", "wide", "large"]) },
    { id: "thispc", name: "This PC", line: "Task Manager's numbers", icon: "cpu", kind: "hearth", sizes: sz(["wide", "medium", "large"]), widget: "monitor" },
    { id: "media", name: "Now playing", line: "any player", icon: "headphones", kind: "media", sizes: sz(["wide", "medium", "small", "bar"]), widget: "media", legacy: ["media", "music"] },
    { id: "folder", name: "A folder", line: "any folder's files", icon: "folder", kind: "apps", sizes: sz(["wide", "medium", "large"]), widget: "folder" },
    { id: "downloads", name: "Downloads", line: "the newest files", icon: "folder", kind: "apps", sizes: sz(["wide", "medium", "large"]), legacy: ["downloads"] },
    { id: "photos", name: "Photo frame", line: "an album or folder", icon: "image", kind: "media", sizes: sz(["medium", "small", "large", "tall"]), widget: "photos" },
    { id: "timer", name: "Timer", line: "count down", icon: "bell", kind: "info", sizes: sz(["small", "medium"]), widget: "timer" },
    { id: "continue", name: "Continue", line: "your last games", icon: "pad", kind: "games", sizes: sz(["large", "wide", "xwide"]), legacy: ["hero", "tilerow", "iconrow", "play"] },
    { id: "jump", name: "Jump back in", line: "games, files, pictures", icon: "clock", kind: "suggested", sizes: sz(["xwide", "wide", "large"]) },
    { id: "fixlist", name: "Fix list", line: "a list you tick off", icon: "list", kind: "info", sizes: sz(["medium", "tall", "large"]), widget: "quicknotes", legacy: ["notes", "list"] },
    { id: "note", name: "Sticky note", line: "a note you type into", icon: "edit", kind: "info", sizes: sz(["small", "medium", "tall"]), widget: "notes", legacy: ["text"] },
    { id: "friends", name: "Friends", line: "who's playing", icon: "users", kind: "people", sizes: sz(["medium", "small", "tall"]), legacy: ["friends", "profile"] },
    { id: "remote", name: "Remote Play", line: "your PCs", icon: "tv", kind: "games", sizes: sz(["wide", "medium"]) },
    { id: "battery", name: "Battery", line: "and controllers", icon: "batt", kind: "hearth", sizes: sz(["small", "medium"]), widget: "battery", legacy: ["battery", "status"] },
    { id: "printer", name: "3D printer", line: "what it's printing, time left", icon: "printer", kind: "hearth", sizes: sz(["medium", "small", "wide"]) },
    { id: "apps", name: "App tiles", line: "the apps you open most", icon: "grid", kind: "apps", sizes: sz(["medium", "wide", "large"]), widget: "apps", legacy: ["tabs", "guide", "dock", "bar", "windows"] },
    { id: "stack", name: "Smart stack", line: "blocks that take turns", icon: "desktops", kind: "suggested", sizes: sz(["medium", "wide", "small", "large"]) },
    { id: "news", name: "News", line: "a feed's headlines", icon: "globe", kind: "info", sizes: sz(["large", "tall", "wide"]), widget: "news" },
    { id: "web", name: "Web page", line: "fresh every few minutes", icon: "globe", kind: "apps", sizes: sz(["large", "wide"]), widget: "web" },
    { id: "calc", name: "Calculator", line: "sums, copy the answer", icon: "plus", kind: "apps", sizes: sz(["tall", "large"]), widget: "calc" },
    { id: "colour", name: "Colour picker", line: "from the screen", icon: "palette", kind: "apps", sizes: sz(["medium", "small"]), widget: "colour" },
    { id: "keys", name: "Keyboard indicator", line: "Caps Lock, the layout", icon: "kbd", kind: "info", sizes: sz(["small", "medium"]), widget: "keys" },
    { id: "windowlist", name: "Window list", line: "every open window", icon: "window", kind: "apps", sizes: sz(["medium", "tall", "large"]), widget: "windowlist" },
    { id: "pager", name: "Rooms", line: "your rooms, live", icon: "couch", kind: "hearth", sizes: sz(["wide", "medium"]), widget: "pager" },
    // Hearth Files' own blocks (desk-10: Files' Home is made of them; they go on the desktop, Today, Game Mode and
    // other apps too, and on the lock screen as counts only). app: whose they are ("From your apps" lists them).
    { id: "quick", name: "Quick access", line: "your pinned folders", icon: "pin", kind: "apps", app: "hearth-files", sizes: sz(["wide5", "wide", "xwide", "large"]) },
    { id: "drive", name: "A drive", line: "free space", icon: "drive", kind: "apps", app: "hearth-files", sizes: sz(["medium", "small", "wide"]) },
    { id: "recent", name: "Recent", line: "files you opened", icon: "clock", kind: "apps", app: "hearth-files", sizes: sz(["xwide", "wide", "large", "tall"]) },
    { id: "newpics", name: "New pictures", line: "since you last looked", icon: "image", kind: "apps", app: "hearth-files", sizes: sz(["wide", "medium", "large"]) },
    { id: "tagged", name: "Tagged", line: "files with a tag", icon: "list", kind: "apps", app: "hearth-files", sizes: sz(["medium", "small", "wide"]) },
    { id: "network", name: "Network places", line: "shares on your PCs", icon: "globe", kind: "apps", app: "hearth-files", sizes: sz(["medium", "wide", "small"]) },
    { id: "bin", name: "Bin", line: "what's in it, Empty", icon: "trash", kind: "apps", app: "hearth-files", sizes: sz(["small", "medium"]) },
    { id: "own", name: "Your own", line: "made by your AI, boxed in", icon: "sparkle", kind: "ai", sizes: sz(["medium", "small", "wide", "large", "tall"]), legacy: ["own"] },
    // A block the move found but this Mantel can't draw (a newer Hearth's, a hand edit): kept as it was, shown as a
    // plain card that says so, and put back exactly as it was if it's ever moved back.
    // A quick settings control (quick.js: its own catalog and gallery): cfg { control, shape }. Never in this gallery.
    { id: "control", name: "Quick control", line: "quick settings", icon: "switch-user", kind: "", sizes: sz(["chip", "pill", "bar", "wide"]), hidden: true },
    { id: "kept", name: "Kept block", line: "from your old layout", icon: "box", kind: "", sizes: sz(["medium", "small", "wide", "large", "tall"]), hidden: true }
];
// Blocks the gallery suggests first (desk-03's "More for you").
var SUGGESTED = ["calendar", "pcs", "stack", "folder", "media", "photos", "timer", "continue"];
var GRID = { snug: 92, roomy: 124 };   // a square's side (logical pixels) for each density
var GAP = 16;

function info(id) {
    for (var i = 0; i < CATALOG.length; i++) if (CATALOG[i].id === id) return CATALOG[i];
    return typeof id === "string" && id.indexOf("scr:") === 0 ? screenInfo(id) : null;
}
function fromWidget(type) {
    for (var i = 0; i < CATALOG.length; i++) if (CATALOG[i].widget === type) return CATALOG[i].id;
    return "";
}
function fromLegacy(name) {
    for (var i = 0; i < CATALOG.length; i++) if ((CATALOG[i].legacy || []).indexOf(name) >= 0) return CATALOG[i].id;
    return "";
}
function num(v, d) { return typeof v === "number" && isFinite(v) ? v : d; }
function str(v) { return typeof v === "string" ? v : ""; }
function asList(v) {
    if (v === null || v === undefined || typeof v === "string" || typeof v !== "object") return null;
    if (Array.isArray(v)) return v;
    if (typeof v.length !== "number") return null;
    var o = [];
    for (var i = 0; i < v.length; i++) o.push(v[i]);
    return o;
}
function isObj(v) { return !!v && typeof v === "object" && !Array.isArray(v); }

// ---- keys
function blockKey(room, surface, id) { return "b:" + room + "|" + surface + "|" + id; }
function surfaceKey(room, surface) { return "s:" + room + "|" + surface; }
function splitKey(k) {
    if (typeof k !== "string" || (k.indexOf("b:") !== 0 && k.indexOf("s:") !== 0)) return null;
    var p = k.slice(2).split("|");
    if (k.charAt(0) === "b" && p.length !== 3) return null;
    if (k.charAt(0) === "s" && p.length !== 2) return null;
    if (!p[0] || !p[1] || (p.length === 3 && !p[2])) return null;
    return { room: p[0], surface: p[1], id: p[2] || "" };
}

// One block as the shell uses it (a copy), or null when the entry isn't a block at all.
function normalize(id, rec) {
    if (!isObj(rec)) return null;
    var k = info(rec.kind) ? rec.kind : "kept";
    var t = info(k);
    var w = Math.max(1, Math.round(num(rec.w, t.sizes[0].w))), h = Math.max(1, Math.round(num(rec.h, t.sizes[0].h)));
    var items = (asList(rec.items) || []).filter(function (x) { return isObj(x) && info(x.kind); })
        .map(function (x) { return { kind: x.kind, cfg: isObj(x.cfg) ? x.cfg : {} }; });
    return { id: id, kind: k, page: Math.max(0, Math.round(num(rec.page, 0))), x: Math.max(0, Math.round(num(rec.x, 0))),
             y: Math.max(0, Math.round(num(rec.y, 0))), w: w, h: h, float: rec.float === true, items: items,
             cfg: isObj(rec.cfg) ? rec.cfg : {}, from: isObj(rec.from) ? rec.from : null, wanted: rec.kind || "" };
}

// The whole file → { rooms: { <room>: { <surface>: { blocks: [...], pages, density, turns } } }, moved, skipped }.
function parse(obj) {
    var out = {}, skipped = 0;
    var o = isObj(obj) ? obj : {};
    function slot(room, surface) {
        if (!out[room]) out[room] = {};
        if (!out[room][surface]) out[room][surface] = { blocks: [], pages: 1, density: "snug", turns: true };
        return out[room][surface];
    }
    for (var k in o) {
        var s = splitKey(k);
        if (!s) continue;
        if (k.charAt(0) === "s") {
            var v = o[k];
            if (!isObj(v)) continue;
            var sl = slot(s.room, s.surface);
            sl.pages = Math.max(1, Math.min(9, Math.round(num(v.pages, 1))));
            sl.density = v.density === "roomy" ? "roomy" : "snug";
            sl.turns = v.turns !== false;
            if (isObj(v.screen)) sl.screen = v.screen;
            if (v.own === true) sl.own = true;          // quick settings: this room keeps its own set (quick.js)
            continue;
        }
        var b = normalize(s.id, o[k]);
        if (b) slot(s.room, s.surface).blocks.push(b); else skipped++;
    }
    for (var r in out) for (var sf in out[r]) {
        var l = out[r][sf];
        l.blocks.sort(function (a, b) { return a.page - b.page || a.y - b.y || a.x - b.x || (a.id < b.id ? -1 : 1); });
        for (var i = 0; i < l.blocks.length; i++) if (l.blocks[i].page + 1 > l.pages) l.pages = Math.min(9, l.blocks[i].page + 1);
    }
    return { rooms: out, moved: isObj(o.moved) ? o.moved : null, skipped: skipped };
}

// ---- The other places read the one block format (item 22: the lock screen, Game Mode, apps; Game Mode's own reading
// is hearth-core's gm_blocks_file.rs, the Rust apps' hearth_ui describe.rs read_kept). What each writes still goes into
// its own file as before AND into blocks.json (hearth-lockscreen keep, hearth-layout app-keep, hearth-core uiprefs.set),
// so the two never disagree; blocks.json wins, as Mantel's editor (its Lock screen, Game Mode and An app tabs) writes
// only there.

// A screen made of blocks (the lock screen) as the lock screen draws it (LockBlocks.qml, the Blocks editor's lock screen):
// { on, match, from, screen: { grid, blocks: [its own blocks], ...the rest it had } }, or null when blocks.json holds no
// such surface for ROOM. The blocks keep everything they had (their "from"), on the desktop's grid they're kept on.
function screenOf(raw, parsed, room, surf) {
    var r = parsed && parsed.rooms && parsed.rooms[room];
    var s = r && r[surf];
    if (!s) return null;
    var sk = isObj(raw) ? raw[surfaceKey(room, surf)] : null;
    var meta = isObj(sk) && isObj(sk.from) && isObj(sk.from.rec) ? sk.from.rec : {};
    var g = fit(1920, 1080, s.density, {}, extent(s.blocks));
    var blocks = s.blocks.filter(function (b) { return b.page === 0; }).map(function (b) {
        var old = b.from && isObj(b.from.rec) ? b.from.rec : {}, o = {};
        for (var k in old) o[k] = old[k];
        for (var c in b.cfg) if (o[c] === undefined) o[c] = b.cfg[c];
        o.id = b.id;
        o.block = old.block || (b.kind === "kept" ? "text" : b.kind);
        o.x = b.x; o.y = b.y; o.w = b.w; o.h = b.h;
        return o;
    });
    var scr = {};
    if (isObj(s.screen)) for (var k2 in s.screen) scr[k2] = s.screen[k2];
    scr.grid = { cols: g.cols, rows: g.rows };
    scr.blocks = blocks;
    return { on: meta.on !== false, match: meta.match === true, from: typeof meta.from === "string" ? meta.from : "", screen: scr };
}

// An app's kept layout ({ blocks: { <page>: { <id>: { x, y, w, h, hidden } } }, …}) with its pages taken from
// blocks.json's "app.<app>.<page>" surfaces where there are any (each block's own record kept: its "from").
function appLayout(layout, raw, app) {
    var o = {};
    if (isObj(layout)) for (var k in layout) o[k] = layout[k];
    if (!isObj(raw) || !app) return o;
    var pre = "b:*|app." + app + ".", pages = {};
    for (var key in raw) {
        if (key.indexOf(pre) !== 0 || !isObj(raw[key])) continue;
        var rest = key.slice(pre.length), bar = rest.indexOf("|");
        if (bar < 1) continue;
        var pg = rest.slice(0, bar), rec = raw[key], cfg = isObj(rec.cfg) ? rec.cfg : {};
        var id = typeof cfg.part === "string" && cfg.part ? cfg.part : rest.slice(bar + 1);
        var b = {}, old = isObj(rec.from) && isObj(rec.from.rec) ? rec.from.rec : {};
        for (var f in old) b[f] = old[f];
        b.x = Math.max(0, Math.round(num(rec.x, 0))); b.y = Math.max(0, Math.round(num(rec.y, 0)));
        b.w = Math.max(1, Math.round(num(rec.w, 1))); b.h = Math.max(1, Math.round(num(rec.h, 1)));
        if (cfg.hidden === true) b.hidden = true; else delete b.hidden;
        if (!pages[pg]) pages[pg] = {};
        pages[pg][id] = b;
    }
    if (Object.keys(pages).length) {
        var bl = {};
        if (isObj(o.blocks)) for (var p0 in o.blocks) bl[p0] = o.blocks[p0];
        for (var p1 in pages) bl[p1] = pages[p1];
        o.blocks = bl;
    }
    return o;
}

// A room's surface (an empty one when it has none yet: a new room starts empty, with the blocks you pick).
function surface(parsed, room, surf) {
    var r = parsed && parsed.rooms && parsed.rooms[room];
    return r && r[surf] ? r[surf] : { blocks: [], pages: 1, density: "snug", turns: true };
}
function onPage(blocks, page) { return blocks.filter(function (b) { return b.page === (page || 0); }); }

// What goes back into the file for one block (the caller merges this over the entry already there, so fields a newer
// Hearth added are kept; see entryFor).
function record(b) {
    var o = { kind: b.wanted && !info(b.wanted) ? b.wanted : b.kind, page: b.page || 0, x: b.x, y: b.y, w: b.w, h: b.h };
    if (b.float) o.float = true;
    if (b.items && b.items.length) o.items = b.items;
    o.cfg = b.cfg || {};
    if (b.from) o.from = b.from;
    return o;
}
function entryFor(fileObj, key, changes) {
    var cur = fileObj && isObj(fileObj[key]) ? fileObj[key] : {};
    var o = {};
    for (var k in cur) o[k] = cur[k];
    for (var c in changes) o[c] = changes[c];
    return o;
}

// Copy a room's surface to another room (Start from Desk's, a copy of Desk): the entries to merge in.
function copyRoom(fileObj, fromRoom, toRoom, surf, now) {
    var o = {}, pre = "b:" + fromRoom + "|" + surf + "|";
    for (var k in (fileObj || {})) {
        if (k.indexOf(pre) !== 0 || !isObj(fileObj[k])) continue;
        var e = {};
        for (var f in fileObj[k]) if (f !== "from") e[f] = fileObj[k][f];
        o[blockKey(toRoom, surf, k.slice(pre.length))] = e;
    }
    var sk = surfaceKey(fromRoom, surf);
    if (isObj(fileObj[sk])) o[surfaceKey(toRoom, surf)] = fileObj[sk];
    return o;
}

// ---- the grid: it fits each screen (snug or roomy) whatever its size and scale (the compositor's logical pixels),
// and is never cut off: a block past the edge is drawn pulled inside (its place in the file isn't changed).
// need (optional): the squares a room's layout takes ({cols, rows}, blocks.js extent). A screen a little too small for
// it (the handheld's 1280x800, hand-2: all six of Couch's blocks on one screen) takes that many squares, each a bit
// smaller, as long as a square stays at least NEED_MIN of the density's size; otherwise the layout reflows as before.
var NEED_MIN = 0.78;
// hand-2: on a handheld (by name, or a handheld-sized screen) the controller's hints sit along the top right, above the
// blocks: the grid starts under them
function handInset(w, h, handheld) { return handheld || (w <= 1300 && h <= 820) ? 56 : 0; }
function extent(blocks) {
    var c = 0, r = 0;
    for (var i = 0; i < (blocks || []).length; i++) {
        var b = blocks[i];
        if ((b.page || 0) !== 0 || b.float) continue;
        c = Math.max(c, b.x + b.w); r = Math.max(r, b.y + b.h);
    }
    return { cols: c, rows: r };
}
function fit(w, h, density, insets, need) {
    var ins = insets || {};
    var aw = Math.max(200, w - num(ins.left, 0) - num(ins.right, 0) - 2 * GAP);
    var ah = Math.max(160, h - num(ins.top, 0) - num(ins.bottom, 0) - 2 * GAP);
    var target = GRID[density === "roomy" ? "roomy" : "snug"];
    var cols = Math.max(4, Math.floor((aw + GAP) / (target + GAP)));
    var rows = Math.max(3, Math.floor((ah + GAP) / (target + GAP)));
    if (need && (need.cols > cols || need.rows > rows)) {
        var nc = Math.max(cols, need.cols || 0), nr = Math.max(rows, need.rows || 0);
        var small = Math.floor(Math.min((aw + GAP) / nc, (ah + GAP) / nr) - GAP);
        if (small >= Math.round(target * NEED_MIN)) {
            cols = Math.max(nc, Math.floor((aw + GAP) / (small + GAP)));
            rows = Math.max(nr, Math.floor((ah + GAP) / (small + GAP)));
        }
    }
    var cell = Math.floor(Math.min((aw + GAP) / cols, (ah + GAP) / rows) - GAP);
    var gw = cols * (cell + GAP) - GAP, gh = rows * (cell + GAP) - GAP;
    return { cols: cols, rows: rows, cell: cell, gap: GAP,
             x0: Math.round(num(ins.left, 0) + GAP + (aw - gw) / 2), y0: Math.round(num(ins.top, 0) + GAP + (ah - gh) / 2) };
}
// A block's place on the screen, in pixels (pulled inside the grid when the screen is smaller than where it was put).
function rect(b, g) {
    var w = Math.min(b.w, g.cols), h = Math.min(b.h, g.rows), ch = g.cellH || g.cell;   // (a whole-screen layout's squares aren't square)
    var x = Math.min(b.x, g.cols - w), y = Math.min(b.y, g.rows - h);
    return { x: g.x0 + x * (g.cell + g.gap), y: g.y0 + y * (ch + g.gap), w: w * (g.cell + g.gap) - g.gap, h: h * (ch + g.gap) - g.gap,
             cx: x, cy: y, cw: w, ch: h };
}
// A pixel point → the square under it.
function cellAt(px, py, g) {
    return { x: Math.max(0, Math.min(g.cols - 1, Math.floor((px - g.x0 + g.gap / 2) / (g.cell + g.gap)))),
             y: Math.max(0, Math.min(g.rows - 1, Math.floor((py - g.y0 + g.gap / 2) / ((g.cellH || g.cell) + g.gap)))) };
}

// ---- sizes
function sizeName(kind, w, h) {
    var t = info(kind);
    if (!t) return "";
    for (var i = 0; i < t.sizes.length; i++) if (t.sizes[i].w === w && t.sizes[i].h === h) return SIZE_WORDS[t.sizes[i].name];
    return "";
}
function sizeLabel(kind, w, h) { var n = sizeName(kind, w, h); return (n ? n + " " : "") + w + "×" + h; }
// The smallest it can be read at (its smallest own size).
function minSize(kind) {
    var t = info(kind) || info("kept"), mw = 99, mh = 99;
    if (t.min) return { w: t.min[0], h: t.min[1] };
    for (var i = 0; i < t.sizes.length; i++) { mw = Math.min(mw, t.sizes[i].w); mh = Math.min(mh, t.sizes[i].h); }
    return { w: mw, h: mh };
}
function tooSmall(kind, w, h) { var m = minSize(kind); return w < m.w || h < m.h; }
// A size being dragged → the block's own size nearest to it (anyAlt: any size, but never smaller than it can be read).
function snapSize(kind, w, h, anyAlt, g) {
    var m = minSize(kind), maxW = g ? g.cols : 99, maxH = g ? g.rows : 99;
    if (anyAlt) return { w: Math.max(m.w, Math.min(maxW, Math.round(w))), h: Math.max(m.h, Math.min(maxH, Math.round(h))) };
    var t = info(kind) || info("kept"), best = null, bd = 1e9;
    for (var i = 0; i < t.sizes.length; i++) {
        var s = t.sizes[i];
        if (s.w > maxW || s.h > maxH) continue;
        var d = Math.abs(s.w - w) + Math.abs(s.h - h);
        if (d < bd) { bd = d; best = s; }
    }
    return best ? { w: best.w, h: best.h } : { w: Math.min(maxW, m.w), h: Math.min(maxH, m.h) };
}
// LB / RB (Shift+arrows): the next smaller or bigger of its own sizes (by area, then width).
function sizeStep(kind, w, h, dir) {
    var t = info(kind) || info("kept");
    var l = t.sizes.slice().sort(function (a, b) { return a.w * a.h - b.w * b.h || b.w - a.w; });
    var i = -1;
    for (var k = 0; k < l.length; k++) if (l[k].w === w && l[k].h === h) i = k;
    if (i < 0) { var s = snapSize(kind, w, h); for (var j = 0; j < l.length; j++) if (l[j].w === s.w && l[j].h === s.h) i = j; }
    var n = Math.max(0, Math.min(l.length - 1, i + (dir < 0 ? -1 : 1)));
    return { w: l[n].w, h: l[n].h, name: SIZE_WORDS[l[n].name], last: n === i };
}

// ---- placement: nothing lands on top of another block (unless it floats); others make room
function overlaps(a, b) {
    return a.page === b.page && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}
function free(blocks, c, skipId) {
    for (var i = 0; i < blocks.length; i++) {
        var b = blocks[i];
        if (b.id === skipId || b.float) continue;
        if (overlaps(b, c)) return false;
    }
    return true;
}
// The first free place for a W×H block on PAGE (row by row), else on the next page with room: never on top of another.
function findSpot(blocks, w, h, cols, rows, page, pages) {
    var p0 = page || 0, last = Math.max(p0, (pages || 1) - 1) + 1;
    for (var p = p0; p <= last; p++)
        for (var y = 0; y + h <= rows; y++)
            for (var x = 0; x + w <= cols; x++)
                if (free(blocks, { page: p, x: x, y: y, w: w, h: h })) return { page: p, x: x, y: y, newPage: p > (pages || 1) - 1 };
    return { page: last + 1, x: 0, y: 0, newPage: true };
}
function clone(blocks) { return blocks.map(function (b) { var o = {}; for (var k in b) o[k] = b[k]; return o; }); }
// Block ID was put at its new place: every block it now covers slides out of the way (to the side first, then down,
// then wherever there's room), and so on until nothing overlaps. Returns { blocks, slid: [ids that moved] }.
function makeRoom(blocks, id, cols, rows) {
    var l = clone(blocks), slid = [];
    var me = null;
    for (var i = 0; i < l.length; i++) if (l[i].id === id) me = l[i];
    if (!me || me.float) return { blocks: l, slid: slid };
    var fixed = {};
    fixed[id] = true;
    for (var round = 0; round < 40; round++) {
        var moved = false;
        for (var j = 0; j < l.length; j++) {
            var b = l[j];
            if (fixed[b.id] || b.float) continue;
            var hit = null;
            for (var k = 0; k < l.length; k++) if (fixed[l[k].id] && !l[k].float && overlaps(l[k], b)) { hit = l[k]; break; }
            if (!hit) continue;
            var others = l.filter(function (o) { return o.id !== b.id; });
            var tries = [{ x: hit.x + hit.w, y: b.y }, { x: hit.x - b.w, y: b.y }, { x: b.x, y: hit.y + hit.h }, { x: b.x, y: hit.y - b.h }];
            var spot = null;
            for (var t = 0; t < tries.length && !spot; t++) {
                var c = { page: b.page, x: tries[t].x, y: tries[t].y, w: b.w, h: b.h };
                if (c.x >= 0 && c.y >= 0 && c.x + c.w <= cols && c.y + c.h <= rows && free(others, c)) spot = c;
            }
            if (!spot) { var f = findSpot(others, b.w, b.h, cols, rows, b.page, 1); spot = f; }
            b.x = spot.x; b.y = spot.y; b.page = spot.page;
            fixed[b.id] = true;
            if (slid.indexOf(b.id) < 0) slid.push(b.id);
            moved = true;
        }
        if (!moved) break;
    }
    return { blocks: l, slid: slid };
}
// Move block ID to (x, y) (clamped inside the grid) and let the others make room.
function moveTo(blocks, id, x, y, cols, rows, page) {
    var l = clone(blocks);
    for (var i = 0; i < l.length; i++) if (l[i].id === id) {
        var b = l[i];
        b.x = Math.max(0, Math.min(cols - Math.min(b.w, cols), Math.round(x)));
        b.y = Math.max(0, Math.min(rows - Math.min(b.h, rows), Math.round(y)));
        if (page !== undefined && page !== null) b.page = page;
    }
    return makeRoom(l, id, cols, rows);
}
function resize(blocks, id, w, h, cols, rows) {
    var l = clone(blocks);
    for (var i = 0; i < l.length; i++) if (l[i].id === id) {
        l[i].w = Math.max(1, Math.min(cols, w)); l[i].h = Math.max(1, Math.min(rows, h));
        l[i].x = Math.min(l[i].x, cols - l[i].w); l[i].y = Math.min(l[i].y, rows - l[i].h);
    }
    return makeRoom(l, id, cols, rows);
}
// An edge or a corner dragged (the owner, Dec 22: "They just dont work, when resizing stff"): block ID as it was when
// it was taken hold of, SIDE [-1 | 0 | 1, -1 | 0 | 1] the edges held, DW and DH how many squares the pointer has gone
// (right and down). The edge under the pointer follows it square by square, the one across from it never moves, a side
// alone never changes the other way's size, it's never smaller than it can be read at nor past the grid, and the
// others make room as it goes. Returns { blocks, slid, block, small }: small, it's as small as it gets.
function dragSize(blocks, id, side, dw, dh, cols, rows) {
    var b = null;
    for (var i = 0; i < blocks.length; i++) if (blocks[i].id === id) b = blocks[i];
    if (!b) return { blocks: blocks, slid: [], block: null, small: false };
    var m = minSize(b.kind), small = false;
    function one(at, len, dir, d, min, max) {
        if (!dir) return [at, len];
        min = Math.min(min, len);
        var want = Math.round(len + dir * d);
        if (want < min) small = true;
        var n = Math.max(min, Math.min(dir > 0 ? max - at : at + len, want));
        return [dir > 0 ? at : at + len - n, n];
    }
    var h = one(b.x, b.w, side[0], dw, m.w, cols), v = one(b.y, b.h, side[1], dh, m.h, rows);
    var l = clone(blocks), me = null;
    for (var j = 0; j < l.length; j++) if (l[j].id === id) { me = l[j]; me.x = h[0]; me.w = h[1]; me.y = v[0]; me.h = v[1]; }
    var r = makeRoom(l, id, cols, rows);
    for (var k = 0; k < r.blocks.length; k++) if (r.blocks[k].id === id) me = r.blocks[k];
    return { blocks: r.blocks, slid: r.slid, block: me, small: small };
}
// The block whose middle is under (x, y) (squares, not whole ones): letting go there makes a stack. Its middle third
// each way, so moving a block past another never makes one by accident.
function stackOn(blocks, page, x, y, skipId) {
    for (var i = 0; i < blocks.length; i++) {
        var b = blocks[i];
        if (b.id === skipId || (b.page || 0) !== page) continue;
        if (Math.abs(x - (b.x + b.w / 2)) < b.w / 6 && Math.abs(y - (b.y + b.h / 2)) < b.h / 6) return b;
    }
    return null;
}
// The lines a moving block lines up with (its neighbours' edges), for the pink line while you drag.
function alignLines(blocks, m) {
    var xs = [], ys = [];
    for (var i = 0; i < blocks.length; i++) {
        var b = blocks[i];
        if (b.id === m.id || b.page !== m.page) continue;
        [b.x, b.x + b.w].forEach(function (e) { if ((e === m.x || e === m.x + m.w) && xs.indexOf(e) < 0) xs.push(e); });
        [b.y, b.y + b.h].forEach(function (e) { if ((e === m.y || e === m.y + m.h) && ys.indexOf(e) < 0) ys.push(e); });
    }
    return { xs: xs, ys: ys };
}
// The free squares of a page (desk-03's "+ empty: drop a block or press here"): the biggest empty rectangle.
function biggestGap(blocks, cols, rows, page) {
    var best = null;
    var l = blocks.filter(function (b) { return b.page === (page || 0) && !b.float; });
    for (var y = 0; y < rows; y++) for (var x = 0; x < cols; x++)
        for (var h = 1; y + h <= rows; h++) for (var w = 1; x + w <= cols; w++) {
            var c = { page: page || 0, x: x, y: y, w: w, h: h };
            if (!free(l, c)) break;
            if (!best || w * h > best.w * best.h) best = c;
        }
    return best && best.w >= 2 && best.h >= 1 ? best : null;
}

// ---- smart stacks
// Drop block DROPPED onto block ONTO: one stack in ONTO's place, both inside it (a stack dropped on a block takes it in).
function makeStack(blocks, ontoId, droppedId, newId) {
    var onto = null, dropped = null;
    for (var i = 0; i < blocks.length; i++) { if (blocks[i].id === ontoId) onto = blocks[i]; if (blocks[i].id === droppedId) dropped = blocks[i]; }
    if (!onto || !dropped || onto === dropped) return null;
    function inner(b) { return b.kind === "stack" ? b.items : [{ kind: b.kind, cfg: b.cfg || {} }]; }
    var st = { id: onto.kind === "stack" ? onto.id : newId, kind: "stack", page: onto.page, x: onto.x, y: onto.y, w: onto.w, h: onto.h,
               float: false, items: inner(onto).concat(inner(dropped)), cfg: onto.kind === "stack" ? onto.cfg : { turns: true }, from: null };
    return blocks.filter(function (b) { return b.id !== ontoId && b.id !== droppedId; }).concat([st]);
}
// Which of a stack's blocks shows now (it takes turns by itself unless told to stop): music while it plays, the next
// event when it's near (within 90 min), the weather in the morning (5-11), else the one you swiped to (cfg.at).
function turn(items, ctx, cfg) {
    var c = ctx || {}, at = cfg && typeof cfg.at === "number" ? cfg.at : 0;
    if (!items || !items.length) return -1;
    if (cfg && cfg.turns === false) return Math.max(0, Math.min(items.length - 1, at));
    function find(k) { for (var i = 0; i < items.length; i++) if (items[i].kind === k) return i; return -1; }
    if (c.playing && find("media") >= 0) return find("media");
    if (typeof c.nextEventMin === "number" && c.nextEventMin >= 0 && c.nextEventMin <= 90 && find("calendar") >= 0) return find("calendar");
    if (typeof c.hour === "number" && c.hour >= 5 && c.hour < 11 && find("weather") >= 0) return find("weather");
    return Math.max(0, Math.min(items.length - 1, at));
}

// ---- undo / redo: kept until Done (every change while editing is one step; Done keeps the result)
function history() { return { past: [], future: [] }; }
function remember(h, before) {
    var p = h.past.concat([JSON.stringify(before)]);
    if (p.length > 100) p = p.slice(p.length - 100);
    return { past: p, future: [] };
}
function undo(h, now) {
    if (!h.past.length) return null;
    return { h: { past: h.past.slice(0, -1), future: [JSON.stringify(now)].concat(h.future) }, state: JSON.parse(h.past[h.past.length - 1]) };
}
function redo(h, now) {
    if (!h.future.length) return null;
    return { h: { past: h.past.concat([JSON.stringify(now)]), future: h.future.slice(1) }, state: JSON.parse(h.future[0]) };
}

// ---- the keys: controller, keyboard (desk-04's list). holding: a block is picked up. Returns what to do:
//   { act: "pick" | "drop" | "move" | "focus" | "size" | "options" | "gallery" | "undo" | "redo" | "done" | "putback" | "remove" | "", dx, dy, dir }
function keyAction(k, holding, mods) {
    var m = mods || {};
    var dirs = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] };
    if (dirs[k]) {
        if (m.shift) return { act: "size", dir: k === "right" || k === "down" ? 1 : -1 };
        return { act: holding ? "move" : "focus", dx: dirs[k][0], dy: dirs[k][1] };
    }
    switch (k) {
    case "a": case "enter": case "space": return { act: holding ? "drop" : "pick" };
    case "lb": return { act: "size", dir: -1 };
    case "rb": return { act: "size", dir: 1 };
    case "x": case "menu-key": return { act: "options" };
    case "y": return { act: "gallery" };
    case "view": return { act: "undo" };
    case "view-hold": return { act: "redo" };
    case "z": return m.ctrl ? { act: m.shift ? "redo" : "undo" } : { act: "" };
    case "y-key": return m.ctrl ? { act: "redo" } : { act: "" };
    case "delete": case "backspace": return { act: "remove" };
    case "b": case "escape": return { act: holding ? "putback" : "done" };
    }
    return { act: "" };
}
// D-pad without a block picked up: the next block that way (the nearest whose middle is in that direction).
function nearest(blocks, fromId, dx, dy) {
    var me = null;
    for (var i = 0; i < blocks.length; i++) if (blocks[i].id === fromId) me = blocks[i];
    if (!me) return blocks.length ? blocks[0].id : "";
    var mx = me.x + me.w / 2, my = me.y + me.h / 2, best = "", bd = 1e9;
    for (var j = 0; j < blocks.length; j++) {
        var b = blocks[j];
        if (b.id === fromId || b.page !== me.page) continue;
        var ox = b.x + b.w / 2 - mx, oy = b.y + b.h / 2 - my;
        var along = ox * dx + oy * dy, side = Math.abs(ox * dy) + Math.abs(oy * dx);
        if (along <= 0) continue;
        var d = along + 2 * side;
        if (d < bd) { bd = d; best = b.id; }
    }
    return best || fromId;
}

// ---- the gallery: search and kinds
// hand-3: the handheld's blocks sheet: fewer kinds (LB/RB through them) and its own Suggested, the couch's blocks
var HAND_KINDS = ["suggested", "games", "media", "info", "ai"];
var HAND_SUGGESTED = ["media", "friends", "remote", "stack", "battery", "timer"];
function handKinds() { return HAND_KINDS.map(function (id) { return KINDS.filter(function (k) { return k.id === id; })[0]; }).filter(function (k) { return !!k; }); }
function handGallery(kind, query) {
    if (!query && (!kind || kind === "suggested")) return HAND_SUGGESTED.map(info).filter(function (t) { return !!t; });
    return gallery(kind, query);
}
// the sizes a block has on a handheld's sheet: its bigger ones (3 squares wide or more, 2 tall or more: "bigger and fewer")
function handSizes(kind) { var t = info(kind); return t ? t.sizes.filter(function (s) { return s.w >= 3 && s.h >= 2; }) : []; }
// a card's line on the handheld's sheet (hand-3: Now playing "2 sizes", Smart stack "takes turns")
function handLine(t) {
    if (!t) return "";
    if (t.id === "media") return handSizes("media").length + " sizes";
    if (t.id === "stack") return "takes turns";
    return t.line;
}
function gallery(kind, query) {
    var q = (query || "").toLowerCase().trim();
    return CATALOG.filter(function (t) {
        if (t.hidden) return false;
        if (q) return (t.name + " " + t.line + " " + t.id).toLowerCase().indexOf(q) >= 0;
        if (!kind || kind === "suggested") return SUGGESTED.indexOf(t.id) >= 0 || t.kind === "suggested";
        return t.kind === kind;
    });
}
function newId(now, rnd) { return "k" + Math.floor(now || 0).toString(36) + Math.floor((rnd || 0.5) * 46656).toString(36); }

// ---- whole-screen layouts in the same editor (BlockEditor.qml's "screen" and "lock" surfaces): Build anything's desktop
// (ScreenLayout.qml, hearth-layout's screen.rs) and the lock screen (LockBlocks.qml, hearth-lockscreen). Their blocks are
// edited as this file's blocks, kind "scr:<block>", and each keeps its whole record (cfg.rec), so what the editor
// doesn't know about a block is kept exactly as it was.
// shows: [what it may show, in words]
var SCREEN_BLOCKS = [
    { b: "hero", t: "Hero tile", icon: "window", line: "your last game, big", size: [8, 5], shows: [["recent", "Your last game, with its art"]], own: { shows: "recent" } },
    { b: "tilerow", t: "Tile row", icon: "grid", line: "games or your apps", size: [16, 4], shows: [["recent", "Recent games"], ["games", "All your games"], ["", "Your apps and things"], ["words", "Your apps as words"], ["sticky", "A sticky note of them"]], own: { items: ["games", "store", "files", "browser", "music"] } },
    { b: "iconrow", t: "Icon row", icon: "dot", line: "your games as icons", size: [14, 3], shows: [["games", "Your games as icons"]], own: { shows: "games" } },
    { b: "tabs", t: "Tabs", icon: "list", line: "Games, Media, Desktop", size: [10, 1], shows: [["", "Games, Media, Desktop"]], own: { items: ["games", "music", "windows"] } },
    { b: "guide", t: "Guide menu", icon: "menu", line: "opens on Home", size: [6, 14], shows: [["", "Home, Quick settings, Friends… Power"]] },
    { b: "clock", t: "Clock", icon: "clock", line: "the time or the date", size: [5, 1], shows: [["", "The time"], ["date", "The date"], ["ring", "The time in a ring"]] },
    { b: "profile", t: "Profile", icon: "user", line: "your picture and name", size: [6, 1], shows: [["", "Your picture and name"]] },
    { b: "battery", t: "Battery", icon: "batt", line: "how much is left", size: [3, 1], shows: [["", "The battery"]] },
    { b: "bar", t: "Bar", icon: "desktops", line: "Start, windows, the clock", size: [24, 1], shows: [["", "A bar: Start, your windows, the clock"]], own: { items: ["menu", "windows"] } },
    { b: "dock", t: "Dock", icon: "home", line: "your dock's apps", size: [10, 2], shows: [["", "Your dock's apps"]] },
    { b: "media", t: "Media", icon: "headphones", line: "what's playing", size: [8, 2], shows: [["", "What's playing"]] },
    { b: "friends", t: "Friends", icon: "family", line: "family and friends", size: [6, 3], shows: [["", "Family and friends"]] },
    { b: "notes", t: "Notes", icon: "doc", line: "your words", size: [8, 6], shows: [["", "Your words"]], own: { title: "Notes", value: "☐ " } },
    { b: "weather", t: "Weather", icon: "sun", line: "where you are", size: [8, 1], shows: [["", "The weather where you are"]] },
    { b: "windows", t: "Windows", icon: "window", line: "your open windows", size: [8, 6], shows: [["", "Your open windows"]] },
    { b: "status", t: "Status corner", icon: "gear", line: "search, settings, time", size: [7, 1], shows: [["", "Search, settings, battery, time"]] },
    { b: "play", t: "Play", icon: "play", line: "the picked game", size: [14, 3], shows: [["", "The picked game, Play and ⋯"]] },
    { b: "activity", t: "Activity", icon: "clock", line: "what you did", size: [15, 3], shows: [["", "What you did"]] },
    { b: "widget", t: "Readout", icon: "cpu", line: "CPU, GPU, memory", size: [6, 4], shows: [["system", "CPU, GPU, memory, battery"]], own: { shows: "system" } },
    { b: "list", t: "List", icon: "list", line: "your games as words", size: [6, 5], shows: [["games", "Your games, as words"], ["recent", "Recent games, as words"]], own: { shows: "games" } },
    { b: "icons", t: "Desktop icons", icon: "grid", line: "My Hearth, Bin, Files", size: [6, 6], shows: [["", "My Hearth, Bin, Files, Games"]], own: { items: ["home", "bin", "files", "games"] } },
    { b: "text", t: "Words", icon: "edit", line: "your own words", size: [8, 1], shows: [["", "Your own words"]], own: { value: "Your words" } },
    { b: "picture", t: "Picture", icon: "image", line: "one of yours", size: [8, 6], shows: [["", "A picture of yours"], ["fire", "The fireside"]] },
    { b: "menu", t: "App menu", icon: "menu", line: "all your apps", size: [2, 2], shows: [["", "The app menu"]] },
    { b: "gamemode", t: "Game Mode", icon: "pad", line: "one press", size: [4, 1], shows: [["", "Game Mode, one press"]] },
    { b: "search", t: "Search", icon: "search", line: "find anything", size: [6, 1], shows: [["", "Search"]] },
    { b: "downloads", t: "Downloads", icon: "folder", line: "and updates", size: [4, 3], shows: [["", "Downloads and updates"]] }
];
// The lock screen's: only blocks that show things. The password block is always there and always last (on top).
var LOCK_BLOCKS = [
    { b: "clock", t: "Clock", icon: "clock", line: "the time", size: [8, 3] }, { b: "date", t: "Date", icon: "calendar", line: "today's date", size: [8, 1] },
    { b: "weather", t: "Weather", icon: "cloud", line: "and tonight", size: [5, 2], own: { tonight: true } }, { b: "media", t: "Media", icon: "headphones", line: "what's playing", size: [5, 2] },
    { b: "notifications", t: "Notifications", icon: "bell", line: "while you were away", size: [5, 3] }, { b: "downloads", t: "Downloads", icon: "folder", line: "how far they are", size: [6, 2] },
    { b: "battery", t: "Battery", icon: "batt", line: "this device and controllers", size: [6, 1] }, { b: "calendar", t: "Calendar", icon: "calendar", line: "today and what's next", size: [5, 3] },
    { b: "picture", t: "Picture", icon: "image", line: "one of yours", size: [6, 4] }, { b: "text", t: "Words", icon: "edit", line: "your own words", size: [8, 1], own: { value: "Back soon." } },
    { b: "friends", t: "Friends online", icon: "users", line: "who's on", size: [5, 3] }
];
function screenDef(b, lock) {
    var l = lock ? LOCK_BLOCKS.concat(SCREEN_BLOCKS) : SCREEN_BLOCKS.concat(LOCK_BLOCKS);
    for (var i = 0; i < l.length; i++) if (l[i].b === b) return l[i];
    return null;
}
function screenInfo(kind) {
    var b = kind.slice(4), d = screenDef(b, false), pw = b === "password";
    return { id: kind, name: pw ? "Password and fingerprint" : d ? d.t : b.indexOf("own:") === 0 ? "Made by your AI" : b, line: d ? d.line : "", icon: pw ? "lock" : d ? d.icon : "sparkle", kind: "", hidden: true,
             min: pw ? [5, 4] : [1, 1], sizes: [{ name: "", w: d ? d.size[0] : pw ? 7 : 6, h: d ? d.size[1] : pw ? 5 : 4 }] };
}
// The gallery of a whole-screen layout: what can be added, found by its words.
function screenGallery(lock, query) {
    var q = (query || "").toLowerCase().trim();
    return (lock ? LOCK_BLOCKS : SCREEN_BLOCKS).filter(function (d) { return !q || (d.t + " " + d.line + " " + d.b).toLowerCase().indexOf(q) >= 0; })
        .map(function (d) { return { id: "scr:" + d.b, name: d.t, line: d.line, icon: d.icon, kind: "", size: d.size }; });
}
// A new block's own record, as each layout has it when it's added.
function screenNew(b, lock) { var d = screenDef(b, lock), o = {}; if (d && d.own) for (var k in d.own) o[k] = JSON.parse(JSON.stringify(d.own[k])); return o; }
// A layout ({grid, background, look, blocks, …}) → { rest: everything but its blocks, blocks: this editor's blocks }.
// One that sits over another already (the guide, a small block over a big one) floats: it stays where it was put.
function fromScreen(scr) {
    var o = isObj(scr) ? scr : {}, rest = {}, seen = {};
    for (var k in o) if (k !== "blocks") rest[k] = JSON.parse(JSON.stringify(o[k]));
    if (!isObj(rest.grid)) rest.grid = { cols: 24, rows: 14 };
    var bl = (asList(o.blocks) || []).filter(isObj).map(function (b, i) {
        var id = str(b.id) || str(b.block) || "b" + i, n = 2, base = id;
        while (seen[id]) id = base + "-" + n++;
        seen[id] = true;
        return { id: id, kind: "scr:" + str(b.block), page: 0, x: Math.max(0, Math.round(num(b.x, 0))), y: Math.max(0, Math.round(num(b.y, 0))),
                 w: Math.max(1, Math.round(num(b.w, 1))), h: Math.max(1, Math.round(num(b.h, 1))), float: false, items: [], cfg: { rec: JSON.parse(JSON.stringify(b)) }, from: null };
    });
    bl.forEach(function (b) {
        if (b.kind === "scr:guide") { b.float = true; return; }
        if (b.kind !== "scr:password" && bl.some(function (c) { return c !== b && !c.float && overlaps(b, c) && (c.w * c.h > b.w * b.h || (c.w * c.h === b.w * b.h && bl.indexOf(c) < bl.indexOf(b))); })) b.float = true;
    });
    return { rest: rest, blocks: bl };
}
// And back: each block's own record with its place now; the password block last, always on top.
function toScreen(rest, blocks) {
    var o = {};
    for (var k in (rest || {})) o[k] = rest[k];
    var l = blocks.map(function (b) {
        var rec = {}, was = b.cfg && isObj(b.cfg.rec) ? b.cfg.rec : {};
        for (var f in was) rec[f] = was[f];
        rec.id = b.id; rec.block = b.kind.slice(4); rec.x = b.x; rec.y = b.y; rec.w = b.w; rec.h = b.h;
        return rec;
    });
    o.blocks = l.filter(function (b) { return b.block !== "password"; }).concat(l.filter(function (b) { return b.block === "password"; }));
    return o;
}
// The grid it's on: the layout's own columns and rows over the whole screen, with the margin it's drawn with.
function screenGrid(w, h, grid) {
    var m = Math.round(Math.min(w, h) * 0.035), c = Math.max(1, num(grid && grid.cols, 24)), r = Math.max(1, num(grid && grid.rows, 14));
    return { cols: c, rows: r, cell: (w - 2 * m) / c, cellH: (h - 2 * m) / r, gap: 0, x0: m, y0: m };
}
// Whether a change moved the password block out of the way of another: nothing may cover it, so that change isn't made.
function movesPassword(before, after, id) {
    var a = null, b = null;
    before.forEach(function (x) { if (x.kind === "scr:password") a = x; });
    after.forEach(function (x) { if (x.kind === "scr:password") b = x; });
    if (!a) return false;
    if (!b) return true;
    if (id === a.id) return false;
    return a.x !== b.x || a.y !== b.y || a.w !== b.w || a.h !== b.h || after.some(function (x) { return x !== b && x.id === id && overlaps(x, b); });
}

// ---- a ready-made first desktop for a room (only when Start from / a copy is asked for; never by itself)
var READY = {
    plasma: [["clock", 12, 0, 3, 2], ["thispc", 12, 2, 3, 2]],
    // the new Hearth look and the Android style: [kind, side (0 left, 1 right), place, w, h]
    rise: [["weather", 0, 0, 3, 3], ["clock", 0, 1, 3, 3], ["printer", 0, 2, 3, 2], ["calendar", 1, 0, 3, 2], ["media", 1, 1, 3, 4], ["pcs", 1, 2, 3, 2]],
    desk: [["clock", 0, 0, 4, 2], ["calendar", 0, 2, 4, 2], ["media", 0, 4, 4, 1], ["downloads", 0, 5, 4, 2], ["pcs", 12, 0, 4, 2], ["thispc", 12, 2, 4, 2], ["fixlist", 12, 4, 4, 2]],
    // Today (desk-07): the month with the next event, weather, a timer, now playing, Your PCs; 4 across
    today: [["calendar", 0, 0, 2, 4], ["weather", 2, 0, 2, 2], ["timer", 2, 2, 2, 2], ["media", 0, 4, 4, 1], ["pcs", 0, 5, 4, 2]],
    // Hearth Files' Home (desk-10), 8 across: Quick access, the drive, Recent, Downloads, New pictures
    files: [["quick", 0, 0, 5, 2], ["drive", 5, 0, 3, 2], ["recent", 0, 2, 8, 2], ["downloads", 0, 4, 4, 2], ["newpics", 4, 4, 4, 2]],
    couch: [["continue", 0, 0, 5, 4], ["clock", 5, 0, 4, 4], ["weather", 9, 0, 3, 2], ["friends", 9, 2, 3, 2], ["media", 0, 4, 6, 2], ["remote", 6, 4, 6, 2]]
};
function ready(name) {
    return (READY[name] || []).map(function (r, i) { return { id: name + i, kind: r[0], page: 0, x: r[1], y: r[2], w: r[3], h: r[4], float: false, items: [], cfg: {}, from: null }; });
}

// READY's blocks down the two sides of a screen COLS x ROWS squares: each side in order from the top, as many as fit
function sides(blocks, cols, rows) {
    var y = [0, 0], out = [];
    for (var i = 0; i < blocks.length; i++) {
        var b = blocks[i], s = b.x ? 1 : 0;
        if (y[s] + b.h > rows || cols < b.w * 2) continue;
        var o = {};
        for (var k in b) o[k] = b[k];
        o.x = s ? cols - b.w : 0; o.y = y[s]; y[s] += b.h;
        out.push(o);
    }
    return out;
}

// A smaller screen than the layout was made on (the handheld, 150 %): every block that still fits stays where it is;
// one that doesn't is drawn in the first free place, or on a page after the last (hand-2: "bigger and fewer"). Only
// how it's drawn on this screen: the file isn't changed, so the big screen keeps its layout. Never overlapping.
function fitLayout(blocks, cols, rows) {
    var out = [], placed = [];
    var l = blocks.slice().sort(function (a, b) { return a.page - b.page || a.y - b.y || a.x - b.x; });
    var lastPage = 0;
    for (var i = 0; i < l.length; i++) lastPage = Math.max(lastPage, l[i].page);
    for (var j = 0; j < l.length; j++) {
        var b = l[j], c = {};
        for (var k in b) c[k] = b[k];
        c.w = Math.min(b.w, cols); c.h = Math.min(b.h, rows);
        var fits = b.x + c.w <= cols && b.y + c.h <= rows && (b.float || free(placed, c));
        if (!fits) {
            var s = findSpot(placed, c.w, c.h, cols, rows, b.page, lastPage + 1);
            c.x = s.x; c.y = s.y; c.page = s.page; c.moved = true;
        }
        placed.push(c);
        out.push(c);
    }
    return out;
}

// "Add it as a block" (the app menu's right-click, desk-08): the block an app becomes. A photo viewer is a Photo frame,
// a music or video player Now playing, a file manager a folder, a calendar the Calendar, a game launcher Continue;
// anything else a tile of that app (App tiles with just it). { kind, cfg, name }.
function blockForApp(id, name, categories) {
    var s = (String(id || "") + " " + String(name || "")).toLowerCase(), c = String(categories || "").toLowerCase();
    var pick = function (kind, cfg) { return { kind: kind, cfg: cfg || {}, name: info(kind).name }; };
    if (/photo|image|picture|gallery|shotwell|gwenview|loupe/.test(s) || /photography|viewer/.test(c) && /graphics/.test(c)) return pick("photos", { app: id });
    if (/music|spotify|rhythmbox|elisa|audio|player|vlc|mpv|lollypop/.test(s) || /audio|music|player/.test(c)) return pick("media", { app: id });
    if (/files|nautilus|dolphin|thunar|nemo/.test(s) || /filemanager/.test(c)) return pick("folder", { app: id });
    if (/calendar/.test(s) || /calendar/.test(c)) return pick("calendar", {});
    if (/steam|games|lutris|heroic/.test(s)) return pick("continue", {});
    return { kind: "apps", cfg: { apps: [id] }, name: (name || "App") + " tile" };
}

// ---- blocks inside apps (desk-10)
// An app's page of blocks is the surface "app.<app id>.<page>" (Files' Home: app.hearth-files.home), every room's.
var FILES_HOME = "app.hearth-files.home";
// Files' Home gallery: its own blocks first (the board's order), then other apps', then Your AI.
var FILES_OWN = ["quick", "recent", "drive", "folder", "newpics", "tagged", "network", "bin", "downloads"];
function appGallery(app, tab) {
    if (tab === "own") return (app === "hearth-files" ? FILES_OWN : []).map(info).filter(function (b) { return !!b; });
    if (tab === "ai") return CATALOG.filter(function (b) { return b.kind === "ai" && !b.hidden; });
    return CATALOG.filter(function (b) { return !b.hidden && b.kind !== "ai" && b.app !== app && (app !== "hearth-files" || FILES_OWN.indexOf(b.id) < 0); });
}
// Where an app's blocks can go (the board: Desktop, Today, Game Mode, Other apps; the lock screen: counts only).
// go: the app's own choices ({ desktop: false, lock: "off" … }; missing = the board's), from blocks.json "go:<app>".
var GO_PLACES = [{ id: "desktop", t: "Desktop" }, { id: "today", t: "Today" }, { id: "gamemode", t: "Game Mode" }, { id: "apps", t: "Other apps" }];
function surfacePlace(surf) {
    surf = str(surf);
    if (surf === "desktop") return "desktop";
    if (surf === "today") return "today";
    if (surf === "lock") return "lock";
    if (surf.indexOf("gamemode.") === 0) return "gamemode";
    if (surf.indexOf("app.") === 0) return "apps";
    return surf;
}
// "yes" | "counts" (the lock screen: a number and its name, nothing private) | "no"
function canGo(kind, surf, go) {
    var t = info(kind);
    if (!t || !t.app) return "yes";
    var place = surfacePlace(surf), g = isObj(go) ? go : {};
    if (str(surf).indexOf("app." + t.app + ".") === 0) return "yes";   // its own app's pages, always
    if (place === "lock") return g.lock === "off" ? "no" : "counts";
    return g[place] === false ? "no" : "yes";
}
function goOf(parsedRaw, app) { var g = parsedRaw && parsedRaw["go:" + app]; return isObj(g) ? g : {}; }
// Something dragged out of an app onto the desktop (desk-10): which live block it becomes. what: { path, dir, uri }
function blockForDrop(what) {
    var p = str(what && what.path), u = str(what && what.uri);
    if (u.indexOf("hearthnet://") === 0 || u.indexOf("hearth-pc:") === 0) return { kind: "pcs", cfg: { pc: u } };
    if (/\.(m3u8?|pls|xspf)$/i.test(p)) return { kind: "media", cfg: { playlist: p } };
    if (/\.desktop$/i.test(p) && /steam|heroic|lutris|game/i.test(p)) return { kind: "continue", cfg: { game: p } };
    if (what && what.dir) return { kind: "folder", cfg: { folder: p } };
    return null;
}

// ---- Describe it in the editor (SayBox.qml, `hearth-layout say`): what there is, and its small changes put in place
var SAY_WORDS = { clock: ["clock", "time", "date"], weather: ["weather", "forecast"], calendar: ["calendar", "events", "schedule"], pcs: ["my pcs", "pcs", "devices"], thispc: ["this pc", "system monitor", "performance"],
    media: ["music", "media", "what's playing", "now playing"], folder: ["folder"], downloads: ["downloads"], photos: ["photos", "pictures", "photo frame", "picture"], timer: ["timer"], "continue": ["games", "my games", "recent games", "continue"],
    jump: ["jump back in", "recent"], printer: ["3d printer", "printer", "3d print"], fixlist: ["fix list", "to do list", "todo list", "to do", "list", "checklist"], note: ["note", "sticky note", "sticky", "notes"], friends: ["friends", "who's online"], remote: ["remote play"],
    battery: ["battery"], apps: ["apps", "app tiles", "my apps"], stack: ["stack", "smart stack"], news: ["news", "headlines"], web: ["web page", "website"], calc: ["calculator"], colour: ["color picker", "colour picker"],
    keys: ["caps lock", "keyboard indicator"], windowlist: ["window list", "open windows"], pager: ["rooms"], quick: ["quick access", "pinned folders"], drive: ["drive"], recent: ["recent files"], newpics: ["new pictures"], tagged: ["tagged files"], network: ["network places", "shares"], bin: ["bin", "trash", "recycle bin"] };
var SAY_PLACES = [{ id: "top left", words: ["top left", "upper left", "left top"] }, { id: "top right", words: ["top right", "upper right", "right top"] }, { id: "bottom left", words: ["bottom left", "lower left", "left bottom"] },
    { id: "bottom right", words: ["bottom right", "lower right", "right bottom"] }, { id: "top", words: ["top"] }, { id: "bottom", words: ["bottom"] }, { id: "left", words: ["left"] }, { id: "right", words: ["right"] }, { id: "middle", words: ["middle", "center", "centre"] }];
// where a block is, in the same words
function placeOf(b, cols, rows) {
    var cx = (b.x + b.w / 2) / cols, cy = (b.y + b.h / 2) / rows;
    var h = cx < 0.36 ? "left" : cx > 0.64 ? "right" : "", v = cy < 0.36 ? "top" : cy > 0.64 ? "bottom" : "";
    return v && h ? v + " " + h : v || h || "middle";
}
function spotFor(where, w, h, cols, rows) {
    var x = where.indexOf("left") >= 0 ? 0 : where.indexOf("right") >= 0 ? cols - w : Math.round((cols - w) / 2);
    var y = where.indexOf("top") >= 0 ? 0 : where.indexOf("bottom") >= 0 ? rows - h : Math.round((rows - h) / 2);
    return { x: Math.max(0, x), y: Math.max(0, y) };
}
function sayContext(what, blocks, page, cols, rows) {
    return { what: what, sizes: true, makes: true, places: SAY_PLACES, choices: [],
             kinds: CATALOG.filter(function (t) { return !t.hidden && t.id !== "own"; }).map(function (t) { return { id: t.id, name: t.name, words: SAY_WORDS[t.id] || [] }; }),
             blocks: onPage(blocks, page).filter(function (b) { return !!info(b.kind) && b.kind !== "own" && !info(b.kind).hidden; }).map(function (b) { return { id: b.id, kind: b.kind, name: info(b.kind).name, at: placeOf(b, cols, rows) }; }) };
}
// The changes put in place, one after the other, the others making room: { blocks, did: [words], picked }. A block that
// isn't there can't be moved or taken away, and says so; nothing else is touched.
function applySay(blocks, ops, page, pages, cols, rows, newId) {
    var l = clone(blocks), did = [], picked = "";
    function named(kind) { var t = info(kind); return t ? t.name : "Block"; }
    function here(kind) { var m = null; for (var i = 0; i < l.length; i++) if (l[i].kind === kind && l[i].page === page) m = l[i]; return m; }
    function sized(kind, word, now) {
        if (word === "bigger" || word === "smaller") {
            var s = sizeStep(kind, now.w, now.h, word === "bigger" ? 1 : -1);
            // already its biggest own size: a square more each way
            if (word === "bigger" && s.w * s.h <= now.w * now.h) s = { w: now.w + 1, h: now.h + 1 };
            return { w: Math.min(cols, s.w), h: Math.min(rows, s.h) };
        }
        var t = info(kind);
        for (var i = 0; i < t.sizes.length; i++) if (t.sizes[i].name === word) return { w: t.sizes[i].w, h: t.sizes[i].h };
        return null;
    }
    for (var n = 0; n < ops.length; n++) {
        var o = ops[n], t = info(o.block);
        if (!t || t.hidden) continue;
        var b = here(o.block);
        if (o.op === "remove") {
            if (!b) { did.push(named(o.block) + " isn't on this page"); continue; }
            l = l.filter(function (x) { return x.id !== b.id; });
            did.push(named(o.block) + " taken away");
            continue;
        }
        if (o.op === "add" && b && !o.where && !o.size) { did.push(named(o.block) + " is here already"); picked = b.id; continue; }
        if (!b) {
            var s = (o.size && sized(o.block, o.size, t.sizes[0])) || t.sizes[0];
            s = { w: Math.min(cols, s.w), h: Math.min(rows, s.h) };
            var at = findSpot(l, s.w, s.h, cols, rows, page, pages);
            if (o.where) { var p = spotFor(o.where, s.w, s.h, cols, rows); at = { page: page, x: p.x, y: p.y }; }
            b = { id: newId(), kind: o.block, page: at.page, x: at.x, y: at.y, w: s.w, h: s.h, float: false, items: [], cfg: {}, from: null };
            l = makeRoom(l.concat([b]), b.id, cols, rows).blocks;
            did.push(named(o.block) + " added");
            picked = b.id;
            continue;
        }
        picked = b.id;
        if (o.size) {
            var z = sized(o.block, o.size, b);
            if (z && (z.w !== b.w || z.h !== b.h)) { l = resize(l, b.id, z.w, z.h, cols, rows).blocks; did.push(named(o.block) + " is " + z.w + "×" + z.h + " now"); b = here(o.block) || b; }
            else did.push(named(o.block) + (o.size === "smaller" ? " is as small as it can be read at" : " is that size already"));
        }
        if (o.where) {
            var q = spotFor(o.where, b.w, b.h, cols, rows);
            l = moveTo(l, b.id, q.x, q.y, cols, rows, page).blocks;
            did.push(named(o.block) + " moved to the " + o.where);
        }
    }
    return { blocks: l, did: did, picked: picked };
}
