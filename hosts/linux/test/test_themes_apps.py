"""Whole themes in Hearth's apps (docs/mockups/checklists/whole-themes.md, mantel-rise.md, android-style.md): the settings
the themes' own Settings pages change are read by the desktop, the extra themes' files, and the drawn icons."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest
import xml.dom.minidom

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[3]
DESK = ROOT / 'hosts/linux/desktop'
SHELL = DESK / 'shell'
APPS = ROOT / 'hosts/hearth-ui'
OWN = (APPS / 'apps/settings/src/cats/pers/own.rs').read_text()
SETTINGS = (SHELL / 'Settings.qml').read_text()
PAL = json.loads((DESK / 'theme/palettes.json').read_text())
STORE = {p.stem: json.loads(p.read_text()) for p in sorted((ROOT / 'hosts/hearth-layout/themes/store').glob('*.json'))}


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
    sys.path.insert(0, str(SHELL))
    try:
        loader.exec_module(m)
    finally:
        sys.path.pop(0)
    return m


def lum(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    c = [x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def contrast(a, b):
    a, b = sorted((lum(a), lum(b)), reverse=True)
    return (a + 0.05) / (b + 0.05)


def readable(t, where, c):
    for text, on, least in (('text', 'panel', 7), ('text', 'panel3', 4.5), ('muted', 'panel2', 4.5), ('ink', 'ember', 4.45)):
        t.assertGreaterEqual(contrast(c[text], c[on]), least, '%s: %s on %s' % (where, text, on))


class OwnPages(unittest.TestCase):
    def test_every_setting_they_write_is_kept_and_used_by_the_desktop(self):
        shell = '\n'.join(p.read_text() for p in SHELL.glob('*.qml') if p.name != 'Settings.qml')
        for k in ('taskBadges', 'taskGroup', 'dockGrowBy', 'dockDots', 'dockRecents', 'minimizeWith', 'hotCorners', 'dockMode', 'dockSide',
                  'dockIconSize', 'windowAnimations'):
            self.assertIn('"%s"' % k, OWN, 'the page changes it')
            self.assertRegex(SETTINGS, r'property \w+ %s\b' % k)
            self.assertIn('save("%s")' % k, SETTINGS, 'and it is saved')
            self.assertIn('Settings.' + k, shell, k + ' does something')

    def test_every_corner_does_what_its_list_says(self):
        does = re.findall(r'\("(\w*)", "[^"]+", "[^"]*"\)', OWN[OWN.index('const DOES'):OWN.index('const SPEEDS')])
        self.assertGreaterEqual(len(does), 6)
        corners = (SHELL / 'HotCorners.qml').read_text()
        for d in filter(None, does):
            self.assertIn('"%s"' % d, corners, d)

    def test_window_settings_reach_labwc(self):
        hs = load(SHELL / 'hearth-system', 'hearth_system_themes_apps')
        rc = (DESK / 'labwc/rc.xml').read_text()
        out = hs.rc_with_windows(rc, {'titleDouble': 'iconify', 'middlePaste': False})
        xml.dom.minidom.parseString(out)
        self.assertIn('<mousebind button="Left" action="DoubleClick"><action name="Iconify" /></mousebind>', out)
        self.assertIn('<primarySelection>no</primarySelection>', out)
        self.assertEqual(hs.rc_with_windows(rc, {}), rc, 'nothing chosen, nothing changed')
        self.assertEqual(hs.windows_clean({'titleDouble': 'explode', 'middlePaste': 'maybe'}), {})
        self.assertIn('primarySelection.core', (ROOT / 'hosts/firebox/src/config/rcxml.c').read_text(), 'labwc knows it')

    def test_clicking_files_opens_them_in_files_too(self):
        self.assertIn('"clickOpens"', OWN)
        self.assertIn('self.prefs.get("clickOpens")', (APPS / 'apps/files/src/app.rs').read_text())

    def test_the_terminal_keeps_its_own_colors_when_you_say_so(self):
        with tempfile.TemporaryDirectory() as d:
            f = pathlib.Path(d, '.local/share/nimbus/desktop.json')
            f.parent.mkdir(parents=True)
            env = {**os.environ, 'HOME': d, 'XDG_CONFIG_HOME': d + '/.config', 'XDG_DATA_HOME': d + '/.local/share', 'XDG_STATE_HOME': d + '/state'}
            said = {}
            for on in (True, False):
                f.write_text(json.dumps({'look': '_gnome', 'terminalFollows': on}))
                r = subprocess.run([sys.executable, '-B', str(DESK / 'theme/hearth-theme')], env=env, capture_output=True, text=True, timeout=60)
                self.assertEqual(r.returncode, 0, r.stderr[-500:])
                said[on] = any('--terminal' in p.read_text(errors='ignore') for p in pathlib.Path(d).rglob('theme.css'))
            self.assertEqual(said, {True: False, False: True})

    def test_a_picture_card_is_a_place_of_its_own_for_the_keys(self):
        # A row takes every control waiting when it's drawn (nav::item): the cards above "Clicking files" left theirs
        # waiting, so A on that row would have put on the first Global theme.
        press = OWN.split('fn press<', 1)[1].split('\n}\n', 1)[0]
        self.assertRegex(press, r'nav::control\([^\n]*\n\s*nav::flush\(\);')

    def test_a_row_with_a_list_is_one_stop_not_two(self):
        kit = (APPS / 'apps/settings/src/cats/pers/kit.rs').read_text()
        self.assertIn('dropdown_of_row as dropdown', OWN)
        row = kit.split('pub fn dropdown_of_row<', 1)[1].split('\n}\n', 1)[0]
        self.assertIn('nav::control(nav::Kind::Open', row, 'its row opens the list')
        self.assertNotIn('tappable(', row, 'that would be a second place beside the row')
        alone = kit.split('pub fn dropdown<', 1)[1].split('\n}\n', 1)[0]
        self.assertIn('tappable(', alone, "a row that isn't a place: the button is one")


class OtherPcs(unittest.TestCase):
    """The Mac style's search over your own other PCs (hearth-appmenu pc-files, pc-get), with a pretend Hearth Link."""
    def run_it(self, *args, on=0):
        with tempfile.TemporaryDirectory() as d:
            link = pathlib.Path(d, 'hearth-link')
            link.write_text("""#!/usr/bin/env python3
import json, sys
a = sys.argv[1:]
open(%r, 'a').write(json.dumps(a) + '\\n')
if a[:2] == ['call', 'status']:
    print(json.dumps({'peers': [
        {'id': 'one', 'name': 'chris-hearth', 'online': True, 'relation': 'mine', 'kind': 'desktop'},
        {'id': 'off', 'name': 'laptop', 'online': False, 'relation': 'mine'},
        {'id': 'dad', 'name': 'dad', 'online': True, 'relation': 'family'},
        {'id': 'tab', 'name': 'tablet', 'online': True, 'relation': 'mine', 'kind': 'android'}]}))
elif a[0] == 'id': print('me')
elif a[0] == 'on' and 'files' in a: print(json.dumps([{'name': 'iron-gate.glb', 'path': '/home/c/Forge/iron-gate.glb', 'folder': 'Forge', 'dir': False}, 'junk']))
elif %d: print(json.dumps({'error': 'No room left on that PC'})); sys.exit(1)
else: print(json.dumps({'id': 1, 'saved': 'iron-gate (2).glb'}))
""" % (d + '/asked', on))
            link.chmod(0o755)
            env = {**os.environ, 'HOME': d, 'HEARTH_LINK_BIN': str(link)}
            r = subprocess.run([sys.executable, '-B', str(SHELL / 'hearth-appmenu'), *args], env=env, capture_output=True, text=True, timeout=60)
            self.assertEqual(r.returncode, 0, r.stderr)
            f = pathlib.Path(d, 'asked')
            return json.loads(r.stdout), [json.loads(l) for l in f.read_text().splitlines()] if f.exists() else [], d

    def test_only_your_own_pcs_that_are_on_are_asked(self):
        got, asked, _ = self.run_it('pc-files', 'iron')
        self.assertEqual([(h['name'], h['pc'], h['pcId']) for h in got], [('iron-gate.glb', 'chris-hearth', 'one')])
        self.assertEqual([a[1] for a in asked if a[0] == 'on'], ['one'], 'never the family, never one that is off')
        self.assertEqual(self.run_it('pc-files', 'ir')[:2], ([], []), 'nobody is asked for two letters')

    def test_opening_one_has_that_pc_send_it(self):
        got, asked, d = self.run_it('pc-get', 'one', '/home/c/Forge/iron-gate.glb')
        self.assertEqual(got, {'path': d + '/Downloads/Hearth Link/iron-gate (2).glb'})
        sent = [a for a in asked if a[0] == 'on'][0]
        self.assertEqual(json.loads(sent[-1]), {'peer': 'me', 'path': '/home/c/Forge/iron-gate.glb', 'wait': True})
        self.assertEqual(self.run_it('pc-get', 'one', '/x', on=1)[0], {'error': 'No room left on that PC'})

    def test_the_search_shows_them_under_their_pcs_name(self):
        q = (SHELL / 'Launcher.qml').read_text()
        self.assertIn('group: "On " + h.pc', q)
        self.assertIn('style === "spot" && fileQuery.length >= 3', q)


