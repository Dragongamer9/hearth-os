.pragma library
// Drawing on the screen (RiseDraw.qml): the strokes, kept apart from Qt so they can be checked without a screen (test_rise.py).
// A stroke: { t: "pen" | "arrow" | "box", c: "#rrggbb", w: width, pts: [x, y, x, y…] } (a box: its two corners)
var INKS = ["#ffb598", "#cfbcff", "#ffe08a", "#ffffff"];
var TOOLS = [{ id: "pen", name: "Pen", icon: "edit" }, { id: "arrow", name: "Arrow", icon: "arrow" }, { id: "box", name: "Box", icon: "square" }, { id: "spot", name: "Spotlight", icon: "spot" }, { id: "zoom", name: "Zoom", icon: "zoom" }, { id: "erase", name: "Eraser", icon: "eraser" }];

// A point added to a stroke: skipped when the hand has hardly moved, so a long line stays light
function add(s, x, y) {
    var n = s.pts.length;
    if (s.t === "box") { s.pts = [s.pts[0], s.pts[1], x, y]; return s; }
    if (n >= 2 && Math.abs(s.pts[n - 2] - x) + Math.abs(s.pts[n - 1] - y) < 3) return s;
    s.pts.push(x, y);
    return s;
}
function worth(s) { var p = s.pts; return s.t === "box" ? p.length === 4 && Math.abs(p[2] - p[0]) + Math.abs(p[3] - p[1]) > 8 : s.t === "pen" ? p.length >= 2 : p.length >= 4 && length(p) > 16; }
function length(p) { var l = 0; for (var i = 2; i < p.length; i += 2) l += Math.sqrt(Math.pow(p[i] - p[i - 2], 2) + Math.pow(p[i + 1] - p[i - 1], 2)); return l; }
// The way an arrow points at its end: from where the line was about 24 pixels before it
function head(p, size) {
    var n = p.length, x = p[n - 2], y = p[n - 1], i = n - 4;
    while (i > 0 && Math.abs(p[i] - x) + Math.abs(p[i + 1] - y) < 24) i -= 2;
    var a = Math.atan2(y - p[Math.max(0, i) + 1], x - p[Math.max(0, i)]);
    return [x - size * Math.cos(a - 0.6), y - size * Math.sin(a - 0.6), x, y, x - size * Math.cos(a + 0.6), y - size * Math.sin(a + 0.6)];
}
function dist(px, py, ax, ay, bx, by) {
    var dx = bx - ax, dy = by - ay, l = dx * dx + dy * dy, t = l ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / l)) : 0;
    return Math.sqrt(Math.pow(px - ax - t * dx, 2) + Math.pow(py - ay - t * dy, 2));
}
function hits(s, x, y, r) {
    var p = s.pts, d = r + s.w / 2;
    if (s.t === "box") p = [p[0], p[1], p[2], p[1], p[2], p[3], p[0], p[3], p[0], p[1]];
    if (p.length === 2) return dist(x, y, p[0], p[1], p[0], p[1]) <= d;
    for (var i = 2; i < p.length; i += 2) if (dist(x, y, p[i - 2], p[i - 1], p[i], p[i + 1]) <= d) return true;
    return false;
}
function erase(list, x, y, r) { return list.filter(function (s) { return !hits(s, x, y, r); }); }
function trace(g, p) {   // smooth: each pair of points joined at its middle
    g.beginPath(); g.moveTo(p[0], p[1]);
    if (p.length === 2) g.lineTo(p[0] + 0.1, p[1]);
    for (var i = 2; i < p.length - 2; i += 2) g.quadraticCurveTo(p[i], p[i + 1], (p[i] + p[i + 2]) / 2, (p[i + 1] + p[i + 3]) / 2);
    if (p.length > 2) g.lineTo(p[p.length - 2], p[p.length - 1]);
    g.stroke();
}
function paint(g, list) {
    g.lineCap = "round"; g.lineJoin = "round";
    list.forEach(function (s) {
        g.strokeStyle = s.c; g.lineWidth = s.w;
        var p = s.pts;
        if (s.t === "box") {
            if (p.length < 4) return;
            var x = Math.min(p[0], p[2]), y = Math.min(p[1], p[3]), w = Math.abs(p[2] - p[0]), h = Math.abs(p[3] - p[1]), r = Math.min(22, w / 2, h / 2);
            g.beginPath(); g.moveTo(x + r, y); g.arcTo(x + w, y, x + w, y + h, r); g.arcTo(x + w, y + h, x, y + h, r); g.arcTo(x, y + h, x, y, r); g.arcTo(x, y, x + w, y, r); g.closePath(); g.stroke();
            return;
        }
        trace(g, p);
        if (s.t === "arrow" && p.length >= 4) { var a = head(p, s.w * 3.6); g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(a[2], a[3]); g.lineTo(a[4], a[5]); g.stroke(); }
    });
}
