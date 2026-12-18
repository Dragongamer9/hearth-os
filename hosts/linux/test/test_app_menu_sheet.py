#!/usr/bin/env python3
"""The app menu (the Mantel overhaul, desk-08; checklist docs/mockups/checklists/mantel-overhaul.md): one sheet with the
search first, Pinned in [the room], Jump back in, All apps A-Z with a letter rail, you with Lock / Sleep / Power; a room
with nothing pinned is never an empty page; the app's right-click menu pins per room, in every room, in the dock, adds it
as a block and shows it in another room; pins are kept per room in activities.json (merge-on-write, never by
themselves), and every menu style reads the room's pins."""
import json
import pathlib
import re
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
SHEET = (SHELL / 'MenuSheet.qml').read_text()
SHELLQ = (SHELL / 'shell.qml').read_text()
LAUNCHER = (SHELL / 'Launcher.qml').read_text()
ACTS = (SHELL / 'Activities.qml').read_text()

LOAD = r'''
const fs = require('fs');
function lib(p, names) { const src = fs.readFileSync(p, 'utf8').replace('.pragma library', ''); const o = {};
  new Function('exports', src + '; for (const k of ' + JSON.stringify(names) + ') exports[k] = eval(k);')(o); return o; }
const A = lib(process.argv[1], ["parse","menuPinsOf","toggledPin","DEFAULT"]);
const B = lib(process.argv[2], ["blockForApp","info"]);
const out = {};
'''


