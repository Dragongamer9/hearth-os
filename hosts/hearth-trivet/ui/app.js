/* Trivet's own page (docs/TRIVET.md; approved boards in docs/mockups/trivet): the title bar and tabs, the three spots'
 * headers and dividers (the chats themselves are their own webviews, put over the places .hole marks), the job bar,
 * the team room, Jobs and a job's page, and Settings › Hearth › Trivet. Everything shown comes from Trivet's state
 * (call('state') and the trivet://state event): what each chat's page says now, never a saved guess (red flag 18).
 * Controller (hearth-gamepad.js), mouse, keyboard and touch all work everywhere (red flag 21). */
'use strict';

const call = (method, args = {}) => window.__TAURI_INTERNALS__.invoke('call', { method, args });
const listen = (ev, fn) => { try { window.__TAURI__.event.listen(ev, (e) => fn(e.payload)); } catch (e) { /* no events: polling below */ } };
const $ = (s, r = document) => r.querySelector(s);
const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

let S = null;                // Trivet's state
const V = {                  // this page's own view (nothing here is a setting)
  tab: 'spots', team: false, jobOpen: null, job: null, jobLoading: false, menu: null, dlg: null,
  to: null, said: '', pad: false, sel: 0, ruleAdd: false, search: '', how: true, draft: {}, ciPic: {},
};

const I = {
  flame: '<svg viewBox="0 0 24 24"><path d="M12 3c1 3 4 5 4 9a4 4 0 0 1-8 0c0-2 1-3 2-4 0 2 1 3 2 3 0-3-1-5 0-8z"/><path d="M5 21h14"/><path d="M7 21l1-3M17 21l-1-3"/></svg>',
  expand: '<svg viewBox="0 0 24 24"><path d="M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7"/></svg>',
  shrink: '<svg viewBox="0 0 24 24"><path d="M4 14h6v6M20 10h-6V4M14 10l7-7M10 14l-7 7"/></svg>',
  pop: '<svg viewBox="0 0 24 24"><rect x="4" y="8" width="12" height="12" rx="2"/><path d="M12 4h8v8M20 4l-8 8"/></svg>',
  reload: '<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 1 0-2 6"/><path d="M20 4v7h-7"/></svg>',
  more: '<svg viewBox="0 0 24 24"><circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/></svg>',
  arrow: '<svg viewBox="0 0 24 24"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
  back: '<svg viewBox="0 0 24 24"><path d="M19 12H5M11 6l-6 6 6 6"/></svg>',
  send: '<svg viewBox="0 0 24 24"><path d="M12 19V5M6 11l6-6 6 6"/></svg>',
  pause: '<svg viewBox="0 0 24 24"><path d="M9 5v14M15 5v14"/></svg>',
  play: '<svg viewBox="0 0 24 24"><path d="M7 5l12 7-12 7z"/></svg>',
  stop: '<svg viewBox="0 0 24 24"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>',
  all: '<svg viewBox="0 0 24 24"><path d="M4 7h16M4 12h16M4 17h16"/></svg>',
  hand: '<svg viewBox="0 0 24 24"><path d="M4 12h12M12 6l6 6-6 6"/><path d="M20 5v14"/></svg>',
  check: '<svg viewBox="0 0 24 24"><path d="M5 12l5 5 9-10"/></svg>',
  x: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg>',
  min: '<svg viewBox="0 0 24 24"><path d="M5 12h14"/></svg>',
  max: '<svg viewBox="0 0 24 24"><rect x="5" y="5" width="14" height="14" rx="1"/></svg>',
  team: '<svg viewBox="0 0 24 24"><circle cx="8" cy="9" r="3"/><circle cx="16" cy="9" r="3"/><path d="M3 19c1-3 3-4 5-4s4 1 5 4M11 19c1-3 3-4 5-4s4 1 5 4"/></svg>',
  jobs: '<svg viewBox="0 0 24 24"><rect x="4" y="5" width="16" height="15" rx="2"/><path d="M9 5V3h6v2M8 11h8M8 15h5"/></svg>',
  gear: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2"/></svg>',
  spots: '<svg viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="4" rx="1"/><rect x="4" y="10" width="16" height="4" rx="1"/><rect x="4" y="16" width="16" height="4" rx="1"/></svg>',
  side: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="5" height="16" rx="1"/><rect x="9.5" y="4" width="5" height="16" rx="1"/><rect x="16" y="4" width="5" height="16" rx="1"/></svg>',
  branch: '<svg viewBox="0 0 24 24"><circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="8" r="2"/><path d="M6 7v10M18 10c0 4-6 3-11 8"/></svg>',
  info: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.5"/></svg>',
  warn: '<svg viewBox="0 0 24 24"><path d="M12 3l10 18H2z"/><path d="M12 10v5M12 18v.5"/></svg>',
  search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="6"/><path d="M20 20l-4-4"/></svg>',
  down: '<svg viewBox="0 0 24 24"><path d="M6 9l6 6 6-6"/></svg>',
  edit: '<svg viewBox="0 0 24 24"><path d="M4 20h4l11-11-4-4L4 16z"/></svg>',
  type: '<svg viewBox="0 0 24 24"><rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h1M11 10h1M15 10h1M8 14h8"/></svg>',
  eye: '<svg viewBox="0 0 24 24"><path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/></svg>',
  link: '<svg viewBox="0 0 24 24"><path d="M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1"/></svg>',
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  sys: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8"/></svg>',
  q: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .8-1 1.5v.7M12 17v.5"/></svg>',
  folder: '<svg viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>',
};
const NAME = { claude: 'Claude', chatgpt: 'ChatGPT', grok: 'Grok' };
const SITE = { claude: 'claude.ai', chatgpt: 'chatgpt.com', grok: 'grok.com' };
const MARKC = { claude: 'claude', chatgpt: 'gpt', grok: 'grok' };
const markOf = (id, sz) => `<span class="mark ${MARKC[id] || ''}"${sz ? ` style="width:${sz}px;height:${sz}px;font-size:${Math.round(sz * .6)}px"` : ''}>${{ claude: '✳', chatgpt: '◎', grok: '⁄' }[id] || '·'}</span>`;
const youMark = () => `<span class="you">${esc((S && S.owner || 'Y')[0].toUpperCase())}</span>`;
const sw = (on, act, extra = '') => `<button class="sw ${on ? 'on' : ''}" role="switch" aria-checked="${on}" data-act="${act}" ${extra}></button>`;
const HAND = () => !!(S && S.gameMode);
// how wide a spot is (logical px): narrow ones drop the site and the part, tiny ones say their status in a word
function spotWidth() {
  if (!S) return 1000;
  const side = S.settings.layout !== 'stacked';
  const rest = innerWidth - (V.team ? 480 : S.setup ? 410 : 0) - 24;
  return side && !S.expanded ? (rest - 20) / 3 : rest;
}
const SHORT = () => innerHeight <= 820;
const spotsList = () => (S ? S.spots : []);
const spot = (id) => spotsList().find((x) => x.id === id);

