"""The main screen (the owner, Dec 3, 2026: "I need my tv as my main monitor", after a Corsair Nautilus LCD cooler's
little DisplayPort screen took the desktop): your pick from Settings › Display is kept by model and serial and found
again on another port; a cooler's screen is never the main screen, a desktop or Game Mode's screen; Mantel asks one
place (MainScreen.qml) instead of taking the first screen; Game Mode tells gamescope the main screen and starts again
without it if gamescope closes at once."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
SESSION = ROOT / 'hosts/linux/session/nimbus-session'
sys.path.insert(0, str(SHELL))
import hearth_main_screen as hms  # noqa: E402

TV = {'name': 'HDMI-A-1', 'model': 'TCL 55S455', 'serial': 'ABC123', 'internal': False}
LCD = {'name': 'DP-3', 'model': 'Nautilus LCD', 'serial': '0001', 'internal': False}
DESK = {'name': 'DP-1', 'model': 'DELL U2723QE', 'serial': 'X9', 'internal': False}


def edid(name, serial):
    """A minimal 128-byte EDID with a monitor name (0xFC) and serial (0xFF) descriptor."""
    b = bytearray(128)
    b[0:8] = b'\x00\xff\xff\xff\xff\xff\xff\x00'

    def blk(tag, text):
        t = text.encode()[:13]
        return b'\0\0\0' + bytes([tag]) + b'\0' + t + b'\n' + b' ' * (12 - len(t))
    b[54:72] = blk(0xFF, serial)[:18]
    b[72:90] = blk(0xFC, name)[:18]
    return bytes(b)


class Pick(unittest.TestCase):
    def saved(self, main):
        d = tempfile.mkdtemp()
        p = os.path.join(d, 'screens.json')
        json.dump({'version': 1, 'main': main} if main else {'version': 1}, open(p, 'w'))
        return p

    def test_a_cooler_screen_is_never_main(self):
        self.assertEqual(hms.pick([LCD, TV], self.saved(None)), 'HDMI-A-1', 'listed first, still not main')
        self.assertEqual(hms.pick([LCD, TV], self.saved({'name': 'DP-3', 'model': 'Nautilus LCD'})), 'HDMI-A-1', 'not even when picked by hand')
        self.assertEqual(hms.pick([LCD], self.saved(None)), 'DP-3', 'the only screen there is still shows something')
        for m in ('Nautilus LCD', 'iCUE ELITE LCD', 'LCD CAP', 'NZXT Kraken', 'TITAN 360 LCD'):
            self.assertTrue(hms.is_cooler(m), m)
        for m in ('TCL 55S455', 'LG TV SSCR2', 'DELL U2723QE', 'ROG PG27AQDM'):
            self.assertFalse(hms.is_cooler(m), m)

    def test_your_pick_is_found_again_on_another_port(self):
        p = self.saved({'name': 'DP-1', 'model': 'TCL 55S455', 'serial': 'ABC123'})
        self.assertEqual(hms.pick([DESK, LCD, TV], p), 'HDMI-A-1')
        self.assertEqual(hms.pick([DESK, LCD, dict(TV, serial='0x0000ABCD')], p), 'HDMI-A-1', 'serial spelled differently: by model')
        self.assertEqual(hms.pick([DESK, LCD], p), 'DP-1', 'not plugged in: by its port, then the first usable')

    def test_external_before_built_in(self):
        self.assertEqual(hms.pick([{'name': 'eDP-1', 'model': 'BOE', 'internal': True}, TV], self.saved(None)), 'HDMI-A-1')


class Screens(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        os.environ['XDG_CONFIG_HOME'] = self.d
        loader = importlib.machinery.SourceFileLoader('hs_main_t', str(SHELL / 'hearth-screens'))
        spec = importlib.util.spec_from_loader('hs_main_t', loader)
        self.m = importlib.util.module_from_spec(spec)
        loader.exec_module(self.m)
        self.m.SAVED = os.path.join(self.d, 'nimbus', 'screens.json')
        self.m.DISPLAY_SH = os.path.join(self.d, 'nimbus', 'display.sh')
        self.m.NIMBUS = os.path.join(self.d, 'nimbus')
        os.makedirs(self.m.NIMBUS, exist_ok=True)
        mode = [{'width': 3840, 'height': 2160, 'refresh': 60.0, 'current': True, 'preferred': True}]
        self.live = [self.m._fill({'name': 'DP-3', 'model': 'Nautilus LCD', 'serial': '0001', 'enabled': True, 'modes': [{'width': 640, 'height': 480, 'refresh': 60.0, 'current': True}], 'scale': 1, 'position': {'x': 0, 'y': 0}}, 'labwc'),
                     self.m._fill({'name': 'HDMI-A-1', 'model': 'TCL 55S455', 'serial': 'ABC123', 'enabled': True, 'modes': mode, 'scale': 1, 'position': {'x': 640, 'y': 0}}, 'labwc')]
        self.m.read_labwc = lambda: [dict(o) for o in self.live]
        self.m.wm = lambda: 'labwc'

    def test_get_marks_the_main_screen_and_the_cooler(self):
        outs = self.m.read('labwc')
        self.assertEqual([(o['name'], o['main'], o['cooler']) for o in outs], [('DP-3', False, True), ('HDMI-A-1', True, False)])

    def test_make_this_the_main_screen_keeps_one_key(self):
        self.m.info = lambda wmname=None, live=None: {'ok': True}
        self.m.set_main('HDMI-A-1')
        d = json.load(open(self.m.SAVED))
        self.assertEqual(d['main'], {'name': 'HDMI-A-1', 'model': 'TCL 55S455', 'serial': 'ABC123'})
        with self.assertRaises(self.m.Refused):
            self.m.set_main('DP-3')
        with self.assertRaises(self.m.Refused):
            self.m.set_main('HDMI-A-9')
        self.assertEqual(json.load(open(self.m.SAVED))['main']['name'], 'HDMI-A-1', 'a refused pick changes nothing')

    def test_desktop_mode_turns_the_cooler_screen_off_but_never_every_screen(self):
        outs = self.m.read('labwc')
        changes, _ = self.m.restore_plan(outs, {'outputs': {}}, 'labwc')
        self.assertEqual(changes.get('DP-3'), {'enabled': False})
        alone = [o for o in outs if o['name'] == 'DP-3']
        changes, _ = self.m.restore_plan(alone, {'outputs': {}}, 'labwc')
        self.assertNotIn('DP-3', changes, 'the only screen stays on')
        changes, _ = self.m.restore_plan(outs, {'outputs': {'DP-3': {'enabled': True}}}, 'labwc')
        self.assertNotEqual(changes.get('DP-3', {}).get('enabled'), False, 'turned on by you in Settings: left on')


class GameMode(unittest.TestCase):
    def py(self):
        text = SESSION.read_text()
        m = re.search(r"main_output\(\) \{.*?<<'PY' 2>/dev/null\n(.*?)\nPY\n", text, re.S)
        self.assertTrue(m, 'main_output has its picker')
        return m.group(1)

    def run_pick(self, conns, main=None):
        d = tempfile.mkdtemp()
        for i, (n, model, serial, status) in enumerate(conns):
            c = os.path.join(d, 'card1-' + n)
            os.makedirs(c)
            open(os.path.join(c, 'status'), 'w').write(status + '\n')
            open(os.path.join(c, 'edid'), 'wb').write(edid(model, serial))
        sj = os.path.join(d, 'screens.json')
        json.dump({'main': main} if main else {}, open(sj, 'w'))
        p = subprocess.run([sys.executable, '-', sj], input=self.py(), capture_output=True, text=True, env=dict(os.environ, HEARTH_SYS_DRM=d), timeout=20)
        return p.stdout.strip()

    def test_gamescope_gets_the_tv_not_the_cooler(self):
        conns = [('DP-3', 'Nautilus LCD', '0001', 'connected'), ('HDMI-A-1', 'TCL 55S455', 'ABC123', 'connected')]
        self.assertEqual(self.run_pick(conns), 'HDMI-A-1')
        self.assertEqual(self.run_pick(conns + [('DP-1', 'DELL U2723QE', 'X9', 'connected')], {'name': 'HDMI-A-2', 'model': 'TCL 55S455', 'serial': 'ABC123'}), 'HDMI-A-1')
        # One screen connected: gamescope picks it by itself, so nothing is asked for (and nothing to retry).
        self.assertEqual(self.run_pick([('DP-1', 'DELL U2723QE', 'X9', 'connected'), ('HDMI-A-1', 'TCL 55S455', 'ABC123', 'disconnected')]), '')

    def test_the_same_cooler_names_everywhere(self):
        qml = (SHELL / 'MainScreen.qml').read_text()
        sess = SESSION.read_text()
        self.assertIn(hms.COOLER_RE.pattern, sess)
        self.assertIn(hms.COOLER_RE.pattern.replace('\\\\', '\\'), qml)

    def test_gamescope_is_asked_and_dropped_if_it_closes_at_once(self):
        s = SESSION.read_text()
        self.assertIn('NIMBUS_GAMESCOPE_ARGS="$NIMBUS_GAMESCOPE_ARGS --prefer-output $mo"', s)
        self.assertEqual(s.count('drop_main_output; then continue; fi'), 2, 'both Game Modes start again without it')
        self.assertIn('*" -O "*|*" --prefer-output "*', s, 'your own choice of screen wins')


class Mantel(unittest.TestCase):
    def test_nothing_in_mantel_takes_the_first_screen_any_more(self):
        left = []
        for f in SHELL.glob('*.qml'):
            if f.name != 'MainScreen.qml' and 'Quickshell.screens[0]' in f.read_text():
                left.append(f.name)
        self.assertEqual(left, [])
        self.assertIn('model: MainScreen.desktops', (SHELL / 'shell.qml').read_text())
        d = (SHELL / 'SetDisplay.qml').read_text()
        self.assertIn('screensJob.run(["main", page.out.name]', d)


if __name__ == '__main__':
    unittest.main()
