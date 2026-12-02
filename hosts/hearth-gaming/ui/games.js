// Hearth Games' page (ui/games.html): your GOG, Epic, Amazon and Battle.net games. The window's calls go to the Rust side
// (src/apps/gamestore.rs), which makes them on Hearth's own store engine (hearth-core: gogdl, legendary, Faugus), so
// what's installed here is in Hearth's library and in Steam Game Mode (Hearth Sync). Moving around is kit.js's:
// D-pad / stick / arrows, A chooses, B back, X refreshes, Y searches, LB/RB switch Library, Downloads, Stores and
// Recomps (ui/recomps.js: Hearth Recomps, native PC ports of console games).
'use strict';
const { $, esc, human, when } = KIT;
const call = (method, args = {}) => KIT.invoke('call', { method, args });

const S = {
  tab: 'library', loading: true, info: {}, games: [], acc: {}, bn: {}, dl: { active: [], recent: [] }, drives: null,
  filt: 'all', installedOnly: false, q: '', busy: {}, error: '', desktop: {},
};
const TABS = ['library', 'downloads', 'stores', 'recomps', 'family'];
// The controller view's order (board controller-views/29-games).
const TVTABS = ['library', 'stores', 'recomps', 'downloads', 'family'];
const tvOn = () => document.body.classList.contains('tv');
const STORE = { gog: 'GOG', epic: 'Epic Games', amazon: 'Amazon', battlenet: 'Battle.net' };
const MARK = { gog: 'GOG', epic: 'EPIC', amazon: 'prime', battlenet: 'B.net' };
// Stage two (1.13): each installed game's cloud saves and its DLC (GOG and Epic; Amazon games have neither through nile).
const EXTRAS = ['gog', 'epic'];
const game = id => S.games.find(g => g.id === id);
const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const signedIn = s => !!S.acc[s]?.signedIn;
const anySignedIn = () => signedIn('gog') || signedIn('epic') || signedIn('amazon') || !!S.bn.installed;
const downloading = g => g && !g.installed && ['downloading', 'queued', 'paused', 'installing', 'verifying', 'starting'].includes(g.state);
const pic = g => g.art?.cover || g.art?.square || g.art?.portrait || '';
const widePic = g => g.art?.hero || g.art?.wide || g.art?.background || '';

// ---------------------------------------------------------------- loading
async function loadAll(rescan = false) {
  try {
    const [acc, lib, drives, info] = await Promise.all([call('accounts.status'), call('library.get', { rescan }), KIT.invoke('drives'), S.info.version ? S.info : KIT.invoke('info')]);
    S.info = info || {};
    S.acc = Object.fromEntries((acc.accounts || []).filter(a => ['gog', 'epic', 'amazon'].includes(a.store)).map(a => [a.store, a]));
    S.bn = acc.battlenet || {};
    S.games = (lib.games || []).filter(g => !g.hidden);
    S.desktop = lib.desktop || {};
    S.drives = drives;
    S.error = '';
  } catch (e) { S.error = KIT.err(e); }
  if (S.loading && S.info.store) S.filt = S.info.store;
  if (S.loading && TABS.includes(S.info.tab)) { S.tab = S.info.tab; if (S.tab === 'family') famLoad(); }
  S.loading = false;
  render();
}
async function loadDownloads() {
  try { S.dl = await call('library.downloads'); } catch (e) { return; }
  // Progress shows on the library's tiles too.
  for (const d of S.dl.active || []) { const g = game(d.id); if (g) Object.assign(g, d); }
  if (S.tab === 'downloads') render(); else updateTiles();
}
let pollT = 0;
function poll() {
  clearTimeout(pollT);
  const busy = (S.dl.active || []).length > 0 || S.tab === 'downloads';
  pollT = setTimeout(async () => { await loadDownloads(); poll(); }, busy ? 1500 : 8000);
}
KIT.listen('games://event', ev => {
  const e = ev.payload || {};
  if (e.name === 'battlenet') { S.bn = Object.assign({}, S.bn, e.data || {}); render(); return; }
  if (e.name === 'recomps') { rcEvent(e.data); return; }
  if (['library.changed', 'accounts.changed', 'install.done'].includes(e.name)) {
    if (e.name === 'install.done' && e.data?.title) KIT.toast(e.data.error ? `${e.data.title}: ${e.data.error}` : `${e.data.title} is installed`);
    loadAll(); loadDownloads();
  }
});
// Another start asked for a tab (Settings › Games & stores › Recomps: hearth-gamestore --tab recomps) or a store.
KIT.listen('games://open', ev => {
  const o = ev.payload || {};
  if (KIT.dialogOpen()) { RC.page = null; KIT.close(); }
  if (o.store) S.filt = o.store;
  if (TABS.includes(o.tab)) setTab(o.tab);
});
KIT.listen('games://closing', async () => {
  const n = (S.dl.active || []).length;
  const pick = await KIT.choose(`${plural(n, 'game')} still downloading`, [
    { id: 'keep', label: 'Keep downloading', sub: 'Hearth Games closes by itself when they are done' },
    { id: 'close', label: 'Close now', sub: 'They carry on the next time you open Hearth Games' },
  ]);
  if (pick) KIT.invoke('close_window', { keep: pick === 'keep' });
});

