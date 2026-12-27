"""HTTPS on the Hearth network (docs/TAILSCALE-MOVE.md, "HTTPS on the Hearth network"; the owner, Dec 10, 2026:
"Hearth makes the certificate"). The Python half, with stand-ins for Hearth Link, systemctl and the system's trust
store (nothing here touches this machine's real one):

- hearth-server-apps: Vaultwarden's secure address https://<pc>.hearth:8223 shown as it is right now (ready, waiting
  for the network, no certificate yet, starting), with the step that fixes it; its https front (a unit of its own,
  enabled only while the app is on, started and stopped with it) really serving TLS in front of the app's port and
  taking a renewed certificate without a restart; Tailscale's way stays as it was.
- hearth-link-settings: the certificate calls, and Make it trusted running Hearth Link's root script on stdin through
  polkit's own box (never on a command line), with plain words when the password isn't given.
- Both Settings apps wired to it, in the Hearth network's own section (red flag 24), and no key anywhere in the repo.
"""
import sys
sys.dont_write_bytecode = True
import asyncio
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import socket
import ssl
import subprocess
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
HOST = 'chris-pc.hearth'


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


def status(valid=True, there=True, trusted=True, why='', file='/x/tls.pem'):
    return {'host': HOST, 'address': '10.77.12.34', 'trusted': trusted,
            'ca': {'known': True, 'here': True, 'holder': "Chris's PC", 'holderId': 'ab' * 32, 'id': '0a1b2c3d4e5f'},
            'cert': {'there': there, 'valid': valid, 'why': why, 'file': file, 'names': [HOST], 'ips': ['10.77.12.34'],
                     'notAfter': int(time.time()) + 20 * 86400, 'daysLeft': 20, 'renewDue': not valid}}


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.tmp.name
        self.env = {'XDG_CONFIG_HOME': t + '/config', 'XDG_STATE_HOME': t + '/state', 'XDG_RUNTIME_DIR': t + '/run',
                    'HEARTH_SERVER_APPS_DATA': t + '/Server apps', 'HEARTH_HOME_SERVER_ALERT_STATE': t + '/alerts.json'}
        self.old = {k: os.environ.get(k) for k in self.env}
        os.environ.update(self.env)
        os.makedirs(t + '/run', exist_ok=True)
        self.m = load(SHELL / 'hearth-server-apps', 'hearth_server_apps_https')
        self.calls = []
        self.images = set()
        self.active = {}
        self.link = {'net.cert.status': status()}
        self.issued = 0

        def cmd(args, timeout=60, env=None):
            self.calls.append(list(args))
            if args[:2] == ['hearth-link', 'call']:
                name = args[2]
                if name == 'net.cert.issue':
                    self.issued += 1
                v = self.link.get(name)
                if v is None:
                    return 1, '{"error": "Unknown command: %s"}\n' % name
                if isinstance(v, str):
                    return 1, json.dumps({'error': v}) + '\n'
                return 0, 'hearth-link: some line on stderr\n' + json.dumps(v) + '\n'
            if args[:3] == ['podman', 'image', 'exists']:
                return (0, '') if args[3] in self.images else (1, '')
            if args[:3] == ['systemctl', '--user', 'is-active']:
                s = self.active.get(args[3], 'inactive')
                return (0 if s == 'active' else 3), s + '\n'
            return 0, ''
        self.m.cmd = cmd
        self.m.have = lambda n: n in ('podman', 'tailscale', 'hearth-link')
        self.m.ts_ip4 = lambda: '100.64.20.18'
        self.m.lan_ip = lambda: '192.168.1.20'
        self.m.hearth_ip = lambda: '10.77.12.34'
        self.m.listening = lambda ip, port, timeout=0.5: True

    def tearDown(self):
        for k, v in self.old.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        self.tmp.cleanup()

    def install(self, aid):
        for r in self.m.CATALOG[aid]['images']:
            self.images.add(r)

    def vw(self):
        return {a['id']: a for a in self.m.list_apps()['apps']}['vaultwarden']