class Sets(unittest.TestCase):
    def test_kdes_color_sets_can_be_read(self):
        subs = PAL['_plasma']['subThemes']
        self.assertEqual([s['id'] for s in subs], ['breeze', 'twilight', 'hearth', 'pine', 'heather'])
        for s in subs[1:]:
            for mode in ('dark', 'light'):
                readable(self, s['id'] + ' ' + mode, s[mode])

    def test_the_stores_themes(self):
        core = (ROOT / 'hosts/hearth-layout/src/theme.rs').read_text()
        more = dict(re.findall(r'\("(\w+)", "([^"]+)"\)', core[core.index('pub const MORE'):core.index('/// Where the Store puts')]))
        self.assertEqual(more, {i: t['name'] for i, t in STORE.items()})
        self.assertEqual(len(more), 8)
        for i, t in STORE.items():
            look = PAL[t['look']['look']]
            self.assertEqual((t['id'], t['layout']['id'], t['look']['look']), (i, i, '_' + i))
            self.assertIs(look['whole'], True)
            self.assertTrue((SHELL / 'images/wallpapers' / (look['wallpaper'].replace('builtin:', '') + '.jpg')).is_file(), i)
            for mode in ('dark', 'light'):
                self.assertEqual(sorted(look[mode]), sorted(PAL['mantel'][mode]), i)
                readable(self, i + ' ' + mode, look[mode])
        for f in ('hosts/linux/desktop/shell/SetThemes.qml', 'hosts/hearth-ui/apps/settings/src/cats/pers/themes.rs'):
            t = (ROOT / f).read_text()
            self.assertIn('More in the Hearth Store', t)
            self.assertIn('inStore', t, 'one the Store does not have yet is not pressable')


