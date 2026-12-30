// The page's part of the one log (onelog.rs): what's pressed and changed, what the app's back answered to it, and the messages that show.
// Whose words they are is decided there; here nothing typed is ever read: no text field, no page of a site an app shows.
(() => {
  if (window.__hearthLog || typeof window.fetch !== 'function') return;
  window.__hearthLog = true;
  const real = window.fetch.bind(window), doc = document;
  const base = /^https?:$/.test(location.protocol) ? 'http://hearthedit.localhost/' : 'hearthedit://localhost/';
  const tell = o => { try { real(base + 'log?q=' + encodeURIComponent(JSON.stringify(o))).catch(() => {}); } catch (e) { /* never the app's trouble */ } };
  const cut = t => String(t || '').replace(/\s+/g, ' ').trim().slice(0, 300);
  let acted = 0;
  const PRESS = 'button,a,summary,select,label,[role=button],[role=menuitem],[role=tab],[role=option],[role=switch],[role=radio],[role=checkbox],input[type=button],input[type=submit]';
  // (a list's rows can be anybody's: their words are asked about one by one, and none is Hearth's then)
  const names = e => [e.getAttribute('aria-label'), e.title, e.type === 'button' || e.type === 'submit' ? e.value : ''].concat(e.tagName === 'SELECT' ? [] : (e.innerText || '').split('\n')).map(cut).filter(Boolean).slice(0, 6);
  const label = e => cut(e.getAttribute('aria-label') || (e.labels && e.labels[0] && e.labels[0].innerText.split('\n')[0]) || e.title || e.name || e.id);
  doc.addEventListener('click', ev => {
    if (!ev.isTrusted) return;
    acted = Date.now();
    const e = ev.target && ev.target.closest && ev.target.closest(PRESS);
    if (e && !e.querySelector('input,select,textarea')) tell({ k: 'press', t: names(e) });
  }, true);
  doc.addEventListener('keydown', ev => { if (ev.isTrusted && (ev.key === 'Enter' || ev.ctrlKey)) acted = Date.now(); }, true);
  doc.addEventListener('change', ev => {
    const e = ev.target;
    if (!ev.isTrusted || !e) return;
    acted = Date.now();
    if (e.type === 'checkbox' || e.type === 'radio') tell({ k: 'change', t: label(e), v: e.checked ? 'On' : 'Off' });
    else if (e.tagName === 'SELECT') tell({ k: 'change', t: label(e), v: cut(e.selectedOptions[0] && e.selectedOptions[0].text) });
    else if (e.type === 'range') tell({ k: 'change', t: label(e), v: String(e.value) });
  }, true);
  // What the page asks the app's own back (Tauri's way there is a fetch): what went wrong always, what worked when somebody had just done something.
  window.fetch = function (what, opts) {
    const m = /^(?:ipc:\/\/localhost|https?:\/\/ipc\.localhost)\/([^?]*)/.exec(typeof what === 'string' ? what : (what && what.url) || '');
    if (!m) return real(what, opts);
    const t = Date.now(), mine = t - acted < 1500;
    return real(what, opts).then(r => {
      try {
        const good = (r.headers.get('Tauri-Response') || 'ok') === 'ok' && r.ok, o = { k: 'ask', t: decodeURIComponent(m[1]), d: Date.now() - t };
        if (!good) r.clone().text().then(x => { o.e = cut(x) || 'it failed'; tell(o); }, () => {});
        else if (mine && !/^plugin:/.test(o.t)) tell(o);     // (the window's own errands: its title, its size)
      } catch (e) { /* as above */ }
      return r;
    });
  };
  // Messages: read a moment after the page changed, only where apps put them.
  const SAYS = '[role=alert],.toast,.error,.err,.snack,.notice,#toast,#error,#msg,[role=status],[aria-live],#status';
  // (a line that's always there says where the cursor is and such: only what went wrong is a message)
  const LINE = '[role=status],[aria-live],#status', WRONG = /can.t|couldn.t|didn.t|isn.t|fail|error|wrong|not /i;
  let due = 0; const last = new WeakMap();
  const look = () => {
    due = 0;
    for (const e of doc.querySelectorAll(SAYS)) {
      const t = e.offsetParent === null && getComputedStyle(e).position !== 'fixed' ? '' : cut(e.innerText);
      if (last.get(e) === t) continue;
      last.set(e, t);
      if (t && (WRONG.test(t) || !e.matches(LINE) || e.matches('.toast,#toast'))) tell({ k: 'says', t });
    }
  };
  const watch = () => { if (doc.body) { new MutationObserver(() => { if (!due) due = setTimeout(look, 400); }).observe(doc.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['class', 'hidden', 'style'] }); look(); } };
  if (doc.body) watch(); else doc.addEventListener('DOMContentLoaded', watch);
  window.addEventListener('error', ev => { if (ev.message) tell({ k: 'broke', t: cut(ev.message) + ' (' + String(ev.filename || '').split('/').pop() + ':' + ev.lineno + ')' }); });
  window.addEventListener('unhandledrejection', ev => tell({ k: 'broke', t: cut((ev.reason && ev.reason.message) || ev.reason) }));
})();
