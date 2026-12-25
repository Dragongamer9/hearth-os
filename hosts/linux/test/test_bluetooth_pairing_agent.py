#!/usr/bin/env python3
"""The owner's report of Dec 9, 2026 (chris-hearth): an Xbox Wireless Controller that had lost its bond couldn't be
paired from Settings > Bluetooth; bluetoothd said "No agent available for request type 2". Pairing ran
`bluetoothctl pair` with no pairing agent. Every place Hearth pairs a device asks bluetoothctl for one."""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
PLACES = ['hosts/linux/desktop/shell', 'hosts/hearth-ui/apps', 'hosts/linux/session', 'os/system_files']


class PairingAgent(unittest.TestCase):
    def test_every_pair_has_a_pairing_agent(self):
        found = 0
        for place in PLACES:
            for f in (ROOT / place).rglob('*'):
                if not f.is_file() or f.suffix in ('.png', '.jpg', '.svg', '.ttf', '.wav', '.ogg') or f.name == 'settings-index.js':
                    continue
                try:
                    text = f.read_text(encoding='utf-8')
                except (UnicodeDecodeError, OSError):
                    continue
                for m in re.finditer(r'bluetoothctl(?: --[\w=-]+(?: \d+)?)* pair\b', text):
                    found += 1
                    self.assertIn('--agent=', m.group(0), '%s pairs with no pairing agent: %s' % (f.relative_to(ROOT), m.group(0)))
        self.assertGreaterEqual(found, 1, "the Rust Settings' way with an older Mantel")
        self.assertIn('withAgent("pair", modelData.mac)', (ROOT / 'hosts/linux/desktop/shell/SetBluetooth.qml').read_text())
        self.assertIn('with_agent("pair", &mac', (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/bt.rs').read_text())


FAKE = r'''#!/usr/bin/env python3
# A pretend bluetoothctl: headphones seen twice (low energy and ordinary), that ask to confirm, as bluetoothd 5.88 does.
import os, sys
LE, BR = 'C3:CC:11:C4:9A:EE', 'C0:33:BC:B4:D2:7F'
st = os.environ['FAKE_STATE']
def has(x): return os.path.exists(os.path.join(st, x))
def put(x): open(os.path.join(st, x), 'w').close()
def note(x): open(os.path.join(st, 'log'), 'a').write(x + '\n')
def out(t, end='\n'): sys.stdout.write(t + end); sys.stdout.flush()
a = [x for x in sys.argv[1:] if x not in ('--timeout', '5')]
if a[:1] == ['devices']:
    out('Device %s LEA-Sesh ANC Active\nDevice %s LEA-Sesh ANC Active' % (LE, BR))
elif a[:1] == ['info']:
    out('Device %s (%s)\n\tName: LEA-Sesh ANC Active\n\tPaired: %s\n\tConnected: %s' % (a[1], 'random' if a[1] == LE else 'public',
        'yes' if has('paired' + a[1]) else 'no', 'yes' if has('on' + a[1]) else 'no'))
elif not a:
    agent = False
    while True:
        l = sys.stdin.readline()
        if not l: break
        c = l.split(); note(l.strip())
        if c[:1] == ['agent']: agent = True; out('Agent registered')
        elif c[:1] == ['default-agent']: out('Default agent request successful')
        elif c[:1] == ['pair']:
            if not agent: out('Failed to pair: org.bluez.Error.AuthenticationFailed'); continue
            if os.environ.get('FAKE_NO'): out('Failed to pair: org.bluez.Error.AuthenticationFailed'); continue
            out('Attempting to pair with ' + c[1]); out('\x1b[0;94m[agent]\x1b[0m Accept pairing (yes/no): ', '')
            if sys.stdin.readline().strip() == 'yes': put('paired' + c[1]); out('Pairing successful')
            else: out('Failed to pair: org.bluez.Error.AuthenticationRejected')
        elif c[:1] == ['trust']: out('Changing %s trust succeeded' % c[1])
        elif c[:1] == ['connect']:
            if not has('once'): put('once'); out('Failed to connect: org.bluez.Error.Failed br-connection-refused')
            else: put('on' + c[1]); out('Connection successful')
        elif c[:1] == ['quit']: break
'''


class Headphones(unittest.TestCase):
    """LEA-Sesh headphones on an HP Chromebook (Dec 24, 2026): every try ended in "No agent available for request type 2"."""

    def go(self, *args, **env):
        with tempfile.TemporaryDirectory() as d:
            p = pathlib.Path(d, 'bluetoothctl')
            p.write_text(FAKE)
            p.chmod(0o755)
            e = dict(os.environ, PATH=d + ':' + os.environ['PATH'], FAKE_STATE=d, **env)
            r = subprocess.run([sys.executable, str(ROOT / 'hosts/linux/desktop/shell/hearth-bt'), *args], capture_output=True, text=True, env=e, timeout=60)
            log = pathlib.Path(d, 'log')
            return r, log.read_text() if log.exists() else ''

    def test_it_answers_and_takes_the_half_with_sound(self):
        r, log = self.go('pair', 'C3:CC:11:C4:9A:EE')
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(json.loads(r.stdout)['mac'], 'C0:33:BC:B4:D2:7F', 'the low energy half was pressed')
        self.assertLess(log.index('agent NoInputNoOutput'), log.index('pair C0'))
        self.assertIn('connect C0:33:BC:B4:D2:7F\nconnect C0', log, 'turned down once right after pairing: asked again')

    def test_a_no_is_said_in_plain_words(self):
        r, _ = self.go('pair', 'C0:33:BC:B4:D2:7F', FAKE_NO='1')
        self.assertEqual(r.returncode, 1)
        self.assertIn('pairing mode', r.stdout)
        self.assertNotIn('org.bluez', r.stdout)

    def test_never_anything_but_an_address(self):
        r, log = self.go('pair', 'C0:33:BC:B4:D2:7F\nremove *')
        self.assertEqual((r.returncode, log), (1, ''))


if __name__ == '__main__':
    unittest.main()
