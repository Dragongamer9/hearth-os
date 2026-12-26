.pragma library
// The new Hearth look ("rise") and the Android style ("android"): their colors and shapes (docs/mockups/checklists/
// mantel-rise.md, android-style.md). Kept apart from Qt so it can be checked without a screen (test_rise.py, node).
//   p   the main color, op what's written on it      pc  a raised piece           s  the glass, k a card on it
//   t   the second color, tc a piece in it           tx  text, dim quieter text
//   f1 f2 f3  (Hearth) the fire: bright, middle, deep, as in the logo. In the Android style all three are p.
// Four wallpapers come with both looks, and their colors are the ones drawn on the boards; for any other picture the
// colors are worked out from its main color (WallAccent.qml), and with your own accent from that.
var IDS = ["rise", "android"];
var WALLS = { "rise-dusk": "ember", "rise-morning": "lake", "rise-pines": "pine", "rise-heather": "heather",
              "cabin-ember": "ember", "cabin-lake": "lake", "cabin-pine": "pine", "cabin-heather": "heather", "hearth-dusk": "ember" };
var PALS = {
    rise: {
        ember: { f1: "#ffd166", p: "#ff8a3d", f3: "#e5483b", op: "#2a1206", pc: "#4a3226", s: "#241712", k: "#0d0806", t: "#ffd166", tc: "#5a3a1c", tx: "#f8efe6", dim: "#d3bfae" },
        lake: { f1: "#d4f4ff", p: "#5cb0ff", f3: "#3a5cf0", op: "#04162e", pc: "#253b58", s: "#111c2e", k: "#060b14", t: "#bfe6ff", tc: "#1f466c", tx: "#eef5ff", dim: "#b7c8df" },
        pine: { f1: "#eaffb0", p: "#5fd98a", f3: "#12967a", op: "#04200f", pc: "#24463a", s: "#10221c", k: "#050d0a", t: "#dcf7a0", tc: "#235640", tx: "#eefaf0", dim: "#b6d0c2" },
        heather: { f1: "#ffd2ee", p: "#e07ff5", f3: "#7b45ee", op: "#28063a", pc: "#4a2c60", s: "#21122f", k: "#0d0614", t: "#ffc4ea", tc: "#5a2f78", tx: "#fbf0ff", dim: "#d2bade" }
    },
    android: {
        ember: { p: "#ffb598", op: "#451405", pc: "#8a3c25", s: "#3a1c22", k: "#1c0b10", t: "#cfbcff", tc: "#54428f", tx: "#fff1ec", dim: "#e6c7be" },
        lake: { p: "#a9c7ff", op: "#0a2a5c", pc: "#1f4c96", s: "#16264a", k: "#081127", t: "#ffcf8f", tc: "#7a5318", tx: "#eef3ff", dim: "#bccbea" },
        pine: { p: "#a5dfb4", op: "#07361b", pc: "#22603a", s: "#15302a", k: "#071712", t: "#ffc6a0", tc: "#7c4425", tx: "#edfaf0", dim: "#b9d6c4" },
        heather: { p: "#f3b1ff", op: "#4a0c5a", pc: "#7c3590", s: "#33194a", k: "#170a26", t: "#a8e0ea", tc: "#1f5d69", tx: "#fdf0ff", dim: "#dcc0e6" }
    }
};

