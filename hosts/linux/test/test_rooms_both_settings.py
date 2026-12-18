#!/usr/bin/env python3
"""desk-05 in both Settings apps (the Mantel overhaul, docs/mockups/checklists/mantel-overhaul.md; red flag 24): the Rust
Settings app's Rooms page (hosts/hearth-ui/apps/settings/src/cats/couch.rs) has every section of board 5, as Mantel's
SetRooms.qml: its own desktop (from blocks.json, edited through Mantel's blocks IPC), bar and dock, who can reach you,
picture and sound (read live), the rules that walk you in, its own look with live previews and Every room / Just this
room; and Mantel's Settings can be scrolled for CI's pictures ("settings scroll Y") so the parts below the fold are
pictured."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
COUCH = ROOT / 'hosts/hearth-ui/apps/settings/src/cats/couch.rs'


class RustRoomsPage(unittest.TestCase):
    def setUp(self):
        self.rs = COUCH.read_text()

    def test_every_section_of_board_5(self):
        for head in ('"Its own desktop"', '"Bar and dock"', '"Who can reach you"', '"Picture and sound"', '"Walks you in when"', '"Its own look"'):
            self.assertIn('head(&p, ' + head + ')', self.rs, head)
        for words in ('"Edit this desktop"', '"Start from Desk\'s"', '"Ready-made ›"', '"Its own apps"', '"Same as Desk"', 'Bigger icons on the TV',
                      '"+ Person or app"', "Hearth's own warnings always come through", '"Picture goes to"', '"Night light here"',
                      '"+ Add a rule"', '"When one matches"', '"Every room"', '"Just this room"', '"All of Personalization"',
                      '"Copy this room"', 'Show in Quick settings', 'Sure? Remove', 'Turn rooms off: one desktop for everything, as before'):
            self.assertIn(words, self.rs, words)

    def test_same_keys_as_mantels_page(self):
        # the room's keys SetRooms.qml writes (activities.json), written the same way here
        qml = (SHELL / 'SetRooms.qml').read_text()
        # (rules and Ask first are one list for every room since Rooms, fully customizable: activities.json "rules")
        for key in ('pins', 'through', 'look', 'quick', 'screen', 'sink', 'night', 'power', 'line', 'color'):
            self.assertRegex(qml, r'set\(\{ ' + key + r':|' + key + r': ', key)
            self.assertIn('"' + key + '"', self.rs, key)

    def test_rule_kinds_match_activities_js(self):
        js = (SHELL / 'activities.js').read_text()
        kinds = re.search(r'var RULE_KINDS = \[([^\]]*)\]', js).group(1)
        self.assertEqual(re.findall(r'"(\w+)"', kinds), re.findall(r'\("(\w+)", "[^"]*"\),', self.rs.split('pub const RULE_KINDS')[1].split('];')[0]))

    def test_nothing_changes_by_itself(self):
        # red flag 9: opening the page reads, never writes; Remove asks twice; a copied room's rules start off
        opn = self.rs.split('pub fn open(')[1].split('\n}\n')[0]
        self.assertNotIn('json_cmd', opn)
        self.assertNotIn('desktop_cmd', opn)
        self.assertIn('if !st.sure_remove {\n                    st.sure_remove = true;', self.rs)
        self.assertIn('rule_json(&Rule { on: false, ..x.clone() })', self.rs)
        self.assertIn('on: false, out: matches!(kind,', self.rs, 'a new rule is off until you turn it on')

    def test_desktop_goes_through_mantel(self):
        self.assertIn('"blocks".into(), "editRoom".into()', self.rs)
        self.assertIn('"blocks".into(), "copy".into(), "default".into()', self.rs)
        b = (SHELL / 'Blocks.qml').read_text()
        self.assertIn('function editRoom(room: string): string { root.startEdit("", "", room);', b)
        self.assertIn('function copy(from: string, to: string): string {', b)

    def test_pictured(self):
        sh = (ROOT / '.github/scripts/hearth-apps-rust-shots.d/settings-couch.sh').read_text()
        for n in ('settings-rooms-1', 'settings-rooms-3-reach', 'settings-rooms-4-look'):
            self.assertIn('run ' + n + ' ', sh)
        self.assertIn('"b:couch|desktop|continue"', sh)


class SettingsScroll(unittest.TestCase):
    def test_scroll_command(self):
        s = (SHELL / 'shell.qml').read_text()
        self.assertIn('function scroll(y: int): string { SettingsNav.scrollTo = y; SettingsNav.scrollAt = Date.now(); return "ok"; }', s)
        p = (SHELL / 'SetPage.qml').read_text()
        self.assertIn('page.contentY = SettingsNav.scrollTo < 0 ? end : Math.max(0, Math.min(SettingsNav.scrollTo, end));', p)
        self.assertIn('if (!page.visible) return;', p)
        n = (SHELL / 'SettingsNav.qml').read_text()
        self.assertIn('property real scrollAt: 0', n)

    def test_desk_05_scrolled_pictures(self):
        lst = (ROOT / '.github/mantel-shots-hearth-mantel-overhaul.txt').read_text()
        self.assertIn('ov-05-look=settings scroll -1', lst)
        self.assertIn('hd-ov-05-look=settings scroll -1', lst)
        # the list is split on ";": a comment with one makes a bogus picture (run 26's "hand-2 on one screen")
        for line in lst.splitlines():
            self.assertNotIn(';', line, line)


if __name__ == '__main__':
    unittest.main()


class RoomTextSize(unittest.TestCase):
    """desk-05's "Font and text: Inter · 150 %": a room's own text size, kept in the room (activities.json), read by
    hearth-ui when an app opens in that room; Accessibility › Text size everywhere else. Same in both Settings apps."""

    def node(self, src):
        import json
        import shutil
        import subprocess
        if not shutil.which('node'):
            self.skipTest('node not installed')
        js = (SHELL / 'activities.js').read_text().replace('.pragma library', '')
        out = subprocess.run(['node', '-e', js + '\nconsole.log(JSON.stringify(' + src + '));'], capture_output=True, text=True, check=True)
        return json.loads(out.stdout)

    def test_kept_in_the_room_and_taken_back_out(self):
        now = '{ fontFamily: "Inter", look: "glass" }'
        self.assertEqual(self.node('setRoomText({}, 1.5, ' + now + ')'), {'text': {'textScale': 1.5}})
        self.assertEqual(self.node('setRoomText({ text: { fontFamily: "Inter", textScale: 1.5 }, bar: { barEdge: "left" } }, 0, ' + now + ')'),
                         {'text': {'fontFamily': 'Inter'}, 'bar': {'barEdge': 'left'}})
        self.assertEqual(self.node('setRoomText({}, 0, ' + now + ')'), {}, 'nothing written for a room without its own')

    def test_both_apps_and_hearth_ui(self):
        js = (SHELL / 'activities.js').read_text()
        # (board 1 of rooms-fully-custom: Font and Text size are two rows, so two groups)
        self.assertIn('{ id: "text", name: "Text size", keys: ["textScale"] }', js)
        self.assertIn('{ id: "font", name: "Font", keys: ["fontFamily"] }', js)
        rs = COUCH.read_text() + (COUCH.parent / 'couch_custom.rs').read_text()
        self.assertIn('("text", "Text size", &["textScale"])', rs)
        self.assertIn('pub fn set_room_text(', rs)
        qml = (SHELL / 'SetRooms.qml').read_text()
        self.assertIn('title: "Text size"', qml)
        self.assertIn('onChosen: v => page.setRoomText(v)', qml)
        self.assertIn('"Text size", format!("Apps you open in {} use it', rs)
        ui = (ROOT / 'hosts/hearth-ui/src/ui.rs').read_text()
        self.assertIn('read("nimbus/activities.json").as_ref().and_then(room_text_size)', ui)
