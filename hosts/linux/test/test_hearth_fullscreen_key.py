"""Full screen for any window on labwc (the owner's Skyrim, Dec 11, 2026: a borderless game showed the taskbar over it
and labwc had no key for full screen). Super+F and Super+F11 toggle it; Mantel's hearth-system adds them to Desktop
Mode's rc.xml when the image's copy doesn't have them yet."""
import importlib.machinery
import importlib.util
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
loader = importlib.machinery.SourceFileLoader('hsys_fs', str(SHELL / 'hearth-system'))
spec = importlib.util.spec_from_loader('hsys_fs', loader)
hsys = importlib.util.module_from_spec(spec)
loader.exec_module(hsys)


class FullScreenKey(unittest.TestCase):
    def test_an_old_rc_xml_gets_both_keys(self):
        old = '<labwc_config>\n  <keyboard>\n    <keybind key="W-Tab"><action name="NextWindow" /></keybind>\n  </keyboard>\n</labwc_config>\n'
        new = hsys.rc_with_fullscreen(old)
        for k in ('W-f', 'W-F11'):
            self.assertIn('<keybind key="%s"><action name="ToggleFullscreen" /></keybind>' % k, new)
        self.assertIn('W-Tab', new)

    def test_never_added_twice(self):
        once = hsys.rc_with_fullscreen('<labwc_config>\n  <keyboard>\n  </keyboard>\n</labwc_config>\n')
        self.assertEqual(hsys.rc_with_fullscreen(once), once)

    def test_hearths_own_rc_xml_has_them(self):
        rc = (ROOT / 'hosts' / 'linux' / 'desktop' / 'labwc' / 'rc.xml').read_text()
        self.assertEqual(hsys.rc_with_fullscreen(rc), rc)


if __name__ == '__main__':
    unittest.main()
