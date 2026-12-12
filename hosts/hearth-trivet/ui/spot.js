/* Trivet's script in each AI's own page (claude.ai, chatgpt.com, grok.com; docs/TRIVET.md, "Page readers").
 * It finds the page's message box and answers with the page readers (window.__TRIVET_CONF.readers, a list of CSS
 * selectors for each part, tried in order), types what Trivet sends the way a person would (into the page's own box,
 * then its own Send), reads the answer back off the page when it's finished, and tells Trivet through spot_report.
 * What it does is shown on the page: orange "Typed by Trivet" and "Read by Trivet" tags and a dashed line around the
 * answer it's reading, drawn on a layer of its own over the page (the page's own elements are never changed).
 * It never clicks anything but the page's Send, never reads anything but the messages, and sends nothing anywhere
 * but to Trivet on this PC. */
(function () {
  'use strict';
  if (window.__trivet) return;
  const C = window.__TRIVET_CONF || {};
  // only on the AI's own page: a sign-in page on another site (auth.openai.com, accounts.x.ai, Google) is left
  // completely alone, so nothing of Trivet's runs while the owner signs in there
  if (!C.fixture && C.host && !(location.hostname === C.host || location.hostname.endsWith('.' + C.host))) return;
  let R = C.readers || {};
  const report = (msg) => { try { return window.__TAURI_INTERNALS__.invoke('spot_report', { msg }); } catch (e) { return null; } };
  const vis = (el) => !!(el && (el.offsetParent !== null || el.getClientRects().length));
  function all(list) {
    for (const s of list || []) {
      try { const f = Array.from(document.querySelectorAll(s)).filter(vis); if (f.length) return f; } catch (e) { /* a reader that isn't valid CSS: next */ }
    }
    return [];
  }
  const one = (list) => all(list)[0] || null;
  const last = (list) => { const a = all(list); return a[a.length - 1] || null; };
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  function signedIn() {
    const p = location.pathname || '/';
    if ((R.signedOutPaths || []).some((x) => p === x || p.startsWith(x + '/'))) return false;
    if (one(R.signedOut)) return false;
    if (one(R.box)) return true;
    return null;
  }
  const busy = () => !!(one(R.stop) || one(R.streaming));

  /* ---------- the layer Trivet draws on (tags and the dashed line), over the page, never in it ---------- */
  let layer = null;
  const marks = [];   // { el, text, icon, kind: 'user' | 'answer', id }
  const ICON = {
    type: '<svg viewBox="0 0 24 24"><rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h1M11 10h1M15 10h1M8 14h8"/></svg>',
    eye: '<svg viewBox="0 0 24 24"><path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/></svg>',
    branch: '<svg viewBox="0 0 24 24"><circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="8" r="2"/><path d="M6 7v10M18 10c0 4-6 3-11 8"/></svg>',
  };
  function ensureLayer() {
    if (layer && layer.isConnected) return layer;
    layer = document.createElement('trivet-layer');
    layer.setAttribute('aria-hidden', 'true');
    const st = 'all:initial;position:fixed;inset:0;pointer-events:none;z-index:2147483646;';
    layer.style.cssText = st;
    const css = document.createElement('style');
    css.textContent = '.t-tag{all:initial;position:fixed;display:inline-flex;align-items:center;gap:6px;font:600 11.5px Inter,"Noto Sans",system-ui,sans-serif;padding:3px 9px;border-radius:99px;background:rgba(40,22,10,.92);color:#ffb27e;border:1px solid rgba(255,138,61,.55);white-space:nowrap;box-sizing:border-box}' +
      '.t-tag svg{width:12px;height:12px;stroke:currentColor;fill:none;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}' +
      '.t-line{all:initial;position:fixed;outline:2px dashed rgba(255,138,61,.8);border-radius:6px;box-sizing:border-box}' +
      '.t-point{all:initial;position:fixed;outline:3px solid #ff8a3d;border-radius:8px;background:rgba(255,138,61,.12);box-sizing:border-box}' +
      '.t-say{all:initial;position:fixed;left:50%;top:12px;transform:translateX(-50%);font:600 13px Inter,system-ui,sans-serif;background:#2a1a10;color:#fff3e8;border:1px solid #ff8a3d;border-radius:10px;padding:8px 14px}';
    layer.appendChild(css);
    (document.documentElement || document.body).appendChild(layer);
    return layer;
  }
  // the part of the page an element can be seen in: the window, cut by every scrolling box around it (a chat's
  // thread scrolls under its own message box: tags never sit over that)
  function clipOf(el) {
    let c = { top: 0, left: 0, bottom: innerHeight, right: innerWidth };
    for (let p = el.parentElement; p && p !== document.documentElement && p !== document.body; p = p.parentElement) {
      const st = getComputedStyle(p);
      if (/(auto|scroll|hidden|clip)/.test(st.overflowY + ' ' + st.overflowX)) {
        const r = p.getBoundingClientRect();
        c = { top: Math.max(c.top, r.top), left: Math.max(c.left, r.left), bottom: Math.min(c.bottom, r.bottom), right: Math.min(c.right, r.right) };
      }
    }
    return c;
  }
  function draw() {
    if (!marks.length && !pointing) { if (layer) layer.querySelectorAll('.t-tag,.t-line').forEach((n) => n.remove()); return; }
    const L = ensureLayer();
    L.querySelectorAll('.t-tag,.t-line').forEach((n) => n.remove());
    for (const m of marks) {
      if (!m.el || !m.el.isConnected) continue;
      const r = m.el.getBoundingClientRect();
      if (r.width === 0) continue;
      const c = clipOf(m.el);
      if (r.bottom < c.top + 4 || r.top > c.bottom - 4) continue;
      const tag = document.createElement('span');
      tag.className = 't-tag';
      tag.innerHTML = (ICON[m.icon] || ICON.type) + '<span></span>';
      tag.lastChild.textContent = m.text;
      L.appendChild(tag);
      const tw = tag.offsetWidth || 160, th = 22;
      let x, y;
      if (m.kind === 'user') {
        // beside the bubble, at its foot, as the mockups show it (in fewer words when that's what fits there); else
        // above its right end, else just under it
        let w = tw;
        if (r.left - w - 10 < c.left + 4) {
          tag.lastChild.textContent = m.text.replace('Typed by Trivet · ', 'Trivet · ');
          w = tag.offsetWidth || 110;
        }
        if (r.left - w - 10 >= c.left + 4) { x = r.left - w - 10; y = r.bottom - th; }
        else {
          tag.lastChild.textContent = m.text;
          x = r.right - tw;
          // the message's top has scrolled away: no room that wouldn't cover the answer, so no tag till it's back
          if (r.top - th - 4 < c.top + 2) { tag.remove(); continue; }
          y = r.top - th - 4;
        }
      } else {
        const top = Math.max(r.top, c.top), bot = Math.min(r.bottom, c.bottom);
        if (m.line && bot - top > 8) {
          const ln = document.createElement('span');
          ln.className = 't-line';
          const t0 = r.top >= c.top ? r.top - 6 : c.top, b0 = r.bottom <= c.bottom ? r.bottom + 6 : c.bottom;
          ln.style.left = (r.left - 6) + 'px'; ln.style.top = t0 + 'px';
          ln.style.width = (r.width + 12) + 'px'; ln.style.height = Math.max(0, b0 - t0) + 'px';
          if (r.top < c.top) ln.style.borderTopLeftRadius = ln.style.borderTopRightRadius = '0';
          L.appendChild(ln);
        }
        x = Math.min(c.right - tw - 6, r.right - tw);
        y = Math.min(r.bottom + 10, c.bottom - th - 4);
      }
      x = Math.max(c.left + 2, Math.min(c.right - tw - 2, x));
      if (y < c.top || y + th > c.bottom + 2) { tag.remove(); continue; }
      tag.style.left = x + 'px';
      tag.style.top = y + 'px';
    }
  }
  let drawQueued = false;
  function redraw() { if (drawQueued) return; drawQueued = true; requestAnimationFrame(() => { drawQueued = false; draw(); }); }
  addEventListener('scroll', redraw, true);
  addEventListener('resize', () => { redraw(); topBar(); });
  // the page moves things as it draws: the tags follow while they're on screen (nothing runs with none, or hidden)
  setInterval(() => { if (marks.length && !document.hidden) redraw(); }, 1000);
  function mark(el, text, icon, kind, id, line) {
    if (!el) return;
    const old = marks.find((m) => m.el === el);
    if (old) { old.text = text; old.icon = icon; if (line !== undefined) old.line = line; }
    else marks.push({ el, text, icon, kind, id, line: !!line });
    while (marks.length > 40) marks.shift();
    redraw();
  }

  /* ---------- typing, the way a person would ---------- */
  let typingNow = false;
  let job = null;   // { id, before, t0, el, text, stable, lines, sentLines }
  function boxText(box) { return (box.value !== undefined && box.tagName === 'TEXTAREA') ? box.value : (box.innerText || ''); }
  function putText(box, text) {
    box.focus();
    if (box.tagName === 'TEXTAREA' || box.tagName === 'INPUT') {
      const set = Object.getOwnPropertyDescriptor(box.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype, 'value').set;
      set.call(box, text);
      box.dispatchEvent(new Event('input', { bubbles: true }));
      return;
    }
    // a rich box (ProseMirror and the like): a paste, which keeps the lines; then the plain way if that didn't take
    try {
      const sel = getSelection(); const rg = document.createRange(); rg.selectNodeContents(box); sel.removeAllRanges(); sel.addRange(rg);
      const dt = new DataTransfer(); dt.setData('text/plain', text);
      box.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    } catch (e) { /* next way */ }
    const probe = text.trim().slice(0, 40).replace(/\s+/g, ' ');
    if (!boxText(box).replace(/\s+/g, ' ').includes(probe)) {
      document.execCommand('selectAll', false, null);
      document.execCommand('insertText', false, text);
    }
    if (!boxText(box).replace(/\s+/g, ' ').includes(probe)) {
      box.textContent = text;
      box.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText', data: text }));
    }
  }
  async function type(id, text, tagText) {
    if (typingNow) return;
    typingNow = true;
    try {
      if (signedIn() === false) { report({ kind: 'typed', id, ok: false, what: 'signed-out' }); return; }
      let box = null;
      for (let i = 0; i < 30 && !(box = one(R.box)); i++) await sleep(500);   // a new chat's page is still drawing
      if (!box) { report({ kind: 'typed', id, ok: false, what: 'box' }); return; }
      const usersBefore = all(R.user).length;
      const before = all(R.answer).length;
      putText(box, text);
      await sleep(600);
      let send = null;
      for (let i = 0; i < 10; i++) { send = one(R.send); if (send && !send.disabled && send.getAttribute('aria-disabled') !== 'true') break; send = null; await sleep(300); }
      if (send) send.click();
      else box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true }));
      let sent = false;
      for (let i = 0; i < 20 && !sent; i++) {
        await sleep(400);
        const b2 = one(R.box);
        sent = all(R.user).length > usersBefore || all(R.answer).length > before || busy() || (b2 && boxText(b2).trim() === '');
      }
      if (!sent) { report({ kind: 'typed', id, ok: false, what: 'send' }); return; }
      const u = last(R.user);
      if (u) mark(u, tagText, 'type', 'user', id);
      job = { id, before, t0: Date.now(), el: null, text: '', stable: 0, lines: 0, sentLines: -1, waitFrom: Date.now() };
      report({ kind: 'typed', id, ok: true });
    } finally { typingNow = false; }
  }

  /* ---------- reading the answer back off the page ---------- */
  function blocksOf(el) {
    const out = [];
    const pres = Array.from(el.querySelectorAll('pre'));
    let acc = '';
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, null);
    const seen = new Set();
    let n;
    while ((n = walker.nextNode())) {
      if (n.nodeType === 1 && n.tagName === 'PRE' && !seen.has(n)) {
        seen.add(n);
        const codeEl = n.querySelector('code') || n;
        let code = codeEl.innerText || codeEl.textContent || '';
        const lang = ((codeEl.className || '').match(/language-([\w+#.-]+)/) || [])[1] || '';
        const lines = acc.split('\n').map((l) => l.trim()).filter(Boolean);
        let file = '';
        const fm = (lines[lines.length - 1] || '').match(/file\s*:\s*`?([^\s`*]+)`?/i);
        if (fm) file = fm[1];
        const first = code.split('\n')[0] || '';
        const cm = first.match(/^\s*(?:\/\/|#|--|<!--|\/\*)\s*file\s*:\s*([^\s*>]+)/i);
        if (!file && cm) file = cm[1];
        out.push({ file, lang, code });
        acc = '';
        // skip the pre's own text
        let skip = n; while (walker.nextNode()) { if (!skip.contains(walker.currentNode)) { walker.previousNode(); break; } }
        continue;
      }
      if (n.nodeType === 3) acc += n.textContent;
      else if (n.nodeType === 1 && /^(P|DIV|LI|H[1-6]|BR)$/.test(n.tagName)) acc += '\n';
    }
    return pres.length ? out : [];
  }
  function limitText(el) {
    const phrases = (R.limit || []).map((p) => p.toLowerCase());
    const texts = [];
    // an answer counts only when it's short (a long one that mentions limits is just an answer)
    if (el && (el.innerText || '').length < 500) texts.push(el.innerText || '');
    document.querySelectorAll('[role="alert"], [role="status"], [data-testid*="toast" i]').forEach((a) => texts.push(a.innerText || ''));
    for (const t of texts) { const l = t.toLowerCase(); const p = phrases.find((x) => l.includes(x)); if (p) return t.trim().slice(0, 200); }
    return '';
  }
  setInterval(() => {
    if (!job) return;
    const answers = all(R.answer);
    if (answers.length <= job.before) {
      const lt = limitText(null);
      if (lt && Date.now() - job.t0 > 1500) { report({ kind: 'limit', id: job.id, text: lt }); job = null; return; }
      if (Date.now() - job.waitFrom > 90000 && !busy()) { report({ kind: 'fail', id: job.id, what: 'read' }); job = null; }
      return;
    }
    const el = answers[answers.length - 1];
    if (job.el !== el) { job.el = el; job.stable = 0; }
    const text = el.innerText || '';
    const lines = text.split('\n').filter((l) => l.trim()).length;
    if (text === job.text) job.stable += 700; else { job.text = text; job.stable = 0; }
    job.lines = lines;
    mark(el, 'Trivet is reading the answer · ' + lines + ' lines so far', 'eye', 'answer', job.id, true);
    if (lines !== job.sentLines && Date.now() - (job.lastRep || 0) > 2000) { job.sentLines = lines; job.lastRep = Date.now(); report({ kind: 'reading', id: job.id, lines }); }
    const lt = limitText(el);
    if (lt && !busy() && job.stable >= 2100) { report({ kind: 'limit', id: job.id, text: lt }); job = null; return; }
    if (!busy() && job.stable >= 3500 && text.trim()) {
      const blocks = blocksOf(el);
      const mid = answers.indexOf(el) + 1;
      mark(el, 'Read by Trivet', 'eye', 'answer', job.id, true);
      report({ kind: 'answer', id: job.id, text, blocks, mid, url: location.href });
      lastRead = el;
      job = null;
    }
  }, 700);
  let lastRead = null;

  /* ---------- the owner stepping in: typing in the chat himself ---------- */
  let lastStep = 0;
  function stepped(e) {
    if (!e.isTrusted || typingNow || pointing) return;
    const box = one(R.box);
    if (!box || !(e.target === box || box.contains(e.target))) return;
    if (e.type === 'keydown' && (e.key === 'Tab' || e.key === 'Escape' || e.key.startsWith('Arrow'))) return;
    if (Date.now() - lastStep < 3000) return;
    lastStep = Date.now();
    report({ kind: 'stepin' });
  }
  document.addEventListener('keydown', stepped, true);
  document.addEventListener('paste', stepped, true);

  /* ---------- Show me the box: the owner points at it once ---------- */
  let pointing = false, hover = null, hoverEl = null, sayEl = null;
  function pick(el) {
    while (el && el !== document.body && !(el.isContentEditable && (!el.parentElement || !el.parentElement.isContentEditable)) && el.tagName !== 'TEXTAREA') el = el.parentElement;
    return el && el !== document.body ? el : null;
  }
  function selectorFor(el) {
    const esc = (s) => (window.CSS && CSS.escape) ? CSS.escape(s) : s.replace(/[^\w-]/g, '\\$&');
    const tries = [];
    if (el.id) tries.push('#' + esc(el.id));
    for (const a of ['data-testid', 'aria-label', 'placeholder', 'name', 'data-placeholder']) {
      const v = el.getAttribute(a); if (v) tries.push(el.tagName.toLowerCase() + '[' + a + '="' + v.replace(/"/g, '\\"') + '"]');
    }
    if (el.isContentEditable) tries.push(el.tagName.toLowerCase() + '[contenteditable="true"]' + (el.classList[0] ? '.' + esc(el.classList[0]) : ''));
    for (const t of tries) { try { if (document.querySelector(t) === el || Array.from(document.querySelectorAll(t)).filter(vis)[0] === el) return t; } catch (e) { /* next */ } }
    // a path of a few steps up
    const parts = []; let x = el;
    for (let i = 0; i < 5 && x && x !== document.body; i++, x = x.parentElement) {
      let p = x.tagName.toLowerCase();
      if (x.id) { parts.unshift('#' + esc(x.id)); break; }
      const sib = x.parentElement ? Array.from(x.parentElement.children).filter((c) => c.tagName === x.tagName) : [];
      if (sib.length > 1) p += ':nth-of-type(' + (sib.indexOf(x) + 1) + ')';
      parts.unshift(p);
    }
    const s = parts.join(' > ');
    try { if (document.querySelector(s) === el) return s; } catch (e) { /* none */ }
    return '';
  }
  function onMove(e) {
    hoverEl = pick(e.target);
    if (!hover) return;
    if (!hoverEl) { hover.style.display = 'none'; return; }
    const r = hoverEl.getBoundingClientRect();
    hover.style.display = 'block';
    hover.style.left = (r.left - 4) + 'px'; hover.style.top = (r.top - 4) + 'px'; hover.style.width = (r.width + 8) + 'px'; hover.style.height = (r.height + 8) + 'px';
  }
  function onClick(e) {
    if (!pointing || !e.isTrusted) return;
    e.preventDefault(); e.stopPropagation();
    const el = pick(e.target);
    if (!el) return;
    const s = selectorFor(el);
    point(false);
    report({ kind: 'pointed', selector: s });
  }
  function onKey(e) { if (pointing && e.key === 'Escape') { e.preventDefault(); point(false); report({ kind: 'pointed', selector: '' }); } }
  function point(on) {
    pointing = !!on;
    const L = ensureLayer();
    if (on) {
      hover = document.createElement('span'); hover.className = 't-point'; hover.style.display = 'none'; L.appendChild(hover);
      sayEl = document.createElement('span'); sayEl.className = 't-say'; sayEl.textContent = 'Click ' + (C.name || 'this AI') + "'s message box (where you'd type). Esc: never mind"; L.appendChild(sayEl);
      addEventListener('mousemove', onMove, true); addEventListener('click', onClick, true); addEventListener('keydown', onKey, true);
    } else {
      if (hover) hover.remove(); if (sayEl) sayEl.remove(); hover = sayEl = null;
      removeEventListener('mousemove', onMove, true); removeEventListener('click', onClick, true); removeEventListener('keydown', onKey, true);
    }
  }

  /* ---------- the page's state, live (red flag 18) ---------- */
  let lastStatus = '', lastSent = 0;
  function status(force) {
    const s = { kind: 'status', signedIn: signedIn(), box: !!one(R.box), busy: busy(), title: document.title };
    const k = JSON.stringify(s);
    if (force || k !== lastStatus || Date.now() - lastSent > 10000) { lastStatus = k; lastSent = Date.now(); report(s); }
  }
  setInterval(() => status(false), 2000);
  addEventListener('load', () => setTimeout(() => status(true), 800));

  /* ---------- short spots: the chat's own top bar goes, so the messages get the room ---------- */
  let hidden = null;
  function topBar() {
    const short = innerHeight < 520;
    if (short && !hidden) { const t = one(R.topBar); if (t) { hidden = { el: t, was: t.style.display }; t.style.display = 'none'; } }
    else if (!short && hidden) { hidden.el.style.display = hidden.was; hidden = null; }
  }
  setInterval(topBar, 3000);

  /* ---------- the controller, while this chat has the focus: Trivet's own buttons go to Trivet ---------- */
  const held = {};
  setInterval(() => {
    if (!document.hasFocus() || !navigator.getGamepads) return;
    for (const g of Array.from(navigator.getGamepads()).filter(Boolean)) {
      for (const b of [1, 2, 3, 4, 5, 8, 9]) {
        const down = !!(g.buttons[b] && g.buttons[b].pressed);
        const k = g.index + ':' + b;
        if (down && !held[k]) report({ kind: 'pad', b });
        held[k] = down;
      }
    }
  }, 100);

  window.__trivet = {
    type,
    point,
    setReaders(r) { if (r && typeof r === 'object') R = r; status(true); },
    check() { report({ kind: 'check', signedIn: signedIn(), box: !!one(R.box), answers: all(R.answer).length }); },
    // the newest answer Trivet read gets a new tag ("Read by Trivet · handed to ChatGPT", "Saved to … by Trivet")
    mark(id, text, icon) { const m = id ? marks.filter((x) => x.id === id && x.kind === 'answer').pop() : marks.filter((x) => x.kind === 'answer').pop(); if (m) { m.text = text; m.icon = icon || 'eye'; redraw(); } },
    show(mid) {
      const a = all(R.answer); const el = a[Math.max(0, Math.min(a.length - 1, (mid || a.length) - 1))];
      if (!el) return;
      el.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
      if (!marks.find((m) => m.el === el)) mark(el, 'Here', 'eye', 'answer', 'show', true);
    },
  };
  status(true);
})();
