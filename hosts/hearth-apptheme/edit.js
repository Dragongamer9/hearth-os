/* edit.js: Blocks in Hearth's web apps (Calculator, Text, Paint, Photos, Terminal, Disks, the office apps...). The owner,
 * Dec 22, 2026: "The edit needs to work in all the hearth apps ... The new edit". The same editor as Hearth's other apps
 * (hosts/hearth-ui/src/studio.rs): the window steps back and stays live, the blocks panel is beside it, any edge or corner
 * of a part sizes it and the others make room, a part dragged beside another docks there or changes places with it,
 * Take away and put back, Describe it, Undo and Redo; nothing is kept until Done, Cancel puts everything back.
 *
 * One file for every app: apptheme.rs puts it in each window (editlayout.rs keeps what Done saved). An app needs nothing
 * of its own. The parts are found on the page (its header, panes, side lists, bars); data-part="Name" names one, and
 * data-whole on an element keeps it one part; data-pen is where the ✎ goes, data-small on the body a small window's app. Nothing in the page is moved in the document: a changed layout is only CSS
 * (parts placed on the window, the boxes between them display: contents), so the app's own code never notices. An app
 * nobody changed is exactly as it was. A layout is used only while every part on show is one it knows (a mode or a page
 * with other parts has its own), and in a small window the app's own small layout is used.
 *
 * Ways in: the ✎ in the app's top bar, right-click on an empty place > Edit layout, Ctrl+Shift+L.
 */
