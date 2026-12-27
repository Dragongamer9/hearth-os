"""Mantel's bar layouts and five app menus (docs/MANTEL.md): the main bar on any edge with the floating dock on or
off, auto-hide and reserved space on every edge (and the Game Mode return fix), the classic taskbar still the
fallback, the five app menus loaded by file name, settings that are only written when you change them (new handheld
installs start with the Start screen without writing it), and hearth-appmenu (recent files, file search, live
tiles' data)."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
STYLES = {'hearth': 'MenuSheet.qml', 'centred': 'MenuCentred.qml', 'tiles': 'MenuTiles.qml', 'start': 'MenuStart.qml', 'classic': 'MenuClassic.qml'}
NEW = {'barLayout': ('string', '""'), 'barEdge': ('string', '""'), 'dockFloat': ('string', '""'), 'appMenu': ('string', '""'),
       'menuTiles': ('var', '({})')}
NEW_FILES = ['TaskStrip.qml', 'BarLayoutPicker.qml', 'AppMenuPicker.qml', 'MenuSearch.qml', 'MenuTile.qml', 'MenuHints.qml',
             'MenuNowPlaying.qml', 'menu-nav.js', 'hearth-appmenu'] + list(STYLES.values())


def read(name):
    return (SHELL / name).read_text()


def code(text):
    """QML / JS without // comments."""
    return '\n'.join(re.sub(r'(^|\s)//.*$', '', l) for l in text.splitlines())


def block(text, start):
    i = text.index(start)
    j = text.index('{', i)
    depth = 0
    for k in range(j, len(text)):
        depth += {'{': 1, '}': -1}.get(text[k], 0)
        if depth == 0:
            return text[i:k + 1]
    raise AssertionError('unbalanced: ' + start)


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