class SecureAddress(Base):
    def test_vaultwarden_has_one_and_the_others_dont(self):
        self.assertEqual(self.m.CATALOG['vaultwarden']['https'], 8223)
        self.assertIn('Hearth network', self.m.CATALOG['vaultwarden']['desc'])
        self.assertIn('tailscale serve', self.m.CATALOG['vaultwarden']['desc'], "Tailscale's way stays during the move")
        for aid, a in self.m.CATALOG.items():
            if aid != 'vaultwarden':
                self.assertIsNone(self.m.https_view(aid, True))

    def test_not_installed_shows_none_and_asks_nothing(self):
        self.assertIsNone(self.vw()['https'])
        self.assertFalse(any(c[:2] == ['hearth-link', 'call'] for c in self.calls))

    def test_ready_shows_the_hearth_name_and_port(self):
        self.install('vaultwarden')
        self.m.switch('vaultwarden', True)
        self.active['hearth-app@vaultwarden.service'] = 'active'
        h = self.vw()['https']
        self.assertEqual((h['state'], h['url'], h['fix'], h['trusted']), ('ready', 'https://chris-pc.hearth:8223', '', True))
        # Tailscale's address and the app's own stay exactly as they were.
        self.assertTrue(any(a['where'] == 'Tailscale' and a['url'].startswith('http://') and a['url'].endswith(':8222') for a in self.vw()['addresses']))

    def test_each_state_says_why_and_what_fixes_it(self):
        self.install('vaultwarden')
        self.m.switch('vaultwarden', True)
        self.active['hearth-app@vaultwarden.service'] = 'active'
        # The network is off here.
        self.m.hearth_ip = lambda: ''
        h = self.vw()['https']
        self.assertEqual((h['state'], h['fix']), ('no-network', 'network'))
        self.assertIn('Settings › Hearth network', h['why'])
        self.m.hearth_ip = lambda: '10.77.12.34'
        # No certificate yet, and one that needs making again.
        self.link['net.cert.status'] = status(valid=False, there=False)
        h = self.vw()['https']
        self.assertEqual((h['state'], h['fix']), ('no-cert', 'renew'))
        self.link['net.cert.status'] = status(valid=False, why='it ran out')
        self.assertIn('it ran out', self.vw()['https']['why'])
        # Not answering yet on its port: starting (checked live, never assumed).
        self.link['net.cert.status'] = status()
        self.m.listening = lambda ip, port, timeout=0.5: False
        self.assertEqual(self.vw()['https']['state'], 'starting')
        # The app itself is stopped.
        self.active['hearth-app@vaultwarden.service'] = 'inactive'
        self.assertEqual(self.vw()['https']['state'], 'off')
        # Hearth Link not answering: said in words, never an empty row.
        self.link.pop('net.cert.status')
        h = self.vw()['https']
        self.assertEqual(h['state'], 'no-link')
        self.assertTrue(h['why'])
        self.m.have = lambda n: n in ('podman', 'tailscale')
        self.assertIn('Hearth Store', self.vw()['https']['why'])

    def test_listing_never_saves_anything(self):
        self.install('vaultwarden')
        self.vw()
        self.assertFalse(os.path.exists(self.m.SETTINGS))
        self.assertEqual(self.issued, 0, 'looking never makes a certificate')


