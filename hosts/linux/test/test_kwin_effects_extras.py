"""Tests for Settings › Window effects' and Virtual desktops' 1.14 extras (KDE-FEATURES-1.14.md): the second switcher
(kwinrc [TabBoxAlternative]), hiding the pointer after a time, show FPS / show paint, KWin's scripts (minimize all,
video wall, switcher follows the taskbar) and the Desktop Cube (kwin-addons, optional in the Debian image). All without
KWin (no session bus): only the keys changed are written, every other key is kept, and the pages say what's missing."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
sys.path.insert(0, str(SHELL))


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


import hearth_kconfig as kc  # noqa: E402
K = load(SHELL / 'hearth-kwin-settings', 'hearth_kwin_settings_extras_test')


class Env(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.tmp.name
        self.home = os.path.join(t, 'home', '.config')
        self.data = os.path.join(t, 'share')
        os.makedirs(self.home)
        os.makedirs(os.path.join(t, 'xdg'))
        self.env = mock.patch.dict(os.environ, {'HOME': os.path.join(t, 'home'), 'XDG_CONFIG_HOME': self.home,
                                                'XDG_CONFIG_DIRS': os.path.join(t, 'xdg'), 'XDG_RUNTIME_DIR': t,
                                                'XDG_DATA_HOME': os.path.join(t, 'datahome'), 'XDG_DATA_DIRS': self.data,
                                                'XDG_STATE_HOME': os.path.join(t, 'state'),
                                                'DBUS_SESSION_BUS_ADDRESS': 'unix:path=/nonexistent'})
        self.env.start()
        os.environ.pop('HEARTH_KWIN_FIXTURE', None)
        K._BUS[:] = [None]

    def tearDown(self):
        self.env.stop()
        K._BUS[:] = []
        self.tmp.cleanup()

    def kwinrc(self):
        with open(os.path.join(self.home, 'kwinrc')) as f:
            return f.read()


class SecondSwitcher(Env):
    def test_alternative_group_allowed_and_only_its_keys_written(self):
        with open(os.path.join(self.home, 'kwinrc'), 'w') as f:
            f.write('[TabBox]\nLayoutName=org.hearth.switcher\n\n[Windows]\nRollOverDesktops=false\n')
        K.set_file('kwinrc', json.dumps({'TabBoxAlternative': {'ShowTabBox': True, 'LayoutName': 'thumbnail_grid',
                                                                'ApplicationsMode': 2}}))
        vals, mine, _ = kc.effective('kwinrc')
        self.assertEqual(vals['TabBoxAlternative'], {'ShowTabBox': 'true', 'LayoutName': 'thumbnail_grid',
                                                     'ApplicationsMode': '2'})
        self.assertEqual(vals['TabBox'], {'LayoutName': 'org.hearth.switcher'})     # Alt+Tab's own look kept
        self.assertEqual(vals['Windows'], {'RollOverDesktops': 'false'})
        self.assertTrue(os.path.exists(os.path.join(self.home, 'kwinrc.bak')))



class HidePointer(Env):
    def test_written_through_the_helper(self):
        K.set_file('kwinrc', json.dumps({'Plugins': {'hidecursorEnabled': True},
                                         'Effect-hidecursor': {'InactivityDuration': 10, 'HideOnTyping': False}}))
        vals, _, _ = kc.effective('kwinrc')
        self.assertEqual(vals['Effect-hidecursor'], {'InactivityDuration': '10', 'HideOnTyping': 'false'})


class Scripts(Env):
    def test_installed_scripts_found(self):
        for n in ('minimizeall', 'videowall'):
            os.makedirs(os.path.join(self.data, 'kwin', 'scripts', n))
        os.makedirs(os.path.join(self.data, 'kwin-wayland', 'scripts', 'synchronizeskipswitcher'))
        self.assertEqual(sorted(K.scripts()), ['minimizeall', 'synchronizeskipswitcher', 'videowall'])
        self.assertEqual(sorted(K.status()['scripts']), ['minimizeall', 'synchronizeskipswitcher', 'videowall'])

    def test_no_scripts_folder_means_unknown(self):
        self.assertIsNone(K.scripts())

    def test_switches_and_reload(self):
        for n in ('minimizeall', 'videowall', 'synchronizeskipswitcher'):
            self.assertIn(n, K.SCRIPTS)
            self.assertFalse(K.EFFECTS[n])
        with mock.patch.object(K, 'scripting_start') as start:
            K.set_file('kwinrc', json.dumps({'Plugins': {'videowallEnabled': True}}))
            start.assert_called_once()
        with mock.patch.object(K, 'scripting_start') as start:
            K.set_file('kwinrc', json.dumps({'Plugins': {'blurEnabled': False}}))
            start.assert_not_called()
        vals, _, _ = kc.effective('kwinrc')
        self.assertEqual(vals['Plugins'], {'videowallEnabled': 'true', 'blurEnabled': 'false'})

    def test_scripting_start_without_kwin_does_nothing(self):
        self.assertFalse(K.scripting_start())


class Cube(Env):
    def test_debian_image_installs_it_optionally(self):
        build = (ROOT / 'os-bases/peppermint/build.sh').read_text()
        self.assertRegex(build, r'(?m)^optional kwin-addons$')
        self.assertNotRegex(build, r'(?m)^"\$\{APT\[@\]\}" .*kwin-addons')    # never required

    def test_preview_fixture_lists_the_new_effects(self):
        fx = json.loads((ROOT / 'hosts/linux/test/fixtures/kwin-preview.json').read_text())
        for e in ('cube', 'showfps', 'showpaint'):
            self.assertIn(e, fx['effects'])
        self.assertEqual(sorted(fx['scripts']), ['desktopchangeosd', 'minimizeall', 'synchronizeskipswitcher', 'videowall'])


if __name__ == '__main__':
    unittest.main()