class SettingsOnlyWhenYouChangeThem(unittest.TestCase):
    def test_new_keys_default_to_nothing_and_are_saved_one_at_a_time(self):
        s = read('Settings.qml')
        keys = re.search(r'readonly property var keys: (.*?\]\))\s*\n\s*on', s, re.S).group(1)
        for k, (typ, default) in NEW.items():
            self.assertRegex(s, r'property %s %s: %s(?=\s)' % (typ, k, re.escape(default)), k)
            self.assertIn('"%s"' % k, keys, k)
            self.assertIn('on%sChanged: save("%s")' % (k[0].upper() + k[1:], k), s, k)
        self.assertIn('if (!loaded || applying || roomApplying) return;', s)   # (a room's own look: walking between rooms writes nothing)

    def test_only_the_settings_controls_write_them(self):
        allowed = {'BarLayoutPicker.qml': {'barLayout', 'barEdge', 'dockFloat', 'dockMode'},
                   'AppMenuPicker.qml': {'appMenu', 'barLayout', 'barEdge', 'dockFloat'},
                   'Launcher.qml': {'menuTiles'},
                   'GnomeTools.qml': {'dockFloat'},   # Extensions: Dash on the desktop
                   'RiseLook.qml': {'barEdge'},      # the new Hearth look's own settings window: Where, when you pick a side
                   'ThemeMenus.qml': {'barEdge'}}   # Windows 11 style: right-click the taskbar, Move the taskbar
        for f in sorted(SHELL.glob('*.qml')):
            hits = set(re.findall(r'\bSettings\.(barLayout|barEdge|dockFloat|appMenu|menuTiles)\s*=(?!=)', code(f.read_text())))
            self.assertTrue(hits <= allowed.get(f.name, set()), '%s writes %s' % (f.name, hits))
        # Launcher writes your tiles only from the Resize / Take off / Add as a tile / Move actions.
        la = code(read('Launcher.qml'))
        for m in re.finditer(r'Settings\.\w+\s*=(?!=)', la):
            fn = la.rfind('function ', 0, m.start())
            self.assertRegex(la[fn:fn + 40], r'function (setTileSize|setTileHidden|saveTileOrder)\(', la[fn:fn + 60])

    def test_moving_tiles_is_saved_only_when_you_drop_one_somewhere_new(self):
        la = code(read('Launcher.qml'))
        save = block(la, 'function saveTileOrder(')
        # Nothing written when the order didn't change, or the list isn't exactly the group's tiles.
        self.assertIn('ids.every((id, i) => id === now[i])) return false;', save)
        self.assertIn('if (ids.some(id => now.indexOf(id) < 0)) return false;', save)
        self.assertIn('JSON.parse(JSON.stringify(tileSettings))', save)   # merges into what's there (sizes, hidden stay)
        self.assertIn('tileRank(t.id, i)', la)
        self.assertIn('label: "Move", icon: "edit", run: () => styleLoader.item.startMove(tile.id)', la)
        for f in ('MenuTiles.qml', 'MenuStart.qml'):
            t = code(read(f))
            # saveTileOrder only from dropping a tile (A / Enter / Y, or letting go of the mouse)
            calls = [m.start() for m in re.finditer(r'saveTileOrder\(', t)]
            self.assertEqual(len(calls), 2, f)
            for c in calls:
                self.assertTrue(t.rfind('function dropMove()', 0, c) > t.rfind('function ', 0, c) - 1, f)
            for need in ('function startMove(id, byMouse)', 'function padY()', 'function cancelMove()', 'Nav.moveStep(',
                         'model: st.menu ? st.menu.groupTiles(grp.modelData, st.preview) : []', 'onDragEnded: st.dropMove()',
                         'case Qt.Key_Escape: cancelMove(); break;', 'cancelMove();'):
                self.assertIn(need, t, '%s: %s' % (f, need))
            self.assertIn('{ b: "A", t: "Drop it here" }', t, f)
        mt = code(read('MenuTile.qml'))
        self.assertIn('preventStealing: mousePress', mt)
        self.assertIn('mouse.source === Qt.MouseEventNotSynthesized', mt)
        # Y goes to the menu first (move a tile), else the keyboard opens as before.
        self.assertIn('if (!(typeof launcher.padY === "function" && launcher.padY()) && !pad.deskY()) openKeyboard();', code(read('Pad.qml')))   # Y on the desktop: the search bar (w3-searchbar)

    def test_hints_say_what_the_buttons_do(self):
        # X opens Resize / Move / Take off: "Resize or move" only where the menu has Move; Y moves a tile with the
        # focus ring (no tile: search).
        self.assertIn('label: "Move"', code(read('Launcher.qml')))
        for f in ('MenuTiles.qml', 'MenuStart.qml'):
            t = code(read(f))
            self.assertRegex(t, r'b: "X", t: [^}]*"Resize or move"', f)
            self.assertRegex(t, r'b: "Y", t: [^}]*"Move"', f)
            self.assertNotIn('"Resize" }', t, f)

    def test_tiles_search_field_in_the_bar(self):
        i = code(read('Islands.qml'))
        self.assertIn('readonly property bool menuSearchShown: Theme.appMenu === "tiles"', i)
        self.assertIn('onClicked: isl.menuSearchRequested()', i)
        sh = code(read('shell.qml'))
        self.assertIn('islandsWin.menuSearchRequested.connect(() => launcher.openMenuSearch());', sh)
        self.assertIn('islandsWin.menuQuery = Qt.binding(() => launcher.menuQuery);', sh)
        self.assertIn('if (perScreen.primary) launcher.barSearch = false;', block(sh, 'function dropNew()'))
        t = code(read('MenuTiles.qml'))
        # The menu's own field is kept (it holds the keyboard) but takes no room when the bar has one.
        self.assertIn('implicitHeight: st.barField ? 0 : 40', t)
        self.assertIn('onTextChanged: results.query = text', t)

    def test_picking_tiles_or_classic_asks_and_only_match_changes_the_bar(self):
        a = code(read('AppMenuPicker.qml'))
        choose = block(a, 'function choose(')
        self.assertEqual(re.findall(r'Settings\.(\w+)\s*=(?!=)', choose), ['appMenu'])
        self.assertIn('(v === "tiles" || v === "classic") && !barMatches', choose)
        match = block(a, 'function match(')
        self.assertEqual(sorted(re.findall(r'Settings\.(\w+)\s*=(?!=)', match)), ['barEdge', 'barLayout', 'dockFloat'])
        self.assertIn('Settings.barLayout = "one"', match)
        self.assertIn('Settings.barEdge = "bottom"', match)
        self.assertIn('Settings.dockFloat = "off"', match)
        # match() is called only from the Match the menu button / row, Keep mine changes nothing.
        self.assertEqual(len(re.findall(r'amp\.match\(\)', a)), 2)
        self.assertIn('label: "Keep mine"', a)
        self.assertIn('onPicked: amp.asking = ""', a)

    def test_each_bar_control_writes_only_its_own_key(self):
        b = code(read('BarLayoutPicker.qml'))
        for line in b.splitlines():
            found = re.findall(r'Settings\.(\w+)\s*=(?!=)', line)
            self.assertLessEqual(len(found), 1, line)

    def test_start_screen_is_the_default_only_on_new_handheld_installs_and_is_never_written(self):
        t = read('Theme.qml')
        self.assertIn('readonly property string appMenuDefault: handheld && installedWithMenus ? "start" : lookMenu', t)
        # a look can name its own menu, only as the default; without one it's the Hearth menu, as before
        self.assertIn('readonly property string lookMenu: appMenus.indexOf(lookBar.menu) >= 0 ? lookBar.menu : "hearth"', t)
        import json
        looks = json.loads((ROOT / 'hosts/linux/desktop/theme/palettes.json').read_text())
        self.assertEqual({k: v['bar'].get('menu') for k, v in looks.items() if isinstance(v, dict) and 'bar' in v and not v.get('whole')}, {'_liquid': 'hearth', 'mantel': 'centred'})   # _liquid: the Liquid Glass layout, whose menu is the overhaul's one sheet (desk-08)
        self.assertIn('appMenus.indexOf(Settings.appMenu) >= 0 ? Settings.appMenu : appMenuDefault', t)
        self.assertIn('path: "/etc/nimbus/installed.json"', t)
        self.assertNotRegex(code(t), r'Settings\.\w+\s*=(?!=)')
        # The installer marks a new install; nothing else writes that file.
        inst = (ROOT / 'os' / 'live' / 'src' / 'hearth-install').read_text()
        self.assertIn("'appMenus': 1", inst)
        # The handheld names are hearth-link's (one list of what's a handheld).
        rust = (ROOT / 'hosts' / 'hearth-link' / 'src' / 'discovery.rs').read_text()
        names = re.findall(r'"([^"]+)"', re.search(r'const HANDHELDS: \[&str; \d+\] = \[(.*?)\];', rust).group(1))
        qml = re.findall(r'"([^"]+)"', re.search(r'handheldNames: \[(.*?)\]', t).group(1))
        self.assertEqual(names, qml)

    def test_existing_users_keep_their_layout(self):
        t = read('Theme.qml')
        # Nothing set: the top bar and the floating dock (today's Mantel 2026), the Hearth menu.
        self.assertIn('readonly property bool oneBar: Settings.barLayout === "one"', t)
        self.assertIn(': "bottom") : "top"', t)
        self.assertIn('readonly property bool dockFloats: Settings.dockFloat !== "off"', t)
        # The dock's auto-hide is as before in the default layout; the main bar only hides in One main bar or with your apps.
        self.assertIn('readonly property bool barAutoHide: dockAutoHide && (oneBar || !dockFloats)', t)

    def test_a_looks_own_bar_is_only_a_default(self):
        # Board 10 (docs/mockups/mantel-glass): the refreshed Mantel look gives one floating bar at the bottom. Only
        # where the person hasn't chosen (red flag 9: settings never change by themselves), and only that look.
        import json
        looks = json.loads((ROOT / 'hosts/linux/desktop/theme/palettes.json').read_text())
        with_bar = sorted(k for k, v in looks.items() if isinstance(v, dict) and 'bar' in v and not v.get('whole'))
        self.assertEqual(with_bar, ['_liquid', 'mantel'])   # the Liquid Glass layout: board 1's floating pill bar
        g = looks['_liquid']['bar']
        self.assertEqual((g['layout'], g['edge'], g['dock'], g['mark']), ('one', 'bottom', 'off', 'dot'))
        self.assertGreaterEqual(g['own']['corners'], g['own']['thick'] / 2 - 1, 'a full pill')
        self.assertNotIn('search', g)
        bar = looks['mantel']['bar']
        self.assertEqual((bar['layout'], bar['edge'], bar['dock']), ('one', 'bottom', 'off'))
        self.assertNotEqual(bar['own'].get('len'), 'full')
        t = read('Theme.qml')
        self.assertIn('(Settings.barLayout === "" && lookBar.layout === "one")', t)
        self.assertIn('!(Settings.dockFloat === "" && lookBar.dock === "off")', t)
        self.assertIn('indexOf(Settings.barEdge) >= 0 ? Settings.barEdge', t)
        b = read('BarLayout.qml')
        self.assertIn('T.barLook(ownBar ? raw.bar : Theme.lookBar.own)', b)
        # The board's order: no desktop numbers, the clock and date last. Yours win once you arrange the bar or
        # pick where the clock goes; moving a block starts from what's shown.
        self.assertEqual(bar['items'], {'hidden': ['desktops']})
        self.assertEqual(bar['clock'], 'end')
        # each app its own rounded tile with an ember line under the open ones, only where the look asks
        self.assertIs(bar['tiles'], True)
        ts = read('TaskStrip.qml')
        self.assertIn('readonly property bool tiles: Theme.lookBar.tiles === true', ts)
        self.assertIn('color: dot ? Theme.text : btn.active || tiles ? Theme.accent : Theme.muted', ts)
        # the Hearth button and the search box are tiles as well; the search box stays on a small screen, shorter
        i = read('Islands.qml')
        self.assertIn('parent.tile ? "Search" : "Type to search"', i)
        self.assertIn('visible: Theme.lookBar.tiles === true && Theme.lookBar.mark !== "dot" && !isl.vertical', i)
        self.assertIn('(!compact || Theme.lookBar.search === true)', i)
        # found in the 150 % picture with twelve pinned apps: the bar ran off the screen. The search field gives way.
        self.assertIn('(!compact || Theme.lookBar.search === true) && searchRoom : false', i)
        self.assertIn('const without = fitLength - (menuSearchShown ? searchLen : 0);', i)
        self.assertIn('onFitLengthChanged: Qt.callLater(fitSearch)', i)
        self.assertIn('isl.compact ? 200 : 300', i)
        # board 12: the Hearth button is ringed in ember while the menu is open
        self.assertIn('border.width: isl.menuOpen ? 2 : 1; border.color: isl.menuOpen ? Theme.accent : Theme.line', i)
        self.assertIn('islandsWin.menuOpen = Qt.binding(() => launcher.shown);', read('shell.qml'))
        # board 12's menu is the Centred menu with the board's words and two rows of six
        c = read('MenuCentred.qml')
        self.assertIn('readonly property int perPage: refreshed ? 12 : 18', c)
        # the overhaul's desk-08 (every style gets its parts): Jump back in, and the board's search words with the web
        # row really there (red flag 17: no words for something that isn't there)
        self.assertIn('Text { text: "Jump back in";', c)
        self.assertEqual(c.count('and the web'), 1)
        self.assertIn('text: "Search apps, games, files, settings and the web"', c)
        self.assertIn('webRow: true', c)
        # quick settings: the battery (only with one) and All settings (the overhaul's desk-06); All settings really
        # opens Settings and can be reached with a controller
        q = read('QuickAccess.qml')
        self.assertIn('["perf", "allsettings"] : ["allsettings"]', q)
        self.assertIn('case "settings": case "allsettings": close(); root.settingsRequested(); break;', q)
        self.assertIn('Text { visible: root.hasBatt; text: root.battLine', q)
        # the person with lock and power (Settings stays too); the lock button really locks
        self.assertIn('MenuPill { visible: !st.glass; icon: "lock"; label: "Lock"; onPicked: st.menu.power("lock") }', c)
        self.assertIn('lock: ["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "lock", "lock"]', read('Launcher.qml'))
        self.assertIn('readonly property var items: raw.items !== undefined ? raw.items : Theme.lookBar.items', b)
        self.assertIn('setItems(T.barMove(items, id, dir, zone))', b)
        self.assertIn('(Settings.clockAt === "" && Theme.lookBar.clock === "end")', read('Islands.qml'))

    def test_glass_window_buttons(self):
        # Glass's minimize, maximize and close as one pill: labwc only reads button pictures from a theme folder (not
        # from themerc keys), so hearth-theme writes ~/.local/share/themes/Hearth-Glass/labwc and labwc.json names it;
        # hearth-system names it in rc.xml only when the folder is there (labwc never starts without buttons).
        def load(name, path):
            loader = importlib.machinery.SourceFileLoader(name, str(path))
            mod = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
            loader.exec_module(mod)
            return mod
        with tempfile.TemporaryDirectory() as d:
            old = dict(os.environ)
            try:
                os.environ.update(HOME=d, XDG_DATA_HOME=d + '/data', XDG_CONFIG_HOME=d + '/config')
                theme = load('hearth_theme_glass', ROOT / 'hosts/linux/desktop/theme/hearth-theme')
                self.assertTrue(theme.write_glass_buttons('dark'))
                folder = pathlib.Path(d, 'data', 'themes', 'Hearth-Glass', 'labwc')
                for kind in ('iconify', 'max', 'max_toggled', 'close'):
                    for state in ('active', 'inactive'):
                        self.assertTrue((folder / ('%s-%s.svg' % (kind, state))).is_file())
                        self.assertTrue((folder / ('%s_hover-%s.svg' % (kind, state))).is_file())
                self.assertFalse(theme.write_glass_buttons('dark'))          # unchanged: nothing rewritten
                self.assertIn('#17203a', theme.glass_button_svg('close', True))   # dark marks on light glass
                rc = theme.glass_window_theme('window.label.text.justify: center\n', 'dark')
                self.assertIn('window.label.text.justify: left', rc)
                self.assertIn('window.button.spacing: 0', rc)
                self.assertNotIn('.image:', rc)                               # no keys labwc doesn't read
                # The title bar and edges are solid (labwc can't blur behind them): a see-through one showed the
                # title of the window behind it (run 26 at 150 %: "HeaHearth Settings" over Files)
                import re as _re
                for mode in ('dark', 'light'):
                    rc = theme.glass_window_theme('window.active.title.bg.color: #1e1b2a\n', mode)
                    for key in ('window.active.title.bg.color', 'window.inactive.title.bg.color',
                                'window.active.border.color', 'window.inactive.border.color'):
                        v = _re.search(r'(?m)^%s: (\S+)$' % _re.escape(key), rc).group(1)
                        self.assertRegex(v, r'^#[0-9a-f]{6}$', '%s %s must be solid, not %s' % (mode, key, v))
                hs = load('hearth_system_glass', SHELL / 'hearth-system')
                os.makedirs(hs.THEME_DIR, exist_ok=True)
                with open(os.path.join(hs.THEME_DIR, 'labwc.json'), 'w') as f:
                    json.dump({'theme': 'Hearth-Glass', 'titleSize': 12, 'titlebar': ':iconify,max,close'}, f)
                base = (ROOT / 'hosts/linux/desktop/labwc/rc.xml').read_text()
                out = hs.rc_with_theme(base)
                self.assertIn('<theme>\n    <name>Hearth-Glass</name>', out)
                self.assertIn('<font place="ActiveWindow"><name>sans</name><size>12</size>', out)
                self.assertIn('<layout>:iconify,max,close</layout>', out)
                import shutil
                shutil.rmtree(folder.parent)
                self.assertNotIn('<name>Hearth-Glass</name>', hs.rc_with_theme(base))   # no folder: labwc's own
                with open(os.path.join(hs.THEME_DIR, 'labwc.json'), 'w') as f:
                    json.dump({'theme': '../../etc'}, f)
                self.assertEqual(hs.rc_with_theme(base).count('<name>'), base.count('<name>'))
            finally:
                os.environ.clear()
                os.environ.update(old)

    def test_glass_pictures_start_only_on_their_branch(self):
        # .github/mantel-shots-start.json gives push runs the Glass look; only on the branch it names, so another
        # branch's pictures never change because it merged the file in. No Cursor branches start pictures.
        wf = (ROOT / '.github/workflows/mantel-shots.yml').read_text()
        self.assertNotIn('cursor/', wf)
        self.assertIn('if d.get("branch") == os.environ.get("GITHUB_REF_NAME"):', wf)
        start = json.loads((ROOT / '.github/mantel-shots-start.json').read_text())
        self.assertEqual(start['branch'], 'feature/mantel-glass')

    def test_glass_board_two_menu(self):
        # Board 2 (docs/mockups/mantel-glass/glass-02-menu.jpg): one sheet of glass, the board's search words (and a
        # real web search row behind them), the icons as their own tiles, an ember All apps, four glass cards, and you
        # with this PC's name, lock and power as round glass buttons.
        m = read('MenuCentred.qml')
        self.assertIn('readonly property bool glass: Theme.liquid && Theme.clearTiles', m)
        self.assertIn('"Search apps, games, files, settings and the web"', m)
        self.assertIn('webRow: true', m)
        self.assertIn('allApps: true', m)   # All apps › in the Pinned in [room] header (MenuRoomPins.qml)
        self.assertIn('menu.jumpBack', m)
        self.assertIn('RoundButton { visible: st.glass; icon: "lock"', m)
        self.assertIn('cat /etc/hostname', m)
        # fits a 720-tall screen (150 % on a 1920x1080 handheld): smaller cells and the content held inside the sheet
        self.assertIn('readonly property bool roomy: panel.height >= 760', m)
        self.assertIn('clip: true', m[m.index('anchors { fill: parent; margins: st.pad; bottomMargin: 0 }') - 200:][:400])
        ms = read('MenuSearch.qml')
        self.assertIn('Search the web for “', ms)
        self.assertIn('action: { type: "url", value: "https://duckduckgo.com/?q="', ms)

    def test_glass_jump_back_in_is_real(self):
        # Board 2's Jump back in: the game played last (Hearth's library, lastPlayed in milliseconds), files from the
        # freedesktop list, the picture folder with new pictures; fewer cards when there's less, never made-up ones.
        def load(name, path):
            loader = importlib.machinery.SourceFileLoader(name, str(path))
            mod = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
            loader.exec_module(mod)
            return mod
        games = load('hearth_games_jump', SHELL / 'hearth-games')
        raw = [{'id': 'steam:1245620', 'title': 'Elden Ring', 'lastPlayed': 1797000000000, 'minutes': 3720},
               {'id': 'steam:1', 'title': 'Never played', 'lastPlayed': 0, 'minutes': 0},
               {'id': 'emu:2', 'title': 'Older', 'lastPlayed': 1790000000000, 'minutes': 30}, {'id': '../x', 'lastPlayed': 5}]
        got = games.recent_games(raw=raw)
        self.assertEqual([g['title'] for g in got], ['Elden Ring', 'Older'])
        self.assertEqual((got[0]['lastPlayed'], got[0]['minutes']), (1797000000000, 3720))
        self.assertEqual(games.recent_games(raw='nonsense'), [])
        menu = load('hearth_appmenu_jump', SHELL / 'hearth-appmenu')
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(menu.new_pictures(os.path.join(d, 'none')), {})
            shots = os.path.join(d, 'Screens')
            os.makedirs(shots)
            for i in range(3):
                open(os.path.join(shots, 'a%d.png' % i), 'w').close()
            old = os.path.join(d, 'old.jpg')
            open(old, 'w').close()
            os.utime(old, (1, 1))
            open(os.path.join(d, 'notes.txt'), 'w').close()
            self.assertEqual(menu.new_pictures(d), {'path': shots, 'name': 'Screens', 'count': 3})
        l = read('Launcher.qml')
        self.assertIn('readonly property var jumpBack:', l)
        self.assertIn('"Played " + agoText(g.lastPlayed)', l)
        self.assertIn('"Pictures · " + newPics.count + " new"', l)
        m = read('MenuCentred.qml')
        self.assertIn('readonly property var recList: !menu ? [] : menu.jumpBack', m)
        # controller hints only while the controller was used last; the bar and desktop stay bright behind
        self.assertIn('(!st.glass || SettingsNav.input === "pad")', m)
        self.assertIn('Theme.liquid ? Qt.rgba(0.02, 0.02, 0.03, 0.06)', m)
        # the Hearth button is a glowing orb; the bar's frost lines up with the real wallpaper
        i = read('Islands.qml')
        self.assertIn('id: orb', i)
        self.assertIn('windowAt: isl.frostAt; screenSize: isl.frostScreen', i)
        self.assertIn('x: -fr.at.x - fr.windowAt.x', read('Frost.qml'))

    def test_glass_board_three_quick(self):
        # Board 3's quick settings, grown into the overhaul's desk-06 (test_quick_controls.py has the rest): round glass
        # switches with live states (Hearth Link counts the PCs that are on), thick sliders, what's playing.
        q = read('QuickAccess.qml')
        js = (SHELL / 'quick.js').read_text()
        for label in ('"Wi-Fi"', '"Bluetooth"', '"Hearth Link"', '"Game Mode"', '"Night light"', '"Quiet"'):
            self.assertIn('name: ' + label, js)
        self.assertIn('(r.peers || []).filter(p => p && p.online).length', q)
        self.assertIn('source: "QuickMedia.qml"', q)
        self.assertIn('id: sliderC', q)

    def test_liquid_glass_shader(self):
        # Liquid Glass's shader (shaders/glass.frag) is built for every graphics API into glass.frag.qsb (qsb, by
        # tools/build-glass-shaders.sh): the built file is newer than its source's last change in git terms (same
        # commit), and the plain-item glass stays as the automatic fallback.
        sh = SHELL / 'shaders'
        self.assertTrue((sh / 'glass.frag').is_file() and (sh / 'glass.frag.qsb').is_file())
        self.assertGreater((sh / 'glass.frag.qsb').stat().st_size, 1000)
        frag = (sh / 'glass.frag').read_text()
        for word in ('refraction', 'blurred(', 'adaptive contrast', 'specular rim', 'clamp(0.5 - d, 0.0, 1.0)'):
            self.assertIn(word, frag)
        gp = read('GlassPane.qml')
        self.assertIn('fragmentShader: "shaders/glass.frag.qsb"', gp)
        self.assertIn('readonly property bool useShader: gpu && fx.status !== ShaderEffect.Error', gp)
        self.assertIn('live: gp.refreshing', gp)              # live only a moment after a change (red flag 19)
        self.assertIn('Timer { id: stillAgain; interval: 1500; onTriggered: gp.refreshing = false }', gp)
        self.assertIn('visible: !gp.useShader', gp)          # the plain glass when the shader can't draw

    def test_picture_list_notes_have_no_semicolons(self):
        # the picture list is split at ";" (a run took a note's words as a picture's name, Dec 12)
        for line in (ROOT / '.github/mantel-shots.txt').read_text().splitlines():
            if line.startswith('#'):
                self.assertNotIn(';', line)

    def test_glass_board_one(self):
        # Board 1 (docs/mockups/mantel-glass/glass-01-desk.jpg): one pill, a dot under open apps, dividers,
        # the date under the clock, coloured folder tiles, a glass title on the left, an ember Ask the Helper.
        import json
        looks = json.loads((ROOT / 'hosts/linux/desktop/theme/palettes.json').read_text())
        g = looks['glass']
        self.assertGreaterEqual(g['windowCorner'], 22)
        lq = looks['_liquid']   # board 1's bar is the Liquid Glass layout's (Settings.barLayout "liquid")
        self.assertEqual(lq['bar']['mark'], 'dot')
        self.assertGreaterEqual(lq['bar']['own']['corners'], lq['bar']['own']['thick'] / 2 - 1)
        i = read('Islands.qml')
        self.assertEqual(i.count('Theme.lookBar.mark === "dot" && !isl.vertical'), 3)   # the two dividers and the Hearth button's orb
        self.assertIn('Qt.formatDate(clock.date, "ddd, MMM d")', i)
        self.assertIn('Theme.lookBar.mark !== "dot" && !isl.vertical', i)
        ts = read('TaskStrip.qml')
        self.assertIn('readonly property bool glassIcon: Theme.lookBar.mark === "dot"', ts)
        self.assertIn('visible: Theme.lookBar.mark !== "dot"', ts)
        dc = read('DeskClock.qml')
        self.assertIn('top: parent.top', dc)
        # The temperature in the person's own unit from Hearth Weather (never forced to one), and the "not set" state
        # has a pill that fixes it; the desktop's layer above the wallpaper takes that click (red flags 17, 20).
        self.assertIn('(weather.unit || "°")', dc)
        self.assertNotIn('9 / 5 + 32', dc)
        self.assertIn('"Choose a place"', dc)
        self.assertIn('DeskState.clockCard = ', dc)
        self.assertIn('onClicked: if (card && card.click) card.click()', read('Desktop.qml'))
        # Glass icons: Hearth's own apps only, and only in the Glass look; every name has its picture.
        ai = read('AppIcons.qml')
        self.assertIn('if (Theme.liquid && GlassIcons.names[i])', ai)
        # Files is titled "Hearth Files" in Glass: still Files' own icon, and with Files pinned its window goes with the
        # pin (the dot under it) instead of a second icon.
        self.assertIn('"Hearth Files": "hearth-files"', ai)
        # A late "gone" from a folder watch that's over never sends Home (or This PC) to C:\\ (Glass pictures, Dec 11).
        fm = read('FileManager.qml')
        ev = fm[fm.index('function folderEvent(word)'):]
        self.assertLess(ev.index('if (watchPath === "") return;'), ev.index('if (word === "gone")'))
        self.assertIn('&& (String(listing.path).startsWith("/") || String(listing.path).startsWith("hearth://"))) ? listing.path : ""', fm)
        # Files fits the screen at 150 % (the hh- picture ran off a 1920x1080 handheld; red flag 16).
        self.assertIn('implicitWidth: Math.min(1180, (screen ? screen.width : 1920) - 60)', fm)
        # Home's Quick access comes from the helper's list (the left menu re-files those under "folders").
        self.assertIn('readonly property var quickAccess: sortPlaces(rawPlaces).filter(', fm)
        self.assertIn('if (ownPin && byKey[ownPin] && byKey[ownPin].pinned) { byKey[ownPin].windows.push(t); continue; }', read('TaskStrip.qml'))
        names = json.loads(re.search(r'var names = (\{.*\});', read('glass-icons.js')).group(1))
        self.assertIn('hearth-files', names)
        for n in names:
            self.assertTrue((SHELL / 'images' / 'glass-icons' / (n + '.svg')).is_file(), n)
        self.assertIn('"Search this PC"', read('FileManager.qml'))
        self.assertIn('readonly property bool glassTile: Theme.clearTiles', read('FileManager.qml'))
        self.assertIn('Theme.clearTiles ? Theme.tile : Theme.panel3', read('FileManager.qml'))
        # No stand-in Notes window in the shell: board 1's Notes is Hearth's own Notes app in glass (board 4's
        # "every Hearth app follows the look"), never a second notes app only pictures can open.
        self.assertFalse((SHELL / 'GlassNote.qml').exists())
        self.assertNotIn('glassnote', read('shell.qml'))
        theme = (ROOT / 'hosts/linux/desktop/theme/hearth-theme').read_text()
        self.assertIn('def glass_window_theme', theme)
        self.assertIn("labwc_json['titlebar'] = ':iconify,max,close'", theme)
        self.assertIn("window.label.text.justify: left", theme)
        sys_text = (ROOT / 'hosts/linux/desktop/shell/hearth-system').read_text()
        self.assertIn("look.get('titlebar')", sys_text)
        self.assertIn('not window_buttons_saved()', sys_text)
        frame = read('Frame.qml')
        self.assertIn('f.kind === "frost" && !f.flat ? 4 : 0', frame)
        self.assertIn('source: "GlassPane.qml"', frame)   # Liquid Glass (the owner, Dec 12): one shared material
        gp = read('GlassPane.qml')
        self.assertIn('the specular rim: bright along the top-left, fainter bottom-right', gp)
        # ONE seamless rounded shape (the owner, Dec 12: "it just needs to be glass"): no inset box, no bands
        self.assertNotIn('sceneBox', gp)
        self.assertNotIn('component Band', gp)
        self.assertFalse((SHELL / 'GlassMask.qml').exists())
        # nothing runs at rest (red flag 19): only a few place checks right after it's shown
        self.assertIn('running: gp.shownNow && gp.checks < 8', gp)
        # the only animation is the moving light, which runs only while the pointer or the focus moves (and never
        # under Reduce motion); nothing loops, nothing runs by itself
        self.assertEqual(gp.count('Animation'), 1, 'only the moving light animates')
        self.assertIn('Behavior on lightAngle { enabled: !Theme.still; NumberAnimation', gp)
        self.assertNotIn('loops:', gp)
        self.assertNotIn('FrameAnimation', gp)


