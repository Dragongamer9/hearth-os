pragma Singleton

// The main bar's own items and the extra panels (1.14; edited in BarDockEdit.qml). ~/.config/nimbus/bar.json:
//   "items": {start: [...], end: [...], hidden: [...]}   only once you move or hide something (widget-tools.js
//            barLayout fills in what's missing, so a newer Hearth's items land in their own place)
//   "p:<id>": {screen, edge, items, size, autoHide}     one key per extra panel, so changing one merges only it
//   "clockZones", "clockAlt", "clockHolidays"          the clock's panel: world clocks, another calendar, holidays
//                                                      (Settings › Date & time)
//   "s:<block id>"                                     a block's look and what it does (drag and drop board 2,
//                                                      block-look.js; one key per block), drawn by BlockLook.qml
//   "bar"                                              the main bar's own settings (board 2, widget-tools.js barLook)
// Written only when you change something (SettingsWriter: merged, atomic, .bak; a file that can't be read is put back
// from its .bak and nothing is saved over it). Game Mode is always in the main bar, last; the flame is never hidden.
import QtQuick
import Quickshell
import Quickshell.Io
import "widget-tools.js" as T

Singleton {
    id: bl
    readonly property string path: (Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")) + "/nimbus/bar.json"
    property var raw: ({})
    property bool loaded: false
    // false while bar.json can't be read (its last good copy is being put back): the bar and dock editor saves nothing then
    property bool readOk: true
    // the main bar's own settings, and its look key (a change builds the bar again: shell.qml)
    // The bar's own look: yours (bar.json's "bar") when you've set anything there, else the look's own (Theme.lookBar.own).
    readonly property bool ownBar: !!raw.bar && typeof raw.bar === "object" && Object.keys(raw.bar).length > 0
    readonly property var mainBar: T.barLook(ownBar ? raw.bar : Theme.lookBar.own)
    readonly property string mainKey: mainBar.edge + "/" + mainBar.layer + "/" + mainBar.orient + "/" + T.barSide(mainBar, "")
    function mainSide(fallback) { return T.barSide(mainBar, fallback); }
    // a block's look (sparse; BlockLook.qml normalizes it)
    function lookOf(id) { const v = raw["s:" + id]; return v && typeof v === "object" && !Array.isArray(v) ? v : null; }
    // The blocks and their order: yours once you move or hide one, else the look's own (Theme.lookBar.items), else Mantel's.
    readonly property var items: raw.items !== undefined ? raw.items : Theme.lookBar.items
    readonly property var layout: T.barLayout(items)
    readonly property var panels: {
        const out = [];
        for (const k in raw) if (k.startsWith("p:")) { const p = T.panelOf(k.slice(2), raw[k]); if (p) out.push(p); }
        return out.sort((a, b) => a.id < b.id ? -1 : 1);
    }
    readonly property var clockZones: Array.isArray(raw.clockZones) ? raw.clockZones.filter(z => typeof z === "string") : []
    readonly property string clockAlt: typeof raw.clockAlt === "string" ? raw.clockAlt : ""
    readonly property string clockHolidays: typeof raw.clockHolidays === "string" ? raw.clockHolidays : ""
    function setClock(k, v) { if (JSON.stringify(raw[k]) !== JSON.stringify(v)) { const o = {}; o[k] = v; put(o); } }
    function shown(id) { return layout.hidden.indexOf(id) < 0; }
    function zoneOf(id) { return ["start", "centre", "end"].find(z => layout[z].indexOf(id) >= 0) || "hidden"; }

    function move(id, dir, zone) { setItems(T.barMove(items, id, dir, zone)); }
    // ---- the bar and dock editor (desk-09, BarDockEdit.qml): while it's open the real bar's items can be picked,
    // dragged along it and taken out, and every change says what it was before, for Undo
    property bool editing: false
    property var editor: null              // BarDraft.qml, while the editor is open
    property string run: ""                // set while a change is one of a run (a slider dragged): one Undo for them all
    signal changedFrom(var before, string run)   // {key: its value before, or null}
    // where each panel is on its screen (ExtraPanels.qml says), for the editor's handles
    property var panelRects: ({})
    function notePanel(id, rect) {
        const o = Object.assign({}, panelRects);
        if (rect) o[id] = rect; else delete o[id];
        panelRects = o;
    }
    // how big an item is drawn on the real bar or a panel (Islands.qml and ExtraPanels.qml say which item it is)
    // by its id; a panel's as "<panel id>/<id>"
    property var slots: ({})
    function noteSlot(id, item) { slots[id] = item; }
    function forgetSlot(item) { for (const id in slots) if (slots[id] === item) delete slots[id]; }
    function sizeOf(id, from) { const s = slots[(from && from.kind === "panel" ? from.id + "/" : "") + id]; return s ? { w: Math.round(s.width), h: Math.round(s.height) } : { w: 0, h: 0 }; }
    function editRemove(id) { const it = T.barItem(id); if (it && !it.keep) move(id, 0, "hidden"); }
    function editAdd(id, zone, at) {
        const l = T.barLayout(items);
        for (const z of ["start", "centre", "end", "hidden"]) l[z] = l[z].filter(x => x !== id);
        const into = l[zone] || l.end;
        into.splice(at === undefined || at < 0 ? into.length : Math.min(at, into.length), 0, id);
        setItems(l);
    }
    // put beside another item of the bar (dragged along it)
    function editBeside(id, other, after) {
        const z = zoneOf(other);
        if (z === "hidden" || id === other) return;
        const l = T.barLayout(items);
        for (const k of ["start", "centre", "end", "hidden"]) l[k] = l[k].filter(x => x !== id);
        l[z].splice(l[z].indexOf(other) + (after ? 1 : 0), 0, id);
        setItems(l);
    }
    function setItems(l) {
        if (JSON.stringify(T.barLayout(l)) === JSON.stringify(layout)) return;
        put({ items: T.barLayout(l) });
    }
    function resetItems() { if (raw.items !== undefined) put({ items: null }); }

    function addPanel(screen, edge, items) {
        const id = Date.now().toString(36);
        const o = {}; o["p:" + id] = { screen: screen || "", edge: edge || "bottom", items: items || ["clock"], size: 44 };
        put(o);
        return id;
    }
    function setPanel(id, changes) {
        const cur = raw["p:" + id];
        if (!cur) return;
        const o = {}; o["p:" + id] = Object.assign({}, cur, changes);
        put(o);
    }
    function removePanel(id) { const o = {}; o["p:" + id] = null; put(o); }
    function put(o) {
        const r = Object.assign({}, raw), before = {};
        for (const k in o) before[k] = raw[k] === undefined ? null : raw[k];
        for (const k in o) { if (o[k] === null) delete r[k]; else r[k] = o[k]; }
        raw = r;
        writer.merge(o);
        changedFrom(before, run);
    }
    SettingsWriter { id: writer; path: bl.path; history: true }
    FileView {
        path: bl.path
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            let o = null;
            try { o = JSON.parse(text()); } catch (e) { o = null; }
            if (!o || typeof o !== "object" || Array.isArray(o)) {
                if (text().trim() !== "") { console.warn("bar: bar.json couldn't be read; putting back the last good copy (the bar stays as it is)"); bl.readOk = false; writer.repair(); }
                bl.loaded = true;
                return;
            }
            const r = Object.assign({}, o);
            for (const k in bl.raw) if (writer.owns(k)) r[k] = bl.raw[k];
            for (const k in r) if (writer.owns(k) && bl.raw[k] === undefined) delete r[k];
            bl.raw = r;
            bl.readOk = true;
            bl.loaded = true;
        }
        onLoadFailed: bl.loaded = true
    }
}
