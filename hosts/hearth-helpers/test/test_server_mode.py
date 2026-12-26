"""hearth-server-mode, both ways. It runs from a copy of the shell folder, with stand-ins beside it for the helpers it asks
(power limits, server apps, screens off) and for every system command; whatever would change something is written down,
word for word and in order, and must be the same."""
import http.server
import json
import os
import re
import shutil
import signal
import sqlite3
import subprocess
import tempfile
import threading
import time
import unittest

from pair import BIN, SHELL, Pair
from test_home_server import LINK, LOG, TS

SET = '.config/nimbus/server-mode.json'
HS = '.config/nimbus/home-server.json'
CONF = '.config/nimbus/session.conf'
RT = 'run/hearth-server/'
ST = '.local/state/nimbus/'
COPIED = ('hearth-server-mode', 'hearth-home-server', 'hearth-remote-desktop', 'hearth_rust.py', 'hearth_settings_io.py', 'hearth_ithil.py', 'hearth_net.py')
SAYS = 'said = os.environ.get("SAYS_" + %r)\nif said is not None:\n    print(said)\nsys.exit(int(os.environ.get("EXIT_" + %r, "0")))\n'
TOOLS = {
    'pkexec': LOG + 'note("pkexec", [os.path.basename(a[0])] + a[1:])\n' + SAYS % ('PKEXEC', 'PKEXEC'),
    'nimbus-mode': LOG + 'note("nimbus-mode", a, sorted(k for k in ("LABWC_PID", "HEARTH_WM") if k in os.environ))\nsys.stderr.write(os.environ.get("MODE_ERR", ""))\nsys.exit(int(os.environ.get("EXIT_MODE", "0")))\n',
    'systemctl': LOG + '''
w = [x for x in a if not x.startswith("-")]
if w[0] == "is-active":
    if "--quiet" not in a:
        print("active" if w[1] in os.environ.get("RUNNING", "").split() else "inactive")
    sys.exit(0 if w[1] in os.environ.get("RUNNING", "").split() else 3)
if w[0] in ("show", "list-units"):
    print("LoadState=not-found"); sys.exit(0)
note("systemctl", a)
sys.stderr.write(os.environ.get("CTL_ERR", ""))
sys.exit(int(os.environ.get("EXIT_CTL", "0")))
''',
    'ss': '#!/bin/sh\nprintf "$SS"\n', 'pgrep': '#!/bin/sh\nexit ${HER_APP:-1}\n', 'dpkg-query': '#!/bin/sh\nprintf 1.2.0\n', 'wlopm': LOG + 'note("wlopm", a)\n', 'podman': LOG + 'note("podman", a)\n',
    'nvidia-smi': '#!/bin/sh\ncase "$1" in *compute-apps*) printf "999999, 4096\\n1, 1024.5\\nbad\\n";; *) echo "NVIDIA GeForce RTX 5070, 8123, 12282, ${GPU_TEMP:-61}, 97, 180.55";; esac\n',
    'qrencode': '#!/bin/sh\necho "<svg>$*</svg>"\n', 'findmnt': '#!/bin/sh\nexit 1\n',
    'tailscale': LOG + 'if a[0] == "status":\n    print(json.dumps(%r))\n' % (TS,), 'hearth-link': LOG + 'print(json.dumps(%r))\n' % (LINK,),
}
BARE = {k: v for k, v in TOOLS.items() if k in ('pkexec', 'systemctl', 'nimbus-mode', 'ss', 'pgrep', 'podman', 'findmnt')}
APPS = {'apps': [{'id': 'minecraft', 'name': 'Minecraft', 'kind': 'game', 'state': 'active'}, {'id': 'ntfy', 'name': 'ntfy', 'kind': 'app', 'state': 'failed'}], 'on': 2, 'running': 1, 'failed': ['ntfy']}
BESIDE = {'hearth-power': LOG + 'if a == ["status"]:\n    print(json.dumps({"mode": {"current": os.environ.get("POWER_NOW", "balanced")}}))\nelse:\n    note("hearth-power", a)\n    sys.exit(int(os.environ.get("EXIT_POWER", "0")))\n',
          'hearth-server-apps': '#!/usr/bin/python3\nprint(%r)\n' % json.dumps(APPS), 'hearth-screen-power': 'echo "[\\"screens\\", \\"$1\\"]" >> "$HOME/asked"\n'}
