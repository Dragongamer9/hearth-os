/* Quick settings and notifications (docs/mockups/hearth-tv-match-hearth, TVArcade2 and TVGlass2): the panel at the side of
   search. Every tile shows what the TV says now (rules.js has the words, Quick.kt, Notices.kt and PcFollow.kt read them).
   Also here: Follow my PC's look for tv.js, night light, text size, less movement, and updates by themselves. */
(function () {
  'use strict';
  var T = window.hearthTV, E = T.esc, R = window.HearthTVRules;
  // Settings of these pages; nothing is written until you change one.
  Object.assign(T.DEFAULTS, { quiet: false, nightLight: { mode: 'off', from: 21, to: 6 }, textSize: 'm', reduceMotion: false });
  var Q = T.quick = { room: null, printers: [], update: null, canSleep: true, wifi: '', adb: null, notices: [], act: {} };

  // ---------- Follow my PC ----------
  /** What PcFollow read, as tv.js draws it: T.pcLook. The TV has Hearth's own wallpapers itself; a picture file comes over. */
  T.readPc = function () {
    var f = T.data.follow = T.json('pcLook') || { look: null, problem: '', pcs: [], picture: '' }, l = f.look;
    T.pcLook = l ? { look: l.look || null, dark: l.dark !== false, accent: l.accent || '', wallpaper: f.picture || T.wallpaperUrl(l.wallpaper), pc: l.pc } : null;
    return f;
  };
  T.following = function () { return T.settings.followPc !== false && !!T.pcLook; };
  /** Your own pick of a look, accent or dark while the PC's is shown: yours wins, and it says Follow is off (red flag 9). */
  T.pickOwn = function (patch, words) {
    var was = T.following();
    T.setMany(R.ownPick(T.settings, T.settingsLook, was, patch));
    T.applyLook(); T.said = was ? 'Follow my PC is off now, because you picked your own.' : '';
    T.toast(T.said || words + ' · saved'); T.render();
  };

  // ---------- Night light, text size, less movement ----------
  T.applyComfort = function () {
    var s = T.settings, el = document.getElementById('night');
    if (!el) { el = document.createElement('div'); el.id = 'night'; el.setAttribute('aria-hidden', 'true'); document.getElementById('stage').appendChild(el); }
    el.style.display = R.nightOn(s.nightLight, new Date().getHours()) ? 'block' : 'none';
    if (s.reduceMotion) document.documentElement.setAttribute('data-still', '1'); else document.documentElement.removeAttribute('data-still');
    T.n('textZoom', { s: 92, m: 100, l: 110 }[s.textSize] || 100);
  };

  // ---------- Updates by themselves ----------
  function busy() { return { auto: T.settings.updates.auto, newer: Q.update && Q.update.newer, url: Q.update && Q.update.url, adb: Q.adb, playing: !!T.playing || !!(T.music && T.music.audio && !T.music.audio.paused), screen: T.cur, layer: !!T.layer }; }
  Q.checkUpdate = function () {
    return T.call('updateCheck').then(function (r) {
      Q.update = r; Q.checked = Date.now(); redraw();
      if (r && r.newer && T.settings.updates.auto) T.call('adbReachable').then(function (a) {
        Q.adb = a === true; if (!R.mayInstall(busy())) return;
        T.toast('Installing Hearth TV ' + r.latest + '…'); T.call('updateInstall', r.url);
      });
      return r;
    });
  };
  T.installUpdate = function () {
    var u = Q.update; if (!u || !u.newer) return;
    T.toast('Downloading Hearth TV ' + u.latest + '…'); T.call('updateInstall', u.url).then(function (r) { if (r && (r.message || r.error)) T.toast(r.message || 'The update didn\'t install: ' + r.error); });
  };

  // ---------- What's on now ----------
  Q.look = function () {
    var cs = T.json('controllers') || [], pad = cs.filter(function (c) { return c.pad; })[0] || cs.filter(function (c) { return c.external; })[0], bt = !T.N || !!T.n('bluetoothOn');
    var net = T.json('net') || (T.N ? null : { way: 'wifi', works: navigator.onLine !== false, name: '', ghz: '' });
    if (net && net.way === 'wifi' && !net.name) net.name = Q.wifi;
    var hour = new Date().getHours(), nl = T.settings.nightLight, d = T.data.link, dark = !T.settingsLook || T.settingsLook.mode !== 'light';
    var n = R.netWords(net), l = T.N && !T.n('linkAvailable') ? { on: false, sub: 'Not on this TV' } : R.linkWords(d ? d.peers || [] : null), r = R.roomWords(Q.room), z = R.sleepWords(T.n('sleepLeft') || 0);
    return [
      ['wifi', 'wifi', net && net.way === 'cable' ? 'Internet' : 'Wi-Fi', n.sub, n.on], ['bt', 'bt', 'Bluetooth', !bt ? 'Off' : pad ? pad.name : 'On', bt],
      ['link', 'link', 'Hearth Link', l.sub, l.on], ['night', 'moon', 'Night light', R.nightWords(nl, hour), R.nightOn(nl, hour)],
      ['quiet', 'quiet', 'Quiet', T.settings.quiet ? 'What\'s sent waits' : 'Off', !!T.settings.quiet], ['room', 'couch', 'Couch room', r.sub, r.on],
      ['sleep', 'clock', 'Sleep timer', z.sub, z.on], ['dark', 'contrast', 'Dark', dark ? 'On' : 'Off', dark]
    ];
  };
  /** Volume and brightness: {pct} when the TV lets Hearth TV change it, {why} when it doesn't. */
  Q.sliders = function () {
    var v = T.json('volume'), b = T.json('brightness');
    return {
      vol: v && !v.fixed && v.max ? { pct: v.muted ? 0 : Math.round(v.level / v.max * 100), muted: v.muted || !v.level } : { why: v ? 'What\'s plugged in sets the volume' : 'The TV didn\'t say its volume' },
      sun: b && b.can ? { pct: b.level } : { why: 'Brightness is in the TV\'s picture settings' }
    };
  };
  Q.playing = function () {
    var M = T.music;
    if (M && M.album) { var t = M.tracks[M.i] || {}; return { mine: true, title: t.title || M.album.title, by: [M.album.artist, 'My Media'].filter(Boolean).join(', '), art: M.album.poster, on: !!M.audio && !M.audio.paused }; }
    var p = T.json('playing'); return p ? { title: p.title, by: [p.by, p.app].filter(Boolean).join(', '), on: p.playing } : null;
  };

  // ---------- Notifications ----------
  Q.all = function () {
    var out = [], u = Q.update, kids = T.kids();
    if (u && u.newer && !kids) out.push({ key: 'update', icon: 'store', title: 'Hearth TV update', about: u.latest + ' is ready', stamp: u.latest, btn: 'Install', later: true, run: function () { T.installUpdate(); } });
    (T.json('sentList') || []).forEach(function (s) { out.push({ key: s.key, icon: 'link', title: s.title, about: 'From ' + s.from + (s.held ? ', waiting while Quiet is on' : ''), stamp: s.key, btn: s.held ? 'Play' : 'Play again', run: function () { if (!T.n('sentPlay', s.key)) redraw(); } }); });
    Q.printers.filter(function (p) { return p.printing; }).forEach(function (p) { out.push({ key: 'print:' + p.id, icon: 'printer', title: p.title, about: p.about, stamp: p.file || 'print', btn: 'Watch', run: function () { T.watchPrint(p); } }); });
    if (!kids) (T.json('notices') || []).forEach(function (n) {
      out.push({ key: 'app:' + n.key, icon: 'bell', title: n.title, about: [n.app, n.text].filter(Boolean).join(': '), stamp: n.title + n.text, btn: n.opens ? 'Open' : 'Clear', app: n.clearable ? n.key : '', run: function () { if (!(n.opens && T.n('noticeOpen', n.key))) { T.n('noticeClear', n.key); redraw(); } } });
    });
    return out;
  };
  Q.shown = function () { return R.showing(Q.all(), T.state.noticesHidden); };
  function putAway(list) { T.setState({ noticesHidden: R.hide(T.state.noticesHidden, list) }); }

  /** Watch: the printer's own camera through your PC (a new picture every few seconds), and how far along it is. */
  T.watchPrint = function (p) {
    var open = true, pic = '', why = '';
    T.open({ id: 'print', first: 'wpClose', onClose: function () { open = false; },
      render: function () {
        return '<div class="dim"><div class="dialog on-panel" role="dialog" aria-label="' + E(p.title) + '" style="width:1100px"><span style="font-size:34px;font-weight:700">' + E(p.title) + '</span><span class="soft" style="font-size:23px">' + E(p.about) + '</span>' +
          (p.percent ? '<div class="hbar2"><i style="width:' + p.percent + '%"></i></div>' : '') +
          (pic ? '<img src="' + E(pic) + '" alt="The printer\'s camera" style="width:100%;height:560px;object-fit:cover;border-radius:var(--rs)">' : '<span class="muted" style="font-size:22px">' + E(why || 'Asking your PC for a picture…') + '</span>') +
          '<button class="btn primary" style="align-self:flex-end" data-f data-key="wpClose" data-act="close">Close</button></div></div>';
      } });
    (function ask() {
      if (!open) return;
      T.call('pcPrinterWatch', p.id, p.name).then(function (r) {
        if (!open) return;
        if (r && r.printer) p = r.printer;
        if (r && r.picture) pic = r.picture; else why = (r && r.error) || 'This printer has no camera your PC can see.';
        T.renderLayer(); setTimeout(ask, 5000);
      });
    })();
  };

  // ---------- The panel ----------
  Q.html = function () {
    var on = Q.shown(), sl = Q.sliders(), p = Q.playing(), kids = T.kids(), h = '<section class="hpanel dense qpanel" aria-label="Quick settings"><div class="qin" data-scrolly data-keep="quick">';
    h += '<div class="qhead"><b>Quick settings</b><span class="qend">' + (on.length ? '<button class="btn qbtn" data-f data-key="qnew" data-act="qnew">' + T.ic('bell', 25) + on.length + '</button>' : '') +
      (kids ? '' : '<button class="btn qbtn" data-f data-key="qall" data-act="go" data-arg="settings">' + T.ic('settings', 25) + 'All settings</button>') + '</span></div><div class="qtiles">';
    Q.look().forEach(function (t) { h += '<button class="qtile ' + (t[4] ? 'hon' : 'hcard') + '" aria-pressed="' + !!t[4] + '" data-f data-key="q' + t[0] + '" data-act="qtile" data-arg="' + t[0] + '" data-menu="' + t[0] + '">' + T.ic(t[1], 36) + '<span class="qt"><b>' + E(t[2]) + '</b><span>' + E(t[3]) + '</span></span></button>'; });
    h += '</div>' + slide('vol', 'volume', 'Volume', sl.vol) + slide('sun', 'sun', 'Brightness', sl.sun);
    h += '<div class="hcard qplay"><span class="qart">' + (p && p.art ? '<img class="art" src="' + E(p.art) + '" alt="">' : T.ic('music', 40)) + '</span><span class="qt"><b>' + E(p ? p.title : 'Nothing playing') + '</b><span>' + E(p ? p.by : 'Music and shows playing on this TV') + '</span></span>';
    if (p) h += [['prev', 'Last one', 'prev', 38], [p.on ? 'pause' : 'play', p.on ? 'Pause' : 'Play', 'pp', 44], ['next', 'Next one', 'next', 38]].map(function (b) { return '<button class="qkey" aria-label="' + b[1] + '" data-f data-key="qp' + b[2] + '" data-act="qplay" data-arg="' + (b[2] === 'pp' ? b[0] : b[2]) + '">' + T.ic(b[0], b[3], b[0] === 'pause' ? 2.6 : 1.7) + '</button>'; }).join('');
    h += '</div><div class="qhead qnotes"><b>Notifications</b>' + (on.length ? '<button class="btn qbtn" data-f data-key="qclear" data-act="qclear">Clear all</button>' : '') + '</div>';
    Q.notices = on;
    on.forEach(function (n, i) {
      h += '<div class="hcard qnote">' + T.ic(n.icon, 36, 1.7, 'color:var(--focus)') + '<span class="qt wrap"><b>' + E(n.title) + '</b><span>' + E(n.about) + '</span></span><span class="qend">' +
        '<button class="btn qbtn" data-f data-key="qn' + i + '" data-act="qnote" data-arg="' + i + '">' + E(n.btn) + '</button>' + (n.later ? '<button class="btn qbtn" data-f data-key="ql' + i + '" data-act="qlater" data-arg="' + i + '">Later</button>' : '') + '</span></div>';
    });
    if (!on.length) h += '<span class="muted qnone">Nothing new</span>';
    if (T.N && !kids && !T.n('noticeAccess')) h += '<div class="hcard qnote">' + T.ic('bell', 36, 1.7, 'color:var(--focus)') + '<span class="qt wrap"><b>Other apps on this TV</b><span>Show their notifications and what they play</span></span><button class="btn qbtn" data-f data-key="qallow" data-act="qallow">Allow</button></div>';
    return h + '</div></section>';
  };
  function slide(id, icon, name, s) {
    if (s.why) return '<button class="hslide qcant" data-f data-key="q' + id + '" data-act="qslide" data-arg="' + id + '" aria-label="' + name + ': ' + E(s.why) + '"><span>' + T.ic(icon, 32) + E(s.why) + '</span></button>';
    return '<button class="hslide" role="slider" aria-label="' + name + '" aria-valuenow="' + s.pct + '" data-f data-key="q' + id + '" data-act="qslide" data-arg="' + id + '"><i style="width:' + s.pct + '%"></i><span' + (s.pct < 11 ? ' style="color:var(--text)"' : '') + '>' + T.ic(icon, 32) + '</span></button>';
  }

  var last = '';
  /** Draws the page again when something on it changed (only while it's showing). */
  function redraw() { if (T.cur !== 'search') return; var h = Q.html(); if (h !== last && !T.layer) { last = h; T.render(); } }
  Q.redraw = redraw;
  /** Reads what takes a moment: the Wi-Fi's name, the PC's Couch room, printers, updates. */
  Q.open = function () {
    last = ''; clearInterval(Q.timer);
    Q.timer = setInterval(redraw, 3000);
    var net = T.json('net');
    if (net && net.way === 'wifi' && !net.name && !Q.wifi) T.call('wifiName').then(function (n) { Q.wifi = n || ''; redraw(); });
    if (T.N && T.n('linkAvailable')) {
      T.call('pcRoom').then(function (r) { Q.room = r || { error: 'no answer' }; redraw(); });
      T.call('pcPrinters').then(function (r) { Q.printers = Array.isArray(r) ? r : []; redraw(); });
    } else Q.room = { error: 'not paired' };
    T.call('sleepCan').then(function (c) { Q.canSleep = c !== false; });
    if (!Q.checked || Date.now() - Q.checked > 3600000) Q.checkUpdate();
  };
  Q.close = function () { clearInterval(Q.timer); };

  /** Like Settings: not in a kids profile, and after the PIN when there is one. */
  function allowed(fn) {
    if (T.kids()) { T.toast('Settings are off in a kids profile'); return; }
    if (T.settings.pinOn && T.settings.pin && !T._pinOk) { T.askPin(function () { T._pinOk = true; fn(); }); return; }
    fn();
  }
  function saved(words) { T.applyComfort(); T.toast(words + ' · saved'); T.render(); }
  T.sleepPick = function () {
    if (!Q.canSleep) { T.toast('This TV can\'t be turned off from here yet: turn on the Home button helper (Settings › Accessibility)'); return; }
    var left = T.n('sleepLeft') || 0;
    T.pickFrom('Turn the TV off after', [[0, 'Off'], [15, '15 minutes'], [30, '30 minutes'], [45, '45 minutes'], [60, '1 hour'], [90, '1 hour 30 minutes'], [120, '2 hours']].map(function (x) { return { id: x[0], label: x[1] }; }), left ? -1 : 0, function (x) {
      T.n('sleepSet', x.id); T.toast(x.id ? 'The TV turns off in ' + x.label : 'Sleep timer off'); T.render();
    });
  };
  Q.tile = {
    wifi: function () { allowed(function () { if (!T.n('openSystem', 'network')) T.toast('The TV\'s network settings couldn\'t be opened'); }); },
    bt: function () { allowed(function () { if (!T.n('openSystem', 'bluetooth')) T.toast('The TV\'s Bluetooth settings couldn\'t be opened'); }); },
    link: function () { T.go('settings', 'Your devices'); },
    night: function () { allowed(function () { var n = R.nightNext(T.settings.nightLight.mode); T.set('nightLight.mode', n); saved('Night light: ' + R.nightWords(T.settings.nightLight, new Date().getHours()).toLowerCase().replace(/ (am|pm)$/, function (x) { return x.toUpperCase(); })); }); },
    quiet: function () { allowed(function () { T.set('quiet', !T.settings.quiet); saved(T.settings.quiet ? 'Quiet: what\'s sent to the TV waits in Notifications' : 'Quiet off'); }); },
    room: function () { allowed(function () {
      var r = Q.room; if (!r) return;
      if (r.error) { if (/paired/.test(r.error)) T.go('settings', 'Your devices'); else { T.toast(r.error); T.call('pcRoom').then(function (n) { Q.room = n; redraw(); }); } return; }
      if (!r.room) { T.toast(r.pc + ' has no Couch room yet: add one there in Settings › Hearth › Rooms'); return; }
      T.toast(r.room.here ? 'Going back to the desk on ' + r.pc + '…' : 'Walking into ' + r.room.name + ' on ' + r.pc + '…');
      T.call('pcRoomWalk').then(function (n) { if (n && n.error) T.toast(n.error); else if (n) Q.room = n; redraw(); });
    }); },
    sleep: function () { T.sleepPick(); },
    dark: function () { allowed(function () { var to = T.settingsLook.mode === 'light' ? 'dark' : 'light'; T.pickOwn({ mode: to }, to === 'dark' ? 'Dark' : 'Light'); }); }
  };
  var PLACE = { wifi: 'Network & internet', bt: 'Bluetooth & devices', link: 'Your devices', night: 'System', quiet: 'Your devices', room: 'Your devices', sleep: 'System', dark: 'Personalization' };
  Q.menu = function (k) { if (PLACE[k]) T.go('settings', PLACE[k]); };

  function setVol(pct) { var v = T.json('volume'); if (!v || !v.max) return; T.n('volumeSet', Math.max(0, Math.min(v.max, Math.round(pct / 100 * v.max)))); }
  /** ◀ ▶ on a slider moves it; true when it did. */
  Q.key = function (k) {
    var f = T.focusKey(), d = k === 'ArrowLeft' ? -1 : k === 'ArrowRight' ? 1 : 0; if (!d || (f !== 'qvol' && f !== 'qsun')) return false;
    var s = Q.sliders()[f.slice(1)]; if (s.why) return false;
    if (f === 'qvol') {
      var v = T.json('volume'); if (d < 0 && !v.level) return false;       // already quiet: ◀ goes on to search
      var step = Math.max(1, Math.round(v.max / 20)); setVol((v.muted ? 0 : v.level + d * step) / v.max * 100);
      if (v.level + d >= 0 && v.level + d <= v.max && (T.json('volume') || {}).level === v.level && !v.muted) T.toast('The TV kept its volume: use the remote\'s volume buttons');
    } else T.n('brightnessSet', Math.max(5, Math.min(100, s.pct + d * 5)));
    redraw(); return true;
  };
  Q.act = function (act, arg) {
    var n = Q.notices[Number(arg)];
    if (act === 'qtile') { Q.tile[arg](); return true; }
    if (act === 'qslide') {
      var s = Q.sliders()[arg];
      if (arg === 'sun') { if (s.why) allowed(function () { if (!T.n('openSystem', 'picture')) T.toast('The TV\'s picture settings couldn\'t be opened'); }); return true; }
      if (s.why) { T.toast('The TV leaves the volume to what\'s plugged in: use the remote\'s volume buttons'); return true; }
      if (s.muted) setVol(Q.wasVol || 30); else { Q.wasVol = s.pct; setVol(0); }
      redraw(); return true;
    }
    if (act === 'qplay') {
      var p = Q.playing(); if (!p) return true;
      if (p.mine) T.screens.media.act({ prev: 'mPrev', next: 'mNext' }[arg] || 'mPP'); else if (!T.n('playingPress', arg)) T.toast('That app didn\'t answer');
      setTimeout(redraw, 300); T.render(); return true;
    }
    if (act === 'qnew') { T.focus('qn0'); return true; }
    if (act === 'qnote' && n) { n.run(); if (T.cur === 'search') redraw(); return true; }
    if (act === 'qlater' && n) { putAway([n]); last = ''; T.render(); return true; }
    if (act === 'qclear') { Q.notices.forEach(function (x) { if (x.app) T.n('noticeClear', x.app); }); putAway(Q.notices); T.n('sentClear'); last = ''; T.render(); T.focus('qallow') || T.focus('qdark'); return true; }
    if (act === 'qallow') {
      allowed(function () { T.call('noticeAllow').then(function (r) { T.toast(r && r.ok ? 'Other apps\' notifications show here now' : r && r.opened ? 'Turn on Hearth TV in the list, then come back' : 'This TV has no way to allow it: turn on network debugging first (Settings › TV Cleanup)'); redraw(); }); });
      return true;
    }
    return false;
  };
  /** The bar's Wi-Fi and settings buttons: quick settings with that tile chosen. */
  T.openQuick = function (which) {
    var k = 'q' + (which || 'wifi');
    if (T.cur === 'search') { T.focus(k); return; }
    T.go('search', { quick: true }, { focus: k });
  };

  // ---------- Things Android says ----------
  var onEvent = T.onEvent;
  T.onEvent = function (json) {
    var ev = {}; try { ev = JSON.parse(json); } catch (e) {}
    if (ev.type === 'pcLook') { T.readPc(); T.applyLook(); T.render(); return; }
    if (ev.type === 'held') { redraw(); return; }                                  // Quiet: nothing pops up
    if (ev.type === 'slept') {
      if (T.playing && T.cur !== 'home') T.home();
      if (T.music && T.music.audio) T.music.audio.pause();
      if (!ev.ok) { T.go('screensaver'); T.toast('The TV couldn\'t be turned off from here, so the screensaver came on'); }
      return;
    }
    onEvent(json);
  };
  // Before the first page is drawn: the PC's look as it was last seen; then night light, and updates now and then.
  var start = T.start, applyLook = T.applyLook;
  T.applyLook = function () { if (T.pcLook === undefined) T.readPc(); applyLook(); T.applyComfort(); };
  T.start = function () {
    start();
    setInterval(T.applyComfort, 60000);
    if (!T.dream) { setTimeout(Q.checkUpdate, 60000); setInterval(Q.checkUpdate, 6 * 3600000); }
  };
})();
