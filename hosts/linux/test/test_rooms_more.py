#!/usr/bin/env python3
"""Mantel with rooms, boards 6 to 9 (docs/ROOMS.md, checklist docs/mockups/checklists/rooms-more.md): the menu's
"In this room", quick settings' Rooms row, Edit, what's playing and All settings, a room's fan and power (Game Mode's
Quick Access, both Settings apps, walking in), and the Hearth Store taking the room's colour. Each part is checked where
the checklist says it is, so none of it can quietly go missing."""
import json
import pathlib
import re
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'


def read(p):
    return (ROOT / p).read_text()


def code(t):
    """Without // comments (what they say isn't wiring)."""
    return re.sub(r'(?<!:)//[^\n]*', '', t)


@unittest.skip("rooms-more built these on the menu and quick settings before Liquid Glass; they move into the overhaul's (mantel-overhaul.md desk-06, desk-08), tested in test_overhaul.py")
class TheMenu(unittest.TestCase):          # board 6
    def test_in_this_room_comes_first_loaded_by_file_name(self):
        m = read('hosts/linux/desktop/shell/MenuCentred.qml')
        self.assertIn('source: "MenuRoomRow.qml"', m)
        self.assertLess(m.index('source: "MenuRoomRow.qml"'), m.index('text: "PINNED"'))
        self.assertLess(m.index('text: "PINNED"'), m.index('text: "JUMP BACK IN"'))
        self.assertNotRegex(code(m), r'(?<![\w.])Activities\.', 'the menu itself never reads Activities (the row does)')
        self.assertNotRegex(m, r'(?<![\w.])MenuRoomRow\s*\{')

    def test_the_room_row_lists_open_then_opens_then_pins_and_change_opens_where_are_you(self):
        r = read('hosts/linux/desktop/shell/MenuRoomRow.qml')
        self.assertIn('"IN THIS ROOM"', r)
        self.assertIn('"Change ›"', r)
        self.assertIn('Activities.openSwitcher()', r)
        i_open, i_opens, i_pins = r.index('for (const e of Activities.seen)'), r.index('r.opens'), r.index('r.pins')
        self.assertLess(i_open, i_opens)
        self.assertLess(i_opens, i_pins)
        self.assertIn('out.length >= 6', r)
        self.assertIn('a.win.activate()', r, 'an app open in the room comes back, not a second copy')
        self.assertIn('Nothing open in', r, 'an empty room says so')

    def test_controller_moves_through_the_room_pinned_and_jump_back_in(self):
        m = read('hosts/linux/desktop/shell/MenuCentred.qml')
        self.assertIn('for (let i = 0; i < roomN; i++) out.push(roomRow.item.itemAt(i));', m)
        self.assertIn('if (cur < roomN) roomRow.item.open(cur);', m)
        self.assertIn('if (cur < roomN) roomRow.item.options(cur, it);', m)
        self.assertIn('lit: st.cur === st.roomN + index', m)

    def test_lock_and_power_with_their_words_and_it_fits_a_short_screen(self):
        m = read('hosts/linux/desktop/shell/MenuCentred.qml')
        self.assertIn('label: "Lock"', m)
        self.assertIn('label: "Power"', m)
        self.assertIn('readonly property bool compact: panel.height < 740', m)
        self.assertIn('readonly property int perPage: 12', m)


