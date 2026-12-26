"""Whole themes (docs/mockups/checklists/whole-themes.md): every theme's look, layout, wallpaper and picture are there, its
colours can be read, and its look isn't offered as a look of its own."""
import json
import pathlib
import re
import shutil
import subprocess
import unittest

D = pathlib.Path(__file__).resolve().parents[1] / 'desktop'
PAL = json.loads((D / 'theme/palettes.json').read_text())
THEMES = {p.stem: json.loads(p.read_text()) for p in sorted((D.parents[1] / 'hearth-layout/themes').glob('*.json'))}


def lum(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    c = [x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def contrast(a, b):
    a, b = sorted((lum(a), lum(b)), reverse=True)
    return (a + 0.05) / (b + 0.05)


class WholeThemes(unittest.TestCase):
    def test_each_theme_has_its_parts(self):
        self.assertIn('hearth', THEMES)
        for i, t in THEMES.items():
            self.assertEqual(t['id'], i)
            self.assertEqual(t['layout']['id'], i)
            self.assertTrue((D / 'shell/images/themes' / (i + '.jpg')).is_file(), i)
            if i == 'hearth':
                self.assertEqual(t['look'], {}, 'Hearth is your own desktop: it sets nothing')
                continue
            self.assertEqual(t['look']['look'], '_' + i)
            look = PAL['_' + i]
            self.assertIs(look['whole'], True)
            wall = look['wallpaper'].replace('builtin:', '')
            self.assertTrue((D / 'shell/images/wallpapers' / (wall + '.jpg')).is_file(), wall)

    def test_its_colours_can_be_read(self):
        for i in THEMES:
            for mode in ('dark', 'light') if i != 'hearth' else ():
                c = PAL['_' + i][mode]
                self.assertEqual(sorted(c), sorted(PAL['mantel'][mode]), i)
                for text, on, least in (('text', 'panel', 7), ('text', 'panel3', 4.5), ('muted', 'panel2', 4.5), ('ink', 'ember', 4.45)):
                    self.assertGreaterEqual(contrast(c[text], c[on]), least, '%s %s: %s on %s' % (i, mode, text, on))

    def test_the_core_carries_every_theme(self):
        core = (D.parents[1] / 'hearth-layout/src/theme.rs').read_text()
        self.assertEqual(sorted(re.findall(r'\.\./themes/([\w-]+)\.json', core)), sorted(THEMES))


    def test_the_bar_is_that_desktops(self):
        shell = D / 'shell'
        self.assertIn('Theme.whole && Activities.cur && Activities.cur.id === A.DEFAULT', (shell / 'ActivityChip.qml').read_text())
        self.assertIn('readonly property bool quiet: Theme.whole', (shell / 'Islands.qml').read_text(), 'Game Mode stays in every bar')
        for i, t in THEMES.items():
            if i != 'hearth':
                self.assertIn(t['layout']['desktop'].get('gameModeAt', ''), ('', 'start', 'before-status'))

    @unittest.skipUnless(shutil.which('node'), 'node is needed')
    def test_quick_settings_in_every_theme(self):
        shell = D / 'shell'
        js = (shell / 'quick-themes.js').read_text().replace('.pragma library', '')
        r = subprocess.run(['node', '-e', js + """
const o = {};
for (const t of Object.keys(SETS)) o[t] = { tiles: tiles(t, null), rows: rows(t, null, true), own: rows(t, ["vpn", "volume", "wifi", "media"], false) };
console.log(JSON.stringify([o, Object.keys(EXTRA)]));"""], capture_output=True, text=True, check=True)
        sets, extra = json.loads(r.stdout)
        self.assertEqual(sorted(sets), sorted(set(THEMES) - {'hearth', 'rise', 'android'}))
        known = set(re.findall(r'\{ id: "(\w+)", name:', (shell / 'quick.js').read_text())) | set(extra)
        quick = (shell / 'QuickAccess.qml').read_text()
        for t, s in sets.items():
            flat = [x for row in s['rows'] for x in row]
            self.assertEqual(len(flat), len(set(flat)), t)
            for x in s['tiles']:
                self.assertIn(x, known, t)
                self.assertIn(x, flat, 'the controller reaches it')
            for x in ('volume', 'brightness', 'media', 'edit'):
                self.assertIn(x, flat, t)
            self.assertIn('vpn', [x for row in s['own'] for x in row], 'a set you made is used in every theme')
        for x in extra:
            self.assertIn('case "%s": close()' % x, quick, 'red flag 17: it does something')

    def test_every_icon_it_names_is_there(self):
        have = (D / 'shell/icon-data.js').read_text()
        names = re.findall(r'icon: "([\w-]+)"', (D / 'shell/quick-themes.js').read_text())
        for f in ('QuickThemed.qml', 'SetThemes.qml', 'MenuKickoff.qml', 'MenuSpot.qml', 'MenuGrid.qml', 'GnomeTools.qml', 'PlasmaEdit.qml', 'MacEdit.qml', 'ThemeMenus.qml', 'StartPins.qml', 'start-pins.js'):
            names += re.findall(r'(?:name|icon): "([a-z][\w-]*)"', (D / 'shell' / f).read_text())
        for n in names:
            self.assertIn('"%s"' % n, have, n)

    def test_both_settings_apps_have_the_page(self):
        ui = D.parents[1] / 'hearth-ui/apps/settings/src'
        self.assertIn('id: "themes", cat: "pers"', (ui / 'pages_list.rs').read_text())
        rust, qml = (ui / 'cats/pers/themes.rs').read_text(), (D / 'shell/SetThemes.qml').read_text()
        for words in ('Find a theme', 'Make your own', 'What switches', 'Switch to this theme', 'Not ready in this theme yet', 'Delete this theme'):
            self.assertIn(words, rust)
            self.assertIn(words, qml)
        self.assertIn('Themes need the newest Mantel', rust, 'the app and Mantel update separately')

    def test_every_app_menu_is_known_everywhere(self):
        shell = D / 'shell'
        ids = set(json.loads(re.search(r'appMenus: (\[[^\]]*\])', (shell / 'Theme.qml').read_text())[1]))
        files = dict(re.findall(r'(\w+): "(Menu\w+\.qml)"', (shell / 'Launcher.qml').read_text()))
        self.assertEqual(set(files), ids)
        core = (D.parents[1] / 'hearth-layout/src/layout.rs').read_text()
        self.assertEqual(set(json.loads('[' + re.search(r'"appMenu", &\[([^\]]*)\]', core)[1] + ']')), ids | {''})
        for f in files.values():
            self.assertTrue((shell / f).is_file(), f)
        for t in THEMES.values():
            self.assertIn(t['layout']['desktop'].get('appMenu', ''), ids | {''})
        for v in ids:
            self.assertIn('value: "%s"' % v, (shell / 'AppMenuPicker.qml').read_text())

    @unittest.skipUnless(shutil.which('node'), 'node is needed')
    def test_folders_in_start(self):
        js = (D / 'shell/start-pins.js').read_text().replace('.pragma library', '')
        r = subprocess.run(['node', '-e', js + """
const ids = ["a", "b", "c", "d", "e"];
const one = together(ids, [], "d", "b", "f1");                         // d dropped on b
const three = together(ids, one, "a", "folder:f1", "x");               // a dropped on the folder
console.log(JSON.stringify({ one: shown(ids, one).map(x => x.key), three: three[0].items, moved: move(ids, one, "folder:f1", "e", true),
  back: move(ids, one, "e", "a", false), out: takeOut(one, "d"), name: rename(one, "f1", "Making")[0].name, blank: rename(one, "f1", "  ")[0].name,
  broken: foldersOf([null, 3, {id: "x"}, {id: "y", items: ["a"]}, {id: "z", items: ["a", "b", 4]}, {id: "q", items: ["a", "b"]}]),
  gone: shown(["a", "c"], one).map(x => x.key), drop: [dropAt(5, 100), dropAt(50, 100), dropAt(95, 100)],
  places: [placesOf(undefined).map(p => p.id), togglePlace(undefined, "music"), togglePlace(["files"], "files"), placesOf([])] }));"""],
                           capture_output=True, text=True, check=True)
        o = json.loads(r.stdout)
        self.assertEqual(o['one'], ['a', 'folder:f1', 'c', 'e'])
        self.assertEqual(o['three'], ['b', 'd', 'a'])
        self.assertEqual(o['moved'], ['a', 'c', 'e', 'b', 'd'])
        self.assertEqual(o['back'], ['e', 'a', 'b', 'c', 'd'])
        self.assertEqual(o['out'], [], 'one app alone is not a folder')
        self.assertEqual((o['name'], o['blank']), ('Making', 'Folder'))
        self.assertEqual(o['broken'], [{'id': 'z', 'name': 'Folder', 'items': ['a', 'b']}])
        self.assertEqual(o['gone'], ['a', 'c'])
        self.assertEqual(o['drop'], ['before', 'on', 'after'])
        self.assertEqual(o['places'], [['files', 'settings'], ['files', 'settings', 'music'], [], []])

    def test_the_macs_widget_gallery(self):
        q = (D / 'shell/MacEdit.qml').read_text()
        for words in ('Drag a widget onto the desktop', 'Drop it here', 'All widgets', 'Search widgets', 'text: "Done"'):
            self.assertIn(words, q)
        b = (D / 'shell/Blocks.qml').read_text()
        self.assertIn('Settings.theme === "macos" ? "MacEdit.qml"', b)

    @unittest.skipUnless(shutil.which('node'), 'node is needed')
    def test_quick_settings_edited_in_place(self):
        js = (D / 'shell/quick-themes.js').read_text().replace('.pragma library', '')
        r = subprocess.run(['node', '-e', js + '''
const l = ["a", "b", "c"];
console.log(JSON.stringify([moved(l, "c", 0), moved(l, "a", 9), moved(l, "x", 0), without(l, "b"), without(["a"], "a"), withOne(l, "b"), withOne(l, "d"),
  rows("macos", null, false, true).slice(-1)[0], rows("macos", null, false, false).slice(-1)[0]]));'''], capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(r.stdout), [['c', 'a', 'b'], ['b', 'c', 'a'], ['a', 'b', 'c'], ['a', 'c'], ['a'], ['a', 'b', 'c'], ['a', 'b', 'c', 'd'],
                                                ['addone', 'edit'], ['edit', 'settings']])
        q = (D / 'shell/QuickAccess.qml').read_text()
        self.assertIn('Settings.themeQuick = o', q, 'what you change in one theme stays in that theme')

    def test_gnomes_tweaks_and_extensions(self):
        shell = D / 'shell'
        q = (shell / 'GnomeTools.qml').read_text()
        for words in ('Fonts', 'Appearance', 'Mouse and touchpad', 'Window title bars', 'Startup apps', 'Use extensions', 'Dash on the desktop',
                      'Blur behind panels', 'Tray icons', 'Desktop icons', 'Get more in the Hearth Store'):
            self.assertIn(words, q)
        for f in set(re.findall(r'file: "(\w+\.qml)"', q)):
            self.assertTrue((shell / f).is_file(), f)
        look = (shell / 'TweaksLook.qml').read_text()
        for words in ('Cursor', 'Icons', 'Older apps', 'Minimize', 'Maximize', 'Buttons on'):
            self.assertIn('title: "%s"' % words, look)

    def test_the_macs_dock(self):
        q = (D / 'shell/Dock.qml').read_text()
        self.assertIn('visible: !dock.shelf && Settings.theme !== "macos"', q, 'the flame is in the menu bar')
        for words in ('tip: "Downloads"', 'tip: "Trash"', 'function swell(slot, x)', 'if (!swells || !hov.hovered || hiddenNow) return 1;'):
            self.assertIn(words, q)
        self.assertIn('readonly property bool swells: mac && Settings.dockGrow && !Theme.still', q, 'never with Reduce motion')

    def test_right_click_menus_are_that_desktops(self):
        shell = D / 'shell'
        q = (shell / 'ThemeMenus.qml').read_text()
        for words in ('Task Manager', 'Move the taskbar', 'Icon size', 'Taskbar settings', 'Keep in the dock', 'Open when I sign in',
                      'Turn off growing', 'Hide by itself', 'Dock settings…', 'Change the background…', 'Display settings'):
            self.assertIn(words, q)
        for f, call in (('Islands.qml', 'ThemeMenus.bar()'), ('Dock.qml', 'ThemeMenus.dock('), ('Desktop.qml', 'ThemeMenus.desktop()')):
            self.assertIn(call, (shell / f).read_text())

    def test_plasmas_edit_mode(self):
        shell = D / 'shell'
        q = (shell / 'PlasmaEdit.qml').read_text()
        for words in ('Add widgets…', 'Add panel…', 'Manage desktops…', 'Wallpaper…', 'Global theme…', 'Where it sits', 'How long',
                      'Hiding', 'Always there', 'Auto hide', 'Dodge windows', 'Height', 'Floating', 'See-through', 'When no window touches'):
            self.assertIn(words, q)
        q2 = (shell / 'DeskBlocks.qml').read_text()
        self.assertIn('BlockStore.keep(', q2, 'the same desktop as every other editor')
        self.assertIn('t.minimized = false', q2, 'the windows it put away come back')
        blocks = (shell / 'Blocks.qml').read_text()
        self.assertIn('root.plasmaFailed = true', blocks, "if it can't load, Hearth's own editor opens")

    @unittest.skipUnless(shutil.which('node'), 'node is needed')
    def test_a_panel_that_dodges_and_sees_through(self):
        js = (D / 'shell/widget-tools.js').read_text().replace('.pragma library', '')
        js = '\n'.join(x for x in js.splitlines() if not x.startswith('.import'))
        r = subprocess.run(['node', '-e', js + """
console.log(JSON.stringify([barLook({autoHide: "dodge", floats: "on", seeWhen: "free"}), barLook({}), barLook({floats: "x", seeWhen: 3}),
  panelOf("a", {autoHide: "dodge", items: []}), seeNow(12, "free", true), seeNow(12, "free", false), seeNow(0, "always", true), seeNow(20, "", true), seeNow(20, "never", false)]));"""],
                           capture_output=True, text=True, check=True)
        o = json.loads(r.stdout)
        self.assertEqual((o[0]['autoHide'], o[0]['floats'], o[0]['seeWhen']), ('dodge', 'on', 'free'))
        self.assertEqual((o[1]['autoHide'], o[1]['floats'], o[1]['seeWhen']), ('', '', ''), "nothing set: as it always was")
        self.assertEqual((o[2]['floats'], o[2]['seeWhen']), ('', ''))
        self.assertEqual((o[3]['autoHide'], o[3]['dodge']), (False, True))
        self.assertEqual(o[4:], [0, 12, 35, 20, 0])

    def test_the_question_is_never_covered(self):
        self.assertIn('DeskState.bottomInset + 24', (D / 'shell/ThemeQuestion.qml').read_text(), 'over the dock, not on it')
        self.assertIn('up: DeskState.menuShown || DeskState.overlayShown', (D / 'shell/ThemeQuestion.qml').read_text())

    def test_personalization_in_the_taskbar_theme(self):
        """The same six sets and accents in both Settings apps, and every set's wallpaper is there."""
        q = (D / 'shell' / "PersonalSets.qml").read_text(encoding="utf-8")
        r = (D.parents[1] / "hearth-ui/apps/settings/src/cats/pers/win.rs").read_text(encoding="utf-8")
        sets = re.findall(r'\["(cabin-\w+)", "(\w+)", "([^"]+)"\]', q)
        self.assertEqual(len(sets), 6)
        self.assertEqual(sets, re.findall(r'\("(cabin-\w+)", "(\w+)", "([^"]+)"\)', r))
        for w, _, _ in sets:
            self.assertTrue((D / 'shell' / "images/wallpapers" / (w + ".jpg")).exists(), w)
        acc = re.findall(r'\["(#\w{6})", "(\w+)"\]', q)
        self.assertEqual(len(acc), 11)
        self.assertEqual(acc, re.findall(r'\("(#\w{6})", "(\w+)"\)', r))

    @unittest.skipUnless(shutil.which('node'), 'node is needed')
    def test_mac_menu_bar(self):
        """Every row does something: its action is one the menu bar knows; a terminal never gets Ctrl+C."""
        js = (D / 'shell/mac-menus.js').read_text().replace('.pragma library', '')
        r = subprocess.run(['node', '-e', js + """
const app = { front: true, app: 'org.gimp.GIMP', name: 'GIMP', windows: ['a.png', 'b.png'], max: false, full: false };
const desk = { front: false, app: '', name: 'Files', windows: [], max: false, full: false };
const all = [];
for (const s of [app, desk, Object.assign({}, app, { app: 'foot' })]) for (const t of titles([], s.front)) { const l = rows(t[0], s); if (!l.length) throw t; l.forEach(x => x[3] !== 'sep' && all.push(x[2])); }
console.log(JSON.stringify({ desk: titles([], false).map(x => x[1]), app: titles([], true).map(x => x[1]), own: titles([['own:1', 'File'], ['own:2', 'Help']], true).map(x => x[1]),
  term: rows('edit', { front: true, app: 'org.codeberg.dnkl.foot' }).map(x => x[2]), keys: keys('type:ctrl shift z'), acts: [...new Set(all.map(a => a.split(':')[0]))], win: rows('window', app).map(x => x[0]) }));
"""], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        o = json.loads(r.stdout)
        self.assertEqual(o['app'], ['File', 'Edit', 'View', 'Go', 'Window', 'Help'])
        self.assertNotIn('Edit', o['desk'])
        self.assertEqual(o['own'], ['File', 'Help', 'Window'], 'an app\'s own menus, and Window after them')
        self.assertEqual(o['term'], ['type:ctrl shift c', 'type:ctrl shift v'])
        self.assertEqual(o['keys'], ['-M', 'ctrl', '-M', 'shift', '-k', 'z', '-m', 'shift', '-m', 'ctrl'])
        self.assertIn('b.png', o['win'])
        block = (D / 'shell/LayoutBlock.qml').read_text()
        for a in o['acts']:
            self.assertTrue(f'a === "{a}"' in block or f'a.indexOf("{a}:")' in block, a)

    def test_dock_on_a_side(self):
        dock = (D / 'shell/Dock.qml').read_text()
        self.assertIn('item: dock.upright ? sideBox', dock, 'only the dock takes clicks when it is on a side')
        self.assertIn('DeskState.dockLeft = side === "left" ? reserved : 0', dock, 'panels and icons keep clear of it')
        self.assertIn('On the left', (D / 'shell/ThemeMenus.qml').read_text())

    @unittest.skipUnless(shutil.which('node'), 'node is needed')
    def test_each_theme_has_its_own_icons(self):
        """Every Hearth app has a picture in each theme's style, each a real SVG in its own colors."""
        js = ''.join((D / 'shell' / f).read_text().replace('.pragma library', '') for f in ('theme-icons.js', 'icon-data.js'))
        r = subprocess.run(['node', '-e', js + """
const out = {};
for (const t of ['macos', 'windows11', 'gnome', 'plasma']) for (const l of [true, false]) for (const k in APPS) {
  if (!EXTRA[APPS[k][0]] && !icons[APPS[k][0]]) throw 'no picture ' + k; if (!COLORS[APPS[k][1]]) throw 'no color ' + k;
  const s = svg(k, t, l, icons); if (s.indexOf('{c}') >= 0 || s.indexOf('undefined') >= 0 || s.indexOf('NaN') >= 0) throw k; out[t + l + k] = s; }
console.log(JSON.stringify({ pics: out, names: Object.keys(APPS), none: [svg('firefox', 'macos', true, icons), svg('hearth-files', 'hearth', true, icons), svg('hearth-files', '', true, icons)] }));
"""], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr[-400:])
        o = json.loads(r.stdout)
        import xml.dom.minidom
        for k, v in o['pics'].items():
            xml.dom.minidom.parseString(v)
        self.assertEqual(o['none'], ['', '', ''], "other apps and Hearth's own look keep their icons")
        missing = {p.stem for p in (D.parents[2] / 'branding/icons/apps').glob('hearth-*.svg')} - set(o['names']) - {'hearth-generic-app'}
        self.assertEqual(missing, set())

    def test_each_theme_has_its_own_shortcuts(self):
        """Over Hearth's own for the same key, each key once, in words Settings › Keyboard can show."""
        import importlib.machinery
        import importlib.util
        path = str(D / 'shell/hearth-system')
        ld = importlib.machinery.SourceFileLoader('hearth_system_themes', path)
        mod = importlib.util.module_from_spec(importlib.util.spec_from_loader('hearth_system_themes', ld))
        ld.exec_module(mod)
        rc = (D / 'labwc/rc.xml').read_text()
        self.assertEqual(mod.rc_with_theme_keys(rc, ''), rc, "Hearth's own theme changes nothing")
        for t in mod.THEME_KEYS:
            out = mod.rc_with_theme_keys(rc, t)
            keys = re.findall(r'<keybind key="([^"]+)"', out)
            self.assertEqual([k for k in set(keys) if keys.count(k) > 1 and k != 'XF86Sleep'], [], t)
            binds = {b['key']: b for b in mod.parse_keybinds(out)}
            for k, _ in mod.THEME_KEYS[t]:
                self.assertIn(k, binds)
                self.assertNotRegex(binds[k]['action'], r'^Run (sh|a command)', k)
            self.assertIn('W-l', binds, 'the lock stays where it was')
            self.assertIn('C-A-Delete', binds)
        self.assertEqual({t for t in THEMES if THEMES[t]['look'].get('keySet')}, set(mod.THEME_KEYS))

    def test_sound_sets(self):
        for t, s in (('windows11', 'soft'), ('macos', 'glass')):
            self.assertEqual(THEMES[t]['look']['soundSet'], s)
            for n in ('message-new-instant', 'dialog-warning', 'complete', 'desktop-login'):
                self.assertTrue((D / 'sounds' / s / 'stereo' / (n + '.wav')).exists(), n)

    def test_each_theme_keeps_its_own_widgets(self):
        """Nothing on the desktop is read or written past BlockStore.on(): one theme's widgets never touch another's."""
        t = (D / 'shell/BlockStore.qml').read_text()
        self.assertIn('return surf === "desktop" && themed !== "" ? "desktop-" + themed : surf;', t)
        body = t[t.index('function surface(room, surf)'):]
        self.assertEqual(re.findall(r'B\.surface\(parsed, \w+, (\w+)\)', body), ['u', 'surf'], 'only surface() and keep() read it, both through on()')
        self.assertIn('const surf = on(surf0);', t)
        grid = t[t.index('function gridFor('):].split('\n')[0]
        self.assertNotRegex(grid, r'\bs\.', 'only what it is given (a slip once left every new widget unplaced)')
        self.assertIn('plasma: [["clock"', (D / 'shell/blocks.js').read_text())

    def test_each_theme_has_its_own_pointer(self):
        """The theme's pointer only where you chose none; your own file is never written; back in Hearth it's Hearth's."""
        import importlib.machinery
        import importlib.util
        import os
        import tempfile
        from unittest import mock
        with tempfile.TemporaryDirectory() as h:
            with mock.patch.dict(os.environ, {'HOME': h, 'XDG_CONFIG_HOME': h + '/c', 'XDG_DATA_HOME': h + '/d', 'XDG_DATA_DIRS': h + '/none'}):
                ld = importlib.machinery.SourceFileLoader('lookset_themes', str(D / 'shell/hearth-lookset'))
                m = importlib.util.module_from_spec(importlib.util.spec_from_loader('lookset_themes', ld))
                ld.exec_module(m)
                desk = pathlib.Path(h, 'd/nimbus/desktop.json')
                desk.parent.mkdir(parents=True)
                self.assertEqual(m.theme_set(), {})
                for t, want in (('windows11', 'Hearth-Light'), ('macos', 'Hearth-Dark')):
                    desk.write_text(json.dumps({'iconSet': t}))
                    self.assertEqual(m.theme_set(), {'cursor': want})
                    self.assertEqual(m.effective({})['cursor'], want)
                    self.assertEqual(m.effective({'cursor': 'mine'})['cursor'], 'mine')
                    c = pathlib.Path(h, 'd/icons', want, 'cursors')
                    self.assertEqual((c / 'default').read_bytes()[:4], b'Xcur')
                    self.assertEqual(os.readlink(c / 'left_ptr'), 'default')
                    self.assertEqual(os.readlink(c / 'xterm'), 'text')
                desk.write_text(json.dumps({'iconSet': 'gnome'}))
                self.assertEqual(m.theme_set(), {}, "a set that isn't on this PC isn't used")
                desk.write_text('{}')
                self.assertEqual(m.effective({})['cursor'], 'breeze_cursors')
                self.assertFalse(pathlib.Path(m.SAVED).exists())
        self.assertIn('for d in theme sounds pointers', (D.parents[2] / '.github/workflows/quick-update.yml').read_text())


if __name__ == '__main__':
    unittest.main()