class BarOnEveryEdge(unittest.TestCase):
    def test_anchors_and_reserved_space_for_each_edge(self):
        i = code(read('Islands.qml'))
        # full length on its edge (the default), or shorter at an offset, or anywhere (drag and drop board 2)
        self.assertIn('top: free || edge === "top" || (vertical && (fullLength || !centredAlong))', i)
        self.assertIn('bottom: !free && (edge === "bottom" || (vertical && fullLength))', i)
        self.assertIn('left: free || edge === "left" || (!vertical && (fullLength || !centredAlong))', i)
        self.assertIn('right: !free && (edge === "right" || (!vertical && fullLength))', i)
        self.assertIn('implicitHeight: vertical ? (fullLength ? 0 : alongLen) : band', i)
        self.assertIn('implicitWidth: vertical ? band : (fullLength ? 0 : alongLen)', i)
        self.assertIn('exclusiveZone: reserved', i)
        self.assertIn('readonly property int reserved: autoHide || mb.autoHide === "dodge" || free || mb.over || !onThisScreen ? 0 : band', i)
        for e, k in (('top', 'barTop'), ('bottom', 'barBottom'), ('left', 'barLeft'), ('right', 'barRight')):
            self.assertIn('DeskState.%s = edge === "%s" ? reserved : 0;' % (k, e), i)

    def test_game_mode_return_fix_on_every_edge(self):
        i = read('Islands.qml')
        self.assertIn('property bool settingsReady: Settings.loaded', i)
        self.assertRegex(i, r'Timer \{ interval: 4000; running: !isl\.settingsReady; onTriggered: isl\.settingsReady = true \}')
        self.assertIn('visible: settingsReady && !remapping', i)
        self.assertIn('onReservedChanged: { claim(); refit(); }', i)
        self.assertEqual(i.count('onReservedChanged'), 1)
        self.assertIn('id: remapTimer; interval: 150', i)
        # A bar being replaced never zeroes what the new one set.
        self.assertIn('if (DeskState.barOwner !== isl) return;', i)
        d = read('Dock.qml')
        self.assertIn('if (DeskState.dockOwner === dock)', d)

    def test_vertical_bars_stack_and_menus_open_toward_the_screen(self):
        i = code(read('Islands.qml'))
        self.assertGreaterEqual(i.count('flow: isl.vertical ? GridLayout.TopToBottom : GridLayout.LeftToRight'), 3)
        self.assertIn('if (edge === "left") return Qt.point(isl.band + 2', i)
        self.assertIn('if (edge === "right") return Qt.point(sw - isl.band - 290', i)
        self.assertIn('{ title: title, above: edge === "bottom" }', i)
        self.assertIn('readonly property bool pillCentred: !vertical && !holdsApps && !shelf', i)
        q = code(read('QuickAccess.qml'))
        self.assertIn('DeskState.barEdge === "left"', q)
        self.assertIn('DeskState.barEdge === "bottom"', q)

    def test_apps_in_the_bar_when_the_floating_app_menu_is_off(self):
        i = code(read('Islands.qml'))
        self.assertIn('source: "TaskStrip.qml"', i)
        self.assertIn('active: isl.holdsApps', i)
        ts = code(read('TaskStrip.qml'))
        for fn in ('function activateNth(', 'function toggleShowDesktop(', 'function taskMenu(', 'function finishDrag('):
            self.assertIn(fn, ts)
        self.assertIn('DeskState.mainBar = strip', ts)

    def test_layout_changes_rebuild_live_and_the_classic_taskbar_stays_the_fallback(self):
        sh = code(read('shell.qml'))
        self.assertIn('const wantDock = Theme.dockFloats;', sh)
        self.assertIn('edge: BarLayout.mainSide(Theme.barEdge), holdsApps: !wantDock', sh)
        self.assertIn('function onBarKeyChanged()', sh)
        self.assertIn('Timer { id: rebuild; interval: 300;', sh)
        self.assertIn('active: perScreen.portrait || perScreen.newFailed', sh)
        self.assertIn('newFailed = true;', sh)
        t = read('Theme.qml')
        self.assertIn('readonly property string barKey: barEdge + "/" + (dockFloats ? "dock" : appsNowhere ? "none" : "nodock")', t)

    def test_the_game_mode_button_on_every_edge(self):
        i = code(read('Islands.qml'))
        comp = block(i, 'component GameModeButton')
        self.assertIn('implicitWidth: isl.vertical ? isl.islandH - 6 :', comp)
        self.assertIn('Quickshell.execDetached(["nimbus-mode", "game"])', comp)


