// Unit tests for Hearth's looks on the TV (assets/tv/looks.js) and Home's small rules. Run by android-tv.yml: node --test.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const TV = path.join(__dirname, '../app/src/main/assets/tv');
const L = require(path.join(TV, 'looks.js'));

// How the settings are saved: only the keys in the patch change, null takes one away (SettingsStore.merge).
const merge = (raw, patch) => { const o = { ...raw }; for (const k in patch) if (patch[k] === null) delete o[k]; else o[k] = patch[k]; return o; };
const had = { setupDone: true, look: 'gaming', sub: 'inferno', mode: 'light', accent: '#4ae06a', wallpaper: 'builtin:slate-dusk', pins: { p1: [1] }, homeApps: ['a'], pin: '1234' };

test('Arcade comes up once and keeps everything the TV had', () => {
  const now = merge(had, L.moveToHearth(had));
  assert.equal(L.effective(now, null).look, 'arcade');
  assert.equal(L.effective(now, null).mode, 'dark');
  for (const k of ['look', 'sub', 'pins', 'homeApps', 'pin']) assert.deepEqual(now[k], had[k], k);
  assert.equal(L.moveToHearth(now), null, 'never a second time');
});

test('one press puts the look back exactly, and Hearth never comes up by itself again', () => {
  const now = merge(had, L.moveToHearth(had)), back = merge(now, L.backToBefore(now));
  for (const k of Object.keys(had)) assert.deepEqual(back[k], had[k], k);
  assert.equal(L.effective(back, { look: 'glass' }).look, 'own', 'Follow my PC is off after going back');
  assert.equal(L.moveToHearth(back), null);
  assert.equal(L.backToBefore(back), null, 'nothing kept any more');
});

test('a new TV starts on Arcade with nothing to go back to', () => {
  const now = merge({}, L.moveToHearth({}));
  assert.equal(now.hearthLook, 'arcade'); assert.equal(now.styleBefore, undefined); assert.equal(L.backToBefore(now), null);
});

test('a look picked by hand stays; an unknown one is Arcade', () => {
  for (const k of ['arcade', 'glass', 'solid', 'own']) assert.equal(L.effective({ hearthLook: k }, null).look, k);
  assert.equal(L.effective({ hearthLook: 'neon2' }, null).look, 'arcade');
});

test('Follow my PC wears the PC\'s look and colors; off, or never read, the TV\'s own', () => {
  const pc = { look: 'glass', dark: false, accent: '#23d3ee' }, s = { hearthLook: 'solid', accent: '#ff8a2e', mode: 'dark' };
  assert.deepEqual(L.effective(s, pc), { look: 'glass', mode: 'light', accent: '#23d3ee', wallpaper: 'pc' }, 'its wallpaper too, until one is picked here');
  assert.equal(L.effective({ ...s, wallpaper: 'look' }, pc).wallpaper, 'look');
  assert.equal(L.effective({ ...s, followPc: false }, pc).wallpaper, '');
  assert.equal(L.effective({ ...s, followPc: false }, pc).look, 'solid');
  assert.equal(L.effective(s, null).accent, '#ff8a2e');
  assert.equal(L.effective(s, { look: null, dark: true, accent: '#23d3ee' }).look, 'solid', 'a look the TV doesn\'t have: its colors only');
});

