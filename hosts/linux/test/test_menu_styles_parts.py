#!/usr/bin/env python3
"""desk-08 in every app menu style (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md: "All five menu
styles (Hearth, Centered, Tiles, Start, Classic) get these parts"): the search first with the board's words and Y
(and the web row that makes "and the web" true), Pinned in [the room chip] with Edit and a − on each pin, the empty
room's card (Pin those three, Copy Desk's), Jump back in, All apps with A–Z ▾ / Most used ▾ and a letter rail, and
you with this PC's name, Lock, Sleep and Power ▾. The parts live once (shared, the Quality rule) and every style
uses them."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
STYLES = ['MenuCentred.qml', 'MenuTiles.qml', 'MenuStart.qml', 'MenuClassic.qml']


def read(n):
    return (SHELL / n).read_text()


class SharedParts(unittest.TestCase):
    def test_room_pins_header_edit_minus_and_empty_card(self):
        r = read('MenuRoomPins.qml')
        self.assertIn('text: "Pinned in"', r)
        self.assertIn('Activities.openSwitcherFrom(chipMa)', r, 'the room chip opens "Where are you?" (grown out of it)')
        self.assertIn('label: rp.editing ? "Done" : "Edit"', r)
        self.assertIn('if (rp.editing) { Activities.setMenuPin(pc.modelData.id, false); return; }', r, 'the − really unpins')
        self.assertIn('Activities.name + " has nothing pinned yet"', r)
        self.assertIn('"Pin those three"', r)
        self.assertIn('label: "Copy Desk\'s"', r)
        self.assertIn('Activities.setMenuPins(Activities.current, rp.mostUsed.map(e => e.id))', r)

    def test_jump_back_rail_sort_and_you(self):
        j = read('MenuJumpBack.qml')
        self.assertIn('text: "Jump back in"', j)
        self.assertIn('jb.menu.openRow(jr.modelData)', j)
        rail = read('MenuLetterRail.qml')
        self.assertIn('"#", "A", "B"', rail)
        self.assertIn('enabled: parent.has', rail, 'a letter nothing starts with does nothing (and looks dimmed)')
        self.assertIn('visible: !!menu && menu.sortBy === "az"', rail)
        sp = read('MenuSortPill.qml')
        self.assertIn('run: () => menu.sortBy = "used"', sp)
        y = read('MenuYou.qml')
        for part in ('label: "Lock"', 'label: "Sleep"', 'label: "Power ▾"', 'cat /etc/hostname', '/.face'):
            self.assertIn(part, y)

    def test_launcher_sorts_and_knows_the_rooms_pins(self):
        l = read('Launcher.qml')
        self.assertIn('property string sortBy: "az"', l)
        self.assertIn('function letterIndex(l)', l)
        self.assertIn('function letterHead(list, i) { return sortBy === "az"', l)
        self.assertIn('return Activities.menuPins().map(id => apps.find(a => a.id === id)).filter(Boolean);', l)
        self.assertIn('readonly property var roomMostUsed:', l)
        # the letters (the rail) come from the A–Z list whatever the sort
        self.assertIn('for (const a of apps) { const l = letterOf(a);', l)


class EveryStyle(unittest.TestCase):
    def test_each_style_has_every_part(self):
        for n in STYLES:
            s = read(n)
            with self.subTest(style=n):
                self.assertIn('Search apps, games, files, settings and the web', s)
                self.assertIn('webRow: true', s, '"and the web" only where the web row is there')
                self.assertRegex(s, r'b: (st\.searching \? "B" : )?"Y"', 'Y on the controller searches')
                self.assertIn('MenuRoomPins {', s)
                self.assertIn('MenuLetterRail {', s)
                self.assertIn('MenuSortPill {', s)
                self.assertRegex(s, r'MenuJumpBack \{|text: "Jump back in"')
                self.assertRegex(s, r'MenuYou \{|label: "Lock"')
                self.assertRegex(s, r'MenuYou \{|label: "Sleep"')
                self.assertRegex(s, r'MenuYou \{|label: "Power ▾"|"Power ▾"')
                self.assertIn('if (roomPins.editing) roomPins.editing = false;', s, 'B / Esc ends editing first')

    def test_letter_headers_follow_the_sort(self):
        self.assertIn('st.menu.letterHead(st.menu.allApps, index)', read('MenuCentred.qml'))
        self.assertIn('st.menu.letterHead(st.menu.allApps, ai.index)', read('MenuStart.qml'))
        self.assertIn('if (l !== last && menu.sortBy === "az")', read('MenuTiles.qml'))

    def test_centred_shows_this_rooms_pins_and_unpins_while_editing(self):
        c = read('MenuCentred.qml')
        self.assertIn('readonly property var pinned: menu ? menu.roomPins : []', c)
        self.assertIn('onPicked: roomPins.editing ? Activities.setMenuPin(modelData.id, false) : st.menu.launch(modelData)', c)

    def test_classic_search_is_first(self):
        c = read('MenuClassic.qml')
        self.assertLess(c.index('// the search field'), c.index('id: leftList'))

    def test_shared_parts_are_not_copied(self):
        for n in STYLES:
            self.assertNotRegex(read(n), r'has nothing pinned yet', n + ' copies the empty card instead of MenuRoomPins')

    def test_no_layer_effect(self):
        for n in STYLES + ['MenuRoomPins.qml', 'MenuJumpBack.qml', 'MenuLetterRail.qml', 'MenuYou.qml', 'MenuPill.qml', 'MenuSortPill.qml']:
            self.assertNotIn('layer.effect', read(n))


if __name__ == '__main__':
    unittest.main()