// ---------------------------------------------------------------- actions
async function signIn(store) {
  KIT.toast(`Sign in to ${STORE[store]} in the window that opened`);
  S.busy[store] = true; render();
  try { const r = await call('accounts.signIn', { store }); if (r?.ok) KIT.toast(`Signed in to ${STORE[store]}. Getting your games…`); }
  catch (e) { KIT.alert(`Couldn't sign in to ${STORE[store]}`, esc(KIT.err(e)), false); }
  S.busy[store] = false; await loadAll();
}
async function signOut(store) {
  if (!await KIT.confirm({ title: `Sign out of ${STORE[store]}?`, text: 'Your installed games stay. Hearth keeps a private copy of this sign-in in case you want it back.', ok: 'Sign out', danger: true })) return;
  try { await call('accounts.signOut', { store }); } catch (e) { KIT.toast(KIT.err(e)); }
  loadAll();
}
async function refreshStore(store) {
  S.busy[store] = true; render();
  try { await call('accounts.refresh', { store }); KIT.toast(`${STORE[store]}: your games are up to date`); } catch (e) { KIT.toast(KIT.err(e)); }
  S.busy[store] = false; loadAll();
}
async function refreshAll() {
  KIT.toast('Looking for your games again…');
  await Promise.all(['gog', 'epic'].filter(signedIn).map(s => call('accounts.refresh', { store: s }).catch(() => {})));
  loadAll(true);
}
const driveLabel = d => `${d.name}${d.kind === 'home' && !/device/i.test(d.name) ? ' (this device)' : ''}`;
async function install(g, icon) {
  if (g.source === 'battlenet') return openBattlenet('Install it in Battle.net: it shows here when it\'s done.');
  const drives = S.drives?.drives || [];
  let chosen = drives.find(d => d.current) || drives[0];
  if (drives.length > 1) {
    const id = await KIT.choose(`Install ${g.title}`, drives.map(d => ({ id: d.mount, label: driveLabel(d), end: `${human(d.free)} free`, sub: d.current ? 'Where new games go now' : d.mount })),
      g.sizeBytes ? `It needs about ${human(g.sizeBytes)}. Choose the drive.` : 'Choose the drive.');
    if (!id) return;
    chosen = drives.find(d => d.mount === id);
    if (chosen && !chosen.current) {
      try { S.drives = await KIT.invoke('use_drive', { mount: chosen.mount }); } catch (e) { return KIT.alert('Couldn\'t use that drive', esc(KIT.err(e)), false); }
    }
  }
  // The tick box: its icon is made when the install is done (hearth-core desktop_icons.rs); the choice is kept for next time.
  if (icon != null && canIcon(g)) { try { await KIT.invoke('desktop_on_install', { id: g.id, on: !!icon, remember: true }); S.desktop.tickDefault = !!icon; } catch (e) { KIT.toast(KIT.err(e)); } }
  try { await call('game.install', { id: g.id }); KIT.toast(`${g.title} is downloading${icon ? '. Its icon goes on your desktop when it\'s installed' : ''}`); }
  catch (e) { if (icon) KIT.invoke('desktop_on_install', { id: g.id, on: false, remember: false }).catch(() => {}); return KIT.alert(`Couldn't install ${g.title}`, esc(KIT.err(e)), false); }
  await loadDownloads(); poll(); loadAll();
}
async function uninstall(g) {
  if (!await KIT.confirm({ title: `Uninstall ${g.title}?`, text: 'Its files are deleted. Saves in the cloud stay; other saves stay in the game\'s Proton folder until Clean up in Settings › Storage removes it.', ok: 'Uninstall', danger: true })) return;
  try { await call('game.uninstall', { id: g.id }); KIT.toast(`${g.title} is uninstalled`); } catch (e) { KIT.alert(`Couldn't uninstall ${g.title}`, esc(KIT.err(e)), false); }
  loadAll();
}
// ---------------------------------------------------------------- desktop icons (hearth-core desktop_icons.rs)
// A launcher in your Desktop folder that starts the game the way Play does. Remove (and uninstalling) takes off only
// the one Hearth made, never a file of yours.
const canIcon = g => !!S.desktop.available && g.id !== 'battlenet:app' && ['gog', 'epic', 'amazon', 'battlenet'].includes(g.source);
async function desktopIcon(g, on) {
  try {
    const r = await KIT.invoke('desktop_icon', { id: g.id, on });
    g.onDesktop = !!r.onDesktop;
    if (on) KIT.toast(r.already ? `${g.title} is already on your desktop` : `${g.title} is on your desktop`);
    else KIT.toast(r.removed ? `${g.title} is off your desktop` : (r.kept || `${g.title} wasn't on your desktop`));
  } catch (e) { KIT.alert(on ? `Couldn't add ${g.title} to your desktop` : `Couldn't take ${g.title} off your desktop`, esc(KIT.err(e)), false); }
  render();
}
async function setIconOnInstall(g, on) {
  try { await KIT.invoke('desktop_on_install', { id: g.id, on, remember: false }); g.iconOnInstall = on; KIT.toast(on ? `Its icon goes on your desktop when it's installed` : 'No desktop icon for this one'); }
  catch (e) { KIT.toast(KIT.err(e)); }
}

// A library card's menu, next to its card (or where you right-clicked).
const MENU_G = { play: '▶', desk: '⊞', undesk: '⊟', page: '›', install: '⤓', uninstall: '✕', pause: '❚❚', resume: '▶', cancel: '✕' };
function cardMenu(g, at) {
  const dl = downloading(g);
  const items = [];
  if (g.installed) items.push({ id: 'play', label: 'Play' });
  else if (dl) items.push(g.state === 'paused' ? { id: 'resume', label: 'Carry on downloading' } : { id: 'pause', label: 'Pause the download' });
  else if (g.installKind === 'nimbus' || (g.source === 'battlenet' && g.id !== 'battlenet:app')) items.push({ id: 'install', label: g.source === 'battlenet' ? 'Install in Battle.net' : 'Install' });
  if (g.installed && canIcon(g)) items.push(g.onDesktop ? { id: 'undesk', label: 'Remove from desktop', sub: 'Takes off the icon Hearth made' } : { id: 'desk', label: 'Add to desktop', sub: 'An icon that starts it, on your desktop' });
  items.push({ id: 'page', label: 'Game details' });
  if (g.installed && g.canUninstall && g.source !== 'battlenet') items.push({ sep: true }, { id: 'uninstall', label: 'Uninstall', danger: true });
  else if (dl) items.push({ sep: true }, { id: 'cancel', label: 'Cancel the download', danger: true });
  const html = `<div class="mh">${esc(g.title)}</div>${items.map(it => it.sep ? '<hr>' : `<button class="mi f ${it.danger ? 'danger' : ''}" data-m="${it.id}"><span class="g">${MENU_G[it.id] || ''}</span><span>${esc(it.label)}${it.sub ? `<small>${esc(it.sub)}</small>` : ''}</span></button>`).join('')}`;
  const v = KIT.dialog(html);
  v.classList.add('menuveil');
  const d = v.querySelector('.dlg'); d.classList.add('cardmenu');
  const r = d.getBoundingClientRect();
  const x = Math.max(8, Math.min(at.x, innerWidth - r.width - 8)), y = Math.max(8, Math.min(at.y, innerHeight - r.height - 8));
  d.style.left = `${x}px`; d.style.top = `${y}px`;
  d.querySelector('.mi')?.focus();
  v.onclick = e => {
    const b = e.target.closest('[data-m]');
    if (!b) { if (!e.target.closest('.dlg')) KIT.close(); return; }
    const a = b.dataset.m; KIT.close();
    if (a === 'play') play(g); else if (a === 'install') install(g); else if (a === 'uninstall') uninstall(g);
    else if (a === 'desk') desktopIcon(g, true); else if (a === 'undesk') desktopIcon(g, false);
    else if (a === 'page') openGame(g);
    else if (a === 'pause') dlOp('game.pauseInstall', g.id); else if (a === 'resume') dlOp('game.resumeInstall', g.id);
    else if (a === 'cancel') dlOp('game.cancelInstall', g.id);
  };
}
function menuFor(el, at) {
  const box = el?.closest('.tilebox'); const tile = box?.querySelector('.tile'); const g = tile && game(tile.dataset.id);
  if (!g) return false;
  const r = (at ? null : (box.querySelector('.more') || tile).getBoundingClientRect());
  cardMenu(g, at || { x: r.left, y: r.bottom + 4 });
  return true;
}

async function play(g) {
  try { await KIT.invoke('play', { id: g.id }); KIT.toast(`Starting ${g.title}…`); } catch (e) { KIT.alert(`Couldn't start ${g.title}`, esc(KIT.err(e)), false); }
}
async function dlOp(op, id) { try { await call(op, id ? { id } : {}); } catch (e) { KIT.toast(KIT.err(e)); } loadDownloads(); }
async function openBattlenet(msg) {
  if (!S.bn.installed) return setupBattlenet();
  try { await call('battlenet.signInDesktop'); KIT.toast(msg || 'Opening Battle.net…'); } catch (e) { KIT.toast(KIT.err(e)); }
}
async function setupBattlenet() {
  if (!await KIT.confirm({ title: 'Set up Battle.net?', text: `Hearth downloads Blizzard's own Battle.net app and sets it up${S.bn.faugus ? ' through Faugus Launcher' : ''}. You sign in in Battle.net's own window; Hearth never sees your password.`, ok: 'Set up' })) return;
  try { S.bn = await call('battlenet.install'); } catch (e) { KIT.toast(KIT.err(e)); }
  render();
}