class FiveAppMenus(unittest.TestCase):
    def test_loaded_by_file_name_with_the_hearth_menu_as_fallback(self):
        la = code(read('Launcher.qml'))
        for style, f in STYLES.items():
            self.assertIn('%s: "%s"' % (style, f), la)
            self.assertTrue((SHELL / f).exists(), f)
        # (the overhaul, desk-08: the Hearth menu is MenuSheet.qml; Launcher's own grid shows if a style can't load)
        self.assertIn('hearth: "MenuSheet.qml"', la)
        self.assertIn('readonly property bool styled: styleFiles[style] !== undefined && styleLoader.status === Loader.Ready', la)
        self.assertIn('visible: !root.styled', la)
        self.assertIn('readonly property string style: Theme.appMenu', la)
        self.assertNotRegex(la, r'(?<![\w.])(MenuCentred|MenuTiles|MenuStart|MenuClassic)\s*\{')

    def test_every_menu_has_search_controller_keys_and_the_contract(self):
        for style, f in STYLES.items():
            t = code(read(f))
            for need in ('property var menu: null', 'readonly property color scrim:', 'readonly property bool wantsLive:', 'function opened()',
                         'MenuSearch {', 'Qt.Key_Return', 'Qt.Key_Escape', 'Qt.Key_Menu', 'Keys.onPressed: e => st.key(e)'):
                self.assertIn(need, t, '%s: %s' % (f, need))
            if style != 'classic':
                self.assertIn('Qt.Key_Tab', t, f)
            self.assertTrue('MenuHints' in t, f)

    def test_search_covers_apps_games_settings_and_files(self):
        la = code(read('Launcher.qml'))
        fn = block(la, 'function searchAll(')
        for part in ('out.apps', 'out.games', 'out.pages', 'out.files'):
            self.assertIn(part, fn)
        self.assertIn('"files", root.fileQuery', la)

    def test_the_flame_and_no_other_companys_names(self):
        for f in NEW_FILES + ['Launcher.qml', 'Islands.qml']:
            t = read(f)
            self.assertNotRegex(t, r'(?i)\b(windows?\s?(7|8|10|11|logo)|microsoft|win(7|8|10|11)\b)', f)
        i = read('Islands.qml')
        self.assertIn('objectName: "appMenuButton"', i)
        self.assertIn('images/hearth-logo.png', block(code(i), 'objectName: "appMenuButton"'))

    def test_live_tiles_sizes_and_plain_fallback(self):
        mt = code(read('MenuTile.qml'))
        self.assertIn('readonly property int cols: size === "small" ? 1 : size === "medium" ? 2 : 4', mt)
        self.assertIn('readonly property int rows: size === "small" ? 1 : size === "large" ? 4 : 2', mt)
        self.assertIn('readonly property bool plain:', mt)
        self.assertIn('source: "MenuNowPlaying.qml"', mt)
        la = code(read('Launcher.qml'))
        self.assertIn('["small", "medium", "wide", "large"].indexOf(s) >= 0 ? s : dflt', la)

    def test_jump_lists_use_recent_files_then_app_actions(self):
        la = code(read('Launcher.qml'))
        jl = block(la, 'function jumpList(')
        self.assertLess(jl.index('recentFor(entry)'), jl.index('entry.actions'))