def node(body):
    r = subprocess.run(['node', '-e', LOAD + body + '\nconsole.log(JSON.stringify(out));', str(SHELL / 'activities.js'), str(SHELL / 'blocks.js')],
                       capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


def menu_handler():
    a = SHELLQ.index('onMenuRequested: (entry, x, y) => {')
    return SHELLQ[a:SHELLQ.index('popMenu.popup(launcher.screen, x, y, { title: entry.name', a)]


@unittest.skipUnless(shutil.which('node'), 'needs node')
class RoomPins(unittest.TestCase):
    def test_desk_shows_the_taskbars_pins_until_changed_and_a_new_room_starts_empty(self):
        o = node('''
            const p = A.parse({ "act:default": { name: "Desk" }, "act:couch": { name: "Couch" }, "act:own": { name: "Own", pins: ["x"] } });
            const f = id => p.list.find(r => r.id === id);
            out.desk = A.menuPinsOf(f("default"), ["files", "web"], []);
            out.couch = A.menuPinsOf(f("couch"), ["files", "web"], []);
            out.own = A.menuPinsOf(f("own"), ["files"], []);
            out.every = A.menuPinsOf(f("couch"), ["files"], ["photos", "photos"]);
            out.everyRoom = p.everyRoom;''')
        self.assertEqual(o['desk'], ['files', 'web'], 'nothing changes by itself: Desk keeps what the menu showed')
        self.assertEqual(o['couch'], [], 'Couch has nothing pinned yet')
        self.assertEqual(o['own'], ['x'])
        self.assertEqual(o['every'], ['photos'], 'pinned in every room: once')
        self.assertEqual(o['everyRoom'], [])

    def test_the_rooms_own_list_once_changed_and_every_room(self):
        o = node('''
            const p = A.parse({ "act:default": { name: "Desk", menuPins: ["notes"] }, "act:couch": { name: "Couch", menuPins: [] }, "menu:*": ["photos", 3, ""] });
            const f = id => p.list.find(r => r.id === id);
            out.desk = A.menuPinsOf(f("default"), ["files"], p.everyRoom);
            out.couch = A.menuPinsOf(f("couch"), ["files"], p.everyRoom);
            out.on = A.toggledPin(f("couch"), ["files"], p.everyRoom, "music", true);
            out.off = A.toggledPin(f("default"), ["files"], p.everyRoom, "notes", false);
            out.deskFirst = A.toggledPin(A.parse({}).list[0], ["files", "web"], [], "music", true);''')
        self.assertEqual(o['desk'], ['notes', 'photos'])
        self.assertEqual(o['couch'], ['photos'], 'an emptied room still shows what is pinned in every room')
        self.assertEqual(o['on'], ['music'], 'the every-room list is not copied into the room')
        self.assertEqual(o['off'], [])
        self.assertEqual(o['deskFirst'], ['files', 'web', 'music'], "Desk's first change starts from what it showed")

    def test_the_block_an_app_becomes(self):
        o = node('''
            out.photos = B.blockForApp("hearth-photos", "Photos", "");
            out.music = B.blockForApp("hearth-player", "Music", "");
            out.files = B.blockForApp("hearth-files", "Files", "");
            out.cal = B.blockForApp("org.gnome.Calendar", "Calendar", "");
            out.notes = B.blockForApp("hearth-notes", "Notes", "");''')
        self.assertEqual((o['photos']['kind'], o['photos']['name']), ('photos', 'Photo frame'), 'the board: Add it as a block · Photo frame')
        self.assertEqual(o['music']['kind'], 'media')
        self.assertEqual(o['files']['kind'], 'folder')
        self.assertEqual(o['cal']['kind'], 'calendar')
        self.assertEqual(o['notes'], {'kind': 'apps', 'cfg': {'apps': ['hearth-notes']}, 'name': 'Notes tile'})


class Sheet(unittest.TestCase):
    def test_the_hearth_style_is_the_sheet_and_falls_back(self):
        self.assertIn('hearth: "MenuSheet.qml"', LAUNCHER)
        self.assertIn('readonly property bool styled: styleFiles[style] !== undefined && styleLoader.status === Loader.Ready', LAUNCHER)

    def test_the_boards_parts_in_order(self):
        order = ['"Search apps, games, files, settings and the web"', 'text: "Pinned in"', 'label: st.editing ? "Done" : "Edit"',
                 '" has nothing pinned yet"', '"Pin those three"', '"Copy Desk\'s"', 'text: "Jump back in"', 'text: "All apps"',
                 '"A–Z" : "Most used"', 'st.rail', 'label: "Lock"', 'label: "Sleep"', 'label: "Power ▾"']
        at = [SHEET.index(t) for t in order]
        self.assertEqual(at, sorted(at))
        self.assertIn('st.pcName', SHEET)
        self.assertIn('/.face', SHEET)
        self.assertIn('Activities.openSwitcherFrom(chipMa)', SHEET, 'the room chip changes room (and Where are you? grows out of it)')

    def test_liquid_glass_morph_from_the_orb_and_gel(self):
        self.assertIn('GlassMorph {', SHEET)
        self.assertIn('morph.open()', SHEET)
        self.assertIn('glass.firebox: true', SHEET)
        self.assertIn('FireboxBlur.qml', SHEET)
        self.assertGreaterEqual(SHEET.count('GelPress {'), 4)

    def test_letter_rail_jumps_and_dims(self):
        self.assertIn('function jumpTo(l)', SHEET)
        self.assertIn('st.menu.letters.indexOf(modelData) >= 0', SHEET)
        self.assertIn('enabled: parent.has', SHEET, 'a letter no app starts with is dimmed, not dead')

    def test_controller(self):
        for k in ['Qt.Key_Menu', 'Qt.Key_Tab', 'Qt.Key_Escape', 'Nav.nearest']:
            self.assertIn(k, SHEET)
        self.assertIn('"call", "keyboard", "open"', SHEET, 'Y brings the on-screen keyboard with a controller')
        self.assertIn('onPressAndHold', SHEET, 'touch: hold for the menu')

    def test_fits_a_short_screen(self):
        self.assertIn('menu.jumpBack.slice(0, roomy ? 3 : 2)', SHEET, 'you and Power always fit at 150 % (red flag 16)')
        self.assertIn('clip: true', SHEET)


class TheAppsMenu(unittest.TestCase):
    def test_board_items_in_order(self):
        h = menu_handler()
        order = ['label: "Open"', 'label: "New window"', 'hint: "app\'s own"', 'label: "Pinned in " + roomName', 'label: "Pin in every room"',
                 'label: "In the dock"', 'label: "Add it as a block"', 'label: "Show it in another room"', 'label: "App settings"', 'label: "Uninstall…"']
        at = [h.index(t) for t in order]
        self.assertEqual(at, sorted(at))
        self.assertIn('hint: blk.name', h, 'which block it becomes')
        self.assertIn('BlockStore.addBlock(Activities.blocksRoom, "desktop", blk.kind, blk.cfg)', h)

    def test_where_its_from_and_no_dead_items(self):
        h = menu_handler()
        for t in ['"Flathub · installed"', '"Hearth · installed"', '"Came with Hearth OS"']:
            self.assertIn(t, h)
        self.assertIn('enabled: false, hint: "came with Hearth OS"', h, 'an app that cannot be removed says why (red flag 17)')
        self.assertIn('enabled: false, hint: "make a room first"', h)
        self.assertIn('{ title: entry.name, icon: entry.icon || "", sub: from }', SHELLQ)

    def test_pins_are_kept_without_writing_by_themselves(self):
        self.assertIn('function setMenuPin(appId, on, id)', ACTS)
        self.assertIn('writer.merge({ "menu:*": l })', ACTS, 'merge-on-write (red flag 9)')
        self.assertIn('menuPins: (l || []).slice()', ACTS)
        self.assertNotRegex(SHEET, r'Component\.onCompleted[^\n]*setMenuPin', 'nothing pins by itself')

    def test_every_style_reads_the_rooms_pins(self):
        self.assertIn('for (const id of Activities.menuPins())', LAUNCHER, 'pinnedFirst: Centred, Tiles, Start and Classic too')


if __name__ == '__main__':
    unittest.main()
