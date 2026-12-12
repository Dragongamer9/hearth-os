/* A stand-in AI for CI (see README.md): finds what was sent, answers with the team's lines, streaming it. */
(function () {
  const F = window.FAKE;
  const slow = /pace=slow/.test(location.search);
  const thread = document.getElementById('thread');
  const box = document.querySelector(F.box);
  const send = document.querySelector(F.send);
  const text = () => (box.tagName === 'TEXTAREA' ? box.value : box.innerText).trim();
  function clear() { if (box.tagName === 'TEXTAREA') box.value = ''; else box.innerHTML = ''; }
  box.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); go(); } });
  box.addEventListener('paste', (e) => {
    if (box.tagName === 'TEXTAREA') return;
    e.preventDefault();
    const t = e.clipboardData.getData('text/plain');
    box.textContent = t;
  });
  send.addEventListener('click', go);
  // like the real chats: the thread stays at its newest message when the window changes size
  addEventListener('resize', () => { thread.scrollTop = thread.scrollHeight; });
  function reply(msg) {
    const R = F.replies;
    for (const [k, v] of R) if (msg.includes(k)) return v;
    return 'Noted.\nJOB DONE: Nothing else to do.';
  }
  async function go() {
    const msg = text();
    if (!msg) return;
    clear();
    thread.appendChild(F.user(msg));
    thread.scrollTop = thread.scrollHeight;
    const full = reply(msg);
    const ans = F.answer();
    thread.appendChild(ans.el);
    F.streaming(true);
    const lines = full.split('\n');
    let shown = [];
    const step = slow ? 1600 : 120;
    for (const l of lines) {
      shown.push(l);
      ans.set(shown.join('\n'));
      thread.scrollTop = thread.scrollHeight;
      await new Promise((r) => setTimeout(r, step));
      if (slow && shown.length > 7) { await new Promise(() => {}); }   // keeps "writing" for the pictures
    }
    F.streaming(false);
  }
  // render a reply: paragraphs, "File:" lines, code blocks in <pre><code class="language-x">
  window.FAKE_RENDER = function (el, t) {
    el.innerHTML = '';
    const parts = t.split(/```/);
    parts.forEach((p, i) => {
      if (i % 2 === 1) {
        const nl = p.indexOf('\n'); const lang = p.slice(0, nl).trim(); const code = p.slice(nl + 1);
        const pre = document.createElement('pre'); const c = document.createElement('code'); c.className = 'language-' + (lang || 'text'); c.textContent = code.replace(/\n$/, ''); pre.appendChild(c); el.appendChild(pre);
      } else {
        p.split('\n').filter((x) => x.trim()).forEach((line) => { const q = document.createElement('p'); q.textContent = line; el.appendChild(q); });
      }
    });
  };
})();
