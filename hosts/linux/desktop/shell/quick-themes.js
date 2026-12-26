// Quick settings in a whole theme (docs/mockups/whole-themes; QuickThemed.qml draws them): what each theme shows and
// where the arrows and the controller go. The controls and what they do are quick.js's and QuickAccess.qml's; a set you
// made with Edit is used in every theme, in that theme's shapes. Kept apart from Qt so the tests can run it with node.
.pragma library

// Changing them in place (each theme keeps its own list: Settings.themeQuick): one moved to where another is, one taken
// out, one put in at the end. At least one stays.
function moved(list, id, to) {
    var l = list.filter(function (x) { return x !== id; });
    if (l.length === list.length) return list.slice();
    l.splice(Math.max(0, Math.min(l.length, to)), 0, id);
    return l;
}
function without(list, id) { return list.length > 1 ? list.filter(function (x) { return x !== id; }) : list.slice(); }
function withOne(list, id) { return list.indexOf(id) >= 0 || list.length >= 16 ? list.slice() : list.concat([id]); }

// tiles: Hearth's set for the theme; cols: how many side by side; head, foot: the buttons above and below them.
var SETS = {
    windows11: { tiles: ["wifi", "bluetooth", "link", "performance", "night", "access"], cols: 3, head: [], sliders: ["brightness", "volume"], foot: ["edit", "settings"] },
    macos: { tiles: ["wifi", "bluetooth", "link", "quiet", "night"], cols: 2, head: [], sliders: ["brightness", "volume"], foot: ["edit", "settings"] },
    gnome: { tiles: ["wifi", "bluetooth", "performance", "night", "dark", "link"], cols: 2, head: ["capture", "settings", "lock", "power"], sliders: ["volume", "brightness"], foot: ["edit"] },
    plasma: { tiles: ["wifi", "bluetooth", "link", "clipboard", "night", "printers", "quiet", "keyboard"], cols: 4, head: ["edit", "settings"], sliders: ["volume", "brightness"], foot: [] }
};
// Buttons a theme has that aren't in quick.js's gallery.
var EXTRA = {
    access: { name: "Accessibility", icon: "access", page: "accessibility" },
    clipboard: { name: "Clipboard", icon: "clipboard", page: "" },
    printers: { name: "Printers", icon: "printer", page: "printers" }
};
function setOf(theme) { return SETS[theme] || SETS.windows11; }
// own: the ids of the set you made (null: none), without the sliders and what's playing, which have their own places
function tiles(theme, own) {
    var l = own ? own.filter(function (id) { return ["volume", "brightness", "media"].indexOf(id) < 0; }) : setOf(theme).tiles;
    return l.slice(0, 16);
}
// The rows the arrows walk: the Mac's first three tiles are one card down its left side, the others beside them.
function rows(theme, own, media, arranging) {
    var s = setOf(theme), t = tiles(theme, own), out = [];
    if (s.head.length) out.push(s.head.slice());
    var tileRows = [];
    if (theme === "macos") {
        var left = t.slice(0, 3), right = t.slice(3);
        for (var i = 0; i < Math.max(left.length, Math.ceil(right.length)); i++) {
            var r = [];
            if (left[i]) r.push(left[i]);
            if (right[i]) r.push(right[i]);
            tileRows.push(r);
        }
    } else for (var k = 0; k < t.length; k += s.cols) tileRows.push(t.slice(k, k + s.cols));
    var slides = s.sliders.map(function (x) { return [x]; });
    out = theme === "gnome" ? out.concat(slides, tileRows) : out.concat(tileRows, slides);
    if (media) out.push(["media"]);
    if (arranging) out.push(["addone", "edit"]); else if (s.foot.length) out.push(s.foot.slice());
    return out;
}
if (typeof module !== "undefined") module.exports = { moved: moved, without: without, withOne: withOne, SETS: SETS, EXTRA: EXTRA, tiles: tiles, rows: rows };
