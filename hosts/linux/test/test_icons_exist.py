"""Dec 22, 2026: Game Mode in Settings had no icon, and neither did AI: their names weren't in Mantel's icons."""
import re
import unittest
from pathlib import Path

SHELL = Path(__file__).resolve().parents[1] / 'desktop/shell'


class IconsExist(unittest.TestCase):
    def test_every_icon_named_is_one_mantel_has(self):
        have = set(re.findall(r'^"([\w-]+)":', (SHELL / 'icon-data.js').read_text(), re.M))
        also = dict(re.findall(r'"([\w-]+)":\s*"([\w-]+)"', (SHELL / 'Icon.qml').read_text().split('names: ({')[1].split('})')[0]))
        self.assertEqual({k: v for k, v in also.items() if v not in have}, {})
        themes = (SHELL / 'theme-icons.js').read_text()
        for f in sorted(SHELL.glob('*.qml')) + [SHELL / 'settings-pages.js']:
            if f.name in ('RadialMenu.qml', 'Briefcase.qml'):
                continue    # the radial menu draws its own; the briefcase's are "bc-" and its look
            t = f.read_text()
            # An AppIcon's are an app's picture, by the names every icon set uses: each has to be one the themes draw too
            apps = set(re.findall(r'\bAppIcon \{[^{}]*?\bicon: "([\w-]+)"', t))
            self.assertEqual({n for n in apps if '"%s": [' % n not in themes}, set(), f.name)
            used = set(re.findall(r'\bicon: "([\w-]+)"', re.sub(r'\bAppIcon \{[^{}]*\}', '', t)))
            self.assertEqual(used - have - set(also), set(), f.name)

    def test_a_window_of_hearths_own_never_gets_quickshells_picture(self):
        """Dec 26, 2026: Files' window had a green picture in the bar. Wherever a window's picture is looked up by its app id, its
        title has a say too."""
        for f in sorted(SHELL.glob('*.qml')):
            for icon in re.findall(r'\bAppIcon \{[^{}]*\}', f.read_text()):
                if re.search(r'appId: (?:isl\.front|card\.modelData|wb\.modelData)\.appId|isl\.front \?', icon):
                    self.assertIn('source: AppIcons.ofWindow(', icon, f.name)
        self.assertEqual(sum('AppIcons.ofWindow(' in f.read_text() for f in SHELL.glob('*.qml')), 3)


if __name__ == '__main__':
    unittest.main()
