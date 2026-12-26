// The Mac theme's menu bar (docs/mockups/whole-themes/mac-1-desktop): File, Edit, View, Go, Window and Help for any app,
// and for the desktop when no window is in front. An app that hands Hearth its own menus (FhGlobalMenu.qml) shows
// those instead, with Window and Help after them. Every row does something in any app: Edit types the shortcuts every
// app has, the rest are the window's own. No Qt here, so node can check it.
.pragma library

var GO = [["Home", ""], ["Documents", "/Documents"], ["Downloads", "/Downloads"], ["Pictures", "/Pictures"], ["Music", "/Music"], ["Videos", "/Videos"]];
var SEP = ["", "", "", "sep"];

// a terminal takes Ctrl+C as "stop": its own copy and paste are with Shift, and it has no undo or cut
function terminal(app) { return /(^|[.-])(foot|footclient|kitty|alacritty|konsole|ptyxis|xterm|wezterm|ghostty|terminal|console|hearth-terminal)$/i.test(String(app || "")); }

// own: the app's own menus ([[id, label], …]); front: is a window in front
function titles(own, front) {
    var w = [["window", "Window"], ["help", "Help"]];
    if (own && own.length) {
        var has = own.map(function (m) { return String(m[1]).toLowerCase(); });
        return own.concat(w.filter(function (m) { return has.indexOf(m[1].toLowerCase()) < 0; }));
    }
    return [["file", "File"], ["edit", "Edit"], ["view", "View"], ["go", "Go"]].filter(function (m) { return front || m[0] !== "edit"; }).concat(w);
}

// s: { front, app (its id), name, windows (its windows' titles, the front one first), max, full, home }
function rows(which, s) {
    var off = s.front ? "" : "off", t = terminal(s.app);
    switch (which) {
    case "file": return s.front
        ? [["New window", "", "new"], SEP, ["Close window", "Alt+F4", "close"]].concat(s.windows.length > 1 ? [["Close all " + s.windows.length + " windows", "", "closeall", "red"]] : [])
        : [["New Files window", "", "go:"], ["Find…", "Super+Space", "find"]];
    case "edit": return t
        ? [["Copy", "Ctrl+Shift+C", "type:ctrl shift c"], ["Paste", "Ctrl+Shift+V", "type:ctrl shift v"]]
        : [["Undo", "Ctrl+Z", "type:ctrl z"], ["Redo", "Ctrl+Shift+Z", "type:ctrl shift z"], SEP, ["Cut", "Ctrl+X", "type:ctrl x"], ["Copy", "Ctrl+C", "type:ctrl c"],
           ["Paste", "Ctrl+V", "type:ctrl v"], ["Select all", "Ctrl+A", "type:ctrl a"]];
    case "view": return s.front ? [[s.full ? "Leave full screen" : "Full screen", "F11", "fullscreen"], SEP, ["Show all windows", "", "overview"], ["Show the desktop", "", "desktop"]]
        : [["Show all windows", "", "overview"], SEP, ["Edit widgets…", "", "widgets"], ["Change the wallpaper…", "", "page:appearance"]];
    case "go": return GO.map(function (g) { return [g[0], "", "go:" + g[1]]; });
    case "window": return [["Minimize", "", "minimize", off], [s.max ? "Put it back" : "Zoom", "", "maximize", off], ["Snap layouts…", "Super+Z", "snap", off]]
        .concat(s.windows.length ? [SEP] : []).concat(s.windows.map(function (w, i) { return [String(w || s.name || "Window").slice(0, 60), "", "win:" + i]; }))
        .concat([SEP, ["Take a screenshot", "", "screenshot"]]);
    case "help": return [["Search every command", "Alt+Space", "search"], ["Keyboard shortcuts", "", "shortcuts"]].concat(s.front ? [["Send logs", "", "logs"]] : []);
    }
    return [];
}
// "type:ctrl shift z" as wtype's arguments
function keys(a) {
    var p = String(a).replace(/^type:/, "").split(" "), k = p.pop(), out = [];
    p.forEach(function (m) { out.push("-M", m); });
    out.push("-k", k);
    p.slice().reverse().forEach(function (m) { out.push("-m", m); });
    return out;
}
