"""With real (made) devices: run as root where /dev/uinput works (the devices job in hearth-helpers.yml)."""
import json
import os
import subprocess
import threading
import time
import unittest

import evdev
from evdev import UInput, ecodes as e

from pair import BIN, SHELL

POSTURE = os.path.join(SHELL, 'hearth-posture')


class Posture(unittest.TestCase):
    def setUp(self):
        self.mouse = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT], e.EV_REL: [e.REL_X, e.REL_Y]}, name='Test Mouse')
        self.keys = UInput({e.EV_KEY: list(range(1, 120))}, name='Test Keyboard')
        self.pad = UInput({e.EV_KEY: [e.BTN_SOUTH, e.BTN_EAST], e.EV_ABS: [(e.ABS_X, evdev.AbsInfo(0, -32768, 32767, 0, 0, 0))]}, name='Test Pad')
        self.own = UInput({e.EV_KEY: [e.BTN_LEFT], e.EV_REL: [e.REL_X, e.REL_Y]}, name='Hearth controller pointer')
        time.sleep(1)

    def tearDown(self):
        for d in (self.mouse, self.keys, self.pad, self.own):
            d.close()

    def env(self, way):
        return dict(os.environ, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN)

    def test_the_same_devices(self):
        a, b = (json.loads(subprocess.run([POSTURE, 'devices'], env=self.env(w), capture_output=True, text=True, check=True).stdout) for w in ('python', 'rust'))
        self.assertEqual(a, b)
        self.assertEqual({d['name']: d['kind'] for d in a if d['name'].startswith(('Test', 'Hearth'))}, {'Test Mouse': 'mouse', 'Test Keyboard': 'keys'})

    def test_the_same_answers(self):
        said = {}
        for way in ('python', 'rust'):
            p = subprocess.Popen([POSTURE, 'watch'], env=self.env(way), stdout=subprocess.PIPE, text=True)
            time.sleep(1.5)
            for _ in range(5):                 # at most one a second of each
                self.mouse.write(e.EV_REL, e.REL_X, 3); self.mouse.syn()
                self.own.write(e.EV_REL, e.REL_X, 3); self.own.syn()
                time.sleep(0.02)
            self.pad.write(e.EV_KEY, e.BTN_SOUTH, 1); self.pad.syn()
            self.pad.write(e.EV_KEY, e.BTN_SOUTH, 0); self.pad.syn()
            time.sleep(0.3)
            self.keys.write(e.EV_KEY, e.KEY_A, 1); self.keys.syn()
            time.sleep(0.05)
            self.keys.write(e.EV_KEY, e.KEY_A, 0); self.keys.syn()
            time.sleep(1.1)
            self.mouse.write(e.EV_KEY, e.BTN_LEFT, 1); self.mouse.syn()
            self.mouse.write(e.EV_KEY, e.BTN_LEFT, 0); self.mouse.syn()
            time.sleep(0.3)
            p.terminate()
            said[way] = p.communicate()[0].splitlines()
        self.assertEqual(said['python'], said['rust'])
        self.assertEqual(said['rust'], ['{"t": "mouse"}', '{"t": "keys"}', '{"t": "mouse"}'])


class Buttons(unittest.TestCase):
    """The power and volume buttons, made; the PC "wakes" by the sleep hook's own file."""
    HOOK = '/run/hearth-resumed'

    def play(self, way):
        keys = UInput({e.EV_KEY: [e.KEY_POWER, e.KEY_VOLUMEUP, e.KEY_VOLUMEDOWN, e.KEY_MUTE]}, name='Test Buttons')
        pad = UInput({e.EV_KEY: [e.KEY_POWER, e.BTN_SOUTH]}, name='Test Virtual Pad')
        time.sleep(0.5)
        p = subprocess.Popen([os.path.join(SHELL, 'hearth-buttons')], env=dict(os.environ, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN), stdout=subprocess.PIPE, text=True)
        said = []
        threading.Thread(target=lambda: said.extend(json.loads(l) for l in p.stdout), daemon=True).start()

        def key(code, v, wait=0.05):
            keys.write(e.EV_KEY, code, v)
            keys.syn()
            time.sleep(wait)
        try:
            time.sleep(1.5)
            key(e.KEY_POWER, 1), key(e.KEY_POWER, 0)
            key(e.KEY_POWER, 1, 1.3), key(e.KEY_POWER, 0)
            key(e.KEY_VOLUMEUP, 1)
            for _ in range(6):
                key(e.KEY_VOLUMEUP, 2, 0.05)
            key(e.KEY_VOLUMEUP, 0), key(e.KEY_VOLUMEDOWN, 1), key(e.KEY_VOLUMEDOWN, 0), key(e.KEY_MUTE, 1), key(e.KEY_MUTE, 0)
            pad.write(e.EV_KEY, e.KEY_POWER, 1)
            pad.syn()
            pad.write(e.EV_KEY, e.KEY_POWER, 0)
            pad.syn()
            with open('/proc/uptime') as f, open(self.HOOK, 'w') as g:      # it just woke up
                g.write(f.read())
            key(e.KEY_POWER, 1), key(e.KEY_POWER, 0)
            os.unlink(self.HOOK)
            key(e.KEY_POWER, 1), key(e.KEY_POWER, 0)
            keys.close()
            time.sleep(5.5)                                                 # gone: said at the next look
            return said
        finally:
            p.terminate()
            p.wait(5)
            pad.close()
            if os.path.exists(self.HOOK):
                os.unlink(self.HOOK)

    def test_the_same_answers(self):
        real = os.path.exists(self.HOOK)
        self.assertFalse(real, 'this machine has slept: its own file would be in the way')
        a, b = self.play('python'), self.play('rust')
        vol = lambda s: [x for x in s if x['t'] != 'vol']
        self.assertEqual(vol(a), vol(b))
        self.assertEqual([x for x in vol(b) if x['t'] != 'devices'], [{'t': 'power', 'press': 'short'}, {'t': 'power', 'press': 'long'}, {'t': 'mute'}, {'t': 'ignored', 'after': 0.0}, {'t': 'power', 'press': 'short'}])
        self.assertIn('Test Buttons', [x for x in b if x['t'] == 'devices'][0]['list'])
        self.assertNotIn('Test Virtual Pad', [x for x in b if x['t'] == 'devices'][0]['list'])
        for s in (a, b):
            ups = [x['d'] for x in s if x['t'] == 'vol']
            self.assertEqual(ups[-1], -1)
            self.assertIn(len(ups), (3, 4, 5), 'a press and slower repeats')


if __name__ == '__main__':
    unittest.main()
