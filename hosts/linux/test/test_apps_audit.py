"""What the app audit of Dec 2026 found broken, so it can't come back (red flag 23): actions that called something
Hearth's desktop doesn't have (KDE's file dialogs, KDE's settings, KWin's views) or the wrong copy of Mantel."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
APPS = ROOT / 'hosts/hearth-ui/apps'
SHELL = ROOT / 'hosts/linux/desktop/shell'


def code(p):
    return '\n'.join(l for l in p.read_text().split('\n') if not l.lstrip().startswith('//'))


class Audit(unittest.TestCase):
    def test_picking_a_file_goes_through_hearths_own_window(self):
        # KDE's kdialog isn't in Hearth OS: Passwords' KeePass file, Cloud's Upload and Listen's Open did nothing. And
        # hearth-file-chooser takes a request file, never --open or --folder (Retro to Steam's picture did nothing).
        for f in APPS.glob('*/src/**/*.rs'):
            if 'settings' in f.relative_to(APPS).parts[0]:
                continue
            t = code(f)
            self.assertNotRegex(t, r'hearth-file-chooser["\']?,?\s*["\']?--(open|folder)', f)
            for m in re.finditer(r'kdialog', t):
                self.assertIn('zenity', t[m.start() - 200:m.end() + 300], '%s: kdialog alone' % f)
        self.assertIn('HEARTH_PICK_REQUEST', (ROOT / 'hosts/hearth-ui/src/pick.rs').read_text())

    def test_the_picker_asks_with_the_choosers_own_words(self):
        # "patterns" was sent and "globs" is read, so every file was shown.
        self.assertIn('"globs"', (ROOT / 'hosts/hearth-ui/src/pick.rs').read_text())
        self.assertIn('f.get("globs")', (APPS / 'files/src/app.rs').read_text())
        self.assertNotIn('"patterns": pats', (APPS / 'oss-kit-a/src/lib.rs').read_text())

    def test_view_y_opens_mantels_overview(self):
        pad = (SHELL / 'Pad.qml').read_text()
        self.assertNotIn('needs Mantel on KWin', pad)
        self.assertIn('overview.toggle()', pad)
        self.assertIn('|| overviewShown', pad)
        self.assertRegex((SHELL / 'shell.qml').read_text(), r'Pad \{[^}]*overview: overview')
        ov = (SHELL / 'Overview.qml').read_text()
        for key in ('Key_Left', 'Key_Right', 'Key_Up', 'Key_Down'):
            self.assertIn(key, ov, 'a controller alone can pick a window')

    def test_the_mouse_wheels_lines_arent_kdes(self):
        t = (APPS / 'mouse/src/main.rs').read_text()
        self.assertNotIn('kwriteconfig', t)
        self.assertIn('"hearth-system"', t)

    def test_g_keys_call_the_mantel_that_runs(self):
        t = code(APPS / 'g15/src/actions.rs')
        self.assertNotIn('/usr/share/nimbus/desktop/shell', t)
        self.assertIn('run::shell_dir()', t)

    def test_resource_monitors_buttons_open_mantels_windows(self):
        t = (APPS / 'resmon/src/board.rs').read_text()
        for w in ('devices', 'mixer'):
            self.assertIn('&["hearth-mantel-ipc", "call", "%s", "open"]' % w, t)
        self.assertIn('hearth-mantel-ipc; do', (APPS / 'resmon/src/main.rs').read_text())


if __name__ == '__main__':
    unittest.main()