// ---------------------------------------------------------------- a game
function openGame(g) {
  const dl = downloading(g);
  const pct = g.progress != null ? Math.round(g.progress * 100) : null;
  const acts = [];
  if (g.installed) acts.push(`<button class="btn primary f" data-g="play" data-autofocus>▶ Play</button>`);
  else if (dl) {
    acts.push(g.state === 'paused' ? `<button class="btn primary f" data-g="resume" data-autofocus>Carry on</button>` : `<button class="btn f" data-g="pause" data-autofocus>Pause</button>`);
    acts.push(`<button class="btn danger f" data-g="cancel">Cancel</button>`);
  } else if (g.source === 'battlenet' && g.id !== 'battlenet:app') acts.push(`<button class="btn primary f" data-g="install" data-autofocus>Install in Battle.net</button>`);
  else if (g.installKind === 'nimbus') acts.push(`<button class="btn primary f" data-g="install" data-autofocus>Install</button>`);
  if (g.installed && canIcon(g)) acts.push(g.onDesktop ? `<button class="btn f" data-g="undesk">Remove from desktop</button>` : `<button class="btn f" data-g="desk">Add to desktop</button>`);
  if (g.installed && g.canUninstall && g.source !== 'battlenet') acts.push(`<button class="btn danger f" data-g="uninstall">Uninstall</button>`);
  acts.push(`<button class="btn f" data-g="close">Back</button>`);
  // Installing (or downloading): "Add a desktop icon", as you last chose it (off until you tick it once).
  const tickOn = dl ? !!g.iconOnInstall : (g.iconOnInstall || !!S.desktop.tickDefault);
  const tick = !g.installed && g.installKind === 'nimbus' && canIcon(g)
    ? `<button class="tick f ${tickOn ? 'on' : ''}" data-g="tick" role="checkbox" aria-checked="${tickOn}"><i></i><span>Add a desktop icon<small>${dl ? 'When it\'s installed, an icon that starts it goes on your desktop' : 'Once it\'s installed, an icon that starts it goes on your desktop'}</small></span></button>` : '';
  const facts = [
    ['Store', STORE[g.source] || g.source],
    g.installed && g.path ? ['Installed in', `<span class="path">${esc(g.path)}</span>`] : null,
    g.sizeBytes ? ['Size', human(g.sizeBytes)] : null,
    g.minutes ? ['Played', g.minutes >= 60 ? `${Math.round(g.minutes / 6) / 10} hours` : plural(g.minutes, 'minute')] : null,
    g.lastPlayed ? ['Last played', when(g.lastPlayed)] : null,
    dl ? ['Download', `${g.state === 'paused' ? 'Paused' : 'Downloading'}${pct != null ? `, ${pct}%` : ''}${g.bytesTotal ? ` of ${human(g.bytesTotal)}` : ''}`] : null,
  ].filter(Boolean);
  const wide = widePic(g) || pic(g);
  const d = KIT.dialog(`${wide ? `<div class="hero" style="background-image:url('${esc(wide)}')"></div>` : ''}<h2>${esc(g.title)}</h2>
    <dl class="kv">${facts.map(([k, v]) => `<dt>${esc(k)}</dt><dd>${typeof v === 'string' && v.startsWith('<') ? v : esc(v)}</dd>`).join('')}</dl>
    ${g.note ? `<p class="note">${esc(g.note)}</p>` : ''}
    ${!g.installed && !dl && g.installKind !== 'nimbus' && g.source !== 'battlenet' ? '<p class="note">Hearth can\'t install this one itself; its store\'s own app can.</p>' : ''}
    ${g.installed && EXTRAS.includes(g.source) ? '<div class="extras"><section class="saves"><h3>Cloud saves</h3><p class="msg small">Looking…</p></section><section class="dlcs"><h3>DLC</h3><p class="msg small">Looking…</p></section></div>' : ''}
    ${tick}<div class="row">${acts.join('')}</div>`, { wide: true });
  if (g.installed && EXTRAS.includes(g.source)) gameExtras(g, d);
  VKB.mount(g, d);   // Sharper graphics (vkbasalt.js)
  d.onclick = e => {
    const x = e.target.closest('[data-x]');
    if (x) { extraAct(g, d, x.dataset.x, x.dataset.dlc); return; }
    const b = e.target.closest('[data-g]'); if (!b) return;
    const a = b.dataset.g;
    if (a === 'tick') {
      const on = !b.classList.contains('on'); b.classList.toggle('on', on); b.setAttribute('aria-checked', on);
      if (dl) setIconOnInstall(g, on);
      return;
    }
    const want = d.querySelector('[data-g="tick"]'); const icon = want ? want.classList.contains('on') : null;
    KIT.close();
    if (a === 'play') play(g); else if (a === 'install') install(g, icon); else if (a === 'uninstall') uninstall(g);
    else if (a === 'desk') desktopIcon(g, true); else if (a === 'undesk') desktopIcon(g, false);
    else if (a === 'pause') dlOp('game.pauseInstall', g.id); else if (a === 'resume') dlOp('game.resumeInstall', g.id);
    else if (a === 'cancel') dlOp('game.cancelInstall', g.id);
  };
}

