// Each whole theme's app icons (docs/mockups/whole-themes/*-1-desktop): one color and one simple picture per app, on a
// tile drawn the way that desktop draws them: Mac style a rounded gradient tile, Windows 11 style a see-through
// edged one, GNOME a flat one with a lip and a dark picture, KDE Plasma a small square one. Hearth's own drawings (the pictures are
// icon-data.js), never copies of anyone's icons. An app with an icon of its own (Firefox, Steam) keeps it.
.pragma library

var COLORS = { orange: "#f2a441", blue: "#4f9ff0", violet: "#9a7bf0", red: "#ee6a7c", slate: "#9aa7b4", yellow: "#e8c34a", teal: "#45c2aa",
               ember: "#f07a3a", indigo: "#7c8cf5", sky: "#5bb5e0", coral: "#e98a5c", green: "#7ac065", stone: "#b8aea6" };
// pictures that aren't in icon-data.js, on the same 24 grid
var EXTRA = {
    cube: '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>',
    prompt: '<path d="M5 7l5 5-5 5"/><path d="M12.5 17H19"/>',
    sums: '<rect x="5" y="3" width="14" height="18" rx="2.5"/><path d="M8.5 7.5h7M8.5 12h.01M12 12h.01M15.5 12h.01M8.5 16h.01M12 16h.01M15.5 16h.01"/>',
    smile: '<circle cx="12" cy="12" r="8.5"/><path d="M8.5 14c1.8 2.4 5.2 2.4 7 0M9.2 9.5h.01M14.8 9.5h.01"/>',
    letter: '<path d="M6 19L12 5l6 14M8.2 14h7.6"/>',
    table: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M3.5 10h17M3.5 14.5h17M9.5 5v14"/>',
    screen: '<rect x="3" y="5" width="18" height="12" rx="2"/><path d="M10 9l4 2-4 2zM9 21h6"/>',
    pulse: '<path d="M3 12h4l2.5-6 5 12 2.5-6h4"/>'
};
// app icon name: [picture, color]
var APPS = {
    "hearth-files": ["folder", "orange"], "hearth-browser": ["globe", "blue"], "hearth-gamestore": ["pad", "violet"], "hearth-apps": ["store", "red"], "hearth-store": ["store", "red"],
    "hearth-settings": ["tune", "slate"], "hearth-notes": ["doc", "yellow"], "hearth-player": ["music", "teal"], "hearth-listen": ["headphones", "teal"], "hearth-beat-maker": ["music", "violet"],
    "hearth-forge": ["cube", "ember"], "hearth-3d": ["cube", "sky"], "hearth-helper": ["chat", "indigo"], "hearth-get-claude": ["sparkle", "ember"], "hearth-claude-get": ["sparkle", "ember"],
    "hearth-photos": ["image", "sky"], "hearth-imagine": ["sparkle", "violet"], "hearth-paint": ["palette", "coral"], "hearth-weather": ["sun", "coral"], "hearth-printers": ["printer", "green"],
    "hearth-calculator": ["sums", "slate"], "hearth-calendar": ["calendar", "red"], "hearth-clock": ["clock", "indigo"], "hearth-contacts": ["user", "teal"], "hearth-camera": ["cam", "slate"],
    "hearth-capture": ["cam", "violet"], "hearth-recorder": ["mic", "red"], "hearth-documents": ["doc", "blue"], "hearth-reader": ["books", "coral"], "hearth-write": ["edit", "blue"],
    "hearth-sheets": ["table", "green"], "hearth-slides": ["screen", "orange"], "hearth-text": ["edit", "slate"], "hearth-fonts": ["letter", "indigo"], "hearth-emoji": ["smile", "yellow"],
    "hearth-theater": ["film", "red"], "hearth-maps": ["pin", "green"], "hearth-mods": ["wrench", "violet"], "hearth-saves": ["sync", "teal"], "hearth-passwords": ["key", "yellow"],
    "hearth-terminal": ["prompt", "slate"], "hearth-tasks": ["pulse", "teal"], "hearth-task-manager": ["pulse", "teal"], "hearth-resmon": ["speed", "sky"], "hearth-reliability": ["shield", "green"],
    "hearth-restore": ["restart", "blue"], "hearth-disks": ["drive", "slate"], "hearth-disk-usage": ["drive", "orange"], "hearth-cleanup": ["trash", "green"], "hearth-logs": ["list", "stone"],
    "hearth-system-info": ["info", "blue"], "hearth-benchmark": ["speed", "ember"], "hearth-controller-lab": ["pad", "slate"], "hearth-remap": ["pad", "teal"], "hearth-mouse": ["mouse", "slate"],
    "hearth-retro": ["pad", "red"], "hearth-retro-to-steam": ["steam", "indigo"], "hearth-game-fixer": ["wrench", "ember"], "hearth-overlay": ["speed", "violet"], "hearth-proton-manager": ["flask", "violet"],
    "hearth-bottles": ["flask", "red"], "hearth-winapps": ["window", "sky"], "hearth-debbox": ["box", "red"], "hearth-installer": ["download", "green"], "hearth-install": ["download", "green"],
    "hearth-connect": ["phone", "green"], "hearth-nearby": ["share", "sky"], "hearth-share": ["share", "teal"], "hearth-network": ["wifi", "blue"], "hearth-cloud": ["cloud", "sky"], "hearth-home": ["home", "coral"],
    "hearth-lights": ["bulb", "yellow"], "hearth-memory": ["cpu", "indigo"], "hearth-cooler-screen": ["snow", "sky"], "hearth-shield": ["shield", "blue"], "hearth-pc-remote-play": ["tv", "indigo"],
    "hearth-studio": ["grid", "ember"], "hearth-trivet": ["server", "stone"], "hearth-accessibility": ["access", "blue"], "hearth-welcome": ["star", "yellow"],
    // the names every Linux app menu uses for the same things
    "system-file-manager": ["folder", "orange"], "web-browser": ["globe", "blue"], "applications-internet": ["globe", "blue"], "applications-games": ["pad", "violet"], "system-software-install": ["store", "red"],
    "preferences-system": ["tune", "slate"], "accessories-text-editor": ["doc", "yellow"], "multimedia-audio-player": ["music", "teal"], "applications-graphics": ["cube", "ember"], "image-x-generic": ["image", "sky"],
    "x-office-calendar": ["calendar", "red"], "mail-unread": ["chat", "indigo"], "drive-harddisk": ["drive", "slate"], "utilities-terminal": ["prompt", "slate"], "accessories-calculator": ["sums", "slate"],
    "folder-download": ["download", "slate"], "user-trash": ["trash", "stone"], "user-trash-full": ["trash", "stone"], "input-keyboard": ["kbd", "slate"], "preferences-remote-desktop": ["display", "indigo"]
};
var STYLE = { macos: "gradient", windows11: "edged", gnome: "lip", plasma: "square" };