@unittest.skip("rooms-more built these on the menu and quick settings before Liquid Glass; they move into the overhaul's (mantel-overhaul.md desk-06, desk-08), tested in test_overhaul.py")
class QuickSettings(unittest.TestCase):   # board 7
    def setUp(self):
        self.q = read('hosts/linux/desktop/shell/QuickAccess.qml')

    def test_rooms_row_and_whats_playing_load_by_file_name_and_quick_settings_never_reads_activities(self):
        self.assertIn('source: "QuickRooms.qml"', self.q)
        self.assertIn('source: "QuickMedia.qml"', self.q)
        self.assertNotRegex(code(self.q), r'\b(Activities|WidgetStore)\.')
        self.assertNotRegex(self.q, r'(?<![\w.])(QuickRooms|QuickMedia|MediaCard)\s*\{')
        rooms = read('hosts/linux/desktop/shell/QuickRooms.qml')
        self.assertIn('Activities.switchTo(r.id)', rooms)
        self.assertIn('"ROOMS"', rooms)
        self.assertIn('function step(d)', rooms)

    def test_header_edit_and_all_settings(self):
        self.assertIn('"Quick settings"', self.q)
        self.assertIn('rows[0].unshift("edit")', self.q)
        self.assertIn('case "edit": editing = !editing; break;', self.q)
        self.assertIn('rows.push(["allsettings"])', self.q)
        self.assertIn('case "settings": case "allsettings":', self.q)
        self.assertIn('text: "All settings"', self.q)

    def test_edit_hides_tiles_only_when_you_say_and_keeps_it(self):
        self.assertIn('Settings.quickHidden = l;', self.q)
        self.assertEqual(len(re.findall(r'Settings\.quickHidden\s*=(?!=)', self.q)), 1, 'only Edit writes it')
        s = read('hosts/linux/desktop/shell/Settings.qml')
        self.assertIn('property var quickHidden: []', s)
        self.assertIn('"quickHidden"', s)
        self.assertIn('onQuickHiddenChanged: save("quickHidden")', s)
        self.assertIn('if (editing && tileIds.indexOf(id) >= 0) { toggleHidden(id); return; }', self.q)

    def test_tiles_say_on_or_off_live_and_on_takes_the_room_colour(self):
        self.assertIn('text: t.lit ? "On" : "Off"', self.q)
        self.assertIn('color: lit ? Theme.accent', self.q)   # Theme.accent is the room's colour (rooms.md)
        self.assertIn('"Nothing connected"', self.q)
        self.assertIn('802-11-wireless', self.q, "Wi-Fi says the network it's on")

    def test_the_old_ways_in_stay(self):
        self.assertIn('rows = [["settings", "lock", "power"], ["game"]', self.q)
        self.assertIn('text: "Return to Game Mode"', self.q)


@unittest.skipUnless(shutil.which('node'), 'needs node')
class RoomPower(unittest.TestCase):       # board 8, Mantel's side
    def test_a_room_keeps_its_fan_and_power_and_reads_safely(self):
        js = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const m = {};
new Function('exports', src + '; exports.parse = parse;')(m);
console.log(JSON.stringify([m.parse({"act:g": {"name": "Game", "power": "power-saver"}, "act:x": {"name": "X", "power": "turbo"}}).list, m.parse({}).list]));
'''
        lists = json.loads(subprocess.run(['node', '-e', js, str(SHELL / 'activities.js')], capture_output=True, text=True, check=True).stdout)
        got = {r['name']: r['power'] for r in lists[0]}
        self.assertEqual(got, {'Desk': '', 'Game': 'power-saver', 'X': ''})
        self.assertEqual(lists[1][0]['power'], '')


class RoomPowerWiring(unittest.TestCase):
    def test_walking_in_uses_it_and_both_settings_apps_change_it(self):
        a = read('hosts/linux/desktop/shell/Activities.qml')
        self.assertIn('if (A.POWER.indexOf(r.power) >= 0) Quickshell.execDetached(["python3", powerHelper, "mode", r.power]);', a)
        self.assertIn('title: "Fan and power"', read('hosts/linux/desktop/shell/SetRooms.qml'))
        self.assertIn('"Fan and power"', read('hosts/hearth-ui/apps/settings/src/cats/couch.rs'))

    def test_game_modes_quick_access_has_the_rooms_and_never_writes_by_itself(self):
        ui = read('hosts/decky-hearth-link/src/rooms.tsx')
        for w in ('"Remote Play"', '"Saves"', '"Helper"', '"Desktop"', 'ROOMS', '"flow-children": "horizontal"', 'Fan and power for'):
            self.assertIn(w, ui)
        self.assertIn('<Guard><RoomsSection /></Guard>', read('hosts/decky-hearth-link/src/index.tsx'))
        main = read('hosts/decky-hearth-link/main.py')
        block = main.split('# ---- Rooms (Mantel with rooms, board 8')[1].split('# ---- end Rooms')[0]
        self.assertEqual(block.count('hio.merge_json('), 1)
        self.assertEqual(block.count('hio.update_json('), 1)
        self.assertNotIn('pkexec', block)
        self.assertNotIn('shell=True', block)


class TheStore(unittest.TestCase):        # board 9
    def test_the_room_colours_the_main_buttons_and_the_orange_is_kept_otherwise(self):
        look = read('hosts/hearth-ui/apps/store/src/look.rs')
        self.assertIn('room().unwrap_or(STORE_ORANGE)', look)
        self.assertNotRegex(look, r'pub const ORANGE\b')
        self.assertIn('look::follow(&a.p);', read('hosts/hearth-ui/apps/store/src/view.rs'))
        self.assertIn('pub room: Option<Color>,', read('hosts/hearth-ui/src/theme.rs'))
        for f in ('view.rs', 'w11.rs', 'one.rs'):
            self.assertNotRegex(read('hosts/hearth-ui/apps/store/src/' + f), r'\bORANGE2?\b(?!\w)', f)


if __name__ == '__main__':
    unittest.main()
