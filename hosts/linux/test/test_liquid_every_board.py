#!/usr/bin/env python3
"""The Mantel overhaul's "every board" Liquid Glass parts (docs/mockups/checklists/mantel-overhaul.md, the owner's
condition on the 15 boards: "needs the see-through option like real liquid glass and animations as well"), on top of
the glass/layout split (the owner, Dec 12, 10:51: "the apple look should be a layout, but glass should be able to be on
the old look as well"): every surface of every board is Glass when Glass is on (Theme.glassOn, any layout), its
animations grow out of what opened them on the shared spring, and Reduce motion makes every one of them a fade with
nothing moving at rest (red flag 19)."""
import pathlib
import re
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'


def read(n):
    return (SHELL / n).read_text()


class Animations(unittest.TestCase):
    def test_glass_grow_springs_and_stops_with_reduce_motion(self):
        g = read('GlassGrow.qml')
        self.assertIn('Behavior on p { enabled: !Theme.still; NumberAnimation { duration: Theme.spring } }', g)
        self.assertIn('readonly property real k: Theme.still ? 1 : from + (1 - from) * Theme.springAt(p)', g)
        self.assertNotIn('loops', g, 'nothing runs at rest')

    def test_menus_and_the_room_chip_grow_out_of_what_opened_them(self):
        p = read('PopMenu.qml')
        self.assertEqual(p.count('transform: GlassGrow { shown: root.shown;'), 2, "both right-click menus' looks")
        self.assertNotIn('scale: root.shown ? 1 : 0.96', p)
        a = read('ActivitySwitcher.qml')
        self.assertIn('transform: GlassGrow { shown: sw.shown; ox: stage.grow.x; oy: stage.grow.y; from: 0.3 }', a)
        self.assertIn('Activities.from.x >= 0 && sw.screen', a)
        act = read('Activities.qml')
        self.assertIn('function openSwitcher() { from = Qt.point(-1, -1); if (switcher) switcher.open(); }', act)
        for f, item in (('MenuRoomPins.qml', 'chipMa'), ('MenuRoomRow.qml', 'changeMa'), ('MenuSheet.qml', 'chipMa')):
            self.assertIn('Activities.openSwitcherFrom(%s)' % item, read(f), f)
        self.assertIn('morph.open()', read('RoomPeek.qml'), "the room chip's peek morphs out of the chip")

    def test_blocks_and_chips_merge_like_liquid(self):
        e = read('BlockEditor.qml')
        self.assertIn('ed.merged = ""; ed.merged = ed.picked;', e)
        self.assertIn('if (ed.merged !== "" && ed.merged === bv.modelData.id && !Theme.still) swellAnim.restart();', e)
        self.assertIn('Behavior on color { enabled: !Theme.still; ColorAnimation { duration: Theme.spring / 2;', e)
        self.assertIn('transform: GelPress { pressed: szMa.pressed; item: szChip }', e, 'controls press like gel')

    def test_every_spring_and_behaviour_on_these_boards_stops_with_reduce_motion(self):
        for f in ('ActivitySwitcher.qml', 'BlockEditor.qml', 'RoomRipple.qml', 'GlassGrow.qml', 'GlassMorph.qml', 'GelPress.qml'):
            src = read(f)
            for m in re.finditer(r'Behavior on [\w.]+ \{([^\n]*)', src):
                line = m.group(0)
                if 'SpringAnimation' in line:
                    self.assertIn('!Theme.still', line, '%s: %s' % (f, line))


if __name__ == '__main__':
    unittest.main()
