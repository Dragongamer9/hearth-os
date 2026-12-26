"""A drive in Mantel Files' left list can be taken out (Dec 24, 2026)."""
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]


class Sticks(unittest.TestCase):
    def test_a_drive_in_the_left_list_can_be_taken_out(self):
        """buildNav puts the drives under This PC (section "pc"), and the menu asked for section "drives": Unmount, Safely
        remove and Change drive letter were never there."""
        f = (ROOT / 'hosts/linux/desktop/shell/FileManager.qml').read_text()
        self.assertIn('Object.assign({}, d, { section: "pc", drive: true,', f)
        menu = f[f.index('function openPlaceMenu()'):]
        menu = menu[:menu.index('\n    }\n')]
        self.assertNotIn('p.section === "drives"', menu)
        for must in ('if (p.drive && p.path && p.removable)', '"p-eject", label: "Safely remove"', 'if (p.drive && p.key)'):
            self.assertIn(must, menu)

    def test_the_files_app_has_it_too(self):
        """The Files app keeps each drive's own entry (raw), so its menu always could."""
        m = (ROOT / 'hosts/hearth-ui/apps/files/src/menus.rs').read_text()
        menu = m[m.index('pub fn place_menu('):]
        self.assertIn('sv(&p.raw, "section") == "drives"', menu[:menu.index('\n}\n')])
        self.assertIn('"p-eject", "Safely remove"', menu[:menu.index('\n}\n')])


if __name__ == '__main__':
    unittest.main()
