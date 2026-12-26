/* The rules behind search, quick settings and Settings, without a TV, so test/rules.test.js can check them. */
(function (root, make) { if (typeof module === 'object' && module.exports) module.exports = make(); else root.HearthTVRules = make(); })(this, function () {
  'use strict';
  var R = {};
  /** How well [name] matches the words typed: 0 it starts with them, 1 a word in it does, 2 they're in it, 3 they're in
      [more] (other words for it); -1 not at all. */
  R.score = function (words, name, more) {
    var w = String(words || '').trim().toLowerCase().replace(/\s+/g, ' '), n = String(name || '').toLowerCase();
    if (!w) return -1;
    if (n.indexOf(w) === 0) return 0;
    if (n.split(/[^a-z0-9\u00c0-\uffff]+/).some(function (p) { return p && p.indexOf(w) === 0; }) || n.indexOf(' ' + w) >= 0) return 1;
    if (n.indexOf(w) >= 0) return 2;
    return String(more || '').toLowerCase().indexOf(w) >= 0 ? 3 : -1;
  };
  /** The best first; things that match as well keep the order they came in. */
  R.rank = function (all, words, name, more) {
    return all.map(function (x, i) { return { x: x, i: i, s: R.score(words, name(x), more ? more(x) : '') }; }).filter(function (e) { return e.s >= 0; })
      .sort(function (a, b) { return a.s - b.s || a.i - b.i; }).map(function (e) { return e.x; });
  };

  // ---------- Night light: off, on, or from 9 PM to 6 AM ----------
  R.nightOn = function (n, hour) { n = n || {}; if (n.mode === 'on') return true; if (n.mode !== 'auto') return false; var a = n.from, b = n.to; return a > b ? hour >= a || hour < b : hour >= a && hour < b; };
  R.nightNext = function (mode) { return mode === 'on' ? 'auto' : mode === 'auto' ? 'off' : 'on'; };
  R.hourWords = function (h) { return ((h % 12) || 12) + (h < 12 ? ' AM' : ' PM'); };
  R.nightWords = function (n, hour) { n = n || {}; return n.mode === 'on' ? 'On' : n.mode !== 'auto' ? 'Off' : R.nightOn(n, hour) ? 'Until ' + R.hourWords(n.to) : 'From ' + R.hourWords(n.from); };

  // ---------- What the tiles say ----------
  R.netWords = function (n) {
    if (!n) return { on: false, sub: 'Can\'t tell' };
    if (n.way === 'none') return { on: false, sub: 'Not connected' };
    var what = n.way === 'cable' ? 'On the network cable' : n.name || (n.ghz ? 'Connected, ' + n.ghz : 'Connected');
    return n.works ? { on: true, sub: what } : { on: false, sub: 'No internet' };
  };
  /** Your own PCs (not a friend's or family's, not a phone, a truck or another TV): the same rule as PcFollow.kt. */
  R.pcs = function (peers) {
    return (peers || []).filter(function (p) { return (p.relation ? p.relation === 'mine' : !p.friend) && ['phone', 'tablet', 'tv', 'truck', 'watch'].indexOf(p.kind || '') < 0; });
  };
  R.linkWords = function (peers) {
    if (!peers) return { on: false, sub: 'Starting…' };
    var mine = R.pcs(peers), n = mine.filter(function (p) { return p.online; }).length;
    return !mine.length ? { on: false, sub: 'Pair a PC' } : { on: n > 0, sub: n ? n + (n === 1 ? ' PC on' : ' PCs on') : 'PCs asleep' };
  };
  R.roomWords = function (r) {
    if (!r) return { on: false, sub: 'Asking your PC…' };
    if (r.error) return { on: false, sub: /paired/.test(r.error) ? 'Pair a PC' : /off or asleep/.test(r.error) ? 'Your PC is off' : 'Can\'t reach your PC' };
    return r.room ? { on: !!r.room.here, sub: r.room.here ? 'Here now' : 'Walk in' } : { on: false, sub: 'None on your PC' };
  };
  R.sleepWords = function (left) { return left > 0 ? { on: true, sub: left + ' min left' } : { on: false, sub: 'Off' }; };

  // ---------- Notifications ----------
  /** What Clear all and Later put away stays away until it changes: hidden is {key: stamp}. */
  R.showing = function (all, hidden) { hidden = hidden || {}; return all.filter(function (n) { return hidden[n.key] !== n.stamp; }); };
  R.hide = function (hidden, list) {
    var o = {}, k; for (k in hidden || {}) o[k] = hidden[k];
    list.forEach(function (n) { delete o[n.key]; o[n.key] = n.stamp; });
    var keys = Object.keys(o); keys.slice(0, Math.max(0, keys.length - 40)).forEach(function (x) { delete o[x]; });
    return o;
  };
  /** Install updates by themselves: only while nothing is going on, and only when the TV lets Hearth TV do it without asking. */
  R.mayInstall = function (st) { return !!(st.auto && st.newer && st.url && st.adb && !st.playing && (st.screen === 'home' || st.screen === 'screensaver') && !st.layer); };

  // ---------- Settings: the PC's sections, and where each page of before is now ----------
  R.SECTIONS = [
    { id: 'System', icon: 'desk', about: 'Picture, sound and this TV' },
    { id: 'Bluetooth & devices', icon: 'bt', about: 'Remotes and controllers' },
    { id: 'Network & internet', icon: 'wifi', about: 'How this TV is connected' },
    { id: 'Personalization', icon: 'contrast', about: 'The same as on your PC' },
    { id: 'Apps', icon: 'files', about: 'The apps on this TV' },
    { id: 'Accounts', icon: 'home', about: 'Who uses this TV' },
    { id: 'Accessibility', icon: 'helper', about: 'Easier to read, hear and use' },
    { id: 'Updates', icon: 'download', about: 'Hearth TV keeps itself up to date' },
    { id: 'TV, inputs & remote', icon: 'couch', about: 'What\'s plugged in, the remote and TV Cleanup', hearth: true },
    { id: 'My Media', icon: 'photos', about: 'Your PC\'s shows, movies and music', hearth: true },
    { id: 'Theater', icon: 'film', about: 'Your saved links, and websites with the remote', hearth: true },
    { id: 'Your devices', icon: 'link', about: 'Hearth Link: your PCs, handhelds, phone and truck', hearth: true },
    { id: 'Help & logs', icon: 'doc', about: 'What the buttons do, and what Hearth TV noted', hearth: true }
  ];
  /** Pages inside a section: Back goes up to it. */
  R.PAGES = { 'Home page': 'Personalization', 'Screensaver': 'Personalization', 'Hearth OS looks': 'Personalization', 'TV Cleanup': 'TV, inputs & remote' };
  var WAS = { 'Home screen': 'Personalization', 'TV inputs': 'TV, inputs & remote', 'Profiles': 'Accounts', 'Hearth Link': 'Your devices', 'Picture and sound': 'System', 'Remote and controllers': 'TV, inputs & remote', 'Set up again': 'Help & logs', 'About': 'Updates' };
  /** {sec, page} for a section's name, a page in one, or a page's name from before; null when there's none. */
  R.place = function (name) {
    if (R.SECTIONS.some(function (s) { return s.id === name; })) return { sec: name, page: '' };
    if (R.PAGES[name]) return { sec: R.PAGES[name], page: name };
    return WAS[name] ? { sec: WAS[name], page: '' } : null;
  };
  R.slug = function (t) { return String(t).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, ''); };
  R.ACCENTS = [['Pink', '#ff2e88'], ['Orange', '#ff8a2e'], ['Gold', '#ffd34a'], ['Green', '#4ae06a'], ['Cyan', '#23d3ee'], ['Purple', '#9a7bf0']];
  /** The accent that's lit: the one picked, or the look's own (Arcade's pink, Glass's and Solid's orange). */
  R.litAccent = function (look, accent) { return accent ? accent.toLowerCase() : look === 'arcade' ? '#ff2e88' : look === 'own' ? '' : '#ff8a2e'; };
  /** Picking your own look or color while the PC's is shown: what's shown becomes yours, Follow goes off, then your pick. */
  R.ownPick = function (s, shown, following, patch) {
    var o = {}, k;
    if (following) { o.hearthLook = shown.look; o.mode = shown.mode; o.accent = shown.accent; o.followPc = false; }
    for (k in patch) o[k] = patch[k];
    return o;
  };
  return R;
});
