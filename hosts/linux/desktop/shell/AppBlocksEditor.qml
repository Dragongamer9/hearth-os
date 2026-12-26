// Edit layout in one of Mantel's apps, as Blocks works everywhere (the owner, Dec 22, 2026: "everything needs to be under
// the new one", "The edit needs to work in all the hearth apps"; the same as Hearth's Rust apps, hosts/hearth-ui/src/
// studio.rs, and its web apps, hosts/hearth-apptheme/edit.js). The live app steps back whole (AppBlocks.qml scales it), the
// blocks sit beside it with Describe it on top, the tools along the top, so nothing being edited is covered.
//   Drag a part onto another: it goes beside it, or in its middle they change places, and the others make room as it goes
//   (Make room off, or Alt held: anywhere, over them too). Drag any edge along its whole length, or a corner: the parts
//   against it follow, nothing lands on top of anything. − takes a part away, Blocks keeps it under Taken away. Right-click
//   any part › Customize (AppBlockCustomize.qml): Look, Shows, Does, Place, When, Motion.
//   Blocks: the app's own buttons, panes, counts and yours, dragged into any bar of the app (a lit line where it lands) or
//   anywhere on the window. The tools: Undo, Redo, Make room, Snap to grid · 8 px, Guides, Layers, Start from, Menus…,
//   Blocks (a small window), Cancel, Try it, Done.
// Drag and drop board 3 (docs/mockups/checklists/drag-drop.md part 3) has the parts of it. Loaded by AppBlocks.qml only
// while editing or trying, so a problem here only loses the editor, never the app. Everything here changes the draft only
// (AppBlocks.qml writes it with Done); the rules are app-blocks.js's (test_app_blocks.py).
import QtQuick
import "app-blocks.js" as L