class Units(Base):
    def test_its_own_unit_only_while_the_app_is_on(self):
        self.install('vaultwarden')
        self.m.switch('vaultwarden', True)
        self.assertIn(['systemctl', '--user', 'enable', 'hearth-app-https@vaultwarden.service'], self.calls)
        self.assertIn(['systemctl', '--user', 'start', 'hearth-app-https@vaultwarden.service'], self.calls)
        self.m.switch('vaultwarden', False)
        self.assertIn(['systemctl', '--user', 'disable', 'hearth-app-https@vaultwarden.service'], self.calls)
        self.assertIn(['systemctl', '--user', 'stop', 'hearth-app-https@vaultwarden.service'], self.calls)
        # Other apps never touch it.
        self.calls.clear()
        self.install('terraria')
        self.m.switch('terraria', True)
        self.assertFalse(any('hearth-app-https' in ' '.join(c) for c in self.calls))

    def test_the_unit_is_tied_to_the_app_and_never_to_starting_the_pc(self):
        self.m.ensure_units()
        u = (pathlib.Path(self.m.UNIT_DIR) / 'hearth-app-https@.service').read_text()
        for want in ('PartOf=hearth-app@%i.service', 'After=hearth-app@%i.service', 'WantedBy=hearth-app@%i.service',
                     'StartLimitBurst=4', 'Restart=on-failure', ' https %i'):
            self.assertIn(want, u)
        for never in ('graphical', 'default.target', 'multi-user', 'gamescope'):
            self.assertNotIn(never, u)
        self.assertNotIn('[Install]', (pathlib.Path(self.m.UNIT_DIR) / 'hearth-app@.service').read_text())
        self.assertFalse((ROOT / 'os/system_files/usr/lib/systemd/user/hearth-app-https@.service').exists())

    def test_the_https_port_counts_for_clashes(self):
        self.install('vaultwarden')
        self.m.switch('vaultwarden', True)
        self.m.CATALOG['ntfy']['ports'] = [(8223, 'tcp')]
        self.install('ntfy')
        with self.assertRaisesRegex(self.m.Fail, 'Vaultwarden'):
            self.m.switch('ntfy', True)

    def test_try_again_makes_the_certificate_and_starts_it_again(self):
        self.install('vaultwarden')
        self.m.switch('vaultwarden', True)
        self.link['net.cert.issue'] = status()
        self.calls.clear()
        r = self.m.https_renew('vaultwarden')
        self.assertEqual(self.issued, 1)
        self.assertIn(['systemctl', '--user', 'restart', 'hearth-app-https@vaultwarden.service'], self.calls)
        self.assertIn('ready', r['note'])
        self.link['net.cert.issue'] = "Your certificate authority is on Chris's PC, which didn't answer. Wake it, then try again"
        with self.assertRaisesRegex(self.m.Fail, 'Wake it'):
            self.m.https_renew('vaultwarden')
        with self.assertRaises(self.m.Fail):
            self.m.https_renew('terraria')