function valid(h) { return /^#[0-9a-fA-F]{6}$/.test(h || ""); }
function toHsl(hex) {
    var r = parseInt(hex.substr(1, 2), 16) / 255, g = parseInt(hex.substr(3, 2), 16) / 255, b = parseInt(hex.substr(5, 2), 16) / 255;
    var mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, d = mx - mn;
    if (d === 0) return [0, 0, l];
    var h = mx === r ? (g - b) / d + (g < b ? 6 : 0) : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h / 6, l > 0.5 ? d / (2 - mx - mn) : d / (mx + mn), l];
}
function fromHsl(h, s, l) {
    h = ((h % 1) + 1) % 1; s = Math.max(0, Math.min(1, s)); l = Math.max(0, Math.min(1, l));
    var q = l < 0.5 ? l * (1 + s) : l + s - l * s, p = 2 * l - q;
    function c(t) { t = ((t % 1) + 1) % 1; return t < 1 / 6 ? p + (q - p) * 6 * t : t < 0.5 ? q : t < 2 / 3 ? p + (q - p) * (2 / 3 - t) * 6 : p; }
    return "#" + [h + 1 / 3, h, h - 1 / 3].map(function (t) { return ("0" + Math.round(c(t) * 255).toString(16)).slice(-2); }).join("");
}
function luma(hex) {
    var v = [1, 3, 5].map(function (i) { var c = parseInt(hex.substr(i, 2), 16) / 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); });
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
}
function contrast(a, b) { var x = luma(a), y = luma(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }

// The colors from one color: the drawn palettes' own lightness, in its hue (a gray picture stays nearly gray)
function make(style, hex) {
    var c = toHsl(valid(hex) ? hex : "#ff8a3d"), h = c[0], k = Math.min(1, c[1] / 0.45);
    if (c[1] < 0.06) k = 0.12;
    var o;
    if (style === "android")
        o = { p: fromHsl(h, k, 0.8), op: fromHsl(h, 0.8 * k, 0.16), pc: fromHsl(h, 0.55 * k, 0.33), s: fromHsl(h, 0.38 * k, 0.17), k: fromHsl(h, 0.42 * k, 0.08),
              t: fromHsl(h + 0.68, k, 0.82), tc: fromHsl(h + 0.68, 0.4 * k, 0.38), tx: fromHsl(h, k, 0.965), dim: fromHsl(h, 0.42 * k, 0.82) };
    else
        o = { f1: fromHsl(h + 0.055, k, 0.76), p: fromHsl(h, k, 0.62), f3: fromHsl(h - 0.055, 0.78 * k, 0.55), op: fromHsl(h, 0.75 * k, 0.095), pc: fromHsl(h, 0.34 * k, 0.24),
              s: fromHsl(h, 0.36 * k, 0.11), k: fromHsl(h, 0.4 * k, 0.04), t: fromHsl(h + 0.055, k, 0.78), tc: fromHsl(h + 0.02, 0.5 * k, 0.24), tx: fromHsl(h, 0.6 * k, 0.95), dim: fromHsl(h, 0.3 * k, 0.76) };
    for (var l = toHsl(o.p)[2]; contrast(o.op, o.p) < 5 && l < 0.9;) { l += 0.02; o.p = fromHsl(h, k, l); }      // (purples and blues read dark)
    return o;
}
// Light mode: the same hue on paper; the main color dark enough to read as text on it
function lighten(style, o) {
    var h = toHsl(o.p)[0], sat = toHsl(o.p)[1], k = Math.min(1, sat);
    var r = { op: "#ffffff", s: fromHsl(h, 0.5 * k, 0.94), k: fromHsl(h, 0.55 * k, 0.985), pc: fromHsl(h, 0.6 * k, 0.86), tx: fromHsl(h, 0.45 * k, 0.12), dim: fromHsl(h, 0.2 * k, 0.33),
              t: fromHsl(toHsl(o.t)[0], 0.45 * k, 0.38), tc: fromHsl(toHsl(o.t)[0], 0.7 * k, 0.88) };
    var l = 0.46;
    do { r.p = fromHsl(h, 0.75 * k, l); l -= 0.02; } while (l > 0.1 && contrast(r.p, r.k) < 4.6);
    if (style !== "android") { r.f1 = fromHsl(h + 0.04, 0.8 * k, Math.min(0.6, l + 0.14)); r.f3 = fromHsl(h - 0.05, 0.75 * k, l); }
    return r;
}
// How the colors are mixed (Settings.riseMix): each turns the drawn set a little; words stay as readable (colors() checks)
var MIXES = [{ id: "", name: "Automatic" }, { id: "calm", name: "Calm" }, { id: "bold", name: "Expressive" }, { id: "true", name: "True to it" },
             { id: "fruit", name: "Fruit salad" }, { id: "rainbow", name: "Rainbow" }, { id: "one", name: "One color" }];
function remix(o, how) {
    if (!how || !MIXES.some(function (m) { return m.id === how; })) return o;
    function turn(hex, dh, ks) { var c = toHsl(hex); return fromHsl(c[0] + dh, c[1] * ks, c[2]); }
    var r = {}, i;
    for (i in o) r[i] = o[i];
    var calm = { calm: 0.45, bold: 1.35, "true": 1, fruit: 1.1, rainbow: 1, one: 1 }[how];
    if (how === "calm" || how === "bold") for (i in r) r[i] = turn(r[i], 0, i === "tx" || i === "dim" ? Math.min(1, calm) : calm);
    if (how === "true") { r.t = turn(r.p, 0.05, 1); r.tc = turn(r.pc, 0.05, 1); }
    if (how === "fruit") { r.p = turn(r.p, 0.12, 1.1); r.t = turn(o.p, -0.12, 1.1); r.tc = turn(o.pc, -0.12, 1.1); if (r.f1) { r.f1 = turn(o.f1, 0.12, 1); r.f3 = turn(o.p, -0.06, 1); } }
    if (how === "rainbow") { r.t = turn(o.p, 0.33, 1); r.tc = turn(o.pc, 0.33, 1.1); r.pc = turn(o.pc, -0.16, 1.1); if (r.f3) { r.f1 = turn(o.p, 0.14, 1); r.f3 = turn(o.p, -0.2, 1); } }
    if (how === "one") { var h = toHsl(o.p)[0]; for (i in r) { var c = toHsl(r[i]); r[i] = fromHsl(h, c[1], c[2]); } }
    for (var n = 0; contrast(r.op, r.p) < 4.6 && n < 20; n++) { var q = toHsl(r.p); r.p = fromHsl(q[0], q[1], q[2] + 0.02); }
    return r;
}
// What the bar can hold (Settings.riseBarHas; the clock's place never empties: without it, the day stays)
var PARTS = [{ id: "apps", name: "Apps", icon: "grid" }, { id: "clock", name: "Clock", icon: "clock" }, { id: "weather", name: "Weather", icon: "moon" }, { id: "music", name: "Music", icon: "music" },
             { id: "cpu", name: "CPU and memory", icon: "cpu" }, { id: "battery", name: "Battery", icon: "batt" }, { id: "capture", name: "Capture", icon: "cam" }];
var PARTS_FIRST = ["apps", "clock", "weather", "music", "battery"];
function parts(l) { return Array.isArray(l) && l.length ? PARTS.map(function (p) { return p.id; }).filter(function (id) { return l.indexOf(id) >= 0; }) : PARTS_FIRST.slice(); }
function full(o) { o.f1 = o.f1 || o.p; o.f2 = o.p; o.f3 = o.f3 || o.p; return o; }
// style: rise | android; wall: the wallpaper on show; found: that picture's main color once it's known; own: your accent
function colors(style, wall, found, own, light, how) {
    var st = style === "android" ? "android" : "rise", key = String(wall || "").indexOf("builtin:") === 0 ? WALLS[String(wall).slice(8)] : wall ? undefined : "ember";
    var o = valid(own) ? make(st, own) : key ? PALS[st][key] : make(st, valid(found) ? found : "#ff8a3d");
    o = remix(o, how);
    var c = {};
    for (var i in (light ? lighten(st, o) : o)) c[i] = (light ? lighten(st, o) : o)[i];
    return full(c);
}
// What the rest of Mantel and Hearth's apps draw with (palettes.json's names), from the same colors
function palette(c, light) {
    function mix(a, b, k) { return "#" + [1, 3, 5].map(function (i) { return ("0" + Math.round(parseInt(a.substr(i, 2), 16) * (1 - k) + parseInt(b.substr(i, 2), 16) * k).toString(16)).slice(-2); }).join(""); }
    return { bg: light ? c.s : c.k, bg2: light ? mix(c.s, c.k, 0.4) : mix(c.k, c.s, 0.5), panel: light ? c.k : c.s, panel2: light ? mix(c.s, c.pc, 0.2) : mix(c.s, c.pc, 0.42), panel3: light ? c.pc : c.pc,
             line: mix(c.s, light ? c.dim : c.tx, 0.16), text: c.tx, muted: c.dim, danger: light ? "#b3261e" : "#ff6b6b", ember: c.p, flame: c.f1 === c.p ? c.t : c.f1, ink: c.op, glass: 0.9 };
}

// ---- the bar and what it swells into: one outline. W the width, bar the bar's height, x0..x1 where the panel is, up how
// far it has risen above the bar (0: just the bar), in a box where the bar's top is at y. open: only the lit top line.
// corners: "" floating with round ends | "flat" from edge to edge | "hug" the same, its top corners curving up the screen's
// sides; round: how round the ends are (1 = all the way)
function outline(W, x, y, bar, x0, x1, up, r, open, corners, round) {
    if (corners === "flat" || corners === "hug") {
        var q = corners === "hug" ? Math.min(28, bar / 3) : 0, m = outline(W, 0, y, 0, x0, x1, up, r, true).replace(/^M\S+ \S+/, "").replace(/ L\S+ \S+$/, "");
        var line = "M0 " + (y - q) + (q ? " A" + q + " " + q + " 0 0 0 " + q + " " + y : "") + m + " L" + (W - q) + " " + y + (q ? " A" + q + " " + q + " 0 0 0 " + W + " " + (y - q) : "");
        return open ? line : line + " L" + W + " " + (y + bar) + " L0 " + (y + bar) + " Z";
    }
    var R = bar / 2 * (round === undefined ? 1 : Math.max(0.12, Math.min(1, round))), f = Math.min(36, up / 2), rr = Math.min(r, up / 2, (x1 - x0) / 2), n = function (v) { return Math.round(v * 100) / 100; };
    var mid = up < 1 ? "" : " L" + n(x0 - f) + " " + n(y) + " A" + n(f) + " " + n(f) + " 0 0 0 " + n(x0) + " " + n(y - f) + " L" + n(x0) + " " + n(y - up + rr)
        + " A" + n(rr) + " " + n(rr) + " 0 0 1 " + n(x0 + rr) + " " + n(y - up) + " L" + n(x1 - rr) + " " + n(y - up) + " A" + n(rr) + " " + n(rr) + " 0 0 1 " + n(x1) + " " + n(y - up + rr)
        + " L" + n(x1) + " " + n(y - f) + " A" + n(f) + " " + n(f) + " 0 0 0 " + n(x1 + f) + " " + n(y);
    var top = "M" + n(x + R) + " " + n(y) + mid + " L" + n(W - x - R) + " " + n(y);
    return open ? top : top + " A" + n(R) + " " + n(R) + " 0 0 1 " + n(W - x) + " " + n(y + R) + " L" + n(W - x) + " " + n(y + bar - R) + " A" + n(R) + " " + n(R) + " 0 0 1 " + n(W - x - R) + " " + n(y + bar)
        + " L" + n(x + R) + " " + n(y + bar) + " A" + n(R) + " " + n(R) + " 0 0 1 " + n(x) + " " + n(y + bar - R) + " L" + n(x) + " " + n(y + R) + " A" + n(R) + " " + n(R) + " 0 0 1 " + n(x + R) + " " + n(y) + " Z";
}
// The arch (the logo's own shape) and the scalloped shape, as outlines in a w x h box
function arch(w, h) {
    var r = w / 2, b = Math.min(w, h) * 0.2;
    return "M0 " + r + " A" + r + " " + r + " 0 0 1 " + w + " " + r + " L" + w + " " + (h - b) + " A" + b + " " + b + " 0 0 1 " + (w - b) + " " + h + " L" + b + " " + h + " A" + b + " " + b + " 0 0 1 0 " + (h - b) + " Z";
}
function scallop(w, h, n, a) {
    var p = [], N = 96;
    n = n || 9; a = a === undefined ? 0.07 : a;
    for (var i = 0; i < N; i++) { var t = i / N * 2 * Math.PI, r = 0.5 * (1 - a + a * Math.cos(n * t)); p.push((w * (0.5 + r * Math.sin(t))).toFixed(2) + " " + (h * (0.5 - r * Math.cos(t))).toFixed(2)); }
    return "M" + p.join(" L") + " Z";
}
// The flame, in a 168 x 254 box (the logo's own)
var FLAME = ["M84 0C126 54 168 94 168 164 168 218 130 254 84 254S0 218 0 164C0 126 18 98 40 76 38 108 50 130 70 138 60 90 64 44 84 0Z",
             "M86 116c22 30 42 54 42 84 0 26-18 44-42 44s-42-18-42-44c0-28 22-52 42-84Z", "M86 176c10 16 20 26 20 40a20 20 0 0 1-40 0c0-14 10-24 20-40Z"];
function flameSvg(c) {
    return "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 168 254" width="168" height="254" preserveAspectRatio="none"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' + c.f1
        + '"/><stop offset=".5" stop-color="' + c.p + '"/><stop offset="1" stop-color="' + c.f3 + '"/></linearGradient></defs><path d="' + FLAME[0] + '" fill="url(#g)"/><path d="' + FLAME[1] + '" fill="' + c.f1 + '"/><path d="' + FLAME[2] + '" fill="#ffffff" opacity=".75"/></svg>');
}