DNS = {'cache': {'on': True, 'running': True, 'sizeGB': 500, 'view': {'savedWeek': 25.5e9, 'used': 3.2e9, 'now': [{'device': 'Ally', 'what': 'Portal', 'from': 'cache', 'rate': 52.5e6}, {'device': 'x', 'what': 'y', 'from': 'internet', 'rate': 900}]}},
       'ads': {'on': True, 'running': True, 'devices': {'10.77.0.2': {'on': False}}, 'view': {'today': {'percent': 12.7, 'blocked': 1234567}, 'top': [{'name': 'ads.example', 'count': 4321}],
               'devices': [{'id': 'pc', 'name': 'chris (this PC)'}, {'id': 'ally.tail1.ts.net', 'name': 'ally'}, {'id': 'zed', 'name': 'zed'}, {'id': 'lan', 'name': 'Home Wi-Fi'}]}}}
RULES = {'quiet': [{'on': True}], 'rules': [{'whenText': 'a Device CONNECTS', 'doText': 'sleep', 'on': True}, {'whenText': 'x', 'doText': 'y', 'paused': True, 'on': True}, {'whenText': 'z', 'doText': 'w', 'on': False}], 'now': {'at': 1, 'quiet': 'q'}}
ANSWERS = {11434: {'/api/ps': {'models': [{'name': 'qwen3:30b-a3b', 'size_vram': 19.6e9}, {'model': 'b:1'}, 5]}, '/api/tags': {'models': [{'name': 'qwen3:30b-a3b'}, {'name': 'b:1'}]}},
           8188: {'/queue': {'queue_running': [1], 'queue_pending': [1, 2]}}, 11440: {'/health': {'status': 'ok'}, '/profile': {'turns': [{'wall_s': 4, 'completion_tokens': 51}]}, '/v1/models': {'data': [{'id': 'her:8b'}]}}}
ON = {'shares': [{'id': 'a', 'name': 'Games', 'path': '~/Games', 'on': True}, {'id': 'b', 'name': 'Off', 'path': '/x', 'on': False}], 'ai': {'on': True}, 'pictures': {'on': True}, 'voices': {'on': True, 'pause': True}, 'media': {'on': True},
      'colibri': {'on': True}, 'backups': [{'id': 'c', 'name': 'Nightly'}], 'power': {'sleepIdle': 30, 'spinDown': 20}}


class Answers(http.server.BaseHTTPRequestHandler):
    def do_GET(self):  # noqa: N802
        b = ANSWERS[self.server.server_port].get(self.path)
        self.send_response(200 if b is not None else 404)
        self.end_headers()
        self.wfile.write(json.dumps(b).encode())

    def log_message(self, *a):
        pass


