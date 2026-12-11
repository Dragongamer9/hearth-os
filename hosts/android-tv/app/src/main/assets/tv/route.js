/* Hearth TV: how My Media reaches your PC (the owner, Dec 10, 2026: "it needs the update with the Hearth Network /
   link since we getting rid of tail scale").
   First through the Hearth network: the TV's own Hearth Link asks one of your PCs (by its Hearth Link id, or its
   .hearth name) for its media server and gets a local address for it (net.forward: http://127.0.0.1:<port>, on this
   TV only), carried over Hearth Link, at home or away, with no Tailscale. Only when that can't be used (a PC with an
   older Hearth Link, a TV without Hearth Link) the address saved at sign-in is used, as before: the home network, or
   Tailscale while it's still on the TV (kept as the fallback until the owner has tried the Hearth network).
   Nothing here is saved by itself: a sign-in made before this keeps its address, and the Hearth network is only
   used in memory for it (a saved sign-in never changes by itself, red flag 9).
   Pure functions, so the unit tests (hosts/android-tv/test/route.test.js) run them without a TV. */
(function (root, factory) {
  var R = factory();
  if (typeof module === 'object' && module.exports) module.exports = R;
  else root.HearthRoute = R;
})(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  var PORTS = { jellyfin: 8096, plex: 32400 };

  /** The host of an address ("http://100.101.1.2:8096" → "100.101.1.2"). */
  function hostOf(url) {
    var m = /^[a-z]+:\/\/(\[[^\]]+\]|[^\/:?#]+)/i.exec(String(url || ''));
    return m ? m[1].toLowerCase() : '';
  }
  /** A Tailscale address: 100.64.0.0/10, fd7a:115c:a1e0::/48, or a *.ts.net name. */
  function isTailscale(url) {
    var h = hostOf(url);
    if (/\.ts\.net$/.test(h)) return true;
    if (/^\[?fd7a:115c:a1e0:/i.test(h)) return true;
    var m = /^(\d+)\.(\d+)\.(\d+)\.(\d+)$/.exec(h);
    return !!m && Number(m[1]) === 100 && Number(m[2]) >= 64 && Number(m[2]) <= 127;
  }
  /** The TV's own local address from Hearth Link (net.forward): never anything else is taken as one. */
  function isLocalForward(url) { return /^http:\/\/127\.0\.0\.1:\d{1,5}$/.test(String(url || '')); }
  /** Which port a sign-in's media server is on (what the Hearth network is asked for). */
  function portFor(sess) {
    if (!sess) return 0;
    if (sess.port) return Number(sess.port);
    var m = /:(\d+)(\/|$)/.exec(String(sess.server || '').replace(/^[a-z]+:\/\//i, ''));
    if (m && (Number(m[1]) === PORTS.jellyfin || Number(m[1]) === PORTS.plex)) return Number(m[1]);
    return sess.app === 'plex' ? PORTS.plex : PORTS.jellyfin;
  }
  /** How the saved address reaches the PC, for showing: 'tailscale', 'home' or 'internet'. */
  function kindOf(url) {
    if (isTailscale(url)) return 'tailscale';
    var h = hostOf(url);
    if (/^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|127\.|localhost$)/.test(h) || /\.local$/.test(h) || /^[a-z0-9-]+$/.test(h)) return 'home';
    return 'internet';
  }

  /** Which of your PCs to ask, in order, for this sign-in: the one it was made through first (its id, then its
   *  .hearth name), then every other PC that answered with that media server running. `pcs` is net.pcs's list. */
  function candidates(sess, pcs) {
    var port = portFor(sess), out = [];
    (pcs || []).forEach(function (pc) {
      if (!pc || !pc.id || pc.answers !== true) return;
      var has = (pc.media || []).some(function (m) { return Number(m.port) === port; });
      var named = sess && (sess.peer === pc.id || (sess.host && pc.host && String(sess.host).toLowerCase() === String(pc.host).toLowerCase()));
      if (named) out.unshift(pc); else if (has) out.push(pc);
    });
    return out;
  }

  /** An error from Hearth Link or the media server, in plain words, with the button that fixes it.
   *  {text, fix: 'wake' | 'update' | 'pair' | 'retry' | 'start' | 'link', label} */
  function explain(err, pcName) {
    var e = String((err && (err.error || err.message)) || err || '');
    var pc = pcName || 'your PC';
    if (/^older:/.test(e) || /older Hearth Link/i.test(e)) return { text: pc + ' has an older Hearth Link. Update Hearth Link on it from the Hearth Store; until then Hearth TV uses its saved address.', fix: 'retry', label: 'Try again' };
    if (/isn't running/i.test(e)) return { text: e.replace(/\.?$/, '.').replace(/ Start it there, then try again\./, '') + ' Start it on ' + pc + ', then try again.', fix: 'retry', label: 'Try again' };
    if (/didn't answer|can't reach|off, asleep|offline|timed? ?out/i.test(e)) return { text: pc + ' didn\'t answer. It may be off or asleep.', fix: 'wake', label: 'Wake ' + pc };
    if (/paired devices|pair it again|not paired/i.test(e)) return { text: pc + ' isn\'t paired with this TV anymore.', fix: 'pair', label: 'Pair again' };
    if (/isn't in this build|Hearth Link is starting|closed the connection/i.test(e)) return { text: 'Hearth Link on this TV isn\'t ready yet.', fix: 'retry', label: 'Try again' };
    if (/No device of yours/i.test(e)) return { text: e.replace(/\.?$/, '.'), fix: 'link', label: 'Your PCs' };
    return { text: 'Hearth TV couldn\'t reach ' + pc + (e ? ' (' + e.replace(/^error:\s*/i, '') + ')' : '') + '.', fix: 'retry', label: 'Try again' };
  }

  /** What Settings says about how My Media reaches the PC right now (checked live, never a saved guess). */
  function describe(route) {
    if (!route || route.state === 'none') return { line: 'Not connected', good: false };
    if (route.state === 'checking') return { line: 'Checking…', good: false };
    if (route.via === 'link') return { line: 'Through the Hearth network · ' + (route.host || route.pcName || 'your PC') + (route.relay === true ? ' · through a relay' : route.relay === false ? ' · direct' : ''), good: true };
    if (route.via === 'address') return { line: (route.kind === 'tailscale' ? 'Through Tailscale (the old way)' : route.kind === 'home' ? 'On your home network' : 'Over the internet') + ' · ' + hostOf(route.server), good: true, old: route.kind === 'tailscale' };
    return { line: 'Can\'t reach your PC', good: false };
  }

  return { PORTS: PORTS, hostOf: hostOf, isTailscale: isTailscale, isLocalForward: isLocalForward, portFor: portFor, kindOf: kindOf, candidates: candidates, explain: explain, describe: describe };
});
