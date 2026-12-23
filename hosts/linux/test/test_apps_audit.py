"""What the app audit of Dec 2026 found broken, so it can't come back (red flag 23): actions that called something
Hearth's desktop doesn't have (KDE's file dialogs, KDE's settings, KWin's views) or the wrong copy of Mantel."""
import importlib.machinery
import importlib.util
import pathlib
import re
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
APPS = ROOT / 'hosts/hearth-ui/apps'
SHELL = ROOT / 'hosts/linux/desktop/shell'


def load(p):
    ld = importlib.machinery.SourceFileLoader('audit_' + re.sub(r'\W', '_', p.name), str(p))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(ld.name, ld))
    ld.exec_module(m)
    return m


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

    def test_firebox_counts_as_the_desktop_everywhere(self):
        # Firebox is the desktop's window manager since Dec 12, but these knew only labwc: a PC on it showed as "Server
        # mode" on your other devices, "kill firebox" and End task would have closed the desktop, and the automatic
        # fallback never saw Desktop Mode come up (two good starts straight into it, then the previous version).
        for f in ('os/system_files/usr/libexec/nimbus/hearth-boot-guard', 'os/system_files/usr/libexec/nimbus/hearth-memory',
                  'hosts/hearth-ui/apps/memory/system/hearth-memory-root', 'hosts/hearth-ui/apps/memory/src/look.rs',
                  'hosts/hearth-ui/apps/cooler-screen/src/show.rs', 'hosts/hearth-ui/apps/task-manager/src/apps.rs',
                  'hosts/linux/desktop/shell/hearth-device-status', 'hosts/linux/desktop/shell/hearth-search-sources',
                  'hosts/linux/desktop/shell/hearth_tasks_base.py', 'hosts/linux/desktop/shell/hearth_reliability.py',
                  'hosts/linux/desktop/shell/search/kill.js'):
            self.assertRegex((ROOT / f).read_text(), r"""['"]firebox['"]""", f)
        self.assertIn('-x firebox', (ROOT / 'hosts/linux/session/nimbus-mode').read_text())

    def test_what_this_pc_is_doing_on_firebox(self):
        m = load(SHELL / 'hearth-device-status')
        with mock.patch.object(m, 'mode_now', lambda: ''):
            self.assertEqual(m.mode([('firebox', 'firebox -C x')]), 'desktop')
            self.assertEqual(m.mode([('firebox', ''), ('gamescope', '')]), 'game')
            self.assertEqual(m.mode([('systemd', '')]), 'server')

    def test_the_boot_guard_sees_firebox(self):
        m = load(ROOT / 'os/system_files/usr/libexec/nimbus/hearth-boot-guard')
        run = lambda c, **k: mock.Mock(returncode=0 if c == ['pgrep', '-x', 'firebox'] else 1)
        with mock.patch.object(m.subprocess, 'run', run):
            self.assertTrue(m.up_now())

    def test_a_download_that_stalls_ends(self):
        for f in ('mods/src/conv.rs', 'mods/src/frameworks.rs', 'mods/src/sets.rs', 'proton-manager/src/main.rs', 'listen/src/main.rs'):
            for l in (APPS / f).read_text().split('\n'):
                if '"curl"' in l and '"-o"' in l:
                    self.assertRegex(l, r'--speed-time|--max-time', f)

    def test_imagines_wallpaper_is_mantels(self):
        t = (APPS / 'imagine/src/main.rs').read_text()
        self.assertNotIn('plasma-apply', t)
        self.assertIn('"hearth-wallpaper"', t)

    def test_captures_pill_is_out_of_the_picture(self):
        import xml.etree.ElementTree as ET
        rules = {r.get('identifier'): [(a.get('name'), a.get('direction')) for a in r.findall('action')]
                 for r in ET.parse(ROOT / 'hosts/linux/desktop/labwc/rc.xml').getroot().findall('windowRules/windowRule')}
        main = (APPS / 'capture/src/main.rs').read_text()
        for name, way in (('hearth-capture-pill', 'up'), ('hearth-capture-pill-low', 'down')):
            self.assertIn(('MoveToEdge', way), rules[name])
            self.assertIn('"%s"' % name, main)
        # Mantel has its own capture dot: Capture starts one only where it hasn't.
        self.assertRegex(main, r'if helper::on_kwin\(\) \{\s*if let Ok\(me\) = std::env::current_exe\(\) \{\s*helper::detached')

    def test_resource_monitor_keeps_going_in_a_narrow_window(self):
        t = code(APPS / 'resmon/src/view.rs')
        mark = t.index('Canvas::new(FrameMark)')
        self.assertRegex(t[:mark], r'let r = row!\[\s*canvas::$', 'the "seen" mark is first in the title bar')


if __name__ == '__main__':
    unittest.main()
