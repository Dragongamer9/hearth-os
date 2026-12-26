"""hearth-server-apps, both ways. Podman, systemctl, Hearth Link and Tailscale are stand-ins: what would change something is
written down word for word, in order, and must be the same. No real container is ever touched."""
import importlib.machinery
import importlib.util
import json
import os
import re
import sys
import unittest

from pair import ROOT, SHELL, Pair
from test_home_server import LOG

SET = '.config/nimbus/server-apps.json'
ST = '.local/state/nimbus/server-apps.json'
SEC = '.local/state/nimbus/server-apps-secrets.json'
UNITS = '.config/systemd/user/'
SRC = os.path.join(ROOT, 'hosts', 'hearth-helpers', 'src', 'server_apps')
TOOLS = {
    'podman': LOG + '''
if a[:2] == ["image", "exists"]:
    sys.exit(1 if os.environ.get("NOT_HERE", "-") in a[2] else 0)
note("podman", a)
if a[0] == "logs":
    print("\\n".join("line %d" % i for i in range(60))); sys.exit(int(os.environ.get("NO_LOGS", "0")))
''',
    'systemctl': LOG + '''
if "is-active" in a:
    s = "active" if any(x in a[-1] for x in os.environ.get("RUNNING", "-").split()) else "failed" if "immich" in a[-1] else "inactive"
    print(s); sys.exit(0 if s == "active" else 3)
note("systemctl", a)
''',
    'hearth-link': LOG + '''
if a[1] == "net.status":
    print(json.dumps({"running": True, "host": "Chris-PC.hearth.", "address": os.environ.get("HEARTH_IP", "10.77.0.1")})); sys.exit(0)
if a[1] == "net.cert.issue":
    note("hearth-link", a)
print("noise"); print(os.environ.get("CERT", '{"host": "chris-pc.hearth", "trusted": true, "cert": {"valid": true, "there": true}}')); sys.exit(int(os.environ.get("LINK_EXIT", "0")))
''',
    'tailscale': '#!/bin/sh\necho "${TS:-100.64.0.9}"\n',
}
ALL = {'apps': {'minecraft': {'on': True, 'eula': True, 'reach': 'tailscale', 'opts': {'memory': '6G', 'players': '3'}, 'mine': 1}, 'vaultwarden': {'on': True}, 'immich': {'on': True}, 'valheim': 5, 'urbackup': {'reach': 'x'}},
       'ntfy': {'on': True, 'topic': 'abc', 'x': 1}, 'worlds': {'at': '99:00', 'keep': 'x'}, 'zebra': []}
DATA = {'Server apps/Minecraft/world/level.dat': 'x', 'Server apps/Immich/library/p.jpg': 'x', 'Server apps/World backups/Minecraft/2026-12-01 0430.tar.gz': 'aa', 'Server apps/World backups/Minecraft/2026-12-02 0430 before update.tar.gz': 'b',
        'Server apps/World backups/Minecraft/notes.txt': '', SEC: '{"immich": {"db": "made-up-db-key"}, "valheim": {"password": "made-up-old"}}',
        ST: json.dumps({'minecraft': {'worldError': 'no room', 'installing': True, 'progress': 40, 'step': 'x'}, 'ntfy': {'last': {'at': 5, 'ok': True}}})}


