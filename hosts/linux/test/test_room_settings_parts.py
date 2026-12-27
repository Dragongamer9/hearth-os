#!/usr/bin/env python3
"""desk-05, Settings › Hearth › Rooms › a room (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md): the
room's icon, name and line with its seven colours (the picked one ringed); Bar and dock (its apps as chips with +, Its
own apps / Same as Desk, Bigger icons on the TV); Who can reach you (Family only, its people and apps as chips that
really come through, Hearth's own warnings always); Picture and sound read live; Walk in now, Copy this room, Show in
Quick settings, Remove…; its own look with a live preview of each, Font and Sounds per room."""
import json
import pathlib
import subprocess
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'
LOAD = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const A = {};
new Function('exports', src + '; for (const k of ["parse","lets","throughList","throughWords","LOOK_GROUPS","ROOM_COLORS"]) exports[k] = eval(k);')(A);
const out = {};
'''


def node(body):
    r = subprocess.run(['node', '-e', LOAD + body + '\nconsole.log(JSON.stringify(out));', str(SHELL / 'activities.js')], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


def read(n):
    return (SHELL / n).read_text()


class WhoCanReachYou(unittest.TestCase):
    def test_the_list_is_kept_and_cleaned(self):
        o = node('out.r = A.parse({"act:couch": {name: "Couch", through: [{kind: "person", name: " Mom "}, {kind: "app", id: "Discord", mentions: true}, {kind: "x"}, 3, null]}}).list.find(r => r.id === "couch");'
                 'out.w = out.r.through.map(A.throughWords); out.d = A.parse({}).list[0];')
        self.assertEqual(o['w'], ['Mom', 'Discord: only mentions'])
        self.assertTrue(o['r']['quick'])
        self.assertEqual(o['d']['through'], [])
        self.assertTrue(o['d']['quick'])

    def test_people_and_apps_come_through_and_only_mentions_means_that(self):
        o = node('const t = [{kind: "person", name: "Mom"}, {kind: "app", id: "Discord", name: "Discord", mentions: true}, {kind: "app", id: "Hearth Helper", name: "Hearth Helper", mentions: false}];'
                 'out.a = [A.lets(t, "Messages", "Mom", "dinner?", ["chris"]), A.lets(t, "Messages", "Sam", "hi", ["chris"]),'
                 'A.lets(t, "Discord", "#general", "hello all", ["chris"]), A.lets(t, "Discord", "#general", "@chris look", ["chris"]),'
                 'A.lets(t, "discord", "Sam", "mentioned you in #mods", ["chris"]), A.lets(t, "Hearth Helper", "Done", "", []), A.lets([], "Mail", "x", "y", [])];')
        self.assertEqual(o['a'], [True, False, False, True, True, True, False])

    def test_notifications_use_it(self):
        n = read('Notifications.qml')
        self.assertIn('import "activities.js" as A', n)
        self.assertIn('|| A.lets(SettingsNav.roomThrough, n.appName, n.summary, n.body, [Quickshell.env("USER") || ""]))) pop = true;', n)
        self.assertIn('Binding { target: SettingsNav; property: "roomThrough"; value: Activities.roomThrough }', read('Widgets.qml'))
        self.assertIn('if (!rule.allow && !warn)', n, "Hearth's own warnings always come through")


class ThePage(unittest.TestCase):
    def test_parts_of_the_board(self):
        p = read('SetRooms.qml')
        for part in ('model: A.ROOM_COLORS', 'visible: parent.on; border.width: 3', 'name: page.r ? page.r.icon : "display"; size: 52',
                     'title: "Bar and dock"', 'text: "Its own apps"', 'text: "Same as Desk"', '"Bigger icons on the TV: "',
                     'title: "Who can reach you"', '"everything else waits ›"', 'text: "+ Person or app"', "Hearth's own warnings always come through",
                     'waited for you', 'title: "Picture and sound"', 'chip: page.scr ? "connected now" : "not connected"', '"the TV\'s own picture mode"',
                     '"volume as you left it"', 'title: "Night light here"', '"Show in Quick settings"', '"Sure? Remove "', '"Remove " + (page.r ? page.r.name : "") + "…"',
                     'LookSwatch { Layout.leftMargin: 12; group: lookRow.modelData.id; v: lookRow.vals }', 'title: "Font"', 'title: "Sounds"'):
            self.assertIn(part, p, part)
        self.assertNotIn('textScaleNow', p, 'no guessed text size (red flag 18)')

    def test_quick_settings_lists_only_rooms_shown_there(self):
        self.assertIn('Activities.list.filter(a => a.quick !== false || a.id === Activities.current)', read('QuickAccess.qml'))

    def test_font_and_sounds_per_room(self):
        o = node('out.g = A.LOOK_GROUPS.filter(g => g.id === "font" || g.id === "text" || g.id === "sounds").map(g => g.keys);')
        # (the room's own text size, textScale, is kept in the room only: Settings.qml has no such key, apps read it)
        self.assertEqual(o['g'], [['fontFamily'], ['textScale'], ['soundSet']])
        self.assertNotIn('property real textScale', read('Settings.qml'))
        s = read('Settings.qml')
        self.assertRegex(s, r'\.concat\(\["fontFamily", "soundSet"[^\]]*\]\)')      # (whole themes added more beside them)
        self.assertIn('readonly property string font: Settings.fontFamily || lookDef.font || "sans-serif"', read('Theme.qml'))
        self.assertRegex(read('Sounds.qml'), r'\["hearth", ("[a-z]+", )*"freedesktop", "off"\]\.indexOf\(Settings\.soundSet\) >= 0 \? Settings\.soundSet')
        self.assertNotIn('layer.effect', read('LookSwatch.qml'))


if __name__ == '__main__':
    unittest.main()