// ---------------------------------------------------------------- a game's cloud saves and DLC (stage two)
async function gameExtras(g, d) {
  const [sv, dl] = await Promise.all([call('game.saves', { id: g.id }).catch(e => ({ error: KIT.err(e) })),
                                      call('game.dlc', { id: g.id }).catch(e => ({ error: KIT.err(e) }))]);
  const s = d.querySelector('.saves'), l = d.querySelector('.dlcs');
  if (s) s.innerHTML = `<h3>Cloud saves</h3>${savesHtml(g, sv)}`;
  if (l) l.innerHTML = `<h3>DLC</h3>${dlcHtml(g, dl)}`;
  if (dl.busy && Object.keys(dl.busy).length) dlcPoll(g, d);
}
function savesHtml(g, sv) {
  if (sv.error) return `<p class="bad small">${esc(sv.error)}</p>`;
  if (!sv.supported) return `<p class="msg small">${esc(STORE[g.source])} doesn't keep this game's saves in the cloud. Hearth's own save backups still do (Saves).</p>`;
  const last = sv.last ? `Last synced ${when(sv.last.at)} · ${sv.last.dir === 'up' ? 'sent up after you played' : 'brought down before you played'}${sv.last.ok === false ? ' · it didn\'t work' : ''}` : 'Not synced yet';
  return `<div class="line"><span><b>Sync with ${esc(STORE[g.source])}</b><small>Before you play, your newest saves come down; after, they go up. ${esc(last)}.</small></span>
      <button class="sw f ${sv.on ? 'on' : ''}" data-x="saves-${sv.on ? 'off' : 'on'}" aria-label="Cloud saves ${sv.on ? 'on' : 'off'}"><i></i></button></div>
    ${sv.on ? '<div class="acts"><button class="btn f" data-x="sync-down">Bring saves down now</button><button class="btn f" data-x="sync-up">Send saves up now</button></div>' : ''}
    ${sv.folder ? `<p class="note">Saves are in <span class="path">${esc(sv.folder)}</span></p>` : ''}`;
}
function dlcHtml(g, dl) {
  if (dl.error) return `<p class="bad small">${esc(dl.error)}</p>`;
  const list = dl.dlc || [];
  if (!list.length) return '<p class="msg small">This game has no DLC on your account.</p>';
  const busy = dl.busy || {};
  const rows = list.map(x => `<div class="line"><span><b>${esc(x.title)}</b><small>${x.installed ? 'Installed' : busy[x.id] ? esc(busy[x.id]) : x.owned === false ? 'Not on your account' : 'Not installed'}${x.sizeBytes ? ` · ${human(x.sizeBytes)}` : ''}</small></span>
      ${x.installed ? (x.canUninstall ? `<button class="btn danger f" data-x="dlc-remove" data-dlc="${esc(x.id)}">Uninstall</button>` : '')
        : busy[x.id] ? '' : x.owned === false ? `<button class="btn f" data-x="dlc-shop" data-dlc="${esc(x.id)}">See it in the store</button>`
        : `<button class="btn primary f" data-x="dlc-install" data-dlc="${esc(x.id)}">Install</button>`}</div>`).join('');
  const missing = list.filter(x => !x.installed && x.owned !== false && !busy[x.id]).length;
  const note = g.source === 'gog' && list.some(x => x.installed) ? '<p class="note">GOG\'s DLC stays with its game: uninstalling the game removes it.</p>' : '';
  return `${dl.error ? `<p class="bad small">${esc(dl.error)}</p>` : ''}${rows}${note}${missing > 1 ? `<div class="acts"><button class="btn f" data-x="dlc-all">Install all ${missing}</button></div>` : ''}`;
}
// While a DLC installs, the page looks again every few seconds (the answer says what's still busy).
function dlcPoll(g, d) {
  clearTimeout(dlcPoll.t);
  dlcPoll.t = setTimeout(async () => {
    if (!document.body.contains(d)) return;
    const dl = await call('game.dlc', { id: g.id }).catch(e => ({ error: KIT.err(e) }));
    const l = d.querySelector('.dlcs'); if (l) l.innerHTML = `<h3>DLC</h3>${dlcHtml(g, dl)}`;
    if (dl.busy && Object.keys(dl.busy).length) dlcPoll(g, d);
  }, 4000);
}
async function extraAct(g, d, a, dlc) {
  try {
    if (a === 'saves-on' || a === 'saves-off') await call('game.setCloudSaves', { id: g.id, on: a === 'saves-on' });
    else if (a === 'sync-down' || a === 'sync-up') { KIT.toast(a === 'sync-up' ? 'Sending your saves up…' : 'Bringing your saves down…'); await call('game.syncSaves', { id: g.id, direction: a === 'sync-up' ? 'up' : 'down' }); KIT.toast('Saves synced ✓'); }
    else if (a === 'dlc-install') { await call('game.installDlc', { id: g.id, dlc }); KIT.toast('Installing the DLC…'); }
    else if (a === 'dlc-all') { await call('game.installDlc', { id: g.id, dlc: '' }); KIT.toast('Installing every DLC you have…'); }
    else if (a === 'dlc-remove') { await call('game.uninstallDlc', { id: g.id, dlc }); KIT.toast('DLC removed'); }
    else if (a === 'dlc-shop') { await KIT.invoke('open_store', { store: g.source }); }
  } catch (e) { KIT.toast(KIT.err(e)); }
  gameExtras(g, d);
}