def her(now):
    """A copy of her folder, made up."""
    d = tempfile.mkdtemp()
    p = os.path.join(d, 'events.db')
    db = sqlite3.connect(p)
    db.execute('CREATE TABLE events (id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL, actor TEXT NOT NULL, kind TEXT NOT NULL, body TEXT, ref_id INTEGER, purged INTEGER NOT NULL DEFAULT 0)')
    rows = [('owner', 'owner.message', {'text': 'Do you  remember\nwhat I asked? ' + 'é' * 90}), ('system', 'system.input', {'observedKind': 'asks_back'}), ('system', 'system.input', {'allowed': 'reply'}),
            ('system', 'system.input', {'applied': 'settings', 'key': 'sleepTime'}), ('system', 'system.input', {'from': 'Team lead', 'text': 'hi'}), ('system', 'system.input', {}),
            ('system', 'mood.snapshot', {'energy': 0.721, 'social': 0.58, 'curiosity': 0.7, 'stability': 0.4, 'x': 'y'}), ('ithil', 'ithil.message', {'text': 'Yes.'}), ('owner', 'memory.pin', {'value': 'a'}),
            ('ithil', 'memory.pin', {'value': 5}), ('system', 'memory.correct', {}), ('owner', 'memory.delete', None), ('owner', 'owner.restore', {}), ('owner', 'owner.purge', {}), ('ithil', 'memory.forget', {}),
            ('ithil', 'reflection', {'sleep': True, 'text': 's'}), ('ithil', 'reflection', {'field': 'likes', 'value': ['a', 1]}), ('ithil', 'reflection', {'text': 'r'}),
            ('system', 'gate.reject', {'limit': 'version_numbers', 'effect': 'file.write'}), ('system', 'something.new', {})]
    for i, (actor, kind, body) in enumerate(rows):
        db.execute('INSERT INTO events (ts, actor, kind, body, ref_id) VALUES (?, ?, ?, ?, ?)',
                   (time.strftime('%Y-%m-%dT%H:%M:%S', time.gmtime(now - 200 + i)) + '.250Z', actor, kind, 'not json' if kind == 'memory.correct' else json.dumps(body) if body is not None else None, i if i % 2 else None))
    db.commit()
    db.close()
    with open(p, 'rb') as f:
        b = f.read()
    shutil.rmtree(d)
    ms = int(now * 1000)
    return {'HearthAI/events.db': b, 'HearthAI/state.json': json.dumps({'name': 'Ithil', 'status': 'awake', 'current': {'wants': 'to look at the heat'}}),
            'HearthAI/settings.json': json.dumps({'chatModel': 'her:8b', 'sleepTime': '06:10'}), 'HearthAI/chat.jsonl': json.dumps({'role': 'ithil', 'at': ms - 7200000}) + '\nbroken\n',
            'HearthAI/sleeps.jsonl': json.dumps({'at': ms - 3600000, 'end': ms - 3000000, 'replayed': 41, 'energyBefore': 0.29, 'energyAfter': 0.88}) + '\n',
            'HearthAI/link-clients.json': json.dumps({'Hearth Server mode': {'at': ms}, 'Old': {'at': ms - 86400000 * 3}, 'Team lead': {'at': ms - 5000, 'via': 'Tailscale'}})}


