"""Small things of an ordinary day on the desktop that were wrong once (found walking through Hearth from scratch, Dec 24, 2026)."""
import json
import os
import pathlib
import re
import shutil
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

    def hf(self):
        import importlib.machinery
        import importlib.util
        sys.path.insert(0, str(SHELL))
        loader = importlib.machinery.SourceFileLoader('hf_everyday', str(SHELL / 'hearth-files'))
        m = importlib.util.module_from_spec(importlib.util.spec_from_loader('hf_everyday', loader))
        loader.exec_module(m)
        return m

    def test_a_stick_has_its_own_name(self):
        """A stick called HOLIDAY was "D (E:)": lsblk without udev tells a person neither its name nor its id, and its letter
        goes by the id. udev's notes have both."""
        hf = self.hf()
        with tempfile.TemporaryDirectory() as d:
            hf.UDEV_DATA = d
            pathlib.Path(d, 'b8:1').write_text('S:disk/by-label/x\nE:ID_FS_LABEL=MY_STICK\nE:ID_FS_LABEL_ENC=MY\\x20STICK\\xc3\\xa9\nE:ID_FS_UUID=12AB-34CD\nE:ID_FS_TYPE=vfat\n')
            self.assertEqual(hf.udev_says('8:1'), {'label': 'MY STICK\u00e9', 'uuid': '12AB-34CD', 'fstype': 'vfat'})
            self.assertEqual((hf.udev_says('8:2'), hf.udev_says(None), hf.udev_says('../x')), ({}, {}, {}))
            said = {'blockdevices': [{'name': 'sda', 'path': '/dev/sda', 'maj:min': '8:0', 'tran': 'usb', 'rm': True, 'children': [
                {'name': 'sda1', 'path': '/dev/sda1', 'maj:min': '8:1', 'label': None, 'uuid': None, 'fstype': None}]}]}
            which, run = hf.shutil.which, hf.subprocess.run
            hf.shutil.which = lambda n, *a, **k: '/bin/' + n
            hf.subprocess.run = lambda *a, **k: subprocess.CompletedProcess(a, 0, json.dumps(said), '')
            try:
                stick = hf.lsblk_flat()[1]
            finally:
                hf.shutil.which, hf.subprocess.run = which, run
            self.assertEqual((stick['label'], stick['uuid'], stick['tran']), ('MY STICK\u00e9', '12AB-34CD', 'usb'))

    @unittest.skipUnless(shutil.which('bsdtar'), 'needs bsdtar')
    def test_7z_without_7_zip(self):
        hf = self.hf()
        with tempfile.TemporaryDirectory() as home:
            os.environ['HOME'], old = home, os.environ.get('HOME')
            real = hf.shutil.which
            hf.shutil.which = lambda n, *a, **k: None if n.startswith('7z') else real(n, *a, **k)
            try:
                for n in ('-one.txt', '@two.txt'):
                    pathlib.Path(home, n).write_text(n)
                hf.compress('7z', home + '/x.7z', [home + '/-one.txt', home + '/@two.txt'])
            finally:
                hf.shutil.which = real
                os.environ['HOME'] = old or '/'
            names = subprocess.run(['bsdtar', '-tf', home + '/x.7z'], capture_output=True, text=True).stdout.split()
            self.assertEqual(sorted(names), ['-one.txt', '@two.txt'])

    def test_the_trash_is_called_trash(self):
        """Its tab and search box said "files", the folder's own name."""
        t = read('hosts/linux/desktop/shell/FileManager.qml')
        f = t[t.index('function titleOf(p) {'):][:500]
        self.assertIn('q.kind === "trash" && q.path === p)) return "Trash"', f)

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