@unittest.skipUnless(shutil.which('openssl'), 'needs openssl')
class Front(Base):
    """The https front for real: a self-made certificate (openssl, in a temporary folder) in front of a small server
    on 127.0.0.1, a client that checks the certificate, and a renewal taken while it runs."""

    def cert(self, d, name):
        key, crt = os.path.join(d, name + '.key'), os.path.join(d, name + '.crt')
        subprocess.run(['openssl', 'req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:P-256', '-nodes',
                        '-keyout', key, '-out', crt, '-days', '1', '-subj', '/CN=' + HOST,
                        '-addext', 'subjectAltName=DNS:%s,IP:127.0.0.1' % HOST], check=True, capture_output=True)
        return crt, pathlib.Path(crt).read_text() + pathlib.Path(key).read_text()

    def test_serves_tls_in_front_of_the_app_and_takes_a_renewed_certificate(self):
        d = self.tmp.name
        crt1, b1 = self.cert(d, 'one')
        crt2, b2 = self.cert(d, 'two')
        bundle = os.path.join(d, 'tls.pem')
        pathlib.Path(bundle).write_text(b1)
        os.chmod(bundle, 0o600)
        # The "app": answers each line with OK and the line.
        app = socket.socket()
        app.bind(('127.0.0.1', 0))
        app.listen(5)
        inner = app.getsockname()[1]

        def serve_app():
            while True:
                try:
                    c, _ = app.accept()
                except OSError:
                    return
                with c:
                    data = c.recv(100)
                    c.sendall(b'OK ' + data)
        threading.Thread(target=serve_app, daemon=True).start()
        probe = socket.socket()
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
        probe.close()
        here = {'ip': '127.0.0.1'}
        self.m.hearth_ip = lambda: here['ip']
        loop_done = threading.Event()

        def run():
            asyncio.run(self.m._front('127.0.0.1', port, inner, bundle, check_every=0.2))
            loop_done.set()
        threading.Thread(target=run, daemon=True).start()

        def ask(cafile):
            ctx = ssl.create_default_context(cafile=cafile)
            for _ in range(50):
                try:
                    with socket.create_connection(('127.0.0.1', port), timeout=2) as s:
                        with ctx.wrap_socket(s, server_hostname=HOST) as t:
                            t.sendall(b'hello')
                            return t.recv(100)
                except ConnectionRefusedError:
                    time.sleep(0.1)
            raise AssertionError('the front never listened')
        self.assertEqual(ask(crt1), b'OK hello')
        # Renewed (Hearth Link writes the file again): the next connection gets the new one, no restart.
        time.sleep(0.05)
        pathlib.Path(bundle).write_text(b2)
        os.utime(bundle, ns=(time.time_ns() + 10**9, time.time_ns() + 10**9))
        for _ in range(40):
            try:
                if ask(crt2) == b'OK hello':
                    break
            except ssl.SSLError:
                time.sleep(0.1)
        else:
            self.fail('the renewed certificate was never used')
        with self.assertRaises(ssl.SSLError):
            ask(crt1)
        # The network goes off: it stops listening (the service waits for it again).
        here['ip'] = ''
        self.assertTrue(loop_done.wait(5))
        app.close()


class Plumbing(Base):
    def test_hearth_links_answers_are_read_in_words(self):
        self.assertEqual(self.m.link_call('net.cert.status')[0]['host'], HOST)
        v, err = self.m.link_call('net.cert.nothing')
        self.assertIsNone(v)
        self.assertIn('Unknown command', err)
        self.m.have = lambda n: False
        self.assertIn('Hearth Store', self.m.link_call('net.cert.status')[1])

    def test_the_service_waits_asleep_and_never_prints_a_key(self):
        # No network: it says so once and sleeps (it never gives up while the app is on).
        self.m.hearth_ip = lambda: ''
        said = []
        self.m.log = said.append
        with mock.patch.object(self.m.time, 'sleep', side_effect=[None, StopIteration]):
            with self.assertRaises(StopIteration):
                self.m.https_serve('vaultwarden')
        self.assertEqual(len(said), 1)
        self.assertIn('Hearth network', said[0])
        src = (SHELL / 'hearth-server-apps').read_text()
        self.assertNotIn('PRIVATE KEY', src)


hls = load(SHELL / 'hearth-link-settings', 'hearth_link_settings_https')