// ---- what makes the bar swell (your choice: Settings.swellOff has the ones you turned off)
var SWELLS = [{ id: "song", name: "A new song" }, { id: "volume", name: "Volume and brightness" }, { id: "timer", name: "A timer" },
              { id: "job", name: "A 3D print or a download" }, { id: "headphones", name: "Headphones connecting" }, { id: "charger", name: "The charger" }];
var STAY = { song: 4000, volume: 1500, headphones: 4000, charger: 4000 };        // ms; the others stay until they end
var RANK = ["volume", "headphones", "charger", "song", "timer", "job"];         // the first that's on is the one shown
function shown(live, off, quiet, volumeToo) {
    // quiet: a full-screen game or Do Not Disturb. The volume still answers its keys then, as every desktop's does.
    for (var i = 0; i < RANK.length; i++) { var id = RANK[i]; if (live[id] && (off || []).indexOf(id) < 0 && (!quiet || id === "volume" && volumeToo)) return id; }
    return "";
}
function clockLeft(ms) { var s = Math.max(0, Math.ceil(ms / 1000)), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60; return (h ? h + ":" + ("0" + m).slice(-2) : m) + ":" + ("0" + s % 60).slice(-2); }
function soon(sec) { var m = Math.round(sec / 60); return m < 1 ? "a minute" : m < 60 ? m + " minutes" : Math.floor(m / 60) + " h " + (m % 60 ? m % 60 + " min" : "").trim(); }
