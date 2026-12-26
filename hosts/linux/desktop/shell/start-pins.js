// App folders in an app menu (the Windows 11 style's Start and GNOME's app grid; docs/mockups/whole-themes/*-3-yours):
// which pins are together in a folder, and what dragging one does. The pins stay a flat list (Activities.menuPins), so
// every other app menu still shows each of them; folders are kept beside it (Settings.startMenu.folders). No Qt here, so
// node can check it.
.pragma library

function foldersOf(v) {
    var out = [], seen = {}, had = {};
    (Array.isArray(v) ? v : []).forEach(function (f) {
        if (!f || typeof f !== "object" || typeof f.id !== "string" || seen[f.id]) return;
        var items = (Array.isArray(f.items) ? f.items : []).filter(function (x) { return typeof x === "string" && !had[x]; })
            .filter(function (x, i, a) { return a.indexOf(x) === i; });
        if (items.length < 2) return;                      // one app alone isn't a folder
        seen[f.id] = true;
        items.forEach(function (x) { had[x] = true; });
        out.push({ id: f.id, name: typeof f.name === "string" && f.name.trim() ? f.name.trim().slice(0, 40) : "Folder", items: items });
    });
    return out;
}
function folderOf(folders, id) { for (var i = 0; i < folders.length; i++) if (folders[i].items.indexOf(id) >= 0) return folders[i]; return null; }
// What's shown, in order: { key, app } or { key, folder: {id, name, items} }: a folder where its first app is; the apps
// of it that aren't in IDS (not pinned, or not installed) aren't in it.
function shown(ids, folders) {
    var out = [], done = {};
    ids.forEach(function (id) {
        var f = folderOf(folders, id);
        if (!f) { out.push({ key: id, app: id }); return; }
        if (done[f.id]) return;
        done[f.id] = true;
        var items = f.items.filter(function (x) { return ids.indexOf(x) >= 0; });
        if (items.length < 2) out.push({ key: items[0], app: items[0] });
        else out.push({ key: "folder:" + f.id, folder: { id: f.id, name: f.name, items: items } });
    });
    return out;
}
function idsOf(key, ids, folders) {
    if (key.indexOf("folder:") !== 0) return [key];
    var f = folders.filter(function (x) { return x.id === key.slice(7); })[0];
    return f ? f.items.filter(function (x) { return ids.indexOf(x) >= 0; }) : [];
}
// KEY dragged beside TO (before it, or after): the pins in their new order.
function move(ids, folders, key, to, after) {
    var mine = idsOf(key, ids, folders), at = idsOf(to, ids, folders);
    if (key === to || !mine.length || !at.length) return ids.slice();
    var rest = ids.filter(function (x) { return mine.indexOf(x) < 0; });
    // a folder shows where its first app is: before it is before that one, after it is right behind it
    var i = rest.indexOf(rest.filter(function (x) { return at.indexOf(x) >= 0; })[0]);
    rest.splice.apply(rest, [after ? i + 1 : i, 0].concat(mine));
    return rest;
}
// KEY dropped onto TO: a new folder of the two, or into the folder that's there. NEWID: a new folder's id.
function together(ids, folders, key, to, newId) {
    if (key === to || to.indexOf("folder:") !== 0 && key.indexOf("folder:") === 0) return foldersOf(folders);
    var mine = idsOf(key, ids, folders), l = without(folders, mine);
    if (to.indexOf("folder:") === 0) l.forEach(function (f) { if (f.id === to.slice(7)) f.items = f.items.concat(mine); });
    else { l = without(l, [to]); l.push({ id: newId, name: "Folder", items: [to].concat(mine) }); }
    return foldersOf(l);
}
function without(folders, list) {
    return foldersOf(folders).map(function (f) { return { id: f.id, name: f.name, items: f.items.filter(function (x) { return list.indexOf(x) < 0; }) }; });
}
function takeOut(folders, id) { return foldersOf(without(folders, [id])); }
function rename(folders, id, name) {
    return foldersOf(foldersOf(folders).map(function (f) { return f.id === id ? { id: f.id, name: name, items: f.items } : f; }));
}
// Where the pointer is on a cell, W wide: its middle puts them together, its sides put it beside.
function dropAt(x, w) { return x < w * 0.27 ? "before" : x > w * 0.73 ? "after" : "on"; }

// ---- the folders by the power button
var PLACES = [
    { id: "files", name: "Files", icon: "folder", dir: "" }, { id: "settings", name: "Settings", icon: "tune" },
    { id: "documents", name: "Documents", icon: "doc", dir: "/Documents" }, { id: "downloads", name: "Downloads", icon: "download", dir: "/Downloads" },
    { id: "pictures", name: "Pictures", icon: "image", dir: "/Pictures" }, { id: "music", name: "Music", icon: "music", dir: "/Music" },
    { id: "videos", name: "Videos", icon: "film", dir: "/Videos" }
];
function placesOf(v) {
    var on = Array.isArray(v) ? v : ["files", "settings"];
    return PLACES.filter(function (p) { return on.indexOf(p.id) >= 0; });
}
function togglePlace(v, id) {
    var on = placesOf(v).map(function (p) { return p.id; });
    return on.indexOf(id) >= 0 ? on.filter(function (x) { return x !== id; }) : on.concat([id]);
}
