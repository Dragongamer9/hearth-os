/* Home (docs/mockups/hearth-tv-match-hearth, TVArcade1 and TVGlass1): the banner (Keep watching: Resume, All episodes,
   Pin and the next banner), the card with the greeting, the weather and your devices, eight tiles, what you're watching.
   Further down: Your apps, Recently added, Theater. Hearth's bar is under it (tv.js T.bar). */
(function () {
  'use strict';
  var T = window.hearthTV, E = T.esc;
  // The colours of the mockup's name tiles, by app.
  var TILE = {
    'com.netflix.ninja': '#5a1f22', 'com.netflix.mediaclient': '#5a1f22', 'com.google.android.youtube.tv': '#5c2424', 'com.google.android.youtube.tvkids': '#5c2424',
    'com.disney.disneyplus': '#1f3160', 'com.amazon.amazonvideo.livingroom': '#1d3d55', 'com.hulu.livingroomplus': '#1f4a36', 'com.spotify.tv.android': '#1d4430',
    'com.google.android.youtube.tvmusic': '#4a2020', 'org.jellyfin.androidtv': '#2b2f5a', 'com.plexapp.android': '#4a3b1d', 'org.videolan.vlc': '#4d2f16',
    'com.wbd.stream': '#2a2f6a', 'com.hbo.hbonow': '#2a2f6a', 'com.peacocktv.peacockandroid': '#1c1c2a', 'com.cbs.ott': '#1b2f60', 'tv.pluto.android': '#3a3a12',
    'com.apple.atve.androidtv.appletv': '#202020', 'com.crunchyroll.crunchyroid': '#5a3010', 'com.valvesoftware.steamlink': '#1b2838', 'com.google.stadia.androidtv': '#3a1f3a'
  };
  T.tileColor = function (pkg) { return TILE[pkg] || 'var(--tile)'; };
  /** What goes inside an app's tile: the app's own banner from the TV, or its icon with the name, or just the name. */
  T.tileInner = function (a, name, size) {
    if (!a || !a.pkg || !T.N) return name;
    var src = '/appicon/' + encodeURIComponent(a.pkg);
    if (a.art === 'banner') return '<img class="tile-art" src="' + src + '" alt="" onerror="this.remove()"><span class="tile-name">' + name + '</span>';
    return '<span style="display:flex;flex-direction:column;align-items:center;gap:6px"><img src="' + src + '" alt="" style="width:' + (size || 44) + 'px;height:' + (size || 44) + 'px;object-fit:contain" onerror="this.remove()">' + name + '</span>';
  };
  var DEFAULT_HOME = ['com.netflix.ninja', 'com.google.android.youtube.tv', 'com.disney.disneyplus', 'com.amazon.amazonvideo.livingroom', 'com.hulu.livingroomplus', 'com.spotify.tv.android'];

  var H = { hero: 0, keep: [], latest: [], heroes: [], apps: [], loading: false, dev: { peers: null, printers: [], weather: null } };
  T.homeApps = function () {
    var all = T.json('apps') || [], by = {};
    all.forEach(function (a) { by[a.pkg] = a; });
    var list = T.settings.homeApps || DEFAULT_HOME;
    var p = T.currentProfile();
    if (p.apps && p.apps.length) list = p.apps;
    return { all: all, home: list.filter(function (k) { return by[k]; }).map(function (k) { return by[k]; }) };
  };
  function pins() { var all = T.settings.pins || {}; return all[T.currentProfile().id] || []; }
  function setPins(list) { var all = Object.assign({}, T.settings.pins || {}); all[T.currentProfile().id] = list; T.set('pins', all); }
  function isPinned(it) { return pins().some(function (p) { return p.id === it.id && p.src === it.src; }); }

  /** "9:56" or "1:10:04" in minutes; 0 for LIVE, a playlist or nothing. */
  function lenMins(t) { var p = /^\d+(:\d\d){1,2}$/.test(t || '') ? t.split(':').map(Number) : null; return !p ? 0 : p.length === 3 ? p[0] * 60 + p[1] + p[2] / 60 : p[0] + p[1] / 60; }
  function left(mins, pct) { return T.mins(Math.max(1, mins * (100 - pct) / 100)) + ' left'; }
  function linkItem(x) {
    var kind = x.kind === 'Live streams' || x.len === 'LIVE' ? 'Live' : x.kind === 'Playlists' ? 'Playlist' : 'Video', m = lenMins(x.len), going = x.pct > 1 && x.pct < 97;
    return { src: 'theater', id: x.id, kind: 'link', title: x.title, sub: kind + ', ' + (going && m ? left(m, x.pct) : 'saved'), img: x.image, backdrop: x.image, pct: going ? x.pct : 0, link: x };
  }
  function theaterProgress() { return (T.json('theater') || []).filter(function (x) { return x.pct > 1 && x.pct < 97; }).slice(0, 4).map(linkItem); }
  function rowItem(it) {
    if (it.src === 'theater') return it;
    var going = it.pct > 0 && it.pct < 97, fresh = it.created && Date.now() - it.created < 14 * 86400000;
    var what = it.kind === 'episode' ? 'S' + (it.parentIndex || 1) + ' E' + (it.index || 1) : it.kind === 'movie' ? 'Movie' : it.kind === 'show' ? 'Show' : 'Album';
    var sub = what + (going ? ', ' + left(it.mins, it.pct) : fresh ? ', new' : it.kind === 'episode' ? ', next' : it.year ? ', ' + it.year : '');
    return { src: it.src, id: it.id, kind: it.kind, title: it.kind === 'episode' ? (it.seriesName || it.title) : it.title, sub: sub, img: it.backdrop || it.img, backdrop: it.backdrop, pct: going ? it.pct : 0, item: it };
  }
  function heroFor(x) {
    var it = x.item || x;
    if (x.src === 'theater') return { kicker: (x.link.pct > 1 && x.link.pct < 97 ? 'Keep watching' : 'Saved') + ', from Theater', title: x.title, sub: x.link.site + (x.link.len ? ', ' + x.link.len : ''), pct: x.pct, play: 'Play', more: 'All saved links', img: x.backdrop, x: x };
    var going = it.pct > 0 && it.pct < 97, isEp = it.kind === 'episode';
    return {
      kicker: going || isEp ? 'Keep watching, from your PC' : it.created ? 'New on your PC, added ' + ago(it.created) : 'From your PC', title: x.title,
      sub: isEp ? 'Season ' + (it.parentIndex || 1) + ', episode ' + (it.index || 1) + (going ? ', ' + left(it.mins, it.pct) : ', ' + it.title) : [it.kind === 'movie' ? 'Movie' : it.kind === 'show' ? 'Show' : 'Album', it.year, going ? left(it.mins, it.pct) : it.genre].filter(Boolean).join(', '),
      pct: going ? it.pct : 0, play: going ? 'Resume' : it.kind === 'show' ? 'Open' : 'Play', more: it.kind === 'movie' ? 'Details' : it.kind === 'album' ? 'My Media' : 'All episodes', img: x.backdrop || x.img, x: x
    };
  }
  function ago(t) { var d = Math.floor((Date.now() - t) / 86400000); return d <= 0 ? 'today' : d === 1 ? 'yesterday' : d + ' days ago'; }

  H.refresh = function () {
    H.loading = true;
    var M = T.Media;
    Promise.all([M.keepWatching().catch(function () { return []; }), M.ready ? M.latest().catch(function () { return []; }) : Promise.resolve([])]).then(function (r) {
      H.keep = r[0].map(rowItem).concat(theaterProgress());
      H.latest = r[1].map(rowItem);
      var hs = pins().map(function (p) { return p; }).concat(H.keep.slice(0, 2)).concat(H.latest.slice(0, 1));
      var t = (T.json('theater') || [])[0]; if (t) hs.push(linkItem(t));
      var seen = {}; H.heroes = hs.filter(function (x) { var k = x.src + x.id; if (seen[k]) return false; seen[k] = 1; return true; }).slice(0, 5).map(heroFor);
      if (H.hero >= H.heroes.length) H.hero = 0;
      H.loading = false;
      if (T.cur === 'home' && !T.layer) T.render();
    }).catch(function (e) { H.loading = false; T.log('home: ' + e.message); if (T.cur === 'home' && !T.layer) T.render(); });
  };

  function heroHtml() {
    var h = H.heroes[H.hero], M = T.Media, wp = T.lookWallpaper;
    var top = '<section class="hpanel hero" aria-label="Keep watching" data-totop>', shade = '<div class="heroshade"></div><div class="herotext">';
    if (!h) {
      return top + (wp ? '<img class="art" src="' + E(wp) + '" alt="">' : '') + shade + '<span class="kick">' + (M.ready ? 'Your PC\'s library' : 'My Media') + '</span>' +
        '<b style="font-size:58px">' + (H.loading ? 'Loading…' : M.ready ? 'Nothing in progress yet' : 'Connect your PC to see your shows here') + '</b><div class="herobtns">' +
        (M.ready ? '<button class="btn primary" data-f data-key="resume" data-act="go" data-arg="media">' + T.ic('play', 30) + 'Browse My Media</button>' : '<button class="btn primary" data-f data-key="resume" data-act="setupMedia">' + T.ic('desk', 30) + 'Connect your PC</button>') + '</div></div></section>';
    }
    var pinned = isPinned(h.x.item || h.x), long = h.title.length > 18;
    var s = top + (h.img ? '<img class="art" src="' + E(h.img) + '" alt="">' : '') + shade + '<span class="kick">' + E(h.kicker) + '</span>' +
      '<b style="font-size:' + (long ? 58 : 76) + 'px">' + E(h.title) + '</b><span class="sub">' + E(h.sub) + '</span>' +
      '<div class="hbar2" style="width:460px;height:9px;margin:8px 0 14px' + (h.pct ? '' : ';visibility:hidden') + '"><i style="width:' + Math.round(h.pct) + '%"></i></div><div class="herobtns">' +
      '<button class="btn primary" data-f data-key="resume" data-act="heroPlay" data-menu="hero">' + T.ic('play', 30) + E(h.play) + '</button>' +
      '<button class="btn" data-f data-key="episodes" data-act="heroMore" data-menu="hero">' + E(h.more) + '</button></div></div>' +
      '<div class="heroend"><button class="btn square" aria-label="' + (pinned ? 'Unpin from the top of Home' : 'Pin to the top of Home') + '" data-f data-key="pin" data-act="pin">' + T.ICON.star(pinned) + '</button>';
    if (H.heroes.length > 1) {
      s += '<button class="btn" aria-label="Next banner" data-f data-key="heroNext" data-act="heroNext" style="height:62px;padding:0 20px;gap:7px">';
      H.heroes.forEach(function (x, i) { s += '<span style="display:block;height:7px;border-radius:4px;width:' + (i === H.hero ? 30 : 11) + 'px;background:' + (i === H.hero ? 'var(--acc)' : 'currentColor;opacity:.45') + '"></span>'; });
      s += T.ic('right', 24) + '</button>';
    }
    return s + '</div></section>';
  }

  // ---------- The card at the side: the greeting, the weather, your PC, handheld, printer and truck ----------
  H.greeting = function () { var h = new Date().getHours(), n = T.currentProfile().name; return (h >= 5 && h < 12 ? 'Good morning' : h >= 12 && h < 17 ? 'Good afternoon' : 'Good evening') + (n && n !== 'Me' ? ', ' + n : ''); };
  function dayLine() {
    var d = new Date(), w = H.dev.weather;
    return w && Date.now() - w.at < 2 * 3600000 ? d.toLocaleDateString('en-US', { weekday: 'long' }) + ', ' + w.temp + '° and ' + w.word : d.toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric' });
  }
  /** The rows: only real devices Hearth Link knows, and what it knows about each (red flag 18). */
  H.devices = function () {
    var ps = (H.dev.peers || []).filter(function (p) { return !p.friend && p.kind !== 'tv'; }), out = [];
    var rank = function (p) { return ({ desktop: 0, laptop: 1, handheld: 2, tablet: 4, truck: 5 })[p.kind] === undefined ? 3 : ({ desktop: 0, laptop: 1, handheld: 2, tablet: 4, truck: 5 })[p.kind]; };
    ps = ps.slice().sort(function (a, b) { return (b.id === T.settings.followPcId) - (a.id === T.settings.followPcId) || rank(a) - rank(b) || (b.online ? 1 : 0) - (a.online ? 1 : 0); });
    var truck = ps.filter(function (p) { return p.kind === 'truck'; })[0], rest = ps.filter(function (p) { return p.kind !== 'truck'; });
    // The PC, then a handheld (one of each kind first), so the four the mockup shows fit.
    var hand = rest.filter(function (p) { return p.kind === 'handheld'; })[0], first = rest.filter(function (p) { return p !== hand; })[0];
    var order = [first, hand].filter(Boolean); rest.forEach(function (p) { if (order.indexOf(p) < 0) order.push(p); });
    var plays = !!(T.N && T.N.streamPc) && !T.kids(), room = 4 - (H.dev.printers.length ? 1 : 0) - (truck ? 1 : 0);
    order.slice(0, room).forEach(function (p) {
      out.push({ icon: p.kind === 'handheld' ? 'games' : p.kind === 'tablet' ? 'input' : 'desk', name: p.name, sub: p.online ? (plays && p.kind !== 'tablet' ? 'On, ready to play on this TV' : 'On') : 'Off or asleep' + seen(p), act: 'device', arg: p.id });
    });
    var pr = H.dev.printers.slice().sort(function (a, b) { return (b.printing ? 1 : 0) - (a.printing ? 1 : 0); })[0];
    if (pr) out.push({ icon: 'printer', name: pr.title, sub: pr.sub, pct: pr.pct, act: 'printer', arg: '' });
    if (truck) out.push({ icon: 'truck', name: 'Your truck', sub: truck.online ? 'On, connected' : 'Parked or off' + seen(truck), act: 'device', arg: truck.id });
    return out;
  };
  function seen(p) { if (!p.lastSeen) return ''; var m = Math.round((Date.now() - p.lastSeen) / 60000); return ', last on ' + (m < 60 ? Math.max(1, m) + ' min ago' : m < 48 * 60 ? Math.round(m / 60) + ' h ago' : Math.round(m / 1440) + ' days ago'); }
  function sideHtml() {
    var d = H.devices(), wide = T.settings.home.hero === false;
    var s = '<section class="hpanel sidecard' + (wide ? ' wide' : '') + '" aria-label="Your home" data-totop><span class="hello"><b>' + E(H.greeting()) + '</b><span class="muted">' + E(dayLine()) + '</span></span>';
    d.forEach(function (x, i) {
      s += '<button class="dev" data-f data-key="dev' + i + '" data-act="' + x.act + '" data-arg="' + E(x.arg) + '">' + T.ic(x.icon, 38, 1.7, 'color:var(--focus)') + '<span class="w3"><b>' + E(x.name) + '</b><span class="muted">' + E(x.sub) + '</span>' +
        (x.pct ? '<span class="hbar2"><i style="width:' + Math.round(x.pct) + '%"></i></span>' : '') + '</span></button>';
    });
    if (!d.length) {
      var can = T.n('linkAvailable');
      s += '<span class="muted" style="font-size:22px;line-height:1.4">' + (!can ? 'Hearth Link isn\'t on this TV, so your PCs can\'t show here.' : H.dev.peers ? 'Pair your PC, handheld and truck with Hearth Link and they show here.' : 'Looking for your devices…') + '</span>' +
        (can && H.dev.peers && !T.kids() ? '<button class="btn" data-f data-key="devPair" data-act="pair">' + T.ic('link', 28) + 'Pair a device</button>' : '');
    }
    return s + '</section>';
  }
  // The weather where your PC says you are (its own weather block's place; Open-Meteo, no account), every 30 minutes; the
  // printers your PC knows, every two. Both only while Home is showing, and only read.
  var WORDS = [[0, 'clear'], [2, 'some clouds'], [3, 'cloudy'], [48, 'foggy'], [57, 'drizzle'], [67, 'rain'], [77, 'snow'], [82, 'showers'], [86, 'snow showers'], [99, 'storms']];
  H.weatherWord = function (code) { for (var i = 0; i < WORDS.length; i++) if (code <= WORDS[i][0]) return WORDS[i][1]; return 'storms'; };
  /** The first place (lat, lon) in the PC's own files: a weather block or widget, or the town picked for Night light. */
  H.findPlace = function (o) {
    var hit = null, num = function (v) { return typeof v === 'number' && isFinite(v); };
    (function look(x) {
      if (hit || !x || typeof x !== 'object') return;
      if (num(x.lat) && num(x.lon) && (x.lat || x.lon)) { hit = { lat: x.lat, lon: x.lon }; return; }
      if (x.nightPlace && num(x.nightLat) && num(x.nightLon)) { hit = { lat: x.nightLat, lon: x.nightLon }; return; }
      Object.keys(x).forEach(function (k) { look(x[k]); });
    })(o);
    return hit;
  };
  function followed() { var ps = (H.dev.peers || []).filter(function (p) { return !p.friend && p.online && (p.kind === 'desktop' || p.kind === 'laptop' || p.kind === 'handheld' || !p.kind); }), id = T.settings.followPcId; return ps.filter(function (p) { return p.id === id; })[0] || (id ? null : ps.sort(function (a, b) { return (a.kind === 'desktop' ? 0 : 1) - (b.kind === 'desktop' ? 0 : 1); })[0]) || null; }
  /** Runs a small program that only reads on your PC (Hearth Link's settings.remote) and gives what it printed; null when it can't. */
  T.onPc = function (pc, cmd, secs) { return T.call('link', 'settings.remote', JSON.stringify({ peer: pc, cmd: cmd, input: '', what: '', secs: secs || 20 })).then(function (r) { var d = r && r.ok && r.data; return d && !d.code ? String(d.out || '') : null; }); };
  function weather(pc) {
    if (H.wxAt && Date.now() - H.wxAt < 30 * 60000) return; H.wxAt = Date.now();
    var ask = function (at) {
      if (!at) return;
      fetch('https://api.open-meteo.com/v1/forecast?latitude=' + at.lat + '&longitude=' + at.lon + '&current=temperature_2m,weather_code&temperature_unit=fahrenheit').then(function (r) { return r.json(); }).then(function (w) {
        if (!w.current || typeof w.current.temperature_2m !== 'number') return;
        H.dev.weather = { temp: Math.round(w.current.temperature_2m), word: H.weatherWord(w.current.weather_code), at: Date.now() }; H.redraw();
      }).catch(function () { H.wxAt = 0; });
    };
    if (!pc) { H.wxAt = 0; ask(T.state.weatherPlace); return; }
    T.onPc(pc.id, ['sh', '-c', 'for f in blocks widgets desktop; do cat "${XDG_CONFIG_HOME:-$HOME/.config}/nimbus/$f.json"; echo; echo ==hearth==; done']).then(function (out) {
      var at = null; (out || '').split('==hearth==').forEach(function (t) { if (!at) try { at = H.findPlace(JSON.parse(t)); } catch (e) {} });
      if (at) T.setState({ weatherPlace: at });
      ask(at || T.state.weatherPlace);
    });
  }
  /** What hearth_printers.py says about a printer, in the card's words. */
  H.printerRow = function (name, j) {
    if (!j || !j.ok) return null;
    var busy = ['printing', 'paused', 'heating', 'busy'].indexOf(j.state) >= 0, file = String(j.file || '').replace(/\.[^.]*$/, ''), pct = typeof j.progress === 'number' ? Math.round(j.progress) : null;
    var m = typeof j.left === 'number' ? Math.max(1, Math.round(j.left / 60)) : null;   // time left comes in seconds
    if (!busy) return { title: name, sub: j.stateText || 'On', pct: 0, printing: false };
    return { title: (file || 'Your print') + (pct === null ? '' : ', ' + pct + ' % printed'), sub: j.state === 'paused' ? 'Paused' : j.state === 'heating' ? 'Heating up' : m ? T.mins(m) + ' left' : 'Printing', pct: pct || 0, printing: true, on: name };
  };
  function printers(pc) {
    if (!pc) { if (H.dev.printers.length) { H.dev.printers = []; H.redraw(); } return; }
    if (H.prAt && Date.now() - H.prAt < 2 * 60000) return; H.prAt = Date.now();
    var tool = '/usr/share/nimbus/desktop/shell/hearth_printers.py', last = function (out) { try { return JSON.parse(out.trim().split('\n').pop()); } catch (e) { return null; } };
    T.onPc(pc.id, ['python3', tool, 'list']).then(function (out) {
      var l = out && last(out), a = (l && l.printers || []).filter(function (p) { return p.kind !== 'chiron' && p.id; }).slice(0, 3);
      Promise.all(a.map(function (p) { return T.onPc(pc.id, ['python3', tool, 'state', p.id]).then(function (o) { return H.printerRow(p.name || 'Your printer', o && last(o)); }); }))
        .then(function (r) { H.dev.printers = r.filter(Boolean); H.redraw(); });
    });
  }
  H.redraw = function () { if (T.cur !== 'home' || T.layer) return; var e = document.querySelector('.sidecard'); if (!e) return; var k = T.focusKey(); e.outerHTML = sideHtml(); T.lineUp(); if (k && /^dev/.test(k)) T.focus(k) || T.focus('resume'); };
  /** Hearth Link was just asked (tv.js, every 20 s). */
  T.linkSeen = function () {
    H.dev.peers = (T.data.link && T.data.link.peers) || (T.data.link ? [] : null);
    if (T.cur !== 'home') { if (T.screens[T.cur] && T.screens[T.cur].linkSeen) T.screens[T.cur].linkSeen(); return; }
    var pc = followed(); weather(pc); printers(pc); H.redraw();
  };

  // ---------- The eight tiles ----------
  H.tiles = function () {
    var ins = T.inputList(), hd = ins.filter(function (x) { return x.kind === 'hdmi'; }), one = hd.filter(function (x) { return x.state === 'signal'; })[0] || hd[0], kids = T.kids(), t = [];
    t.push(['photos', 'My Media', '#5fb8e0', 'go', 'media'], ['film', 'Theater', '#ee6a7c', 'go', 'theater']);
    if (!kids) t.push(['games', 'Play a PC', '#9a7bf0', 'go', 'games']);
    t.push(['music', 'Music', '#45c2ae', 'music', '']);
    if (!kids) t.push(['globe', 'Browser', '#4f9df0', 'go', 'browser'], ['store', 'Hearth Store', '#f0793a', 'go', 'store']);
    t.push(one ? ['input', one.name, '#e8c34a', 'input', one.id] : ['input', 'Inputs', '#e8c34a', 'inputs', '']);
    t.push(['apps', 'All apps', '#9aa7b5', 'go', 'apps']);
    return t;
  };
  function card(x, key) {
    return '<button class="kcard" data-f data-key="' + key + '" data-act="open" data-arg="' + key + '" data-menu="' + key + '" aria-label="' + E(x.title + ', ' + x.sub) + '">' + (x.img ? '<img class="art" src="' + E(x.img) + '" alt="" loading="lazy">' : '') +
      '<span class="shade"></span><span class="tx"><b>' + E(x.title) + '</b><span>' + E(x.sub) + '</span>' + (x.pct ? '<span class="hbar2" style="height:7px"><i style="width:' + Math.round(x.pct) + '%"></i></span>' : '') + '</span></button>';
  }
  /** Under the tiles: what you've started (the banner's own one is up there), then what's new, then what's saved. */
  H.watching = function () {
    var s = T.settings.home, top = s.hero !== false && H.heroes[0] ? H.heroes[0].x : null, seenIds = {}, out = [];
    var add = function (x) { var it = x.item || x, k = x.src + ':' + (it.seriesId || x.id); if (seenIds[k] || out.length >= 12) return; seenIds[k] = 1; out.push(x); };
    if (top) seenIds[top.src + ':' + ((top.item || top).seriesId || top.id)] = 1;
    H.keep.forEach(add);
    if (s.rowNew !== false) H.latest.forEach(add);
    (T.json('theater') || []).filter(function (x) { return !(x.pct >= 97 || x.watched); }).map(linkItem).forEach(add);
    return out;
  };
  var cards = {};
  T.screen('home', {
    first: 'resume',
    enter: function (arg, back) { H.apps = T.homeApps(); if (T.data.link) H.dev.peers = T.data.link.peers || []; if (!back || !H.heroes.length) H.refresh(); setTimeout(function () { if (T.cur === 'home') T.linkSeen(); }, 0); },
    resume: function () { H.apps = T.homeApps(); H.refresh(); },
    refresh: function () { H.refresh(); },
    render: function () {
      var s = T.settings.home, out = '<div class="screen"><div class="home" data-scrolly><div class="homein"><div class="toprow' + (s.hero === false ? ' low' : '') + '">' + (s.hero !== false ? heroHtml() : '') + sideHtml() + '</div>';
      cards = {};
      out += '<div class="tiles" data-totop>';
      H.tiles().forEach(function (t, i) { out += '<button class="atile" data-f data-key="tile' + i + '" data-act="' + t[3] + '" data-arg="' + E(t[4]) + '">' + T.ic(t[0], 46, 1.7, 'color:' + tint(t[2])) + '<span>' + E(t[1]) + '</span></button>'; });
      out += '</div>';
      if (s.rowKeep !== false) {
        var w = H.watching();
        out += '<section class="keeprow" aria-label="Keep watching" data-totop><div class="row-scroll">';
        w.forEach(function (x, i) { var k = 'k' + i; cards[k] = x; out += card(x, k); });
        if (!w.length) out += '<span class="hcard kempty">' + (H.loading ? 'Loading…' : T.Media.ready ? 'Start something in My Media or save a link in Theater and it shows up here.' : 'Connect your PC (My Media) or save a link in Theater to see it here.') + '</span>';
        out += '</div></section>';
      }
      if (s.rowApps !== false) {
        out += '<section class="lowrow"><h2 class="row">Your apps</h2><div class="row-scroll">';
        var tiles = H.apps.home.map(function (a) { return { name: a.label, bg: T.tileColor(a.pkg), pkg: a.pkg, app: a }; });
        if (T.kids()) tiles = tiles.filter(function (t) { return /kids/i.test(t.pkg); });
        tiles.push({ name: 'See all apps', bg: 'var(--tile)', go: 'apps' });
        tiles.forEach(function (t, i) { out += '<button class="tile" style="width:209px;height:117px;flex:none;background:' + t.bg + ';font-size:21px" data-f data-key="app' + i + '" data-act="' + (t.go ? 'go' : 'app') + '" data-arg="' + E(t.go || t.pkg) + '" aria-label="' + E(t.name) + '">' + (t.app ? T.tileInner(t.app, E(t.name), 44) : E(t.name)) + '</button>'; });
        out += '</div></section>';
      }
      var rows = [];
      if (s.rowNew !== false && H.latest.length) rows.push(['Recently added on your PC', H.latest]);
      if (s.rowTheater) rows.push(['Theater', (T.json('theater') || []).slice(0, 8).map(linkItem)]);
      rows.forEach(function (r, ri) {
        out += '<section class="lowrow"><h2 class="row">' + E(r[0]) + '</h2><div class="row-scroll">';
        r[1].forEach(function (x, i) { var k = 'r' + ri + '_' + i; cards[k] = x; out += card(x, k); });
        out += '</div></section>';
      });
      return out + '<div class="homeend"></div></div></div>' + T.footer() + '</div>';
    },
    after: function () {
      clearInterval(H.rot);
      var secs = Number(T.settings.home.rotate) || 0;
      if (secs > 0) H.rot = setInterval(function () {
        var k = T.focusKey();
        // Never while you're on it, and not while it's scrolled out of sight.
        if (T.cur !== 'home' || T.layer || H.heroes.length < 2 || ['resume', 'episodes', 'pin', 'heroNext'].indexOf(k) >= 0) return;
        var hero = document.querySelector('.hero'), sc = document.querySelector('.home'); if (!hero || (sc && sc.scrollTop > 60)) return;
        H.hero = (H.hero + 1) % H.heroes.length; hero.outerHTML = heroHtml(); T.lineUp();
      }, secs * 1000);
    },
    leave: function () { clearInterval(H.rot); },
    act: function (act, arg) {
      var h = H.heroes[H.hero];
      if (act === 'heroNext') { H.hero = (H.hero + 1) % H.heroes.length; T.render('heroNext'); return true; }
      if (act === 'app') { if (!T.n('appOpen', arg)) T.toast('That app couldn\'t be opened'); return true; }
      if (act === 'music') { T.go('media', { kind: 'Music' }, { focus: 'k3' }); return true; }
      if (act === 'input') { if (T.n('inputSwitch', arg) === false) T.toast('The TV wouldn\'t switch to that input'); return true; }
      if (act === 'setupMedia') { T.go('settings', 'My Media'); return true; }
      if (act === 'pair') { T.go('settings', 'Hearth Link'); return true; }
      if (act === 'device') { deviceBox((H.dev.peers || []).filter(function (p) { return p.id === arg; })[0]); return true; }
      if (act === 'printer') { printerBox(); return true; }
      if (act === 'heroPlay' && h) { open(h.x, true); return true; }
      if (act === 'heroMore' && h) { open(h.x, false); return true; }
      if (act === 'pin' && h) { pinIt(h.x); T.render('pin'); return true; }
      if (act === 'open' && cards[arg]) { open(cards[arg], true); return true; }
      return false;
    },
    menu: function (key) { var x = key === 'hero' ? (H.heroes[H.hero] || {}).x : cards[key]; if (x) { pinIt(x); if (key === 'hero') T.render(); else H.refresh(); } }
  });
  function tint(c) { return T.settingsLook && T.settingsLook.mode === 'light' ? 'var(--focus)' : 'rgb(' + [1, 3, 5].map(function (i) { return Math.round(parseInt(c.substr(i, 2), 16) * 0.72 + 255 * 0.28); }).join(',') + ')'; }
  function pinIt(x) {
    var it = x.item || x, list = pins(), was = isPinned(it);
    if (was) list = list.filter(function (p) { return !(p.id === it.id && p.src === it.src); });
    else list = [{ src: x.src, id: it.id, title: x.title, sub: x.sub, img: x.img, backdrop: x.backdrop, kind: x.kind, link: x.link, item: x.item }].concat(list).slice(0, 6);
    setPins(list); T.toast((was ? 'Unpinned ' : 'Pinned ') + x.title + (was ? '' : ' to the top of Home'));
  }
  function box(id, icon, title, sub, extra, btns) {
    T.open({
      id: id, first: btns[0][0],
      render: function () {
        return '<div class="dim"><div class="dialog on-panel" role="dialog" aria-label="' + E(title) + '" style="width:720px;gap:20px"><span style="display:flex;gap:22px;align-items:center">' + T.ic(icon, 52, 1.7, 'color:var(--focus)') + '<span style="display:flex;flex-direction:column;gap:4px;min-width:0"><b style="font-size:32px">' + E(title) + '</b><span class="muted" style="font-size:22px">' + E(sub) + '</span></span></span>' + (extra || '') +
          btns.map(function (b, i) { return '<button class="btn' + (i ? '' : ' primary') + '" data-f data-key="' + b[0] + '" data-act="' + b[0] + '">' + E(b[1]) + '</button>'; }).join('') + '</div></div>';
      },
      act: function (act) { var b = btns.filter(function (x) { return x[0] === act; })[0]; if (!b) return false; T.close(); if (b[2]) b[2](); return true; }
    });
  }
  T.box = box;
  function deviceBox(p) {
    if (!p) return;
    var plays = p.online && T.N && T.N.streamPc && !T.kids() && p.kind !== 'truck' && p.kind !== 'tablet', b = [];
    if (plays) b.push(['dPlay', 'Play it on this TV', function () { T.playPc(p); }]);
    else if (!p.online && p.canWake) b.push(['dWake', 'Wake it', function () { T.wakePc(p); }]);
    if (!T.kids()) b.push(['dAll', 'All your devices', function () { T.go('settings', 'Hearth Link'); }]);
    b.push(['close', 'Close']);
    box('device', p.kind === 'truck' ? 'truck' : p.kind === 'handheld' ? 'games' : 'desk', p.name, p.online ? (p.lan ? 'On, on this network' : 'On, over the internet') : 'Off or asleep' + seen(p), p.kind === 'truck' ? '<span class="soft" style="font-size:21px;line-height:1.45">The truck says when it\'s on. Its doors and fuel are on its own screen.</span>' : '', b);
  }
  function printerBox() {
    var a = H.dev.printers; if (!a.length) return;
    box('printer', 'printer', a.length === 1 ? (a[0].on || a[0].title) : 'Your 3D printers', 'From your PC, looked at every two minutes', a.map(function (p) { return '<div class="hcard" style="padding:18px 22px;display:flex;flex-direction:column;gap:8px"><b style="font-size:24px">' + E(p.title) + '</b><span class="muted" style="font-size:21px">' + E(p.sub + (p.on && a.length > 1 ? ', on the ' + p.on : '')) + '</span>' + (p.pct ? '<span class="hbar2"><i style="width:' + p.pct + '%"></i></span>' : '') + '</div>'; }).join(''), [['close', 'Close']]);
  }
  function open(x, play) {
    if (x.src === 'theater') { if (play) T.theaterPlay(x.link); else T.go('theater'); return; }
    var it = x.item || x;
    if (it.kind === 'episode') { if (play) T.play(it); else T.go('show', it.seriesId); }
    else if (it.kind === 'show') T.go('show', it.id);
    else if (it.kind === 'movie') { if (play) T.play(it); else T.go('media', { detail: it }); }
    else T.go('media', { detail: it });
  }
  T.openItem = open;
  T.Home = H;
})();
