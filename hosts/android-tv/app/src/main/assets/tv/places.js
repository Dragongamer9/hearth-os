/* The places Hearth's bar and home open that aren't their own files: Games (play one of your PCs on the TV with Hearth
   Stream), Browser (a site, full screen in the viewer, with its ad blocker and pointer), Hearth Store (what's for this TV:
   Hearth TV's own update, and the TV's own app store), the Hearth menu (the flame), and the note the first time
   Hearth's look comes up. */
(function () {
  'use strict';
  var T = window.hearthTV, E = T.esc;
  function title(t, sub) { return '<div style="display:flex;flex-direction:column;gap:4px;padding-bottom:26px"><h1 style="font-size:44px;font-weight:700;line-height:1.15">' + E(t) + '</h1><span class="muted" style="font-size:23px">' + E(sub) + '</span></div>'; }
  function empty(t, s, btns) {
    return '<div class="hcard" style="padding:40px;display:flex;flex-direction:column;gap:14px;max-width:1100px"><b style="font-size:32px">' + E(t) + '</b><span class="soft" style="font-size:23px;line-height:1.45">' + E(s) + '</span><div style="display:flex;gap:16px;padding-top:10px">' +
      btns.map(function (b, i) { return '<button class="btn' + (i ? '' : ' primary') + '" data-f data-key="' + b[0] + '" data-act="' + b[0] + '">' + E(b[1]) + '</button>'; }).join('') + '</div></div>';
  }

  // ---------- Games: your PCs, played on this TV ----------
  T.playPc = function (p) {
    if (!T.N || !T.N.streamPc) { T.toast('This TV can\'t play a PC'); return; }
    T.toast('Starting ' + p.name + '…'); T.n('streamPc', p.id, p.name);
  };
  T.wakePc = function (p) {
    T.toast('Waking ' + p.name + '…');
    T.call('link', 'net.wake', JSON.stringify({ peer: p.id })).then(function (r) {
      T.toast(r && r.ok ? 'Sent ' + p.name + ' the wake-up. It shows as on here when it answers' : (r && r.error) || p.name + ' couldn\'t be woken from here');
    });
  };
  function myPcs() {
    var ps = T.data.link ? (T.data.link.peers || []) : null; if (!ps) return null;
    return ps.filter(function (p) { return !p.friend && ['tv', 'truck', 'tablet', 'phone'].indexOf(p.kind) < 0; }).sort(function (a, b) { return (b.online ? 1 : 0) - (a.online ? 1 : 0) || String(a.name).localeCompare(b.name); });
  }
  T.screen('games', {
    first: 'g0',
    linkSeen: function () { if (!T.layer) T.render(); },
    render: function () {
      var ps = myPcs(), out = '<div class="screen"><div class="page">' + title('Games', 'Your PCs, played on this TV with a controller or the remote');
      if (!T.n('linkAvailable')) out += empty('Hearth Link isn\'t on this TV', 'Playing a PC here needs it: it comes with Hearth TV on Android 9 and newer.', [['gInputs', 'Pick a TV input instead']]);
      else if (!ps) out += '<span class="muted" style="font-size:24px">Looking for your PCs…</span>';
      else if (!ps.length) out += empty('No PC is paired with this TV yet', 'Pair it once with Hearth Link: the TV shows a code and you type it on the PC.', [['gPair', 'Pair a PC'], ['gInputs', 'Pick a TV input']]);
      else {
        out += '<div data-scrolly style="flex:1;min-height:0;overflow:hidden;margin:-18px;padding:18px"><div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:24px">';
        ps.forEach(function (p, i) {
          out += '<button class="hcard" data-f data-key="g' + i + '" data-act="pc" data-arg="' + E(p.id) + '" style="padding:30px;display:flex;flex-direction:column;gap:18px;text-align:left' + (p.online ? '' : ';color:var(--muted)') + '"><span style="display:flex;justify-content:space-between;align-items:flex-start">' + T.ic(p.kind === 'handheld' ? 'games' : 'desk', 64, 1.6, 'color:' + (p.online ? 'var(--focus)' : 'var(--muted)')) +
            '<span style="display:flex;align-items:center;gap:10px;font-size:21px"><span class="dot' + (p.online ? '' : ' off') + '"></span>' + (p.online ? (p.lan ? 'On, on this network' : 'On, over the internet') : 'Off or asleep') + '</span></span><b style="font-size:32px">' + E(p.name) + '</b>' +
            '<span style="display:flex;align-items:center;gap:12px;font-size:23px;font-weight:600">' + T.ic(p.online ? 'play' : p.canWake ? 'power' : 'info', 28) + (p.online ? 'Play on this TV' : p.canWake ? 'Wake it' : 'Turn it on to play') + '</span></button>';
        });
        out += '</div></div>';
      }
      return out + '</div>' + T.footer(ps && ps.length ? [['OK', 'Play or wake'], ['↩', 'Back']] : [], 'Hearth Stream, over Hearth Link: nothing to set up') + '</div>';
    },
    act: function (act, arg) {
      if (act === 'pc') { var p = (myPcs() || []).filter(function (x) { return x.id === arg; })[0]; if (!p) return true; if (p.online) T.playPc(p); else if (p.canWake) T.wakePc(p); else T.toast(p.name + ' is off or asleep. Turn it on, and it can be played here'); return true; }
      if (act === 'gPair') { T.go('settings', 'Hearth Link'); return true; }
      if (act === 'gInputs') { T.showInputs(); return true; }
      return false;
    }
  });

  // ---------- Browser ----------
  /** What was typed as an address: a site as it is, words as a search. */
  T.siteOf = function (t) {
    t = String(t || '').trim(); if (!t) return '';
    if (/^https?:\/\//i.test(t)) return t;
    if (!/\s/.test(t) && /^[^/]+\.[a-z]{2,}(:\d+)?(\/.*)?$/i.test(t)) return 'https://' + t;
    return 'https://duckduckgo.com/?q=' + encodeURIComponent(t);
  };
  function sites() { return T.state.sites || []; }
  function openSite(url) {
    var host = url.replace(/^https?:\/\/(www\.)?/i, '').split(/[/?#]/)[0], l = [{ url: url, name: host === 'duckduckgo.com' ? decodeURIComponent((/[?&]q=([^&]*)/.exec(url) || ['', host])[1]) : host, search: host === 'duckduckgo.com' }].concat(sites().filter(function (x) { return x.url !== url; })).slice(0, 12);
    T.setState({ sites: l });
    if (T.n('openViewer', url, host, JSON.stringify(T.pointerLook())) === null && !T.N) T.toast('Opens on the TV: ' + url);
  }
  T.screen('browser', {
    first: 'bType',
    resume: function () { T.render(); },
    render: function () {
      var l = sites(), out = '<div class="screen"><div class="page">' + title('Browser', 'Sites full screen, with the ad blocker and a pointer you move with the remote');
      out += '<button class="hwell" data-f data-key="bType" data-act="type" style="flex:none;text-align:left">' + T.ic('search', 40) + '<span class="muted">Type a site or what to look for</span></button>';
      out += '<h2 class="row" style="padding:34px 0 18px">Lately</h2>';
      if (!l.length) out += '<span class="muted" style="font-size:23px">Sites you open show up here.</span>';
      out += '<div data-scrolly style="flex:1;min-height:0;overflow:hidden;margin:-18px;padding:18px"><div style="display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:18px">';
      l.forEach(function (x, i) { out += '<button class="hcard" data-f data-key="b' + i + '" data-act="site" data-arg="' + i + '" style="height:110px;padding:0 24px;display:flex;align-items:center;gap:18px;font-size:24px;font-weight:600;text-align:left">' + T.ic(x.search ? 'search' : 'globe', 38, 1.7, 'color:var(--focus)') + '<span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">' + E(x.name) + '</span></button>'; });
      if (l.length) out += '<button class="hcard" data-f data-key="bClear" data-act="clear" style="height:110px;padding:0 24px;display:flex;align-items:center;gap:18px;font-size:24px;font-weight:600;color:var(--muted)">' + T.ic('x', 34) + 'Forget these</button>';
      return out + '</div></div></div>' + T.footer([['OK', 'Open'], ['↩', 'Back']], 'Save a site you want to keep in Theater') + '</div>';
    },
    act: function (act, arg) {
      if (act === 'type') { T.askText('Type a site or what to look for', '', function (t) { var u = T.siteOf(t); if (u) openSite(u); T.render(); }, { ok: 'Go' }); return true; }
      if (act === 'site') { var x = sites()[Number(arg)]; if (x) { openSite(x.url); T.render('b0'); } return true; }
      if (act === 'clear') { T.setState({ sites: [] }); T.toast('Forgotten'); T.render('bType'); return true; }
      return false;
    }
  });

  // ---------- Hearth Store on the TV ----------
  var ST = { up: null, busy: '' };
  function check() { ST.busy = 'check'; T.call('updateCheck').then(function (r) { ST.busy = ''; ST.up = r || { error: 'Couldn\'t check for updates' }; if (T.cur === 'store') T.render(); }); }
  T.screen('store', {
    first: 'stGo',
    enter: function () { check(); },
    render: function () {
      var u = ST.up, v = T.n('version') || '', play = (T.json('apps') || []).some(function (a) { return a.pkg === 'com.android.vending'; });
      var line = ST.busy === 'install' ? 'Downloading…' : ST.busy ? 'Checking…' : !u ? '' : u.error ? u.error : u.newer ? 'Hearth TV ' + u.latest + ' is ready' : 'Up to date';
      var card = function (icon, name, sub, st, key, btn, on, extra) {
        return '<div class="hcard" style="padding:30px;display:flex;align-items:center;gap:26px">' + T.ic(icon, 64, 1.6, 'color:var(--focus)') + '<span style="flex:1;display:flex;flex-direction:column;gap:4px;min-width:0"><b style="font-size:30px">' + E(name) + '</b><span class="muted" style="font-size:22px">' + E(sub) + '</span><span style="font-size:22px;font-weight:600"' + (extra || '') + '>' + E(st) + '</span></span><button class="btn' + (on ? ' primary' : '') + '" data-f data-key="' + key + '" data-act="' + key + '">' + E(btn) + '</button></div>';
      };
      var out = '<div class="screen"><div class="page">' + title('Hearth Store', 'What Hearth has for this TV') + '<div style="display:flex;flex-direction:column;gap:18px;max-width:1300px">' +
        card('flame', 'Hearth TV', 'Version ' + v, line, 'stGo', ST.busy ? 'Working…' : u && u.newer ? 'Update' : u && u.error ? 'Try again' : 'Check again', u && u.newer, ' data-update') +
        (play ? card('apps', 'Other apps', 'Netflix, YouTube and the rest come from the TV\'s own store', 'Google Play', 'stPlay', 'Open', false) : '') + '</div></div>';
      return out + T.footer([['OK', 'Pick'], ['↩', 'Back']], 'Hearth\'s apps for your PC are in the Hearth Store there') + '</div>';
    },
    act: function (act) {
      if (act === 'stPlay') { if (!T.n('appOpen', 'com.android.vending')) T.toast('Google Play couldn\'t be opened'); return true; }
      if (act !== 'stGo') return false;
      if (ST.busy) return true;
      if (ST.up && ST.up.newer) {
        ST.busy = 'install'; T.render();
        T.call('updateInstall', ST.up.url).then(function (r) { ST.busy = ''; if (r && r.message) T.toast(r.message); else if (!r || r.error) T.toast('The update didn\'t finish' + (r && r.error ? ': ' + r.error : '') + '. Try again'); if (T.cur === 'store') T.render(); });
      } else { check(); T.render(); }
      return true;
    }
  });

  // ---------- The Hearth menu (the flame) ----------
  T.hearthMenu = function () {
    var kids = T.kids(), items = [];
    if (!kids) items.push(['store', 'Hearth Store', function () { T.go('store'); }], ['globe', 'Browser', function () { T.go('browser'); }]);
    items.push(['moon', 'Screensaver now', function () { T.go('screensaver'); }], ['user', 'Who\'s watching', function () { T.showProfiles(); }]);
    if (!kids) items.push(['settings', 'All settings', function () { T.go('settings'); }]);
    if (!kids && T.settings.styleBefore) items.push(['back2', 'Back to how it looked before', function () { T.backToBefore(); }]);
    T.open({
      id: 'hearth', first: 'hm0',
      render: function () {
        return '<div style="position:absolute;inset:0;background:rgba(6,3,14,.45)"></div><div class="hpanel dense on-panel" role="menu" aria-label="Hearth" style="position:absolute;left:60px;bottom:calc(var(--barh) + 18px);width:520px;padding:20px;display:flex;flex-direction:column;gap:6px">' +
          items.map(function (x, i) { return '<button class="hsec" role="menuitem" style="height:70px;font-size:26px;gap:20px;padding:0 20px" data-f data-key="hm' + i + '" data-act="hm" data-arg="' + i + '">' + T.ic(x[0], 34, 1.7, 'color:var(--focus)') + E(x[1]) + '</button>'; }).join('') + '</div>';
      },
      act: function (act, arg) { if (act !== 'hm') return false; T.close(); items[Number(arg)][2](); return true; }
    });
  };
  /** The first time Hearth's look comes up on a TV that had another: one press keeps it, one press goes back. */
  T.hearthNew = function () {
    T.box('hearthNew', 'flame', 'Hearth TV looks like Hearth now', 'The same look as your PC, with Hearth\'s bar along the bottom', '<span class="soft" style="font-size:22px;line-height:1.45">Your apps, pins, profiles and settings are as you left them. Glass and Solid are in Settings, and the flame on the bar can put the look you had back later too.</span>',
      [['hnKeep', 'Keep it'], ['hnBack', 'Back to how it looked before', function () { T.backToBefore(); }]]);
  };
})();