class Settings(unittest.TestCase):
    def test_every_wallpaper_can_be_reached(self):
        """Four in a row whatever the window's width: the fourth was cut off. They go on the next row now."""
        t = read('hosts/hearth-ui/apps/settings/src/cats/pers/looks.rs')
        i = t.index('let list = wall_list(st, plasma);')
        self.assertIn('r.wrap()', t[i:i + 2500])
        self.assertNotRegex(t[i:i + 2500], r'% *4 *==')


    def test_no_switches_for_what_isnt_here(self):
        """Spell check with no dictionary had a list with nothing in it and five switches that did nothing; Chinese, Japanese
        and Korean typing could be downloaded (150 MB) and then not turned on; the storage page named programs, not the way on."""
        lang = read('hosts/hearth-ui/apps/settings/src/cats/system_lang.rs')
        f = lang[lang.index('fn spellcheck('):]
        f = f[f.index('if dicts.is_empty() {'):]
        f = f[:f.index('\n    }\n')]
        self.assertIn('Msg::Go("language-packs")', f)
        self.assertIn('return c.into();', f)
        self.assertIn('if busy || !kwin { None }', lang)
        for p in ('hosts/hearth-ui/apps/settings/src/cats/system_more.rs', 'hosts/linux/desktop/shell/hearth-screens'):
            self.assertNotRegex(read(p), r"come from the Hearth app, which|i2c-dev module is missing", p)


    def test_the_stores_words_stop_at_the_button(self):
        """On a 1280 screen an app's line ran on under Get and out of its card."""
        t = read('hosts/hearth-ui/apps/store/src/one.rs')
        self.assertRegex(t[t.index('fn app_row<'):][:1200], r'let txt = container\(.*\)\.width\(Length::Fill\)\.clip\(true\);')

    def test_the_store_never_says_it_has_nothing(self):
        """ "122 apps and parts" and "Nothing here yet" stood in the same card while the newest ones weren't checked."""
        t = read('hosts/hearth-ui/apps/store/src/one.rs')
        f = t[t.index("fn lane<'a>("):]
        self.assertNotIn('Nothing here yet', f[:f.index('\n}\n')])

    def test_what_a_hearth_without_debian_says(self):
        """Settings offered a Debian box that can't be there, and said Bazaar installs itself every 15 minutes: not from scratch."""
        with tempfile.TemporaryDirectory() as d:
            p = pathlib.Path(d, 'hearth-update')
            env = dict(os.environ, HOME=d, XDG_DATA_HOME=d, PATH=d + ':' + os.environ['PATH'])
            said = lambda h: json.loads(subprocess.run([sys.executable, str(SHELL / h), 'status'], capture_output=True, text=True, env=env, timeout=60).stdout.strip().split('\n')[-1])
            self.assertNotIn('never', said('hearth-debbox'))
            self.assertFalse(said('hearth-flatpak')['noBazaar'])
            p.write_text('#!/bin/sh\n')
            p.chmod(0o755)
            box, flat = said('hearth-debbox'), said('hearth-flatpak')
            self.assertTrue(box['never'] and 'Hearth Store' in box['problem'], box)
            self.assertTrue(flat['noBazaar'] and '15 minutes' not in flat['bazaarMissing'], flat)
        t = read('hosts/hearth-ui/apps/settings/src/cats/apps/installed.rs')
        self.assertIn('if gb(f, "noBazaar") {', t)
        self.assertIn('if !gb(b, "never") {', t)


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
            # (GTK 3 has no "Adwaita-dark" inside: named so, the Print window was white in a dark look)
            self.assertRegex(said, r'gtk-theme (Adwaita|adw-gtk3-dark)\n')
            self.assertIn("button-layout appmenu:minimize,maximize,close", said)
            self.assertIn('gtk-decoration-layout=menu:minimize,maximize,close', ini.read_text())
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


class Mark(unittest.TestCase):
    def test_the_mark_shows_on_a_light_bar(self):
        """Its cream arch was hardly there on a white one."""
        t = read('hosts/linux/desktop/shell/Theme.qml')
        self.assertIn('readonly property url logo: Qt.resolvedUrl(mode === "light" ? "images/hearth-logo-light.png" : "images/hearth-logo.png")', t)
        for n in ('hearth-logo-light.png', 'hearth-logo.png'):
            self.assertTrue((SHELL / 'images' / n).is_file(), n)
        for f in ('Bar', 'Dock', 'Islands'):
            self.assertIn('Theme.logo', (SHELL / (f + '.qml')).read_text(), f)


class Scale(unittest.TestCase):
    def test_nothing_lies_over_something_else_at_150(self):
        """At 125 and 150 % on a 1280 screen the Store's four names ran into each other and the controller's hints lay over Game
        Mode in quick settings; Capture's hints were under its window buttons at any scale."""
        one = read('hosts/hearth-ui/apps/store/src/one.rs')
        # the Store's bar gives each thing its measured width (bar.rs, whose own tests try every width and scale), and is the only one
        self.assertIn('crate::bar::top_bar(a)', one)
        self.assertNotIn('fn top_bar', one)
        self.assertIn('fn the_bar_fits_at_every_scale()', read('hosts/hearth-ui/apps/store/src/bar.rs'))
        self.assertIn('&& panel.x >= width + 32', read('hosts/linux/desktop/shell/QuickAccess.qml'))
        self.assertIn('rightMargin: 22 + (DeskState.firebox ?', read('hosts/linux/desktop/shell/Capture.qml'))


class AppData(unittest.TestCase):
    def test_a_window_doesnt_put_back_what_the_folder_hides(self):
        """Files showed AppData on Hearth from scratch: the helper hid the real one and the window added its stand-in."""
        with tempfile.TemporaryDirectory() as t:
            for n in ('AppData', 'Music'):
                os.mkdir(os.path.join(t, n))
            ask = lambda *a: json.loads(subprocess.run([sys.executable, str(SHELL / 'hearth-files'), 'list', t, *a], capture_output=True, text=True, env=dict(os.environ, HOME=t)).stdout)
            self.assertNotIn('away', ask(), 'nothing hides it (Hearth OS on Debian): as before')
            pathlib.Path(t, '.hidden').write_text('AppData\n')
            r = ask()
            self.assertEqual(([e['name'] for e in r['entries']], r['away']), (['Music'], ['AppData']))
            self.assertIn('AppData', [e['name'] for e in ask('--hidden')['entries']])
        self.assertIn('.concat(listing.away || [])', (SHELL / 'FileManager.qml').read_text())
        self.assertIn('.chain(l.away.iter().cloned())', read('hosts/hearth-ui/apps/files/src/app.rs'))


class Sticks(unittest.TestCase):
    def test_a_drive_in_the_left_list_can_be_taken_out(self):
        """buildNav puts the drives under This PC (section "pc"), and the menu asked for section "drives": Unmount, Safely
        remove and Change drive letter were never there."""
        f = (SHELL / 'FileManager.qml').read_text()
        self.assertIn('Object.assign({}, d, { section: "pc", drive: true,', f)
        menu = f[f.index('function openPlaceMenu()'):]
        menu = menu[:menu.index('\n    }\n')]
        self.assertNotIn('p.section === "drives"', menu)
        for must in ('if (p.drive && p.path && p.removable)', '"p-eject", label: "Safely remove"', 'if (p.drive && p.key)'):
            self.assertIn(must, menu)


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
