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
        for f in sorted(SHELL.glob('*.qml')) + [SHELL / 'settings-pages.js']:
            if f.name in ('RadialMenu.qml', 'Briefcase.qml'):
                continue    # the radial menu draws its own; the briefcase's are "bc-" and its look
            used = set(re.findall(r'\bicon: "([\w-]+)"', f.read_text()))
            self.assertEqual(used - have - set(also), set(), f.name)


if __name__ == '__main__':
    unittest.main()