function mix(a, b, k) {
    function p(h, i) { return parseInt(h.substr(i, 2), 16); }
    return "#" + [1, 3, 5].map(function (i) { return ("0" + Math.round(p(a, i) + (p(b, i) - p(a, i)) * k).toString(16)).slice(-2); }).join("");
}
// The Android style: every app one picture on a round tile, in the wallpaper's own two colors (rise.js); an app Hearth has no
// picture for keeps its own icon
function plain(icon, c, icons) {
    var a = APPS[icon];
    if (!a) return "";
    return "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="96" height="96"><circle cx="24" cy="24" r="24" fill="' + c.pc
        + '"/><g transform="translate(12 12)" fill="none" stroke="' + c.tx + '" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">' + glyph(a[0], icons).replace(/\{c\}/g, c.tx) + "</g></svg>");
}
function glyph(name, icons) {
    if (EXTRA[name]) return EXTRA[name];
    var s = icons[name] || icons.box || "";
    return s.replace(/^[\s\S]*?<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
}
// the picture of ICON in THEME, as an SVG; "" when that theme or that icon has none
function svg(icon, theme, light, icons) {
    var a = APPS[icon], kind = STYLE[theme];
    if (!a || !kind) return "";
    var c = COLORS[a[1]], ink = "#ffffff", tile = "", k = 1.15;   // the picture's size: 24 grid units on a 48 tile
    if (kind === "gradient") {
        tile = '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' + mix(c, "#ffffff", 0.28) + '"/><stop offset="1" stop-color="' + mix(c, "#000000", 0.08) + '"/></linearGradient></defs>'
            + '<rect x="1" y="1.6" width="46" height="46" rx="11.5" fill="#000000" opacity="0.14"/><rect x="1" y="1" width="46" height="45.5" rx="11.5" fill="url(#g)"/>'
            + '<rect x="1.5" y="1.5" width="45" height="44.5" rx="11" fill="none" stroke="#ffffff" stroke-opacity="0.22"/>';
    } else if (kind === "edged") {
        ink = light ? mix(c, "#000000", 0.36) : mix(c, "#ffffff", 0.26);
        tile = '<rect x="2" y="2" width="44" height="44" rx="6" fill="' + mix(c, light ? "#ffffff" : "#17141f", light ? 0.72 : 0.62) + '"/>'
            + '<rect x="2.9" y="2.9" width="42.2" height="42.2" rx="5.2" fill="none" stroke="' + mix(c, light ? "#ffffff" : "#17141f", light ? 0.05 : 0.12) + '" stroke-width="1.8"/>';
    } else if (kind === "lip") {
        ink = "#1f1b24";
        tile = '<rect x="1" y="3" width="46" height="44" rx="9" fill="' + mix(c, "#000000", 0.26) + '"/><rect x="1" y="1" width="46" height="43" rx="9" fill="' + c + '"/>';
    } else {
        tile = '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' + mix(c, "#ffffff", 0.12) + '"/><stop offset="1" stop-color="' + mix(c, "#000000", 0.05) + '"/></linearGradient></defs>'
            + '<rect x="2" y="3" width="44" height="44" rx="4.5" fill="#000000" opacity="0.2"/><rect x="2" y="2" width="44" height="44" rx="4.5" fill="url(#g)"/>';
    }
    var at = 24 - 12 * k, up = kind === "lip" ? 1.5 : 0;
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="96" height="96">' + tile
        + '<g transform="translate(' + at + ' ' + (at - up) + ') scale(' + k + ')" fill="none" stroke="' + ink + '" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'
        + glyph(a[0], icons).replace(/\{c\}/g, ink) + '</g></svg>';
}
function url(icon, theme, light, icons) { var s = svg(icon, theme, light, icons); return s ? "data:image/svg+xml;utf8," + encodeURIComponent(s) : ""; }