// ---------------------------------------------------------------- the controller view's library (board controller-views/29-games)
function tvTile(g) {
  const art = widePic(g) || pic(g);
  const st = g.installed ? ' · installed' : downloading(g) ? ` · ${g.state === 'paused' ? 'paused' : g.progress != null ? Math.round(g.progress * 100) + '%' : 'queued'}` : '';
  return `<button class="tvt f ${g.installed || downloading(g) ? '' : 'dim'}" data-id="${esc(g.id)}" style="${art ? `background-image:url('${esc(art)}')` : ''}">${art ? '' : `<span class="l">${esc((g.title || '?')[0])}</span>`}<span class="w"><b>${esc(g.title)}</b><small>${esc(STORE[g.source] || g.source)}${st}</small></span></button>`;
}
function tvSide() {
  const g = game(S.tvSel) || shown()[0];
  if (!g) return '<h3 class="cap">Library</h3><div class="empty">No games here yet.</div>';
  const facts = [STORE[g.source] || g.source, g.sizeBytes ? human(g.sizeBytes) : '', g.minutes ? (g.minutes >= 60 ? `${Math.round(g.minutes / 6) / 10} hours played` : plural(g.minutes, 'minute') + ' played') : '', g.lastPlayed ? `last played ${when(g.lastPlayed)}` : '', g.installed ? 'in Steam Game Mode' : ''].filter(Boolean).join(' · ');
  const sv = (S.tvSaves || {})[g.id];
  const saves = !g.installed || !EXTRAS.includes(g.source) ? `<div class="tvrow"><span class="n">Cloud saves</span><span class="v">${g.installed ? `${esc(STORE[g.source] || g.source)} doesn't keep them` : 'once it\'s installed'}</span></div>`
    : !sv ? '<div class="tvrow"><span class="n">Cloud saves</span><span class="v">looking…</span></div>'
    : !sv.supported || sv.error ? `<div class="tvrow"><span class="n">Cloud saves</span><span class="v">${sv.error ? esc(sv.error) : 'not for this game'}</span></div>`
    : `<button class="tvrow f" data-tvact="saves"><span class="n">Cloud saves</span><span class="v">${sv.on ? 'on' : 'off'}</span><span class="sw ${sv.on ? 'on' : ''}"><i></i></span></button>`;
  const dl = downloading(g);
  const a = g.installed ? 'Play' : dl ? (g.state === 'paused' ? 'Carry on' : 'Downloading') : g.source === 'battlenet' ? 'Install in Battle.net' : g.installKind === 'nimbus' ? 'Install' : 'Its page';
  return `<h3 class="cap">${esc(g.title)}</h3><p class="tvfacts">${esc(facts)}</p>
    <div class="tvrow"><span class="n">In Steam Game Mode</span>${g.installed ? '<span class="badge good">ADDED</span>' : '<span class="v">once it\'s installed</span>'}</div>${saves}
    <div class="tvbtns2"><button class="btn primary f" data-tvact="a"><b class="hint">A</b>${esc(a)}</button><button class="btn f" data-tvact="settings"><b class="hint">X</b>Settings</button></div>`;
}
function tvLibraryHtml() {
  const list = shown();
  if (!game(S.tvSel)) S.tvSel = list[0]?.id;
  if (S.tvSel && !S.tvSaves?.[S.tvSel]) setTimeout(() => tvSaves(game(S.tvSel)), 0);
  return `<div class="tvsplit"><div class="panel"><div class="tvhead"><h3 class="cap">Library · ${plural(list.length, 'game')}</h3><input class="inp f" id="q" placeholder="Y searches" data-osk value="${esc(S.q)}"></div>
    <div class="scroll"><div class="tvgrid grid">${list.map(tvTile).join('') || `<div class="empty" style="grid-column:1/-1">${S.q ? 'No game by that name.' : 'No games here yet.'}</div>`}</div></div></div>
    <div class="panel" id="tvside">${tvSide()}</div></div>`;
}
async function tvSaves(g) {
  if (!g?.installed || !EXTRAS.includes(g.source)) return;
  S.tvSaves ||= {};
  S.tvSaves[g.id] = await call('game.saves', { id: g.id }).catch(e => ({ error: KIT.err(e) }));
  if (S.tvSel === g.id && $('#tvside')) $('#tvside').innerHTML = tvSide();
}
async function tvAct(a) {
  const g = game(S.tvSel); if (!g) return;
  if (a === 'settings') return openGame(g);
  if (a === 'a') return g.installed ? play(g) : openGame(g);
  if (a === 'saves') {
    const sv = S.tvSaves?.[g.id]; if (!sv) return;
    try { await call('game.setCloudSaves', { id: g.id, on: !sv.on }); } catch (e) { KIT.toast(KIT.err(e)); }
    delete S.tvSaves[g.id]; await tvSaves(g); KIT.focusFirst('#tvside [data-tvact="saves"]');
  }
}
document.addEventListener('focusin', e => {
  const t = e.target.closest?.('.tvt'); if (!t || t.dataset.id === S.tvSel) return;
  S.tvSel = t.dataset.id;
  const side = $('#tvside'); if (side) side.innerHTML = tvSide();
  if (!S.tvSaves?.[S.tvSel]) tvSaves(game(S.tvSel));
});

// ---------------------------------------------------------------- drawing
function tileHtml(g) {
  const dl = downloading(g);
  const p = pic(g), w = !p && widePic(g);
  const state = g.installed ? '<span class="badge good">Installed</span>' : dl ? `<span class="badge">${g.state === 'paused' ? 'Paused' : g.progress != null ? Math.round(g.progress * 100) + '%' : 'Queued'}</span>` : '';
  return `<div class="tilebox"><button class="tile f ${g.installed || dl ? '' : 'dim'}" data-id="${esc(g.id)}">
    <span class="cover">${p ? `<img loading="lazy" src="${esc(p)}" alt="">` : w ? `<img class="wide" loading="lazy" src="${esc(w)}" alt="">` : `<span class="letter">${esc((g.title || '?')[0])}</span>`}
      ${dl ? `<span class="pbar"><i style="width:${Math.round((g.progress || 0) * 100)}%"></i></span>` : ''}</span>
    <span class="t">${esc(g.title)}</span><span class="s"><span>${esc(STORE[g.source] || g.source)}</span>${state}${g.onDesktop ? '<span class="badge" title="On your desktop">On desktop</span>' : ''}</span></button><button class="more" data-more aria-label="More for ${esc(g.title)}" tabindex="-1">⋯</button></div>`;
}
function updateTiles() {
  for (const d of S.dl.active || []) {
    const el = document.querySelector(`.tile[data-id="${CSS.escape(d.id)}"]`);
    const g = game(d.id); if (!el || !g) continue;
    const i = el.querySelector('.pbar i'); if (i) i.style.width = `${Math.round((g.progress || 0) * 100)}%`;
    const b = el.querySelector('.badge'); if (b && g.progress != null && g.state !== 'paused') b.textContent = `${Math.round(g.progress * 100)}%`;
  }
}
function shown() {
  const q = S.q.trim().toLowerCase();
  return S.games.filter(g => (S.filt === 'all' || g.source === S.filt) && (!S.installedOnly || g.installed || downloading(g)) && (!q || g.title.toLowerCase().includes(q)))
    .sort((a, b) => (b.installed - a.installed) || (downloading(b) - downloading(a)) || (b.lastPlayed || 0) - (a.lastPlayed || 0) || a.title.localeCompare(b.title));
}
function helloHtml() {
  return `<div class="hello"><h2>Your GOG, Epic, Amazon and Battle.net games, in one place</h2>
    <p class="msg">Sign in on the store's own page: Hearth never sees your password. Your games show here, install with a press, and show up in Steam's Game Mode too.</p>
    <div class="acts"><button class="btn primary f" data-act="signin" data-store="gog" data-autofocus>Sign in to GOG</button><button class="btn primary f" data-act="signin" data-store="epic">Sign in to Epic Games</button><button class="btn primary f" data-act="signin" data-store="amazon">Sign in to Amazon</button><button class="btn f" data-act="battlenet">${S.bn.installed ? 'Open Battle.net' : 'Set up Battle.net'}</button></div></div>`;
}
function libraryHtml() {
  if (!anySignedIn() && !S.games.length) return `<div class="scroll">${helloHtml()}</div>`;
  const list = shown();
  const chips = [['all', 'All'], ['gog', 'GOG'], ['epic', 'Epic Games'], ['amazon', 'Amazon'], ['battlenet', 'Battle.net']]
    .map(([k, l]) => `<button class="chip f ${S.filt === k ? 'on' : ''}" data-filt="${k}">${l}</button>`).join('');
  return `<div class="bar">${chips}<button class="chip f ${S.installedOnly ? 'on' : ''}" data-act="installed">Installed</button><span class="spacer"></span>
      <input class="inp f" id="q" placeholder="Search your games" data-osk value="${esc(S.q)}"><button class="btn f" data-act="refresh">Refresh</button></div>
    <div class="scroll"><div class="grid">${list.map(tileHtml).join('') || `<div class="empty" style="grid-column:1/-1">${S.q ? 'No game by that name.' : 'No games here yet.'}</div>`}</div></div>`;
}
function downloadsHtml() {
  const act = S.dl.active || [];
  const rows = act.map(d => {
    const g = game(d.id) || d; const pct = d.progress != null ? Math.round(d.progress * 100) : null;
    return `<div class="item dl"><span class="thumb" style="background-image:url('${esc(pic(g))}')"></span>
      <span class="n">${esc(g.title)}</span>
      <span class="acts">${d.state === 'paused' ? `<button class="btn primary f" data-dl="game.resumeInstall" data-id="${esc(d.id)}">Carry on</button>` : `<button class="btn f" data-dl="game.pauseInstall" data-id="${esc(d.id)}">Pause</button>`}<button class="btn danger f" data-dl="game.cancelInstall" data-id="${esc(d.id)}">Cancel</button></span>
      <span class="m">${esc(STORE[g.source] || '')} · ${d.state === 'paused' ? 'Paused' : d.state === 'queued' ? 'Waiting its turn' : 'Downloading'}${pct != null ? ` · ${pct}%` : ''}${d.bytesTotal ? ` of ${human(d.bytesTotal)}` : ''}${d.bytesPerSec ? ` · ${human(d.bytesPerSec)}/s` : ''}</span>
      <span class="prog" style="margin:.2em 0 0"><i style="width:${pct ?? 0}%"></i></span></div>`;
  }).join('');
  const recent = (S.dl.recent || []).map(r => game(r.id)).filter(Boolean).slice(0, 8);
  return `<div class="bar"><span class="msg">${act.length ? plural(act.length, 'download') : 'Nothing is downloading.'}</span><span class="spacer"></span>
      ${act.length ? '<button class="btn f" data-dl="downloads.pauseAll">Pause all</button><button class="btn f" data-dl="downloads.resumeAll">Carry on with all</button>' : ''}</div>
    <div class="scroll"><div class="list">${rows}</div>
      ${recent.length ? `<h3 style="margin:1.2em 0 .5em">Installed lately</h3><div class="grid">${recent.map(tileHtml).join('')}</div>` : ''}
      ${S.drives?.installRoot ? `<p class="note" style="margin-top:1.2em">New GOG, Epic and Amazon games go to <span class="path">${esc(S.drives.installRoot)}</span>. Change it on the Stores tab.</p>` : ''}</div>`;
}
function storeCard(s) {
  const a = S.acc[s] || {};
  const busy = S.busy[s] || a.busy;
  const head = `<div class="who"><span class="storemark mark-${s}">${MARK[s]}</span><span><b>${STORE[s]}</b><small>${a.signedIn ? `Signed in${a.name ? ` as ${esc(a.name)}` : ''}` : a.expired ? 'The sign-in ran out' : 'Not signed in'}</small></span></div>`;
  const facts = a.signedIn ? `<p class="msg small">${plural(a.owned || 0, 'game')} on your account · ${a.installed || 0} installed${a.fetched ? ` · looked ${when(a.fetched)}` : ''}${busy ? ' · getting your games…' : ''}</p>` : '';
  const err = a.error ? `<p class="bad small">${esc(a.error)}</p>` : '';
  const about = s === 'amazon' ? `<p class="msg small">${a.signedIn ? 'The games you claimed with Prime Gaming and the ones you bought on Amazon Games.' : 'Prime Gaming\'s free games you claimed, and games you bought on Amazon Games. Sign in on Amazon\'s own page.'}</p>` : '';
  const acts = a.signedIn
    ? `<button class="btn f" data-act="refresh-store" data-store="${s}" ${busy ? 'disabled' : ''}>Look for new games</button><button class="btn f" data-act="shop" data-store="${s}">Open the store</button><button class="btn danger f" data-act="signout" data-store="${s}">Sign out</button>`
    : `<button class="btn primary f" data-act="signin" data-store="${s}" ${busy ? 'disabled' : ''}>${a.expired ? 'Sign in again' : 'Sign in'}</button><button class="btn f" data-act="shop" data-store="${s}">Open the store</button>`;
  return `<div class="panel card">${head}${facts}${about}${err}<div class="acts">${acts}</div></div>`;
}
function battlenetCard() {
  const b = S.bn;
  const state = b.busy ? `Setting up: ${esc(b.stage || 'working')}…` : b.installed ? `Set up${b.via === 'faugus' ? ' through Faugus Launcher' : ''} · ${plural(b.games || 0, 'game')} installed` : 'Not set up';
  const acts = b.installed
    ? `<button class="btn primary f" data-act="battlenet">Open Battle.net</button><button class="btn f" data-act="shop" data-store="battlenet">Open the shop</button>`
    : `<button class="btn primary f" data-act="battlenet-setup" ${b.busy ? 'disabled' : ''}>Set up Battle.net</button>`;
  return `<div class="panel card"><div class="who"><span class="storemark mark-battlenet">${MARK.battlenet}</span><span><b>Battle.net</b><small>${state}</small></span></div>
    <p class="msg small">Blizzard's own app${b.faugus ? ', run through Faugus Launcher' : ''}. You sign in, install and update Blizzard games there; they show here and in Steam's Game Mode.</p>
    ${b.error ? `<p class="bad small">${esc(b.error)}</p>` : ''}<div class="acts">${acts}</div></div>`;
}
function storesHtml() {
  const drives = S.drives?.drives || [];
  const proton = S.info.proton ? `Windows games start with ${esc(S.info.proton)}, built into Hearth OS, so they work offline.` : 'Windows games start with Proton, downloaded the first time a game needs it.';
  return `<div class="scroll"><div class="cards">${storeCard('gog')}${storeCard('epic')}${storeCard('amazon')}${battlenetCard()}
    <div class="panel card"><h3>Where new games go</h3>
      <div class="chips">${drives.map(d => `<button class="chip f ${d.current ? 'on' : ''}" data-drive="${esc(d.mount)}">${esc(driveLabel(d))}<small>${human(d.free)} free</small></button>`).join('') || '<span class="msg">Looking at your drives…</span>'}</div>
      ${S.drives?.installRoot ? `<p class="note">Now: <span class="path">${esc(S.drives.installRoot)}</span></p>` : ''}
      <p class="note">${proton}</p></div>
  </div></div>`;
}
// ---------------------------------------------------------------- Family and friends (docs/HEARTH-LINK.md)
// The PCs that let this one connect with Moonlight through Hearth Link: online or not (each asked once when the tab
// opens; nothing polls), Connect, Remove, and Add with a code. Sharing this PC is Settings › Gaming › Family and friends.
const FAM = { data: null, loading: false, busy: '', msg: '', bad: false };
async function famLoad() {
  FAM.loading = true; if (S.tab === 'family') render();
  try { FAM.data = await call('moonlight.friends', { check: true }); } catch (e) { FAM.msg = KIT.err(e); FAM.bad = true; }
  FAM.loading = false; if (S.tab === 'family') { render(); KIT.focusFirst('#main .f'); }
}
async function famAct(cmd, args, key, said) {
  FAM.busy = key; FAM.msg = key.startsWith('connect:') ? 'Asking… they may need to say yes on their PC' : ''; FAM.bad = false; render();
  try { await call(cmd, args); FAM.msg = said; } catch (e) { FAM.msg = KIT.err(e); FAM.bad = true; }
  FAM.busy = ''; famLoad();
}
const famWhat = w => (w === 'games' ? 'Games only' : 'Whole desktop');
function famLine(p) {
  if (!p.online) return 'Offline';
  if (p.sharing === false) return 'Online · not letting anyone connect right now';
  return `Online · ${famWhat(p.what)}${p.ask === false ? '' : ' · they\'re asked first'}`;
}
function familyHtml() {
  const d = FAM.data || {};
  const list = d.friends || [];
  const conn = d.connected;
  let h = '<div class="fam"><p class="note">Their PCs that let you connect with Moonlight. The picture goes through Hearth Link, encrypted end to end; no router ports are opened.</p>';
  if (conn) h += `<div class="card pc"><span><b>Connected to ${esc(conn.name)}</b><small>Moonlight is open${conn.relay ? ' · through Hearth Link\'s relay' : ''}</small></span><button class="btn f danger" data-fam="disconnect">Disconnect</button></div>`;
  if (FAM.loading && !FAM.data) h += '<p class="note">Looking for them…</p>';
  if (FAM.data && !list.length) h += '<p class="note">Nobody yet. When someone adds you on their PC (Settings › Gaming › Family and friends › Add a person), type the code they give you below.</p>';
  for (const p of list) {
    const can = p.online && p.sharing !== false && !conn && !FAM.busy;
    h += `<div class="card pc"><span><b>${esc(p.name)}<i class="dot${p.online ? ' on' : ''}"></i></b><small>${esc(famLine(p))}</small></span>`
      + `<button class="btn f primary" data-fam="connect" data-id="${esc(p.id)}" data-name="${esc(p.name)}"${can ? '' : ' disabled'}>${FAM.busy === 'connect:' + p.id ? 'Connecting…' : 'Connect'}</button>`
      + `<button class="btn f" data-fam="remove" data-id="${esc(p.id)}" data-name="${esc(p.name)}">Remove</button></div>`;
  }
  if (FAM.data && !FAM.data.moonlight) h += '<p class="bad">Moonlight isn\'t installed: Settings › Gaming › Remote play › Moonlight › Install.</p>';
  h += '<div class="join"><input class="inp f" id="famcode" placeholder="Add with a code (like 482 913 or K7M-4QX-92HC)"><button class="btn f" data-fam="join">Add</button></div>';
  if (FAM.msg) h += `<p class="${FAM.bad ? 'bad' : 'note'}">${esc(FAM.msg)}</p>`;
  return h + '</div>';
}
function famClick(e) {
  const b = e.target.closest('[data-fam]'); if (!b) return false;
  const { id, name } = b.dataset;
  switch (b.dataset.fam) {
    case 'connect': famAct('moonlight.connect', { id }, 'connect:' + id, `Connected to ${name}: Moonlight is opening.`); break;
    case 'remove': famAct('moonlight.forget', { id }, 'remove:' + id, `${name} is off your list. They can add you again with a code.`); break;
    case 'disconnect': famAct('moonlight.disconnect', {}, 'disconnect', 'Disconnected.'); break;
    case 'join': { const c = ($('#famcode')?.value || '').trim(); if (!c) { FAM.msg = 'Type the code their PC shows'; FAM.bad = true; render(); break; }
      famAct('moonlight.join', { code: c }, 'join', 'Added. Their PC shows up here once it says you may connect.'); break; }
  }
  return true;
}

function render() {
  document.querySelectorAll('#tabs .tab').forEach(t => t.classList.toggle('on', t.dataset.tab === S.tab));
  const n = S.games.length, inst = S.games.filter(g => g.installed).length;
  const ports = S.tab === 'recomps' && RC.data ? rcAll().filter(e => !e.hidden) : null;
  $('#sub').textContent = ports ? `${plural(ports.length, 'port')} · ${ports.filter(e => e.installed).length} installed`
    : S.loading ? 'Reading your library…' : n ? `${plural(n, 'game')} · ${inst} installed` : '';
  const ae = document.activeElement;
  const had = ae?.closest('#main') ? (ae.dataset.id || ae.dataset.act || ae.dataset.filt || ae.dataset.rc || ae.dataset.rcs || ae.dataset.rca || ae.id) : null;
  const main = $('#main');
  if (S.loading) main.innerHTML = '<div class="empty"><div class="prog spin"><i></i></div>Reading your library…</div>';
  else if (tvOn() && S.tab === 'library' && (anySignedIn() || S.games.length)) main.innerHTML = tvLibraryHtml();
  else main.innerHTML = (S.error ? `<p class="bad">${esc(S.error)}</p>` : '') + (S.tab === 'library' ? libraryHtml() : S.tab === 'downloads' ? downloadsHtml() : S.tab === 'recomps' ? recompsHtml() : S.tab === 'family' ? familyHtml() : storesHtml());
  if (tvOn()) $('#foot').innerHTML = (S.tab === 'library' ? '<span><b>A</b>Play</span><span><b>X</b>Settings</span><span><b>Y</b>Search</span>' : '<span><b>A</b>Choose</span><span><b>X</b>Refresh</span>') + '<span><b>B</b>Back</span><span><b class="wide">LB</b><b class="wide">RB</b>Pages</span>';
  else $('#foot').innerHTML = '<span><b>A</b>Choose</span><span><b>B</b>Back</span><span><b>X</b>Refresh</span>' + (S.tab === 'library' || S.tab === 'recomps' ? '<span><b>Y</b>Search</span>' : '') + (S.tab === 'library' ? '<span><b class="wide">☰</b>Menu</span>' : '') + '<span><b class="wide">LB</b><b class="wide">RB</b>Library, Downloads, Stores, Recomps</span>';
  if (had && !KIT.dialogOpen()) {
    const h = CSS.escape(had);
    const el = document.querySelector(`#main [data-id="${h}"], #main [data-act="${h}"], #main [data-filt="${h}"], #main [data-rc="${h}"], #main [data-rcs="${h}"], #main [data-rca="${h}"], #main #${h}`);
    if (el) el.focus();
  }
  if (S.tab === 'recomps') rcAfterRender();
  if (S.tab === 'stores' && !S.loading) VKB.stores(main.querySelector('.cards'));   // Steam's and Faugus' own games (vkbasalt.js)
  const q = $('#q'); if (q) q.oninput = () => { S.q = q.value; const g = $('.grid'); if (g) g.innerHTML = shown().map(tvOn() ? tvTile : tileHtml).join('') || '<div class="empty" style="grid-column:1/-1">No game by that name.</div>'; };
}
function setTab(t) { S.tab = t; render(); KIT.focusFirst(tvOn() && t === 'library' ? '#main .tvt' : '#main .f') || KIT.focusFirst('#main .f'); poll(); if (t === 'family') famLoad(); }

