// The rules behind search, quick settings and Settings (assets/tv/rules.js). Run by android-tv.yml: node --test.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const R = require('../app/src/main/assets/tv/rules.js');
const TV = path.join(__dirname, '../app/src/main/assets/tv');

test('search puts the best first', () => {
  const rank = (l, w, more) => R.rank(l, w, (x) => x, more);
  assert.deepEqual(rank(['Google Maps', 'Maps', 'Spotify', 'My maps', 'Bitmaps'], 'ma'), ['Maps', 'Google Maps', 'My maps', 'Bitmaps']);
  assert.deepEqual(rank(['a'], '  '), []);
  assert.deepEqual(rank(['Look', 'Clock'], 'theme', (x) => (x === 'Look' ? 'theme colors' : '')), ['Look']);
  assert.deepEqual(rank(['Élan'], 'él'), ['Élan']);
});

test('night light: off, on, or from 9 PM to 6 AM', () => {
  const auto = { mode: 'auto', from: 21, to: 6 };
  assert.deepEqual([20, 21, 23, 0, 5, 6].map((h) => R.nightOn(auto, h)), [false, true, true, true, true, false]);
  assert.equal(R.nightWords(auto, 19), 'From 9 PM'); assert.equal(R.nightWords(auto, 23), 'Until 6 AM');
  assert.equal(R.nightWords({ mode: 'off' }, 23), 'Off'); assert.equal(R.nightOn(undefined, 23), false);
  assert.deepEqual(['off', 'on', 'auto'].map(R.nightNext), ['on', 'auto', 'off']);
});

test('the tiles say what is so, never a guess', () => {
  assert.deepEqual(R.netWords({ way: 'wifi', works: true, name: 'Home 5G' }), { on: true, sub: 'Home 5G' });
  assert.equal(R.netWords({ way: 'wifi', works: true, name: '', ghz: '5 GHz' }).sub, 'Connected, 5 GHz');
  assert.deepEqual(R.netWords({ way: 'wifi', works: false, name: 'Home 5G' }), { on: false, sub: 'No internet' });
  assert.equal(R.netWords(null).sub, 'Can\'t tell');
  const peers = [{ online: true, kind: 'desktop', relation: 'mine' }, { online: true, kind: 'truck', relation: 'mine' }, { online: true, friend: true }, { online: true, relation: 'family' }, { online: false, kind: 'handheld', relation: 'mine' }];
  assert.equal(R.linkWords(peers).sub, '1 PC on'); assert.equal(R.linkWords([]).sub, 'Pair a PC'); assert.equal(R.linkWords(null).sub, 'Starting…');
  assert.deepEqual(R.roomWords({ pc: 'x', room: null }), { on: false, sub: 'None on your PC' });
  assert.equal(R.roomWords({ room: { here: true } }).sub, 'Here now'); assert.equal(R.roomWords({ error: 'Your PC is off or asleep' }).sub, 'Your PC is off');
});

test('a notification put away comes back only when it changes', () => {
  const n = (stamp) => [{ key: 'update', stamp }];
  const hidden = R.hide({}, n('1.5'));
  assert.equal(R.showing(n('1.5'), hidden).length, 0); assert.equal(R.showing(n('1.6'), hidden).length, 1);
  let h = {}; for (let i = 0; i < 60; i++) h = R.hide(h, [{ key: 'k' + i, stamp: 's' }]);
  assert.equal(Object.keys(h).length, 40); assert.ok(h.k59 && !h.k0);
});

test('updates install by themselves only when you said so and nothing is going on', () => {
  const ok = { auto: true, newer: true, url: 'x', adb: true, playing: false, screen: 'home', layer: false };
  assert.equal(R.mayInstall(ok), true);
  for (const bad of [{ auto: false }, { newer: false }, { adb: false }, { playing: true }, { screen: 'player' }, { layer: true }]) assert.equal(R.mayInstall(Object.assign({}, ok, bad)), false, JSON.stringify(bad));
});

test('your own pick while the PC\'s look shows: yours wins and Follow goes off', () => {
  const shown = { look: 'glass', mode: 'dark', accent: '#23d3ee' };
  assert.deepEqual(R.ownPick({}, shown, true, { accent: '#ffd34a' }), { hearthLook: 'glass', mode: 'dark', accent: '#ffd34a', followPc: false });
  assert.deepEqual(R.ownPick({}, shown, false, { hearthLook: 'solid' }), { hearthLook: 'solid' });
  assert.equal(R.litAccent('arcade', ''), '#ff2e88'); assert.equal(R.litAccent('glass', ''), '#ff8a2e'); assert.equal(R.litAccent('own', ''), '');
});

test('the PC\'s sections in the PC\'s order, Hearth\'s own under Hearth, and every old page still opens', () => {
  assert.deepEqual(R.SECTIONS.filter((s) => !s.hearth).map((s) => s.id), ['System', 'Bluetooth & devices', 'Network & internet', 'Personalization', 'Apps', 'Accounts', 'Accessibility', 'Updates']);
  assert.deepEqual(R.SECTIONS.filter((s) => s.hearth).map((s) => s.id), ['TV, inputs & remote', 'My Media', 'Theater', 'Your devices', 'Help & logs']);
  for (const was of ['Home screen', 'TV Cleanup', 'TV inputs', 'Profiles', 'My Media', 'Hearth Link', 'Screensaver', 'Picture and sound', 'Remote and controllers', 'Set up again', 'About']) assert.ok(R.place(was), was);
  assert.equal(R.place('nonsense'), null);
});

test('every setting saved before is still changed somewhere in Settings', () => {
  const src = fs.readFileSync(path.join(TV, 'settings.js'), 'utf8');
  for (const k of ['home.hero', 'home.rotate', 'home.rowApps', 'home.rowKeep', 'home.rowNew', 'home.rowTheater', 'inputs.names', 'inputs.hidden', 'inputs.button', 'inputs.autoSwitch', 'inputs.backHome', 'inputs.startOn', 'profiles', 'pin', 'pinOn',
    'media.app', 'media.libraries', 'media.quality', 'media.autoQuality', 'media.subs', 'media.tailscale', 'media.wake', 'link.sendTo', 'saver.after', 'saver.pictures', 'saver.clock', 'player.frame', 'player.hdr', 'player.night', 'player.dialog', 'player.out',
    'pointer.startOn', 'pointer.speed', 'pointer.size', 'updates.auto', 'cleanup.watch', 'wallpaper']) assert.ok(src.includes(`'${k}'`), k);
  for (const k of ['sub: x.id', 'look: x.id', 'mode: v', 'accent: x.id']) assert.ok(src.includes(k), k);
});

// Dec 24, 2026: these were switches that nothing read.
test('switches that did nothing before do something now', () => {
  const lib = fs.readFileSync(path.join(TV, 'library.js'), 'utf8');
  assert.ok(lib.includes('T.settings.media.libraries')); assert.ok(lib.includes('T.settings.media.autoQuality'));
  assert.ok(fs.readFileSync(path.join(TV, 'quick.js'), 'utf8').includes('T.settings.updates.auto'));
  assert.ok(fs.readFileSync(path.join(__dirname, '../app/src/main/java/dev/hearthos/tv/SendToTv.kt'), 'utf8').includes('optBoolean("sendTo", true)'));
});
