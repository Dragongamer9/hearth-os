#!/usr/bin/env python3
"""desk-09's last two rows (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md): Screens › The TV ▾ (its own
bar, bigger for the couch, or none on the screen a room sends its picture to) and Apps in this room › Open windows
from ▾ (this room's windows in the bar and dock, or every room's). Both really change the bar (red flag 17), both
are kept only when picked (red flag 9: missing = as before), the TV's is dimmed with why when there's no TV, and
both undo from the editor."""
import json
import pathlib
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'


def read(n):
    return (SHELL / n).read_text()


def parse(obj):
    js = r'''
const fs = require('fs');
const src = fs.readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const o = {}; new Function('exports', src + '; exports.parse = parse;')(o);
console.log(JSON.stringify(o.parse(JSON.parse(process.argv[2])).list));
'''
    r = subprocess.run(['node', '-e', js, str(SHELL / 'activities.js'), json.dumps(obj)], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


class TheTv(unittest.TestCase):
    def test_setting_is_kept_only_when_picked(self):
        s = read('Settings.qml')
        self.assertIn('property string barTv: ""', s)
        self.assertIn('"barScreens", "barTv",', s)
        self.assertIn('onBarTvChanged: save("barTv")', s)

    def test_the_tv_is_a_rooms_picture_screen_not_the_main_one(self):
        a = read('Activities.qml')
        self.assertIn('for (const r of list) if (r.screen && out.indexOf(r.screen) < 0) out.push(r.screen);', a)
        sh = read('shell.qml')
        self.assertIn('readonly property bool isTv: !primary && Activities.tvScreens.indexOf(modelData.name) >= 0', sh)

    def test_each_choice_changes_the_tvs_bar(self):
        sh = read('shell.qml')
        self.assertIn('if (perScreen.isTv && Settings.barTv === "none") {', sh)
        self.assertIn('tvBig: perScreen.isTv && Settings.barTv === "big"', sh)
        self.assertIn('function onBarTvChanged()', sh)
        self.assertIn('onIsTvChanged:', sh)
        self.assertIn('(perScreen.isTv ? Settings.barTv : "")', sh, 'a change rebuilds that screen\'s bar')
        self.assertIn('tvBig && !vertical ? "shelf"', read('Islands.qml'))

    def test_the_drop_down_is_dimmed_with_why_without_a_tv(self):
        e = read('BarDockEdit.qml')
        self.assertIn('{ v: "", t: "Its own bar" }, { v: "big", t: "Bigger, for the couch" }, { v: "none", t: "No bar" }', e)
        self.assertIn('on: root.hasTv && Settings.barScreens !== "main"', e)
        self.assertIn('if (!dp.on) { SettingsNav.toast(dp.why); return; }', e)
        self.assertIn('No TV yet: pick one in Settings › Hearth › Rooms › a room › Picture goes to', e)
        self.assertIn('onPicked: v => root.setS("barTv", v)', e, 'undo covers it (setS)')


class OpenWindowsFrom(unittest.TestCase):
    def test_kept_per_room_this_room_by_default(self):
        l = parse({'act:default': {'name': 'Desk'}, 'act:couch': {'name': 'Couch', 'windows': 'every'}, 'act:x': {'name': 'X', 'windows': 'junk'}})
        by = {r['id']: r for r in l}
        self.assertEqual(by['default']['windows'], '')
        self.assertEqual(by['couch']['windows'], 'every')
        self.assertEqual(by['x']['windows'], '', 'anything else is This room')
        self.assertEqual(parse({})[0]['windows'], '')

    def test_bar_and_dock_follow_it_alt_tab_keeps_the_room(self):
        a = read('Activities.qml')
        self.assertIn('function barShows(t) { return !!cur && cur.windows === "every" || shows(t); }', a)
        self.assertIn('put(id || current, { windows: v === "every" ? "every" : "" })', a)
        self.assertIn('SettingsNav.activityShows = t => Activities.barShows(t);', read('Widgets.qml'))

    def test_the_editor_sets_it_with_undo(self):
        e = read('BarDockEdit.qml')
        self.assertIn('choices: [{ v: "", t: "This room" }, { v: "every", t: "Every room" }]', e)
        self.assertIn('onPicked: v => root.setWindowsFrom(v)', e)
        self.assertIn('undoList = undoList.concat([{ room: r.id, windows: r.windows }])', e)
        self.assertIn('else if (last.room !== undefined) Activities.setWindowsFrom(last.room, last.windows);', e)


if __name__ == '__main__':
    unittest.main()
