#!/usr/bin/env python3
"""hand-3, editing with the controller (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md): the same
editor on a handheld: Desktop, Bar, Lock, Game Mode, the room ▾, ↶ View, Done · B; the picked block's label
"Continue · 3×2 · LB/RB size"; Y slides up the blocks sheet (Suggested, Games, Media, Info, Your AI; LB/RB kinds ·
stick scroll · A add) with the focus in it; its blocks (Now playing with 2 sizes, Friends, Remote Play, Smart stack,
Battery and controllers, Timer); the hints. And desk-03's "Made by people ›" dimmed with why until the owner decides."""
import json
import pathlib
import subprocess
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'

LOAD = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const B = {};
new Function('exports', src + '; for (const k of ["handKinds","handGallery","handLine","handSizes","gallery","KINDS"]) exports[k] = eval(k);')(B);
const out = {};
'''


def node(body):
    r = subprocess.run(['node', '-e', LOAD + body + '\nconsole.log(JSON.stringify(out));', str(SHELL / 'blocks.js')], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


def read(n):
    return (SHELL / n).read_text()


class Sheet(unittest.TestCase):
    def test_kinds_and_suggested_as_the_board(self):
        o = node('out.k = B.handKinds().map(k => k.name); out.s = B.handGallery("suggested", "").map(t => [t.name, B.handLine(t)]);'
                 'out.g = B.handGallery("games", "").map(t => t.id); out.q = B.handGallery("", "weather").map(t => t.id);')
        self.assertEqual(o['k'], ['Suggested', 'Games', 'Media', 'Info', 'Your AI'])
        self.assertEqual(o['s'], [['Now playing', '2 sizes'], ['Friends', "who's playing"], ['Remote Play', 'your PCs'],
                                  ['Smart stack', 'takes turns'], ['Battery', 'and controllers'], ['Timer', 'count down']])
        self.assertIn('continue', o['g'], 'the other kinds are the catalog\'s')
        self.assertIn('weather', o['q'], 'search still finds any block')

    def test_the_editor_uses_them_on_a_narrow_screen(self):
        e = read('BlockEditor.qml')
        self.assertIn('readonly property var kinds: narrow ? B.handKinds() : B.KINDS', e)
        self.assertIn('(narrow ? B.handGallery(kind, query) : B.gallery(kind, query))', e)
        self.assertIn('const ks = kinds, i = ks.findIndex(k => k.id === kind);', e, 'LB/RB go through the sheet\'s own kinds')
        self.assertIn('model: ed.kinds', e)
        self.assertIn('text: ed.narrow ? B.handLine(modelData) : modelData.line', e)

    def test_y_slides_the_sheet_up_with_the_shared_motion(self):
        e = read('BlockEditor.qml')
        self.assertIn('property real sheetK: galleryFocus ? 1 : 0', e)
        self.assertIn('Behavior on sheetK { enabled: !Theme.still; NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }', e)
        self.assertIn('readonly property int sheetH: narrow ? Math.round(height * 0.34 * sheetK) : 0', e)
        self.assertIn('case "gallery": galleryFocus = !galleryFocus; galleryAt = 0; break;', e, 'Y moves the focus into it')
        self.assertIn('"LB/RB: kinds · stick: scroll · A: add"', e)

    def test_the_top_row_and_label(self):
        e = read('BlockEditor.qml')
        self.assertIn('.concat(ed.narrow && ed.surf !== "today" && ed.surf.indexOf("app.") !== 0 ? [] : [{ id: "today", t: "Today" }, { id: "app", t: "An app ▾" }])', e)
        self.assertIn('text: "↶ " + (ed.narrow ? "View" : "Undo")', e)
        self.assertIn('text: ed.scr ? "Keep this" : ed.narrow ? "Done · B" : "Done"', e)
        self.assertIn('ed.narrow ? bv.blk.w + "×" + bv.blk.h + " · LB/RB size"', e)
        self.assertIn('["A", "#3fbf6a", "add / put down"], ["✥", "#ffffff", "move"], ["LB RB", "#ffffff", "size"], ["X", "#3b82f6", "options"], ["Y", "#f2c14e", "blocks"]', e)
        self.assertIn('[["B", "#e5484d", "done"]]', e)

    def test_the_sheet_covers_the_lower_blocks_and_its_cards_fit(self):
        # pictures run 24: the stage shrank to 0.41 under the sheet and the cards were cut off at the bottom
        e = read('BlockEditor.qml')
        self.assertIn('height - (edge + barH + 14) - hintsH - 28)   // hand-3', e)
        self.assertNotIn('- sheetH - (sheetH ? 14 : 0))', e)
        self.assertIn('implicitHeight: ed.narrow ? Math.max(96, Math.min(150, Math.round(ed.height * 0.34) - 140)) : 60', e)

    def test_pictures_can_press_the_controller(self):
        self.assertIn('function pad(b: string): void { const e = SettingsNav.blockEditor; if (e) { e.pad(b, true); e.pad(b, false); } }', read('Blocks.qml'))


class MadeByPeople(unittest.TestCase):
    def test_dimmed_with_why_never_pointing_at_your_ai(self):
        e = read('BlockEditor.qml')
        self.assertNotIn('Text { text: "Made by people ›"; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 14; MouseArea { anchors.fill: parent; onClicked: { gsearch.text = ""; ed.kind = "ai"; } } }', e)
        self.assertIn('onClicked: SettingsNav.toast("Blocks made by other people are coming later")', e)
        self.assertIn('Text { text: "Made by people ›"; color: Theme.muted; opacity: 0.6;', e)


if __name__ == '__main__':
    unittest.main()
