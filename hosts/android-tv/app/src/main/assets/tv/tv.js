/* Hearth TV's page: the core (Android bridge, settings, focus with the remote, screens, looks, toasts).
   The screens are in their own files and register themselves with hearthTV.screen(name, {render, act, ...}). */
(function () {
  'use strict';
  var N = window.HearthTVNative || null;   // Android (Bridge.kt); null in a plain browser (CI's page check)
  var HL = window.HearthTVLooks;            // looks.js
  var waiting = {}, seq = 0;
  var T = window.hearthTV = {
    N: N, screens: {}, cur: null, arg: null, stack: [], data: {}, toastText: '', layer: null,
    settings: {}, state: {}, profile: null
  };

  // ---------- Android ----------
  T.call = function (method) {                 // a slow one: a promise for hearthTV.done(id, result)
    var args = [].slice.call(arguments, 1);
    return new Promise(function (resolve) {
      if (!N || !N[method]) return resolve(null);
      var id = 'c' + (++seq); waiting[id] = resolve;
      try { N[method].apply(N, [id].concat(args)); } catch (e) { delete waiting[id]; resolve(null); }
    });
  };
  T.done = function (id, r) { var f = waiting[id]; delete waiting[id]; if (f) f(r); };
  T.n = function (method) {                    // a quick one: the answer now
    var args = [].slice.call(arguments, 1);
    if (!N || !N[method]) return null;
    try { return N[method].apply(N, args); } catch (e) { return null; }
  };
  T.json = function (method) { var r = T.n.apply(null, arguments); try { return r ? JSON.parse(r) : null; } catch (e) { return null; } };
  T.log = function (s) { T.n('log', String(s)); };
  window.addEventListener('error', function (e) { T.log('error: ' + e.message + ' @' + (e.filename || '').split('/').pop() + ':' + e.lineno); });

  // ---------- Settings (red flag 9: only changed keys go to Android, which merges them into the file) ----------
  var DEFAULTS = {
    setupDone: false, look: 'steam', sub: '', mode: 'dark', accent: '', wallpaper: '',
    // Hearth's own look (looks.js): "own" is the palette in look and sub. hearthMoved: it has come up once.
    hearthLook: 'arcade', hearthMoved: false, followPc: true, followPcId: '',
    home: { hero: true, rotate: 7, rowApps: true, rowKeep: true, rowNew: true, rowTheater: false },
    homeApps: null,                // package names in order; null = the first-start choice
    cleanup: { watch: true },
    inputs: { names: {}, hidden: {}, button: true, autoSwitch: true, backHome: true, startOn: 'hearth' },
    profiles: [{ id: 'p1', name: 'Me', color: 'steam', kids: false }], pin: '', pinOn: false,
    media: { app: 'jellyfin', quality: 'original', autoQuality: true, subs: 'off', wake: true, tailscale: true, libraries: {} },
    link: { sendTo: true, friends: true },
    saver: { after: 10, pictures: 'media', clock: true },
    player: { frame: true, hdr: 'auto', night: false, dialog: false, out: 'tv', subSize: 'm' },
    pointer: { speed: 'normal', size: 'm', startOn: true },   // the remote's pointer on websites (pointer.js)
    updates: { auto: false }
  };
  T.DEFAULTS = DEFAULTS;
  function filled(s) {             // defaults per key, filled in when read; never written by reading
    var o = JSON.parse(JSON.stringify(DEFAULTS));
    Object.keys(s || {}).forEach(function (k) {
      if (s[k] && typeof s[k] === 'object' && !Array.isArray(s[k]) && o[k] && typeof o[k] === 'object' && !Array.isArray(o[k])) {
        Object.keys(s[k]).forEach(function (j) { o[k][j] = s[k][j]; });
      } else o[k] = s[k];
    });
    return o;
  }
  T.loadSettings = function () {
    var got = T.json('settings'); T.readOk = !!got;
    var raw = got || (function () { try { return JSON.parse(localStorage.getItem('hearthtv.settings') || '{}'); } catch (e) { return {}; } })();
    T.raw = raw; T.settings = filled(raw);
    T.state = T.json('state') || {};
    var ev = T.n('settingsEvent'); if (ev) setTimeout(function () { T.toast(ev); }, 1500);
  };
  /** Changes one setting (a whole top-level key, or key.sub for one value inside it). */
  T.set = function (path, value) {
    var parts = path.split('.'), top = parts[0], patch = {};
    if (parts.length === 1) { patch[top] = value; }
    else {
      var obj = JSON.parse(JSON.stringify((T.raw && T.raw[top]) || {}));
      obj[parts[1]] = value; patch[top] = obj;
    }
    var merged = T.n('settingsMerge', JSON.stringify(patch));
    if (merged) { try { T.raw = JSON.parse(merged); } catch (e) {} }
    else { T.raw = T.raw || {}; T.raw[top] = patch[top]; try { localStorage.setItem('hearthtv.settings', JSON.stringify(T.raw)); } catch (e) {} }
    T.settings = filled(T.raw);
  };
  /** Several settings in one save (null takes a key away). */
  T.setMany = function (patch) {
    var merged = T.n('settingsMerge', JSON.stringify(patch));
    if (merged) { try { T.raw = JSON.parse(merged); } catch (e) {} }
    else { T.raw = T.raw || {}; Object.keys(patch).forEach(function (k) { if (patch[k] === null) delete T.raw[k]; else T.raw[k] = patch[k]; }); try { localStorage.setItem('hearthtv.settings', JSON.stringify(T.raw)); } catch (e) {} }
    T.settings = filled(T.raw);
  };
  /** Hearth's look comes up once on a TV that had another (looks.js); what it had is kept for the one press back. */
  T.moveToHearth = function () {
    if (N && !T.readOk) return false;          // the settings couldn't be read: change nothing, ask again next time
    var p = HL.moveToHearth(T.raw); if (!p) return false;
    T.setMany(p); return !!p.styleBefore;
  };
  T.backToBefore = function () {
    var p = HL.backToBefore(T.raw); if (!p) return false;
    T.setMany(p); T.applyLook(); T.toast('Back to how it looked before · Settings › Personalization has Hearth\'s looks'); T.render(); return true;
  };
  T.setState = function (patch) { var r = T.n('stateMerge', JSON.stringify(patch)); if (r) try { T.state = JSON.parse(r); } catch (e) {} else Object.assign(T.state, patch); };

  // ---------- Looks (Hearth OS's palettes.json: every look, sub-theme, Black set, accent; Gold when it lands) ----------
  T.palettes = null;
  var ANIM = { tide: 'slate-horizon', zen: 'slate-dusk', glass: 'slate-facets', synth: 'slate-nebula', neon: 'slate-contours' };
  T.wallpaperUrl = function (w) {
    if (!w) return '';
    if (w.indexOf('builtin:') === 0) return 'theme/wallpapers/' + w.slice(8) + '.jpg';
    if (w.indexOf('anim:') === 0) return 'theme/wallpapers/' + (ANIM[w.slice(5)] || 'slate-horizon') + '.jpg';
    if (w.indexOf('/usr/share/backgrounds/hearth/') === 0) return 'theme/backgrounds/' + w.split('/').pop();
    if (w.indexOf('tv:') === 0) return w.slice(3);
    return '';
  };
  T.looks = function () {
    var p = T.palettes || {}, out = [];
    Object.keys(p).forEach(function (k) { if (p[k] && p[k].label && p[k].dark) out.push({ id: k, label: p[k].label, desc: p[k].desc || '', order: p[k].order || 99, subs: p[k].subThemes || [] }); });
    out.sort(function (a, b) { return a.order - b.order; });
    return out;
  };
  T.applyLook = function () {
    var s = T.settings, p = T.palettes, el = document.documentElement, root = el.style;
    var e = T.settingsLook = HL.effective(s, T.pcLook), v = HL.vars(e.look, e.mode, e.accent), wall = document.getElementById('wall');
    T._vars = T._vars || [];
    if (e.look !== 'own' || p) { T._vars.forEach(function (k) { root.removeProperty(k); }); T._vars = []; }
    el.setAttribute('data-look', e.look); el.setAttribute('data-mode', e.mode);
    var pic = e.look === 'own' ? '' : e.wallpaper === 'pc' ? (T.pcLook && T.pcLook.wallpaper) || '' : e.wallpaper === 'look' ? '' : T.wallpaperUrl(e.wallpaper);
    if (pic) el.setAttribute('data-wall', '1'); else el.removeAttribute('data-wall');
    if (wall) wall.style.backgroundImage = pic ? 'url("' + pic.replace(/["\\\n]/g, '') + '")' : '';
    if (v) {
      Object.keys(v).forEach(function (k) { root.setProperty(k, v[k]); T._vars.push(k); });
      T.lookWallpaper = pic || (e.look === 'solid' ? '' : 'look/' + e.look + '.jpg');
      return;
    }
    if (!p) return;
    var look = p[s.look] || p.steam || p.hearth;
    var sub = null;
    (look.subThemes || []).forEach(function (x) { if (x.id === s.sub) sub = x; });
    (p.blackSet || []).forEach(function (x) { if (x.id === s.sub) sub = x; });
    var mode = e.mode;
    var c = Object.assign({}, look[mode] || look.dark, sub ? (sub[mode] || sub.dark) : {});
    var map = { bg: '--bg', bg2: '--bg2', panel: '--panel', panel2: '--panel2', panel3: '--panel3', line: '--line', text: '--text', muted: '--muted', ember: '--acc', flame: '--focus', ink: '--ink', danger: '--danger' };
    Object.keys(map).forEach(function (k) { if (c[k]) { root.setProperty(map[k], c[k]); T._vars.push(map[k]); } });
    if (e.accent) { root.setProperty('--acc', e.accent); root.setProperty('--focus', e.accent); }
    root.setProperty('--soft', c.text ? 'color-mix(in srgb, ' + c.text + ' 82%, ' + (c.muted || c.text) + ')' : '#c3ccd4');
    root.setProperty('--r', Math.min(look.corner || 4, 12) + 'px'); T._vars.push('--soft', '--r', '--font', '--acc', '--focus');
    if (look.font) root.setProperty('--font', "'" + look.font + "', Inter, 'Noto Sans', Roboto, sans-serif");
    T.lookWallpaper = T.wallpaperUrl((s.wallpaper === 'pc' || s.wallpaper === 'look' ? '' : s.wallpaper) || (sub && sub.wallpaper) || look.wallpaper);
  };
  /** The look's colours for the pointer over a website (pointer.html, drawn outside this page). */
  T.pointerLook = function () {
    var cs = getComputedStyle(document.documentElement), g = function (v) { return (cs.getPropertyValue(v) || '').trim(); };
    return { accent: g('--focus'), panel: g('--panel'), text: g('--text'), font: g('--font') };
  };
  T.lookName = function () {
    var h = T.settingsLook && HL.LOOKS[T.settingsLook.look]; if (h) return h.label;
    var p = T.palettes || {}, l = p[T.settings.look];
    if (!l) return 'Steam-style';
    var sub = null; (l.subThemes || []).concat(p.blackSet || []).forEach(function (x) { if (x.id === T.settings.sub) sub = x; });
    return l.label + (sub ? ' · ' + sub.label : '');
  };

  // ---------- Profiles ----------
  T.profiles = function () { return T.settings.profiles && T.settings.profiles.length ? T.settings.profiles : DEFAULTS.profiles; };
  T.currentProfile = function () {
    var id = T.state.profile, ps = T.profiles(), p = null;
    ps.forEach(function (x) { if (x.id === id) p = x; });
    return p || ps[0];
  };
  T.kids = function () { return !!T.currentProfile().kids; };
  T.PROFILE_COLORS = ['#2a475e', '#5b3a5e', '#3d4f66', '#1f4a36', '#5a1f22', '#4a3b1d'];

  // ---------- Small helpers ----------
  T.esc = function (s) { return String(s == null ? '' : s).replace(/[&<>"']/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]; }); };
  T.ic = window.hearthTVIcon;                // icons.js: Hearth's own icons, T.ic('home', 32)
  T.ICON = {
    flame: T.ic('flame', 38, 1.7, 'color:var(--acc)'), search: T.ic('search', 28), gear: T.ic('settings', 28), inputs: T.ic('input', 26), play: T.ic('play', 28), pause: T.ic('pause', 34, 2.6),
    list: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true" style="flex:none"><path d="M4 6h16M4 12h16M4 18h10"/></svg>',
    star: function (fill) { return '<svg width="24" height="24" viewBox="0 0 24 24" fill="' + (fill ? 'currentColor' : 'none') + '" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><path d="M12 17.3 6.2 20.5l1.1-6.5L2.6 9.4l6.5-.9L12 2.6l2.9 5.9 6.5.9-4.7 4.6 1.1 6.5z"/></svg>'; },
    restart: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><path d="M3 12a9 9 0 1 0 3-6.7"/><path d="M3 4v5h5"/></svg>',
    subs: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true" style="flex:none"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 13h4M13 13h4M7 16h7"/></svg>',
    check: '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="var(--ok)" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
    pc: T.ic('desk', 30, 1.8, 'color:var(--focus)'),
    phone: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="var(--focus)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><rect x="7" y="2" width="10" height="20" rx="2"/><path d="M11 18h2"/></svg>',
    mic: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true" style="flex:none"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/></svg>'
  };
  T.clockText = function () { var d = new Date(), h = d.getHours(), m = d.getMinutes(); return ((h % 12) || 12) + ':' + (m < 10 ? '0' : '') + m + ' ' + (h < 12 ? 'AM' : 'PM'); };
  /** The bar's clock, as on the PC: 7:06. */
  T.clockShort = function () { return T.clockText().replace(/ .*/, ''); };
  T.mins = function (m) { m = Math.round(m); return m >= 60 ? Math.floor(m / 60) + ' h ' + (m % 60) + ' min' : m + ' min'; };

  /** Room at the top of a page (the places are on Hearth's bar, along the bottom). */
  T.header = function () { return '<header class="top"></header>'; };

  // ---------- Hearth's bar: the flame, the places, Wi-Fi, settings, the clock and who's watching ----------
  /** The place a screen belongs to (which one is lit). */
  T.PLACE = { home: 'home', apps: 'apps', media: 'media', show: 'media', theater: 'theater', games: 'games', search: 'search', quick: 'search' };
  T.places = function () {
    var p = [['home', 'home', 'Home'], ['apps', 'apps', 'Apps'], ['media', 'photos', 'My Media'], ['theater', 'film', 'Theater']];
    if (!T.kids()) p.push(['games', 'games', 'Games']);
    if (T.settings.inputs.button !== false) p.push(['inputs', 'input', 'Inputs']);
    p.push(['search', 'search', 'Search']);
    return p;
  };
  T.bar = function () {
    var at = T.PLACE[T.cur] || '', ps = T.places(), e = T.settingsLook, arcade = e && e.look === 'arcade', idx = -1, p = T.currentProfile(), net = navigator.onLine !== false;
    ps.forEach(function (x, i) { if (x[0] === at) idx = i; });
    var h = '<nav class="hbar' + (arcade ? '' : ' hpanel') + '" aria-label="Hearth">';
    if (arcade) {
      // The lit line steps up round the place you're on.
      var sx = 236 + 176 * idx + 4, d = idx >= 0 ? 'M0 22 H' + sx + ' l20 -18 h128 l20 18 H1920' : 'M0 22 H1920';
      h += '<svg class="edge" aria-hidden="true" width="1920" height="116"><path class="in" d="' + d + ' V116 H0z"/><path d="' + d + '" fill="none" stroke="var(--acc)" stroke-width="3.5"/></svg>';
    }
    h += '<button class="hflame hon" aria-label="Hearth" data-f data-key="flame" data-act="flame">' + T.ic('flame', 42) + '<span class="n">Hearth</span></button>';
    ps.forEach(function (x) {
      var on = x[0] === at;
      h += '<button class="hplace' + (on ? arcade ? ' at' : ' hon at' : '') + '" data-f data-key="bar-' + x[0] + '" data-act="' + (x[0] === 'inputs' ? 'inputs' : 'go') + '" data-arg="' + x[0] + '">' + T.ic(x[1], 32) + x[2] + '</button>';
    });
    h += '<span class="hend"><button class="sm' + (net ? '' : ' off') + '" aria-label="' + (net ? 'Network: connected' : 'Network: not connected') + '" data-f data-key="bar-wifi" data-act="quick" data-arg="wifi">' + T.ic('wifi', 30) + '</button>';
    if (!T.kids()) h += '<button class="sm" aria-label="Settings" data-f data-key="gear" data-act="quick" data-arg="">' + T.ic('settings', 32) + '</button>';
    h += '<span class="clock" data-clock="short">' + T.clockShort() + '</span>';
    h += '<button class="avatar hon" aria-label="Who\'s watching: ' + T.esc(p.name) + '" data-f data-key="profile" data-act="profiles">' + T.esc((p.name || '?').slice(0, 1).toUpperCase()) + '</button></span>';
    return h + '</nav>';
  };
  /** The bottom of a page: what the remote's buttons do here (none on Home), then Hearth's bar. */
  T.footer = function (keys, tip) {
    var f = '';
    if (keys && keys.length) {
      f = '<div class="hints">';
      keys.forEach(function (k) { f += '<span class="hint"' + (k[2] ? ' data-act="' + k[2] + '"' + (k[3] ? ' data-arg="' + k[3] + '"' : '') : '') + '><span class="k">' + k[0] + '</span>' + k[1] + '</span>'; });
      f += '<span class="tip">' + T.esc(tip || '') + '</span></div>';
    }
    return f + '<div class="barspace"></div>' + T.bar();
  };
  T.toast = function (text) {
    T.toastText = text;
    var el = document.getElementById('toast'); if (el) { el.textContent = text; T.lineUp(el); }
    clearTimeout(T._tt); T._tt = setTimeout(function () { T.toastText = ''; var e = document.getElementById('toast'); if (e) e.textContent = ''; }, 6000);
  };

  // ---------- Screens ----------
  T.screen = function (name, def) { T.screens[name] = def; };
  T.go = function (name, arg, opts) {
    if (!T.screens[name]) return;
    if (name === 'settings' && T.kids()) { T.toast('Settings are off in a kids profile'); return; }
    if (name === 'settings' && T.settings.pinOn && T.settings.pin && !T._pinOk) { T.askPin(function () { T._pinOk = true; T.go(name, arg, opts); }); return; }
    if (T.cur && !(opts && opts.replace)) T.stack.push({ name: T.cur, arg: T.arg, key: T.focusKey() });
    if (T.cur && T.screens[T.cur].leave) T.screens[T.cur].leave();
    T.cur = name; T.arg = arg; T.layer = null;
    var s = T.screens[name];
    if (s.enter) s.enter(arg);
    T.render(opts && opts.focus);
  };
  T.back = function () {
    if (T.layer) { var l = T.layer; T.layer = null; if (l.onClose) l.onClose(); T.render(); return; }
    var s = T.screens[T.cur];
    if (s && s.back && s.back()) return;
    var prev = T.stack.pop();
    if (!prev) { if (T.cur !== 'home') T.go('home', null, { replace: true }); else T.focus('bar-home'); return; }   // Back on Home: down to the bar
    if (s && s.leave) s.leave();
    T.cur = prev.name; T.arg = prev.arg;
    if (T.screens[T.cur].enter) T.screens[T.cur].enter(prev.arg, true);
    T.render(prev.key);
  };
  T.home = function () { T.layer = null; T.stack = []; T._pinOk = false; if (T.cur !== 'home') T.go('home', null, { replace: true }); else { T.render('resume'); } };

  var app, layerEl;
  T.render = function (focusKey) {
    var want = focusKey || T.focusKey();
    var s = T.screens[T.cur];
    document.getElementById('stage').setAttribute('data-cur', T.cur || '');
    app.innerHTML = s ? s.render(T.arg) : '';
    layerEl.innerHTML = T.layer ? T.layer.render() : '';
    if (s && s.after) s.after();
    if (T.layer && T.layer.after) T.layer.after();
    T.lineUp();
    T.focus(want) || T.focus((T.layer && T.layer.first) || (s && s.first)) || T.focusFirst();
  };
  /** Glass: each panel shows the piece of the (already blurred) color that's behind it. */
  T.lineUp = function (one) {
    if (!T.settingsLook || T.settingsLook.look !== 'glass') return;
    var st = document.getElementById('stage').getBoundingClientRect(), k = stageScale();
    [].forEach.call(one ? [one] : document.querySelectorAll('.hpanel, .dialog, .atile'), function (e) { var b = e.getBoundingClientRect(); e.style.setProperty('--gx', -Math.round((b.left - st.left) / k) + 'px'); e.style.setProperty('--gy', -Math.round((b.top - st.top) / k) + 'px'); });
  };
  /** Re-draws only the pop-up layer (dialogs over a screen). */
  T.renderLayer = function (focusKey) {
    var want = focusKey || T.focusKey();
    layerEl.innerHTML = T.layer ? T.layer.render() : '';
    if (T.layer && T.layer.after) T.layer.after();
    T.lineUp();
    T.focus(want) || T.focus(T.layer && T.layer.first) || T.focusFirst();
  };
  T.open = function (layer) { T.layer = layer; T.renderLayer(layer.first); };
  T.close = function () { if (T.layer) { var l = T.layer; T.layer = null; if (l.onClose) l.onClose(); layerEl.innerHTML = ''; T.focus(T._beforeLayer) || T.focusFirst(); } };

  // ---------- Focus with the remote ----------
  var focused = null;
  function scope() { return T.layer ? layerEl : app; }
  function candidates() { return [].slice.call(scope().querySelectorAll('[data-f]')).filter(function (e) { return e.offsetParent !== null || e === document.activeElement; }); }
  T.focusKey = function () { return focused && focused.isConnected ? focused.getAttribute('data-key') : null; };
  T.focusEl = function (el) {
    if (!el) return false;
    if (focused && focused !== el) focused.classList.remove('focused');
    focused = el; el.classList.add('focused');
    if (!T.layer) T._beforeLayer = el.getAttribute('data-key');
    // Rows scroll sideways to keep the focused card in view; pages scroll up and down.
    var row = el.closest('.row-scroll');
    if (row) { var r = el.getBoundingClientRect(), rr = row.getBoundingClientRect(), sc = stageScale(); if (r.right > rr.right - 40 * sc) row.scrollLeft += (r.right - rr.right) / sc + 80; if (r.left < rr.left + 10 * sc) row.scrollLeft -= (rr.left - r.left) / sc + 80; }
    var col = el.closest('[data-scrolly]');
    if (col && el.closest('[data-totop]')) col.scrollTop = 0;
    else if (col) { var a = el.getBoundingClientRect(), c = col.getBoundingClientRect(), k = stageScale(); if (a.bottom > c.bottom - 20 * k) col.scrollTop += (a.bottom - c.bottom) / k + (el.closest('.lowrow') ? 26 : 60); if (a.top < c.top + 20 * k) col.scrollTop -= (c.top - a.top) / k + 60; }
    var h = el.getAttribute('data-hover'); if (h && T.hover) T.hover(h, el);
    if (el.tagName === 'INPUT') el.focus(); else if (document.activeElement && document.activeElement.tagName === 'INPUT') document.activeElement.blur();
    return true;
  };
  T.focus = function (key) {
    if (!key) return false;
    var el = scope().querySelector('[data-key="' + String(key).replace(/"/g, '') + '"]');
    return el && el.offsetParent !== null ? T.focusEl(el) : false;
  };
  T.focusFirst = function () { var c = candidates(); return c.length ? T.focusEl(c[0]) : false; };
  function stageScale() { var st = document.getElementById('stage'); return st.getBoundingClientRect().width / 1920 || 1; }
  function move(dir) {
    var c = candidates(); if (!focused || !focused.isConnected || c.indexOf(focused) < 0) return T.focusFirst();
    var a = focused.getBoundingClientRect(), ax = (a.left + a.right) / 2, ay = (a.top + a.bottom) / 2, best = null, bd = 1e12;
    var inCol = focused.closest('[data-scrolly]'), more = inCol && c.some(function (e) {
      if (e === focused || !inCol.contains(e)) return false;
      var b = e.getBoundingClientRect(); return dir === 'up' ? b.bottom <= a.top + 2 : b.top >= a.bottom - 2;
    });
    c.forEach(function (e) {
      if (e === focused) return;
      var b = e.getBoundingClientRect(), col = e.closest('[data-scrolly]');
      // Up and down stay in the page's own list while it has more; a row that's scrolled out of sight isn't next to the bar.
      if (inCol && col !== inCol && (dir === 'up' || dir === 'down') && more) return;
      if (col && col !== inCol) { var cr = col.getBoundingClientRect(); if (b.top > cr.bottom - 4 || b.bottom < cr.top + 4) return; }
      var bx = (b.left + b.right) / 2, by = (b.top + b.bottom) / 2, main, cross;
      if (dir === 'left') { if (b.right > a.left + 2) return; main = a.left - b.right; cross = Math.abs(by - ay); }
      else if (dir === 'right') { if (b.left < a.right - 2) return; main = b.left - a.right; cross = Math.abs(by - ay); }
      else if (dir === 'up') { if (b.bottom > a.top + 2) return; main = a.top - b.bottom; cross = Math.abs(bx - ax); }
      else { if (b.top < a.bottom - 2) return; main = b.top - a.bottom; cross = Math.abs(bx - ax); }
      // Overlapping on the other axis counts as lined up.
      var overlap = (dir === 'left' || dir === 'right') ? Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)) : Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left));
      var d = Math.max(main, 0) + (overlap > 0 ? 0 : cross * 2.5) + cross * 0.3;
      if (d < bd) { bd = d; best = e; }
    });
    if (best) T.focusEl(best);
    return !!best;
  }
  function activate(el) {
    if (!el) return;
    var act = el.getAttribute('data-act'), arg = el.getAttribute('data-arg');
    if (el.tagName === 'INPUT') { el.focus(); return; }
    if (!act) return;
    T.idle();
    if (T.layer && T.layer.act && T.layer.act(act, arg, el) !== false) return;
    var s = T.screens[T.cur];
    if (s && s.act && s.act(act, arg, el) !== false) return;
    T.act(act, arg, el);
  }
  /** Actions every screen has. */
  T.act = function (act, arg) {
    if (act === 'go') { if (arg === 'home') T.home(); else T.go(arg); }
    else if (act === 'back') T.back();
    else if (act === 'inputs') T.showInputs();
    else if (act === 'flame') T.hearthMenu();
    else if (act === 'quick') {
      if (T.openQuick) T.openQuick(arg);
      else if (arg === 'wifi') { if (!T.n('openSystem', 'network')) T.toast(navigator.onLine === false ? 'The TV isn\'t connected to a network' : 'The TV is connected'); }
      else T.go('settings');
    }
    else if (act === 'profiles') T.showProfiles();
    else if (act === 'screensaver') T.go('screensaver');
    else if (act === 'close') T.close();
  };
  document.addEventListener('keydown', function (e) {
    T.idle();
    if (T.cur === 'screensaver') { e.preventDefault(); T.back(); return; }
    var inInput = document.activeElement && document.activeElement.tagName === 'INPUT';
    var s = T.screens[T.cur];
    if (T.layer && T.layer.key && T.layer.key(e.key, e) === true) { e.preventDefault(); return; }
    if (!T.layer && s && s.key && s.key(e.key, e) === true) { e.preventDefault(); return; }
    var dirs = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' };
    if (dirs[e.key]) {
      if (inInput && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) return;
      e.preventDefault(); move(dirs[e.key]);
    } else if (e.key === 'Enter' || e.key === ' ') {
      if (inInput) { var sub = focused && focused.getAttribute('data-enter'); if (sub) { e.preventDefault(); activate(scope().querySelector('[data-key="' + sub + '"]')); } return; }
      e.preventDefault(); activate(focused);
    } else if (e.key === 'Escape' || e.key === 'Backspace' && !inInput) { e.preventDefault(); T.back(); }
  });
  document.addEventListener('click', function (e) { var el = e.target.closest('[data-f],[data-act]'); if (el) { if (el.hasAttribute('data-f')) T.focusEl(el); activate(el); } });
  document.addEventListener('mouseover', function (e) { var el = e.target.closest('[data-f]'); if (el && el !== focused) T.focusEl(el); });

  // ---------- Events from Android ----------
  T.onEvent = function (json) {
    var ev; try { ev = JSON.parse(json); } catch (e) { return; }
    T.idle();
    if (ev.type === 'key') {
      if (T.cur === 'screensaver') { T.back(); return; }
      var s = T.screens[T.cur];
      if (T.layer && T.layer.key && T.layer.key(ev.key) === true) return;
      if (!T.layer && s && s.key && s.key(ev.key) === true) return;
      if (ev.key === 'back') T.back();
      else if (ev.key === 'search') T.go('search');
      else if (ev.key === 'inputs') T.showInputs();
      else if (ev.key === 'menu' && focused) { var m = focused.getAttribute('data-menu'); if (m && s && s.menu) s.menu(m, focused); }
    } else if (ev.type === 'home') { if (T.cur === 'screensaver' || T.cur !== 'home' || T.layer) T.home(); }
    else if (ev.type === 'resume') { T.loadSettings(); T.applyLook(); if (T.screens[T.cur] && T.screens[T.cur].resume) T.screens[T.cur].resume(); }
    else if (ev.type === 'toast') T.toast(ev.text);
    else if (ev.type === 'voice') { if (T.screens.search.voice) T.screens.search.voice(ev.text); }
    else if (ev.type === 'theaterAdded') {
      if (ev.play && ev.item) { if (T.cur === 'screensaver') T.back(); T.close(); T.sentBy = ev.by || 'your PC'; T.theaterPlay(ev.item); T.toast('Sent from ' + T.sentBy + ': ' + (ev.item.title || 'a link') + ' · saved in Theater'); }
      else { T.toast('Saved in Theater: ' + (ev.item && ev.item.title || 'a link')); if (T.screens.theater.added) T.screens.theater.added(ev.item); }
    }
    else if (ev.type === 'sent') T.sent(ev.item || {});
    else if (ev.type === 'inputs') { if (T.layer && T.layer.id === 'inputs') T.showInputs(true); }
    else if (ev.type === 'cleanupFixed') T.toast('TV Cleanup: an update turned something back on, so it was switched off again (' + ev.groups.join(', ') + ')');
    else if (ev.type === 'updateProgress') { var u = document.querySelector('[data-update]'); if (u) u.textContent = 'Downloading… ' + ev.pct + '%'; }
  };

  // ---------- Send to TV (a Hearth PC over Hearth Link; links come as theaterAdded with play) ----------
  T.sent = function (it) {
    if (T.cur === 'screensaver') T.back();
    T.close();
    var from = it.from || 'your PC';
    if (it.kind === 'file' && it.url) {
      T.play({ direct: it.url, id: 'sent-' + (it.id || ''), kind: 'sent', title: it.title || (it.file && it.file.name) || 'Video', mins: 0, from: from });
      T.toast('Playing from ' + from + ': ' + (it.title || 'a video'));
    } else if (it.kind === 'media' && it.media) {
      var M = T.Media;
      if (!M || !M.ready) { T.toast(from + ' sent ' + (it.title || 'a show') + ': set up My Media on the TV first (Settings › My Media)'); return; }
      M.get(it.media.id).then(function (x) {
        if (x.kind === 'show') T.go('show', x.id); else T.play(x);
        T.toast('Sent from ' + from + ': ' + (x.title || it.title));
      }).catch(function () { T.toast(from + ' sent ' + (it.title || 'a show') + ', but it isn\'t in the TV\'s My Media'); });
    }
  };

  // ---------- TV inputs (Home's Inputs button, the remote's Input button) ----------
  T.inputList = function () {
    var list = T.json('inputs') || [], s = T.settings.inputs, out = [];
    list.forEach(function (x) {
      if (s.hidden && s.hidden[x.id]) return;
      var port = x.custom ? x.label : x.label;
      var name = (s.names && s.names[x.id]) || x.custom || (x.kind === 'tuner' ? 'Live TV' : x.label);
      out.push({ id: x.id, kind: x.kind, name: name, port: x.kind === 'tuner' ? 'Antenna' : port, state: x.state });
    });
    return out;
  };
  T.showInputs = function (refresh) {
    var ins = T.inputList();
    if (!T.N) ins = [{ id: 'h1', kind: 'hdmi', name: 'HDMI 1', port: 'HDMI 1', state: 'signal' }, { id: 'h2', kind: 'hdmi', name: 'HDMI 2', port: 'HDMI 2', state: 'none' }, { id: 'tv', kind: 'tuner', name: 'Live TV', port: 'Antenna', state: 'signal' }];
    var layer = {
      id: 'inputs', first: 'in0',
      render: function () {
        var h = '<div class="dim"><div class="dialog on-panel" role="dialog" aria-label="Switch input" style="width:1500px;gap:24px"><div style="display:flex;align-items:baseline;gap:18px"><span style="font-size:36px;font-weight:700">Switch input</span><span class="muted" style="font-size:18px">Press Home on the remote any time to come back to Hearth TV</span></div>';
        h += '<div style="display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:18px">';
        if (!ins.length) h += '<span class="muted" style="font-size:20px;grid-column:1/-1">This TV didn\'t list any inputs.</span>';
        ins.forEach(function (x, i) {
          var on = x.state === 'signal', short = x.kind === 'tuner' ? 'TV' : x.kind === 'hdmi' ? 'H' + ((x.port.match(/\d/) || [''])[0]) : x.kind === 'av' ? 'AV' : '•';
          var sig = x.kind === 'tuner' ? 'Channels' : on ? 'Signal' : x.state === 'standby' ? 'Standby' : 'No signal';
          h += '<button class="tile" data-f data-key="in' + i + '" data-act="input" data-arg="' + T.esc(x.id) + '" style="height:240px;border-radius:var(--rs);border:1px solid var(--line);background:var(--panel2);flex-direction:column;align-items:flex-start;justify-content:flex-end;gap:6px;padding:22px;box-sizing:border-box;text-align:left;color:var(--text)">' +
            '<span style="display:flex;align-items:center;gap:12px;font-size:21px;font-weight:700">' + T.ic(x.kind === 'tuner' ? 'info' : 'input', 46, 1.7, 'color:' + (on ? 'var(--focus)' : 'var(--muted)')) + short + '</span>' +
            '<span style="font-size:22px;font-weight:700">' + T.esc(x.name) + '</span><span class="muted" style="font-size:19px;font-weight:400">' + T.esc(x.port) + '</span>' +
            '<span style="display:flex;align-items:center;gap:8px;font-size:19px;font-weight:600;color:' + (on ? 'var(--ok)' : 'var(--muted)') + '"><span class="dot' + (on ? '' : ' off') + '" style="width:9px;height:9px"></span>' + sig + '</span></button>';
        });
        h += '</div><div style="display:flex;align-items:center;gap:16px"><span class="muted" style="flex:1;font-size:19px">Rename inputs, hide the ones you don\'t use, and turn on automatic switching in Settings › TV, inputs & remote.</span>' +
          (T.kids() ? '' : '<button class="btn small" data-f data-key="inSettings" data-act="inSettings">Input settings</button>') + '<button class="btn small" data-f data-key="inBack" data-act="close">↩ Back</button></div></div></div>';
        return h;
      },
      act: function (act, arg) {
        if (act === 'input') { T.close(); if (T.n('inputSwitch', arg) === false) T.toast('The TV wouldn\'t switch to that input'); return true; }
        if (act === 'inSettings') { T.close(); T.go('settings', 'TV inputs'); return true; }
        return false;
      }
    };
    if (refresh && T.layer && T.layer.id === 'inputs') { T.layer = layer; T.renderLayer(); } else T.open(layer);
  };

  // ---------- Who's watching ----------
  T.showProfiles = function () {
    var ps = T.profiles();
    T.open({
      id: 'profiles', first: 'pp0',
      render: function () {
        var h = '<div class="dim" style="background:rgba(6,3,14,.93);color:#f4f1ff;flex-direction:column;gap:48px"><span style="font-size:44px;font-weight:700">Who\'s watching?</span><div style="display:flex;gap:40px">';
        ps.forEach(function (p, i) {
          h += '<button data-f data-key="pp' + i + '" data-act="pick" data-arg="' + T.esc(p.id) + '" class="who" style="display:flex;flex-direction:column;align-items:center;gap:16px;border-radius:80px"><span style="width:160px;height:160px;border-radius:80px;background:' + T.esc(p.color && p.color[0] === '#' ? p.color : T.PROFILE_COLORS[i % 6]) + ';display:flex;align-items:center;justify-content:center;font-size:60px;font-weight:700">' + T.esc((p.name || '?').slice(0, 1).toUpperCase()) + '</span><span style="font-size:22px;font-weight:600">' + T.esc(p.name) + (p.kids ? ' (kids)' : '') + '</span></button>';
        });
        if (!T.kids()) h += '<button data-f data-key="ppAdd" data-act="add" class="who" style="display:flex;flex-direction:column;align-items:center;gap:16px;border-radius:80px"><span style="width:160px;height:160px;border-radius:80px;background:var(--panel2);display:flex;align-items:center;justify-content:center;font-size:60px;font-weight:700">+</span><span style="font-size:22px;font-weight:600">Add profile</span></button>';
        return h + '</div><span class="muted" style="font-size:19px">Each profile keeps its own Keep watching row, pinned shows and apps</span></div>';
      },
      act: function (act, arg) {
        if (act === 'pick') {
          var p = null; ps.forEach(function (x) { if (x.id === arg) p = x; });
          var doPick = function () { T.setState({ profile: arg }); T.close(); T._pinOk = false; T.toast('Watching as ' + p.name); if (T.screens.home.refresh) T.screens.home.refresh(); T.render(); };
          // Leaving a kids profile asks for the PIN when there is one.
          if (T.kids() && !p.kids && T.settings.pin) T.askPin(doPick); else doPick();
          return true;
        }
        if (act === 'add') { T.close(); T.go('settings', 'Profiles'); return true; }
        return false;
      }
    });
  };

  /** The 4-digit PIN (Settings and leaving a kids profile). */
  T.askPin = function (ok, setting) {
    var typed = '';
    T.open({
      id: 'pin', first: 'pk1',
      render: function () {
        var h = '<div class="dim"><div class="dialog on-panel" style="width:620px;align-items:center;text-align:center"><span style="font-size:32px;font-weight:700">' + (setting ? 'Choose a 4-digit PIN' : 'Type your PIN') + '</span>';
        h += '<span style="font-size:60px;letter-spacing:.3em;font-weight:700;color:var(--focus)">' + '●●●●'.slice(0, typed.length) + '<span class="muted">' + '○○○○'.slice(typed.length) + '</span></span><div style="display:grid;grid-template-columns:repeat(3,110px);gap:12px">';
        ['1', '2', '3', '4', '5', '6', '7', '8', '9', '⌫', '0', '✕'].forEach(function (d) { h += '<button class="key" data-f data-key="pk' + d + '" data-act="d" data-arg="' + d + '">' + d + '</button>'; });
        return h + '</div></div></div>';
      },
      act: function (act, d) {
        if (d === '✕') { T.close(); return true; }
        if (d === '⌫') typed = typed.slice(0, -1); else if (typed.length < 4) typed += d;
        if (typed.length === 4) {
          if (setting) { T.close(); ok(typed); return true; }
          if (typed === T.settings.pin) { T.close(); ok(); return true; }
          typed = ''; T.toast('That PIN isn\'t right');
        }
        T.renderLayer(); return true;
      },
      key: function (k) { if (/^[0-9]$/.test(k)) { this.act('d', k); return true; } return false; }
    });
  };

  // ---------- Screensaver after a while with nothing happening ----------
  T.idle = function () {
    clearTimeout(T._idle);
    var m = Number(T.settings.saver && T.settings.saver.after) || 0;
    if (!m || T.playing) return;
    T._idle = setTimeout(function () { if (!T.playing && T.cur !== 'screensaver' && T.cur !== 'setup') T.go('screensaver'); }, m * 60000);
  };

  // ---------- Start ----------
  // The 1920×1080 stage scaled to whatever the TV's WebView reports (often 960×540 at 2×, or 1280×720).
  function fit() {
    var w = window.innerWidth || document.documentElement.clientWidth, h = window.innerHeight || document.documentElement.clientHeight;
    if (!w || !h) { setTimeout(fit, 100); return; }
    var st = document.getElementById('stage'), k = Math.min(w / 1920, h / 1080);
    st.style.transform = 'scale(' + k + ')';
    st.style.left = ((w - 1920 * k) / 2) + 'px'; st.style.top = ((h - 1080 * k) / 2) + 'px';
  }
  T.start = function () {
    app = document.getElementById('app'); layerEl = document.getElementById('layer');
    fit(); window.addEventListener('resize', fit); setTimeout(fit, 500);
    T.loadSettings();
    var moved = location.hash === '#screensaver' ? false : T.moveToHearth(); T.applyLook();
    fetch('theme/palettes.json').then(function (r) { return r.json(); }).then(function (p) { T.palettes = p; T.applyLook(); if (T.cur) T.render(); }).catch(function () {});
    setInterval(function () { [].forEach.call(document.querySelectorAll('[data-clock]'), function (e) { e.textContent = e.getAttribute('data-clock') === 'short' ? T.clockShort() : T.clockText(); }); }, 15000);
    if (location.hash === '#screensaver') { T.dream = true; T.go('screensaver'); return; }
    if (T.Media && T.Media.init) T.Media.init();
    if (T.linkInit) T.linkInit();
    if (!T.settings.setupDone && T.N) T.go('setup'); else { T.go('home'); if (moved) T.hearthNew(); }
    T.idle();
  };

  // Hearth Link's status for the header (your PC online or not), every 20 s.
  T.linkInit = function () {
    if (!T.n('linkAvailable')) return;
    var tick = function () {
      T.call('link', 'status', '{}').then(function (r) {
        var d = r && r.ok ? r.data : null, peers = (d && d.peers) || [], best = null;
        peers.forEach(function (p) { if (!p.friend && (!best || (p.online && !best.online))) best = p; });
        T.data.link = d; T.data.linkPeer = best; T.data.linkAt = Date.now();
        if (T.linkSeen) T.linkSeen();
      });
    };
    tick(); setInterval(tick, 20000);
  };
})();