class ServerApps(Pair):
    program = 'hearth-server-apps'
    fuzzy = ((r'hearth-[A-Za-z0-9]{16}\b', 'hearth-NEWTOPIC'), (r'broken-\d{8}-\d{6}', 'broken-WHEN'), (r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'WHEN'),
             (r'settings-notified/[0-9a-f]{16}', 'settings-notified/ONE'))

    def one(self, rust, args, files, env, stdin, tools, setup, timeout):
        def ready(home):
            for i, (base, _, names) in enumerate(os.walk(home + '/Server apps')):
                for j, n in enumerate(sorted(names)):
                    os.utime(os.path.join(base, n), (1700000000 + i * 100 + j,) * 2)
            if setup:
                setup(home)
        r, took = super().one(rust, args, files, env, stdin, TOOLS if tools is None else tools, ready, timeout)
        r['files'] = {k: ('lock',) if k.endswith('.lock') else v for k, v in r['files'].items() if not k.startswith('bin')}
        return r, took

    def asked(self, r):
        return [json.loads(l) for l in r['files'].get('asked', ('', '', ''))[2].splitlines()]

    def run_all(self, commands, **kw):
        for c in commands:
            with self.subTest(' '.join(c)):
                r = self.same(*c, **kw)
                # Nothing here ever runs, stops, removes or downloads a container, and all its data is still there.
                self.assertFalse([a for a in self.asked(r) if a[0] == 'podman' and a[1][0] != 'logs'])
                for f in (kw.get('files') or {}):
                    if f.startswith('Server apps/'):
                        self.assertIn(f, r['files'])

    def test_the_catalog_and_the_services_are_the_python_ones(self):
        sys.path.insert(0, SHELL)
        loader = importlib.machinery.SourceFileLoader('server_apps_py', os.path.join(SHELL, 'hearth-server-apps'))
        m = importlib.util.module_from_spec(importlib.util.spec_from_loader('server_apps_py', loader))
        loader.exec_module(m)
        with open(os.path.join(SRC, 'catalog.json'), encoding='utf-8') as f:
            self.assertEqual(json.load(f), json.loads(json.dumps(m.CATALOG)))
        m.script, m.settings_raw_worlds = lambda: '@SCRIPT@', lambda: {'at': '12:34'}
        with open(os.path.join(SRC, 'units.json'), encoding='utf-8') as f:
            self.assertEqual({k: v.replace('@AT@', '12:34') for k, v in json.load(f).items()}, m.unit_texts())

    def test_what_the_pages_show(self):
        for files in ({}, dict(DATA, **{SET: json.dumps(ALL)}), dict(DATA, **{SET: json.dumps(ALL)[:50]}), {SET: '[]'}):
            for env in ({}, {'RUNNING': 'minecraft vaultwarden', 'TS': '192.168.1.1'}, {'NOT_HERE': 'immich', 'HEARTH_IP': '192.168.1.2'}, {'CERT': '{"cert": {"valid": false, "why": "expired", "there": true}}'}, {'CERT': '{"error": "off"}'}, {'LINK_EXIT': '1', 'CERT': '{}'}):
                self.run_all([['list'], ['quick'], ['worlds'], ['ntfy'], ['logs', 'minecraft']], files=files, env=env)
        r = self.same('list', files=dict(DATA, **{SET: json.dumps(ALL)}), env={'RUNNING': 'minecraft'})
        self.assertNotIn('made-up', r['out'])
        self.assertEqual({a['id']: a['state'] for a in self.json(r)['apps'] if a['on']}, {'minecraft': 'active', 'vaultwarden': 'inactive', 'immich': 'failed'})
        self.run_all([['list'], ['quick'], ['worlds']], tools={'systemctl': TOOLS['systemctl']}, files={SET: json.dumps(ALL)})
        self.same('logs', 'minecraft', env={'NO_LOGS': '1'})

    def test_switches(self):
        f = dict(DATA, **{SET: json.dumps(ALL)})
        horizon = {'.local/share/horizon-launcher/versions/1/.local/horizon-client/26.3/horizon-resources.json': '{}', 'Server apps/Horizon/engine/current/horizon-server': '', 'Server apps/Horizon/engine/current/horizon-engine': ''}
        self.run_all([['set', i, 'on', v] for i in ('minecraft', 'horizon', 'valheim', 'terraria', 'vaultwarden', 'immich', 'nope') for v in ('on', 'off', 'x')]
                     + [['set', 'minecraft', 'reach', 'home'], ['set', 'minecraft', 'reach', 'x'], ['set', 'minecraft', 'eula', 'off'], ['set', 'horizon', 'eula', 'on'], ['set', 'ntfy', 'eula', 'on'], ['set', 'ntfy', 'x', 'on'], ['set', 'ntfy', 'reach', 'home']], files=f)
        self.run_all([['set', 'horizon', 'on', 'on']], files=dict(horizon, **{SET: '{"apps": {"horizon": {"eula": true}}}'}))
        self.run_all([['set', 'horizon', 'on', 'on']], files=dict(horizon, **{SET: '{"apps": {"horizon": {"eula": true}, "minecraft": {"on": true}}}'}))
        self.run_all([['set', 'terraria', 'on', 'on']], env={'NOT_HERE': 'terraria'})
        # Its services' files are already right: they aren't written again.
        r = self.same('set', 'terraria', 'on', 'on')
        self.assertIn(['systemctl', ['--user', 'daemon-reload']], self.asked(r))
        self.assertEqual(len([k for k in r['files'] if k.startswith(UNITS) and k.count('/') == 3 and not k.endswith(('.lock', '.bak'))]), 7)

    def test_options_and_passwords(self):
        f = dict(DATA, **{SET: json.dumps(ALL)})
        self.run_all([['opt', 'minecraft', 'memory', '8G'], ['opt', 'minecraft', 'memory', '9G'], ['opt', 'minecraft', 'nope', '1'], ['opt', 'valheim', 'serverName', "Sam's"], ['opt', 'valheim', 'serverName', 'a;b'],
                      ['opt', 'navidrome', 'music', '~/My music'], ['opt', 'navidrome', 'music', '/etc'], ['opt', 'nope', 'a', 'b']], files=f)
        for i in ('valheim', 'palworld', 'minecraft', 'nope'):
            for pw in ('made-up words', 'abc', '', ' made-up ', 'x' * 65, 'made-up\nmore'):
                for files in (f, {}):
                    r = self.same('password', i, files=files, env={'HEARTH_INPUT': pw})
                    self.assertNotIn('made-up', r['out'] + r['err'] + json.dumps(self.asked(r)))
                    if SEC in r['files']:
                        if r['exit'] == 0:
                            self.assertEqual(r['files'][SEC][1], '0o600')
                        self.assertEqual('made-up-db-key' in r['files'][SEC][2], bool(files))

    def test_damaged_passwords_are_never_started_over(self):
        """The Python one starts them over, and Immich's key to its own database goes with them: the Rust one says so and stops."""
        for broken in ('{"immich": {"db": "made-up-db', '[]'):
            r, _ = self.one(True, ['password', 'valheim'], {SEC: broken}, {'HEARTH_INPUT': 'made-up new'}, None, None, None, 60)
            self.assertEqual((r['exit'], r['files'][SEC][2]), (1, broken))
            self.assertIn('nothing was changed', r['out'])

    def test_worlds_ntfy_and_https(self):
        for f in (dict(DATA, **{SET: json.dumps(ALL)}), {}):
            self.run_all([['worlds-set', 'on', 'off'], ['worlds-set', 'on', 'on'], ['worlds-set', 'at', '05:15'], ['worlds-set', 'at', '25:00'], ['worlds-set', 'keep', '30'], ['worlds-set', 'keep', '0'], ['worlds-set', 'keep', 'x'], ['worlds-set', 'x', 'on'],
                          ['ntfy-set', 'on', 'on'], ['ntfy-set', 'on', 'off'], ['ntfy-set', 'alerts', 'off'], ['ntfy-set', 'apps', 'x'], ['ntfy-set', 'server', ' http://pc:2586/ '], ['ntfy-set', 'server', 'ftp://x'], ['ntfy-set', 'topic', 'new'],
                          ['ntfy-set', 'topic', 'a b'], ['ntfy-set', 'topic', 'mine'], ['ntfy-set', 'x', 'y'], ['https-renew', 'vaultwarden'], ['https-renew', 'minecraft']], files=f)
            self.run_all([['https-renew', 'vaultwarden']], files=f, env={'LINK_EXIT': '1', 'CERT': '{"error": "Your certificate authority isn\'t here"}'})

    def test_what_stays_in_python_still_answers(self):
        self.same('remove', 'nope')
        self.same('nope', 'x')
        self.same()
        r = self.same('stop', 'terraria')
        self.assertEqual(self.asked(r), [['podman', ['stop', '--ignore', '-t', '30', 'hearth-app-terraria']]])
        r = self.same('remove', 'terraria', files=DATA)
        self.assertTrue(all(re.search('rmi', json.dumps(a)) for a in self.asked(r) if a[0] == 'podman'))


if __name__ == '__main__':
    unittest.main()