Item {
    id: ed
    property var ab: null
    readonly property bool on: !!ab && ab.editing
    readonly property real ew: width
    readonly property real eh: height
    readonly property bool tight: ew < 1240
    property bool roomOn: true              // the others make room
    // ---------------------------------------------------------------- where the app steps back to (AppBlocks.qml scales it there)
    readonly property int barH: 60
    readonly property int sideW: Math.round(Math.max(290, Math.min(380, ew * 0.27)))
    readonly property bool roomy: ew >= 900         // the blocks beside the app; on a smaller window they slide over it
    property bool sideShown: false
    readonly property bool sideOn: roomy || sideShown
    readonly property rect box: Qt.rect(16, barH + 16, ew - 32 - (roomy ? sideW + 16 : 0), eh - barH - 32 - 26)
    readonly property real k: ew > 0 && eh > 0 ? Math.max(0.2, Math.min(box.width / ew, box.height / eh)) : 1
    readonly property real sx: box.x + (box.width - ew * k) / 2
    readonly property real sy: box.y + (box.height - eh * k) / 2
    // a point of ITEM as the app has it (the app is drawn smaller while it's edited)
    function at(item, x, y) { const p = item.mapToItem(ed, x, y); raw = p; return Qt.point((p.x - sx) / k, (p.y - sy) / k); }
    property point raw: Qt.point(0, 0)      // the same in the window, for what's drawn over the app
    property bool snapOn: true
    property int grid: L.PX_GRID
    property bool guidesOn: true
    property bool layersShown: false
    property bool startShown: false
    property string startName: "Hearth"
    property string note: ""
    property var guides: []
    property real lineX: -1
    property real lineY: 0
    property real lineLen: 0
    property point dragAt: Qt.point(0, 0)
    property var target: null              // where a dragged block would land: {kind: "bar", bar, at, before} | {kind: "window", x, y} | {kind: "lib"}
    property string landing: ""             // the part a dragged one goes beside or changes places with
    property string dragLib: ""            // a block from the Blocks window being dragged ("action:share", "make:button"…)
    property string dragBlock: ""          // a placed block being dragged
    property string beforeJson: ""
    // ---------------------------------------------------------------- the parts and panes on the window, in px
    function canvasList() {
        if (!ab) return [];
        // each part where it's drawn (its look's Fit, Fixed or Fill included)
        const out = ab.draft.parts.map((p, i) => {
            const lk = ab.draft.looks[p.id];
            let r = p;
            if (lk && (lk.wMode || lk.hMode) && !p.hidden) {
                const it = ab.parts[p.id];
                const need = ab.alive(it) ? { w: it.implicitWidth || 0, h: it.implicitHeight || 0 } : null;
                r = Object.assign({}, p, L.sizedByLook(p, lk, need, ab.draft.parts.filter((q, j) => j !== i && !q.hidden), ew, eh));
            }
            return Object.assign({}, r, { name: ab.labelOf(p.id) });
        });
        for (const b of ab.draft.added) if (b.kind === "pane") out.push(Object.assign({ id: b.id, title: ab.blockName(b), name: ab.blockName(b), hidden: false, pane: true }, L.fromFrac(b, ew, eh)));
        return out;
    }
    function commitList(d, list) {
        for (const q of list) {
            if (q.pane) { const b = d.added.find(x => x.id === q.id); if (b) Object.assign(b, L.toFrac(q, ew, eh)); continue; }
            const p = d.parts.find(x => x.id === q.id);
            if (p) { p.x = q.x; p.y = q.y; p.w = q.w; p.h = q.h; p.hidden = !!q.hidden; }
        }
    }
    readonly property var shown: { void ew; void eh; if (!ab) return []; void ab.draft; return canvasList().filter(p => !p.hidden); }
    function marksNow() {
        const out = [];
        if (!ab || !ab.marks) return out;
        for (const n in ab.marks) {
            const it = ab.marks[n];
            if (!ab.alive(it) || !it.visible || it.width <= 0) continue;
            const q = it.mapToItem(ab.canvasItem, 0, 0);
            out.push({ name: n, x: Math.round(q.x), y: Math.round(q.y), w: Math.round(it.width), h: Math.round(it.height) });
        }
        return out;
    }

    // ---------------------------------------------------------------- moving and sizing a part (or an added pane)
    property var moving: null              // {id, edges | null, sx, sy, list, marks}
    function blockAt(p) {
        for (const id in ab.blockItems) {
            const it = ab.blockItems[id];
            if (!it || !it.visible || !it.parent || it.parent === null) continue;
            const q = it.mapToItem(ab.canvasItem, 0, 0);
            if (p.x >= q.x && p.x <= q.x + it.width && p.y >= q.y && p.y <= q.y + it.height && it.width > 0) return id;
        }
        return "";
    }
    function grabPart(id, edges, p) {
        if (!ab) return;
        // sized by hand: it's that size now (a Fit or Fill from Customize gives way)
        const lk = ab.draft.looks[id];
        if (edges && lk && (lk.wMode || lk.hMode)) {
            const now = canvasList().find(q => q.id === id);
            ab.withDraft(d => {
                const l = Object.assign({}, d.looks[id]); delete l.wMode; delete l.wPx; delete l.hMode; delete l.hPx;
                if (L.lookEmpty(l)) delete d.looks[id]; else d.looks[id] = l;
                const p = d.parts.find(x => x.id === id); if (p && now) { p.x = now.x; p.y = now.y; p.w = now.w; p.h = now.h; }
            });
        }
        ab.picked = id; layersShown = false; startShown = false; menuShown = false;
        beforeJson = JSON.stringify(ab.draft);
        moving = { id: id, edges: edges, sx: p.x, sy: p.y, list: canvasList(), marks: marksNow(), free: false };
        ab.dragId = id;
    }
    function movePart(p, anywhere) {
        if (!moving) return;
        const m = moving, dx = p.x - m.sx, dy = p.y - m.sy, make = roomOn && !anywhere;
        const opt = { grid: snapOn ? grid : 0, guides: guidesOn, marks: m.marks, title: ab.labelOf(m.id) };
        const d = L.copy(ab.draft);
        let r;
        m.free = !make;
        landing = "";
        if (m.edges) r = make ? L.sizeRoom(m.list, m.id, m.edges, dx, dy, ew, eh, opt) : L.sizePx(m.list, m.id, m.edges, dx, dy, ew, eh, opt);
        else if (make) {
            // over another part: beside it or in its place, everything else already where it'll be
            const h = L.dockAt(m.list, m.id, p.x, p.y);
            landing = h ? h.id : "";
            r = { list: h ? L.docked(m.list, m.id, h) : m.list, guides: [],
                  note: !h ? "Let go over another part: beside it, or in its place" : h.side ? ({ left: "Left of ", right: "Right of ", top: "Above ", bottom: "Below " })[h.side] + ab.labelOf(h.id).toLowerCase() : "Changes places with " + ab.labelOf(h.id).toLowerCase() };
        } else r = L.movePx(m.list, m.id, dx, dy, ew, eh, opt);
        guides = r.guides; note = r.note || "";
        dragAt = p;
        commitList(d, r.list);
        ab.liveDraft(d);
        moving.last = r.list;
    }
    function letGoPart() {
        if (!moving) return;
        const m = moving;
        moving = null; guides = []; note = ""; landing = ""; ab.dragId = "";
        if (!m.edges && m.last && m.free) {
            // anywhere: let go over another part (more than half of the smaller one covered) and the two change places
            const sw = L.dropped(m.last, m.id, m.list);
            const d = L.copy(ab.draft); commitList(d, sw); ab.liveDraft(d);
        }
        ab.commitFrom(beforeJson);
        beforeJson = "";
    }
    function dropMove() { if (!moving) return; moving = null; guides = []; note = ""; landing = ""; ab.dragId = ""; ab.liveDraft(JSON.parse(beforeJson)); beforeJson = ""; }
    // − : a part taken away (the others close up; Blocks keeps it under Taken away), or a block of yours taken out
    function takeAway(id) {
        if (ab.draft.added.some(b => b.id === id)) { ab.takeOut(id); return; }
        const list = canvasList(), i = list.findIndex(q => q.id === id);
        if (i < 0) return;
        if (list.filter(q => !q.hidden && !q.pane && q.id !== id).length === 0) { ab.toast("One part stays, or the window would be empty.", false); return; }
        L.closeGap(list, i);
        list[i].hidden = true;
        ab.withDraft(d => commitList(d, list));
        if (ab.picked === id) ab.picked = "";
        if (ab.customizeFor === id) ab.customizeFor = "";
    }
    // a part put back: beside the biggest one (a bar: along the top)
    function putBack(id) {
        const list = canvasList(), me = list.find(q => q.id === id);
        if (!me) return;
        const bar = me.w >= me.h * 2 && me.h <= 96;
        ab.withDraft(d => commitList(d, L.toSide(list, id, bar ? "top" : "right", ew, eh)));
        ab.picked = id;
    }

    // ---------------------------------------------------------------- Describe it: small changes to what's there, one Undo
    function focusSay() { sideShown = true; Qt.callLater(sayBox.focusIt); }
    function sayText(t) { sayBox.say(t); }
    readonly property string said: sayBox.busy ? "…" : sayBox.error || sayBox.did
    function applySay(ops) {
        const nm = id => { const q = canvasList().find(z => z.id === id); if (q) return q.name; const b = lib.find(z => z.id === id); return b ? b.name : id; };
        const r = L.applySay(canvasList(), ops, ew, eh, nm);
        const bar = ab.barIds[0] || "";
        ab.withDraft(d => {
            commitList(d, r.list);
            for (const lid of r.add) {
                const pn = lid.indexOf("pane:") === 0 ? ab.paneOf(lid.slice(5)) : null, b = L.newBlock(lid, ab.newId(), "");
                if (pn && pn.part) { const q = d.parts.find(x => x.id === pn.part); if (q) q.hidden = false; continue; }
                if (!b) continue;
                if (b.kind === "pane" || !bar) Object.assign(b, { in: "" }, L.toFrac({ x: ew * 0.6, y: eh * 0.2, w: b.kind === "pane" ? ew * 0.35 : 150, h: b.kind === "pane" ? eh * 0.6 : 36 }, ew, eh));
                else { b.in = bar; b.at = 400; }
                d.added.push(b);
            }
        });
        sayBox.did = r.did.length ? r.did.join(" · ") + "." : "Nothing needed changing.";
    }

    // ---------------------------------------------------------------- dragging a block: into a bar, or anywhere
    function grabLib(id, p) {
        if (!ab) return;
        dragLib = id; dragBlock = ""; ab.picked = ""; menuShown = false;
        beforeJson = JSON.stringify(ab.draft);
        moveDrag(p);
    }
    function grabBlock(id, p) {
        if (!ab) return;
        dragBlock = id; dragLib = ""; ab.picked = id; ab.dragId = id; menuShown = false;
        beforeJson = JSON.stringify(ab.draft);
        moveDrag(p);
    }
    readonly property string dragName: {
        if (!ab) return "";
        if (dragBlock) return ab.blockName(ab.draft.added.find(b => b.id === dragBlock));
        const it = lib.find(x => x.id === dragLib);
        return it ? it.name : dragLib.indexOf("make:") === 0 ? ({ "make:button": "My button", "make:count": "A count" })[dragLib] || "Your block" : "";
    }
    readonly property string dragIcon: {
        if (!ab) return "dot";
        const it = lib.find(x => x.id === dragLib);
        if (it) return it.icon;
        const b = ab.draft.added.find(x => x.id === dragBlock);
        if (b && b.kind === "action") { const a = ab.actionOf(b.ref); return a && a.icon ? a.icon : "dot"; }
        return dragLib === "make:button" ? "rocket" : "dot";
    }
    function isPaneDrag() { return dragLib.indexOf("pane:") === 0; }
    function inBox(p, r, pad) { pad = pad || 0; return p.x >= r.x - pad && p.x <= r.x + r.w + pad && p.y >= r.y - pad && p.y <= r.y + r.h + pad; }
    function itemName(it) {
        const clean = t => String(t || "").replace(/[✦⌄▾]/g, "").replace(/\s+/g, " ").trim();
        if (!it) return "";
        if (ab.isMine(it)) return ab.blockName(it.block);
        try { if (it.modelData && it.modelData.label) return clean(it.modelData.label); } catch (e) {}
        if (typeof it.label === "string" && it.label) return clean(it.label);
        if (typeof it.text === "string" && it.text) return clean(it.text);
        for (let i = 0; i < (it.children || []).length; i++) {
            const c = it.children[i];
            if (typeof c.label === "string" && c.label) return clean(c.label);
            if (typeof c.text === "string" && c.text) return clean(c.text);
        }
        return "";
    }
    function visibleKids(row) {
        const out = [];
        for (let i = 0; i < row.children.length; i++) {
            const c = row.children[i];
            if (ab.isRepeater(c) || !c.visible || c.width <= 0) continue;
            if (dragBlock && ab.isMine(c) && c.block.id === dragBlock) continue;
            const q = c.mapToItem(ab.canvasItem, 0, 0);
            out.push({ item: c, x: q.x, w: c.width, cx: q.x + c.width / 2 });
        }
        return out.sort((a, b) => a.x - b.x);
    }
    function moveDrag(p) {
        if (!ab) return;
        dragAt = p;
        lineX = -1; guides = [];
        let t = null;
        if (side.visible && inBox(raw, { x: side.x, y: side.y, w: side.width, h: side.height })) {
            t = { kind: "lib" }; note = dragBlock ? "Let go to take it out" : "";
        } else if (!isPaneDrag()) {
            for (const q of shown) {
                if (q.pane || L.partKind(q, ew, eh) !== "bar" || !inBox(p, q, 4)) continue;
                const part = ab.parts[q.id];
                const row = ab.rowOf(part);
                const hd = ab.holderOf(q.id);
                if (!row) {
                    // a bar without a row of its own: at its end
                    t = { kind: "bar", bar: q.id, at: 0, before: "" };
                    lineX = q.x + q.w - 16; lineY = q.y + 6; lineLen = q.h - 12;
                    note = L.dropNote(ab.labelOf(q.id), "", false).replace(", at the start", ", at the end");
                    break;
                }
                const vis = visibleKids(row);
                const i = L.insertAt(vis.map(v => v.cx), p.x);
                const own = ab.ownKids(row);
                const next = i < vis.length ? vis[i].item : null;
                let at = own.length, before = "";
                if (next && ab.isMine(next)) { before = next.block.id; at = next.block.at || 0; }
                else if (next) at = Math.max(0, own.indexOf(next));
                let after = "";
                for (let k = i - 1; k >= 0 && !after; k--) after = itemName(vis[k].item);
                t = { kind: "bar", bar: q.id, at: at, before: before };
                const rq = row.mapToItem(ab.canvasItem, 0, 0);
                lineX = i < vis.length ? vis[i].x - 3 : (vis.length ? vis[vis.length - 1].x + vis[vis.length - 1].w + 2 : rq.x + 4);
                lineY = Math.max(q.y + 4, rq.y + 2); lineLen = Math.min(q.h - 8, row.height - 4);
                note = L.dropNote(ab.labelOf(q.id), after, false);
                break;
            }
        }
        if (!t) {
            const w = isPaneDrag() ? Math.min(420, ew * 0.3) : 160, h = isPaneDrag() ? eh * 0.6 : 36;
            let x = p.x - w / 2, y = p.y - h / 2;
            if (guidesOn || snapOn) {
                const list = canvasList().concat([{ id: "__drag", x: x, y: y, w: w, h: h }]);
                const r = L.movePx(list, "__drag", 0, 0, ew, eh, { grid: snapOn ? grid : 0, guides: guidesOn, marks: marksNow() });
                const me = r.list.find(z => z.id === "__drag");
                x = me.x; y = me.y; guides = r.guides;
                note = r.note || L.dropNote("", "", true);
            } else note = L.dropNote("", "", true);
            t = { kind: "window", x: Math.max(0, Math.min(ew - w, x)), y: Math.max(0, Math.min(eh - h, y)), w: w, h: h };
        }
        target = t;
    }
    function endDrag() {
        if (!ab) return;
        const t = target, lid = dragLib, bid = dragBlock;
        dragLib = ""; dragBlock = ""; target = null; lineX = -1; guides = []; note = ""; ab.dragId = "";
        if (!t || (!lid && !bid)) { beforeJson = ""; return; }
        const d = L.copy(ab.draft);
        let made = "";
        if (t.kind === "lib") {
            if (bid) { d.added = d.added.filter(b => b.id !== bid); d.z = d.z.filter(x => x !== bid); delete d.looks[bid]; }
        } else if (lid.indexOf("pane:") === 0) {
            // a pane: the app's own part shown (or moved) where it's let go, or a pane of its own added there
            const pn = ab.paneOf(lid.slice(5));
            const r = { x: Math.round(t.x), y: Math.round(t.y), w: Math.round(t.w), h: Math.round(t.h) };
            if (pn && pn.part) {
                const p = d.parts.find(x => x.id === pn.part);
                if (p) { if (!p.hidden) { r.w = p.w; r.h = p.h; r.x = Math.max(0, Math.min(ew - p.w, Math.round(dragAt.x - p.w / 2))); r.y = Math.max(0, Math.min(eh - p.h, Math.round(dragAt.y - p.h / 2))); } Object.assign(p, r, { hidden: false }); made = p.id; }
            } else if (pn) {
                const b = Object.assign(L.newBlock(lid, ab.newId(), ""), L.toFrac(r, ew, eh), { in: "" });
                d.added.push(b); made = b.id;
            }
        } else {
            let b = bid ? d.added.find(x => x.id === bid) : null;
            if (!b) {
                if (lid.indexOf("own:") === 0) {
                    const src = (d.mine || []).find(x => "own:" + x.id === lid) || d.added.find(x => "own:" + x.id === lid);
                    b = src ? Object.assign(L.copy(src), { id: ab.newId() }) : null;
                    if (b && src && d.looks[src.id]) d.looks[b.id] = L.copy(d.looks[src.id]);
                } else b = L.newBlock(lid, ab.newId(), "");
                if (!b) { beforeJson = ""; return; }
                made = b.id;
            } else d.added = d.added.filter(x => x.id !== bid);
            if (t.kind === "bar") {
                b.in = t.bar; b.at = t.at;
                delete b.x; delete b.y; delete b.w; delete b.h;
                let k = t.before ? d.added.findIndex(x => x.id === t.before) : -1;
                if (k < 0) k = d.added.findIndex(x => x.in === t.bar && (x.at || 0) > t.at);
                if (k < 0) d.added.push(b); else d.added.splice(k, 0, b);
            } else {
                const it = ab.blockItems[b.id];
                const w = it ? it.width : 140, h = it ? it.height : 36;
                b.in = ""; delete b.at;
                Object.assign(b, L.toFrac({ x: t.x + (t.w - w) / 2, y: t.y + (t.h - h) / 2, w: w, h: h }, ew, eh));
                d.added.push(b);
            }
        }
        ab.liveDraft(d);
        ab.commitFrom(beforeJson);
        beforeJson = "";
        if (made) { ab.picked = made; if (lid === "make:button") ab.customize(made, "does"); }
    }

    // ---------------------------------------------------------------- the Blocks window's list
    readonly property var lib: { if (!ab) return []; void ab.draft; return L.library(ab.actions, ab.panes, ab.counts, (ab.draft.mine || []).concat(ab.draft.added.filter(b => b.kind === "button" || b.kind === "words"))); }
    property string libKind: "all"
    property string libWords: ""
    readonly property var shownLib: L.find(lib, libKind, libWords)

    // ---------------------------------------------------------------- a part's or a block's menu while editing
    property bool menuShown: false
    property string menuFor: ""
    property point menuAt: Qt.point(0, 0)
    function partMenu(id, x, y) { if (!ab) return; ab.picked = id; menuFor = id; menuAt = Qt.point(x, y); menuShown = true; moveTo = false; }
    property bool moveTo: false
    readonly property bool menuIsBlock: !!ab && ab.draft.added.some(b => b.id === menuFor)
    readonly property var menuRows: {
        if (!ab || menuFor === "") return [];
        const rows = [["customize", "Customize…"], ["copylook", "Copy its look"]];
        if (ab.lookClip) rows.push(["pastelook", "Paste a look"]);
        if (menuIsBlock) rows.push(["duplicate", "Duplicate"]);
        rows.push(["moveto", menuIsBlock ? "Move to ›  " + ab.barIds.map(b => ab.labelOf(b)).concat(["the window"]).join(" · ") : "Move to ›  the front · the back"]);
        if (!menuIsBlock) rows.push(["hide", "Hide (keep it here)"]);
        rows.push(["out", menuIsBlock ? "Take it out" : "Take it away (kept in Blocks)"]);
        rows.push(["describe", "Describe it…"]);
        return rows;
    }
    function runMenu(what) {
        const id = menuFor;
        if (what === "moveto") { moveTo = true; return; }
        menuShown = false;
        if (what === "customize") ab.customize(id, "look");
        else if (what === "copylook") { ab.lookClip = L.lookPart(ab.draft.looks[id] || {}); note = ""; ab.toast("Its look is copied: right-click another part › Paste a look.", false); }
        else if (what === "pastelook") ab.withDraft(d => { d.looks[id] = L.pasteLook(d.looks[id], ab.lookClip); });
        else if (what === "duplicate") ab.withDraft(d => {
            const i = d.added.findIndex(b => b.id === id); if (i < 0) return;
            const n = Object.assign(L.copy(d.added[i]), { id: ab.newId() });
            if (!n.in) { n.x = Math.min(0.95, n.x + 0.01); n.y = Math.min(0.95, n.y + 0.01); }
            d.added.splice(i + 1, 0, n); if (d.looks[id]) d.looks[n.id] = L.copy(d.looks[id]);
        });
        else if (what === "hide") ab.hide(id);
        else if (what === "out") takeAway(id);
        else if (what === "describe") focusSay();
    }
    function moveBlockTo(bar) {
        menuShown = false; moveTo = false;
        const id = menuFor;
        ab.withDraft(d => {
            const b = d.added.find(x => x.id === id); if (!b) return;
            if (bar === "") { b.in = ""; delete b.at; Object.assign(b, L.toFrac({ x: ew / 2 - 70, y: eh / 2 - 18, w: 140, h: 36 }, ew, eh)); }
            else { b.in = bar; b.at = 400; delete b.x; delete b.y; delete b.w; delete b.h; }      // at the bar's end
        });
    }

    // ================================================================== what you see while editing
    Item {
        anchors.fill: parent
        visible: ed.on

        // ---- every part outlined over the live app, the picked one with its ring, its −, and grips on every side and corner
        // (a fixed number of outlines, each reading its part: the one being dragged is never made again under the hand)
        Repeater {
            model: 24
            delegate: Item {
                id: po
                required property int index
                readonly property var pm: ed.shown[index] || ({ id: "", x: 0, y: 0, w: 0, h: 0 })
                visible: index < ed.shown.length
                readonly property bool lit: ed.ab.picked === pm.id
                readonly property bool held: !!ed.moving && ed.moving.id === pm.id
                readonly property string kind: L.partKind(pm, ed.ew, ed.eh)
                readonly property bool low: height < 44
                x: ed.sx + pm.x * ed.k; y: ed.sy + pm.y * ed.k; width: pm.w * ed.k; height: pm.h * ed.k
                z: lit ? 3 : 1
                Rectangle { anchors.fill: parent; anchors.margins: 1; radius: 7; color: ed.landing === po.pm.id || po.held ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.24) : body.containsMouse ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.09) : "transparent" }
                Dashes { anchors.fill: parent; anchors.margins: 1; visible: !po.lit; lit: !!ed.target && ed.target.kind === "bar" && ed.target.bar === po.pm.id }
                Rectangle { anchors.fill: parent; anchors.margins: -1; visible: po.lit; radius: 8; color: "transparent"; border.width: 3; border.color: Theme.accent }
                Text {
                    // a part with nothing to show right now (Files' details pane while it's closed)
                    visible: { const it = ed.ab.parts[po.pm.id]; return !po.pm.pane && ed.ab.alive(it) && !it.visible; }
                    anchors.centerIn: parent
                    width: parent.width - 8; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                    text: "Not showing now"
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                }
                MouseArea {
                    id: body
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: po.held ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    preventStealing: true
                    property point from: Qt.point(0, 0)
                    property string blockId: ""
                    property bool moved: false
                    // (a block added to this part, under the outline, is the one taken: it moves on its own)
                    onPressed: m => { if (m.button !== Qt.LeftButton) return; from = ed.at(body, m.x, m.y); blockId = ed.blockAt(from); moved = false; ed.ab.picked = blockId || po.pm.id; ed.menuShown = false; }
                    onPositionChanged: m => {
                        if (!(pressedButtons & Qt.LeftButton)) return;
                        const q = ed.at(body, m.x, m.y);
                        if (!moved && Math.hypot(q.x - from.x, q.y - from.y) * ed.k > 7) { moved = true; if (blockId) ed.grabBlock(blockId, q); else ed.grabPart(po.pm.id, null, from); }
                        if (!moved) return;
                        if (blockId) ed.moveDrag(q); else ed.movePart(q, (m.modifiers & Qt.AltModifier) !== 0);
                    }
                    onReleased: m => { if (m.button !== Qt.LeftButton || !moved) return; if (blockId) ed.endDrag(); else ed.letGoPart(); }
                    onCanceled: { if (blockId) ed.endDrag(); else ed.dropMove(); }
                    onClicked: m => { if (m.button === Qt.RightButton) { const q = ed.at(body, m.x, m.y); ed.partMenu(ed.blockAt(q) || po.pm.id, ed.raw.x, ed.raw.y); } }
                    onDoubleClicked: if (!moved) ed.ab.customize(ed.ab.picked || po.pm.id, "look")
                }
                // its name and size ("SIDEBAR · 216 px")
                Rectangle {
                    visible: po.lit || !po.low || body.containsMouse
                    x: 8; y: po.low ? (po.height - height) / 2 : 8
                    width: Math.min(poT.implicitWidth + 18, po.width - 16); height: 24; radius: 12
                    color: po.lit ? Theme.accent : Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.94)
                    border.width: po.lit ? 0 : 1; border.color: Theme.line
                    Text { id: poT; anchors.centerIn: parent; width: Math.min(implicitWidth, parent.width - 12); elide: Text.ElideRight; text: po.lit ? L.partLabel(ed.ab.labelOf(po.pm.id), po.pm, ed.ew, ed.eh) : ed.ab.labelOf(po.pm.id); color: po.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold }
                }
                // − takes it away
                Rectangle {
                    visible: (po.lit || body.containsMouse || lessMa.containsMouse) && !po.held && po.width > 60
                    z: 8
                    x: po.width - width - 6; y: po.low ? (po.height - height) / 2 : 6
                    width: 26; height: 26; radius: 13
                    color: "#f2f2f5"; border.width: 1; border.color: "#30000000"
                    Rectangle { anchors.centerIn: parent; width: 11; height: 2; radius: 1; color: "#1b1b22" }
                    Accessible.role: Accessible.Button; Accessible.name: "Take " + ed.ab.labelOf(po.pm.id) + " away"
                    MouseArea { id: lessMa; anchors.fill: parent; anchors.margins: -5; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ed.takeAway(po.pm.id) }
                }
                // the grips: the whole length of each side and every corner, wide enough for a finger (an edge on the
                // window's own edge has nothing to give: none there)
                Repeater {
                    model: [{ l: 1 }, { r: 1 }, { t: 1 }, { b: 1 }, { l: 1, t: 1 }, { r: 1, t: 1 }, { l: 1, b: 1 }, { r: 1, b: 1 }]
                    delegate: Item {
                        id: edge
                        required property var modelData
                        readonly property bool across: !!(modelData.l || modelData.r)
                        readonly property bool corner: across && !!(modelData.t || modelData.b)
                        readonly property bool inner: !(modelData.l && po.pm.x < 2) && !(modelData.r && po.pm.x + po.pm.w > ed.ew - 2)
                                                      && !(modelData.t && po.pm.y < 2) && !(modelData.b && po.pm.y + po.pm.h > ed.eh - 2)
                        visible: inner && (po.lit || !corner)
                        z: corner ? 7 : 6
                        readonly property real thick: po.lit ? 24 : 12
                        width: corner ? 28 : across ? thick : Math.max(0, po.width - 28)
                        height: corner ? 28 : across ? Math.max(0, po.height - 28) : thick
                        x: modelData.l ? -width / 2 : modelData.r ? po.width - width / 2 : 14
                        y: modelData.t ? -height / 2 : modelData.b ? po.height - height / 2 : 14
                        Rectangle {
                            visible: po.lit || edgeMa.containsMouse || edgeMa.pressed
                            anchors.centerIn: parent
                            width: edge.corner ? 15 : edge.across ? 8 : Math.min(42, edge.width * 0.6)
                            height: edge.corner ? 15 : edge.across ? Math.min(42, edge.height * 0.6) : 8
                            radius: Math.min(width, height) / 2
                            color: edgeMa.containsMouse || edgeMa.pressed ? Theme.accent : "#ffffff"; border.width: 1; border.color: "#50000000"
                        }
                        MouseArea {
                            id: edgeMa
                            anchors.fill: parent
                            hoverEnabled: true
                            preventStealing: true
                            cursorShape: !edge.corner ? (edge.across ? Qt.SizeHorCursor : Qt.SizeVerCursor) : !!edge.modelData.l === !!edge.modelData.t ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
                            onPressed: m => ed.grabPart(po.pm.id, edge.modelData, ed.at(edgeMa, m.x, m.y))
                            onPositionChanged: m => { if (pressed) ed.movePart(ed.at(edgeMa, m.x, m.y), (m.modifiers & Qt.AltModifier) !== 0); }
                            onReleased: ed.letGoPart()
                            onCanceled: ed.dropMove()
                        }
                    }
                }
            }
        }

        // ---- snap guides, the drop line, the note
        Repeater {
            model: ed.guides
            delegate: Rectangle {
                required property var modelData
                z: 14
                color: "#ff5c9a"; opacity: 0.9
                x: ed.sx + (modelData.x !== undefined ? modelData.x * ed.k - 1 : 0); y: ed.sy + (modelData.y !== undefined ? modelData.y * ed.k - 1 : 0)
                width: modelData.x !== undefined ? 2 : ed.ew * ed.k; height: modelData.y !== undefined ? 2 : ed.eh * ed.k
            }
        }
        Rectangle {   // where a block lands in a bar
            z: 14
            visible: ed.lineX >= 0 && (ed.dragLib !== "" || ed.dragBlock !== "")
            x: ed.sx + ed.lineX * ed.k - 1; y: ed.sy + ed.lineY * ed.k; width: 4; height: Math.max(14, ed.lineLen * ed.k)
            radius: 2; color: Theme.accent
        }
        Rectangle {
            z: 32
            visible: ed.note !== ""
            readonly property bool dragging: ed.dragLib !== "" || ed.dragBlock !== "" || !!ed.moving
            x: Math.max(8, Math.min(ed.ew - width - 12, dragging ? ed.raw.x + 22 : ed.ew / 2 - width / 2))
            y: dragging ? Math.min(ed.eh - 44, ed.raw.y + 26) : ed.eh - 80
            width: noteT.implicitWidth + 24; height: 34; radius: 10
            color: "#e0101014"
            Text { id: noteT; anchors.centerIn: parent; text: ed.note; color: "#ffffff"; font.family: Theme.font; font.pixelSize: 13 }
        }
        Text {   // what to do, under the app
            anchors { bottom: parent.bottom; bottomMargin: 10 }
            x: ed.box.x; width: ed.box.width
            horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            text: "Drag a part onto another, drag any edge, right-click for Customize. Nothing is kept until Done · Esc cancels"
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
        }

        // ---- the blocks, beside the app: Describe it, what was taken away, and everything the app has to add
        Rectangle {
            id: side
            visible: ed.sideOn
            z: 10
            x: ed.ew - width - (ed.roomy ? 16 : 0); y: ed.barH + (ed.roomy ? 16 : 0)
            width: ed.sideW; height: ed.eh - y - (ed.roomy ? 16 : 0)
            radius: ed.roomy ? 20 : 0; color: Theme.panel; border.width: 1; border.color: Theme.line
            clip: true
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
            Flickable {
                anchors { fill: parent; margins: 14 }
                contentHeight: libCol.implicitHeight
                clip: true
                interactive: ed.dragLib === "" && contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: libCol
                    width: parent.width
                    spacing: 10
                    SayBox {
                        id: sayBox
                        onEscaped: if (ed.ab) ed.ab.focusEditKeys()
                        width: parent.width; height: implicitHeight
                        hint: "“make the sidebar wider” · “take the status bar away”"
                        context: () => L.sayContext(ed.ab.appName, ed.canvasList().filter(q => !q.pane), ed.lib.map(b => { const pn = b.id.indexOf("pane:") === 0 ? ed.ab.paneOf(b.id.slice(5)) : null; return Object.assign({ part: pn && pn.part ? pn.part : "" }, b); }), ed.ew, ed.eh)
                        onChanges: list => ed.applySay(list)
                    }
                    Text { visible: ed.away.length > 0; text: "TAKEN AWAY · PRESS TO PUT BACK"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.2 }
                    Flow {
                        visible: ed.away.length > 0
                        width: parent.width; spacing: 6
                        Repeater { model: ed.away; delegate: Btn { required property var modelData; icon: "undo"; label: ed.ab.labelOf(modelData.id); onClicked: ed.putBack(modelData.id) } }
                    }
                    Row {
                        width: parent.width; height: 28
                        Text { width: parent.width - fromT.implicitWidth; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight; text: ed.ab ? ed.ab.shortAppName + (/s$/.test(ed.ab.shortAppName) ? "' blocks" : "'s blocks") : "Blocks"; color: Theme.text; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold }
                        Text { id: fromT; anchors.verticalCenter: parent.verticalCenter; text: ed.ab ? "drag into " + ed.ab.shortAppName : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    }
                    Rectangle {
                        width: parent.width; height: 38; radius: 19; color: Theme.bg; border.color: Theme.line
                        TextInput {
                            id: findIn
                            anchors { fill: parent; leftMargin: 36; rightMargin: 12 }
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.text; font.family: Theme.font; font.pixelSize: 14
                            onTextChanged: ed.libWords = text
                            Keys.onEscapePressed: { text = ""; if (ed.ab) ed.ab.focusEditKeys(); }
                        }
                        Icon { anchors { left: parent.left; leftMargin: 13; verticalCenter: parent.verticalCenter } name: "search"; size: 15; color: Theme.muted }
                        Text { visible: findIn.text === ""; anchors { left: parent.left; leftMargin: 36; verticalCenter: parent.verticalCenter } text: "Find a block (" + (ed.lib.length + 2) + ")"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                    }
                    Flow {
                        width: parent.width; spacing: 6
                        Repeater {
                            model: [["all", "All"], ["buttons", "Buttons"], ["panes", "Panes"], ["info", "Info"], ["own", "Your own"]]
                            delegate: Btn { required property var modelData; small: true; label: modelData[1]; on: ed.libKind === modelData[0]; onClicked: ed.libKind = modelData[0] }
                        }
                    }
                    Section { title: "BUTTONS"; kind: "buttons" }
                    Section { title: "PANES"; kind: "panes" }
                    Section { title: "INFO"; kind: "info" }
                    Section { title: "YOUR OWN"; kind: "own" }
                    Text { text: "MAKE YOUR OWN"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.2; visible: ed.libKind === "all" || ed.libKind === "own" }
                    Grid {
                        visible: ed.libKind === "all" || ed.libKind === "own"
                        columns: 2; spacing: 8
                        LibTile { label: "Button · runs anything"; icon: "rocket"; dashed: true; bid: "make:button" }
                        LibTile { label: "Count · words · spacer"; icon: "edit"; dashed: true; bid: "make:count" }
                    }
                    Item { width: 1; height: 4 }
                }
            }
        }

        // ---- Layers: every part and block, back to front: pick one, bring it forward or back, show or hide it
        Rectangle {
            z: 33
            visible: ed.layersShown
            x: Math.max(8, Math.min(ed.ew - width - 8, layersBtn.mapToItem(ed, 0, 0).x)); y: ed.barH + 6
            width: 340; height: Math.min(ed.eh - 200, layersCol.implicitHeight + 24); radius: 18
            color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.98); border.color: Theme.line
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
            Flickable {
                anchors { fill: parent; margins: 12 }
                contentHeight: layersCol.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: layersCol
                    width: parent.width
                    spacing: 4
                    Text { text: "LAYERS · FRONT FIRST"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.2 }
                    Repeater {
                        model: {
                            if (!ed.ab) return [];
                            const ids = ed.ab.draft.parts.map(p => p.id).concat(ed.ab.draft.added.map(b => b.id));
                            return ids.slice().sort((a, b) => ed.ab.draft.z.indexOf(b) - ed.ab.draft.z.indexOf(a));
                        }
                        delegate: Rectangle {
                            required property string modelData
                            readonly property var part: ed.ab.draft.parts.find(p => p.id === modelData) || null
                            width: layersCol.width; height: 32; radius: 8
                            color: ed.ab.picked === modelData ? Theme.panel3 : "transparent"
                            Text { anchors { left: parent.left; leftMargin: 10; right: lr.left; verticalCenter: parent.verticalCenter } elide: Text.ElideRight
                                   text: ed.ab.labelOf(parent.modelData) + (parent.part ? "" : " · block") + (parent.part && parent.part.hidden ? " · hidden" : "")
                                   color: parent.part && parent.part.hidden ? Theme.muted : Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                            MouseArea { anchors.fill: parent; onClicked: ed.ab.picked = parent.modelData }
                            Row {
                                id: lr
                                anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                                spacing: 4
                                Mini { label: "↑"; onClicked: ed.ab.raise(parent.parent.modelData, true) }
                                Mini { label: "↓"; onClicked: ed.ab.raise(parent.parent.modelData, false) }
                                Mini { visible: !!parent.parent.part; label: parent.parent.part && parent.parent.part.hidden ? "Show" : "Hide"; onClicked: { if (parent.parent.part.hidden) ed.ab.show(parent.parent.modelData); else ed.ab.hide(parent.parent.modelData); } }
                                Mini { visible: !parent.parent.part; label: "Take out"; danger: true; onClicked: ed.ab.takeOut(parent.parent.modelData) }
                            }
                        }
                    }
                }
            }
        }
        // ---- Start from: ready-made layouts for this app
        Rectangle {
            z: 33
            visible: ed.startShown
            x: Math.max(8, Math.min(ed.ew - width - 8, startBtn.mapToItem(ed, 0, 0).x)); y: ed.barH + 6
            width: 300; height: startCol.implicitHeight + 24; radius: 18
            color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.98); border.color: Theme.line
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
            Column {
                id: startCol
                anchors { fill: parent; margins: 12 }
                spacing: 4
                Text { width: parent.width; wrapMode: Text.WordWrap; text: "Puts that layout in place to start from. Undo or Cancel brings yours back."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                Repeater {
                    model: ed.ab && ed.startShown ? L.presets(ed.ab.measureOwn(), ed.ew, ed.eh) : []
                    delegate: Rectangle {
                        required property var modelData
                        width: startCol.width; height: 40; radius: 8; color: sa.containsMouse ? Theme.panel3 : "transparent"
                        Column { anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                            Text { text: parent.parent.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                            Text { text: parent.parent.modelData.note; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11 } }
                        MouseArea { id: sa; anchors.fill: parent; hoverEnabled: true; onClicked: { ed.startShown = false; ed.startName = parent.modelData.name; ed.ab.startFrom(parent.modelData); } }
                    }
                }
            }
        }

        // ---- the tools, along the top
        Rectangle {
            z: 12
            width: ed.ew; height: ed.barH
            color: Theme.panel
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
            Flickable {   // (a small window: they slide)
                anchors { left: parent.left; leftMargin: 14; right: endRow.left; rightMargin: 10; top: parent.top; bottom: parent.bottom }
                contentWidth: toolRow.implicitWidth; clip: true
                flickableDirection: Flickable.HorizontalFlick; boundsBehavior: Flickable.StopAtBounds
                interactive: contentWidth > width
                Row {
                    id: toolRow
                    height: parent.height
                    spacing: 6
                    Text { anchors.verticalCenter: parent.verticalCenter; rightPadding: 8; text: ed.ab ? "Edit " + ed.ab.shortAppName + ((ed.ab.pages || []).length > 1 && ed.ab.def && ed.ab.def.title !== ed.ab.appName ? " · " + ed.ab.def.title : "") : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold }
                    Btn { anchors.verticalCenter: parent.verticalCenter; label: "↶ Undo"; enabled: !!ed.ab && ed.ab.undoDraft.length > 0; onClicked: ed.ab.undo() }
                    Btn { anchors.verticalCenter: parent.verticalCenter; label: "↷ Redo"; enabled: !!ed.ab && ed.ab.redoDraft.length > 0; onClicked: ed.ab.redo() }
                    Btn { visible: !ed.roomy; anchors.verticalCenter: parent.verticalCenter; label: "Blocks"; on: ed.sideShown; onClicked: ed.sideShown = !ed.sideShown }
                    Sep {}
                    Btn { anchors.verticalCenter: parent.verticalCenter; label: "Make room"; on: ed.roomOn; onClicked: ed.roomOn = !ed.roomOn }
                    Btn { anchors.verticalCenter: parent.verticalCenter; label: "Snap to grid" + (ed.snapOn ? " · " + ed.grid + " px" : ""); on: ed.snapOn; onClicked: ed.snapOn = !ed.snapOn }
                    Btn { anchors.verticalCenter: parent.verticalCenter; label: "Guides"; on: ed.guidesOn; onClicked: ed.guidesOn = !ed.guidesOn }
                    Sep {}
                    Btn { id: layersBtn; anchors.verticalCenter: parent.verticalCenter; label: "Layers"; on: ed.layersShown; onClicked: { ed.layersShown = !ed.layersShown; ed.startShown = false; } }
                    Btn { id: startBtn; anchors.verticalCenter: parent.verticalCenter; label: "Start from: " + ed.startName + " ▾"; on: ed.startShown; onClicked: { ed.startShown = !ed.startShown; ed.layersShown = false; } }
                    Btn { anchors.verticalCenter: parent.verticalCenter; label: "Menus…"; on: !!ed.ab && ed.ab.menuEditor; onClicked: { if (ed.ab.menuEditor) ed.ab.menuEditor = false; else ed.ab.openMenus(); } }
                }
            }
            Row {
                id: endRow
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                spacing: 6
                Btn { label: "Cancel"; onClicked: ed.ab.cancel() }
                Btn { label: "Try it"; onClicked: ed.ab.tryIt() }
                Btn { label: "Done"; primary: true; onClicked: ed.ab.keepThis() }
            }
        }

        // ---- the block being dragged: it follows the pointer, tilted, with a shadow
        Rectangle {
            z: 31
            visible: (ed.dragLib !== "" && !ed.isPaneDrag()) || ed.dragBlock !== "" || (!!ed.moving && !ed.moving.edges && ed.roomOn)
            x: ed.raw.x - 30; y: ed.raw.y - height - 8
            rotation: -2.5
            width: ghostRow.implicitWidth + 28; height: 38; radius: 9
            color: Theme.panel2; border.color: Theme.accent; border.width: 1
            Rectangle { z: -1; anchors.fill: parent; anchors.topMargin: 8; anchors.leftMargin: 3; radius: 11; color: Qt.rgba(0, 0, 0, 0.45) }
            Row { id: ghostRow; anchors.centerIn: parent; spacing: 8
                Rectangle { width: 16; height: 16; radius: 4; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter
                    Icon { anchors.centerIn: parent; name: ed.moving ? "window" : ed.dragIcon; size: 12; color: Theme.accentInk } }
                Text { text: ed.moving ? ed.ab.labelOf(ed.moving.id) : ed.dragName; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; anchors.verticalCenter: parent.verticalCenter } }
        }
        // a pane being dragged in: where it lands
        Rectangle {
            z: 19
            visible: ed.isPaneDrag() && !!ed.target && ed.target.kind === "window"
            x: ed.sx + (ed.target && ed.target.x !== undefined ? ed.target.x : 0) * ed.k; y: ed.sy + (ed.target && ed.target.y !== undefined ? ed.target.y : 0) * ed.k
            width: (ed.target && ed.target.w ? ed.target.w : 0) * ed.k; height: (ed.target && ed.target.h ? ed.target.h : 0) * ed.k
            radius: 10; color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14); border.color: Theme.accent; border.width: 2
            Text { anchors.centerIn: parent; text: ed.dragName; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
        }

        // ---- a part's or a block's menu
        MouseArea { anchors.fill: parent; z: 34; visible: ed.menuShown; acceptedButtons: Qt.LeftButton | Qt.RightButton; onClicked: ed.menuShown = false }
        Rectangle {
            z: 35
            visible: ed.menuShown
            width: 300; height: emCol.implicitHeight + 16
            x: Math.max(8, Math.min(ed.ew - width - 8, ed.menuAt.x)); y: Math.max(8, Math.min(ed.eh - height - 8, ed.menuAt.y))
            radius: 12; color: Theme.panel; border.color: Theme.line
            Column {
                id: emCol
                x: 8; y: 8; width: parent.width - 16
                Text { width: parent.width; leftPadding: 10; topPadding: 4; bottomPadding: 6; text: ed.ab ? ed.ab.labelOf(ed.menuFor) : ""; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold }
                Repeater {
                    model: ed.moveTo ? [] : ed.menuRows
                    delegate: Rectangle {
                        required property var modelData
                        width: emCol.width; height: 34; radius: 8
                        color: emM.containsMouse ? Theme.panel3 : "transparent"
                        Text { x: 12; width: parent.width - 20; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter; text: parent.modelData[1]; color: parent.modelData[0] === "out" ? Theme.danger : Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        MouseArea { id: emM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ed.runMenu(parent.modelData[0]) }
                    }
                }
                Repeater {
                    model: !ed.moveTo ? [] : ed.menuIsBlock ? ed.ab.barIds.concat([""]) : ["front", "back"]
                    delegate: Rectangle {
                        required property string modelData
                        width: emCol.width; height: 34; radius: 8
                        color: mtM.containsMouse ? Theme.panel3 : "transparent"
                        Text { x: 12; anchors.verticalCenter: parent.verticalCenter; text: "Move to › " + (parent.modelData === "front" ? "the front" : parent.modelData === "back" ? "the back" : parent.modelData === "" ? "the window (anywhere)" : ed.ab.labelOf(parent.modelData)); color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        MouseArea { id: mtM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            onClicked: { if (ed.menuIsBlock) ed.moveBlockTo(parent.modelData); else { ed.menuShown = false; ed.ab.raise(ed.menuFor, parent.modelData === "front"); } } }
                    }
                }
            }
        }

        // ---- Right-click any part › Customize: board 2's side panel, for this part
        Loader {
            id: cust
            z: 30
            active: ed.on && !!ed.ab && ed.ab.customizeFor !== ""
            width: Math.min(560, ed.ew - 40)
            height: Math.max(300, ed.eh - ed.barH - 24)
            x: ed.ew - width - 12; y: ed.barH + 12
            Component.onCompleted: setSource("AppBlockCustomize.qml", { ab: ed.ab })
            onStatusChanged: if (status === Loader.Error) { console.warn("AppBlocks: Customize couldn't load (AppBlockCustomize.qml)"); if (ed.ab) ed.ab.customizeFor = ""; }
        }
    }
    readonly property bool custShown: cust.status === Loader.Ready && cust.active

    // ---- trying it: the app as it'll be, with a way back
    Rectangle {
        visible: !!ed.ab && ed.ab.trying
        z: 50
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 22 }
        width: tryRow.implicitWidth + 24; height: 52; radius: 16
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.98); border.color: Theme.accent
        Row {
            id: tryRow
            anchors.centerIn: parent
            spacing: 10
            Text { text: ed.ab ? "Trying " + ed.ab.shortAppName : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; anchors.verticalCenter: parent.verticalCenter }
            Btn { label: "Back to editing"; onClicked: ed.ab.backToEditing() }
            Btn { label: "Go back"; onClicked: ed.ab.goBack() }
            Btn { label: "Keep this"; primary: true; onClicked: ed.ab.keepThis() }
        }
    }

    // what was taken away: put back from the blocks
    readonly property var away: on ? ab.draft.parts.filter(p => p.hidden) : []

    // ================================================================== small parts
    component LibTile: Rectangle {
        id: lt
        property string bid: ""
        property string label: ""
        property string icon: ""
        property bool dashed: false
        width: (libCol.width - 8) / 2; height: 62; radius: 16
        color: ltM.containsMouse ? Theme.panel3 : Theme.panel2; border.color: dashed ? "transparent" : Theme.line
        Dashes { visible: lt.dashed; anchors.fill: parent; faint: true }
        Column {
            anchors.centerIn: parent
            spacing: 6
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 20; height: 20; radius: 4; color: lt.dashed ? Theme.accent : Qt.rgba(1, 1, 1, 0.82)
                Icon { anchors.centerIn: parent; name: lt.icon || "dot"; size: 13; color: lt.dashed ? Theme.accentInk : "#2a201a" }
            }
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: lt.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 12; width: Math.min(implicitWidth, lt.width - 12); elide: Text.ElideRight; horizontalAlignment: Text.AlignHCenter }
        }
        MouseArea {
            id: ltM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.OpenHandCursor
            preventStealing: true
            onPressed: m => ed.grabLib(lt.bid, ed.at(ltM, m.x, m.y))
            onPositionChanged: m => { if (pressed) ed.moveDrag(ed.at(ltM, m.x, m.y)); }
            onReleased: ed.endDrag()
        }
    }
    component Section: Column {
        id: sec
        property string title: ""
        property string kind: ""
        readonly property var items: ed.shownLib.filter(b => b.kind === kind)
        visible: items.length > 0
        width: libCol.width
        spacing: 8
        Text { text: sec.title; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.2 }
        Grid {
            columns: 2; spacing: 8
            Repeater { model: sec.items; delegate: LibTile { required property var modelData; bid: modelData.id; label: modelData.name; icon: modelData.icon } }
        }
    }
    // the dashed outline (accent), brighter when it's picked or a block would land in it
    component Dashes: Canvas {
        id: dc
        property bool lit: false
        property bool faint: false
        onLitChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            const g = getContext("2d");
            g.reset();
            g.strokeStyle = faint ? Theme.muted : Theme.accent;
            g.globalAlpha = faint ? 0.55 : lit ? 1 : 0.8;
            g.lineWidth = lit ? 3 : 2;
            g.setLineDash([8, 5]);
            const r = faint ? 10 : 8;
            g.beginPath();
            g.moveTo(r, 1); g.lineTo(width - r, 1); g.arcTo(width - 1, 1, width - 1, r, r - 1);
            g.lineTo(width - 1, height - r); g.arcTo(width - 1, height - 1, width - r, height - 1, r - 1);
            g.lineTo(r, height - 1); g.arcTo(1, height - 1, 1, height - r, r - 1);
            g.lineTo(1, r); g.arcTo(1, 1, r, 1, r - 1);
            g.closePath();
            g.stroke();
        }
    }
    component Sep: Rectangle { width: 1; height: 28; color: Theme.line; anchors.verticalCenter: parent ? parent.verticalCenter : undefined }
    component Btn: Rectangle {
        id: b
        property string label: ""
        property string icon: ""
        property bool primary: false
        property bool on: false
        property bool small: false
        signal clicked()
        width: br.implicitWidth + (small || ed.tight ? 22 : 28); height: small ? 32 : 36; radius: height / 2
        Accessible.role: Accessible.Button; Accessible.name: label
        opacity: enabled ? 1 : 0.45
        color: primary ? Theme.accent : on ? Theme.panel3 : ba.containsMouse ? Theme.panel3 : Theme.panel2
        border.color: primary ? Theme.accent : on ? Theme.accent : Theme.line
        Row { id: br; anchors.centerIn: parent; spacing: 8
            Icon { visible: b.icon !== ""; name: b.icon || "dot"; size: 14; color: b.primary ? Theme.accentInk : Theme.text; anchors.verticalCenter: parent.verticalCenter }
            Text { text: b.label; color: b.primary ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: small || ed.tight ? 13 : 14; font.weight: b.primary ? Font.DemiBold : Font.Medium; anchors.verticalCenter: parent.verticalCenter } }
        MouseArea { id: ba; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: if (b.enabled) b.clicked() }
    }
    component Mini: Rectangle {
        id: mi
        property string label: ""
        property bool danger: false
        signal clicked()
        width: mt.implicitWidth + 14; height: 24; radius: 6
        color: mm.containsMouse ? Theme.panel3 : Theme.bg2; border.color: Theme.line
        Text { id: mt; anchors.centerIn: parent; text: mi.label; color: mi.danger ? Theme.danger : Theme.text; font.family: Theme.font; font.pixelSize: 11 }
        MouseArea { id: mm; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: mi.clicked() }
    }
}
