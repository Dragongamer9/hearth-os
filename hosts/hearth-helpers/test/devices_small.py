"""With real (made) devices: run as root where /dev/uinput works (the devices job in hearth-helpers.yml)."""
import json
import os
import subprocess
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


if __name__ == '__main__':
    unittest.main()
