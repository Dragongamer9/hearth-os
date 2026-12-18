"""The cooler's screen stays on when the screens go off for idle (chris-hearth, Dec 17, 2026: DP-3, his Corsair
Nautilus LCD, kept turning itself off: Settings › Power's "Turn the screen off after" and Server mode's dark screen ran
`wlopm --off '*'`, every screen). Now hearth-screen-power leaves a cooler's screen on unless he chooses "Turn off with
the other screens when the PC is idle" (cooler-screen.json "offIdle"), in the Cooler Screen app and both Settings apps."""
import json
import os
import pathlib
import stat
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.path.insert(0, str(SHELL))
import hearth_main_screen as hms  # noqa: E402


def put(path, data):
    with open(path, 'wb' if isinstance(data, bytes) else 'w') as f:
        f.write(data)

# DP-3's EDID from his log K3GY-3U2W-VC (Dec 16).
NAUTILUS = bytes.fromhex(
    '00ffffffffffff000e4deb000100000015240104800705780a0dc9a057479827'
    '12484c00000001010101010101010101010101010101810c808621e026109678'
    '46044634000000 1e000000000000000000000000000000000000000000fd0016'.replace(' ', '') +
    '480f5a1e000a202020202020000000fc004e617574696c7573204c43440a0036')
TV = bytearray(NAUTILUS)
TV[21], TV[22] = 121, 68
TV[113:126] = b'Beyond TV\n   '


class CoolerIdle(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.drm = os.path.join(self.d, 'drm')
        for name, edid, status in (('card0-DP-3', NAUTILUS, 'connected'), ('card0-HDMI-A-1', bytes(TV), 'connected'),
                                   ('card0-DP-1', b'', 'disconnected')):
            os.makedirs(os.path.join(self.drm, name))
            put(os.path.join(self.drm, name, 'status'), status + '\n')
            put(os.path.join(self.drm, name, 'edid'), edid)
        os.makedirs(os.path.join(self.drm, 'card0'))
        self.cfg = os.path.join(self.d, 'config')
        os.makedirs(os.path.join(self.cfg, 'nimbus'))
        self.conf = os.path.join(self.cfg, 'nimbus', 'cooler-screen.json')
        self.bin = os.path.join(self.d, 'bin')
        os.makedirs(self.bin)
        self.calls = os.path.join(self.d, 'calls')
        wl = os.path.join(self.bin, 'wlopm')
        put(wl, '#!/bin/sh\nif [ $# -eq 0 ]; then printf "DP-3 on\\nHDMI-A-1 on\\n"; exit 0; fi\n'
                            'echo "$*" >> "%s"\n' % self.calls)
        os.chmod(wl, os.stat(wl).st_mode | stat.S_IEXEC)

    def test_the_nautilus_lcd_is_told_from_its_edid(self):
        self.assertEqual(len(NAUTILUS), 128)
        self.assertEqual(hms.edid_name(NAUTILUS), 'Nautilus LCD')
        self.assertEqual(hms.edid_name(bytes(TV)), 'Beyond TV')
        self.assertEqual(hms.edid_name(b''), '')
        self.assertEqual(hms.coolers(self.drm), ['DP-3'])

    def test_it_stays_on_unless_you_choose(self):
        self.assertEqual(hms.idle_exempt(self.drm, self.conf), ['DP-3'], 'no file yet: stays on')
        put(self.conf, json.dumps({'offIdle': True, 'on': True}))
        self.assertEqual(hms.idle_exempt(self.drm, self.conf), [], 'your choice: goes dark with the others')
        put(self.conf, json.dumps({'offIdle': False}))
        self.assertEqual(hms.idle_exempt(self.drm, self.conf), ['DP-3'])
        put(self.conf, '{broken')
        self.assertEqual(hms.idle_exempt(self.drm, self.conf), ['DP-3'], "a file that can't be read: stays on")
        self.assertEqual(open(self.conf).read(), '{broken', 'never written (red flag 9)')

    def power(self, what):
        env = dict(os.environ, PATH=self.bin + os.pathsep + os.environ.get('PATH', ''), HEARTH_SCREENS_SYS=self.drm,
                   XDG_CONFIG_HOME=self.cfg, HEARTH_WM='', XDG_CURRENT_DESKTOP='Hearth')
        r = subprocess.run(['sh', str(SHELL / 'hearth-screen-power'), what], env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        got = open(self.calls).read().splitlines() if os.path.exists(self.calls) else []
        if os.path.exists(self.calls):
            os.remove(self.calls)
        return got

    def test_screen_off_leaves_the_cooler_on(self):
        self.assertEqual(self.power('off'), ['--off HDMI-A-1'])
        self.assertEqual(self.power('on'), ['--on *'])
        put(self.conf, json.dumps({'offIdle': True}))
        self.assertEqual(self.power('off'), ['--off *'])

    def test_every_caller_goes_through_hearth_screen_power(self):
        # IdlePower.qml (Settings › Power), ServerDash.qml and the Rust Server app all turn screens off through it.
        for f in ('IdlePower.qml', 'ServerDash.qml'):
            t = (SHELL / f).read_text()
            self.assertIn('hearth-screen-power', t, f)
            self.assertNotIn("wlopm --off", t, f)
        self.assertIn('hearth-screen-power', (ROOT / 'hosts/hearth-ui/apps/server/src/main.rs').read_text())

    def test_the_choice_is_in_the_app_and_both_settings(self):
        self.assertIn('"offIdle"', (ROOT / 'hosts/hearth-ui/apps/cooler-screen/src/view.rs').read_text())
        self.assertIn('off_idle: yes(v, "offIdle", false)', (ROOT / 'hosts/hearth-ui/apps/cooler-screen/src/conf.rs').read_text())
        self.assertIn('b(cf, "offIdle", false)', (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/cooler.rs').read_text())
        q = (SHELL / 'SetCoolerScreen.qml').read_text()
        self.assertIn('page.v("offIdle", false)', q)
        self.assertIn('page.change({ offIdle: on })', q)
        self.assertIn('Turn off with the other screens when the PC is idle', (SHELL / 'settings-index.js').read_text())


if __name__ == '__main__':
    unittest.main()