(function (root) {
  'use strict';
  // ------------------------------------------------------------------ the rules (tests: hosts/linux/test/test_web_edit.py)
  const TOUCH = 1.5, MIN = 40, BAR = 96;
  const facing = { left: 'right', right: 'left', top: 'bottom', bottom: 'top' };
  const level = s => s === 'left' || s === 'right';
  const side = (r, s) => s === 'left' ? r.x : s === 'right' ? r.x + r.w : s === 'top' ? r.y : r.y + r.h;
  function setSide(r, s, v) {
    if (s === 'left') { r.w += r.x - v; r.x = v; } else if (s === 'right') r.w = v - r.x;
    else if (s === 'top') { r.h += r.y - v; r.y = v; } else r.h = v - r.y;
  }
  const isBar = r => Math.min(r.w, r.h) <= BAR && Math.max(r.w, r.h) >= Math.min(r.w, r.h) * 2;
  const across = r => r.w >= r.h;
  const holds = (r, x, y) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
  function beside(a, b, s) {
    const l = level(s), a0 = l ? a.y : a.x, a1 = a0 + (l ? a.h : a.w), b0 = l ? b.y : b.x, b1 = b0 + (l ? b.h : b.w);
    return Math.max(a0, b0) < Math.min(a1, b1) - 0.5;
  }
  /** How small a part goes: MIN, and a bar no thinner than the app made it (`m`), so its buttons are never cut off. */
  const least = (r, k) => Math.min(r[k], Math.max(MIN, (r.m && r.m[k]) || 0));
  const copy = rs => rs.map(r => Object.assign({}, r));
  /** A side dragged to `to`: the line between the parts moves, so everything against it goes with it. */
  function sizeSide(rs, i, s, to, page) {
    const was = side(rs[i], s), on = [[i, s]];
    for (let k = 0; k < on.length; k++) {
      const [a, t] = on[k];
      rs.forEach((r, j) => { if (!on.some(o => o[0] === j) && Math.abs(side(r, facing[t]) - was) <= TOUCH && beside(rs[a], r, t)) on.push([j, facing[t]]); });
    }
    let lo = 0, hi = level(s) ? page.w : page.h;
    for (const [j, t] of on) {
      const r = rs[j];
      if (t === 'left') hi = Math.min(hi, r.x + r.w - least(r, 'w')); else if (t === 'right') lo = Math.max(lo, r.x + least(r, 'w'));
      else if (t === 'top') hi = Math.min(hi, r.y + r.h - least(r, 'h')); else lo = Math.max(lo, r.y + least(r, 'h'));
    }
    to = Math.max(lo, Math.min(hi, to));
    for (const [j, t] of on) setSide(rs[j], t, to);
    return to;
  }
  const sideMoves = (r, s, page) => s === 'left' ? r.x > TOUCH : s === 'right' ? page.w - r.x - r.w > TOUCH : s === 'top' ? r.y > TOUCH : page.h - r.y - r.h > TOUCH;
  /** Part i made bigger (k > 0) or smaller by that share, wherever it can give or take; false when it can't. */
  function grown(rs, i, k, page) {
    const was = JSON.stringify(rs);
    for (const [p, q, v] of [['right', 'left', rs[i].w * k], ['bottom', 'top', rs[i].h * k]]) {
      const s = sideMoves(rs[i], p, page) ? p : sideMoves(rs[i], q, page) ? q : null;
      if (s) sizeSide(rs, i, s, side(rs[i], s) + (s === p ? v : -v), page);
    }
    return JSON.stringify(rs) !== was;
  }
  /** What dropping part `me` (-1: one being put back) at x, y does: {j, side} beside another, {j} in its place, or null. */
  function dockAt(rs, me, bar, x, y) {
    if (me >= 0 && holds(rs[me], x, y)) return null;
    const j = rs.findIndex((r, k) => k !== me && holds(r, x, y));
    if (j < 0) return null;
    const t = rs[j];
    if (isBar(t) && across(t)) {
      if (bar && me >= 0) return { j };
      const near = s => { let b = -1; rs.forEach((r, k) => { if (k !== j && k !== me && !(isBar(r) && across(r)) && Math.abs(side(r, facing[s]) - side(t, s)) <= 2 && beside(t, r, s) && (b < 0 || r.w * r.h > rs[b].w * rs[b].h)) b = k; }); return b; };
      for (const s of y > t.y + t.h / 2 ? ['bottom', 'top'] : ['top', 'bottom']) { const k = near(s); if (k >= 0) return { j: k, side: facing[s] }; }
      return null;
    }
    const fx = (x - t.x) / Math.max(1, t.w), fy = (y - t.y) / Math.max(1, t.h);
    if (bar) return { j, side: fy < 0.5 ? 'top' : 'bottom' };
    const e = [[fx, 'left'], [1 - fx, 'right'], [fy, 'top'], [1 - fy, 'bottom']].sort((a, b) => a[0] - b[0]);
    return me >= 0 && e[0][0] > 0.3 ? { j } : { j, side: e[0][1] };
  }
  /** Part i is leaving: the ones that together fill one of its sides grow into its place. */
  function closeGap(rs, i) {
    const g = rs[i];
    for (const s of g.w <= g.h ? ['right', 'left', 'bottom', 'top'] : ['bottom', 'top', 'right', 'left']) {
      const l = level(s), g0 = l ? g.y : g.x, g1 = g0 + (l ? g.h : g.w), w = [];
      let len = 0, fits = true;
      rs.forEach((r, j) => {
        if (j === i || Math.abs(side(r, facing[s]) - side(g, s)) > TOUCH || !beside(g, r, s)) return;
        const r0 = l ? r.y : r.x, r1 = r0 + (l ? r.h : r.w);
        if (r0 < g0 - TOUCH || r1 > g1 + TOUCH || (isBar(r) && across(r) !== l)) fits = false;
        len += r1 - r0; w.push(j);
      });
      if (fits && w.length && Math.abs(len - (g1 - g0)) <= 2 * TOUCH) { const to = side(g, facing[s]); for (const j of w) setSide(rs[j], facing[s], to); return true; }
    }
    return false;
  }
  /** A strip of part j on that side, never more than half of it. */
  function makeRoom(rs, j, s, w, h) {
    const t = rs[j], l = level(s), have = l ? t.w : t.h, n = Math.round(Math.max(Math.min(MIN, have / 2), Math.min(l ? w : h, have / 2)));
    const r = Object.assign({}, t);
    if (s === 'left') r.w = n; else if (s === 'right') { r.x = t.x + t.w - n; r.w = n; } else if (s === 'top') r.h = n; else { r.y = t.y + t.h - n; r.h = n; }
    setSide(t, s, side(r, facing[s]));
    return r;
  }
  function dock(rs, i, d) {
    if (!d.side) { const a = rs[i]; rs[i] = rs[d.j]; rs[d.j] = a; return; }
    const me = rs[i];
    closeGap(rs, i);
    rs[i] = { x: -1e4, y: -1e4, w: 0, h: 0 };
    rs[i] = makeRoom(rs, d.j, d.side, me.w, me.h);
  }
  const over = rs => rs.some((a, i) => rs.slice(i + 1).some(b => Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) > TOUCH && Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > TOUCH));
  /** The boxes on the page made to meet: each side goes half way to what's across a small gap; what's left is each part's
   *  own space around it, kept as it was. */
  function cells(boxes, page) {
    const out = copy(boxes), GAP = 44;
    for (const s of ['left', 'right', 'top', 'bottom']) {
      const sg = s === 'left' || s === 'top' ? -1 : 1, end = sg < 0 ? 0 : level(s) ? page.w : page.h;
      boxes.forEach((r, i) => {
        const v = side(r, s);
        let near = null;
        boxes.forEach((o, j) => { if (j === i || !beside(r, o, s)) return; const d = (side(o, facing[s]) - v) * sg; if (d > -6 && (near === null || d < near)) near = d; });
        const wall = (end - v) * sg;
        if (near !== null && near <= wall) { if (near <= GAP) setSide(out[i], s, Math.round((v + sg * near / 2) * 2) / 2); }
        else if (wall <= GAP) setSide(out[i], s, end);
      });
    }
    return out;
  }
  /** A line across the window, so it stays right in another size of window: near an edge it keeps its distance (a bar stays
   *  as tall as it is, a side list as wide), else its share of the window. [share, px] */
  function line(v, len, near) {
    if (v <= 0.5) return [0, 0];
    if (v >= len - 0.5) return [1, 0];
    if (v <= near && v < len * 0.4) return [0, Math.round(v * 10) / 10];
    if (len - v <= near && len - v < len * 0.4) return [1, -Math.round((len - v) * 10) / 10];
    return [Math.round(v / len * 1e5) / 1e5, 0];
  }
  const lineAt = (l, len) => l[0] * len + l[1];
  function toLines(r, page) { return [line(r.x, page.w, 380), line(r.y, page.h, 170), line(r.x + r.w, page.w, 380), line(r.y + r.h, page.h, 170)]; }
  function fromLines(a, page) { const x = lineAt(a[0], page.w), y = lineAt(a[1], page.h); return { x, y, w: lineAt(a[2], page.w) - x, h: lineAt(a[3], page.h) - y }; }
  function lineCss(l, less) { const px = l[1] - (less || 0); return 'calc(' + +(l[0] * 100).toFixed(4) + '% ' + (px < 0 ? '- ' + -px : '+ ' + px) + 'px)'; }
  function css(a, pad) {
    const w = [a[2][0] - a[0][0], a[2][1] - a[0][1]], h = [a[3][0] - a[1][0], a[3][1] - a[1][1]];
    return 'position:absolute!important;margin:0!important;box-sizing:border-box!important;right:auto!important;bottom:auto!important;transform:none!important;min-width:0!important;min-height:0!important;max-width:none!important;max-height:none!important;'
      + 'left:' + lineCss(a[0], -pad[3]) + '!important;top:' + lineCss(a[1], -pad[0]) + '!important;width:' + lineCss(w, pad[1] + pad[3]) + '!important;height:' + lineCss(h, pad[0] + pad[2]) + '!important;';
  }
  /** Which kept layout fits what the app shows now: every part on show is one it knows; the one with the least missing. */
  function pick(layouts, ids) {
    let best = null, miss = 1e9;
    for (const k of Object.keys(layouts || {})) {
      const p = layouts[k];
      if (!p || !p.parts || !ids.every(i => p.parts[i])) continue;
      const m = Object.keys(p.parts).length - ids.length;
      if (m < miss) { best = k; miss = m; }
    }
    return best;
  }
  const model = { sizeSide, sideMoves, dockAt, closeGap, makeRoom, dock, over, cells, line, toLines, fromLines, css, pick, isBar, holds, grown };
  if (typeof module !== 'undefined' && module.exports) { module.exports = model; return; }

  // ------------------------------------------------------------------ the page
  if (root.__hearthEdit || root.top !== root) return;
  const doc = root.document, KEPT = root.__hearthEditKept || {}, APP = root.__hearthEditApp || { id: 'app' };
  delete root.__hearthEditKept;
  const FILE = (root.location.pathname.split('/').pop() || 'index.html').replace(/\.html?$/, '') || 'index';
  let pages = KEPT.pages || {}, PAGE = FILE, layouts = pages[PAGE] || {};
  /** One page can be several apps (Write, Sheets and Slides): each has its own layouts. */
  function which() { const a = doc.body && doc.body.dataset.app, k = a ? FILE + '-' + a : FILE; if (k !== PAGE) { PAGE = k; layouts = pages[k] || {}; } }
  // a small app (Emoji) says data-small: its layout holds in its own small window
  const small = () => doc.body && 'small' in doc.body.dataset, WIDE = () => small() ? 320 : 600, TALL = 340;
  const base = root.location.protocol === 'theater:' ? 'theater://app/__edit/' : /Windows/.test(root.navigator.userAgent) ? 'http://hearthedit.localhost/' : 'hearthedit://localhost/';
  const talk = (what, body) => root.fetch(base + what + (body === undefined ? '' : '?q=' + encodeURIComponent(JSON.stringify(body)))).then(r => r.json());

  let host = null, parts = [], wraps = [], now = null, ed = null;

  const shown = e => { const c = root.getComputedStyle(e); if (c.display === 'none' || c.visibility === 'hidden') return null; const r = e.getBoundingClientRect(); return r.width > 3 && r.height > 3 ? { c, r } : null; };
  const words = e => Array.from(e.childNodes).some(n => n.nodeType === 3 && n.textContent.trim());
  const SKIP = /^(SCRIPT|STYLE|TEMPLATE|LINK|META|NOSCRIPT|HEARTH-EDIT|DIALOG|SVG|BR)$/;
  const LEAF = /^(CANVAS|VIDEO|IFRAME|IMG|TABLE|UL|OL|FORM|INPUT|TEXTAREA|SELECT|BUTTON|P|PRE|A|LABEL|HEADER|FOOTER|NAV|ASIDE|H1|H2|H3)$/;
  function kids(e, all) {
    const out = [];
    for (const k of e.children) {
      if (SKIP.test(k.tagName.toUpperCase()) || k.id === 'hearth-edit-pen') continue;
      const s = shown(k);
      if (!s || (s.c.position === 'fixed' && !k.dataset.part) || (!all && s.c.position === 'absolute')) continue;
      out.push({ e: k, r: s.r, c: s.c });
    }
    return out;
  }
  /** The box the app is in: down from the body while one child is nearly all of it. */
  function findRoot() {
    let e = doc.body;
    for (let n = 0; e && n < 6; n++) {
      if ('parts' in e.dataset) break;
      // (an app laid over the whole window: position: fixed)
      const whole = Array.from(e.children).filter(x => !SKIP.test(x.tagName.toUpperCase())).map(x => ({ e: x, s: shown(x) })).find(x => x.s && /fixed|absolute/.test(x.s.c.position) && x.s.r.width * x.s.r.height > root.innerWidth * root.innerHeight * 0.95);
      if (whole && !kids(e).length && !LEAF.test(whole.e.tagName)) { e = whole.e; continue; }
      const k = kids(e);
      if (k.length !== 1 || words(e) || LEAF.test(k[0].e.tagName)) break;
      if (k[0].r.width * k[0].r.height < root.innerWidth * root.innerHeight * 0.8 && k[0].r.height < root.innerHeight * 0.8) break;
      e = k[0].e;
    }
    return e;
  }
  function split(e, depth, out, wr, vw, vh) {
    const k = kids(e), c = root.getComputedStyle(e);
    const scrolls = /auto|scroll/.test(c.overflowX + c.overflowY) && depth > 0;
    const big = k.filter(x => x.r.width * x.r.height > 0);
    const r = e.getBoundingClientRect();
    if (depth > 0 && (e.dataset.part || 'whole' in e.dataset || LEAF.test(e.tagName) || scrolls || words(e) || big.length < 2 || big.length > 7 || depth > 4 || c.display.indexOf('inline') === 0
      || r.width * r.height < vw * vh * 0.4 || big.some(x => x.r.width < 60 && x.r.height < 60)
      // sections one under another deep in the page are its content, not panes (unless the app names them)
      || (depth > 1 && big.every(x => x.r.width > r.width * 0.8) && !big.every(x => x.e.id || x.e.dataset.part))
      || (/grid|flex/.test(c.display) && c.flexWrap === 'wrap') || Array.from(e.children).some(x => { const s = shown(x); return s && s.c.position === 'absolute' && s.r.width * s.r.height > r.width * r.height * 0.5; }))) { out.push(e); return; }
    if (depth > 0) wr.push(e);
    for (const x of big) split(x.e, depth + 1, out, wr, vw, vh);
  }
  const human = s => { s = String(s || '').replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[-_]+/g, ' ').trim().toLowerCase(); return s ? s[0].toUpperCase() + s.slice(1) : ''; };
  const NAMES = { header: 'Top bar', footer: 'Bottom bar', aside: 'Side list', nav: 'Menu', main: 'Main view', bar: 'Top bar', topbar: 'Top bar', side: 'Side list', hints: 'Button hints', status: 'Status bar', stage: 'Canvas', props: 'Properties', calc: 'Keypad', pad: 'Keypad', editors: 'Text', foot: 'Bottom bar', top: 'Top bar', scroll: 'List', detail: 'Details', details: 'Details', left: 'List', ed: 'Editor', strip: 'Picture strip', panel: 'Search', map: 'Map', panes: 'Terminal', empty: 'Start page', home: 'Start page', view: 'Main view', body: 'Main view', sec: 'Heading', memrow: 'Memory keys', pane: 'Pane' };
  function nameOf(e) {
    if (e.dataset.part) return e.dataset.part;
    const a = e.getAttribute('aria-label'); if (a && a.length < 32) return a;
    const key = (e.id || (e.classList[0] || '')).toLowerCase();
    if (NAMES[key]) return NAMES[key];
    const h = e.querySelector('h1,h2,h3'); if (h && h.textContent.trim() && h.textContent.trim().length < 28 && !/^(HEADER|FOOTER)$/.test(e.tagName)) return h.textContent.trim();
    return human(e.id) || NAMES[e.tagName.toLowerCase()] || human(e.classList[0]) || 'Part';
  }
  function idOf(e, seen) {
    let i = e.dataset.part ? 'p-' + e.dataset.part.toLowerCase().replace(/[^a-z0-9]+/g, '-') : e.id ? '#' + e.id : e.tagName.toLowerCase() + (e.classList[0] ? '.' + e.classList[0] : '');
    let n = 1; const b = i;
    while (seen.has(i)) i = b + '~' + ++n;
    seen.add(i);
    return i;
  }
  function look() {
    host = findRoot();
    const vw = root.innerWidth, vh = root.innerHeight, els = [], wr = [], seen = new Set();
    split(host, 0, els, wr, vw, vh);
    const h = host.getBoundingClientRect();
    // panes laid over the app's window (Photos' bars over its picture) count too, unless small (a toast, a badge)
    for (const w of [host].concat(wr)) for (const k of kids(w, true)) if (k.c.position === 'absolute' && els.indexOf(k.e) < 0 && wr.indexOf(k.e) < 0 && k.c.pointerEvents !== 'none' && (k.e.dataset.part || k.r.width > h.width * 0.35 || k.r.height > h.height * 0.35) && !k.e.classList.contains('toast')) els.push(k.e);
    wraps = wr;
    parts = els.map(e => { const r = e.getBoundingClientRect(); return { e, id: idOf(e, seen), name: nameOf(e), box: { x: r.left - h.left, y: r.top - h.top, w: r.width, h: r.height } }; });
    const twice = {}; for (const p of parts) twice[p.name] = (twice[p.name] || 0) + 1;
    const cnt = {}; for (const p of parts) if (twice[p.name] > 1) { cnt[p.name] = (cnt[p.name] || 0) + 1; p.name += ' ' + cnt[p.name]; }
    return { w: h.width, h: Math.min(h.height, vh - Math.max(0, h.top)), left: h.left, top: h.top, full: h.height };
  }

  // -------- the CSS a changed layout is
  const styleEl = () => { let s = doc.getElementById('hearth-edit-css'); if (!s) { s = doc.createElement('style'); s.id = 'hearth-edit-css'; (doc.head || doc.documentElement).appendChild(s); } return s; };
  let marked = [];
  function clear() { for (const e of marked) e.removeAttribute('data-he'); marked = []; const s = doc.getElementById('hearth-edit-css'); if (s && s.textContent) s.textContent = ''; now = null; }
  const mark = (e, v) => { e.setAttribute('data-he', v); marked.push(e); };
  function pieces(e) {
    let b = e;
    for (let n = 0; n < 3; n++) { const k = Array.from(b.children).filter(x => !SKIP.test(x.tagName.toUpperCase()) && x.id !== 'hearth-edit-pen'); if (k.length === 1 && k[0].children.length > 1) b = k[0]; else break; }
    if (!/flex|grid/.test(root.getComputedStyle(b).display)) return [];
    const seen = new Set(), out = [];
    for (const k of b.children) {
      if (SKIP.test(k.tagName.toUpperCase()) || k.id === 'hearth-edit-pen') continue;
      const t = (k.getAttribute('title') || k.getAttribute('aria-label') || k.textContent || '').replace(/\s*\([^)]*\)\s*$/, '').replace(/\s+/g, ' ').trim();
      if (!t || t.length > 40) continue;
      let i = k.id ? '#' + k.id : (k.dataset.act || k.dataset.mode || k.dataset.k || t).slice(0, 40);
      if (seen.has(i)) continue;
      seen.add(i); out.push({ e: k, id: i, name: t });
    }
    return out.length > 1 && out.length <= 30 ? out : [];
  }
  function put(lay, page) {
    const byId = {}; for (const p of parts) byId[p.id] = p;
    let c = '';
    {
      mark(host, 'root');
      const cs = root.getComputedStyle(host);
      const dy = Math.max(0, page.top) + Math.max(0, root.innerHeight - page.top - page.h);
      c += '[data-he="root"]{' + (cs.position === 'static' ? 'position:relative!important;' : '') + 'min-height:0!important;height:calc(100vh - ' + Math.round(dy) + 'px)!important;padding:0!important;overflow:hidden!important}';
    }
    wraps.forEach(w => mark(w, 'wrap'));
    if (wraps.length) c += '[data-he="wrap"]{display:contents!important}';
    let n = 0;
    for (const id of Object.keys(lay.parts)) {
      const p = byId[id], l = lay.parts[id];
      if (!p) continue;
      n++;
      mark(p.e, 'p' + n);
      c += l.off ? '[data-he="p' + n + '"]{display:none!important}' : '[data-he="p' + n + '"]{' + css(l.at, l.pad) + '}';
      const own = lay.own && lay.own[id];
      if (own) pieces(p.e).forEach(k => {
        const at = (own.order || []).indexOf(k.id), off = (own.off || []).indexOf(k.id) >= 0;
        if (at < 0 && !off) return;
        n++; mark(k.e, 'k' + n);
        c += '[data-he="k' + n + '"]{' + (off ? 'display:none!important' : 'order:' + (at + 1) + '!important') + '}';
      });
    }
    styleEl().textContent = c;
    for (const id of Object.keys(lay.parts)) {     // what no longer fits its place can be scrolled to
      const p = byId[id];
      if (p && !lay.parts[id].off && root.getComputedStyle(p.e).overflowY === 'visible' && (p.e.scrollHeight > p.e.clientHeight + 6 || p.e.scrollWidth > p.e.clientWidth + 6) && !isBar({ w: p.e.clientWidth, h: p.e.clientHeight })) styleEl().textContent += '[data-he="' + p.e.getAttribute('data-he') + '"]{overflow:auto!important}';
    }
  }
  let sig = '', page = null, quiet = false;
  const told = () => { try { root.dispatchEvent(new Event('hearth-edit')); } catch (e) { /* the app's own */ } };   // the editor opened or closed
  const tell = () => { quiet = true; try { root.dispatchEvent(new Event('resize')); } catch (e) { /* the app's own */ } quiet = false; };
  function apply() {
    if (ed) return;
    which();
    const was = sig;
    clear();
    page = look();
    const k = root.innerWidth >= WIDE() && root.innerHeight >= TALL && parts.length > 1 ? pick(layouts, parts.map(p => p.id)) : null;
    if (k) { put(layouts[k], page); now = k; }
    sig = parts.map(p => p.id).join('|') + '>' + (k || '');
    if (sig !== was) tell();
    watch();
  }

  // the app shows other parts (a mode, a side list opened): the layout for those. Only its boxes are watched, so a clock
  // ticking or a list filling costs nothing.
  let seer = null, soon = 0;
  function watch() {
    if (seer) seer.disconnect();
    if (!root.MutationObserver) return;
    seer = new root.MutationObserver(list => { if (list.some(m => m.type === 'childList' || m.oldValue !== m.target.getAttribute(m.attributeName))) { if ((now || ed) && list.some(m => m.type === 'childList')) again(); else later(); } });
    const at = { attributes: true, attributeOldValue: true, attributeFilter: ['class', 'hidden', 'style'] };
    for (const e of new Set([host].concat(wraps))) { seer.observe(e, Object.assign({ childList: true }, at)); for (const k of e.children) if (e !== k && !SKIP.test(k.tagName.toUpperCase())) seer.observe(k, at); }
  }
  /** The app drew itself again (new boxes, the same parts): its layout goes on them at once, before anything is painted.
   *  An app that places things over its own page by itself (Trivet's chats) calls this first. */
  function again() {
    if (!ed) { if (Object.keys(layouts).length) apply(); return; }
    clear();
    const was = parts, p = look();
    if (parts.length !== was.length || parts.some(x => !ed.names[x.id])) { const have = parts; parts = was.map(x => have.find(y => y.id === x.id) || x); }
    for (const x of parts) x.name = ed.names[x.id] || x.name;
    if (p.full > 0 && !ed.stop) draw(); else { put(ed.lay, page); styleEl().textContent += fit(); }
    watch();
  }
  function later() { if (soon || ed) return; soon = root.setTimeout(() => { soon = 0; if (Object.keys(layouts).length) apply(); else { clear(); page = look(); watch(); } pen(); }, 60); }

  // ------------------------------------------------------------------ ways in
  const can = () => root.innerWidth >= WIDE() && root.innerHeight >= TALL && parts.length > 1;
  const PEN = '<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19z"/><path d="M14.5 6.5l3 3"/></svg>';
  function pen() {
    let b = doc.getElementById('hearth-edit-pen');
    const want = can() && !ed;
    if (!want) { if (b) b.style.display = 'none'; return; }
    const bars = parts.filter(p => isBar(p.box) && across(p.box) && p.box.y < root.innerHeight * 0.25 && /flex/.test(root.getComputedStyle(p.e).display) && root.getComputedStyle(p.e).flexDirection.indexOf('column') < 0 && !/^(BUTTON|INPUT)$/.test(p.e.tagName)).sort((a, z) => a.box.y - z.box.y);
    const said = doc.querySelector('[data-pen]'), bar = said || (bars[0] && bars[0].e);
    if (b && b.parentNode === (bar || doc.documentElement)) { b.style.display = 'inline-flex'; return; }
    if (b) b.remove();
    b = doc.createElement('button');
    b.id = 'hearth-edit-pen'; b.type = 'button'; b.title = 'Edit layout (Ctrl+Shift+L)'; b.setAttribute('aria-label', 'Edit layout'); b.tabIndex = -1;
    b.innerHTML = PEN;
    b.style.cssText = 'display:inline-flex;align-items:center;justify-content:center;flex:none;width:34px;height:34px;padding:0;margin:0 0 0 6px;border:0;border-radius:var(--r,8px);background:transparent;color:var(--muted,#999);cursor:pointer;opacity:.85;order:9999;'
      + (bar ? 'align-self:center;' : 'position:fixed;right:14px;bottom:14px;z-index:2147480000;background:var(--panel2,#333);box-shadow:0 2px 10px #0006;');
    b.addEventListener('mouseenter', () => { b.style.color = 'var(--text,#fff)'; });
    b.addEventListener('mouseleave', () => { b.style.color = 'var(--muted,#999)'; });
    for (const t of ['mousedown', 'pointerdown']) b.addEventListener(t, e => e.stopPropagation());
    b.addEventListener('click', e => { e.stopPropagation(); e.preventDefault(); open(); });
    (bar || doc.documentElement).appendChild(b);
  }
  function menu(x, y) {
    const m = doc.createElement('hearth-edit'), s = m.attachShadow({ mode: 'open' });
    s.innerHTML = '<style>:host{all:initial}button{position:fixed;left:' + Math.min(x, root.innerWidth - 180) + 'px;top:' + Math.min(y, root.innerHeight - 50) + 'px;z-index:2147483000;display:flex;gap:9px;align-items:center;font:14px ' + 'var(--font,sans-serif);color:var(--text,#fff);background:var(--panel,#222);border:1px solid var(--line,#444);border-radius:10px;padding:10px 16px;box-shadow:0 8px 28px #0008;cursor:pointer}button:hover{background:var(--panel3,#333)}</style><button>' + PEN + 'Edit layout</button>';
    const off = () => { m.remove(); doc.removeEventListener('pointerdown', out, true); doc.removeEventListener('keydown', out, true); };
    const out = e => { if (e.composedPath().indexOf(m) < 0) off(); };
    s.querySelector('button').addEventListener('click', () => { off(); open(); });
    doc.documentElement.appendChild(m);
    doc.addEventListener('pointerdown', out, true); doc.addEventListener('keydown', out, true);
  }
  root.addEventListener('contextmenu', e => {
    if (e.defaultPrevented || ed || !can() || (root.getSelection && String(root.getSelection()))) return;
    if (e.target.closest && e.target.closest('input,textarea,select,[contenteditable],a[href],img,video,canvas')) return;
    e.preventDefault(); menu(e.clientX, e.clientY);
  });
  root.addEventListener('keydown', e => { if (!ed && e.ctrlKey && e.shiftKey && !e.altKey && e.code === 'KeyL' && can()) { e.preventDefault(); e.stopPropagation(); open(); } }, true);

  // ------------------------------------------------------------------ the editor
  const UI = `
  :host{all:initial}
  *{box-sizing:border-box;font-family:var(--font,sans-serif)}
  .back{position:fixed;inset:0;z-index:2147482000;color:var(--text,#fff);font-size:14px;user-select:none;-webkit-user-select:none;touch-action:none}
  .top{position:absolute;left:0;right:0;top:0;height:60px;display:flex;align-items:center;gap:8px;padding:0 16px;background:var(--panel,#222);border-bottom:1px solid var(--line,#444)}
  .top b{font-size:16px;font-weight:650;margin-right:6px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .sp{flex:1}
  button{font-size:14px;color:var(--text,#fff);background:var(--panel2,#333);border:1px solid var(--line,#444);border-radius:var(--r,8px);padding:0 14px;height:36px;cursor:pointer;white-space:nowrap}
  button:hover{background:var(--panel3,#444)} button:disabled{opacity:.4;cursor:default}
  button:focus-visible,input:focus-visible{outline:2px solid var(--accent,#f80);outline-offset:1px}
  button.go{background:var(--accent,#f80);color:var(--ink,#000);border-color:transparent;font-weight:650}
  .side{position:absolute;right:0;top:60px;bottom:0;width:320px;background:var(--panel,#222);border-left:1px solid var(--line,#444);padding:16px;overflow:auto;display:flex;flex-direction:column;gap:14px;touch-action:pan-y}
  .side.under{display:none} .back.list .side.under{display:flex;width:min(320px,86vw)}
  h3{margin:0;font-size:12px;letter-spacing:.06em;color:var(--muted,#aaa);font-weight:600;text-transform:uppercase}
  .say{border:1px solid var(--accent,#f80);border-radius:12px;padding:12px;display:flex;flex-direction:column;gap:9px}
  .say .l{font-weight:600}.row{display:flex;gap:8px}
  input{flex:1;min-width:0;height:36px;border-radius:var(--r,8px);border:1px solid var(--line,#444);background:var(--bg,#111);color:var(--text,#fff);padding:0 11px;font-size:14px;user-select:text;-webkit-user-select:text}
  .note{font-size:13px;line-height:1.35;color:var(--muted,#aaa)} .note.bad{color:var(--danger,#e66)}
  .li{display:flex;align-items:center;gap:8px;min-height:40px;padding:0 6px 0 12px;border-radius:var(--r,8px);background:var(--panel2,#333);border:1px solid transparent;cursor:pointer}
  .li:hover{background:var(--panel3,#444)} .li.on{border-color:var(--accent,#f80)} .li span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .li button{height:30px;padding:0 9px;background:transparent;border-color:transparent} .li button:hover{background:var(--bg2,#222)} .li.gone span{opacity:.5}
  .col{display:flex;flex-direction:column;gap:6px}
  .stage{position:absolute;overflow:visible;cursor:default}
  .bx{position:absolute;border:1.5px dashed color-mix(in srgb,var(--accent,#f80) 60%,transparent);border-radius:6px;cursor:grab}
  .bx:hover{background:color-mix(in srgb,var(--accent,#f80) 9%,transparent)}
  .bx.on{border:2.5px solid var(--accent,#f80);z-index:5} .bx.drag{cursor:grabbing;background:color-mix(in srgb,var(--accent,#f80) 22%,transparent);z-index:9;opacity:.9}
  .tag{position:absolute;left:8px;top:8px;max-width:calc(100% - 52px);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:12px;font-weight:600;padding:4px 9px;border-radius:7px;background:var(--panel,#222);color:var(--text,#fff);border:1px solid var(--line,#444);pointer-events:none}
  .bx.on .tag{background:var(--accent,#f80);color:var(--ink,#000);border-color:transparent}
  .less{position:absolute;right:6px;top:6px;width:28px;height:28px;padding:0;border-radius:50%;display:none;z-index:8;font-size:18px;line-height:1;background:#f4f4f6;color:#16161a;border:0} .bx.on .less,.bx:hover .less{display:block}
  .bx.low .tag{top:50%;transform:translateY(-50%);display:none} .bx.low:hover .tag,.bx.low.on .tag{display:block} .bx.low .less{top:50%;transform:translateY(-50%)}
  .g{position:absolute;z-index:6;touch-action:none}
  .g.l,.g.r{top:12px;bottom:12px;width:22px;cursor:ew-resize} .g.t,.g.b{left:12px;right:12px;height:22px;cursor:ns-resize}
  .g.l{left:-11px}.g.r{right:-11px}.g.t{top:-11px}.g.b{bottom:-11px}
  .g.c{width:30px;height:30px;z-index:7}.g.lt{left:-15px;top:-15px;cursor:nwse-resize}.g.rt{right:-15px;top:-15px;cursor:nesw-resize}.g.lb{left:-15px;bottom:-15px;cursor:nesw-resize}.g.rb{right:-15px;bottom:-15px;cursor:nwse-resize}
  .g i{position:absolute;inset:0;margin:auto;background:#fff;border:1px solid #0005;border-radius:9px;display:none} .bx.on .g i{display:block}
  .g.l i,.g.r i{width:8px;height:min(42px,60%)} .g.t i,.g.b i{height:8px;width:min(42px,60%)} .g.c i{width:15px;height:15px;border-radius:50%} .g:hover i{background:var(--accent,#f80)}
  .land{position:absolute;display:none;border-radius:8px;background:color-mix(in srgb,var(--accent,#f80) 34%,transparent);border:2px solid var(--accent,#f80);z-index:7;pointer-events:none;align-items:center;justify-content:center;font-weight:650;font-size:14px;text-shadow:0 1px 4px #000}
  .hint{position:absolute;text-align:center;color:var(--muted,#aaa);font-size:13px}`;
  const h = (tag, cls, text) => { const e = doc.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };

  function open() {
    if (ed) return;
    clear(); page = look();
    if (!can()) return;
    const ids = parts.map(p => p.id), was = pick(layouts, ids), boxes = parts.map(p => p.box);
    // a page longer than the window: what's below it is brought in, so all of it can be seen and moved
    if (page.full > page.h + 4) { const k = page.h / page.full; boxes.forEach(b => { b.y *= k; b.h *= k; }); }
    // parts laid over one another in the app (bars over a picture): the biggest gives way
    const flat = copy(boxes);
    const cs = cells(flat, page);
    const start = { parts: {}, own: {} };
    parts.forEach((p, i) => { const c = cs[i], b = flat[i]; start.parts[p.id] = { at: toLines(c, page), pad: [b.y - c.y, c.x + c.w - b.x - b.w, c.y + c.h - b.y - b.h, b.x - c.x].map(v => Math.max(0, Math.round(v))) }; });
    const mine = was ? JSON.parse(JSON.stringify(layouts[was])) : null;
    ed = { key: ids.slice().sort().join('|'), was, original: start, lay: mine || start, own: !!mine, past: [], next: [], sel: null, sayNote: '', sayBad: false, busy: false, names: {}, least: {} };
    parts.forEach(p => { ed.names[p.id] = p.name; });
    parts.forEach((p, i) => { const r = fromLines(start.parts[p.id].at, page); if (isBar(r)) ed.least[p.id] = across(r) ? { h: r.h } : { w: r.w }; });
    if (over(rects().map(x => x.r))) flatten();
    build(); draw(); told();
    root.addEventListener('resize', sized); root.addEventListener('keydown', keys, true); doc.addEventListener('focusin', keep, true);
    pen(); padLoop();
  }
  function flatten() {   // overlapping panes: each bar keeps its strip at its edge, the biggest part takes the rest
    const l = rects(), big = l.reduce((a, b) => b.r.w * b.r.h > a.r.w * a.r.h ? b : a), rest = l.filter(x => x !== big), m = { x: 0, y: 0, w: page.w, h: page.h };
    const rs = [m];
    for (const x of rest.sort((a, b) => (isBar(b.r) && across(b.r)) - (isBar(a.r) && across(a.r)))) {
      const r = x.r, s = isBar(r) && across(r) || r.w > r.h * 1.4 ? (r.y + r.h / 2 < page.h / 2 ? 'top' : 'bottom') : (r.x + r.w / 2 < page.w / 2 ? 'left' : 'right');
      x.r = makeRoom(rs, 0, s, r.w, r.h);
    }
    big.r = rs[0];
    ed.lay = JSON.parse(JSON.stringify(ed.lay));
    for (const x of l) { ed.lay.parts[x.id].at = toLines(x.r, page); ed.lay.parts[x.id].pad = [0, 0, 0, 0]; }
    ed.original = JSON.parse(JSON.stringify(ed.lay));
  }
  /** The parts on show, with their cells in this window. */
  function rects(lay) { lay = lay || ed.lay; return Object.keys(lay.parts).filter(i => !lay.parts[i].off && ed.names[i]).map(i => ({ id: i, r: Object.assign(fromLines(lay.parts[i].at, page), ed.least[i] ? { m: ed.least[i] } : {}) })); }
  function setRects(lay, list) { for (const x of list) lay.parts[x.id].at = toLines(x.r, page); }
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  function change(f, live) {
    const n = JSON.parse(JSON.stringify(ed.lay));
    if (f(n) === false || same(n, ed.lay)) return false;
    if (!live) { ed.past.push(ed.lay); ed.next = []; }
    ed.lay = n; ed.own = true; draw();
    return true;
  }
  function undo() { if (!ed.past.length) return; ed.next.push(ed.lay); ed.lay = ed.past.pop(); draw(); }
  function redo() { if (!ed.next.length) return; ed.past.push(ed.lay); ed.lay = ed.next.pop(); draw(); }
  function away(id) {
    if (rects().length < 2) { note('One part has to stay.'); return; }
    change(l => { const a = rects(l), i = a.findIndex(x => x.id === id), rs = a.map(x => x.r); closeGap(rs, i); setRects(l, a.filter(x => x.id !== id)); l.parts[id].off = true; });
    if (ed.sel === id) ed.sel = null;
    draw();
  }
  function back(id, d) {
    change(l => {
      const a = rects(l), rs = a.map(x => x.r), was = fromLines(l.parts[id].at, page);
      if (!d) d = dockAt(rs, -1, isBar(was) && across(was), was.x + was.w / 2, was.y + was.h / 2) || { j: rs.reduce((m, r, k) => r.w * r.h > rs[m].w * rs[m].h ? k : m, 0), side: 'right' };
      const r = makeRoom(rs, d.j, d.side || 'right', was.w, was.h);
      setRects(l, a); l.parts[id].at = toLines(r, page); delete l.parts[id].off;
    });
    ed.sel = id; draw();
  }
  function move(id, d) { change(l => { const a = rects(l), rs = a.map(x => x.r); dock(rs, a.findIndex(x => x.id === id), d); a.forEach((x, i) => { x.r = rs[i]; }); setRects(l, a); }); }
  /** To a side of the window, or a corner. */
  function toPlace(id, where) {
    const a = rects(), i = a.findIndex(x => x.id === id), me = a[i].r, bar = isBar(me) && across(me);
    const x = /left/.test(where) ? 2 : /right/.test(where) ? page.w - 2 : page.w / 2, y = /top/.test(where) ? 2 : /bottom/.test(where) ? page.h - 2 : page.h / 2;
    const d = dockAt(a.map(q => q.r), i, bar, x, y);
    if (!d) return false;
    move(id, d); return true;
  }
  function grow(id, k) {
    return change(l => {
      const a = rects(l);
      if (!grown(a.map(x => x.r), a.findIndex(x => x.id === id), k, page)) return false;
      setRects(l, a);
    });
  }
  const canGrow = (id, k) => { const a = rects(), i = a.findIndex(x => x.id === id); return i >= 0 && grown(a.map(x => x.r), i, k, page); };
  const note = (t, bad) => { ed.sayNote = t; ed.sayBad = !!bad; draw(); };

  function build() {
    const el = ed.el = doc.createElement('hearth-edit'), s = el.attachShadow({ mode: 'open' }), st = h('style'); st.textContent = UI; s.appendChild(st);
    const b = ed.back = h('div', 'back'); s.appendChild(b);
    ed.stage = h('div', 'stage'); ed.land = h('div', 'land'); ed.hint = h('div', 'hint');
    const top = h('div', 'top'); ed.title = h('b', '', 'Editing ' + APP.name); top.appendChild(ed.title);
    const btn = (t, f, cls, tip) => { const x = h('button', cls, t); x.addEventListener('click', f); if (tip) x.title = tip; top.appendChild(x); return x; };
    top.appendChild(h('span', 'sp'));
    ed.bUndo = btn('↶ Undo', undo, '', 'Ctrl+Z'); ed.bRedo = btn('↷ Redo', redo, '', 'Ctrl+Shift+Z');
    ed.bOrig = btn('Back to the original', () => change(l => { l.parts = JSON.parse(JSON.stringify(ed.original.parts)); l.own = {}; }));
    ed.bList = btn('▤ Blocks', () => b.classList.toggle('list'));
    btn('Cancel', () => close(false), '', 'Esc'); btn('Done', () => close(true), 'go', 'Enter');
    ed.side = h('div', 'side');
    const say = h('div', 'say'), l = h('div', 'l', 'Describe it'), row = h('div', 'row'), inp = ed.inp = h('input'), mk = ed.mk = h('button', 'go', 'Make it');
    inp.placeholder = 'Say what you\'d like changed'; inp.maxLength = 500; inp.setAttribute('aria-label', 'Describe it');
    row.append(inp, mk); ed.note = h('div', 'note'); say.append(l, row, ed.note);
    mk.addEventListener('click', ask); inp.addEventListener('keydown', e => { e.stopPropagation(); if (e.key === 'Enter') ask(); if (e.key === 'Escape') inp.blur(); });
    ed.inside = h('div', 'col'); ed.list = h('div', 'col');
    ed.side.append(say, ed.inside, ed.list);
    b.append(ed.stage, ed.hint, top, ed.side);
    b.addEventListener('contextmenu', e => { e.preventDefault(); e.stopPropagation(); });
    ed.stage.addEventListener('pointerdown', down);
    doc.documentElement.appendChild(el);
  }
  function fit() {
    const narrow = root.innerWidth < 1000, side = narrow ? 0 : 320, m = 34, w = root.innerWidth - side - m * 2, hh = root.innerHeight - 60 - m * 2 - 14;
    ed.side.classList.toggle('under', narrow); ed.bList.style.display = narrow ? '' : 'none';
    for (const x of [ed.bRedo, ed.bOrig]) x.style.display = root.innerWidth < 760 ? 'none' : '';
    ed.title.style.display = root.innerWidth < 520 ? 'none' : '';
    const k = Math.min(1, w / page.w, hh / page.h), x = m + (w - page.w * k) / 2, y = 60 + m + (hh - page.h * k) / 2;
    ed.k = k; ed.x = x; ed.y = y;
    Object.assign(ed.stage.style, { left: x + 'px', top: y + 'px', width: page.w * k + 'px', height: page.h * k + 'px' });
    Object.assign(ed.hint.style, { left: '0', right: side + 'px', top: y + page.h * k + 16 + 'px' });
    return 'html{background:var(--bg2,#111)!important;overflow:hidden!important}[data-he="root"]{width:' + page.w + 'px!important;height:' + page.h + 'px!important;transform-origin:0 0!important;transform:translate(' + (x - page.left) + 'px,' + (y - page.top) + 'px) scale(' + k + ')!important;pointer-events:none!important}';
  }
  function draw() {
    if (!ed || !ed.el) return;
    clear(); put(ed.lay, page);
    styleEl().textContent += fit();
    ed.bUndo.disabled = !ed.past.length; ed.bRedo.disabled = !ed.next.length; ed.bOrig.disabled = same(ed.lay.parts, ed.original.parts) && !Object.keys(ed.lay.own || {}).length;
    const st = ed.stage, list = rects(); st.textContent = '';
    ed.box = {};
    for (const x of list) {
      const b = h('div', 'bx' + (x.id === ed.sel ? ' on' : '') + (x.r.h * ed.k < 46 ? ' low' : '')); b.dataset.id = x.id; ed.box[x.id] = b;
      Object.assign(b.style, { left: x.r.x * ed.k + 'px', top: x.r.y * ed.k + 'px', width: x.r.w * ed.k + 'px', height: x.r.h * ed.k + 'px' });
      b.appendChild(h('div', 'tag', ed.names[x.id]));
      const m = h('button', 'less', '−'); m.title = 'Take away'; m.setAttribute('aria-label', 'Take away ' + ed.names[x.id]);
      m.addEventListener('pointerdown', e => e.stopPropagation()); m.addEventListener('click', () => away(x.id)); b.appendChild(m);
      const can = s => sideMoves(x.r, s, page);
      const grip = (c, sides) => { if (!sides.every(can)) return; const g = h('div', 'g ' + c); g.dataset.sides = sides.join(' '); g.appendChild(h('i')); b.appendChild(g); };
      grip('l', ['left']); grip('r', ['right']); grip('t', ['top']); grip('b', ['bottom']);
      grip('c lt', ['left', 'top']); grip('c rt', ['right', 'top']); grip('c lb', ['left', 'bottom']); grip('c rb', ['right', 'bottom']);
      st.appendChild(b);
    }
    st.appendChild(ed.land); ed.land.style.display = 'none';
    ed.hint.textContent = ed.sel ? 'Drag ' + ed.names[ed.sel] + ' beside another part, or onto its middle to change places · drag any edge to size it' : 'Drag a part to move it · drag any edge to size it · the others make room';
    // Describe it
    ed.mk.textContent = ed.busy ? 'Working…' : 'Make it'; ed.mk.disabled = ed.busy;
    ed.note.textContent = ed.sayNote || '“make the ' + ed.names[list[list.length - 1].id].toLowerCase() + ' bigger” · “hide the ' + ed.names[list[0].id].toLowerCase() + '”'; ed.note.className = 'note' + (ed.sayBad ? ' bad' : '');
    // inside the picked part
    ed.inside.textContent = '';
    const p = ed.sel && parts.find(q => q.id === ed.sel), ks = p ? pieces(p.e) : [];
    if (p) {
      ed.inside.appendChild(h('h3', '', ed.names[p.id]));
      const r = h('div', 'row'), b = (t, f, no) => { const x = h('button', '', t); if (no) { x.disabled = true; x.title = no; } x.addEventListener('click', f); r.appendChild(x); };
      const has = list.some(q => q.id === p.id);
      b('Bigger', () => grow(p.id, 0.15), has && canGrow(p.id, 0.15) ? '' : 'There\'s no more room: take something else away, or make it smaller'); b('Smaller', () => grow(p.id, -0.13), has && canGrow(p.id, -0.13) ? '' : 'It\'s as small as it goes'); b('Take away', () => away(p.id), list.length < 2 ? 'One part has to stay' : '');
      ed.inside.appendChild(r);
    }
    if (ks.length) {
      const own = (ed.lay.own || {})[p.id] || {}, order = own.order || [], sorted = ks.slice().sort((a, b) => (order.indexOf(a.id) + 1 || 0) - (order.indexOf(b.id) + 1 || 0));
      const setOwn = f => change(l => { l.own = l.own || {}; const o = l.own[p.id] = Object.assign({ order: sorted.map(q => q.id), off: [] }, l.own[p.id]); if (!o.order.length) o.order = sorted.map(q => q.id); f(o); });
      sorted.forEach((q, i) => {
        const gone = (own.off || []).indexOf(q.id) >= 0, li = h('div', 'li' + (gone ? ' gone' : '')); li.appendChild(h('span', '', q.name));
        const x = (t, tip, f, dis) => { const y = h('button', '', t); y.title = tip; y.setAttribute('aria-label', tip + ' ' + q.name); y.disabled = !!dis; y.addEventListener('click', f); li.appendChild(y); };
        const shift = d => setOwn(o => { const a = o.order, n = a.indexOf(q.id); a.splice(n, 1); a.splice(n + d, 0, q.id); });
        x('◂', 'Earlier', () => shift(-1), i === 0); x('▸', 'Later', () => shift(1), i === sorted.length - 1);
        x(gone ? '+' : '−', gone ? 'Put back' : 'Take away', () => setOwn(o => { o.off = gone ? o.off.filter(z => z !== q.id) : o.off.concat([q.id]); }));
        ed.inside.appendChild(li);
      });
    }
    // every part, and what was taken away
    ed.list.textContent = '';
    const gone = Object.keys(ed.lay.parts).filter(i => ed.lay.parts[i].off && ed.names[i]);
    if (gone.length) { ed.list.appendChild(h('h3', '', 'Taken away')); for (const i of gone) { const li = h('div', 'li'); li.appendChild(h('span', '', ed.names[i])); const b = h('button', '', '+ Put back'); li.appendChild(b); li.addEventListener('click', () => back(i)); ed.list.appendChild(li); } }
    ed.list.appendChild(h('h3', '', 'Parts of ' + APP.name));
    for (const x of list) { const li = h('div', 'li' + (x.id === ed.sel ? ' on' : '')); li.appendChild(h('span', '', ed.names[x.id])); const b = h('button', '', '−'); b.title = 'Take away'; b.setAttribute('aria-label', 'Take away ' + ed.names[x.id]); b.addEventListener('click', e => { e.stopPropagation(); away(x.id); }); li.appendChild(b); li.addEventListener('click', () => { ed.sel = x.id; draw(); }); ed.list.appendChild(li); }
  }

  // -------- dragging: a part, or one of its edges
  function down(e) {
    if (e.button) return;
    const g = e.target.closest('.g'), b = e.target.closest('.bx');
    if (!b) { ed.sel = null; draw(); return; }
    e.preventDefault();
    const id = b.dataset.id, x0 = e.clientX, y0 = e.clientY, before = ed.lay, sides = g ? g.dataset.sides.split(' ') : null;
    if (ed.sel !== id) { ed.sel = id; draw(); }
    const start = rects(), i = start.findIndex(x => x.id === id); let moved = false, d = null;
    const mv = e2 => {
      const dx = (e2.clientX - x0) / ed.k, dy = (e2.clientY - y0) / ed.k;
      if (!moved && Math.hypot(dx, dy) * ed.k < 5) return;
      moved = true;
      if (sides) {
        const a = start.map(x => ({ id: x.id, r: Object.assign({}, x.r) })), rs = a.map(x => x.r);
        for (const s of sides) sizeSide(rs, i, s, Math.round((side(start[i].r, s) + (level(s) ? dx : dy)) / 4) * 4, page);
        ed.lay = JSON.parse(JSON.stringify(before)); setRects(ed.lay, a); draw();
      } else {
        const bx = ed.box[id], r = start[i].r, px = (e2.clientX - ed.x) / ed.k, py = (e2.clientY - ed.y) / ed.k;
        bx.classList.add('drag'); bx.style.transform = 'translate(' + dx * ed.k + 'px,' + dy * ed.k + 'px)';
        d = dockAt(start.map(x => x.r), i, isBar(r) && across(r), px, py);
        const l = ed.land.style;
        if (!d) { l.display = 'none'; return; }
        const t = start[d.j].r; let q = Object.assign({}, t);
        if (d.side) q = makeRoom(start.map(x => Object.assign({}, x.r)), d.j, d.side, r.w, r.h);
        ed.land.textContent = d.side ? '' : 'Change places';
        Object.assign(l, { display: 'flex', left: q.x * ed.k + 'px', top: q.y * ed.k + 'px', width: q.w * ed.k + 'px', height: q.h * ed.k + 'px' });
      }
    };
    const end = (ok) => {
      root.removeEventListener('pointermove', mv, true); root.removeEventListener('pointerup', up, true); root.removeEventListener('pointercancel', no, true); ed && (ed.stop = null);
      if (!ed) return;
      if (sides) { const n = ed.lay; ed.lay = before; if (ok && moved && !same(n, before)) { ed.past.push(before); ed.next = []; ed.lay = n; } draw(); }
      else if (ok && moved && d) move(id, d); else draw();
    };
    const up = () => end(true), no = () => end(false);
    ed.stop = no;
    root.addEventListener('pointermove', mv, true); root.addEventListener('pointerup', up, true); root.addEventListener('pointercancel', no, true);
  }

  // -------- keys and the controller
  function next(dx, dy) {
    const a = rects(); if (!a.length) return null;
    const me = a.find(x => x.id === ed.sel); if (!me) return a[0].id;
    const cx = me.r.x + me.r.w / 2, cy = me.r.y + me.r.h / 2; let best = null, bd = 1e9;
    for (const x of a) { if (x === me) continue; const ex = x.r.x + x.r.w / 2 - cx, ey = x.r.y + x.r.h / 2 - cy, along = ex * dx + ey * dy, off = Math.abs(ex * dy) + Math.abs(ey * dx); if (along > 4 && along + off * 2 < bd) { bd = along + off * 2; best = x.id; } }
    return best;
  }
  function step(dx, dy, how) {
    if (how === 'size') { change(l => { const a = rects(l), rs = a.map(x => x.r), i = a.findIndex(x => x.id === ed.sel); if (i < 0) return false; const p = dx ? 'right' : 'bottom', q = dx ? 'left' : 'top', s = sideMoves(rs[i], p, page) ? p : q; if (!sideMoves(rs[i], s, page)) return false; sizeSide(rs, i, s, side(rs[i], s) + 24 * (dx || dy) * (s === p ? 1 : -1), page); setRects(l, a); }); return; }
    const n = next(dx, dy); if (!n) return;
    if (how === 'move' && ed.sel) { const a = rects(); move(ed.sel, { j: a.findIndex(x => x.id === n) }); } else { ed.sel = n; draw(); }
  }
  function keys(e) {
    if (!ed) return;
    const t = e.composedPath()[0], typing = t && t.tagName === 'INPUT', btn = t && t.tagName === 'BUTTON' && ed.el.shadowRoot.contains(t);
    if (typing && e.key !== 'F2') { return; }
    const k = e.key, arrow = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[k];
    if (k === 'Tab') { e.stopImmediatePropagation(); return; }
    if (btn && (k === 'Enter' || k === ' ')) { e.stopImmediatePropagation(); return; }
    e.preventDefault(); e.stopImmediatePropagation();
    if (arrow) step(arrow[0], arrow[1], e.shiftKey ? 'size' : e.ctrlKey ? 'move' : '');
    else if (k === 'Escape') { if (ed.stop) ed.stop(); else close(false); }
    else if (k === 'Enter') close(true);
    else if ((k === 'Delete' || k === 'Backspace') && ed.sel) away(ed.sel);
    else if (e.ctrlKey && (k === 'y' || k === 'Y' || (e.shiftKey && k.toLowerCase() === 'z'))) redo();
    else if (e.ctrlKey && k.toLowerCase() === 'z') undo();
  }
  function keep(e) { if (ed && e.target !== ed.el && e.target.blur) e.target.blur(); }   // the app's own boxes can't be typed in meanwhile
  let held = {}, taken = false, raf = 0;
  function padLoop() {
    const real = root.navigator.getGamepads && root.navigator.getGamepads.bind(root.navigator);
    if (!real) return;
    // the app reads the controller itself: while editing it sees none, so a press is never both
    try { Object.defineProperty(root.navigator, 'getGamepads', { configurable: true, value: () => (ed ? [] : real()) }); taken = true; } catch (e) { taken = false; }
    held = null;
    const f = () => {
      if (!ed) { if (raf) root.clearInterval(raf); raf = 0; if (taken) try { delete root.navigator.getGamepads; } catch (e) { /* it reads them all the same */ } return; }
      const g = Array.from(real() || []).filter(Boolean), p = {};
      for (const q of g) q.buttons.forEach((b, i) => { if (b.pressed) p[i] = true; });
      if (held) for (const i of Object.keys(p)) if (!held[i]) press(+i, p);
      held = p;
    };
    raf = root.setInterval(f, 50);
  }
  let carry = false;
  function press(i, p) {
    const d = { 12: [0, -1], 13: [0, 1], 14: [-1, 0], 15: [1, 0] }[i];
    if (d) step(d[0], d[1], carry ? 'move' : '');
    else if (i === 0) { if (!ed.sel) step(1, 0, ''); else { carry = !carry; note(carry ? 'Picked up: the D-pad moves it. A puts it down.' : ''); } }
    else if (i === 1) { if (carry) { carry = false; note(''); } else close(true); }
    else if (i === 2 && ed.sel) away(ed.sel);
    else if (i === 3) { const g = Object.keys(ed.lay.parts).find(z => ed.lay.parts[z].off && ed.names[z]); if (g) back(g); }
    else if (i === 4 && ed.sel) grow(ed.sel, -0.13); else if (i === 5 && ed.sel) grow(ed.sel, 0.15);
    else if (i === 8) undo(); else if (i === 9) close(true);
  }

  // -------- Describe it: small changes to what's here, put in place as if done by hand
  function ask() {
    const t = ed.inp.value.trim(); if (!t || ed.busy) return;
    ed.busy = true; note('Working on it…');
    const lay = ed.lay, P = ['top left', 'top right', 'bottom left', 'bottom right', 'left', 'right', 'top', 'bottom'];
    const ctx = { what: 'the ' + APP.name + ' window', sizes: true, makes: false, places: P.map(p => ({ id: p, words: [p] })),
      kinds: Object.keys(lay.parts).filter(i => ed.names[i]).map(i => ({ id: i, name: ed.names[i], words: [ed.names[i].toLowerCase()] })),
      blocks: rects().map(x => ({ id: x.id, kind: x.id, name: ed.names[x.id] })) };
    const me = ed;
    talk('say', [t, ctx]).then(r => {
      if (ed !== me) return;
      ed.busy = false;
      if (!r || r.ok !== true) { note((r && r.error) || 'Nothing was changed. Say it another way.', true); return; }
      const did = [], n0 = ed.past.length;
      for (const o of r.do || []) {
        const n = ed.names[o.block], there = n && !ed.lay.parts[o.block].off; if (!n) continue;
        if (o.op === 'remove') { if (there) { const c = ed.past.length; away(o.block); if (ed.past.length > c) did.push(n + ' taken away'); } continue; }
        if (!there) { back(o.block); did.push(n + ' is back'); }
        if (o.where && toPlace(o.block, o.where)) did.push(n + ' moved to the ' + o.where);
        if (o.size) { const big = o.size === 'bigger' || o.size === 'large' || o.size === 'wide' || o.size === 'tall'; if (grow(o.block, big ? 0.22 : -0.18)) did.push(n + ' is ' + (big ? 'bigger' : 'smaller')); }
        ed.sel = there || ed.lay.parts[o.block].off !== true ? o.block : ed.sel;
      }
      if (ed.past.length > n0 + 1) ed.past.length = n0 + 1;    // one Undo for all of it
      ed.inp.value = '';
      note(did.length ? did.join(' · ') + '.' : 'Nothing was changed: it\'s like that already.');
    }).catch(() => { if (ed === me) { ed.busy = false; note('Describe it couldn\'t be reached. The parts can still be moved by hand.', true); } });
  }

  function sized() { if (ed && !quiet) { if (root.innerWidth < WIDE || root.innerHeight < TALL) return; const w = root.innerWidth, hh = root.innerHeight; page.w = Math.max(200, w - page.left * 2); page.h = Math.max(200, hh - page.top); draw(); } }
  function close(ok) {
    const e = ed; if (!e) return;
    if (e.stop) e.stop();
    ed = null; carry = false;
    root.removeEventListener('resize', sized); root.removeEventListener('keydown', keys, true); doc.removeEventListener('focusin', keep, true);
    if (e.el) e.el.remove();
    if (ok && e.past.length) {
      const plain = same(e.lay.parts, e.original.parts) && !Object.keys(e.lay.own || {}).length, key = e.was || e.key, before = layouts;
      layouts = Object.assign({}, layouts);
      if (plain) delete layouts[key]; else layouts[key] = e.lay;
      pages[PAGE] = layouts;
      talk('keep', { page: PAGE, key, layout: plain ? null : e.lay }).then(r => { if (!r || r.ok !== true) throw new Error((r && r.error) || ''); })
        .catch(x => { layouts = pages[PAGE] = before; sig = ''; apply(); pen(); toast('The layout couldn\'t be saved' + (x && x.message ? ': ' + x.message : '') + '. Nothing was changed.'); });
    }
    sig = ''; apply(); pen(); told(); tell();
  }
  function toast(t) { const m = doc.createElement('hearth-edit'), s = m.attachShadow({ mode: 'open' }); s.innerHTML = '<style>:host{all:initial}div{position:fixed;left:50%;bottom:28px;transform:translateX(-50%);z-index:2147483000;max-width:80vw;font:14px var(--font,sans-serif);color:var(--text,#fff);background:var(--panel,#222);border:1px solid var(--line,#444);border-radius:12px;padding:12px 18px;box-shadow:0 8px 28px #0008}</style><div></div>'; s.querySelector('div').textContent = t; doc.documentElement.appendChild(m); root.setTimeout(() => m.remove(), 6000); }

  root.__hearthEdit = { open, close, again, editing: () => !!ed, state: () => ({ editing: !!ed, parts: parts.map(p => ({ id: p.id, name: p.name })), using: now, lay: ed ? ed.lay : now ? layouts[now] : null, note: ed ? ed.sayNote : '' }), model };
  const begin = () => {
    if (!APP.name) { const t = doc.title.split(/ [–—|-] /).pop().trim(); APP.name = t && t.length < 32 ? t : human(APP.id.replace(/^hearth-/, '')); }
    talk('get').then(k => { if (k && k.pages && !ed) { pages = k.pages; const n = pages[PAGE] || {}; if (!same(n, layouts)) { layouts = n; sig = ''; apply(); pen(); } } }).catch(() => {});
    apply(); pen();
    root.setTimeout(() => { apply(); pen(); }, 400); root.setTimeout(() => { apply(); pen(); }, 1500);   // (what the app drew after it opened)
  };
  const TRY = root.__hearthEditTry || '';   // CI's pictures (editlayout.rs)
  if (TRY) root.setTimeout(() => {
    open();
    if (!ed || TRY !== 'change') return;
    const a = rects().filter(x => !isBar(x.r)), x = a.sort((p, q) => p.r.w * p.r.h - q.r.w * q.r.h)[0] || rects()[0];
    ed.sel = x.id; if (!grow(x.id, 0.3)) grow(x.id, -0.2); draw();
    root.setTimeout(() => close(true), 8000);
  }, 5000);
  let rs = 0;
  root.addEventListener('resize', () => { if (quiet || ed) return; root.clearTimeout(rs); rs = root.setTimeout(() => { apply(); pen(); }, 80); });
  if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', () => root.setTimeout(begin, 0)); else begin();
})(typeof window !== 'undefined' ? window : globalThis);