class ServerMode(Pair):
    program = 'hearth-server-mode'
    fuzzy = ((r'\b1[6-9]\d{8}\.\d+\b', '1111111111.5'), (r'\b1[6-9]\d{11}\b', '1111111111111'), (r'\b1[6-9]\d{8}\b', '1111111111'), (r'1111111111111-[0-9a-f]{8}\.json', 'ONE.json'),
             (r'\b\d{1,2}:\d\d (AM|PM)\b', '1:11 PM'), (r'"(uptime|left|played|storage)": \d+', r'"\1": 1'), (r'"cpuTemp": \d+', '"cpuTemp": 1'), (r'\b\d+(\.\d)? (GB|TB)\b', '1 GB'), (r'"tot": \d+, "idle": \d+, "rx": \d+, "tx": \d+', '"tot": 1'),
             (r'"bar": \d+', '"bar": 1'), (r'\b\d\d:\d\d–\d\d:\d\d\b', '11:11–11:11'),
             (r'broken-\d{8}-\d{6}', 'broken-WHEN'), (r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'WHEN'), (r'settings-notified/[0-9a-f]{16}', 'settings-notified/ONE'))

    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.servers = []
        for port in ANSWERS:
            s = http.server.ThreadingHTTPServer(('127.0.0.1', port), Answers)
            threading.Thread(target=s.serve_forever, daemon=True).start()
            cls.servers.append(s)

    @classmethod
    def tearDownClass(cls):
        for s in cls.servers:
            s.shutdown()
            s.server_close()

    def start(self):
        return ['python3', os.path.join(self.shell, self.program)]

    def one(self, rust, args, files, env, stdin, tools, setup, timeout):
        self.shell = tempfile.mkdtemp(prefix='shell-')
        try:
            for n in COPIED:
                shutil.copy(os.path.join(SHELL, n), self.shell)
            for n, t in BESIDE.items():
                with open(os.path.join(self.shell, n), 'w') as f:
                    f.write(t)
            e = {'HEARTH_HOME_SERVER_ROOT': '~/root-helper', 'HEARTH_HOME_SERVER_PLAN': '~/plan.json', 'HEARTH_SERVER_DNS': '~/dns-helper', 'HEARTH_SERVER_RULES': '~/rules-helper',
                 'HEARTH_SERVER_DNS_STATUS': '~/dns.json', 'HEARTH_HOME_SERVER_SERVICES_STATE': '~/services.json'}
            f = {'root-helper': '#!/bin/sh\n', 'dns-helper': 'print("x"); print("{}")\n', 'rules-helper': 'import os\nprint(os.environ.get("RULES", "{}"))\n', 'Games/x': ''}
            f.update(files or {})
            f = {k: v.replace('~/', '/tmp/home-is-here/') if k.endswith('home-server.json') and isinstance(v, str) else v for k, v in f.items()}
            r, took = super().one(rust, args, f, dict(e, **(env or {})), stdin, TOOLS if tools is None else tools, setup, timeout)
            for d in (r, r['files']):
                for k in ('out', 'err'):
                    if k in d:
                        d[k] = d[k].replace(self.shell, 'SHELL')
            r['files'] = {k: ('lock',) if k.endswith('.lock') else tuple(x.replace(self.shell, 'SHELL') for x in v) for k, v in r['files'].items() if not k.startswith('bin') and k != RT + 'drive-look'}
            if 'asked' in r['files']:      # the look at the drives runs on by itself: it may or may not have asked yet
                kind, mode, t = r['files'].pop('asked')
                t = ''.join(l for l in t.splitlines(True) if json.loads(l) != ['pkexec', ['root-helper', 'drives']])
                if t:
                    r['files']['asked'] = (kind, mode, t)
            return r, took
        finally:
            shutil.rmtree(self.shell, ignore_errors=True)

    def asked(self, r):
        return [json.loads(l) for l in r['files'].get('asked', ('', '', ''))[2].splitlines()]

    def run_all(self, commands, **kw):
        for c in commands:
            with self.subTest(' '.join(c)):
                self.same(*c, **kw)

    def test_settings(self):
        f = {SET: json.dumps({'mine': 1, 'web': {'on': True, 'perms': {'modes': False}}, 'gpuWatts': 100}), HS: json.dumps(ON), CONF: 'A=1\nexport NIMBUS_START_MODE="server"\n'}
        self.run_all([['status'], ['sleep-idle']] + [['set', k, v] for k in ('on', 'idlePower', 'webOn', 'scheduleOn', 'permServices', 'permModes', 'permPower', 'permDevices') for v in ('on', 'off', 'x')]
                     + [['set', k, v] for k in ('gpuWatts', 'idleMinutes', 'dim', 'off') for v in ('100', '10', '0', '7', '', '-1')] + [['set', 'nope', 'on']], files=f)
        for t in ('{"weekday": [{"at": "18:00", "mode": "game"}, {"at": "06:00", "mode": "server", "x": 1}], "weekend": [{"at": "10:00", "mode": "desktop"}]}', '{"weekday": [], "weekend": []}', '[]', '{', '',
                  '{"weekday": [{"at": "18:00", "mode": "game"}, {"at": "18:00", "mode": "server"}], "weekend": [{"at": "10:00", "mode": "desktop"}]}', '{"weekday": [{"at": "24:00", "mode": "game"}], "weekend": 5}'):
            self.same('schedule-set', files=f, env={'HEARTH_INPUT': t})
            self.same('schedule-set', files=f, stdin=t)
        for broken in ('{"on": tr', '[]', ''):
            self.run_all([['status'], ['set', 'on', 'on']], files={SET: broken, SET + '.bak': json.dumps({'gpuWatts': 80})})

    def test_the_dashboard(self):
        now = time.time()
        full = dict(her(now), **{SET: json.dumps({'on': True, 'web': {'on': True}, 'schedule': {'on': True, 'weekday': [{'at': '18:00', 'mode': 'game'}], 'weekend': [{'at': '18:00', 'mode': 'game'}]}}), HS: json.dumps(ON), 'dns.json': json.dumps(dict(DNS, at=now)),
                                 'services.json': json.dumps({'paused': ['jellyfin']}), '.config/nimbus/server-apps.json': '{}', '.config/nimbus/ai-engines.json': '{"colibri": {"model": "big"}}', 'run/hearth-steam-mode-failed': 'no Steam\n', 'run/nimbus-mode-now': 'server\n',
                                 ST + 'ai-team.json': json.dumps({'day': time.strftime('%Y-%m-%d'), 'total': 9, 'here': 5, 'sent': {'Ally|voice': 2, 'Zed|chat': 4}, 'senders': {'Zed': {'n': 4, 'last': 'hi', 'at': int(now)}, 'Web page': {'n': 9, 'kind': 'web'}},
                                                                  'lastEvent': {'who': 'Claude', 'via': 'Command Center', 'kind': 'chat', 'model': 'qwen3:30b', 'at': int(now)}}),
                                 ST + 'server-mode-events.json': json.dumps([{'at': 5, 'text': 'old'}, 7, {'text': 'Zed opened the web page', 'at': int(now)}])})
        ss = 'ESTAB 0 0 100.64.0.1:11434 100.64.0.3:5000\nESTAB 0 0 [::ffff:10.0.0.1]:8096 [fd7a::9]:1\nESTAB 0 0 127.0.0.1:8188 127.0.0.1:1\nESTAB 0 0 1.1.1.1:22 2.2.2.2:5\nshort\n'
        env = {'SS': ss, 'RUNNING': 'hearth-ollama.service hearth-comfyui.service hearth-colibri.service hearth-voice-studio.service hearth-ai-share.service', 'HER_APP': '0', 'RULES': json.dumps(RULES)}
        for c in ('dash', 'summary'):
            self.same(c, files=full, env=env, check=lambda r: self.assertEqual(self.json(r)['status']['title'], 'Needs a look'))
        r = self.json(self.same('dash', files=full, env=env))
        self.assertEqual([t['id'] for t in r['tiles']][:4], ['team', 'ithil', 'ai', 'colibri'])
        self.assertEqual({t['id']: t for t in r['tiles']}['apps']['rows'], [['Running', 'Minecraft']])      # was always "none": the state is "active"
        self.assertEqual(r['ithil']['today'], {'talks': 1, 'memories': 2, 'blocks': 1})
        self.assertEqual(r['team']['event'], 'Claude (Command Center) asked for a reply · answered by qwen3')
        for e in ({}, dict(env, GPU_TEMP='90'), dict(env, RUNNING='')):
            for t in (TOOLS, BARE):
                self.same('dash', env=e, tools=t)
                self.same('dash', files=dict(full, **{RT + 'paused.json': '["team", "ai", "x"]', RT + 'idle.json': '{"on": true}'}), env=e, tools=t)
        self.same('dash', env={'HEARTH_SERVER_DASH_FIXTURE': '~/f.json'}, files={'f.json': '{"host": "x", "tiles": [{"id": "a", "title": "A", "state": "off"}]}'})
        self.run_all([['ithil-brain', h] for h in ('24', '0', '1', '0.5', 'x', '1.2.3')], files=her(now), env=env)
        self.run_all([['dns'], ['rules'], ['ithil-brain', '24']], files={'dns.json': json.dumps(dict(DNS, at=now))}, env={'RULES': json.dumps(RULES)})

    def test_an_old_drive_record_is_looked_at_once_not_every_time(self):
        """The Python one started another look at every ask (every 4 seconds) until the first was done: fixed in the Rust one."""
        home = tempfile.mkdtemp()
        try:
            shutil.copy(os.path.join(SHELL, 'hearth_rust.py'), home)
            with open(os.path.join(home, 'hearth-home-server'), 'w') as f:
                f.write('import os, sys\nopen(os.path.join(os.environ["HOME"], "looks"), "a").write(" ".join(sys.argv[1:]) + "\\n")\n')
            e = {'PATH': '/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': home}
            if os.path.exists('/var/lib/hearth/home-server-drives.json'):
                self.skipTest('this PC has a real record')
            open(os.path.join(home, 'hearth-server-mode'), 'w').close()
            for _ in range(4):
                subprocess.run([os.path.join(home, 'hearth-server-mode'), 'dash'], executable=BIN, env=e, check=True, capture_output=True, timeout=60)
            time.sleep(1)
            with open(os.path.join(home, 'looks')) as f:
                self.assertEqual(f.read(), 'drives\n')
        finally:
            shutil.rmtree(home, ignore_errors=True)

    def test_services_and_power(self):
        for name in ('ai', 'pictures', 'voices', 'media', 'aishare', 'remote', 'team', 'colibri', 'ssh'):
            for action in ('restart', 'pause', 'resume', 'remove'):
                for env in ({'SAYS_PKEXEC': '{"ok": true}', 'RUNNING': 'sunshine.service'}, {'SAYS_PKEXEC': '{"error": "no ✓"}', 'EXIT_PKEXEC': '1', 'EXIT_CTL': '1', 'CTL_ERR': 'not found'}):
                    r = self.same('service', action, name, files={HS: json.dumps(ON), RT + 'paused.json': '["media", "team"]'}, env=env)
                    self.assertFalse([a for a in self.asked(r) if a[0] == 'podman'])
        nv = {'POWER_NOW': 'performance'}
        for f in ({}, {RT + 'idle.json': '{"on": true, "mode": "performance", "gpu": true}'}, {RT + 'idle.json': '{"on": true}'}, {SET: '{"idlePower": false}'}):
            for env in (nv, {'POWER_NOW': 'power-saver'}, {'EXIT_POWER': '1', 'EXIT_PKEXEC': '1'}):
                self.run_all([['idle-power', 'on'], ['idle-power', 'off'], ['leaving']], files=f, env=env)
        self.run_all([['power', 'sleep'], ['power', 'restart'], ['power', 'off'], ['power', 'x']], files={RT + 'idle.json': '{"on": true, "gpu": true}'})
        self.same('power', 'sleep', env={'EXIT_CTL': '1', 'CTL_ERR': 'refused'})
        for f in ({SET: '{"web": {"on": true}}', ST + 'server-mode-web.json': '{"pin": "made-up"}'}, {SET: '{"web": {"on": true}}'}, {}):
            self.same('web-apply', files=f)
            self.same('web-apply', files=f, env={'EXIT_CTL': '1', 'CTL_ERR': '\nno such unit\n'})

    def test_switching(self):
        for m in ('game', 'desktop', 'server', 'logout', 'setup'):
            self.same('go', m, env={'LABWC_PID': '1', 'HEARTH_WM': 'x'})
        self.same('go', 'desktop', env={'LABWC_PID': '1', 'HEARTH_SERVER_MODE': '1'}, files={RT + 'idle.json': '{"on": true, "gpu": true}'})
        self.same('go', 'desktop', env={'EXIT_MODE': '3', 'MODE_ERR': 'no ' * 90})
        self.run_all([['nudge']], files={'plan.json': '{}'})
        self.run_all([['nudge'], ['back'], ['countdown'], ['cancel']])
        self.same('back', files={'run/hearth-server-back': ''})
        self.same('back', files={'run/hearth-server-back': '', 'run/hearth-steam-mode-failed': 'x'})
        c = {RT + 'countdown.json': json.dumps({'action': {'kind': 'mode', 'to': 'game'}, 'to': 'game', 'deadline': time.time() + 900, 'total': 10, 'by': 'Zed'})}
        self.run_all([['countdown'], ['cancel']], files=c)
        for q in ('{"kind": "mode", "to": "game", "x": 1}', '{"kind": "mode", "to": "logout"}', '{"kind": "power", "what": "off"}', '{"kind": "service", "name": "ai", "action": "pause"}', '[]', '{', ''):
            self.same('request', env={'HEARTH_INPUT': q})
            self.same('request', stdin=q)

    def test_changes_to_the_ad_blocker_and_rules(self):
        for env in ({'SAYS_PKEXEC': '{"ok": true}'}, {'SAYS_PKEXEC': 'x\nerror: that name is taken', 'EXIT_PKEXEC': '1'}, {'EXIT_PKEXEC': '126'}, {'SAYS_PKEXEC': 'odd'}):
            self.run_all([['dns', 'cache', 'on'], ['dns', 'device', 'a', 'off'], ['dns', 'device', 'a'], ['dns', 'status'], ['rules', 'quiet-add', 'a', 'b', 'c', 'd'], ['rules', 'rule-remove', '1'], ['rules', 'x', 'y']], env=env)

    def test_the_agent(self):
        """It does what's waiting, then ends, with Server mode and the web page off."""
        def req(i, **k):
            return {RT + 'requests/%d-0.json' % i: json.dumps(k)}
        f = dict(req(1, kind='service', name='pictures', action='pause', **{'from': 'web'}), **req(2, kind='mode', to='desktop'), **req(3, kind='nope'), **{RT + 'requests/4-0.json': 'broken', RT + 'requests/.5.json': '{}'})
        for now in ('steam', 'desktop', 'server', ''):
            r = self.same('agent', files=dict(f, **{'run/nimbus-mode-now': now}), check=lambda r: self.assertEqual(self.json(r), {'agent': 'ended'}))
            self.assertFalse([k for k in r['files'] if re.search(r'requests/\d', k)])
        self.same('agent', files={RT + 'countdown.json': json.dumps({'action': {'kind': 'power', 'what': 'sleep'}, 'deadline': 5})}, check=lambda r: self.assertIn(['systemctl', ['suspend']], self.asked(r)))

    def test_only_one_agent_and_it_stops_when_asked(self):
        home = tempfile.mkdtemp()
        try:
            os.makedirs(home + '/.config/nimbus')
            with open(home + '/' + SET, 'w') as f:
                f.write('{"on": true}')
            e = {'PATH': '/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': home, 'HEARTH_HELPERS_BIN': BIN}
            cmd = ['python3', os.path.join(SHELL, self.program), 'agent']
            p = subprocess.Popen(cmd, env=e, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            time.sleep(2)
            for way in ('python', 'rust'):
                r = subprocess.run(cmd, env=dict(e, HEARTH_HELPERS=way), capture_output=True, text=True, timeout=30)
                self.assertEqual(json.loads(r.stdout), {'agent': 'already running'})
            p.send_signal(signal.SIGTERM)
            self.assertEqual(p.wait(10), -signal.SIGTERM)
            self.assertNotIn(b'takes over', p.stderr.read())
        finally:
            shutil.rmtree(home, ignore_errors=True)

    def test_what_stays_in_python_still_answers(self):
        self.run_all([['start-in'], ['start-in', 'desktop'], ['start-mode', 'server'], ['session-check'], ['nope'], [], ['web-html', '/nowhere']], files={SET: '{"on": true}', CONF: 'NIMBUS_START_MODE=game\n'}, err=False)
        r = self.same('pin-set', env={'HEARTH_INPUT': '12'})
        self.assertEqual(r['exit'], 1)


if __name__ == '__main__':
    unittest.main()
