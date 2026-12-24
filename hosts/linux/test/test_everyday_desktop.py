"""Small things of an ordinary day on the desktop that were wrong once (found walking through Hearth from scratch, Dec 24, 2026)."""
import json
import os
import pathlib
import re
import stat
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
THEME = ROOT / 'hosts/linux/desktop/theme'


def read(p):
    return (ROOT / p).read_text()


class Files(unittest.TestCase):
    def files(self, home, *args):
        r = subprocess.run([sys.executable, str(SHELL / 'hearth-files'), *args], capture_output=True, text=True, env=dict(os.environ, HOME=home, XDG_RUNTIME_DIR=home), timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def test_what_a_folder_hides_by_name(self):
        """AppData was in everybody's home folder for all to see: its `.hidden` wasn't followed."""
        with tempfile.TemporaryDirectory() as home:
            for d in ('AppData', 'Documents'):
                os.makedirs(os.path.join(home, d, 'inside-' + d.lower()))
            pathlib.Path(home, '.hidden').write_text('AppData\n')
            names = lambda *a: {e['name']: e['hidden'] for e in json.loads(self.files(home, 'list', home, *a).strip().split('\n')[-1])['entries']}
            self.assertEqual(names(), {'Documents': False})
            self.assertEqual(names('--hidden'), {'Documents': False, 'AppData': True, '.hidden': True})
            found = self.files(home, 'search', home, 'inside')
            self.assertIn('inside-documents', found)
            self.assertNotIn('inside-appdata', found)
            self.assertIn('inside-appdata', self.files(home, 'search', home, 'inside', '--hidden'))

    def test_the_picker_s_button_always_says_something(self):
        """A yellow button with nothing on it, for a wallpaper: the one who asked had sent no word for it."""
        t = read('hosts/linux/desktop/shell/FileManager.qml')
        f = t[t.index('readonly property string pickAcceptLabel'):][:900]
        self.assertIn('pick.accept || (pick.kind !== "open" ? "Save" : pick.directory ? "Choose" : "Open")', f)
        self.assertNotIn('return pick.accept', f)
        self.assertNotIn('"accept": ""', read('os-bases/scratch/qt/answers/src/main.rs'))


class Windows(unittest.TestCase):
    def test_programs_that_are_several_apps_name_their_window(self):
        """Welcome & Tips had the printers' picture: on Wayland, GTK names a window by the program unless it's told."""
        for app in ('hearth-tools', 'hearth-time'):
            t = read('hosts/%s/src/main.rs' % app)
            self.assertIn('g_set_prgname(c.as_ptr())', t, app)
        t = read('hosts/hearth-tools/src/main.rs')
        self.assertLess(t.index('g_set_prgname(c'), t.index('tauri::Builder::default()'))
        ids = set(re.findall(r'StartupWMClass=(\S+)', ''.join(p.read_text() for p in (ROOT / 'hosts/hearth-tools/desktop').glob('*.desktop'))))
        self.assertIn('io.github.dragongamer9.hearth.welcome', ids)


class Look(unittest.TestCase):
    def apply(self, home, mode):
        """theme/apply.sh with a pretend gsettings: what it set, and GTK 3's own file."""
        b = os.path.join(home, 'bin')
        os.makedirs(b, exist_ok=True)
        os.makedirs(os.path.join(home, '.local/share/nimbus'), exist_ok=True)
        pathlib.Path(home, '.local/share/nimbus/desktop.json').write_text(json.dumps({'look': 'hearth', 'mode': mode}))
        said = os.path.join(home, 'said')
        for name, text in (('gsettings', 'echo "$@" >> "%s"' % said), ('flatpak', 'exit 1')):
            p = os.path.join(b, name)
            pathlib.Path(p).write_text('#!/bin/sh\n%s\n' % text)
            os.chmod(p, os.stat(p).st_mode | stat.S_IXUSR)
        env = dict(os.environ, HOME=home, PATH=b + ':' + os.environ['PATH'], NIMBUS_SHARE=os.path.join(home, 'share'), XDG_RUNTIME_DIR=home)
        for k in ('XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'LABWC_PID'):
            env.pop(k, None)
        d = os.path.join(home, 'share/desktop')
        if not os.path.exists(d):
            os.makedirs(d)
            os.symlink(THEME, os.path.join(d, 'theme'))
            os.symlink(SHELL, os.path.join(d, 'shell'))
        subprocess.run(['sh', str(THEME / 'apply.sh')], env=env, check=True, capture_output=True, timeout=60)
        return pathlib.Path(said).read_text(), pathlib.Path(home, '.config/gtk-3.0/settings.ini')

    def test_gtk_programs_are_dark_or_light_with_the_look(self):
        """GTK_THEME=Adwaita:dark for everyone kept them dark in a light look, and the window that asks for the keyring's
        password, which the message bus starts, never saw it and was white in a dark one."""
        self.assertNotIn('\nGTK_THEME=', read('hosts/linux/desktop/labwc/environment'))
        with tempfile.TemporaryDirectory() as home:
            said, ini = self.apply(home, 'dark')
            self.assertRegex(said, r'gtk-theme (Adwaita|adw-gtk3)-dark\n')
            self.assertIn('color-scheme prefer-dark', said)
            self.assertIn('gtk-application-prefer-dark-theme=1', ini.read_text())
            os.remove(os.path.join(home, 'said'))
            said, ini = self.apply(home, 'light')
            self.assertRegex(said, r'gtk-theme (Adwaita|adw-gtk3)\n')
            self.assertIn('gtk-application-prefer-dark-theme=0', ini.read_text())
            # Your own file is never written over.
            ini.write_text('[Settings]\ngtk-theme-name=Mine\n')
            self.apply(home, 'dark')
            self.assertEqual(ini.read_text(), '[Settings]\ngtk-theme-name=Mine\n')


class Words(unittest.TestCase):
    def test_how_many_pcs(self):
        """Quick settings said "0 PCs on" and the notifications "1 PC on" at the same time: the one counted this PC."""
        self.assertIn('linkOnline === 0 ? "No other PC on"', read('hosts/linux/desktop/shell/QuickAccess.qml'))
        self.assertIn('root.pcsOn > 1 ?', read('hosts/linux/desktop/shell/NotifySheet.qml'))

    def test_the_terminal_says_who_and_where(self):
        t = read('os-bases/scratch/parts.d/50-apps.sh')
        rc = t[t.index("<<'P'\n") + 6:]
        rc = rc[:rc.index('\nP\n') + 1]
        for ps1, own in (('\\s-\\v\\$ ', False), ('mine> ', True)):
            r = subprocess.run(['bash', '--norc', '-c', 'PS1=$0\n' + rc + 'printf %s "$PS1"', ps1], capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(r.stdout == ps1, own, r.stdout)
            self.assertEqual('\\u@\\h' in r.stdout and '\\w' in r.stdout, not own)


if __name__ == '__main__':
    unittest.main()