test('every look has every color, in dark and in light, and words you can read', () => {
  const lum = (h) => [1, 3, 5].map((i) => parseInt(h.substr(i, 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)).reduce((n, c, i) => n + c * [0.2126, 0.7152, 0.0722][i], 0);
  const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const keys = Object.keys(L.LOOKS.arcade.dark).sort();
  for (const k of ['arcade', 'glass', 'solid']) for (const m of ['dark', 'light']) {
    const v = L.LOOKS[k][m]; assert.deepEqual(Object.keys(v).sort(), keys, k + ' ' + m);
    for (const c of ['--text', '--muted', '--focus']) if (v[c][0] === '#') assert.ok(contrast(v[c], v['--bg']) >= 4.5, k + ' ' + m + ' ' + c);
    assert.ok(contrast(v['--ink'], v['--acc']) >= 4.5, k + ' ' + m + ' words on the accent');
  }
  for (const a of ['#ff2e88', '#ff8a2e', '#ffd34a', '#4ae06a', '#23d3ee', '#9a7bf0', '#1a1a80']) assert.ok(contrast(L.vars('arcade', 'dark', a)['--ink'], a) >= 4.5, a);
});

test('the page only uses colors an older TV knows, and its fonts and pictures are in the app', () => {
  const css = fs.readFileSync(path.join(TV, 'tv.css'), 'utf8');
  assert.ok(!/color-mix/.test(css));
  for (const m of css.matchAll(/url\((?!data:)["']?([^)"']+)/g)) assert.ok(fs.existsSync(path.join(TV, m[1])), m[1]);
  assert.ok(fs.readFileSync(path.join(TV, 'fonts/OFL.txt'), 'utf8').includes('SIL Open Font License'));
});

// Home's rules, on a page with nothing round it.
const T = { esc: String, screens: {}, settings: { home: {}, followPcId: '' }, data: {}, screen(n, d) { this.screens[n] = d; }, mins: (m) => Math.round(m) + ' min', kids: () => false, currentProfile: () => ({ id: 'p1', name: 'Chris' }), json: () => [], n: () => null, N: { streamPc() {} } };
global.window = { hearthTV: T };
require(path.join(TV, 'home.js'));
const H = T.Home;

test('a printer\'s time left is seconds, and only a running print shows its percent', () => {
  assert.deepEqual(H.printerRow('Adventurer 5M', { ok: true, state: 'printing', file: 'Lantern.gcode', progress: 62.4, left: 2280 }), { title: 'Lantern, 62 % printed', sub: '38 min left', pct: 62, printing: true, on: 'Adventurer 5M' });
  assert.deepEqual(H.printerRow('Adventurer 5M', { ok: true, state: 'idle', stateText: 'Ready', progress: null }), { title: 'Adventurer 5M', sub: 'Ready', pct: 0, printing: false });
  assert.equal(H.printerRow('Adventurer 5M', { ok: false, error: 'off' }), null, 'a printer that doesn\'t answer isn\'t shown');
});

test('the devices are the real ones, on only when they are (last seen is milliseconds)', () => {
  H.dev.printers = []; H.dev.peers = [
    { id: 'f', name: 'Friend', kind: 'desktop', online: true, friend: true }, { id: 't', name: 'TV2', kind: 'tv', online: true },
    { id: 'k', name: 'Truck', kind: 'truck', online: false, lastSeen: Date.now() - 2 * 3600e3 }, { id: 'a', name: 'ROG Ally', kind: 'handheld', online: false, lastSeen: Date.now() - 300e3 }, { id: 'p', name: 'chris-hearth', kind: 'desktop', online: true }];
  const d = H.devices();
  assert.deepEqual(d.map((x) => x.name), ['chris-hearth', 'ROG Ally', 'Your truck']);
  assert.equal(d[0].sub, 'On, ready to play on this TV'); assert.equal(d[1].sub, 'Off or asleep, last on 5 min ago'); assert.equal(d[2].sub, 'Parked or off, last on 2 h ago');
  H.dev.peers = null; assert.deepEqual(H.devices(), []);
});

test('the weather\'s place is found in the PC\'s own files', () => {
  assert.deepEqual(H.findPlace({ list: [{ type: 'clock' }, { type: 'weather', cfg: { place: { name: 'Austin', lat: 30.27, lon: -97.74 } } }] }), { lat: 30.27, lon: -97.74 });
  assert.deepEqual(H.findPlace({ nightPlace: 'Austin', nightLat: 30.27, nightLon: -97.74 }), { lat: 30.27, lon: -97.74 });
  assert.equal(H.findPlace({ nightPlace: '', nightLat: 0, nightLon: 0 }), null);
  assert.equal(H.weatherWord(0), 'clear'); assert.equal(H.weatherWord(61), 'rain'); assert.equal(H.weatherWord(95), 'storms');
});
