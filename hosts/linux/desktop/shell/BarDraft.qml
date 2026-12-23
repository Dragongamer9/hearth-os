// The bar and dock editor's items and panels (BarDockEdit.qml › Items and panels; the looks from drag and drop board 2,
// docs/mockups/checklists/drag-drop.md): which item, bar or panel is picked and every change to it. Each change is put
// in place at once through BarLayout (merged, atomic, a .bak; nothing is written over a bar.json that couldn't be read)
// and BarDockEdit's Undo and Redo take it back. The rules are desktop-edit.js's (test_desktop_edit.py); looks are kept
// in bar.json "s:<item id>" (block-look.js) and drawn on the real bar and panels by BlockLook.qml.
import QtQuick
import Quickshell
import "desktop-edit.js" as E
import "widget-tools.js" as T
import "widget-layout.js" as L
import "block-look.js" as BL
import "blocks.js" as BJ

Item {
    id: ed
    property real sw: 1920                // the screen the editor is on
    property real sh: 1080
    property string scrName: ""
    property var screen: null
    property var setSetting: (k, v) => {}  // BarDockEdit's setS: a setting changed with Undo
    signal picking()                       // something was picked: show it

    // ---- what there is (bar.json as it is now), in desktop-edit.js's shape
    readonly property var draft: {
        const panels = {}, own = {}, looks = {}, raw = BarLayout.raw;
        const rec = v => !!v && typeof v === "object" && !Array.isArray(v);
        for (const k in raw) {
            if (!rec(raw[k])) continue;
            if (k.startsWith("p:")) panels[k.slice(2)] = raw[k];
            else if (k.startsWith("b:")) own[k.slice(2)] = raw[k];
            else if (k.startsWith("s:")) looks[k.slice(2)] = raw[k];
        }
        return { main: T.barLayout(BarLayout.items), panels: panels, widgets: {}, own: own, looks: looks,
                 // the main bar's own settings: yours, else the look's (Liquid Glass: as long as its items, round), so
                 // changing one of them keeps the rest of the look's
                 bar: BarLayout.ownBar ? raw.bar : rec(Theme.lookBar.own) ? Theme.lookBar.own : {} };
    }
    property string picked: ""             // "main" | "p:<panel id>" | "b:<item id>"
    property var blk: null                 // the item picked: {id, from}
    property string tab: "look"            // look | shows | does | place | when | motion
    property var lookClip: null            // Copy its look
    property string popup: ""              // "icon" | "font" | "colour:<key>" | "saveas"
    property string note: ""
    readonly property var cur: BL.normalize(blk ? draft.looks[blk.id] : null)
    readonly property string curBase: blk ? T.baseId(blk.id) : ""
    Component.onCompleted: E.use(T)

    // One change, put in place. run: a run of changes to one setting (a slider dragged, a number typed) is one Undo.
    function change(d, run) {
        if (!d) return false;
        const c = E.changes(draft, d);
        const plan = BL.keepPlan(BarLayout.readOk, c.bar);
        if (!plan.write) { if (!BarLayout.readOk) SettingsNav.toast(plan.why); return false; }
        BarLayout.run = run || "";
        BarLayout.put(c.bar);
        BarLayout.run = "";
        return true;
    }
    function copyD() { return JSON.parse(JSON.stringify(draft)); }
    function say(t) { note = t; noteOff.restart(); }
    Timer { id: noteOff; interval: 3200; onTriggered: ed.note = "" }
    // what was picked is gone (taken out, Undo, another program): nothing is picked
    onDraftChanged: {
        // (the same item can be in the bar and in a panel: the one picked stays the one picked)
        if (blk) { if (!isAt(blk.id, blk.from)) { const f = E.whereIs(draft, blk.id); if (f) blk = Object.assign({}, blk, { from: f }); else unpick(); } }
        else if (picked.startsWith("p:") && !draft.panels[picked.slice(2)]) unpick();
    }
    function isAt(id, from) { return !!from && (from.kind === "main" ? draft.main[from.zone] || [] : from.kind === "panel" && draft.panels[from.id] ? draft.panels[from.id].items || [] : []).indexOf(id) >= 0; }
    function unpick() { picked = ""; blk = null; popup = ""; }

    // ---- names and icons
    function nameOf(id) {
        if (E.isOwn(id)) { const o = draft.own[id.slice(4)]; return o ? (o.label || (o.kind === "spacer" ? "Spacer" : "Your block")) : "Your block"; }
        const wt = E.widgetType(id);
        if (wt) { const i = L.info(wt); return i ? i.name : wt; }
        const b = T.barItem(id) || T.panelItem(id);
        return b ? b.name.replace(/ \(.*\)$/, "") : id;
    }
    function iconOf(id) {
        if (E.isOwn(id)) { const o = draft.own[id.slice(4)]; return o && o.icon ? o.icon : "dot"; }
        const wt = E.widgetType(id);
        if (wt) { const i = L.info(wt); return i ? i.icon : "dot"; }
        const b = T.barItem(id) || T.panelItem(id);
        return b ? b.icon : "dot";
    }
    // everything a bar or a panel can hold that isn't one of the sheet's own things, and what you made
    readonly property var lib: E.library(T.BAR_ITEMS, T.PANEL_ITEMS, L.CATALOG, draft.own)
    function canGo(id, where) { return !!E.fit(id, where === "main" ? { kind: "main" } : { kind: "panel" }, L.info).id; }

    // ---- the main bar's box
    readonly property var mbl: T.barLook(draft.bar)
    readonly property string mainEdge: T.barSide(mbl, Theme.barEdge || DeskState.barEdge || "top")
    readonly property bool mainDown: mbl.edge === "free" ? mbl.orient === "down" : mainEdge === "left" || mainEdge === "right"
    readonly property int nowSize: mainEdge === "top" ? DeskState.barTop : mainEdge === "bottom" ? DeskState.barBottom : mainEdge === "left" ? DeskState.barLeft : DeskState.barRight
    readonly property int mainSize: mbl.thick > 0 ? mbl.thick : Math.max(32, nowSize > 0 ? nowSize : 44)
    readonly property int mainWant: (draft.main.start.length + draft.main.centre.length + draft.main.end.length) * 110 + 60
    readonly property var mainB: E.mainBox(mbl, mainEdge, sw, sh, mainSize, mainWant)
    readonly property rect mainBox: Qt.rect(mainB.x, mainB.y, mainB.w, mainB.h)

    // ---- an item picked
    readonly property bool lookShown: blk !== null || barNow !== null
    function pickBlock(id, from) { if (!id || !from) return; const z = BarLayout.sizeOf(id, from); blk = { id: id, from: from, w: z.w, h: z.h }; picked = "b:" + id; popup = ""; picking(); }
    // picked by its id, wherever it is; false when it isn't in a bar or a panel
    function pickById(id) { const f = E.whereIs(draft, id); if (!f) return false; pickBlock(id, f); return true; }
    function pickBar(which) { blk = null; popup = ""; picked = which === "main" || which === "" ? "main" : "p:" + which; picking(); }
    // a look changed (several changes to one setting are one Undo)
    function setLook(changes, key) { if (blk) setLookOf(blk.id, changes, key); }
    function setLookOf(id, changes, key) {
        const d = copyD();
        const sp = BL.sparse(BL.merge(d.looks[id], changes));
        if (sp) d.looks[id] = sp; else delete d.looks[id];
        change(d, id + "/" + (key || Object.keys(changes).join(",")));
    }
    function hiddenLook(id) { return BL.normalize(draft.looks[id]).hidden; }
    function copyLookOf(id) { lookClip = BL.copyLook(draft.looks[id]); say("Its look is copied: right-click another item › Paste a look"); }
    function applyAll() {
        if (!blk) return;
        const where = blk.from && blk.from.kind === "panel" ? blk.from.id : "main";
        const d = copyD();
        d.looks = BL.applyToAll(d.looks, E.blocksIn(d, where), d.looks[blk.id]);
        change(d);
        say("Its look is on every item in this " + (where === "main" ? "bar" : "panel"));
    }
    function duplicateBlock(b) { if (!change(E.duplicate(draft, b.id, b.from, Date.now().toString(36)))) say("It can't be copied here"); }
    function hideBlock(b) { setLookOf(b.id, { hidden: !hiddenLook(b.id) }, "hidden"); }
    function takeOutBlock(b) {
        const m = b.from && b.from.kind === "main" ? T.barItem(b.id) : null;
        if (m && m.keep) { say("The Hearth button always stays: it's the way to your apps"); return; }
        const n = nameOf(b.id);
        if (change(E.takeOut(draft, b.id, b.from))) say(n + " taken out. Undo brings it back");
    }
    // Where Move to › can take it: the bar, any panel, and the desktop as one of its blocks
    function targets(b) {
        return E.moveTargets(draft, b.id, b.from, mbl.edge === "free" ? "free" : mainEdge, L.info).map(t => t.dest.kind !== "desk" ? t
            : Object.assign({}, t, { ok: SettingsNav.blocks !== null && BJ.fromWidget(E.widgetType(b.id) || T.baseId(b.id)) !== "" }));
    }
    function whyNot(b, dest) { return dest.kind === "desk" ? "The desktop has its own blocks: this one goes in a bar or a panel" : E.fit(b.id, dest, L.info).why; }
    function moveBlock(b, dest) {
        if (dest.kind === "desk") {   // the desktop's blocks (Blocks.qml) take it: added there first, then out of here
            const kind = BJ.fromWidget(E.widgetType(b.id) || T.baseId(b.id));
            if (!kind || !SettingsNav.blocks || !SettingsNav.blocks.addHere(kind, {})) { say("It can't go there"); return; }
            change(E.takeOut(draft, b.id, b.from));
            say(nameOf(b.id) + " is on the desktop now");
            return;
        }
        if (!change(E.moveTo(draft, b.id, b.from, dest, L.info, () => "", 0, 0))) { say("It can't go there"); return; }
        pickBlock(E.fit(b.id, dest, L.info).id, dest.kind === "main" ? { kind: "main", zone: "end" } : dest);
    }
    // earlier or later in its part of the bar, or in its panel
    function step(b, dir) {
        const d = copyD();
        const l = b.from.kind === "main" ? d.main[b.from.zone] : d.panels[b.from.id].items, i = l.indexOf(b.id), j = i + dir;
        if (i < 0 || j < 0 || j >= l.length) return;
        l[i] = l[j]; l[j] = b.id;
        change(d);
    }
    // dropped somewhere: from {kind: "lib"} for a new one; to {kind: "main", zone, index} | {kind: "panel", id, index}
    function drop(id, from, to) {
        const f = E.fit(id, to, L.info);
        if (!f.id) { say(f.why); return; }
        const it = T.barItem(id);
        const nid = from.kind === "lib" && it && it.id === "space" ? "space#" + Date.now().toString(36).slice(-6) : id;   // as many spaces as you like
        if (change(E.drop(draft, nid, from, to, L.info, () => ""))) pickBlock(E.fit(nid, to, L.info).id, to.kind === "main" ? { kind: "main", zone: to.zone } : { kind: "panel", id: to.id });
    }
    // put at the end of the bar or panel that's picked (a press on it in Add)
    function addTo(id) {
        const w = barPicked !== "" ? barPicked : blk && blk.from.kind === "panel" ? blk.from.id : "main";
        drop(id, { kind: "lib" }, w === "main" ? { kind: "main", zone: "end", index: 0 } : { kind: "panel", id: w, index: (draft.panels[w].items || []).length });
    }
    // Make your own: a button that runs anything, words, a picture, a space; then what it does or shows
    function makeOwn(kind, to) {
        const k = Date.now().toString(36), id = "own:" + k, d = copyD();
        d.own[k] = E.ownBlock(kind);
        if (kind === "text") d.looks[id] = { shows: "words", words: d.own[k].label };
        if (kind === "picture") d.looks[id] = { shows: "picture" };
        const w = barPicked !== "" ? barPicked : blk && blk.from.kind === "panel" ? blk.from.id : "main";
        const n = E.drop(d, id, { kind: "lib" }, to || (w === "main" ? { kind: "main", zone: "end", index: 0 } : { kind: "panel", id: w, index: (d.panels[w].items || []).length }), L.info, () => "");
        if (!change(n)) return;
        pickById(id);
        tab = kind === "button" ? "does" : kind === "spacer" ? "look" : "shows";
    }
    // yours, gone for good (one that's nowhere in a bar or a panel)
    function forgetOwn(id) { const d = copyD(); delete d.own[id.slice(4)]; delete d.looks[id]; change(d); }
    function saveAsOwn(name) {
        if (!blk) return;
        const d = copyD();
        const k = Date.now().toString(36);
        const press = BL.action(cur, "Press"), was = E.isOwn(blk.id) ? draft.own[blk.id.slice(4)] || {} : {};
        d.own[k] = Object.assign({}, was, { kind: was.kind || "button", label: name || nameOf(blk.id), icon: cur.icon || iconOf(blk.id) });
        if (press) Object.assign(d.own[k], { run: press.kind === "run" ? press.arg : "", app: press.kind === "app" ? press.arg : "", panel: press.kind === "panel" ? press.arg : "" });
        const lk = BL.sparse(BL.merge(cur, { doPress: "default", argPress: "", hidden: false }));
        if (lk) d.looks["own:" + k] = lk;
        change(d);
        popup = "";
        say("Saved: it's under Add › Your own");
    }
    // the right-click menu of an item (the real bar, a panel, the list here)
    function menuList(id, from) {
        const b = { id: id, from: from || E.whereIs(draft, id) };
        if (!b.from) return [];
        const keep = b.from.kind === "main" && (T.barItem(id) || {}).keep;
        return [{ label: "Customize…", icon: "palette", run: () => { ed.tab = "look"; ed.pickBlock(id, b.from); } },
                { label: "Copy its look", run: () => ed.copyLookOf(id) },
                { label: "Paste a look", enabled: ed.lookClip !== null, run: () => ed.pasteLookOn(id) },
                { label: "Duplicate", run: () => ed.duplicateBlock(b) }]
            .concat(targets(b).filter(t => t.ok).map(t => ({ label: "Move to › " + t.label, run: () => ed.moveBlock(b, t.dest) })))
            .concat([{ label: hiddenLook(id) ? "Show it again" : "Hide (keep it here)", icon: "eye", run: () => ed.hideBlock(b) }])
            .concat(keep ? [] : [{ label: "Take it out", icon: "close", danger: true, run: () => ed.takeOutBlock(b) }]);
    }

    // ---- the bar itself picked: its own settings. The main bar: draft.bar; a panel: its record.
    readonly property string barPicked: picked === "main" ? "main" : picked.startsWith("p:") ? picked.slice(2) : ""
    readonly property var barNow: barPicked === "main" ? mbl : barPicked !== "" && draft.panels[barPicked] ? T.panelOf(barPicked, draft.panels[barPicked]) : null
    readonly property bool barInside: barPicked !== "main" && !!barNow && barNow.inside !== ""
    // where a panel is on its screen: as it's drawn (ExtraPanels.qml says), else as its record puts it
    function panelRect(id) {
        const r = BarLayout.panelRects[id];
        if (r && r.width > 0) return r;
        const p = T.panelOf(id, draft.panels[id]);
        if (!p) return Qt.rect(0, 0, 0, 0);
        const b = E.panelBox(p, sw, sh, (p.items.length || 1) * 48 + 24);
        return Qt.rect(b.x, b.y, b.w, b.h);
    }
    // a panel dragged or sized on the screen: near an edge it goes on it, anywhere else it floats there
    function putPanel(id, box, snapEdges) {
        const d = copyD();
        if (!d.panels[id]) return;
        const was = d.panels[id].style;
        d.panels[id] = E.placePanel(d.panels[id], box, sw, sh, snapEdges);
        // (its old length and offset along an edge give way to where it was put)
        delete d.panels[id].offset;
        const on = d.panels[id].place !== "free", down = box.h > box.w;
        if (on && d.panels[id].style === "centred") { d.panels[id].style = ""; d.panels[id].len = "px"; d.panels[id].lenV = Math.round(down ? box.h : box.w); d.panels[id].offset = Math.max(0, Math.round((down ? box.y : box.x) - 8)); }
        else if (on) { delete d.panels[id].len; delete d.panels[id].lenV; if (was === "floating") d.panels[id].style = was; }
        change(d);
    }
    // the first edge of the screen with nothing on it ("": none, so the new one floats)
    function freeEdge() { return ["bottom", "left", "right", "top"].find(e => !T.panelClash(BarLayout.panels, screenKey, e, MainScreen.name, DeskState.barEdge, Theme.dockFloats)) || ""; }
    readonly property string screenKey: scrName || MainScreen.name
    function addPanel(items, edge) {
        const e = edge || freeEdge(), d = copyD(), k = Date.now().toString(36);
        d.panels[k] = Object.assign({ screen: Quickshell.screens.length > 1 ? screenKey : "", edge: e || "bottom", items: items, size: 44 },
                                    e ? {} : { place: "free", orient: "across", fx: 0.5, fy: 0.5, length: 480 });
        if (!change(d)) return "";
        pickBar(k);
        say(e ? "A new panel is on the " + e + ": add things to it, or drag it anywhere" : "Every edge has a bar already, so the new panel floats: drag it anywhere");
        return k;
    }
    function removePanel(id) {
        const d = copyD();
        delete d.panels[id];
        // a panel inside it, or its place inside another, goes with it
        for (const k in d.panels) { if (d.panels[k].inside === id) delete d.panels[k]; else d.panels[k].items = (d.panels[k].items || []).filter(x => x !== "panel:" + id); }
        ["start", "centre", "end"].forEach(z => { d.main[z] = d.main[z].filter(x => x !== "panel:" + id); });
        if (change(d)) say("The panel is gone. Undo brings it back");
    }
    function resetBar() {
        const d = copyD();
        if (barPicked === "main") d.bar = {};
        else if (d.panels[barPicked]) ["len", "lenV", "offset", "corners", "fill", "see", "blur", "gap", "lineup", "islands", "over", "layer", "autoHide"].forEach(k => delete d.panels[barPicked][k]);
        change(d);
    }
    function setThick(v) {
        if (barPicked !== "main") setBarKey("size", Math.max(28, Math.min(96, v)));
        // (Bar size in Settings, when you've picked one, is the main bar's height: this changes it)
        else if (Theme.barSize > 0) setSetting("barSize", Math.max(Theme.barSizeMin, Math.min(Theme.barSizeMax, Math.round(v / 4) * 4)));
        else setBarKey("thick", v);
    }
    function anotherOnEdge() {
        const e = barPicked === "main" ? (mbl.edge === "free" ? "" : mainEdge) : barNow && !barNow.free ? barNow.edge : "";
        if (!e) { addPanel(["clock"]); return; }
        const d = copyD(), k = Date.now().toString(36);
        d.panels[k] = { screen: Quickshell.screens.length > 1 ? screenKey : "", edge: e, items: ["clock"], size: 40, len: "fit", offset: 60 + Object.keys(d.panels).length * 80, over: true };
        if (!change(d)) return;
        pickBar(k);
        say("Another panel on the " + e + ": add things to it");
    }
    function innerPanel() {
        if (barPicked === "") return;
        const k = Date.now().toString(36);
        if (!change(E.addInner(copyD(), barPicked, k))) return;
        pickBar(k);
        say("A panel inside: add things to it, or right-click an item › Move to ›");
    }

    // ---- what its settings show
    function resetLook() { if (!blk) return; const d = copyD(); delete d.looks[blk.id]; change(d); say("Back to its own look"); }
    function pasteLookOn(id) {
        if (!lookClip) { say("Copy a look first (right-click a block › Copy its look)"); return; }
        const d = copyD();
        const sp = BL.sparse(BL.pasteLook(d.looks[id], lookClip));
        if (sp) d.looks[id] = sp; else delete d.looks[id];
        change(d);
    }
    function setBarKey(k, v) {
        const d = copyD();
        if (barPicked === "main") d.bar = E.setBar(d.bar, k, v);
        else if (d.panels[barPicked]) { if (v === "" || v === null || v === undefined) delete d.panels[barPicked][k]; else d.panels[barPicked][k] = v; }
        else return;
        change(d, "bar/" + barPicked + "/" + k);
    }
    function frac(v) { return Math.round(Math.max(0, Math.min(1, v)) * 1000) / 1000; }
    function setBarEdge(e) {
        const d = copyD();
        if (barPicked === "main") {
            if (e === "free") {
                const b = mainB;
                d.bar.edge = "free"; d.bar.orient = b.down ? "down" : "across";
                if (!d.bar.len || d.bar.len === "full") { d.bar.len = "pct"; d.bar.lenV = 60; }
                d.bar.fx = frac(b.down ? 0.04 : 0.5); d.bar.fy = frac(b.down ? 0.5 : 0.08);
            } else { d.bar.edge = e; delete d.bar.fx; delete d.bar.fy; delete d.bar.orient; }
        } else {
            const p = d.panels[barPicked];
            if (!p) return;
            if (e === "free") {
                const r = panelRect(barPicked);
                p.place = "free"; p.orient = r.height > r.width ? "down" : "across";
                p.fx = frac(r.x / Math.max(1, sw - r.width)); p.fy = frac(Math.max(60, r.y) / Math.max(1, sh - r.height));
                p.length = Math.round(Math.max(60, Math.min(1600, Math.max(r.width, r.height))));
            } else { p.place = ""; p.edge = e; delete p.fx; delete p.fy; delete p.length; delete p.orient; }
        }
        change(d);
    }
    function iconLabel(n) { const s = String(n || "dot"); return s.length > 14 ? s.slice(0, 13) + "…" : s.charAt(0).toUpperCase() + s.slice(1); }
    function wordsHint() {
        if (!blk) return "";
        const nm = nameOf(blk.id).split(" ")[0];
        return BL.hasValue(curBase) ? nm + " · {" + BL.valueKeys(curBase)[0] + "}" : nm;
    }
    function appsLike(t) {
        const q = String(t || "").trim().toLowerCase();
        const all = AppEntries.values || [];
        const out = [];
        for (const a of all) {
            if (out.length >= 8) break;
            if (a.noDisplay) continue;
            if (q === "" || String(a.name || "").toLowerCase().indexOf(q) >= 0 || String(a.id || "").toLowerCase().indexOf(q) >= 0) out.push({ id: a.id, name: a.name || a.id });
        }
        return out;
    }
    function blkLayer() {
        if (!blk || !blk.from) return "top";
        if (blk.from.kind === "main") return mbl.layer;
        const p = draft.panels[blk.from.id];
        return p && p.layer === "bottom" ? "bottom" : "top";
    }
    function setBlkLayer(v) {
        if (!blk || !blk.from) return;
        const d = copyD();
        if (blk.from.kind === "main") d.bar = E.setBar(d.bar, "layer", v === "bottom" ? "bottom" : "");
        else if (d.panels[blk.from.id]) { if (v === "bottom") d.panels[blk.from.id].layer = "bottom"; else delete d.panels[blk.from.id].layer; }
        change(d);
    }
    function barTitle() {
        if (barPicked === "main") return mbl.edge === "free" ? "Main bar" : mainEdge.charAt(0).toUpperCase() + mainEdge.slice(1) + " bar";
        if (!barNow) return "Panel";
        if (barNow.inside) return "Panel inside";
        return barNow.free ? "Panel" : barNow.edge.charAt(0).toUpperCase() + barNow.edge.slice(1) + " panel";
    }
    function barWhere() {
        if (barPicked === "main") return mbl.edge === "free" ? "the main bar, anywhere" : "the main bar";
        if (!barNow) return "";
        if (barNow.inside) return "inside " + (barNow.inside === "main" ? "the main bar" : "a panel");
        return barNow.free ? "anywhere" : "on the " + barNow.edge + " edge";
    }
    function barEdgeNow() {
        if (barPicked === "main") return mbl.edge === "free" ? "free" : mainEdge;
        return barNow ? (barNow.free ? "free" : barNow.edge) : "";
    }
    function barLenNow() {
        if (!barNow) return "full";
        if (barPicked !== "main" && barNow.free) return barNow.length > 0 ? "px" : "fit";
        return barNow.len;
    }
    function barLenV() {
        if (!barNow) return 0;
        if (barPicked !== "main" && barNow.free) return barNow.length > 0 ? barNow.length : Math.round(Math.max(panelRect(barPicked).width, panelRect(barPicked).height));
        if (barNow.lenV > 0) return barNow.lenV;
        return barNow.len === "pct" ? 50 : Math.round(barPicked === "main" ? (mainDown ? mainBox.height : mainBox.width) : Math.max(panelRect(barPicked).width, panelRect(barPicked).height));
    }
    function setBarLen(v) {
        if (barPicked !== "main" && barNow && barNow.free) { setBarKey("length", v === "fit" ? null : barLenV()); return; }
        const d = copyD();
        if (barPicked === "main") { d.bar = E.setBar(d.bar, "len", v === "full" ? "" : v); if (v === "pct" && !(d.bar.lenV > 0 && d.bar.lenV <= 100)) d.bar.lenV = 60; if (v === "px" && !(d.bar.lenV > 100)) d.bar.lenV = Math.round((mainDown ? sh : sw) * 0.6); }
        else if (d.panels[barPicked]) { const p = d.panels[barPicked]; p.len = v; if (p.style === "centred" && v !== "fit") delete p.style; if (v === "pct" && !(p.lenV > 0 && p.lenV <= 100)) p.lenV = 60; if (v === "px" && !(p.lenV > 100)) p.lenV = 600; }
        change(d);
    }
    function setBarLenV(v) {
        if (barPicked !== "main" && barNow && barNow.free) { setBarKey("length", Math.max(40, v)); return; }
        const d = copyD();
        if (barPicked === "main") { if (!d.bar.len || d.bar.len === "full" || d.bar.len === "fit") d.bar.len = "px"; d.bar.lenV = v; }
        else if (d.panels[barPicked]) { const p = d.panels[barPicked]; if (!p.len || p.len === "full" || p.len === "fit") p.len = "px"; p.lenV = v; }
        change(d, "bar/" + barPicked + "/lenV");
    }
    function barIslands() {
        if (barPicked === "main") return mbl.islands !== "" ? mbl.islands : Theme.mainStyle === "floating" ? "islands" : "strip";
        return barNow && barNow.islands ? "islands" : "strip";
    }
    function barHides() {
        if (barPicked === "main") return mbl.autoHide === "on" || (mbl.autoHide === "" && Theme.barAutoHide);
        return !!barNow && barNow.autoHide;
    }
    function barScreen() { return barNow ? (barNow.screen || "") : ""; }
}
