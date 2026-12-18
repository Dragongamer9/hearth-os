#!/usr/bin/env python3
"""Mantel with rooms (docs/ROOMS.md, checklist docs/mockups/checklists/rooms.md): the rules in activities.js (run with
node), and that each part is wired where the checklist says, so none of it can quietly go missing."""
import json
import pathlib
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
JS = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const m = {};
new Function('exports', src + '; exports.parse = parse; exports.nextPreset = nextPreset; exports.color = color; exports.ROOM_COLORS = ROOM_COLORS;')(m);
const out = {};
out.empty = m.parse({}).list;
out.couch = m.parse({"current": "c", "act:c": {"name": "Couch", "color": "#F2B01E", "reach": "odd", "auto": {"tv": true, "time": "25:00"}, "opens": ["a.desktop", 3]}}).list;
out.preset = m.nextPreset(m.parse({"act:c": {"name": "Couch"}}).list);
out.colors = m.ROOM_COLORS;
console.log(JSON.stringify(out));
'''


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Rules(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.r = json.loads(subprocess.run(['node', '-e', JS, str(SHELL / 'activities.js')], capture_output=True, text=True, check=True).stdout)

    def test_desk_is_the_first_room_and_has_no_colour_so_nothing_changes(self):
        d = self.r['empty'][0]
        self.assertEqual((d['id'], d['name'], d['icon'], d['line'], d['color']), ('default', 'Desk', 'display', 'Mouse and keyboard', ''))

    def test_a_room_reads_safely(self):
        c = [x for x in self.r['couch'] if x['name'] == 'Couch'][0]
        self.assertEqual(c['color'], '#f2b01e')
        self.assertEqual(c['reach'], 'all', 'an unknown reach is Everyone')
        self.assertEqual(c['auto'], {'controller': False, 'tv': True, 'time': ''}, 'a bad time is off')
        self.assertEqual(c['opens'], ['a.desktop'])

    def test_new_room_suggests_the_next_one(self):
        self.assertEqual(self.r['preset']['name'], 'Away')
        self.assertEqual(len(self.r['colors']), 7, 'seven colours, as the mockup')


class Wiring(unittest.TestCase):
    def read(self, name):
        return (SHELL / name).read_text()

    def test_the_room_is_always_in_the_bar_after_the_hearth_button(self):
        chip = self.read('ActivityChip.qml')
        self.assertIn('readonly property bool wanted: true', chip)
        self.assertIn('name: "chevd"', chip)
        isl = self.read('Islands.qml')
        self.assertIn('if (room && !roomDone && T.baseId(id) === "menu") { out.push("activity"); roomDone = true; }', isl)
        self.assertNotIn('active: !isl.shelf\n            source: "ActivityChip.qml"', isl)

    def test_where_are_you_opens_from_the_bar_super_tab_and_view(self):
        self.assertIn('"Where are you?"', self.read('ActivitySwitcher.qml'))
        self.assertIn("hearth-mantel-ipc call activities switcher", (ROOT / 'hosts/linux/desktop/labwc/rc.xml').read_text())
        self.assertIn("self.out.send({'t': 'rooms'})", self.read('hearth-pad'))
        self.assertIn('case "rooms": if (SettingsNav.widgets) SettingsNav.widgets.openActivities()', self.read('Pad.qml'))

    def test_the_accent_is_the_rooms_colour_or_yours(self):
        theme = self.read('Theme.qml')
        self.assertIn('Settings.roomAccent !== "own"', theme)
        import re
        self.assertNotIn('Activities.', re.sub(r'//[^\n]*', '', theme), 'Theme never depends on Activities loading')
        self.assertIn('"roomAccent"', self.read('Settings.qml'))
        rust = (ROOT / 'hosts/hearth-ui/src/theme.rs').read_text()
        self.assertIn('pub fn room_color', rust)

    def test_settings_has_rooms_as_its_own_hearth_section_in_both_apps(self):
        pages = self.read('settings-pages.js')
        self.assertIn('{ id: "rooms", icon: "couch", label: "Rooms", landing: "rooms", group: "hearth" }', pages)
        page = self.read('SetRooms.qml')
        for part in ('Opens when you walk in', 'Picture goes to', 'Sound goes to', 'Who can reach you', 'Night light here',
                     'Walks you in when', 'Switching by itself', 'Its own look', 'Its own desktop',
                     'Walk in now', 'Copy this room', 'Each room\'s colour', 'My own accent', 'New room'):
            self.assertIn(part, page, part)
        # the rules' words (the overhaul's desk-05) live in activities.js, shared with "Where are you?"
        js = self.read('activities.js')
        for part in ('A controller wakes up', 'The TV turns on', 'You start a game in Game Mode', 'After a time of day', 'On a Wi-Fi network'):
            self.assertIn(part, js, part)
        rust = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/couch.rs').read_text()
        self.assertIn('pub const PAGES: &[&str] = &["rooms", "couch-desk-away"];', rust)
        self.assertIn('"My own accent"', rust)

    def test_walking_in_never_changes_your_own_settings(self):
        act = self.read('Activities.qml')
        walk = act.split('function walkIn(fromRoom) {', 1)[1].split('\n    }\n', 1)[0]
        # it reads Settings (Game Mode off?) but never writes one (rooms, fully customizable: RoomPc puts the PC's on for
        # the session only)
        self.assertNotRegex(walk, r'Settings\.\w+\s*=[^=]')
        self.assertIn('Pipewire.preferredDefaultAudioSink = n', walk)
        self.assertIn('SettingsNav.roomScreen', self.read('MainScreen.qml'))
        self.assertIn('SettingsNav.roomNight', self.read('shell.qml'))
        self.assertIn('SettingsNav.roomReach !== "all" ? "room"', self.read('NotifyHub.qml'))


if __name__ == '__main__':
    unittest.main()