/* ------------------------------------------------------------ the title bar */
function tbar() {
  const t = (id, ic, label, n) => `<button class="tab ${V.tab === id ? 'on' : ''}" data-act="tab" data-tab="${id}">${I[ic]}${label}${n ? `<span class="n">${n}</span>` : ''}</button>`;
  const spotsIcon = S && S.settings.layout === 'stacked' ? 'spots' : 'side';
  return `<div class="tbar" data-part="Title bar" data-drag="1"><div class="logo">${I.flame}</div><span class="nm">Trivet</span>
    <div class="tabs">${t('spots', spotsIcon, 'Spots')}${t('team', 'team', 'Team room')}${t('jobs', 'jobs', 'Jobs', S && S.ready)}${t('settings', 'gear', 'Settings')}</div>
    <span class="sp" data-drag="1"></span>
    <div class="wc"><button data-act="win" data-op="min" title="Minimize">${I.min}</button><button data-act="win" data-op="max" title="Maximize">${I.max}</button><button class="x" data-act="win" data-op="close" title="Close">${I.x}</button></div></div>`;
}
function edges() { return ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw'].map((d) => `<div class="edge ${d}" data-edge="${d}"></div>`).join(''); }

/* ------------------------------------------------------------ a spot */
function signedPill(sp) {
  if (sp.signed === true) return `<span class="pill good">${I.check.replace('<svg', '<svg style="width:12px;height:12px"')}Signed in</span>`;
  if (sp.signing) return `<span class="pill acc">Signing in…</span>`;
  if (sp.signed === false) return `<span class="pill">Not signed in</span>`;
  return `<span class="pill">Opening…</span>`;
}
function shdr(sp, side) {
  const hand = HAND();
  const w = spotWidth();
  const narrow = hand || w < 560, tiny = hand || w < 440;
  const role = narrow || S.setup ? '' : `<span class="pill role">${esc(side ? sp.roleShort : sp.role)}</span>`;
  const status = tiny ? sp.short : sp.status;
  const exp = S.expanded === sp.id;
  return `<div class="shdr">${markOf(sp.id)}<span class="who">${esc(sp.name)}</span>${narrow ? '' : `<span class="site">${esc(sp.host)}</span>`}${signedPill(sp)}${role}
    <span class="sp"></span><span class="light"><span class="dot ${sp.light}"></span><span>${esc(status)}</span></span>
    <button class="ibtn" data-act="spot" data-op="reload" data-id="${sp.id}" title="Reload ${esc(sp.name)}'s page">${I.reload}</button>
    <button class="ibtn" data-act="spot" data-op="expand" data-id="${sp.id}" title="${exp ? 'Back to all three' : 'Give it the whole space'}">${exp ? I.shrink : I.expand}<span class="lb">${exp ? 'All three' : 'Expand'}</span></button>
    <button class="ibtn" data-act="spot" data-op="popout" data-id="${sp.id}" title="Open it in its own window">${I.pop}<span class="lb">Pop out</span></button>
    <button class="ibtn" data-act="more" data-id="${sp.id}" title="More">${I.more}</button></div>`;
}
function problemFor(id) {
  const j = S.job;
  return j && j.problem && j.problem.spot === id ? j.problem : null;
}
function sbody(sp) {
  const parts = [];
  const p = problemFor(sp.id);
  if (sp.pointing) {
    parts.push(`<div class="strip">${I.eye}<span><b>Click ${esc(sp.name)}'s message box</b> in its page below: the place you'd type. Trivet remembers it.</span><span class="sp"></span><div class="acts"><button class="btn sm ghost" data-act="spot" data-op="stoppoint" data-id="${sp.id}">Never mind</button></div></div>`);
  } else if (sp.stepped) {
    parts.push(`<div class="strip">${I.type}<span><b>You're typing in ${esc(sp.name)}.</b> Trivet waits for this spot until you give it back.</span><span class="sp"></span><div class="acts"><button class="btn sm p" data-act="spot" data-op="giveback" data-id="${sp.id}">Give it back to Trivet</button></div></div>`);
  } else if (p) {
    const box = p.kind === 'box' || p.kind === 'read' || p.kind === 'send';
    parts.push(`<div class="strip warn">${I.warn}<span><b>${box ? esc(sp.host) + ' changed.' : p.kind === 'limit' ? 'Plan limit.' : p.kind === 'signed-out' ? 'Signed out.' : 'Waiting.'}</b> ${esc(p.what)}</span><span class="sp"></span><div class="acts">
      ${box ? `<button class="btn sm p" data-act="store">Get the new page reader</button><button class="btn sm" data-act="spot" data-op="showbox" data-id="${sp.id}">Show me the box</button>` : ''}
      ${p.kind === 'signed-out' ? `<button class="btn sm p" data-act="spot" data-op="signin" data-id="${sp.id}">Sign in</button>` : ''}
      ${p.kind === 'limit' ? `<button class="btn sm" data-act="handmenu">Hand to…</button>` : ''}
      ${p.message ? `<button class="btn sm ghost" data-act="copy" data-text="msg">Copy the message</button>` : ''}
      <button class="btn sm ghost" data-act="job" data-op="retry">Try again</button></div></div>`);
  } else if (sp.deaf) {
    parts.push(`<div class="strip warn">${I.warn}<span><b>Trivet can't read ${esc(sp.host)}'s page.</b> Its page opened, but Trivet's reader there hasn't answered. Reload it; if that doesn't help, the site may have changed.</span><span class="sp"></span><div class="acts"><button class="btn sm p" data-act="spot" data-op="reload" data-id="${sp.id}">Reload</button><button class="btn sm" data-act="store">Get the new page reader</button></div></div>`);
  } else if (sp.limit && sp.signed) {
    parts.push(`<div class="strip warn">${I.warn}<span><b>${esc(sp.name)} has hit its plan's limit.</b> “${esc(sp.limit.slice(0, 120))}”</span><span class="sp"></span><div class="acts"><button class="btn sm" data-act="handmenu">Hand to…</button></div></div>`);
  }
  let hole = `<div class="hole" data-hole="${sp.id}"><span class="loading-msg">Opening ${esc(sp.host)}…</span></div>`;
  if (sp.popped) {
    hole = `<div class="cardwrap"><div class="sicard"><h3>${markOf(sp.id)}${esc(sp.name)} is in its own window</h3><p>Close that window, or bring it back here.</p><div class="row"><button class="btn p" data-act="spot" data-op="unpop" data-id="${sp.id}">Bring it back</button></div></div></div>`;
  } else if (sp.signed === false && !sp.signing) {
    const how = { claude: 'Use your Claude account; your claude.ai plan is what Trivet uses.', chatgpt: 'Use your OpenAI account; your ChatGPT plan is what Trivet uses.', grok: 'Use your X or xAI account; your grok.com plan is what Trivet uses.' }[sp.id];
    hole = `<div class="cardwrap"><div class="ghost-page"><i><b></b><b></b><b></b></i></div><div class="sicard"><h3>${markOf(sp.id)}${sp.skipped ? esc(sp.name) + ' is skipped for now' : 'Sign in to ' + esc(sp.name)}</h3>
      <p>Opens ${esc(sp.host)}'s own sign-in right here in this spot. ${how} No API bills.</p>
      <div class="row"><button class="btn p" data-act="spot" data-op="signin" data-id="${sp.id}">Sign in to ${esc(sp.name)}</button>${sp.skipped ? '' : `<button class="btn ghost" data-act="spot" data-op="skip" data-id="${sp.id}">Skip for now</button>`}</div></div></div>`;
  }
  parts.push(hole);
  // a sign-in or page that sits says so, with ways out (red flag 20; the owner, Dec 12: ChatGPT's sign-in froze)
  if (sp.stuck && sp.signed !== true && !sp.popped) {
    parts.push(`<div class="strip warn">${I.warn}<span><b>${esc(sp.host)} isn't moving.</b> ${sp.loading ? 'Its page has been loading for a while.' : 'Signing in is taking longer than it should.'} Reload it, or start over: that clears ${esc(sp.name)}'s sign-in data in Trivet only, then opens its page fresh.</span><span class="sp"></span><div class="acts">
      <button class="btn sm p" data-act="spot" data-op="reload" data-id="${sp.id}">Reload</button>
      <button class="btn sm" data-act="spot" data-op="signout" data-id="${sp.id}">Start over</button>
      <button class="btn sm" data-act="spot" data-op="popout" data-id="${sp.id}">Open in its own window</button>
      ${sp.signing ? `<button class="btn sm ghost" data-act="spot" data-op="cancel" data-id="${sp.id}">Cancel</button>` : ''}</div></div>`);
  }
  if (sp.signing && sp.signed !== true && !sp.popped) {
    parts.push(`<div class="strip info bottom">${I.info}<span>This is ${esc(sp.host)}'s own page. Trivet never sees your password.${HAND() ? '' : " If Google says this browser isn't allowed, use your email instead."}</span><span class="sp"></span><button class="btn sm ghost" data-act="spot" data-op="cancel" data-id="${sp.id}">Cancel</button></div>`);
  }
  return parts.join('');
}
function spotEl(sp, flex, side, idx) {
  const focus = sp.stepped || sp.signing || sp.pointing;
  return `<div class="spot ${focus ? 'focus' : ''} ${V.pad && V.tab === 'spots' && V.sel === idx ? 'pad-sel' : ''}" data-spot="${sp.id}" style="flex:${flex}">${shdr(sp, side)}<div class="sbody">${sbody(sp)}</div></div>`;
}
function sizes(side) {
  const s = (S.settings.sizes || {})[side ? 'side' : 'stacked'] || [1, 1, 1];
  const v = s.slice(0, 3).map((x) => +x || 1);
  // short screens, stacked: the busy spot gets the most room
  if (!side && SHORT()) spotsList().forEach((sp, i) => { if (sp.light === 'busy') v[i] = Math.max(v[i], 1.25); });
  return v;
}
function spotsArea() {
  const side = S.settings.layout !== 'stacked';
  const list = spotsList();
  if (S.expanded) {
    const sp = spot(S.expanded);
    if (sp) return `<div class="${side ? 'row3' : 'col'}" data-part="Your AIs">${spotEl(sp, 1, side, list.indexOf(sp))}</div>`;
  }
  const f = sizes(side);
  const div = side ? (i) => `<div class="divv" data-div="${i}"><i></i></div>` : (i) => `<div class="divh" data-div="${i}"><i></i></div>`;
  const inner = list.map((sp, i) => spotEl(sp, f[i], side, i) + (i < list.length - 1 ? div(i) : '')).join('');
  return side ? `<div class="row3 ${V.team ? 'tight' : ''}" data-part="Your AIs">${inner}</div>` : `<div class="col" data-part="Your AIs">${inner}</div>`;
}

/* ------------------------------------------------------------ the job bar */
function jbar() {
  const j = S.job;
  if (!j) {
    return `<div class="jbar" data-part="Job bar">${I.jobs}<span class="t" style="color:var(--muted-1);font-weight:500">No job yet. Tell the team what to do in the Team room.</span><span class="sp"></span>
      <button class="btn sm" data-act="team">${I.team}Team room</button><button class="btn sm p" data-act="newjob">${I.plus}Start a job</button></div>`;
  }
  const steps = HAND() ? '' : `<div class="steps">${j.steps.map((s, i) => `${i ? '<span class="ar">›</span>' : ''}<span class="st ${s.state === 'done' ? 'done' : s.state === 'now' ? 'now' : ''}">${s.state === 'done' ? I.check : s.state === 'now' ? '<span class="dot busy"></span>' : ''}${esc(s.name)}</span>`).join('')}</div>`;
  let st = '';
  if (j.problem) st = 'Paused: ' + (j.problem.kind === 'limit' ? 'a plan limit' : j.problem.kind === 'signed-out' ? 'signed out' : 'a page changed');
  else if (j.state === 'paused') st = 'Paused';
  else if (j.state === 'waiting') st = 'Waiting for you';
  else if (j.bar) st = HAND() ? j.bar.short : `${j.bar.text} · ${j.bar.min} min`;
  else if (j.next && j.next.length) st = j.next[0].ask ? 'Waiting for your yes' : j.next[0].held ? 'Held' : `Next: ${NAME[j.next[0].to]} in ${j.nextIn || 0} s`;
  const paused = j.state === 'paused';
  return `<div class="jbar" data-part="Job bar">${I.jobs}<span class="t" data-act="openjob" data-id="${j.id}" title="The job's page">Job ${j.id} · ${esc(j.title)}</span>${steps}
    <span class="sp"></span><span style="color:var(--muted-1);overflow:hidden;text-overflow:ellipsis">${esc(st)}</span>
    <button class="btn sm" data-act="team">${I.team}Team room</button>
    <button class="btn sm" data-act="job" data-op="${paused ? 'resume' : 'pause'}">${paused ? I.play + 'Go on' : I.pause + 'Pause'}</button>
    <button class="btn sm danger" data-act="job" data-op="stop">${I.stop}Stop</button></div>`;
}

/* ------------------------------------------------------------ the team room */
function feed(j) {
  const out = [];
  for (const e of j.events) {
    if (e.kind === 'you') {
      const to = (e.to || '').split(',').filter(Boolean).map((x) => NAME[x] || x).join(', ');
      out.push(`<div class="ev">${youMark()}<div class="tx"><div class="hd"><b>You</b><span style="color:var(--faint-1)">to ${esc(to)}</span><time>${esc(e.time)}</time></div><div class="sum">${esc(e.text)}</div></div></div>`);
    } else if (e.kind === 'answer') {
      out.push(`<div class="ev">${markOf(e.from)}<div class="tx"><div class="hd"><b>${NAME[e.from]}</b><time>${esc(e.time)}</time></div><div class="sum">${esc(e.text)}</div><div class="lnk"><span data-act="showchat" data-id="${e.from}" data-mid="${e.mid}" data-chat="${esc(e.chat)}">Show in chat</span><span data-act="full" data-at="${e.at}" data-from="${e.from}">Full answer</span>${e.files ? `<span data-act="openjob" data-id="${j.id}">See the change</span>` : ''}</div></div></div>`);
    } else if (e.kind === 'handoff') {
      out.push(`<div class="hand-off">${markOf(e.from)}${I.arrow}${markOf(e.to)}<div class="w"><b>${NAME[e.from]} → ${NAME[e.to]}:</b> ${esc(e.text)}</div></div>`);
    } else if (e.kind === 'saved') {
      out.push(`<div class="ev">${markOf(e.from)}<div class="tx"><div class="hd"><b>${NAME[e.from]}</b><span style="color:var(--faint-1)">code saved</span><time>${esc(e.time)}</time></div><div class="sum">${esc(e.text)}</div><div class="lnk"><span data-act="openjob" data-id="${j.id}">See the change</span></div></div></div>`);
    } else {
      out.push(`<div class="ev"><span class="mark" style="background:var(--panel-3);color:var(--muted-1)">${e.kind === 'problem' ? '!' : '·'}</span><div class="tx"><div class="hd"><b>${e.kind === 'problem' ? 'Trivet' : (NAME[e.from] || 'Trivet')}</b><time>${esc(e.time)}</time></div><div class="sum" style="color:var(--muted-1)">${esc(e.text)}</div></div></div>`);
    }
  }
  for (const [who, b] of Object.entries(j.busy || {})) {
    out.push(`<div class="ev">${markOf(who)}<div class="tx"><div class="hd"><b>${NAME[who]}</b><time>now</time></div><div class="sum" style="color:var(--muted-1)">${esc(b.doing || b.task)}… ${b.lines ? `reading as it comes (${b.lines} lines)` : 'Trivet typed it; waiting for the answer'}</div></div></div>`);
  }
  const n = (j.next || [])[0];
  if (n) {
    const from = NAME[n.from] || (n.from === 'you' ? 'You' : 'Trivet');
    const when = j.busy && Object.keys(j.busy).length ? `when ${Object.keys(j.busy).map((x) => NAME[x]).join(' and ')} finishes` : n.ask ? 'waiting for your yes' : n.held ? 'held' : `in ${j.nextIn || 0} s`;
    out.push(`<div class="next">${I.hand}<span>Next: <b style="color:var(--text-1)">${esc(from)} → ${NAME[n.to]}</b>: ${esc(n.task || 'your message')}, ${esc(when)}${n.ask && n.why ? `<br><span style="color:var(--faint-1)">${esc(n.why)}</span>` : ''}</span><span class="sp"></span>
      ${n.ask ? `<button class="btn sm p" data-act="job" data-op="send">Send it</button>` : ''}<button class="btn sm ghost" data-act="job" data-op="hold">${n.held ? 'Let it go' : 'Hold'}</button></div>`);
  }
  if (j.state === 'waiting' && j.why) out.push(`<div class="next">${I.info}<span>${esc(j.why)}</span></div>`);
  if (j.state === 'done') out.push(`<div class="next" style="border-style:solid;border-color:var(--good)">${I.check}<span><b style="color:var(--text-1)">Ready for you:</b> ${esc(j.summary)}</span><span class="sp"></span><button class="btn sm p" data-act="openjob" data-id="${j.id}">Job page</button></div>`);
  return out.join('');
}
function room() {
  const j = S.job;
  const list = spotsList();
  if (!V.to) V.to = [list[0] ? list[0].id : 'claude'];
  const chips = list.map((sp) => `<button class="chip ${V.to.length === 1 && V.to[0] === sp.id ? 'on' : ''}" data-act="to" data-id="${sp.id}">${sp.id === 'claude' ? markOf('claude', 14) + ' ' : ''}${esc(sp.name)}</button>`).join('') + `<button class="chip ${V.to.length === 3 ? 'on' : ''}" data-act="to" data-id="all">All three</button>`;
  const crew = list.map((sp) => `<div class="mem">${markOf(sp.id)}<b>${esc(sp.name)}</b><span class="role">${esc(sp.crew)}</span><span class="sp"></span><span class="light"><span class="dot ${sp.stepped ? '' : sp.light}" ${sp.stepped ? 'style="background:var(--acc)"' : ''}></span>${esc(sp.crewStatus)}</span></div>`).join('');
  const head = j ? `<div class="job">Job ${j.id} · ${esc(j.title)}</div><div class="meta">Started ${esc(j.startedText)} by you · step ${Math.min(j.steps.length, j.stepNow + 1)} of ${j.steps.length} · auto hand-off ${S.settings.autoHandOff ? 'on' : 'off'}${j.state === 'paused' ? ' · paused' : ''}</div>`
    : `<div class="job">No job yet</div><div class="meta">Type what you want done below; ${esc(NAME[V.to[0]] || 'the lead')} plans it and hands parts to the others.</div>`;
  const how = S.settings.howItWorks !== false && !HAND() ? `<div class="how"><h4>${I.info}How it works<span class="sp"></span><button data-act="howclose" title="Hide this">${I.x}</button></h4>
      Trivet <b>types into each chat's own message box</b>, like you would, and <b>reads the answer back off the page</b>. Code in an answer is saved to the job's branch as you${S.repo && S.repo.ok ? '' : ' (choose a checkout in Settings)'} and built in CI. Click into any chat to step in: Trivet waits for that spot until you give it back.</div>` : '';
  const saveto = !j ? `<div class="saveto">${I.folder}${S.repo && S.repo.ok ? `Code goes to <b>${esc(S.repo.name)}</b> on a new branch from <b>${esc(S.repo.branch)}</b>, as ${esc(S.repo.who || 'you')}` : 'Code in answers stays in the chats (no checkout chosen)'}<span class="sp"></span><button class="btn sm ghost" data-act="repo">${S.repo && S.repo.ok ? 'Change…' : 'Choose…'}</button></div>` : '';
  const paused = j && j.state === 'paused';
  return `<div class="room">
    <div class="rh"><h2>${I.team}Team room<span class="sp"></span>${j ? `<button class="ibtn" data-act="openjob" data-id="${j.id}">${I.jobs}<span class="lb">Job page</span></button>` : ''}<button class="ibtn" data-act="team" title="Close the team room">${I.x}</button></h2>${head}</div>
    <div class="crew">${crew}</div>
    <div class="feed" id="feed">${j ? feed(j) : `<div class="note2" style="margin:auto 0 0">Nothing yet. What you send starts a job: the lead plans it, hands parts to the others with a pause you can see (and Hold), and tells you when it's ready.</div>`}</div>
    ${how}
    <div class="rcomp">
      <div class="to">To:${chips}</div>
      ${saveto}
      <div class="inp"><textarea id="teamText" rows="1" placeholder="${j ? 'Tell the team something, or start a new job…' : 'What should the team do?'}">${esc(V.draft.team || '')}</textarea><button class="btn sm p" data-act="teamsend">${I.send}Send</button></div>
      <div class="row"><button class="btn sm" data-act="handmenu">${I.hand}Hand to…${I.down}</button><button class="btn sm" data-act="sendall">${I.all}${HAND() ? 'All three' : 'Send to all three'}</button><span class="sp"></span>
        ${j ? `<button class="btn sm" data-act="job" data-op="${paused ? 'resume' : 'pause'}">${paused ? I.play + 'Go on' : I.pause + 'Pause'}</button><button class="btn sm danger" data-act="job" data-op="stop">${I.stop}Stop</button>`
            : `<button class="btn sm" disabled title="No job is running">${I.pause}Pause</button><button class="btn sm danger" disabled title="No job is running">${I.stop}Stop</button>`}</div>
    </div></div>`;
}

/* ------------------------------------------------------------ first run: sign in */
function setupBar() {
  const list = spotsList();
  const n = list.filter((s) => s.signed === true).length;
  return `<div class="setup"><div class="logo" style="width:30px;height:30px">${I.flame}</div><div style="min-width:0"><h2>Set up your team</h2><div class="meta">Sign in to each AI on its own page. Trivet uses your plans, not API keys.</div></div><span class="sp"></span>
    <div class="prog">${list.map((s) => `<i class="${s.signed === true ? 'on' : s.signing ? 'mid' : ''}"></i>`).join('')}</div><span style="color:var(--muted-1);white-space:nowrap">${n} of 3 signed in</span>
    ${S.settings.setupDone ? `<button class="ibtn" data-act="setupdone" title="Close">${I.x}</button>` : ''}</div>`;
}
function sidePanel() {
  const list = spotsList();
  const row = (sp) => {
    let sub, btn;
    if (sp.signed === true) { sub = `Signed in at ${sp.host}`; btn = `<button class="btn sm ghost" data-act="signout" data-id="${sp.id}">Sign out</button>`; }
    else if (sp.signing) { sub = `Signing in on ${sp.host}…`; btn = `<button class="btn sm ghost" data-act="spot" data-op="cancel" data-id="${sp.id}">Cancel</button>`; }
    else if (sp.signed === false) { sub = sp.skipped ? 'Skipped for now' : 'Not signed in yet'; btn = `<button class="btn sm p" data-act="spot" data-op="signin" data-id="${sp.id}">Sign in</button>`; }
    else { sub = `Opening ${sp.host}…`; btn = `<button class="btn sm ghost" disabled title="Its page is still opening">Sign in</button>`; }
    return `<div class="sirow">${markOf(sp.id)}<div class="tx"><b>${esc(sp.name)}</b><span>${esc(sub)}</span></div>${btn}</div>`;
  };
  const ready = list.filter((s) => s.signed === true);
  const side = S.settings.layout !== 'stacked';
  const first = ready[0];
  return `<div class="side">
    <div class="card"><h3>Your three spots</h3>${list.map(row).join('')}
      <div class="note2">${side ? 'Left to right' : 'Top to bottom'} is the order they show in. Change it in Settings › Hearth › Trivet.</div></div>
    <div class="card"><h3>Good to know</h3><div class="note2">
      <b>Your sign-ins stay on this PC</b>, in Trivet's own browser storage, and are remembered after a restart.<br><br>
      <b>Each AI's limits still apply</b>: if one hits its plan's limit, Trivet says so and lets you hand the job to another.${HAND() ? '' : `<br><br><b>Only one AI?</b> That's fine: you can start with whatever is signed in and add the rest later.`}</div></div>
    <div class="card" style="margin-top:auto"><div class="note2">${ready.length >= 2 ? `${ready.map((s) => s.name).join(' and ')} are ready.` : `Start the team needs two AIs signed in. ${first ? esc(first.name) + ' is ready now.' : 'None is signed in yet.'}`}</div>
      <div class="row">${first ? `<button class="btn ghost" data-act="setupsolo" data-id="${first.id}">Start with ${esc(first.name)} only</button>` : `<button class="btn ghost" disabled title="Sign in to one AI first">Start with one</button>`}<span class="sp"></span>
      <button class="btn ${ready.length >= 2 ? 'p' : 'dis'}" ${ready.length >= 2 ? 'data-act="setupdone"' : 'disabled'} title="${ready.length >= 2 ? 'Work as a team' : 'Sign in to at least two AIs to work as a team'}">Start the team</button></div></div>
  </div>`;
}

/* ------------------------------------------------------------ controller hints (handhelds, the TV, Game Mode) */
function hints(list) {
  if (!(S.gameMode || V.pad)) return '';
  return `<div class="hints">${list.map(([g, t]) => `<span><span class="g ${g.length > 1 ? 'w' : ''}">${g}</span>${t}</span>`).join('')}</div>`;
}

/* ------------------------------------------------------------ Jobs */
function jobsPage() {
  if (V.jobOpen != null) return jobPage();
  const js = S.jobs;
  const pill = (st) => ({ done: '<span class="pill good">Ready for you</span>', running: '<span class="pill warn">Running</span>', paused: '<span class="pill">Paused</span>', waiting: '<span class="pill acc">Waiting for you</span>', stopped: '<span class="pill">Stopped</span>', approved: '<span class="pill good">Approved</span>' }[st] || `<span class="pill">${esc(st)}</span>`);
  return `<div class="jp"><div class="jp-h"><div style="min-width:0;flex:1"><h1>Jobs</h1><div class="meta">Every job the team has had, newest first. Each AI's whole conversation stays in its own chat.</div></div><button class="btn p" data-act="newjob">${I.plus}New job</button></div>
    ${js.length ? `<div class="jlist">${js.map((j) => `<button class="jcard" data-act="openjob" data-id="${j.id}"><div class="tx"><b>Job ${j.id} · ${esc(j.title)}</b><span>${esc(j.started)}${j.finished ? ' · finished ' + esc(j.finished) : ''} · ${j.ais.length} AI${j.ais.length === 1 ? '' : 's'} · ${j.handOffs} hand-off${j.handOffs === 1 ? '' : 's'}${j.summary ? ' · “' + esc(j.summary) + '”' : ''}</span></div>${pill(j.state)}</button>`).join('')}</div>`
      : `<div class="empty"><div><b>No jobs yet</b>Start one in the Team room: say what you want done, and the lead plans it.<br><br><button class="btn p" data-act="newjob">${I.plus}Start a job</button></div></div>`}
  </div>` + hints([['A', 'Open'], ['Y', 'New job'], ['B', 'Back']]);
}
function jobPage() {
  const j = V.job;
  if (!j) return `<div class="jp"><div class="jp-h"><button class="btn ghost sm" data-act="alljobs">${I.back}All jobs</button><h1>Job ${V.jobOpen}</h1></div><div class="empty"><div>${V.jobLoading ? 'Reading the job…' : 'That job isn\'t there anymore.'}</div></div></div>`;
  const ck = I.check;
  const nm = (id) => NAME[id] || (id === 'you' ? 'You' : 'Trivet');
  const ais = (j.ais || []).length;
  const done = j.state === 'done' || j.state === 'approved';
  const meta = `Started ${esc(j.startedText)}${j.finishedText ? ' · finished ' + esc(j.finishedText) : ''} · ${ais} AI${ais === 1 ? '' : 's'} · ${j.hand_offs} hand-off${j.hand_offs === 1 ? '' : 's'} · ${j.branch && j.branch.merged ? 'merged, nothing released' : 'nothing released'}`;
  const statePill = { done: `<span class="pill good">${ck}Ready for you</span>`, approved: `<span class="pill good">${ck}Approved</span>`, running: '<span class="pill warn">Running</span>', paused: '<span class="pill">Paused</span>', waiting: '<span class="pill acc">Waiting for you</span>', stopped: '<span class="pill">Stopped</span>' }[j.state] || '';
  const plan = j.steps.filter((s, i) => !(i === 0 && s.name === 'Plan' && j.steps.length > 1)).map((s) => `<div class="pl"><span class="ck" style="${s.state === 'done' ? '' : s.state === 'now' ? 'background:var(--warn-soft);color:var(--warn)' : 'background:var(--panel-2);color:var(--faint-1)'}">${s.state === 'done' ? ck : s.state === 'now' ? '<span class="dot busy" style="box-shadow:none"></span>' : ''}</span><div>${esc(s.name)}${s.what ? ': ' + esc(s.what) : ''}<div class="who">${esc(nm(s.who))}${s.at ? ' · ' + esc(clockOf(s.at)) : ''}</div></div></div>`).join('');
  const lead = j.lead;
  const rows = [];
  for (const e of j.events) {
    if (e.kind === 'you') rows.push({ t: e.clock, who: (e.to || '').split(',')[0] || lead, d: `You gave the job to ${esc((e.to || '').split(',').map(nm).join(', '))}`, sub: esc(e.text) });
    else if (e.kind === 'handoff') rows.push({ t: e.clock, who: e.to, d: `${esc(nm(e.from))} → ${esc(nm(e.to))}: ${esc(e.text)}`, sub: '' });
    else if (e.kind === 'answer') { const r = rows.slice().reverse().find((x) => x.who === e.from && !x.sub2); if (r) { r.sub2 = esc(e.text); r.mid = e.mid; r.chat = e.chat; } else rows.push({ t: e.clock, who: e.from, d: `${esc(nm(e.from))}: “${esc(e.text)}”`, sub: '', mid: e.mid, chat: e.chat }); }
    else if (e.kind === 'note' && e.from !== 'trivet' && e.from !== 'you') rows.push({ t: e.clock, who: e.from, d: esc(e.text), sub: '' });
  }
  const tl = rows.map((r) => `<div class="tr"><time>${esc((r.t || '').replace(/ (am|pm)$/, ''))}</time>${markOf(r.who)}<span class="d">${r.d}${!HAND() && (r.sub2 || r.sub) ? `<small>${r.sub2 || r.sub}</small>` : ''}</span><a data-act="showchat" data-id="${r.who}" data-mid="${r.mid || 0}" data-chat="${esc(r.chat || '')}">Show in chat</a></div>`).join('');
  const b = j.branch;
  let branch;
  if (b) {
    const ci = j.ci || {};
    const ciPill = ci.known ? (ci.status === 'success' ? `<span class="pill good">${ck}CI green</span>` : ci.status === 'running' ? '<span class="pill warn">CI building</span>' : `<span class="pill bad">CI ${esc(ci.status)}</span>`) : '<span class="pill">CI: can\'t tell</span>';
    const files = (j.changes || []).slice(0, HAND() ? 4 : 8).map((f) => `<div class="fl"><span class="pth">${esc(f.path)}</span><span class="add">+${f.add}</span><span class="del">−${f.del}</span></div>`).join('') || '<div class="note2">No files saved yet.</div>';
    branch = `<div class="card"><h3>${I.branch}Branch and files${ciPill}</h3>
      <div class="br"><span class="mono">${esc(b.branch)}</span><span style="color:var(--faint-1)">from</span><span class="mono">${esc(b.base)}</span><span style="color:var(--muted-1)">· ${esc(j.repoName || '')} · ${b.commits.length} commit${b.commits.length === 1 ? '' : 's'} as ${esc(b.who)}</span></div>
      <div class="files">${files}</div>
      <div class="br" style="color:var(--muted-1)">${ci.known ? `${esc(ci.name)} · ${esc(ci.status)}` : esc(ci.why || '')}${b.error ? ' · ' + esc(b.error) : ''}<span class="sp"></span>${j.web ? `<button class="btn sm ghost" data-act="open" data-url="${esc(j.web)}">${I.link}Open on GitHub</button>` : `<button class="btn sm ghost" disabled title="${b.remote ? 'Its remote isn\'t on GitHub' : 'This checkout has no remote'}">${I.link}Open on GitHub</button>`}</div></div>`;
  } else {
    branch = `<div class="card"><h3>${I.branch}Branch and files</h3><div class="note2">Code wasn't saved for this job: no checkout was chosen when it started. Every answer is still in each AI's own chat. Choose a checkout for the next job:</div><div class="row"><button class="btn sm" data-act="repo">${I.folder}Choose a checkout…</button></div></div>`;
  }
  const ci = j.ci || {};
  const pic = V.ciPic[j.id];
  const fromCi = `<div class="card" style="flex:1"><h3>From CI</h3><div class="preview">${pic && pic.src ? `<img class="cipic" src="${pic.src}" alt="CI's picture">` : ''}<div class="note2">${pic && pic.src ? `${esc(pic.name || 'CI\'s picture')}, from the branch's CI run. <b>Needs testing on a device</b> before it's called done.` : !b ? 'No branch, so no CI for this job.' : !ci.known ? esc(ci.why || 'No CI run seen for this branch yet.') : pic && pic.src === null ? 'This CI run made no picture.' : 'Looking for a picture from CI…'}</div></div>${ci.url ? `<div class="row"><button class="btn sm ghost" data-act="open" data-url="${esc(ci.url)}">${I.link}Open the run</button></div>` : ''}</div>`;
  const checks = (j.checks || []).map((c) => `<div class="${c.ok === false ? 'no' : c.ok == null ? 'unk' : ''}" title="${esc(c.why || '')}">${c.ok === false ? I.x : c.ok == null ? I.q : ck}<span>${esc(c.label)}${c.ok === false && c.why ? ': ' + esc(c.why) : ''}</span></div>`).join('');
  const rules = `<div class="card"><h3>House rules check</h3>${checks ? `<div class="rules">${checks}</div>` : '<div class="note2">Trivet checks the rules on the job\'s branch; this job has none.</div>'}</div>`;
  const sendTo = V.draft.sendTo || lead;
  const canApprove = done || j.state === 'waiting';
  const approveNote = b ? (['main', 'master'].includes(b.base) ? `Trivet never merges into ${esc(b.base)}.` : `Merges into ${esc(b.base)}. Doesn't release anything.`) : 'Marks the job done. There\'s no branch to merge.';
  return `<div class="jp">
    <div class="jp-h"><button class="btn ghost sm" data-act="alljobs">${I.back}All jobs</button><div style="min-width:0;flex:1"><h1>Job ${j.id} · ${esc(j.title)}</h1><div class="meta">${meta}</div></div>${statePill}</div>
    <div class="grid">
      <div class="colm">
        <div class="card"><h3>The plan<span class="pill">by ${esc(nm(lead))}</span></h3><div class="plan">${plan}</div></div>
        <div class="card" style="flex:1"><h3>Who did what</h3><div class="tl">${tl || '<div class="note2">Nothing yet.</div>'}</div>
          ${HAND() ? '' : `<div class="note2" style="margin-top:auto">The whole conversation stays in each AI's own chat, on your account.</div><div class="row">${(j.ais || []).map((a) => `<button class="btn sm ghost" data-act="showchat" data-id="${a}" data-mid="0" data-chat="${esc((j.chats || {})[a] || '')}">${markOf(a, 16)}Open ${NAME[a]}'s chat</button>`).join('')}</div>`}</div>
      </div>
      <div class="colm">${branch}${fromCi}${rules}</div>
    </div>
    <div class="act"><button class="btn p" ${canApprove && !(b && ['main', 'master'].includes(b.base)) && j.state !== 'approved' ? `data-act="approve" data-id="${j.id}"` : `disabled title="${j.state === 'approved' ? 'Already approved' : !canApprove ? 'The team is still working on it' : 'Trivet never merges into main'}"`}>${ck}Approve</button><span class="note" style="max-width:${HAND() ? 190 : 300}px">${approveNote}</span>
      <div class="sendback"><div class="inp"><input id="sendBack" placeholder="What should change? (sent with Send back)" value="${esc(V.draft.sendBack || '')}"><button class="sel" data-act="sendtomenu">to ${esc(NAME[sendTo])}${I.down}</button></div><button class="btn" data-act="sendback" data-id="${j.id}">${I.back}Send back</button></div></div>
  </div>` + hints([['A', 'Approve'], ['X', 'Send back'], ['Y', 'Type what to change'], ['LB/RB', 'Plan · Files'], ['B', 'All jobs']]);
}
function clockOf(ms) { const d = new Date(ms); let h = d.getHours(); const m = String(d.getMinutes()).padStart(2, '0'); const ap = h >= 12 ? 'pm' : 'am'; h = h % 12 || 12; return `${h}:${m} ${ap}`; }

/* ------------------------------------------------------------ Settings › Hearth › Trivet */
const NAV = [['sys', 'System', 'system'], ['link', 'Bluetooth & devices', 'bluetooth'], ['link', 'Network & internet', 'network'], ['edit', 'Personalization', 'personalization'], ['all', 'Apps', 'apps'], ['team', 'Accounts', 'accounts'], ['gear', 'Gaming', 'gaming']];
const NAV_H = [['flame', 'Game Mode', 'gamemode'], ['sys', 'Remote play & desktop', 'remote'], ['link', 'Your devices', 'link'], ['info', 'AI', 'ai'], ['jobs', 'Hearth Store', 'store'], ['warn', 'Help & logs', 'help']];
function settingsPage() {
  const s = S.settings;
  const it = (ic, t, page) => `<button class="it" data-act="settingsapp" data-page="${page}" title="Opens Hearth Settings › ${esc(t)}">${I[ic]}${t}</button>`;
  const q = V.search.trim().toLowerCase();
  const sr = (b, sub, ctl, words = '') => (q && !(b + ' ' + sub + ' ' + words).toLowerCase().includes(q)) ? '' : `<div class="sr"><div class="tx"><b>${b}</b><span>${sub}</span></div>${ctl}</div>`;
  const pick = (i) => { const id = s.spots[i]; return `<button class="sel" data-act="spotpick" data-i="${i}">${markOf(id, 16)} ${NAME[id]}${I.down}</button>`; };
  const list = spotsList();
  const signed = list.filter((x) => x.signed === true).map((x) => x.host);
  const out = list.filter((x) => x.signed === false).map((x) => x.host);
  const acc = signed.length === 3 ? 'claude.ai, chatgpt.com and grok.com signed in' : signed.length ? `${signed.join(' and ')} signed in${out.length ? '; ' + out.join(' and ') + ' not' : ''}` : out.length ? 'None signed in yet' : 'Checking each site…';
  const ask = s.askBefore === 'nobody' ? 'Nobody' : s.askBefore === 'everyone' ? 'Everyone' : NAME[s.askBefore];
  const card = (title, rows, extra = '') => { const r = rows.join(''); return r ? `<div class="card"${extra}><h3>${title}</h3>${r}</div>` : ''; };
  const hand = HAND();
  const left = [
    card(`Spots, ${s.layout === 'stacked' ? 'top to bottom' : 'left to right'}`, [
      sr(s.layout === 'stacked' ? 'Top spot' : 'Left spot', 'Leads: plans the job and reviews', pick(0), 'lead claude chatgpt grok order'),
      sr('Middle spot', 'Gets the code jobs first', pick(1), 'code order'),
      sr(s.layout === 'stacked' ? 'Bottom spot' : 'Right spot', 'Gets the tests and checks', pick(2), 'tests order'),
      sr('Accounts', esc(acc), `<button class="btn sm ghost" data-act="signinout">Sign in or out…</button>`, 'sign in out account claude.ai chatgpt.com grok.com'),
    ]),
    card('Working together', [
      sr('Hand off by itself', 'When one AI finishes, the next gets its part without asking you', sw(s.autoHandOff, 'toggle', 'data-key="autoHandOff"'), 'auto automatic'),
      sr('Ask me before hand-offs to', 'Pauses first and shows you the message', `<button class="sel" data-act="askmenu">${esc(ask)}${I.down}</button>`, 'ask confirm'),
      sr('Most hand-offs per job', 'Then it stops and asks you', `<button class="sel" data-act="maxmenu">${s.maxHandOffs}${I.down}</button>`, 'limit max'),
      sr('When I type in a chat', 'Trivet waits for that spot until I give it back', sw(s.waitWhileTyping, 'toggle', 'data-key="waitWhileTyping"'), 'step in typing wait'),
    ]),
    hand && !q ? '' : card('Spots and chats', [
      sr('Layout', 'How the three chats sit', `<button class="sel" data-act="layoutmenu">${s.layout === 'stacked' ? 'Stacked' : 'Side by side'}${I.down}</button>`, 'side by side stacked parallel'),
      sr('Spot sizes', 'Remembered as you drag the dividers', `<button class="btn sm ghost" data-act="even">Make them even</button>`, 'size divider even'),
      sr('Popped-out spots', 'Open as their own window, on the screen you left them', `<button class="sel" data-act="popmenu">${s.popOut === 'beside' ? 'Next to Trivet' : 'Remember where'}${I.down}</button>`, 'pop out window'),
      sr('Each job gets a new chat', 'Starts a fresh conversation in each AI so old jobs don\'t mix in', sw(s.newChatPerJob, 'toggle', 'data-key="newChatPerJob"'), 'new chat fresh'),
      sr('Clear sign-ins and chats on this PC', 'Signs all three out of Trivet. Your chats stay on each AI\'s site', `<button class="btn sm danger" data-act="clear">Clear…</button>`, 'clear sign out cookies reset'),
    ]),
  ].join('');
  const rulesFrom = s.rulesFrom ? s.rulesFrom.replace(/^.*\/([^/]+)\/CLAUDE\.md$/, '$1 CLAUDE.md') : 'hearth-os CLAUDE.md';
  const rulesShown = hand && !V.allRules ? s.rules.slice(0, 4) : s.rules;
  const ruleRows = rulesShown.map((r, i) => `<div draggable="true" data-rule="${i}"><span class="grip" title="Drag to change the order">⋮⋮</span><span>${esc(r)}</span><span class="x" data-act="ruledel" data-i="${i}" title="Remove this rule" role="button" tabindex="0">${I.x}</span></div>`).join('');
  const rulesCard = (!q || 'house rules claude.md'.includes(q) || s.rules.some((r) => r.toLowerCase().includes(q))) ? `<div class="card"><h3>House rules, sent with every job<span class="pill">from ${esc(rulesFrom)}</span></h3>
      <div class="rlist" id="rlist">${ruleRows}${hand && !V.allRules && s.rules.length > 4 ? `<div style="color:var(--muted-1);cursor:pointer" data-act="allrules">+ ${s.rules.length - 4} more</div>` : ''}${V.ruleAdd ? `<div><span class="grip">⋮⋮</span><input id="ruleNew" placeholder="A new rule, in plain words (Enter to add)"><span class="x" data-act="ruleaddno" role="button" tabindex="0">${I.x}</span></div>` : ''}</div>
      <div class="row"><button class="btn sm" data-act="ruleadd">${I.plus}Add a rule</button><button class="btn sm ghost" data-act="rulesread">${I.reload}Read CLAUDE.md again</button><span class="sp"></span><span style="color:var(--faint-1);font-size:calc(12px * var(--ts, 1));align-self:center">${S.rulesUpdated ? 'Updated ' + esc(S.rulesUpdated) : 'As the mockups had them'}</span></div></div>` : '';
  const prob = S.job && S.job.problem && ['box', 'read', 'send'].includes(S.job.problem.kind) ? S.job.problem : null;
  const pSite = prob ? spot(prob.spot) : null;
  const warn = prob ? `<div class="warncard"><div class="h">${I.warn}${esc(pSite ? pSite.host : prob.spot)} changed</div><p>${esc(prob.what)} A new page reader comes as a Hearth Store update of Trivet; Show me the box lets you point at it once instead.</p>
      <div class="row"><button class="btn sm p" data-act="store">Get the new page reader</button><button class="btn sm" data-act="spot" data-op="showbox" data-id="${prob.spot}">Show me the box</button>${hand ? '' : `<button class="btn sm ghost" data-act="copy" data-text="msg" ${prob.message ? '' : 'disabled title="No message is waiting"'}>Copy the message</button>`}</div></div>`
    : `<div class="warncard"><div class="h">${I.warn}Example: chatgpt.com changed</div><p>Trivet can't find ChatGPT's message box, so the hand-off to it is waiting. Your message is saved. A new page reader comes as a Hearth Store update of Trivet; Show me the box lets you point at it once instead.</p>
      <div class="row"><button class="btn sm p" data-act="store">Get the new page reader</button><button class="btn sm" disabled title="Nothing to point at: no site has changed">Show me the box</button>${hand ? '' : '<button class="btn sm ghost" disabled title="No message is waiting">Copy the message</button>'}</div></div>`;
  const ago = (t) => { if (!t) return 'not checked yet'; const m = Math.round((S.now - t) / 60000); return 'checked ' + (m < 1 ? 'just now' : m === 1 ? '1 min ago' : m < 60 ? m + ' min ago' : Math.round(m / 60) + ' h ago'); };
  const readers = list.map((x) => { const ok = x.checkOk; const dot = ok === true ? 'idle' : ok === false ? 'bad' : 'off'; const what = x.checked ? x.checkWhy : (x.signed === true ? (x.boxOk ? 'works' : x.boxOk === false ? "can't find the message box" : 'opening') : x.signed === false ? 'signed out' : 'opening'); return `<div><span class="dot ${x.checked ? dot : (x.boxOk ? 'idle' : x.signed === false ? 'off' : 'off')}"></span>${esc(x.host)}<span class="r">${esc(what)} · ${x.checked ? ago(x.checked) : 'live'}</span></div>`; }).join('');
  const sitesCard = (!q || 'site changes page reader box check'.includes(q)) ? `<div class="card"><h3>When a site changes</h3>
      <div class="note2">If Trivet can't find a chat's message box or read its answer, it <b>stops that hand-off, keeps the job paused and tells you plainly</b>. Nothing typed is lost.</div>
      ${warn}<div class="readers">${readers}</div>
      <div class="row"><button class="btn sm ghost" data-act="check">${I.reload}Check all three now</button><span class="sp"></span><span style="color:var(--faint-1);font-size:calc(12px * var(--ts, 1));align-self:center">Page readers ${S.readersSerial}</span></div></div>` : '';
  const repo = S.repo || {};
  const codeCard = (!q || 'code git branch checkout saved commit folder repo'.includes(q)) ? `<div class="card"><h3>${I.branch}Where jobs' code is saved</h3>
      ${sr('Checkout', repo.ok ? `${esc(repo.path)} · on ${esc(repo.branch)} · commits as ${esc(repo.who || '(no name set)')}` : esc(repo.why || 'None: code stays in the chats'), `<div class="row"><button class="btn sm ghost" data-act="repo">${I.folder}${repo.ok ? 'Change…' : 'Choose…'}</button>${repo.ok ? `<button class="btn sm ghost" data-act="repoclear">Don't save code</button>` : ''}</div>`, 'git checkout repo folder')}
      <div class="note2">Each job gets its own branch in Trivet's own working folder (your checkout isn't touched), committed by git with the name set there. Sending it to GitHub uses that checkout's own sign-in; Trivet never sees a password or token. Approve never merges into main.</div></div>` : '';
  const none = q && !left && !rulesCard && !sitesCard && !codeCard;
  return `<div class="set">
    <div class="nav"><label class="srch">${I.search}<input id="setSearch" placeholder="Find a setting" value="${esc(V.search)}"></label>
      ${NAV.slice(0, hand ? 5 : 7).map(([ic, t, p]) => it(ic, t, p)).join('')}
      <div class="gh">Hearth</div>${NAV_H.slice(0, hand ? 4 : 6).map(([ic, t, p]) => it(ic, t, p)).join('')}<button class="it on" data-act="tab" data-tab="settings">${I.spots}Trivet</button></div>
    <div class="pane"><div class="crumb"><span>Hearth ›</span> Trivet</div>
      ${none ? `<div class="empty"><div><b>Nothing in Trivet matches “${esc(V.search)}”</b><button class="btn sm" data-act="settingsapp" data-page="${esc(V.search)}">Search all of Settings</button></div></div>` : `<div class="pgrid"><div class="colm">${left}</div><div class="colm">${rulesCard}${sitesCard}${codeCard}</div></div>`}
    </div></div>` + hints([['A', 'Select'], ['LB/RB', 'Section'], ['Y', 'Search'], ['B', 'Back']]);
}

/* ------------------------------------------------------------ menus and dialogs */
function menuHtml() {
  const m = V.menu;
  if (!m) return '';
  const items = m.items.map((x) => x === '-' ? '<hr>' : x.why ? `<div class="why">${esc(x.why)}</div>` : `<button class="${x.on ? 'on' : ''}" data-mi="${x.k}" ${x.dis ? `disabled title="${esc(x.dis)}"` : ''}>${x.icon ? I[x.icon] : ''}${x.mark ? markOf(x.mark, 16) : ''}${esc(x.t)}${x.on ? ' ✓' : ''}</button>`).join('');
  return `<div class="menu" id="menu" style="left:${m.x}px;top:${m.y}px">${items}</div>`;
}
function dlgHtml() {
  const d = V.dlg;
  if (!d) return '';
  if (d.kind === 'clear') return `<div class="scrim" data-act="dlgclose"><div class="dlg" data-stop="1"><h3>${I.warn}Clear sign-ins and chats on this PC?</h3><p>Trivet signs all three out and forgets what their pages kept on this PC (cookies, storage). Your conversations stay on each AI's own site, and your jobs stay in Trivet. You'll sign in again next time.</p><div class="row"><button class="btn ghost" data-act="dlgclose">Keep them</button><button class="btn danger" data-act="clearyes">Clear all three</button></div></div></div>`;
  if (d.kind === 'answer') return `<div class="scrim" data-act="dlgclose"><div class="dlg" data-stop="1" style="width:min(900px,94vw);height:80vh"><h3>${markOf(d.from)}${esc(NAME[d.from])}'s answer<span class="sp"></span><button class="ibtn" data-act="dlgclose">${I.x}</button></h3><pre>${esc(d.text || 'Reading…')}</pre><div class="row"><button class="btn sm ghost" data-act="copy" data-text="answer">Copy</button><button class="btn sm" data-act="dlgclose">Close</button></div></div></div>`;
  if (d.kind === 'error') return `<div class="scrim" data-act="dlgclose"><div class="dlg" data-stop="1"><h3>${I.warn}${esc(d.title || 'That didn\'t work')}</h3><p>${esc(d.text)}</p><div class="row">${d.retry ? `<button class="btn" data-act="dlgretry">Try again</button>` : ''}<button class="btn p" data-act="dlgclose">OK</button></div></div></div>`;
  return '';
}
function openMenu(el, items, onPick) {
  const r = el.getBoundingClientRect();
  const w = 240;
  const x = Math.max(8, Math.min(innerWidth - w - 8, r.right - w));
  const h = items.length * 34 + 12;
  const y = r.bottom + h + 8 < innerHeight ? r.bottom + 4 : Math.max(8, r.top - h - 4);
  V.menu = { x, y, items, onPick, w, h };
  render();
  const first = $('#menu button:not(:disabled)');
  if (first && V.pad) first.focus();
}

/* ------------------------------------------------------------ the whole page */
function render() {
  if (!S) return;
  const app = $('#app');
  // keep what's being typed and where the focus is
  const act = document.activeElement;
  const actId = act && act.id;
  const selS = act && act.selectionStart, selE = act && act.selectionEnd;
  for (const id of ['teamText', 'sendBack', 'ruleNew', 'setSearch']) { const e = document.getElementById(id); if (e) V.draft[id === 'teamText' ? 'team' : id === 'sendBack' ? 'sendBack' : id] = e.value; }
  const feedEl = $('#feed'); const atBottom = !feedEl || feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < 40;
  const padFocus = act && act.dataset && (act.dataset.act || act.dataset.mi) ? [act.dataset.act, act.dataset.id, act.dataset.op, act.dataset.mi, act.dataset.key, act.dataset.i, act.dataset.page, act.dataset.tab].join('|') : null;
  document.documentElement.classList.toggle('hand', HAND());
  let body;
  if (V.tab === 'jobs') body = jobsPage();
  else if (V.tab === 'settings') body = settingsPage();
  else {
    const setup = S.setup;
    const hintsList = V.team ? [['LB/RB', 'Next spot'], ['A', 'Select'], ['Y', 'Type to the team'], ['X', 'Close team room'], ['Start', 'Pause all'], ['B', 'Back']]
      : setup ? [['A', 'Select'], ['X', 'Sign in'], ['Y', 'Keyboard'], ['LB/RB', 'Next spot'], ['B', 'Back']]
      : [['LB/RB', 'Next spot'], ['A', 'Select'], ['Y', 'Type to the team'], ['X', 'Team room'], ['☰', 'Settings'], ['B', 'Back']];
    body = (setup ? setupBar() : '') + `<div class="body">${spotsArea()}${V.team ? room() : setup ? sidePanel() : ''}</div>` + (setup || V.team ? '' : jbar()) + hints(hintsList);
  }
  app.innerHTML = edges() + tbar() + body + menuHtml() + dlgHtml() + (V.said || S.said ? `<div class="toast">${I.info}<span>${esc(V.said || S.said)}</span><button class="ibtn" data-act="saidclose">${I.x}</button></div>` : '');
  const nf = $('#feed'); if (nf && atBottom) nf.scrollTop = nf.scrollHeight;
  if (actId) { const e = document.getElementById(actId); if (e) { e.focus(); try { if (selS != null) e.setSelectionRange(selS, selE); } catch (x) { /* not a text box */ } } }
  else if (padFocus) { const e = Array.from(app.querySelectorAll('[data-act],[data-mi]')).find((x) => [x.dataset.act, x.dataset.id, x.dataset.op, x.dataset.mi, x.dataset.key, x.dataset.i, x.dataset.page, x.dataset.tab].join('|') === padFocus); if (e) e.focus(); }
  const ta = $('#teamText'); if (ta) grow(ta);
  wireRules();
  if (window.__hearthEdit) window.__hearthEdit.again();   // Edit layout's places first (hearth-apptheme/edit.js), then the chats'
  layout();
}
function grow(t) { t.style.height = 'auto'; t.style.height = Math.min(160, t.scrollHeight) + 'px'; }

/* the chats' places: measured here, sent to Trivet, which puts each chat's own page there */
let lastRects = '';
function layout() {
  if (!S) return;
  const rects = {};
  const over = [];
  const m = $('#menu'); if (m) over.push(m.getBoundingClientRect());
  const dlg = !!V.dlg || !!(window.__hearthEdit && window.__hearthEdit.editing());   // (the chats step aside while the layout is edited)
  for (const sp of spotsList()) {
    const h = document.querySelector(`.hole[data-hole="${sp.id}"]`);
    let r = { x: 0, y: 0, w: 0, h: 0, show: false };
    if (h && V.tab === 'spots' && !dlg) {
      const b = h.getBoundingClientRect();
      const hit = over.some((o) => !(o.right < b.left || o.left > b.right || o.bottom < b.top || o.top > b.bottom));
      r = { x: Math.round(b.left), y: Math.round(b.top), w: Math.round(b.width), h: Math.round(b.height), show: !hit };
    }
    rects[sp.id] = r;
  }
  const k = JSON.stringify(rects) + V.tab;
  if (k === lastRects) return;
  lastRects = k;
  call('layout', { rects, page: V.tab }).catch(() => {});
}
new ResizeObserver(() => { lastRects = ''; layout(); }).observe(document.documentElement);
addEventListener('resize', () => { render(); });
addEventListener('hearth-edit', () => { lastRects = ''; layout(); });

/* ------------------------------------------------------------ what clicks do */
function say(t) { V.said = t; render(); clearTimeout(say.t); say.t = setTimeout(() => { V.said = ''; render(); }, 6000); }
function fail(e, retry) { V.dlg = { kind: 'error', text: String(e && e.message || e), retry }; render(); }
async function act(el, ev) {
  const a = el.dataset.act;
  const id = el.dataset.id;
  try {
    switch (a) {
      case 'tab': V.tab = el.dataset.tab === 'team' ? 'spots' : el.dataset.tab; if (el.dataset.tab === 'team') V.team = true; if (V.tab === 'jobs' && el.dataset.tab === 'jobs') { V.jobOpen = null; } render(); break;
      case 'win': await call('win', { op: el.dataset.op }); break;
      case 'spot': await call('spot', { id, op: el.dataset.op }); if (el.dataset.op === 'signin' && V.tab !== 'spots') { V.tab = 'spots'; render(); } break;
      case 'more': {
        const sp = spot(id); if (!sp) break;
        const i = spotsList().indexOf(sp);
        const side = S.settings.layout !== 'stacked';
        openMenu(el, [
          { k: 'newchat', t: 'Start a new chat', icon: 'plus' },
          { k: 'home', t: `Go to ${sp.host}`, icon: 'link' },
          { k: 'showbox', t: 'Show me the box', icon: 'eye', dis: sp.signed !== true ? 'Sign in first' : '' },
          { k: 'enter', t: 'Type in this chat myself', icon: 'type' },
          '-',
          { k: 'left', t: side ? 'Move left' : 'Move up', dis: i === 0 ? 'It\'s first already' : '' },
          { k: 'right', t: side ? 'Move right' : 'Move down', dis: i === 2 ? 'It\'s last already' : '' },
          '-',
          sp.signed === true ? { k: 'signout', t: 'Sign out of Trivet', icon: 'x' } : { k: 'signin', t: `Sign in to ${sp.name}`, icon: 'type' },
        ], async (k) => {
          if (k === 'left' || k === 'right') await call('spot', { id, op: 'move', dir: k === 'left' ? -1 : 1 });
          else if (k === 'enter') { await call('spot', { id, op: 'stepin' }); await call('spot', { id, op: 'focus' }); }
          else if (k === 'signout') await call('spot', { id, op: 'signout' });
          else await call('spot', { id, op: k });
        });
        break;
      }
      case 'team': V.team = !V.team; V.tab = 'spots'; render(); if (V.team) setTimeout(() => { const t = $('#teamText'); if (t && !V.pad) t.focus(); }, 0); break;
      case 'newjob': V.team = true; V.tab = 'spots'; render(); setTimeout(() => { const t = $('#teamText'); if (t) t.focus(); }, 0); break;
      case 'to': { const all = spotsList().map((x) => x.id); V.to = id === 'all' ? all : [id]; render(); break; }
      case 'teamsend': await teamSend(false); break;
      case 'sendall': V.to = spotsList().map((x) => x.id); await teamSend(false); break;
      case 'handmenu': {
        const list = spotsList();
        openMenu(el, list.map((sp) => ({ k: sp.id, t: `Hand it to ${sp.name}`, mark: sp.id, dis: sp.signed !== true ? `${sp.name} isn't signed in` : '' })).concat([{ why: 'What you typed goes with it as the task; with nothing typed, it takes over the next part.' }]), async (k) => {
          const t = ($('#teamText') || {}).value || V.draft.team || '';
          V.to = [k];
          if (!S.job) { if (!t.trim()) { say('Type the job first, then hand it to one of them.'); return; } }
          await call(S.job ? 'team.send' : 'job.start', S.job ? { text: t.trim() || 'Please take over the next part of this job.', to: [k], hand: true } : { text: t.trim(), to: k });
          V.draft.team = ''; const tt = $('#teamText'); if (tt) tt.value = '';
          if (S.job && S.job.problem) await call('job.retry', {});
        });
        break;
      }
      case 'job': await call('job.' + el.dataset.op, S.job ? { id: S.job.id } : {}); break;
      case 'openjob': await openJob(+id); break;
      case 'alljobs': V.jobOpen = null; V.job = null; render(); break;
      case 'showchat': V.tab = 'spots'; V.jobOpen = null; render(); await call('spot', { id, op: 'show', mid: +(el.dataset.mid || 0), chat: el.dataset.chat || '' }); break;
      case 'full': {
        V.dlg = { kind: 'answer', from: el.dataset.from, text: '' }; render();
        const r = await call('job.answer', { id: S.job ? S.job.id : V.jobOpen, at: +el.dataset.at });
        if (V.dlg && V.dlg.kind === 'answer') { V.dlg.text = r.text || '(The answer is in its chat: Show in chat.)'; render(); }
        break;
      }
      case 'approve': { const r = await call('job.approve', { id: +id }); say(r && r.said ? 'Approved. ' + r.said : 'Approved.'); await openJob(+id); break; }
      case 'sendback': {
        const t = ($('#sendBack') || {}).value || '';
        if (!t.trim()) { say('Say what should change first, then Send back.'); const e = $('#sendBack'); if (e) e.focus(); break; }
        await call('job.sendback', { id: +id, to: V.draft.sendTo || V.job.lead, text: t });
        V.draft.sendBack = ''; V.tab = 'spots'; V.team = true; V.jobOpen = null; render(); break;
      }
      case 'sendtomenu': openMenu(el, spotsList().map((sp) => ({ k: sp.id, t: 'to ' + sp.name, mark: sp.id, on: (V.draft.sendTo || (V.job && V.job.lead)) === sp.id })), (k) => { V.draft.sendTo = k; render(); }); break;
      case 'howclose': await set({ howItWorks: false }); break;
      case 'repo': { const r = await call('repo.pick', {}); if (r && r.ok) say(`Jobs' code will be saved in ${r.name}, on a branch of its own each time.`); break; }
      case 'repoclear': await call('repo.clear', {}); break;
      case 'store': await call('store', {}); break;
      case 'copy': {
        const text = el.dataset.text === 'msg' ? (S.job && S.job.problem ? S.job.problem.message : '') : (V.dlg && V.dlg.text) || '';
        if (!text) { say('There\'s nothing to copy.'); break; }
        try { await navigator.clipboard.writeText(text); } catch (e) { await call('copy', { text }); }
        say('Copied.'); break;
      }
      case 'open': await call('open', { url: el.dataset.url }); break;
      case 'settingsapp': await call('settings.app', { page: el.dataset.page }); break;
      case 'toggle': { const k = el.dataset.key; await set({ [k]: !S.settings[k] }); break; }
      case 'spotpick': {
        const i = +el.dataset.i;
        openMenu(el, ['claude', 'chatgpt', 'grok'].map((x) => ({ k: x, t: NAME[x], mark: x, on: S.settings.spots[i] === x })), async (k) => {
          const o = S.settings.spots.slice(); const j = o.indexOf(k); [o[i], o[j]] = [o[j], o[i]]; await set({ spots: o });
        });
        break;
      }
      case 'askmenu': openMenu(el, ['nobody', 'claude', 'chatgpt', 'grok', 'everyone'].map((x) => ({ k: x, t: x === 'nobody' ? 'Nobody' : x === 'everyone' ? 'Everyone' : NAME[x], on: S.settings.askBefore === x })), (k) => set({ askBefore: k })); break;
      case 'maxmenu': openMenu(el, [4, 6, 8, 10, 12, 16, 20, 30].map((x) => ({ k: x, t: String(x), on: S.settings.maxHandOffs === x })), (k) => set({ maxHandOffs: +k })); break;
      case 'pausemenu': openMenu(el, [3, 6, 10, 20, 30].map((x) => ({ k: x, t: x + ' seconds', on: S.settings.pause === x })), (k) => set({ pause: +k })); break;
      case 'layoutmenu': openMenu(el, [{ k: 'side', t: 'Side by side', icon: 'side', on: S.settings.layout !== 'stacked' }, { k: 'stacked', t: 'Stacked', icon: 'spots', on: S.settings.layout === 'stacked' }], (k) => set({ layout: k })); break;
      case 'popmenu': openMenu(el, [{ k: 'remember', t: 'Remember where', on: S.settings.popOut !== 'beside' }, { k: 'beside', t: 'Next to Trivet', on: S.settings.popOut === 'beside' }], (k) => set({ popOut: k })); break;
      case 'even': { const sz = Object.assign({}, S.settings.sizes); sz[S.settings.layout === 'stacked' ? 'stacked' : 'side'] = [1, 1, 1]; await set({ sizes: sz }); break; }
      case 'clear': V.dlg = { kind: 'clear' }; render(); break;
      case 'clearyes': V.dlg = null; render(); await call('clear', {}); break;
      case 'signinout': V.tab = 'spots'; V.team = false; await call('setup', { done: false }); render(); break;
      case 'signout': await call('spot', { id, op: 'signout' }); break;
      case 'setupdone': await call('setup', { done: true }); break;
      case 'setupsolo': V.to = [id]; await call('setup', { done: true }); V.team = true; render(); break;
      case 'ruledel': { const r = S.settings.rules.slice(); r.splice(+el.dataset.i, 1); if (!r.length) { say('Keep at least one house rule.'); break; } await set({ rules: r }); break; }
      case 'ruleadd': V.ruleAdd = true; render(); setTimeout(() => { const e = $('#ruleNew'); if (e) e.focus(); }, 0); break;
      case 'ruleaddno': V.ruleAdd = false; render(); break;
      case 'allrules': V.allRules = true; render(); break;
      case 'rulesread': { const r = await call('rules.read', {}); say(`Read ${r.count} house rules from CLAUDE.md.`); break; }
      case 'check': await call('readers.check', {}); say('Checking all three…'); break;
      case 'dlgclose': if (ev && ev.target !== el && el.classList.contains('scrim')) break; V.dlg = null; render(); break;
      case 'dlgretry': { const r = V.dlg && V.dlg.retry; V.dlg = null; render(); if (r) await r(); break; }
      case 'saidclose': V.said = ''; await call('said', {}); render(); break;
      default: break;
    }
  } catch (e) { fail(e); }
}
async function set(changes) {
  try { await call('set', { changes }); } catch (e) { fail(e); }
}
async function teamSend(hand) {
  const t = $('#teamText');
  const text = (t && t.value || '').trim();
  if (!text) { say('Type something for the team first.'); if (t) t.focus(); return; }
  try {
    if (S.job) await call('team.send', { text, to: V.to, hand });
    else await call('job.start', { text, to: V.to[0] });
    V.draft.team = ''; if (t) t.value = '';
    render();
  } catch (e) { fail(e, () => teamSend(hand)); }
}
async function openJob(id) {
  V.tab = 'jobs'; V.jobOpen = id; V.jobLoading = true; V.job = null; render();
  try {
    V.job = await call('job.get', { id });
    V.jobLoading = false; render();
    const ci = V.job && V.job.ci;
    if (ci && ci.known && ci.id && !V.ciPic[id]) {
      V.ciPic[id] = { src: '' };
      const p = await call('ci.picture', { id, run: ci.id });
      V.ciPic[id] = p || { src: null }; render();
    }
  } catch (e) { V.jobLoading = false; fail(e); }
}

document.addEventListener('click', (ev) => {
  const mi = ev.target.closest('[data-mi]');
  if (mi && V.menu) { const f = V.menu.onPick; const k = mi.dataset.mi; V.menu = null; render(); Promise.resolve(f(k)).catch(fail); return; }
  if (V.menu && !ev.target.closest('#menu')) { V.menu = null; render(); if (!ev.target.closest('[data-act]')) return; }
  if (ev.target.closest('[data-stop]') && !ev.target.closest('[data-act]')) return;
  const el = ev.target.closest('[data-act]');
  if (el && !el.disabled) act(el, ev);
});
document.addEventListener('mousedown', (ev) => {
  const e = ev.target.closest('[data-edge]');
  if (e && ev.button === 0) { ev.preventDefault(); call('win', { op: 'resize', dir: e.dataset.edge }); return; }
  const d = ev.target.closest('[data-drag]');
  if (d && ev.button === 0 && !ev.target.closest('button')) { ev.preventDefault(); if (ev.detail === 2) call('win', { op: 'max' }); else call('win', { op: 'drag' }); return; }
  const dv = ev.target.closest('[data-div]');
  if (dv && ev.button === 0) { ev.preventDefault(); dragDivider(dv, ev); }
});
document.addEventListener('keydown', (ev) => {
  const t = ev.target;
  if (t.id === 'teamText' && ev.key === 'Enter' && !ev.shiftKey) { ev.preventDefault(); teamSend(false); return; }
  if (t.id === 'ruleNew' && ev.key === 'Enter') { ev.preventDefault(); const v = t.value.trim(); if (v) { V.ruleAdd = false; set({ rules: S.settings.rules.concat([v]) }); } return; }
  if (t.id === 'sendBack' && ev.key === 'Enter') { ev.preventDefault(); const b = $('[data-act="sendback"]'); if (b) act(b); return; }
  if (ev.key === 'Escape') { if (V.menu) { V.menu = null; render(); return; } if (V.dlg) { V.dlg = null; render(); return; } back(); return; }
  if ((ev.key === 'Enter' || ev.key === ' ') && t.matches && t.matches('[role="button"][data-act]')) { ev.preventDefault(); act(t); }
});
document.addEventListener('input', (ev) => {
  const t = ev.target;
  if (t.id === 'teamText') { V.draft.team = t.value; grow(t); }
  if (t.id === 'sendBack') V.draft.sendBack = t.value;
  if (t.id === 'setSearch') { V.search = t.value; render(); }
});

/* dividers: dragging changes the sizes, remembered when you let go */
function dragDivider(dv, ev) {
  const side = S.settings.layout !== 'stacked';
  const i = +dv.dataset.div;
  const els = Array.from(document.querySelectorAll('.spot'));
  if (els.length !== 3) return;
  const sz = els.map((e) => side ? e.getBoundingClientRect().width : e.getBoundingClientRect().height);
  const total = sz[i] + sz[i + 1];
  const start = side ? ev.clientX : ev.clientY;
  const fr = sizes(side);
  const pair = fr[i] + fr[i + 1];
  dv.classList.add('on');
  let last = fr.slice();
  const move = (e) => {
    const d = (side ? e.clientX : e.clientY) - start;
    const a = Math.max(160, Math.min(total - 160, sz[i] + d));
    last = fr.slice();
    last[i] = pair * a / total; last[i + 1] = pair - last[i];
    els[i].style.flex = last[i]; els[i + 1].style.flex = last[i + 1];
    lastRects = ''; layout();
  };
  const up = () => {
    removeEventListener('mousemove', move); removeEventListener('mouseup', up);
    dv.classList.remove('on');
    const s = Object.assign({}, S.settings.sizes); s[side ? 'side' : 'stacked'] = last.map((x) => Math.round(x * 1000) / 1000);
    set({ sizes: s });
  };
  addEventListener('mousemove', move); addEventListener('mouseup', up);
}

/* house rules: drag to change their order */
function wireRules() {
  const l = $('#rlist'); if (!l) return;
  let from = null;
  l.querySelectorAll('[data-rule]').forEach((d) => {
    d.addEventListener('dragstart', (e) => { from = +d.dataset.rule; e.dataTransfer.effectAllowed = 'move'; });
    d.addEventListener('dragover', (e) => { e.preventDefault(); d.classList.add('drop'); });
    d.addEventListener('dragleave', () => d.classList.remove('drop'));
    d.addEventListener('drop', (e) => { e.preventDefault(); d.classList.remove('drop'); const to = +d.dataset.rule; if (from == null || from === to) return; const r = S.settings.rules.slice(); const [x] = r.splice(from, 1); r.splice(to, 0, x); set({ rules: r }); });
  });
}

function back() {
  if (V.menu) { V.menu = null; render(); return; }
  if (V.dlg) { V.dlg = null; render(); return; }
  if (V.tab === 'jobs' && V.jobOpen != null) { V.jobOpen = null; V.job = null; render(); return; }
  if (V.tab !== 'spots') { V.tab = 'spots'; render(); return; }
  if (V.team) { V.team = false; render(); return; }
  if (S.expanded) { call('spot', { id: S.expanded, op: 'expand' }); }
}

/* ------------------------------------------------------------ the controller (red flag 21) */
function focusables() {
  return Array.from(document.querySelectorAll('#app button:not(:disabled), #app input, #app textarea, #app [role="button"], #app [tabindex="0"], #app .tr a, #app .lnk span')).filter((e) => e.offsetParent !== null && !(V.menu && !e.closest('#menu')) && !(V.dlg && !e.closest('.dlg')));
}
function moveFocus(dx, dy) {
  const list = focusables();
  const cur = document.activeElement && list.includes(document.activeElement) ? document.activeElement : null;
  if (!cur) { if (list[0]) list[0].focus(); return; }
  const a = cur.getBoundingClientRect(); const ax = a.left + a.width / 2, ay = a.top + a.height / 2;
  let best = null, bd = 1e9;
  for (const e of list) {
    if (e === cur) continue;
    const b = e.getBoundingClientRect(); const bx = b.left + b.width / 2, by = b.top + b.height / 2;
    const ddx = bx - ax, ddy = by - ay;
    if (dx && Math.sign(ddx) !== dx) continue; if (dy && Math.sign(ddy) !== dy) continue;
    if (dx && Math.abs(ddx) < 4) continue; if (dy && Math.abs(ddy) < 4) continue;
    const d = dx ? Math.abs(ddx) + Math.abs(ddy) * 2.5 : Math.abs(ddy) + Math.abs(ddx) * 2.5;
    if (d < bd) { bd = d; best = e; }
  }
  if (best) { best.focus(); best.scrollIntoView({ block: 'nearest' }); }
}
function press(b) {
  if (!V.pad) { V.pad = true; render(); }
  switch (b) {
    case 0: { const e = document.activeElement; if (e && e !== document.body && e.click) e.click(); else if (V.tab === 'spots') { const sp = spotsList()[V.sel]; if (sp) call('spot', { id: sp.id, op: 'focus' }); } break; }
    case 1: back(); break;
    case 2: if (V.tab === 'jobs' && V.jobOpen != null) { const b2 = $('[data-act="sendback"]'); if (b2) act(b2); } else if (S.setup && V.tab === 'spots') { const sp = spotsList()[V.sel]; if (sp) call('spot', { id: sp.id, op: 'signin' }); } else { V.team = !V.team; V.tab = 'spots'; render(); } break;
    case 3: if (V.tab === 'settings') { const s = $('#setSearch'); if (s) s.focus(); } else if (V.tab === 'jobs' && V.jobOpen != null) { const s = $('#sendBack'); if (s) s.focus(); } else if (V.tab === 'jobs') act({ dataset: { act: 'newjob' } }); else { V.team = true; V.tab = 'spots'; render(); const t = $('#teamText'); if (t) t.focus(); } break;
    case 4: case 5: {
      const d = b === 4 ? -1 : 1;
      if (V.tab === 'spots') { V.sel = (V.sel + d + 3) % 3; render(); }
      else if (V.tab === 'settings' || (V.tab === 'jobs' && V.jobOpen != null)) {
        const cards = Array.from(document.querySelectorAll('.card')); const cur = cards.findIndex((c) => c.contains(document.activeElement));
        const n = cards[(cur + d + cards.length) % cards.length]; if (n) { const f = n.querySelector('button:not(:disabled), input, [role="button"], a'); if (f) f.focus(); n.scrollIntoView({ block: 'nearest' }); }
      } else { const tabs = ['spots', 'jobs', 'settings']; V.tab = tabs[(tabs.indexOf(V.tab) + d + 3) % 3]; render(); }
      break;
    }
    case 8: if (S.job) call('job.' + (S.job.state === 'paused' ? 'resume' : 'pause'), { id: S.job.id }); break;
    case 9: if (V.team && S.job) call('job.' + (S.job.state === 'paused' ? 'resume' : 'pause'), { id: S.job.id }); else { V.tab = V.tab === 'settings' ? 'spots' : 'settings'; render(); } break;
    case 12: moveFocus(0, -1); break;
    case 13: moveFocus(0, 1); break;
    case 14: moveFocus(-1, 0); break;
    case 15: moveFocus(1, 0); break;
    default: break;
  }
}
const held = {}; let stickAt = 0;
if (window.HearthGamepad) {
  HearthGamepad.loop((now) => {
    for (const g of HearthGamepad.pads()) {
      for (const b of [0, 1, 2, 3, 4, 5, 8, 9, 12, 13, 14, 15]) {
        const down = !!(g.buttons[b] && g.buttons[b].pressed); const k = g.index + ':' + b;
        if (down && !held[k]) press(b);
        held[k] = down;
      }
      const x = g.axes[0] || 0, y = g.axes[1] || 0;
      if ((Math.abs(x) > 0.6 || Math.abs(y) > 0.6) && now - stickAt > 220) { stickAt = now; if (Math.abs(x) > Math.abs(y)) moveFocus(Math.sign(x), 0); else moveFocus(0, Math.sign(y)); }
    }
  });
}
listen('trivet://pad', (p) => press(p.b));
listen('trivet://open', (p) => {
  if (p.page === 'team') { V.tab = 'spots'; V.team = true; } else if (p.page) V.tab = p.page;
  if (p.team === false) V.team = false;
  if (p.pad === true) V.pad = true;
  if (p.job) openJob(+p.job); else render();
});
listen('trivet://state', (s) => { const first = !S; S = s; if (first) start(); else render(); });
addEventListener('mousemove', () => { if (V.pad && !S.gameMode) { V.pad = false; render(); } }, { passive: true });

function start() {
  const p = S.page;
  if (p === 'team') { V.tab = 'spots'; V.team = true; } else if (['spots', 'jobs', 'settings'].includes(p)) V.tab = p;
  if (S.gameMode) document.documentElement.classList.add('full');
  render();
}
(async function boot() {
  for (let i = 0; i < 50 && !S; i++) {
    try { S = await call('state', {}); } catch (e) { await new Promise((r) => setTimeout(r, 200)); }
  }
  if (S) start();
  // the events keep it current; a slow look now and then catches anything missed (no frames asked for at rest)
  setInterval(async () => { if (document.hidden) return; try { S = await call('state', {}); render(); } catch (e) { /* next time */ } }, 15000);
})();
