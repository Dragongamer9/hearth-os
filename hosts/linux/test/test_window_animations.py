"""Firebox's window animations and small videos: Mantel's and Hearth Settings' side (hosts/firebox/src/motion.c and
floating-video.c are tested on the real Firebox by .github/scripts/firebox-motion-test.py)."""
import importlib.machinery
import importlib.util
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
read = lambda p: Path(p).read_text(encoding='utf-8')


def system():
    loader = importlib.machinery.SourceFileLoader('hearth_system_anim', str(SHELL / 'hearth-system'))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader('hearth_system_anim', loader))
    loader.exec_module(m)
    return m


class Animations(unittest.TestCase):
    def link(self, *args):
        """Runs FireboxLink.qml's own command the way it does, and gives firebox.conf."""
        qml = read(SHELL / 'FireboxLink.qml')
        cmd = re.search(r'command: \["sh", "-c", (.*?),\n\s+"sh", ', qml, re.S).group(1)
        script = ''.join(re.findall(r"'((?:[^'\\]|\\.)*)'", cmd)).replace('\\\\', '\\')
        with tempfile.TemporaryDirectory() as d:
            env = dict(os.environ, XDG_CONFIG_HOME=d)
            subprocess.run(['sh', '-c', script, 'sh', *args], env=env, check=True)
            return read(Path(d) / 'hearth/firebox.conf').splitlines()

    def test_written_for_firebox(self):
        got = self.link('25', 'auto', '0', '#ff8a3c', 'fast', '1')
        self.assertEqual(got, ['blur=25', 'quality=auto', 'own_frames=org.quickshell', 'ring=#ff8a3c', 'animations=fast', 'reduce_motion=1'])

    def test_the_mac_theme_pours_into_the_dock(self):
        got = self.link('25', 'auto', '0', '#ff8a3c', 'normal', '0', '1')
        self.assertEqual(got[-2:], ['reduce_motion=0', 'minimize=pour'])
        self.assertIn('" minimize = ', read(ROOT / 'hosts/firebox/src/motion.c'))

    def test_firebox_reads_the_same_words(self):
        c = read(ROOT / 'hosts/firebox/src/motion.c')
        for want in ('" animations = ', '" reduce_motion = ', '"off"', '"slow"', '"fast"'):
            self.assertIn(want, c)

    def test_kept_and_offered_in_both_settings(self):
        s = read(SHELL / 'Settings.qml')
        self.assertIn('property string windowAnimations: "normal"', s)
        self.assertIn('save("windowAnimations")', s)
        self.assertRegex(s, r'concat\(\["fireboxQuality", "windowAnimations"\]\)')
        for page in (SHELL / 'SetAccessibility.qml', ROOT / 'hosts/hearth-ui/apps/settings/src/cats/a11y.rs'):
            t = read(page)
            for want in ('Window animations', 'FIREBOX_MOTION', 'windowAnimations', 'Off while Reduce motion is on', 'Needs the newest Firebox'):
                self.assertIn(want, t, page.name)
        self.assertIn('setenv("FIREBOX_MOTION", "1"', read(ROOT / 'hosts/firebox/src/main.c'))


class SmallVideo(unittest.TestCase):
    def setUp(self):
        self.m = system()
        self.rc = read(ROOT / 'hosts/linux/desktop/labwc/rc.xml')

    def test_the_shortcut(self):
        got = self.m.rc_with_float(self.rc)
        self.assertEqual(got.count('ToggleFloatingVideo'), 1)
        self.assertEqual(self.m.rc_with_float(got), got, 'never twice')
        taken = self.rc.replace('</keyboard>', '<keybind key="W-S-v"><action name="Close" /></keybind></keyboard>', 1)
        self.assertEqual(self.m.rc_with_float(taken), taken, "a key that's in use stays as it is")

    def test_listed_only_where_it_works(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, 'hearth-labwc'))
            Path(d, 'hearth-labwc/rc.xml').write_text(self.m.rc_with_float(self.rc), encoding='utf-8')
            for on in ('1', ''):
                with mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': d, 'FIREBOX_FLOATING_VIDEO': on}):
                    listed = 'small video' in str(self.m.shortcuts())
                self.assertEqual(listed, on == '1')

    def test_the_menu(self):
        """Firebox adds it below Keep on top; the file stock labwc reads too has no dead item (red flag 17)."""
        menu = read(ROOT / 'hosts/linux/desktop/labwc/menu.xml')
        self.assertNotIn('ToggleFloatingVideo', menu)
        self.assertIn('<item label="Keep on top">', menu)
        c = read(ROOT / 'hosts/firebox/src/menu/menu.c')
        self.assertIn('strcmp(item->text, "Keep on top")', c)
        self.assertIn('item_add_action(item, "ToggleFloatingVideo")', c)


if __name__ == '__main__':
    unittest.main()
