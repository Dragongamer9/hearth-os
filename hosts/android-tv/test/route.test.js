// Unit tests for how My Media reaches your PC (assets/tv/route.js): the Hearth network first, the saved address
// (home network, or Tailscale while it's still on the TV) as the fallback. Run by android-tv.yml: node --test.
const test = require('node:test');
const assert = require('node:assert/strict');
const R = require('../app/src/main/assets/tv/route.js');

const PC = { id: 'aa11', name: 'Nvidia PC', host: 'nvidia-pc.hearth', answers: true, relay: false, ms: 4, media: [{ port: 8096, name: 'Jellyfin' }] };
const ALLY = { id: 'bb22', name: 'ROG Ally', host: 'rog-ally.hearth', answers: true, relay: true, ms: 40, media: [] };
const OFF = { id: 'cc33', name: 'Office PC', host: 'office-pc.hearth', answers: false };
const PLEX = { id: 'dd44', name: 'Plex box', host: 'plex-box.hearth', answers: true, media: [{ port: 32400, name: 'Plex' }] };

test('Tailscale addresses are told apart from the home network and the internet', () => {
  for (const u of ['http://100.101.102.103:8096', 'http://100.64.0.1:8096', 'http://100.127.255.254', 'https://nvidia-pc.tail1234.ts.net:8096', 'http://[fd7a:115c:a1e0::1]:8096']) {
    assert.equal(R.isTailscale(u), true, u); assert.equal(R.kindOf(u), 'tailscale', u);
  }
  for (const u of ['http://100.63.0.1:8096', 'http://100.128.0.1:8096', 'http://192.168.1.20:8096', 'http://10.0.0.5:8096', 'http://jf.test', 'https://example.com']) assert.equal(R.isTailscale(u), false, u);
  assert.equal(R.kindOf('http://192.168.1.20:8096'), 'home');
  assert.equal(R.kindOf('http://172.20.0.2:8096'), 'home');
  assert.equal(R.kindOf('http://nvidia-pc.local:8096'), 'home');
  assert.equal(R.kindOf('https://media.example.com'), 'internet');
});

test('only the TV\'s own local address from Hearth Link counts as one', () => {
  assert.equal(R.isLocalForward('http://127.0.0.1:41234'), true);
  for (const u of ['http://127.0.0.1', 'http://127.0.0.1:41234/x', 'https://127.0.0.1:1', 'http://10.77.1.2:8096', 'http://127.0.0.1.evil.com:80', '', null]) assert.equal(R.isLocalForward(u), false, String(u));
});

test('the media server\'s port: saved, from the address, or the app\'s own', () => {
  assert.equal(R.portFor({ app: 'jellyfin', server: 'http://192.168.1.20:8096' }), 8096);
  assert.equal(R.portFor({ app: 'plex', server: 'https://1-2-3-4.abc.plex.direct:32400' }), 32400);
  assert.equal(R.portFor({ app: 'jellyfin', server: 'https://jf.example.com' }), 8096);
  assert.equal(R.portFor({ app: 'plex', server: '' }), 32400);
  assert.equal(R.portFor({ app: 'jellyfin', via: 'link', port: 8096, server: '' }), 8096);
  assert.equal(R.portFor(null), 0);
});

test('the PC a sign-in was made through is asked first, then others with that server running; off ones never', () => {
  const sess = { app: 'jellyfin', via: 'link', peer: 'aa11', host: 'nvidia-pc.hearth', port: 8096 };
  assert.deepEqual(R.candidates(sess, [ALLY, OFF, PC]).map((p) => p.id), ['aa11']);
  // An older sign-in (an address, no PC): every PC with Jellyfin running, none without.
  const old = { app: 'jellyfin', server: 'http://100.101.1.2:8096' };
  assert.deepEqual(R.candidates(old, [ALLY, PC, OFF, PLEX]).map((p) => p.id), ['aa11']);
  assert.deepEqual(R.candidates({ app: 'plex', server: 'https://x.plex.direct:32400' }, [PC, PLEX]).map((p) => p.id), ['dd44']);
  // Found by its .hearth name too (the id changed after pairing again), any case.
  assert.deepEqual(R.candidates({ app: 'jellyfin', via: 'link', peer: 'zz', host: 'NVIDIA-PC.hearth', port: 8096 }, [PC]).map((p) => p.id), ['aa11']);
  // The named PC is first even when it's listed last.
  const two = Object.assign({}, PC, { id: 'ee55', name: 'Den PC', host: 'den-pc.hearth' });
  assert.deepEqual(R.candidates(sess, [two, PC]).map((p) => p.id), ['aa11', 'ee55']);
  assert.deepEqual(R.candidates(sess, null), []);
  assert.deepEqual(R.candidates(sess, [OFF]), []);
});

test('every error says what went wrong in plain words and has a button that fixes it', () => {
  const cases = [
    ['older: Nvidia PC has an older Hearth Link. Update Hearth Link on it from the Hearth Store', 'retry', /older Hearth Link/],
    ["Jellyfin isn't running on Nvidia PC. Start it there, then try again", 'retry', /Jellyfin isn't running on Nvidia PC\. Start it on Nvidia PC/],
    ["Nvidia PC didn't answer (is it on?)", 'wake', /off or asleep/],
    ["Can't reach Nvidia PC (it's off, asleep or offline)", 'wake', /off or asleep/],
    ["That PC isn't one of your paired devices anymore. Pair it again in Settings › Hearth Link", 'pair', /isn't paired/],
    ['Hearth Link is starting', 'retry', /isn't ready yet/],
    ['No device of yours is called den.hearth', 'link', /den\.hearth/],
    ['something odd', 'retry', /couldn't reach Nvidia PC \(something odd\)/]
  ];
  for (const [err, fix, words] of cases) {
    const x = R.explain({ error: err }, 'Nvidia PC');
    assert.equal(x.fix, fix, err); assert.match(x.text, words, err);
    assert.ok(x.label && x.label.length > 2, 'a button: ' + err);
    assert.doesNotMatch(x.text, /HTTP \d|ECONN|errno|undefined|null/, 'no raw codes: ' + err);
  }
  assert.equal(R.explain(new Error("Nvidia PC didn't answer"), 'Nvidia PC').label, 'Wake Nvidia PC');
  assert.match(R.explain('', null).text, /your PC/);
});

test('what Settings says is the way it really goes right now', () => {
  assert.deepEqual(R.describe(null), { line: 'Not connected', good: false });
  assert.equal(R.describe({ state: 'checking' }).line, 'Checking…');
  const link = R.describe({ state: 'ok', via: 'link', host: 'nvidia-pc.hearth', relay: false });
  assert.equal(link.good, true); assert.match(link.line, /Hearth network · nvidia-pc\.hearth · direct/);
  assert.match(R.describe({ state: 'ok', via: 'link', host: 'nvidia-pc.hearth', relay: true }).line, /through a relay/);
  // Unknown is never said as direct or relay.
  assert.doesNotMatch(R.describe({ state: 'ok', via: 'link', host: 'nvidia-pc.hearth' }).line, /direct|relay/);
  const ts = R.describe({ state: 'ok', via: 'address', server: 'http://100.101.1.2:8096', kind: 'tailscale' });
  assert.equal(ts.old, true); assert.match(ts.line, /Tailscale \(the old way\) · 100\.101\.1\.2/);
  assert.match(R.describe({ state: 'ok', via: 'address', server: 'http://192.168.1.20:8096', kind: 'home' }).line, /home network/);
  assert.equal(R.describe({ state: 'error' }).good, false);
});
