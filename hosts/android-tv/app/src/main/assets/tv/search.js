/* Search (docs/mockups/hearth-tv-match-hearth, TVArcade2 and TVGlass2): one box over your PC's shows, movies and music,
   Theater, the apps, your PC's games, every setting and every place the TV can open; the remote's keyboard under the box
   while you type, voice, and "look for it in another app". Quick settings are beside it (quick.js). */
(function () {
  'use strict';
  var T = window.hearthTV, E = T.esc, R = window.HearthTVRules, Q = T.quick;
  var SR = { q: '', media: [], seq: 0, typing: true, items: [], games: [], gamesAt: 0, next: {} };
  function recent() { return (T.state.recentSearches || []).slice(0, 5); }
  function remember(q) { q = q.trim(); if (!q) return; var r = recent().filter(function (x) { return x !== q; }); r.unshift(q); T.setState({ recentSearches: r.slice(0, 5) }); }
  function draw(key) { if (T.cur === 'search' && !T.layer) T.render(key); }
  function runMedia() {
    var q = SR.q.trim(), n = ++SR.seq;
    if (!q || !T.Media.ready) { SR.media = []; return; }
    T.Media.search(q).then(function (r) {
      if (n !== SR.seq) return;
      SR.media = r; draw();
      // the best show says which episode is next
      var s = r.filter(function (x) { return x.kind === 'show'; })[0];
      if (s && SR.next[s.id] === undefined) { SR.next[s.id] = ''; T.Media.nextUp(s.id).then(function (e) { var x = e && e[0]; if (x && x.index) { SR.next[s.id] = 'season ' + (x.parentIndex || 1) + ' episode ' + x.index + ' next'; draw(); } }).catch(function () {}); }
    }).catch(function () {});
  }
  var typing;
  function changed() { clearTimeout(typing); typing = setTimeout(runMedia, 350); T.render(); }
  function mediaAbout(x) {
    if (x.kind === 'album') return (x.playlist ? 'Playlist' : 'Album') + (x.childCount ? ', ' + x.childCount + ' songs' : '') + ', My Media';
    if (x.kind === 'show') return 'Series, on your PC' + (SR.next[x.id] ? ', ' + SR.next[x.id] : x.unplayed ? ', ' + x.unplayed + ' new' : '');
    return 'Movie, on your PC' + (x.pct > 0 && x.pct < 97 ? ', ' + T.mins(Math.max(1, x.mins * (100 - x.pct) / 100)) + ' left' : x.year ? ', ' + x.year : '');
  }
  /** The places on this TV: its pages, its inputs, your PCs. */
  function places() {
    var kids = T.kids(), go = function (icon, name, about, more, run) { return { icon: icon, name: name, about: about, more: more, run: run }; }, to = function (s, a) { return function () { T.go(s, a); }; };
    var p = [go('home', 'Home', 'Hearth TV', '', T.home), go('apps', 'Apps', 'Every app on this TV', '', to('apps')), go('photos', 'My Media', 'Your PC\'s shows, movies and music', 'jellyfin plex library', to('media')), go('film', 'Theater', 'Your saved links', 'videos links add a link', to('theater')),
      go('moon', 'Screensaver', 'Start it now', '', to('screensaver')), go('user', 'Who\'s watching', 'Profiles', 'switch profile', T.showProfiles)];
    ['games', 'browser', 'store'].forEach(function (s, i) { if (T.screens[s] && !kids) p.push(go(['games', 'globe', 'store'][i], ['Games', 'Browser', 'Hearth Store'][i], ['Your PCs, played on this TV', 'Websites with the remote', 'Hearth TV\'s updates'][i], ['play a pc remote play stream', 'internet web', 'update'][i], to(s))); });
    T.inputList().forEach(function (x) { p.push(go('input', x.name, 'Input' + (x.name === x.port ? '' : ', ' + x.port), 'hdmi input switch', function () { if (T.n('inputSwitch', x.id) === false) T.toast('The TV wouldn\'t switch to that input'); })); });
    if (!kids) {
      R.pcs(T.data.link && T.data.link.peers).forEach(function (c) { p.push(go('desk', c.name, c.online ? 'Play this PC here' : 'Off or asleep', 'pc play', function () { if (c.online) T.n('streamPc', c.id, c.name); else { T.toast('Waking ' + c.name + '…'); T.call('link', 'peer.wake', JSON.stringify({ id: c.id })).then(function (r) { if (!r || !r.ok) T.toast((r && r.error) || c.name + ' couldn\'t be woken'); }); } })); });
      p.push(go('settings', 'Settings', 'Hearth TV', '', to('settings')), go('settings', 'The TV\'s own settings', 'Android\'s settings', 'google tcl system', function () { if (!T.n('openSystem', 'settings')) T.toast('The TV\'s settings couldn\'t be opened'); }));
    }
    return p;
  }
  function playGame(g) {
    T.toast('Starting ' + g.title + ' on ' + g.pcName + '…');
    T.call('pcGameStart', g.pc, g.id).then(function (r) { if (r && r.ok) T.n('streamPc', g.pc, g.pcName); else T.toast((r && r.error) || g.pcName + ' didn\'t answer'); });
  }
  /** Everything the words match, the best first. */
  function find(q) {
    var kids = T.kids(), all = [];
    SR.media.forEach(function (x) { all.push({ icon: x.kind === 'album' ? 'music' : 'film', name: x.title, about: mediaAbout(x), more: q, run: function () { if (x.kind === 'album') T.playAlbum(x); else T.openItem({ item: x, src: x.src, kind: x.kind }, false); } }); });
    (T.json('theater') || []).forEach(function (x) { all.push({ icon: 'film', name: x.title, about: 'Theater, ' + x.site, more: x.site, run: function () { T.theaterPlay(x); } }); });
    (SR.apps || []).forEach(function (a) { all.push({ icon: 'apps', name: a.label, about: 'App on this TV', run: function () { if (!T.n('appOpen', a.pkg)) T.toast('That app couldn\'t be opened'); } }); });
    if (!kids) SR.games.forEach(function (g) { all.push({ icon: 'games', name: g.title, about: 'Game, installed on ' + g.pcName, run: function () { playGame(g); } }); });
    all = all.concat(places());
    if (!kids) T.settingsIndex().forEach(function (s) { all.push({ icon: 'settings', name: s.name, about: s.sec + (s.page ? ', ' + s.page.toLowerCase() : ''), more: s.more, run: function () { T.go('settings', s.page || s.sec, { focus: s.key }); } }); });
    return R.rank(all, q, function (x) { return x.name; }, function (x) { return x.more; }).slice(0, 14);
  }
  function hit(x, i) { return '<button class="hcard shit" data-f data-key="r' + i + '" data-act="res" data-arg="' + i + '">' + T.ic(x.icon, 42) + '<span class="qt"><b>' + E(x.name) + '</b><span>' + E(x.about) + '</span></span></button>'; }
  function other() {
    var list = [['YouTube', 'com.google.android.youtube.tv'], ['Netflix', 'com.netflix.ninja'], ['Prime Video', 'com.amazon.amazonvideo.livingroom'], ['Disney+', 'com.disney.disneyplus']].filter(function (o) { return !T.N || (SR.apps || []).some(function (a) { return a.pkg === o[1]; }); });
    return !list.length ? '' : '<b>Search for "' + E(SR.q) + '" in another app</b><div class="schips">' + list.map(function (o, i) { return '<button class="btn small" data-f data-key="oa' + i + '" data-act="elsewhere" data-arg="' + o[1] + '">' + o[0] + '</button>'; }).join('') + '</div>';
  }
  function keys() {
    var h = '<div class="keys13" aria-label="Keyboard">';
    'abcdefghijklmnopqrstuvwxyz1234567890'.split('').forEach(function (c) { h += '<button class="key" data-f data-key="k' + c + '" data-act="k" data-arg="' + c + '">' + c + '</button>'; });
    h += '<button class="key wide" data-f data-key="kSpace" data-act="space">Space</button></div><div class="kacts">';
    [['kDel', 'del', 'Delete'], ['kClear', 'clear', 'Clear'], ['kVoice', 'voice', T.ICON.mic + 'Voice'], ['kDone', 'done', 'Done']].forEach(function (b) { h += '<button class="btn' + (b[1] === 'done' && SR.q ? ' primary' : '') + '" data-f data-key="' + b[0] + '" data-act="' + b[1] + '">' + b[2] + '</button>'; });
    return h + '</div>';
  }
  T.screen('search', {
    first: 'sbox',
    enter: function (arg, back) {
      if (!back) { SR.typing = !(arg && arg.quick) && !SR.q; SR.fresh = !(arg && arg.quick); }
      SR.apps = T.json('apps') || []; if (SR.q) runMedia();
      if (Date.now() - SR.gamesAt > 300000 && T.N && !T.kids() && T.n('linkAvailable')) { SR.gamesAt = Date.now(); T.call('pcGames').then(function (g) { SR.games = Array.isArray(g) ? g : []; if (!SR.games.length) SR.gamesAt = 0; if (SR.q) draw(); }); }
      Q.open();
    },
    leave: function () { Q.close(); clearTimeout(typing); },
    resume: function () { Q.redraw(); },
    linkSeen: function () { Q.redraw(); },
    voice: function (text) { if (!text) { T.toast('Didn\'t catch that'); return; } SR.q = text; SR.typing = false; remember(text); T.toast('Heard: "' + text + '"'); runMedia(); if (T.cur !== 'search') T.go('search', null, { focus: 'r0' }); else T.render('r0'); },
    back: function () { if (SR.typing && SR.q) { SR.typing = false; T.render(SR.items.length ? 'r0' : 'sbox'); return true; } return false; },
    render: function () {
      SR.keep = {}; [].forEach.call(document.querySelectorAll('[data-keep]'), function (e) { SR.keep[e.getAttribute('data-keep')] = e.scrollTop; });
      var q = SR.q.trim(), list = SR.items = q ? find(q) : [];
      var out = '<div class="screen"><section class="hpanel dense spanel" aria-label="Search"><button class="hwell" aria-label="Search box" data-f data-key="sbox" data-act="type">' + T.ic('search', 40) +
        (SR.q ? '<span class="q">' + E(SR.q) + '</span><i class="hcaret"></i>' : '<i class="hcaret" style="margin:0 -14px 0 0"></i><span class="muted" style="font-weight:400">Shows, apps, games and settings</span>') + '</button>';
      if (SR.typing) out += keys();
      out += '<div class="sres" data-scrolly data-keep="search' + (SR.typing ? '-typing' : '') + '">';
      if (list.length) out += '<b>Best match</b>' + hit(list[0], 0) + (list.length > 1 ? '<b>Everywhere else</b>' + list.slice(1).map(function (x, i) { return hit(x, i + 1); }).join('') : '');
      else if (q) out += '<span class="soft" style="font-size:24px;line-height:1.4">Nothing on this TV, on your PC or in Theater matches "' + E(SR.q) + '".</span>';
      if (q) out += other();
      else {
        out += recent().length ? '<b>Recent</b><div class="schips">' + recent().map(function (r, i) { return '<button class="btn small" data-f data-key="rc' + i + '" data-act="recent" data-arg="' + E(r) + '">' + E(r) + '</button>'; }).join('') + '</div>' : '';
        if (!SR.typing) out += '<div class="schips"><button class="btn small" data-f data-key="kType" data-act="type">' + T.ic('keyboard', 28) + 'Type</button><button class="btn small" data-f data-key="kVoice" data-act="voice">' + T.ICON.mic + 'Voice search</button></div>';
        out += '<span class="muted" style="font-size:22px;line-height:1.4">Hold the microphone button on the remote to say it.</span>';
      }
      return out + '</div></section>' + Q.html() + T.footer() + '</div>';
    },
    after: function () {
      [].forEach.call(document.querySelectorAll('[data-keep]'), function (e) { var y = SR.keep[e.getAttribute('data-keep')]; if (y) { e.style.scrollBehavior = 'auto'; e.scrollTop = y; e.style.scrollBehavior = ''; } });
      // from the bar's Search the first letter is ready, not the bar
      if (SR.fresh) { SR.fresh = false; setTimeout(function () { if (T.cur === 'search' && !T.layer && /^(bar-|flame|gear|profile)/.test(T.focusKey() || 'bar-')) T.focus(SR.typing ? 'ka' : 'sbox'); }, 0); }
    },
    menu: function (k) { Q.menu(k); },
    key: function (k, e) {
      if (Q.key(k)) return true;
      // A keyboard (or a remote with letters) types straight in.
      if (e && k && k.length === 1 && /[\w ]/.test(k) && !(k === ' ' && !SR.q)) { SR.q = (SR.q + k.toLowerCase()).slice(0, 40); changed(); return true; }
      if (e && k === 'Backspace' && SR.q) { SR.q = SR.q.slice(0, -1); changed(); return true; }
      return false;
    },
    act: function (act, arg) {
      if (act === 'type') { SR.typing = !SR.typing || !SR.q; T.render(SR.typing ? 'ka' : 'sbox'); return true; }
      if (act === 'done') { SR.typing = !SR.q.trim(); T.render(SR.typing ? 'kDone' : SR.items.length ? 'r0' : 'sbox'); if (SR.typing) T.toast('Type something to look for first'); return true; }
      if (act === 'k') { SR.q = (SR.q + arg).slice(0, 40); changed(); return true; }
      if (act === 'space') { if (SR.q) SR.q += ' '; changed(); return true; }
      if (act === 'del') { SR.q = SR.q.slice(0, -1); changed(); return true; }
      if (act === 'clear') { SR.q = ''; SR.media = []; T.render(); return true; }
      if (act === 'recent') { SR.q = arg; SR.typing = false; runMedia(); T.render('sbox'); return true; }
      if (act === 'voice') { if (!T.n('voice')) T.toast('Voice search isn\'t available on this TV'); return true; }
      if (act === 'elsewhere') { remember(SR.q); if (!T.n('appSearch', arg, SR.q.trim())) T.toast('That app couldn\'t be opened'); return true; }
      if (act === 'res') { var it = SR.items[Number(arg)]; if (it) { remember(SR.q); it.run(); } return true; }
      return Q.act(act, arg);
    }
  });
})();