class AppMenuHelper(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load(SHELL / 'hearth-appmenu', 'hearth_appmenu_test')

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = self.tmp.name
        old = dict(os.environ)
        self.addCleanup(lambda: (os.environ.clear(), os.environ.update(old)))
        os.environ['HOME'] = self.home
        os.environ.pop('XDG_DATA_HOME', None)
        os.environ.pop('XDG_CACHE_HOME', None)

    def write(self, rel, text):
        p = os.path.join(self.home, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, 'w') as f:
            f.write(text)
        return p

    def test_recent_files_newest_first_with_their_apps(self):
        a = self.write('Documents/Budget 2026.ods', 'x')
        b = self.write('Pictures/shot.png', 'x')
        xbel = f'''<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks" xmlns:mime="http://www.freedesktop.org/standards/shared-mime-info">
  <bookmark href="file://{a.replace(' ', '%20')}" added="2026-11-01T10:00:00Z" modified="2026-11-04T21:14:00.123Z" visited="2026-11-04T21:14:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications>
      <bookmark:application name="LibreOffice" exec="&apos;soffice %u&apos;" modified="2026-11-04T21:14:00Z" count="2"/>
    </bookmark:applications></metadata></info></bookmark>
  <bookmark href="file://{b}" added="2026-11-05T09:00:00Z" modified="2026-11-05T09:00:00Z" visited="2026-11-05T09:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications>
      <bookmark:application name="org.gnome.Loupe" exec="&apos;loupe %u&apos;" modified="2026-11-05T09:00:00Z" count="1"/>
    </bookmark:applications></metadata></info></bookmark>
  <bookmark href="file://{self.home}/gone.txt" added="2026-11-05T10:00:00Z" modified="2026-11-05T10:00:00Z" visited="2026-11-05T10:00:00Z"/>
</xbel>'''
        self.write('.local/share/recently-used.xbel', xbel)
        r = self.m.recent()
        self.assertEqual([x['name'] for x in r], ['shot.png', 'Budget 2026.ods'])   # newest first; a file that's gone left out
        self.assertEqual(r[1]['apps'], ['LibreOffice'])
        self.assertEqual(r[1]['execs'], ['soffice'])
        self.assertEqual(r[1]['folder'], 'Documents')
        self.assertGreater(r[0]['when'], r[1]['when'])

    def test_no_or_broken_list_is_just_empty(self):
        self.assertEqual(self.m.recent(), [])
        self.write('.local/share/recently-used.xbel', '<xbel><bookmark')
        self.assertEqual(self.m.recent(), [])

    def test_file_search_skips_hidden_and_build_folders(self):
        self.write('Documents/stream-setup.txt', 'x')
        self.write('Music/Streams/a.mp3', 'x')
        self.write('.cache/stream-cache.bin', 'x')
        self.write('code/node_modules/stream/index.js', 'x')
        names = [h['name'] for h in self.m.find_files('stream')]
        self.assertIn('stream-setup.txt', names)
        self.assertIn('Streams', names)
        self.assertNotIn('stream-cache.bin', names)
        self.assertNotIn('index.js', names)
        self.assertEqual(self.m.find_files('s'), [])      # one letter: nothing (too many)

    def test_next_events_and_game_updates(self):
        now = int(time.mktime((2026, 11, 5, 12, 0, 0, 0, 0, -1)) * 1000)
        ev = [{'title': 'Bins out', 'date': '2026-11-06', 'allDay': True},
              {'title': 'Game night', 'date': '2026-11-05', 'start': now + 8 * 3600000, 'end': now + 10 * 3600000},
              {'title': 'Done already', 'date': '2026-11-05', 'start': now - 7200000, 'end': now - 3600000}]
        self.assertEqual([e['title'] for e in self.m.next_events(ev, now)], ['Game night', 'Bins out'])
        self.assertIsNone(self.m.game_updates())
        self.write('.cache/hearth/desktop-games.json', json.dumps([{'title': 'Veloren', 'update': True}, {'title': 'Wesnoth'}]))
        self.assertEqual(self.m.game_updates(), {'count': 1, 'titles': ['Veloren']})

    def test_tiles_leave_out_what_is_missing(self):
        calls = []

        def fake(cmd, timeout):
            calls.append(cmd)
            if cmd[:2] == ['hearth-time', '--weather-summary']:
                return {'line': '18° Partly cloudy', 'place': 'Leeds'}
            if 'quick' in cmd:
                return {'setupDone': True, 'shares': 2, 'people': 3, 'usage': {'used': 1, 'total': 4}, 'backups': {'failed': ['Photos']}, 'alerts': []}
            return None
        orig = self.m.run_json
        self.m.run_json = fake
        self.addCleanup(setattr, self.m, 'run_json', orig)
        t = self.m.tiles()
        self.assertEqual(t['weather']['line'], '18° Partly cloudy')
        self.assertNotIn('events', t)                       # no Hearth Calendar: no calendar data (a plain tile)
        self.assertFalse(t['home']['ok'])
        self.assertEqual(t['home']['problems'], ['Backup failed: Photos'])
        self.assertNotIn('updates', t)

    def test_it_only_reads(self):
        src = code(read('hearth-appmenu'))
        self.assertNotRegex(src, r"open\([^)]*['\"][wa]['\"]")
        self.assertNotRegex(src, r'\b(os\.remove|os\.unlink|shutil\.|os\.rename|os\.replace)\b')


class DesktopTestCoversIt(unittest.TestCase):
    def test_screenshots_and_the_never_written_check(self):
        wf = (ROOT / '.github' / 'workflows' / 'desktop-test.yml').read_text()
        self.assertIn('test_mantel_bars_menus.py', wf)
        self.assertIn('for e in bottom top left right; do', wf)
        for shot in ('bar-$e-1-desktop', 'bar-bottom-dock-on', 'dock-off-top-bar', 'autohide', 'menu_shot centred', 'menu_shot tiles',
                     'menu_shot start', 'menu_shot classic', 'menu-search-centred', 'menu-picker', 'glass-menu-classic'):
            self.assertIn(shot, wf, shot)
        self.assertIn("'barLayout', 'barEdge', 'dockFloat', 'appMenu', 'menuTiles'", wf)


class GlassBlurSetting(unittest.TestCase):
    """The owner, Dec 12, 2026: "it actually needs to be like liquid glass, should be able to see stuff behind it like
    other apps etc, also needs a blur setting". Settings › Personalization › Glass in both Settings apps: Blur (Clear 0
    to Frosted 100) and how clear the glass is, remembered, never changed by itself, live, with a preview; it drives
    the shader's blur and goes to Firebox."""

    def test_the_setting_is_remembered_only_when_changed(self):
        st = read('Settings.qml')
        self.assertIn('property int glassBlur: 25', st)
        self.assertIn('"glassBlur"', st)
        self.assertIn('onGlassBlurChanged: save("glassBlur")', st)

    def test_mantels_page_has_both_sliders_and_a_live_preview(self):
        pages = read('settings-pages.js')
        self.assertIn('{ id: "glass", file: "SetGlass.qml", cat: "pers", parent: "appearance", label: "Glass"', pages)
        g = read('SetGlass.qml')
        self.assertIn('title: "Blur"', g)
        self.assertIn('page.blur === 0 ? "Clear" : page.blur === 100 ? "Frosted"', g)
        self.assertIn('title: "See through"', g)   # the owner, Dec 12: "See through" (how clear vs frosted)
        # the preview is the glass itself, over the page's own picture, with the slider's value while it moves
        self.assertIn('GlassPane {', g)
        self.assertIn('source: behind', g)
        self.assertIn('blurValue: page.blur', g)
        self.assertIn('clearValue: page.clear', g)
        # saved a moment after the slider stops, never by itself
        self.assertIn('onTriggered: Settings.glassBlur = page.blur', g)
        self.assertNotIn('Settings.glassBlur =', g.replace('onTriggered: Settings.glassBlur = page.blur', ''))
        self.assertIn('"p": "glass"', read('settings-index.js'))   # its cards are found by search

    def test_the_rust_settings_app_has_the_same_page_and_keys(self):
        rs = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/pers/looks.rs').read_text()
        self.assertIn('pub fn glass(a: &App)', rs)
        self.assertIn('sh.d_num("glassBlur", 25.0)', rs)
        self.assertIn('v.insert("glassBlur".into()', rs)
        self.assertIn('v.insert("glassClear".into()', rs)
        self.assertIn('"Frosted".into()', rs)
        pers = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/pers.rs').read_text()
        self.assertIn('"glass" => looks::glass(a)', pers)
        self.assertIn('Page { id: "glass", cat: "pers", label: "Glass"', (ROOT / 'hosts/hearth-ui/apps/settings/src/pages_list.rs').read_text())

    def test_it_drives_the_shader_blur_live(self):
        gp = read('GlassPane.qml')
        self.assertIn('blurValue >= 0 ? blurValue : Settings.glassBlur', gp)
        self.assertIn('property real blur: gp.blurPx', gp)
        self.assertIn('mipmap: true', gp)
        frag = read('shaders/glass.frag')
        self.assertIn('float lod = max(0.0, log2(blur / 3.0));', frag)
        self.assertIn('if (blur < 0.25) return back(p, 0.0);', frag)   # Clear: no blur at all
        # without the graphics card more blur makes the plain glass frostier instead
        self.assertIn('gp.blurAmount / 100 * 0.15', gp)

    def test_firebox_gets_it_and_glass_shows_the_real_windows_there(self):
        fl = read('FireboxLink.qml')
        self.assertIn('hearth/firebox.conf', fl)
        self.assertIn('mv -f "$f.tmp" "$f"', fl)                      # atomic
        # reloaded through Firebox's own process (the Session part's firebox isn't on PATH, so `firebox --reconfigure`
        # never reached it): SIGHUP is labwc's --reconfigure
        self.assertIn('kill -HUP "$HEARTH_DESKTOP_PID"', fl)
        self.assertNotIn('firebox --reconfigure', fl)
        self.assertIn('Loader { source: "FireboxLink.qml" }', read('shell.qml'))
        self.assertIn('readonly property bool firebox: Quickshell.env("HEARTH_WM") === "firebox"', read('DeskState.qml'))
        gp = read('GlassPane.qml')
        # see-through only for glass whose window asks Firebox for the blur behind it (else the windows behind would
        # show unblurred); the clock card sits on the wallpaper itself and keeps its own wallpaper glass
        self.assertIn('readonly property bool through: DeskState.firebox && firebox && source === null', gp)
        # (Dec 13, 2026: every glass panel follows Firebox like Files: the frame's firebox is bound to DeskState.firebox;
        # the overhaul's quick settings sheet is a GlassMorph whose glass follows it too)
        for f, mark in (('QuickAccess.qml', 'glass.firebox: DeskState.firebox'),
                        ('PowerMenu.qml', 'item.firebox = Qt.binding(() => DeskState.firebox)'),
                        ('MenuCentred.qml', 'item.firebox = Qt.binding(() => DeskState.firebox)'), ('Islands.qml', 'firebox: true')):
            self.assertIn(mark, read(f), f)
        self.assertNotIn('firebox', read('DeskClock.qml'))
        # the bar: each island (and the strip) its own rounded blur
        isl = read('Islands.qml')
        self.assertIn('Component.onCompleted: isl.glassAdd(this)', isl)
        self.assertIn('item.items = Qt.binding(() => isl.glassShapes)', isl)
        self.assertIn('if (through > 0.5) {', read('shaders/glass.frag'))
        # the windows ask Firebox for the blur behind their glass, from a file only Firebox loads (a Quickshell older
        # than 0.3, without BackgroundEffect, never reads it)
        fb = read('FireboxBlur.qml')
        self.assertIn('fb.window.BackgroundEffect.blurRegion = want ? area : null;', fb)
        self.assertIn('area.regions = list;', fb)   # several shapes (the bar's islands), each rounded
        for f in ('QuickAccess.qml', 'PowerMenu.qml', 'Launcher.qml', 'Islands.qml'):
            t = read(f)
            self.assertIn('Loader { active: DeskState.firebox; source: "FireboxBlur.qml"', t.replace('Loader {\n        active: DeskState.firebox\n        source: "FireboxBlur.qml"', 'Loader { active: DeskState.firebox; source: "FireboxBlur.qml"'), f)
        for f in SHELL.glob('*.qml'):
            if f.name != 'FireboxBlur.qml':
                self.assertNotIn('BackgroundEffect.', f.read_text().replace('(BackgroundEffect, FireboxBlur.qml)', ''), f.name)
        c = (ROOT / 'hosts/firebox/src/background-effect.c')
        if c.exists():   # (on the Firebox branch) Firebox reads the same file
            self.assertIn('%s/hearth/firebox.conf', c.read_text())


class LiquidGlassMotion(unittest.TestCase):
    """The owner, Dec 12, 2026: "I want it to have animations like liquid glass as well": morphing, gel press, liquid
    merge, moving light and springs, in the shared material; Reduce motion fades only; frames only while moving."""

    def spring(self, t):
        import math
        z, w = 0.72, 6.8
        wd = w * math.sqrt(1 - z * z)
        return 0.0 if t <= 0 else 1.0 if t >= 1 else 1 - math.exp(-z * w * t) * (math.cos(wd * t) + (z * w / wd) * math.sin(wd * t))

    def test_one_spring_curve_in_mantel_and_the_rust_apps(self):
        th = read('Theme.qml')
        self.assertIn('readonly property int spring: 420', th)
        self.assertIn('const z = 0.72, w = 6.8', th)
        rs = (ROOT / 'hosts/hearth-ui/src/motion.rs').read_text()
        self.assertIn('pub const SPRING: u64 = 420;', rs)
        self.assertIn('let (zeta, w) = (0.72_f32, 6.8_f32);', rs)
        peak = max(self.spring(i / 200) for i in range(1, 200))
        self.assertTrue(1.01 < peak < 1.08, peak)          # a slight overshoot, not a bounce
        self.assertLess(abs(self.spring(0.97) - 1), 0.02)  # settled by the end

    def test_a_behavior_friendly_spring_on_the_same_curve(self):
        # (the Mantel overhaul needs one for Behaviors: Theme.springAt is a function) GlassSpring.qml, a NumberAnimation
        # on Theme.springCurve, which must stay within 2 % of springAt everywhere
        import ast
        th = read('Theme.qml')
        m = re.search(r'readonly property var springCurve: (\[[^\]]+\])', th)
        self.assertIsNotNone(m)
        c = ast.literal_eval(m.group(1))
        self.assertEqual(len(c), 12)
        self.assertEqual(c[-2:], [1.0, 1.0])
        segs, start = [], (0.0, 0.0)
        for i in range(0, 12, 6):
            p1, p2, p3 = (c[i], c[i + 1]), (c[i + 2], c[i + 3]), (c[i + 4], c[i + 5])
            segs.append((start, p1, p2, p3))
            start = p3
        for p0, p1, p2, p3 in segs:
            for k in range(101):
                u = k / 100
                x = (1 - u) ** 3 * p0[0] + 3 * (1 - u) ** 2 * u * p1[0] + 3 * (1 - u) * u * u * p2[0] + u ** 3 * p3[0]
                y = (1 - u) ** 3 * p0[1] + 3 * (1 - u) ** 2 * u * p1[1] + 3 * (1 - u) * u * u * p2[1] + u ** 3 * p3[1]
                self.assertTrue(0 <= x <= 1)
                self.assertLess(abs(y - self.spring(x)), 0.02, (x, y))
        gs = read('GlassSpring.qml')
        self.assertIn('easing.bezierCurve: Theme.springCurve', gs)
        self.assertIn('duration: Theme.still ? 0 : Theme.spring', gs)

    def test_morph_press_merge_and_light_live_in_the_shared_material(self):
        gm = read('GlassMorph.qml')
        # (after the glass/layout split the morph's glass is Frame, whose frost is GlassPane when Glass is on)
        self.assertIn('Frame {', gm)
        self.assertIn('source: "GlassPane.qml"', read('Frame.qml'))
        self.assertIn('Theme.springAt(lin)', gm)
        self.assertIn('if (Theme.still) { progress = 1; fadeIn = 0; fade.restart(); return; }', gm)   # Reduce motion: fade only
        gel = read('GelPress.qml')
        self.assertIn('yScale: 1 - 0.04 * shown', gel)     # 0.96 as tall when pressed
        self.assertIn('xScale: 1 + 0.02 * shown', gel)     # a little wider
        self.assertIn('if (Theme.still) { amount = 0; return; }', gel)
        # (a Scale takes no children: run 26 said "Cannot assign to non-existent default property" and the demo didn't load)
        self.assertIn('property NumberAnimation squish: NumberAnimation {', gel)
        self.assertNotIn('\n    NumberAnimation {', gel)
        frag = read('shaders/glass.frag')
        self.assertIn('return mix(b, a, h) - k * h * (1.0 - h);', frag)   # liquid merge: a smooth union
        self.assertIn('float tl = max(0.0, dot(n, ld));', frag)          # moving light
        gp = read('GlassPane.qml')
        self.assertIn('property rect twin:', gp)
        self.assertIn('HoverHandler {', gp)
        self.assertIn('enabled: gp.useShader && !Theme.still', gp)
        self.assertIn('Behavior on lightAngle { enabled: !Theme.still;', gp)

    def test_key_frames_and_frame_times_are_pictured(self):
        shots = (ROOT / '.github/mantel-shots.txt').read_text()
        for n in ('glass-m-morph-0=glassdemo morph 0.0', 'glass-m-morph-3=glassdemo morph 1.0', 'glass-m-press-1=glassdemo press 1.0',
                  'glass-m-merge-2=glassdemo merge 4', 'glass-m-frames=glassdemo frames'):
            self.assertIn(n, shots)
        demo = read('GlassMotionDemo.qml')
        self.assertIn('FrameAnimation {', demo)
        self.assertIn('running: demo.what === "run" && grow.lin < 1', demo)   # only while it moves
        self.assertIn('Loader { active: !!Quickshell.env("HEARTH_CHECKS"); source: "GlassMotionDemo.qml" }', read('shell.qml'))


if __name__ == '__main__':
    unittest.main()
