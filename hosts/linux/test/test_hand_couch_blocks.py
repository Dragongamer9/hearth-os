#!/usr/bin/env python3
"""hand-2, a room's desktop on the handheld (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md): Couch's own
blocks bigger and fewer, with Continue drawn from your games' own pictures, Friends (who's online and in what), Now
playing with its progress and Remote Play (your PCs that are on, Stream it); and the bar ends with Game Mode in
every look (the overhaul's boards replace glass board 1's pill without it)."""
import pathlib
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'


def read(n):
    return (SHELL / n).read_text()


class CouchBlocks(unittest.TestCase):
    def test_faces_are_routed(self):
        b = read('BlockFace.qml')
        self.assertIn('face.kind === "continue" || face.kind === "friends" || face.kind === "remote" ? playFace', b)
        self.assertIn('BlockFacePlay { host: face }', b)

    def test_continue_uses_the_games_pictures_and_plays_them(self):
        p = read('BlockFacePlay.qml')
        self.assertIn('command: ["python3", rd.dir + "/hearth-games", "recent"]', read('BlockReads.qml'))
        self.assertIn('source: gcard.modelData.cover || gcard.modelData.hero || gcard.modelData.icon || ""', p)
        self.assertIn('Quickshell.execDetached(["python3", pf.dir + "/hearth-games", "play", gcard.modelData.id])', p)

    def test_friends_and_remote_read_real_data_or_say_why(self):
        p = read('BlockFacePlay.qml')
        self.assertIn('rd.dir + "/hearth-lockscreen", "friends"', read('BlockReads.qml'))
        self.assertIn('(modelData.game ? "in " + modelData.game : "online")', p)
        self.assertIn('rd.dir + "/hearth-link-settings", "status"', read('BlockReads.qml'))
        self.assertIn('"Hearth Link isn\'t running, so your PCs can\'t be checked. Settings › Hearth › Your devices"', p)
        self.assertIn('"call", "settings", "page", "remote"', p, 'Stream it opens Remote play, a real page')
        self.assertIn('running: rd.on("games")', read('BlockReads.qml'), 'reads only while shown (red flag 19)')
        self.assertIn('running: rd.on("friends")', read('BlockReads.qml'))
        self.assertIn('running: rd.on("link")', read('BlockReads.qml'))

    def test_now_playing_shows_its_progress_only_while_playing(self):
        b = read('BlockFace.qml')
        self.assertIn('visible: !!md.player && md.player.lengthSupported && md.player.length > 0', b)
        self.assertIn('running: kn.live && !!kn.player && kn.player.isPlaying', read('BlockKnows.qml'))

    def test_couch_ready_layout_has_the_boards_blocks(self):
        self.assertIn('couch: [["continue", 0, 0, 5, 4], ["clock", 5, 0, 4, 4], ["weather", 9, 0, 3, 2], ["friends", 9, 2, 3, 2], ["media", 0, 4, 6, 2], ["remote", 6, 4, 6, 2]]', read('blocks.js'))


class Hints(unittest.TestCase):
    def test_handheld_desktop_hints_match_the_controller(self):
        b = read('Blocks.qml')
        self.assertIn('[["A", "open", "#3fae5a"], ["Y", "search", "#d9a521"], ["View", "rooms", "#ffffff"], ["☰", "quick settings", "#ffffff"]]', b)
        self.assertIn('visible: (Theme.handheld || per.modelData.height <= 820 && per.modelData.width <= 1300) && SettingsNav.input === "pad"', b, 'a handheld-sized screen too, like quick settings')
        p = read('Pad.qml')
        self.assertIn('!pad.deskY()', p, 'Y with the desktop in front: the search')
        self.assertIn('case "rooms": if (SettingsNav.widgets) SettingsNav.widgets.openActivities(); break;', p, 'a View tap: Where are you?')


class TheBar(unittest.TestCase):
    def test_game_mode_in_every_look(self):
        i = read('Islands.qml')
        self.assertEqual(i.count('visible: active && !Settings.gameModeOff;'), 3)
        self.assertNotIn('!Settings.gameModeOff && Theme.lookBar.mark !== "dot"', i)


if __name__ == '__main__':
    unittest.main()