class Drawn(unittest.TestCase):
    def test_the_line_icons_are_up_to_date(self):
        r = subprocess.run([sys.executable, '-B', str(ROOT / 'tools/make-line-icons-rs.py'), '--check'], capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_every_icon_named_is_there(self):
        have = set(re.findall(r'^\s*\("([\w-]+)", ', (APPS / 'src/line_icons.rs').read_text(), re.M))
        self.assertGreater(len(have), 100)
        for f in (APPS / 'apps/settings/src').rglob('*.rs'):
            for n in re.findall(r'desk::icon\("([\w-]+)"', f.read_text()):
                self.assertIn(n, have, f.name)

    def test_firebox_rounds_hearths_windows_as_the_theme_does(self):
        self.assertIn('window_radius', (SHELL / 'FireboxLink.qml').read_text())
        c = (ROOT / 'hosts/firebox/src/background-effect.c').read_text()
        self.assertIn('window_radius', c)
        self.assertIn('hearth-', c)


class RoutinesSection(unittest.TestCase):
    def test_both_settings_apps_have_it(self):
        q, r = (SHELL / 'SetRoutines.qml').read_text(), (APPS / 'apps/settings/src/cats/routines.rs').read_text()
        for w in ('Open Routines', 'No routines yet', 'Your routines'):
            self.assertIn(w, q)
            self.assertIn(w, r)
        self.assertIn('sh.json_cmd(&path()', r, 'merged through hearth_settings_io')
        self.assertIn('if (r && !r.on && !ro.runs[id].trying) ro.end(r)', (SHELL / 'Routines.qml').read_text(), 'one turned off there ends')


if __name__ == '__main__':
    unittest.main()
