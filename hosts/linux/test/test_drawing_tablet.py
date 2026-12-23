#!/usr/bin/env python3
"""Settings > System > Drawing tablet (hearth-system tablet, tablet-set): labwc's own settings, so it works on Hearth. Until
Dec 22, 2026 the page only worked on KWin, which Hearth doesn't run. Nothing chosen: labwc's file is as it was."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from unittest import mock

sys.dont_write_bytecode = True
SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'
RC = '<?xml version="1.0"?>\n<labwc_config>\n  <core><gap>6</gap></core>\n</labwc_config>\n'


def load(home):
    with mock.patch.dict(os.environ, {'HOME': home, 'XDG_CONFIG_HOME': home + '/.config', 'XDG_RUNTIME_DIR': home + '/run'}):
        loader = importlib.machinery.SourceFileLoader('hearth_system_tablet', str(SHELL / 'hearth-system'))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        m = importlib.util.module_from_spec(spec)
        loader.exec_module(m)
        return m


class Tablet(unittest.TestCase):
    def setUp(self):
        self.t = tempfile.TemporaryDirectory()
        self.addCleanup(self.t.cleanup)
        env = mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': self.t.name + '/run', 'LABWC_PID': '', 'HOME': self.t.name})
        env.start()
        self.addCleanup(env.stop)
        self.m = load(self.t.name)

    def test_nothing_chosen_changes_nothing(self):
        self.assertEqual(self.m.rc_with_tablet(RC, self.m.tablet_saved()), RC)
        self.m.tablet_status()
        self.assertFalse(os.path.exists(self.m.TABLET_JSON), 'opening the page writes nothing')

    def test_what_you_choose_reaches_labwc_and_is_kept(self):
        self.m.tablet_set(json.dumps({'screen': 'HDMI-A-1'}))
        self.m.tablet_set(json.dumps({'rotate': 180, 'button1': 'Middle'}))
        saved = json.loads(pathlib.Path(self.m.TABLET_JSON).read_text())
        self.assertEqual(saved, {'screen': 'HDMI-A-1', 'rotate': 180, 'button1': 'Middle'}, 'only what was chosen, merged')
        root = ET.fromstring(self.m.rc_with_tablet(RC, self.m.tablet_saved()))
        tab = root.find('tablet')
        self.assertEqual((tab.get('mapToOutput'), tab.get('rotate'), tab.get('mouseEmulation')), ('HDMI-A-1', '180', 'no'))
        self.assertEqual({m.get('button'): m.get('to') for m in tab.findall('map')}, {'Tip': 'Left', 'Stylus': 'Middle', 'Stylus2': 'Middle'})
        self.assertIsNone(root.find('touch'), "a touchscreen's own setting stays out until it's chosen")

    def test_only_what_labwc_knows(self):
        for bad in ({'screen': '" onload="x'}, {'rotate': 45}, {'button1': 'Tip'}, {'mouse': 'yes'}, [], None):
            with self.assertRaises(self.m.Fail):
                self.m.tablet_set(json.dumps(bad))

    def test_a_file_that_cant_be_read_is_never_written_over(self):
        os.makedirs(os.path.dirname(self.m.TABLET_JSON))
        with open(self.m.TABLET_JSON, 'w') as f:
            f.write('{broken')
        self.m.tablet_set(json.dumps({'rotate': 90}))
        kept = [f for f in pathlib.Path(self.m.TABLET_JSON).parent.iterdir() if '.broken-' in f.name]
        self.assertEqual([f.read_text() for f in kept], ['{broken'], 'the file that could not be read is kept aside')

    def test_pens_and_touchscreens_are_told_apart(self):
        text = '\n'.join('N: Name="%s"' % n for n in ('Wacom Intuos S Pen', 'ELAN Touchscreen', 'ELAN Touchpad', 'Hearth virtual tablet', 'Power Button'))
        self.assertEqual(self.m.pens(text), (['Wacom Intuos S Pen'], ['ELAN Touchscreen']))


if __name__ == '__main__':
    unittest.main()
