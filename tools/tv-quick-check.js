// Hearth TV's search, quick settings and Settings (docs/mockups/hearth-tv-match-hearth, TV*2 and TV*3) in a 1920×1080
// browser with a pretend TV, moved through with the remote's keys only (arrows, OK, Back), in Arcade, Glass and Solid.
// Pictures go to tools/tv-shots/match-*. Fails on a page error, a setting that got lost, a control the remote can't reach,
// one that does nothing, or words that are cut off. Run by .github/workflows/android-tv.yml (page job).
const { chromium } = require('playwright');
const http = require('http');
const fs = require('fs');
const path = require('path');
const ROOT = path.resolve(__dirname, '..'), ASSETS = path.join(ROOT, 'hosts/android-tv/app/src/main/assets'), OUT = path.join(__dirname, 'tv-shots');
fs.mkdirSync(OUT, { recursive: true });
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.jpg': 'image/jpeg', '.png': 'image/png', '.woff2': 'font/woff2' };
const inside = (dir, p) => { const f = path.resolve(dir, p); return f.startsWith(dir + path.sep) ? f : null; };
function fileFor(url) {
  const p = decodeURIComponent(url.split('?')[0]);
  if (p === '/assets/tv/theme/palettes.json') return path.join(ROOT, 'hosts/linux/desktop/theme/palettes.json');
  if (p.startsWith('/assets/tv/theme/wallpapers/')) return inside(path.join(ROOT, 'hosts/linux/desktop/shell/images/wallpapers'), p.slice(28));
  if (p.startsWith('/assets/tv/theme/backgrounds/')) return inside(path.join(ROOT, 'os/branding/wallpapers'), p.slice(29));
  if (p === '/pc/wallpaper.jpg') return path.join(ROOT, 'os/branding/wallpapers/hearth-peaks.jpg');
  if (p === '/pc/printer.jpg') return path.join(ROOT, 'os/branding/wallpapers/hearth-lanterns.jpg');
  return p.startsWith('/assets/') ? inside(ASSETS, p.slice(8)) : null;
}
const server = http.createServer((q, r) => { const f = fileFor(q.url); if (!f || !fs.existsSync(f)) { r.writeHead(404); return r.end(); } r.writeHead(200, { 'Content-Type': TYPES[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(r); });

// Every row Settings had on Dec 24, 2026, before the PC's sections; the ones with new words say so.
const HAD = ['Look', 'Hearth OS look', 'Sub-theme', 'Dark or light', 'Accent', 'More accents', 'Wallpaper', 'Featured banner', 'Featured banner changes every', 'Your apps row', 'Keep watching row', 'Recently added on your PC', 'Theater row',
  'Ads and sponsored rows', 'Screen tracking (ACR)', 'TCL Channel and extras', 'Google TV home screen', 'Voice search on the remote', 'System updates', 'Watch for things turning back on',
  'HDMI 1', 'HDMI 2', 'AV', 'Hide HDMI 1 from the input list', 'Live TV (antenna)', 'Inputs button on Home', 'Switch by itself when a device turns on', 'Come back to Hearth TV when that device turns off', 'When the TV turns on, start on',
  'Chris', 'Add a profile', 'Kids profile', 'PIN for Settings', 'chris-hearth', 'Library app on the PC', 'Shows', 'Movies', 'Music', 'Quality', 'Lower quality when Wi-Fi is weak', 'Subtitles by default', 'Turn on Tailscale when Hearth TV starts', 'Wake the PC when needed', 'Sign out',
  'Name', 'Allow "Send to TV"', 'ROG Ally', 'Pair a device', 'Friends can send to this TV', 'Start after', 'Pictures', 'Show the clock', 'Preview the screensaver', 'Use it as the TV\'s own screensaver',
  'Match the video\'s frame rate', 'HDR', 'Night mode', 'Clearer voices', 'Sound comes out of', 'TCL picture and sound settings', 'Xbox Wireless Controller', 'Add a controller', 'Button guide', 'Turn on with the TV',
  'Start websites in pointer mode', 'Pointer speed', 'Pointer size', 'Set up again', 'Version', 'Check for updates', 'Install updates by themselves', 'Model', 'Android TV OS build', 'Shows\', movies\' and music pictures', 'Looks and wallpapers'];

function pretend(opt) {
  const S = Object.assign({ setupDone: true, hearthMoved: true, hearthLook: 'arcade', followPc: true, profiles: [{ id: 'p1', name: 'Chris', color: '#5b3a5e', kids: false }] }, opt.settings);
  const ST = { media: { shared: { app: 'jellyfin', server: 'http://jf.test', token: 't', userId: 'u', name: 'chris-hearth', user: 'chris' } }, profile: 'p1' };
  const calls = window.__calls = [], later = (id, v) => setTimeout(() => window.hearthTV.done(id, v), 10);
  let vol = { level: 58, max: 100, muted: false, fixed: !!opt.fixed }, sleep = 0, sent = [{ key: 'sent1', from: 'chris-hearth', title: 'Holiday 2026.mp4', held: true }], here = true, access = !opt.noAccess, play = !opt.noAccess;
  const bare = opt.noAccess, follow = opt.follow === undefined ? { look: { pc: 'chris-hearth', look: S.hearthLook, dark: true, accent: '', wallpaper: '' }, picture: '', problem: '' } : opt.follow;
  const peers = bare ? [] : [{ id: 'a', name: 'chris-hearth', online: true, lan: true, kind: 'desktop', relation: 'mine' }, { id: 'l', name: 'Laptop', online: true, lan: true, kind: 'laptop', relation: 'mine' }, { id: 's', name: 'Hearth Server', online: true, lan: true, kind: 'desktop', relation: 'mine' }, { id: 'b', name: 'ROG Ally', online: false, lastSeen: Date.now() - 36e5, kind: 'handheld', relation: 'mine' }];
  const N = {
    settings: () => JSON.stringify(S), settingsMerge: (p) => { const o = JSON.parse(p); Object.keys(o).forEach((k) => { if (o[k] === null) delete S[k]; else S[k] = o[k]; }); return JSON.stringify(S); }, settingsEvent: () => '', state: () => JSON.stringify(ST), stateMerge: (p) => { Object.assign(ST, JSON.parse(p)); return JSON.stringify(ST); },
    apps: () => JSON.stringify([['com.netflix.ninja', 'Netflix'], ['com.google.android.youtube.tv', 'YouTube'], ['com.spotify.tv.android', 'Spotify'], ['org.winter', 'Winter Radio']].map(([pkg, label]) => ({ pkg, label, version: '1' }))), appOpen: () => true, appSearch: () => true,
    inputs: () => JSON.stringify([{ id: 'h1', label: 'HDMI 1', kind: 'hdmi', state: 'signal' }, { id: 'h2', label: 'HDMI 2', kind: 'hdmi', state: 'none' }, { id: 'tv', label: 'Antenna', kind: 'tuner', state: 'signal' }, { id: 'av', label: 'AV', kind: 'av', state: 'none' }]), inputSwitch: () => true, liveTv: () => true,
    cleanupStatus: () => JSON.stringify({ ads: { on: false, present: true, packages: [] }, acr: { on: false, present: true, packages: [] }, tcl: { on: false, present: true, packages: [] }, home: { on: false, present: true, packages: [] }, voice: { on: true, present: true, packages: [] }, updates: { on: true, present: false, packages: [] } }),
    cleanupSet: (id) => later(id, { ok: true }), cleanupCheck: (id) => later(id, { fixed: [], adb: true }), adbReachable: (id) => later(id, true), tvSetting: (id) => later(id, { ok: true, adb: true }), tvSettingGet: () => '1', openSystem: (w) => true,
    controllers: () => JSON.stringify(bare ? [] : [{ name: 'Xbox Wireless Controller', pad: true, external: true }]), theater: () => JSON.stringify([{ id: 't', title: 'Winter storm chase', site: 'youtube.com', url: 'https://example.com', pct: 0 }]), theaterSave: () => {}, openViewer: () => {}, addPage: () => '{"ok":false}', voice: () => true,
    link: (id, cmd) => later(id, cmd === 'status' ? { ok: true, data: { me: { name: 'Living room TV' }, peers, nearby: [] } } : { ok: true, data: {} }), linkAvailable: () => true, streamPc: () => {}, wake: () => true, findJellyfin: (id) => later(id, []), learnMac: (id) => later(id, ''), frameRate: () => {}, tailscaleInstalled: () => true, tailscaleConnect: () => {},
    version: () => '1.4', device: () => JSON.stringify({ model: 'Smart TV Pro', maker: 'TCL', build: 'STT1.230815', android: '12' }), updateCheck: (id) => later(id, bare ? { newer: false, latest: '1.4' } : { newer: true, latest: '1.5', url: 'https://example.com/a.apk' }), updateInstall: (id) => later(id, { ok: true }), keepOn: () => {}, log: () => {}, logs: () => '2026-12-24 07:06:00 Hearth TV 1.4 started\n2026-12-24 07:06:02 link: ready',
    net: () => JSON.stringify(opt.offline ? { way: 'none', works: false, name: '', ghz: '' } : { way: 'wifi', works: true, name: '', ghz: '5 GHz' }), wifiName: (id) => later(id, opt.offline ? '' : 'Home 5G'), bluetoothOn: () => true,
    volume: () => JSON.stringify(vol), volumeSet: (l) => { vol.level = l; return JSON.stringify(vol); }, brightness: () => JSON.stringify({ can: !!opt.bright, level: 80 }), brightnessSet: () => {}, sleepLeft: () => sleep, sleepSet: (m) => (sleep = m), sleepCan: (id) => later(id, true),
    noticeAccess: () => access, noticeAllow: (id) => { access = true; later(id, { ok: true }); }, notices: () => JSON.stringify(access && !opt.noAccess ? [{ key: 'n1', app: 'Netflix', title: 'A new season is here', text: 'Kitchen Table, season 3', clearable: true, opens: true }] : []), noticeOpen: () => true, noticeClear: () => {},
    playing: () => play ? JSON.stringify({ title: 'Constellation', by: 'Hearth', app: 'Music', playing: true }) : '', playingPress: () => true, sentList: () => JSON.stringify(bare ? [] : sent), sentPlay: () => { sent = []; return true; }, sentClear: () => { sent = []; },
    pcLook: () => JSON.stringify(Object.assign({ pcs: peers }, follow)), pcLookAgain: (id) => later(id, {}), pcPrinters: (id) => later(id, bare ? [] : [{ id: 'p', name: 'Adventurer 5M', printing: true, file: 'Lantern.gcode', percent: 62, title: 'Lantern, 62 % printed', about: '38 min left on the Adventurer 5M' }]),
    pcPrinterWatch: (id) => later(id, { printer: { id: 'p', name: 'Adventurer 5M', printing: true, percent: 63, title: 'Lantern, 63 % printed', about: '37 min left on the Adventurer 5M' }, picture: '/pc/printer.jpg?v=1' }),
    pcRoom: (id) => later(id, bare ? { error: 'No PC is paired with this TV yet' } : { pc: 'chris-hearth', room: { name: 'Couch', here } }), pcRoomWalk: (id) => { here = !here; later(id, { pc: 'chris-hearth', room: { name: 'Couch', here } }); }, pcGames: (id) => later(id, bare ? [] : [{ id: 'steam:1', title: 'Winter Keep', store: 'steam', pc: 'a', pcName: 'chris-hearth' }]), pcGameStart: (id) => later(id, { ok: true }), homeButtonOn: () => true, textZoom: () => {}
  };
  window.HearthTVNative = {}; Object.keys(N).forEach((k) => { window.HearthTVNative[k] = (...a) => { calls.push([k].concat(a)); return N[k](...a); }; });
}

(async () => {
  await new Promise((r) => server.listen(0, r));
  const base = `http://127.0.0.1:${server.address().port}`, errors = [], browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : {});
  const item = (Id, Type, Name, x) => Object.assign({ Id, Type, Name, ProductionYear: 2025, RunTimeTicks: 50 * 6e8, BackdropImageTags: [], ImageTags: {}, UserData: {} }, x);
  const lib = [item('w1', 'Series', 'Winter Harbor', { UserData: { UnplayedItemCount: 3 } }), item('w2', 'Playlist', 'Winter Drive', { ChildCount: 38 }), item('w3', 'Movie', 'Copper Hill')];
  async function tv(opt) {
    const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
    page.on('pageerror', (e) => errors.push(e.message)); page.on('console', (m) => { if (m.type() === 'error' && !/Failed to load|ERR_|net::/.test(m.text())) errors.push(m.text()); });
    await page.clock.setFixedTime(new Date('2026-12-24T19:06:00'));
    await page.route(/open-meteo/, (r) => r.abort());
    await page.route('http://jf.test/**', (r) => {
      const u = new URL(r.request().url()), q = (u.searchParams.get('searchTerm') || '').toLowerCase(), json = (o) => r.fulfill({ status: 200, contentType: 'application/json', headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Headers': '*' }, body: JSON.stringify(o) });
      if (r.request().method() === 'OPTIONS') return json({});
      if (u.pathname === '/Shows/NextUp') return json({ Items: [item('e4', 'Episode', 'Ice Road', { IndexNumber: 4, ParentIndexNumber: 2, SeriesId: 'w1', SeriesName: 'Winter Harbor' })] });
      if (u.pathname.endsWith('/Items')) return json({ Items: q ? lib.filter((x) => x.Name.toLowerCase().includes(q)) : lib });
      return json(u.pathname.endsWith('/Latest') ? [] : { Items: [] });
    });
    await page.addInitScript(pretend, opt || {});
    await page.goto(base + '/assets/tv/index.html'); await page.waitForFunction(() => window.hearthTV && hearthTV.palettes && hearthTV.cur === 'home'); await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(300);
    return page;
  }
  const say = (ok, what) => { if (!ok) errors.push(what); };
  const key = (p) => p.evaluate('hearthTV.focusKey()');
  const press = async (p, ...ks) => { for (const k of ks) { await p.keyboard.press(k); await p.waitForTimeout(40); } };
  const shot = async (p, n) => { await p.waitForTimeout(450); await p.screenshot({ path: path.join(OUT, `match-${n}.jpg`), type: 'jpeg', quality: 88 }); };
  /** Every focusable thing on the page that arrows can get to from here. */
  const reach = (p) => p.evaluate(async () => {
    const T = hearthTV, seen = {}, q = [T.focusKey()]; seen[q[0]] = 1;
    while (q.length) { const k = q.shift(); for (const d of ['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft']) { T.focus(k); if (/^q(vol|sun)$/.test(k) && /Left|Right/.test(d)) continue; document.dispatchEvent(new KeyboardEvent('keydown', { key: d, bubbles: true })); const n = T.focusKey(); if (!seen[n]) { seen[n] = 1; q.push(n); } } }
    return [...document.querySelectorAll('#app [data-f]')].map((e) => e.getAttribute('data-key')).filter((k) => !seen[k]);
  });
  /** Words wider or taller than what holds them (an ellipsis is only fine where the class says so), and panels past the screen. */
  const cut = (p) => p.evaluate(() => [...document.querySelectorAll('#app .hpanel, #app .hrow, #app .qtile, #app .btn, #app .hdrop, #app .hsec')].filter((e) => { const r = e.getBoundingClientRect(); return r.right > 1921 || r.left < -1 || (!e.matches('.hpanel') && e.scrollWidth > e.clientWidth + 2); }).map((e) => (e.getAttribute('data-key') || e.className) + ' ' + e.textContent.slice(0, 40)));

  for (const look of ['arcade', 'glass', 'solid']) {
    const p = await tv({ settings: { hearthLook: look } });
    // The bar's Search, then type with the remote's keyboard
    await p.evaluate("hearthTV.focus('bar-search')"); await press(p, 'Enter'); await p.waitForTimeout(300);
    say(await key(p) === 'ka', look + ': search opens with the first letter ready, not ' + await key(p));
    if (look === 'arcade') { await shot(p, 'search-empty-arcade'); say(!(await reach(p)).length, 'search, typing: the remote can\'t reach ' + await reach(p)); await p.evaluate("hearthTV.focus('ka')"); }
    for (const c of 'winter') { await p.evaluate((k) => hearthTV.focus('k' + k), c); await press(p, 'Enter'); }
    await p.waitForTimeout(700); await shot(p, 'search-typing-' + look);
    await p.evaluate("hearthTV.focus('kDone')"); await press(p, 'Enter'); await p.waitForTimeout(300);
    say(await key(p) === 'r0', 'Done goes to the best match, not ' + await key(p));
    const words = await p.evaluate("document.querySelector('.sres').innerText");
    for (const w of ['Best match', 'Winter Harbor', 'Series, on your PC, season 2 episode 4 next', 'Everywhere else', 'Winter Drive', 'Playlist, 38 songs, My Media', 'Winter Keep', 'Game, installed on chris-hearth', 'Winter storm chase', 'Winter Radio', 'in another app']) say(words.includes(w), 'search: no "' + w + '"');
    await press(p, 'ArrowRight'); await p.evaluate("hearthTV.focus('qwifi')"); await shot(p, 'search-' + look);
    const tiles = await p.evaluate("document.querySelector('.qtiles').innerText.replace(/\\n+/g, ' | ')");
    for (const w of ['Wi-Fi | Home 5G', 'Bluetooth | Xbox', 'Hearth Link | 3 PCs on', 'Night light | Off', 'Quiet | Off', 'Couch room | Here now', 'Sleep timer | Off', 'Dark | On']) say(tiles.includes(w), 'tiles: no "' + w + '" in ' + tiles);
    say(!(await cut(p)).length, look + ' search: cut off: ' + (await cut(p)).join(' ; '));
    say(!(await reach(p)).length, look + ' search: the remote can\'t reach ' + await reach(p));
    await p.evaluate("hearthTV.focus('qclear')"); await shot(p, 'notifications-' + look);

    if (look === 'arcade') {
      const note = await p.evaluate("document.querySelector('.qin').innerText");
      for (const w of ['Hearth TV update', '1.5 is ready', 'Holiday 2026.mp4', 'waiting while Quiet is on', 'Lantern, 62 % printed', 'A new season is here', 'Constellation', 'Brightness is in the TV\'s picture settings']) say(note.includes(w), 'quick settings: no "' + w + '"');
      // tiles do what they say
      await p.evaluate("hearthTV.focus('qnight')"); await press(p, 'Enter'); say(await p.evaluate("getComputedStyle(document.getElementById('night')).display") === 'block', 'night light: nothing on the screen');
      await press(p, 'Enter'); say((await p.evaluate("document.querySelector('[data-key=qnight]').innerText")).includes('From 9 PM'), 'night light: no "From 9 PM" at 7 PM'); await press(p, 'Enter');
      await p.evaluate("hearthTV.focus('qquiet')"); await press(p, 'Enter'); say(await p.evaluate('hearthTV.raw.quiet === true'), 'Quiet isn\'t saved'); await press(p, 'Enter');
      await p.evaluate("hearthTV.focus('qroom')"); await press(p, 'Enter'); await p.waitForTimeout(100); say((await p.evaluate("document.querySelector('[data-key=qroom]').innerText")).includes('Walk in'), 'Couch room: still here after leaving');
      await p.evaluate("hearthTV.focus('qsleep')"); await press(p, 'Enter'); await shot(p, 'sleep-timer'); await press(p, 'ArrowRight', 'Enter'); say(/15 min left/.test(await p.evaluate("document.querySelector('[data-key=qsleep]').innerText")), 'sleep timer: not 15 minutes');
      await p.evaluate("hearthTV.focus('qvol')"); await press(p, 'ArrowRight'); say(await p.evaluate("JSON.parse(HearthTVNative.volume()).level") === 63, 'volume: ▶ didn\'t raise it'); say(await key(p) === 'qvol', 'volume: ▶ left the slider');
      await press(p, 'Enter'); say(await p.evaluate("JSON.parse(HearthTVNative.volume()).level") === 0, 'volume: OK didn\'t mute'); await press(p, 'Enter');
      await p.evaluate("hearthTV.focus('qn2')"); await press(p, 'Enter'); await p.waitForTimeout(200); await shot(p, 'watch-print'); await press(p, 'Escape');
      await p.evaluate("hearthTV.focus('ql0')"); await press(p, 'Enter'); say(!(await p.evaluate("document.querySelector('.qin').innerText")).includes('1.5 is ready'), 'Later left the update there');
      await p.evaluate("hearthTV.focus('qclear')"); await press(p, 'Enter'); say((await p.evaluate("document.querySelector('.qin').innerText")).includes('Nothing new'), 'Clear all left something');
      // a setting found by search opens on its own row
      await p.evaluate("hearthTV.focus('sbox')"); await press(p, 'Enter'); await p.evaluate("hearthTV.focus('kClear')"); await press(p, 'Enter'); await p.keyboard.type('pointer size'); await p.waitForTimeout(100); await p.evaluate("hearthTV.focus('kDone')"); await press(p, 'Enter', 'Enter'); await p.waitForTimeout(100);
      say(await p.evaluate("hearthTV.cur + ' ' + hearthTV.focusKey()") === 'settings s-pointer-size', 'search: "pointer size" opened ' + await p.evaluate("hearthTV.cur + ' ' + hearthTV.focusKey()"));
      await press(p, 'Escape');
    }

    // Settings
    await p.evaluate("hearthTV.home(); hearthTV.go('settings', 'Personalization')"); await p.waitForTimeout(150);
    say(await key(p) === 'nPersonalization', 'Settings opens on its section, not ' + await key(p));
    await press(p, 'ArrowRight'); say(await key(p) === 's-follow-my-pc', '▶ goes to the first row, not ' + await key(p)); await shot(p, 'settings-' + look);
    const pw = await p.evaluate("document.querySelector('.setp').innerText");
    for (const w of ['Find a setting', 'System', 'Bluetooth & devices', 'Network & internet', 'Apps', 'Accounts', 'Accessibility', 'Updates', 'Hearth', 'TV, inputs & remote', 'My Media', 'Theater', 'Your devices', 'Help & logs', 'The same as on your PC', 'Look, colors and wallpaper from chris-hearth', 'Arcade', 'Glass', 'Solid', 'On the bar, buttons and every page', 'What\'s on it and in which order', 'For the couch', 'After 10 minutes, your pictures', 'Every Hearth OS look']) say(pw.includes(w), 'Personalization: no "' + w + '"');
    const pages = ['System', 'Bluetooth & devices', 'Network & internet', 'Personalization', 'Apps', 'Accounts', 'Accessibility', 'Updates', 'TV, inputs & remote', 'My Media', 'Theater', 'Your devices', 'Help & logs', 'Home page', 'Screensaver', 'Hearth OS looks', 'TV Cleanup'];
    for (const g of pages) {
      await p.evaluate((x) => { hearthTV.home(); hearthTV.go('settings', x); }, g); await p.waitForTimeout(60);
      const c = await cut(p), r = look === 'arcade' ? await reach(p) : [];
      say(!c.length, `${look} ${g}: cut off: ${c.join(' ; ')}`); say(!r.length, `${g}: the remote can't reach ${r}`);
      if (look !== 'solid') { await p.evaluate("document.querySelector('.setmain').scrollTop = 0; hearthTV.focus(document.querySelector('.setmain [data-f]:not([data-key=setup1])').getAttribute('data-key'))"); await shot(p, `settings-${look}-${g.toLowerCase().replace(/[^a-z]+/g, '-')}`); }
    }
    if (look === 'arcade') {
      const names = await p.evaluate('hearthTV.settingsIndex().map((x) => x.name)');
      say(names.length > 70, 'only ' + names.length + ' settings'); for (const n of HAD) say(names.includes(n), 'a setting got lost: ' + n);
      // the names other pages still use
      for (const [was, now] of [['Home screen', 'Personalization'], ['TV inputs', 'TV, inputs & remote'], ['Profiles', 'Accounts'], ['Hearth Link', 'Your devices'], ['About', 'Updates'], ['TV Cleanup', 'TV Cleanup']]) { await p.evaluate((x) => hearthTV.go('settings', x), was); say(await p.evaluate("document.querySelector('.settop h1').textContent") === now, was + ' opens ' + await p.evaluate("document.querySelector('.settop h1').textContent")); }
      // Back from a page inside a section goes up to its row
      await p.evaluate("hearthTV.home(); hearthTV.go('settings', 'Personalization')"); await p.waitForTimeout(50); await p.evaluate("hearthTV.focus('s-screensaver')"); await press(p, 'Enter');
      say(await key(p) === 's-start-after', 'Screensaver opens on ' + await key(p)); await press(p, 'Escape'); say(await key(p) === 's-screensaver', 'Back goes to ' + await key(p));
      // a drop-down keeps what's picked
      await p.evaluate("hearthTV.focus('s-text-size')"); await press(p, 'Enter'); await shot(p, 'settings-drop-down'); await press(p, 'ArrowDown', 'Enter'); say(await p.evaluate("hearthTV.raw.textSize") === 'l' && await key(p) === 's-text-size', 'Text size: ' + await p.evaluate("hearthTV.raw.textSize") + ', at ' + await key(p));
      say(await p.evaluate("__calls.some((c) => c[0] === 'textZoom' && c[1] === 110)"), 'Text size didn\'t reach Android');
      // your own pick while the PC's look shows: yours wins, Follow goes off and says so
      await p.evaluate("hearthTV.focus('look-glass')"); await press(p, 'Enter');
      say(await p.evaluate("document.documentElement.getAttribute('data-look') === 'glass' && hearthTV.raw.followPc === false"), 'picking Glass: Follow is still on'); say((await p.evaluate("document.querySelector('.setmain').innerText")).includes('Follow my PC is off now, because you picked your own.'), 'it doesn\'t say Follow went off');
      await p.evaluate("hearthTV.focus('ac4')"); await press(p, 'Enter'); say(await p.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--acc').trim()") === '#23d3ee', 'the accent didn\'t change');
      await p.evaluate("hearthTV.focus('s-follow-my-pc')"); await press(p, 'Enter'); say(await p.evaluate("document.documentElement.getAttribute('data-look') === 'arcade' && hearthTV.raw.hearthLook === 'glass'"), 'Follow on: the PC\'s look shows and your own is kept');
      // find a setting
      await p.evaluate("hearthTV.focus('setfind')"); await p.keyboard.type('hdmi'); await shot(p, 'settings-find'); say((await p.evaluate("document.querySelector('.setmain').innerText")).includes('HDMI 1'), 'Find a setting: no HDMI 1');
    }
    await p.close();
  }

  // A PC with its own wallpaper and colors; Extra large text (Android's text zoom, pretended here); a TV with nothing yet.
  const f = await tv({ settings: { hearthLook: 'arcade' }, bright: true, follow: { look: { pc: 'chris-hearth', look: 'glass', dark: true, accent: '#23d3ee', wallpaper: '/home/chris/a.jpg' }, picture: '/pc/wallpaper.jpg?v=1', problem: 'Your PC is off or asleep' } });
  await f.evaluate("hearthTV.go('settings', 'Personalization')"); await shot(f, 'follow-wallpaper');
  say(await f.evaluate("document.documentElement.getAttribute('data-look') === 'glass' && /pc\\/wallpaper/.test(document.getElementById('wall').style.backgroundImage)"), 'Follow my PC: its look or wallpaper isn\'t shown');
  say(/As chris-hearth was last seen. Your PC is off or asleep/.test(await f.evaluate("document.querySelector('.setmain').innerText")), 'Follow my PC doesn\'t say the PC is off');
  await f.evaluate("hearthTV.openQuick('wifi')"); await shot(f, 'quick-brightness'); await f.close();
  const big = await tv({ settings: { textSize: 'l' } });
  await big.evaluate("hearthTV.go('settings', 'Personalization')"); await big.waitForTimeout(100);
  const grow = "document.querySelectorAll('#app *').forEach((e) => { if ([...e.childNodes].some((n) => n.nodeType === 3)) { const s = parseFloat(getComputedStyle(e).fontSize); e.dataset.big = s * 1.1; } }); document.querySelectorAll('[data-big]').forEach((e) => { e.style.fontSize = e.dataset.big + 'px'; })";
  await big.evaluate(grow); await shot(big, 'text-extra-large-settings'); say(!(await cut(big)).length, 'Extra large text, Settings: cut off: ' + (await cut(big)).join(' ; '));
  await big.evaluate("hearthTV.openQuick('wifi')"); await big.waitForTimeout(200); await big.evaluate(grow); await big.screenshot({ path: path.join(OUT, 'match-text-extra-large-quick.jpg'), type: 'jpeg', quality: 88 }); say(!(await cut(big)).length, 'Extra large text, quick settings: cut off: ' + (await cut(big)).join(' ; ')); await big.close();
  const bare = await tv({ noAccess: true, fixed: true, offline: true, follow: { look: null, picture: '', problem: '' } });
  await bare.evaluate("hearthTV.openQuick('')"); await bare.waitForTimeout(200); await shot(bare, 'quick-nothing-yet');
  const none = await bare.evaluate("document.querySelector('.qin').innerText.replace(/\\n+/g, ' | ')");
  for (const w of ['Wi-Fi | Not connected', 'Hearth Link | Pair a PC', 'Couch room | Pair a PC', 'What\'s plugged in sets the volume', 'Nothing playing', 'Nothing new', 'Other apps on this TV', 'Allow']) say(none.includes(w), 'nothing yet: no "' + w + '" in ' + none);
  await bare.evaluate("hearthTV.focus('qallow')"); await press(bare, 'Enter'); await bare.waitForTimeout(100); say(await bare.evaluate("__calls.some((c) => c[0] === 'noticeAllow') && !document.querySelector('[data-key=qallow]')"), 'Allow did nothing');
  await bare.close();
  // A kids profile: no settings, not even through search
  const kid = await tv({ settings: { profiles: [{ id: 'p0', name: 'Chris', kids: false }, { id: 'p1', name: 'Sam', kids: true }] } });
  await kid.evaluate("hearthTV.go('search')"); await kid.keyboard.type('pin'); await kid.waitForTimeout(100); say(!/PIN for Settings/.test(await kid.evaluate("document.querySelector('.sres').innerText")), 'a kids profile finds settings');
  await kid.evaluate("hearthTV.focus('qquiet')"); await press(kid, 'Enter'); say(await kid.evaluate('!hearthTV.raw.quiet'), 'a kids profile changes settings'); await kid.close();

  await browser.close(); server.close();
  if (errors.length) { console.log('::error title=Hearth TV search and Settings::' + errors.slice(0, 20).join(' | ').slice(0, 3900)); process.exit(1); }
  console.log('::notice title=Hearth TV search and Settings::' + fs.readdirSync(OUT).filter((x) => x.startsWith('match-')).length + ' pictures; every control reached with the remote, no setting lost');
})().catch((e) => { console.log('::error title=Hearth TV search and Settings::' + e.stack); process.exit(1); });