class LinkSettings(unittest.TestCase):
    GOT = {'run': ['pkexec', '/bin/bash', '-s'], 'script': 'set -eu\necho trusted\n', 'remove': 'echo gone\n',
           'status': {'trusted': False}}

    def test_the_calls(self):
        self.assertEqual(hls.request(['cert-status']), ('net.cert.status', {}))
        self.assertEqual(hls.request(['cert-issue']), ('net.cert.issue', {'make': False}))
        self.assertEqual(hls.request(['cert-issue', 'make']), ('net.cert.issue', {'make': True}))
        self.assertEqual(hls.request(['cert-save']), ('net.cert.ca.save', {}))
        for bad in (['cert-issue', 'please'], ['cert-status', 'x'], ['cert-save', '/etc/passwd']):
            with self.assertRaises(hls.Fail):
                hls.request(bad)

    def trust(self, got, rc=0, err='', after=True):
        ran = []

        def fake_link(cmd, args, timeout=120):
            return got if cmd == 'net.cert.trust.script' else {'trusted': after, 'ca': {'known': True}}

        def fake_run(argv, **kw):
            ran.append((argv, kw.get('input')))
            return subprocess.CompletedProcess(argv, rc, '', err)
        with mock.patch.object(hls, 'link', fake_link), mock.patch.object(hls.subprocess, 'run', fake_run):
            return hls.cert_trust(), ran

    def test_make_it_trusted_runs_the_script_on_stdin_once(self):
        out, ran = self.trust(self.GOT)
        self.assertEqual(ran, [(['pkexec', '/bin/bash', '-s'], 'set -eu\necho trusted\n')])
        self.assertTrue(out['trusted'])
        # Already trusted: no password box.
        out, ran = self.trust(dict(self.GOT, status={'trusted': True}))
        self.assertEqual(ran, [])

    def test_nothing_else_is_ever_run_as_admin_and_failures_say_why(self):
        for got in (dict(self.GOT, run=['pkexec', '/bin/sh', '-c', 'id']), dict(self.GOT, script=''), {}):
            with self.assertRaises(hls.Fail):
                self.trust(got)
        with self.assertRaises(hls.Fail) as e:
            self.trust(self.GOT, rc=126)
        self.assertIn("password wasn't given", str(e.exception))
        with self.assertRaises(hls.Fail) as e:
            self.trust(self.GOT, rc=3, err='this system has no update-ca-certificates (the ca-certificates package)\n')
        self.assertIn('update-ca-certificates', str(e.exception))
        # Live: if the system still doesn't list it, it says so instead of claiming it worked (red flag 18).
        with self.assertRaises(hls.Fail) as e:
            self.trust(self.GOT, after=False)
        self.assertIn("still doesn't", str(e.exception))


class Wiring(unittest.TestCase):
    def test_mantels_pages(self):
        net = (SHELL / 'SetHearthNet.qml').read_text()
        for want in ('"cert-status"', '"cert-trust"', '"cert-issue", "make"', '"cert-save"', 'Make it trusted', 'Trusted on this'):
            self.assertIn(want, net)
        apps = (SHELL / 'SetHomeApps.qml').read_text()
        for want in ('card.a.https', '"https-renew"', 'SettingsNav.openPage("hearth-network")'):
            self.assertIn(want, apps)

    def test_the_rust_settings_pages(self):
        hnet = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/hnet.rs').read_text()
        for want in ('"net.cert.status"', '"net.cert.trust.script"', '"net.cert.issue"', '"net.cert.ca.save"', 'Make it trusted', 'Trusted on this'):
            self.assertIn(want, hnet)
        svc = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/hs/services.rs').read_text()
        self.assertIn('"https-renew"', svc)
        self.assertIn('Msg::Go("hearth-network")', svc)

    def test_its_own_section_and_found_by_search(self):
        pages = (SHELL / 'settings-pages.js').read_text()
        rust = (ROOT / 'hosts/hearth-ui/apps/settings/src/pages_list.rs').read_text()
        for t in (pages, rust):
            line = next(l for l in t.splitlines() if 'id: "hearth-network"' in l)
            for w in ('https', 'certificate', 'trusted', 'bitwarden'):
                self.assertIn(w, line)

    def test_the_design_is_written_down_and_no_key_is_in_the_repo(self):
        doc = (ROOT / 'docs/TAILSCALE-MOVE.md').read_text()
        self.assertIn('## HTTPS on the Hearth network', doc)
        rs = (ROOT / 'hosts/hearth-link/src/cert.rs').read_text()
        for f in (doc, rs, (SHELL / 'hearth-server-apps').read_text(), (SHELL / 'hearth-link-settings').read_text()):
            self.assertNotIn('-----BEGIN PRIVATE KEY-----', f)
            self.assertNotIn('-----BEGIN EC PRIVATE KEY-----', f)


if __name__ == '__main__':
    unittest.main()