document.addEventListener('click', e => {
  if (KIT.dialogOpen()) return;
  const t = e.target.closest('.tab'); if (t) return setTab(t.dataset.tab);
  if (S.tab === 'recomps' && rcClick(e)) return;
  const more = e.target.closest('[data-more]'); if (more) { menuFor(more); return; }
  if (S.tab === 'family' && famClick(e)) return;
  const tva = e.target.closest('[data-tvact]'); if (tva) return tvAct(tva.dataset.tvact);
  const tvt = e.target.closest('.tvt'); if (tvt) { const g = game(tvt.dataset.id); if (g) { if (g.installed) play(g); else openGame(g); } return; }
  const tile = e.target.closest('.tile'); if (tile) { const g = game(tile.dataset.id); if (g) openGame(g); return; }
  const f = e.target.closest('[data-filt]'); if (f) { S.filt = f.dataset.filt; render(); return; }
  const dv = e.target.closest('[data-drive]'); if (dv) { KIT.invoke('use_drive', { mount: dv.dataset.drive }).then(r => { S.drives = r; KIT.toast('New games go there now'); render(); }).catch(err => KIT.toast(KIT.err(err))); return; }
  const dl = e.target.closest('[data-dl]'); if (dl) return dlOp(dl.dataset.dl, dl.dataset.id);
  const b = e.target.closest('[data-act]'); if (!b) return;
  const s = b.dataset.store;
  switch (b.dataset.act) {
    case 'signin': return signIn(s);
    case 'signout': return signOut(s);
    case 'refresh-store': return refreshStore(s);
    case 'refresh': return refreshAll();
    case 'installed': S.installedOnly = !S.installedOnly; return render();
    case 'shop': return KIT.invoke('open_store', { store: s }).then(() => KIT.toast('Opened in your browser. Bought something? Look for new games here after.')).catch(err => KIT.toast(KIT.err(err)));
    case 'battlenet': return openBattlenet();
    case 'battlenet-setup': return setupBattlenet();
  }
});
// The card's menu: right-click, the Menu key (or Shift+F10), Start on a controller.
document.addEventListener('contextmenu', e => {
  const box = e.target.closest('.tilebox');
  if (!box && !e.target.closest('.cardmenu')) return;
  e.preventDefault();   // not the web view's own menu (Reload, Inspect…)
  if (box && !KIT.dialogOpen() && S.tab !== 'recomps') menuFor(box, e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : null);
});
document.addEventListener('keydown', e => {
  if (KIT.dialogOpen() || !(e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10'))) return;
  if (menuFor(document.activeElement)) e.preventDefault();
});
KIT.onStart = () => { if (S.tab !== 'recomps') menuFor(document.activeElement); };
KIT.onTab = d => { const order = tvOn() ? TVTABS : TABS; setTab(order[(order.indexOf(S.tab) + d + order.length) % order.length]); };
KIT.onTv = () => { render(); if (S.tab === 'library') KIT.focusFirst(tvOn() ? `#main .tvt[data-id="${CSS.escape(S.tvSel || '')}"]` : '#main .tile') || KIT.focusFirst('#main .f'); };
KIT.onX = () => { if (tvOn() && S.tab === 'library') return tvAct('settings'); if (S.tab === 'recomps') { rcLoad(); KIT.toast('Recomps: looking again…'); } else if (S.tab === 'family') famLoad(); else refreshAll(); };
KIT.onY = () => { const q = S.tab === 'library' ? $('#q') : S.tab === 'recomps' ? $('#rq') : null; if (q) { q.focus(); if (KIT.usingPad()) KIT.openOsk(q); } };
KIT.onBack = () => {
  if (S.tab === 'recomps' && RC.q) { RC.q = ''; render(); }
  else if (S.tab !== 'library') setTab('library'); else if (S.q) { S.q = ''; render(); }
};

// ---------------------------------------------------------------- preview without the app (a plain browser)
if (!KIT.live) {
  const cover = (h, s) => `data:image/svg+xml;utf8,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 300"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${h},55%,42%)"/><stop offset="1" stop-color="hsl(${(h + 40) % 360},60%,16%)"/></linearGradient></defs><rect width="200" height="300" fill="url(#g)"/><text x="100" y="250" font-family="sans-serif" font-size="22" font-weight="700" fill="#fff" text-anchor="middle">${s}</text></svg>`)}`;
  const G = (id, title, source, h, extra = {}) => Object.assign({ id, title, source, art: { cover: cover(h, title.split(' ')[0]) }, installKind: source === 'battlenet' ? null : 'nimbus', installed: false, state: 'notInstalled', canUninstall: true }, extra);
  const games = [
    G('gog:1', 'Witcher Tales', 'gog', 10, { installed: true, state: 'installed', path: '/home/you/Games/Witcher Tales', sizeBytes: 48e9, minutes: 1260, lastPlayed: Date.now() - 864e5 }),
    G('epic:a', 'Neon Drift', 'epic', 200, { state: 'downloading', progress: .42, bytesTotal: 31e9, bytesDone: 13e9 }),
    G('gog:2', 'Pixel Keep', 'gog', 120, { installed: true, state: 'installed', sizeBytes: 2.1e9 }),
    G('battlenet:wow', 'World of Warcraft', 'battlenet', 30, { installed: true, state: 'installed' }),
    G('epic:b', 'Starfall Arena', 'epic', 260), G('gog:3', 'Old Ruins', 'gog', 80), G('epic:c', 'Moss Garden', 'epic', 150),
    G('gog:4', 'Copper Skies', 'gog', 40), G('epic:d', 'Hollow Tide', 'epic', 300), G('gog:5', 'Lantern Road', 'gog', 60),
    G('amazon:1', 'Rivet City', 'amazon', 190, { installed: true, state: 'installed', sizeBytes: 11e9 }), G('amazon:2', 'Paper Fleet', 'amazon', 330),
  ];
  const DEMO_DLC = { 'gog:1': [{ id: 'gog:11', title: 'Hearts of Stone', sizeBytes: 4.2e9, installed: true, canUninstall: false }, { id: 'gog:12', title: 'Blood and Wine', sizeBytes: 9.8e9, installed: false },
    { id: 'gog:13', title: 'New Game Plus', sizeBytes: 2e7, installed: false }, { id: 'gog:14', title: 'Original Soundtrack', installed: false, owned: false }] };
  KIT.demo = (cmd, a) => {
    if (cmd === 'info') return { version: '1.7.0', proton: 'GE-Proton10-25', canPlay: true };
    if (cmd === 'desktop_icon') { const g = games.find(x => x.id === a.id); if (g) g.onDesktop = a.on; return { ok: true, onDesktop: a.on, removed: !a.on }; }
    if (cmd === 'desktop_on_install') { const g = games.find(x => x.id === a.id); if (g) g.iconOnInstall = a.on; return { ok: true }; }
    if (cmd === 'drives') return { installRoot: '/home/you/Games', drives: [{ name: 'This device', kind: 'home', mount: '/', free: 212e9, current: true }, { name: 'Games SSD', kind: 'disk', mount: '/var/mnt/games-1', free: 1.4e12 }] };
    if (cmd === 'call') {
      const m = a.method;
      if (m.startsWith('recomps.')) return rcDemo(m, a.args || {});
      if (m === 'moonlight.friends') return { friends: [{ id: '3f'.repeat(32), name: "Dad's PC", online: true, sharing: true, what: 'desktop', ask: true }, { id: '9e'.repeat(32), name: "Sam's Deck", online: false, sharing: null, what: 'games', ask: false }], connected: null, moonlight: true };
      if (m === 'accounts.status') return { accounts: [{ store: 'gog', signedIn: true, name: 'dragon', owned: 6, installed: 2, fetched: Date.now() - 36e5 }, { store: 'epic', signedIn: true, name: 'dragon', owned: 4, installed: 0, fetched: Date.now() - 72e5 }, { store: 'amazon', signedIn: true, name: 'Chris', owned: 2, installed: 1, fetched: Date.now() - 18e5 }], battlenet: { installed: true, via: 'faugus', faugus: true, games: 1 } };
      if (m === 'game.saves') return a.args.id === 'gog:1' ? { supported: true, on: true, last: { at: Date.now() - 3e5, dir: 'up', ok: true }, folder: '/home/you/Games/Witcher Tales/saves' } : { supported: false };
      if (m === 'game.dlc') return { dlc: DEMO_DLC[a.args.id] || [] };
      if (m === 'library.get') return { games, desktop: { available: true, tickDefault: false } };
      if (m === 'library.downloads') return { active: [games[1]], recent: [{ id: 'gog:2' }] };
      return {};
    }
    return {};
  };
  const want = new URLSearchParams(location.search).get('tab'); if (TABS.includes(want)) S.tab = want;
  // ?game=<id>: that game's page, ?menu=<id>: its card's menu (CI pictures of the preview).
  KIT.demoOpen = new URLSearchParams(location.search);
}

render();
loadAll().then(() => {
  loadDownloads(); poll(); KIT.focusFirst(tvOn() && S.tab === 'library' ? '#main .tvt' : '#main .f') || KIT.focusFirst('#main .f');
  const o = KIT.demoOpen; if (!o) return;
  if (o.get('game') && game(o.get('game'))) openGame(game(o.get('game')));
  else if (o.get('menu')) { const t = document.querySelector(`.tile[data-id="${CSS.escape(o.get('menu'))}"]`); if (t) menuFor(t); }
});
