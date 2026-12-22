#!/usr/bin/env python3
"""Editing with Blocks (the owner, Dec 22, 2026: "They just dont work, when resizing stff, the blocks are confusing",
"The Describe it needs to be moved over and intigrated into the new blocks edit system"): blocks.js's rules for sizing
from any edge, stacking only on purpose, and Describe it's changes put in place, run with node; and the editors that use
them."""
import json
import pathlib
import shutil
import subprocess
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop/shell'


def read(n):
    return (SHELL / n).read_text()


def node(body):
    load = '''const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', ''); const B = {};
new Function('exports', src + '; for (const k of ["dragSize","stackOn","applySay","sayContext","placeOf","spotFor","overlaps","info"]) exports[k] = eval(k);')(B);
const b = (id, kind, x, y, w, h, page) => ({ id, kind, page: page || 0, x, y, w, h, float: false, items: [], cfg: {}, from: null });
const clash = l => l.some((p, i) => l.slice(i + 1).some(q => B.overlaps(p, q)));
let n = 0; const id = () => 'n' + (++n); const out = {};
'''
    r = subprocess.run(['node', '-e', load + body + '\nconsole.log(JSON.stringify(out));', str(SHELL / 'blocks.js')], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Sizing(unittest.TestCase):
    def test_every_edge_follows_the_pointer_and_the_other_side_stays(self):
        o = node('''const l = [b("a", "weather", 4, 3, 3, 2)];
const s = (side, dw, dh) => { const r = B.dragSize(l, "a", side, dw, dh, 16, 9).block; return [r.x, r.y, r.w, r.h]; };
out.right = s([1, 0], 2.2, 5); out.left = s([-1, 0], -2, 5); out.top = s([0, -1], 9, -1.4); out.bottom = s([0, 1], 9, 2); out.corner = s([-1, -1], -1, -1);
out.leftIn = s([-1, 0], 9, 0); out.edge = s([1, 0], 99, 0); out.leftEdge = s([-1, 0], -99, 0);''')
        self.assertEqual(o['right'], [4, 3, 5, 2], 'only its width, whatever the pointer does up and down')
        self.assertEqual(o['left'], [2, 3, 5, 2], 'the left edge goes left, the right one stays')
        self.assertEqual(o['top'], [4, 2, 3, 3])
        self.assertEqual(o['bottom'], [4, 3, 3, 4])
        self.assertEqual(o['corner'], [3, 2, 4, 3])
        self.assertEqual(o['leftIn'], [5, 3, 2, 2], 'never smaller than it can be read at, its right edge still')
        self.assertEqual((o['edge'][2], o['leftEdge'][0], o['leftEdge'][2]), (12, 0, 7), 'never off the screen')

    def test_the_others_make_room_and_nothing_overlaps(self):
        o = node('''const l = [b("a", "clock", 0, 0, 3, 2), b("c", "calendar", 3, 0, 3, 2), b("d", "media", 0, 2, 4, 2)];
const r = B.dragSize(l, "a", [1, 1], 3, 2, 16, 9); out.clash = clash(r.blocks); out.a = r.block; out.slid = r.slid; out.was = l[0].w; out.n = r.blocks.length;
const z = B.dragSize(l, "a", [1, 0], -9, 0, 16, 9); out.small = z.small;''')
        self.assertFalse(o['clash'])
        self.assertEqual((o['a']['w'], o['a']['h'], o['n'], o['was']), (6, 4, 3, 3), 'and what was there is untouched until it is let go')
        self.assertEqual(sorted(o['slid']), ['c', 'd'])
        self.assertTrue(o['small'], 'it says when it is as small as it can be read at')

    def test_a_stack_is_only_made_over_the_middle(self):
        o = node('''const l = [b("a", "clock", 0, 0, 3, 3)];
out.mid = !!B.stackOn(l, 0, 1.5, 1.5, "z"); out.side = !!B.stackOn(l, 0, 2.6, 1.5, "z"); out.self = !!B.stackOn(l, 0, 1.5, 1.5, "a"); out.page = !!B.stackOn(l, 1, 1.5, 1.5, "z");''')
        self.assertEqual(o, {'mid': True, 'side': False, 'self': False, 'page': False})

    def test_the_editor_uses_them(self):
        e = read('BlockEditor.qml')
        self.assertIn('B.dragSize(ed.draft, bid, side,', e)
        self.assertIn('ed.preview = r.blocks;', e, 'the others make room while it goes, not after')
        self.assertIn('onCanceled: sizer.cancel()', e, 'a press taken away puts it back')
        self.assertIn('model: ed.liveKey === "" ? [] : ed.liveKey.split("|")', e, 'a block is not made again under the pointer')
        self.assertIn('model: [[0, -1], [1, 0], [0, 1], [-1, 0], [1, -1], [1, 1], [-1, 1], [-1, -1]]', e)


@unittest.skipUnless(shutil.which('node'), 'needs node')
class DescribeIt(unittest.TestCase):
    def test_its_changes_touch_only_what_was_asked(self):
        o = node('''const l = [b("a", "clock", 0, 0, 3, 2), b("c", "battery", 6, 6, 2, 2), b("k", "note", 9, 0, 2, 2)];
const r = B.applySay(l, [{ op: "add", block: "weather", where: "top right" }, { op: "size", block: "clock", size: "bigger" }, { op: "remove", block: "battery" }, { op: "remove", block: "news" }], 0, 1, 16, 9, id);
out.clash = clash(r.blocks); out.did = r.did; out.k = r.blocks.find(x => x.id === "k"); const w = r.blocks.find(x => x.kind === "weather"); out.w = [w.x + w.w, w.y]; const c = r.blocks.find(x => x.id === "a"); out.c = c.w * c.h; out.gone = !r.blocks.some(x => x.kind === "battery");''')
        self.assertFalse(o['clash'])
        self.assertEqual(o['w'], [16, 0])
        self.assertGreater(o['c'], 6)
        self.assertTrue(o['gone'])
        self.assertEqual([o['k'][x] for x in 'xywh'], [9, 0, 2, 2], 'what was not mentioned stays')
        self.assertIn("News isn't on this page", o['did'])

    def test_nothing_twice_and_never_empty(self):
        o = node('''const l = [b("a", "clock", 0, 0, 3, 2)];
const r = B.applySay(l, [{ op: "add", block: "clock" }], 0, 1, 16, 9, id); out.n = r.blocks.length; out.did = r.did;
out.none = B.applySay(l, [], 0, 1, 16, 9, id).blocks.length; out.odd = B.applySay(l, [{ op: "add", block: "toaster" }], 0, 1, 16, 9, id).blocks.length;''')
        self.assertEqual((o['n'], o['none'], o['odd']), (1, 1, 1))
        self.assertEqual(o['did'], ['Clock and weather is here already'])

    def test_what_hearth_layout_is_told_matches_what_the_editor_can_do(self):
        o = node('''const c = B.sayContext("your desktop", [b("a", "clock", 0, 0, 3, 2), b("o", "own", 5, 5, 2, 2)], 0, 16, 9); out.kinds = c.kinds.map(k => k.id); out.blocks = c.blocks; out.places = c.places.map(p => p.id);
out.spots = c.places.map(p => { const s = B.spotFor(p.id, 3, 2, 16, 9); return B.placeOf({ x: s.x, y: s.y, w: 3, h: 2 }, 16, 9) === p.id; });''')
        self.assertNotIn('own', o['kinds'])
        self.assertNotIn('kept', o['kinds'])
        self.assertEqual(o['blocks'], [{'id': 'a', 'kind': 'clock', 'name': 'Clock and weather', 'at': 'top left'}])
        self.assertTrue(all(o['spots']), 'a place it is told is where the block then says it is')

    def test_one_box_in_every_editor(self):
        self.assertIn('SayBox {', read('BlockEditor.qml'))
        self.assertIn('SayBox {', read('BarDockEdit.qml'))
        self.assertNotIn('"call", "describe", "open", "block"', read('BlockEditor.qml'), 'no other screen for it')
        s = read('shell.qml')
        self.assertIn('SettingsNav.blocks.say("",', s)
        self.assertIn('barDockEdit.item.sayOpen("")', s)
        self.assertIn('hearth-layout" ] || b=hearth-layout'.replace('" ]', '"; [ -x "$b" ]')[:14], read('SayBox.qml'))

    def test_a_block_you_made_has_a_face(self):
        # it was drawn as "Kept from your old layout. This Mantel can't draw it yet"
        f = read('BlockFace.qml')
        self.assertIn('face.kind === "own" ? ownFace', f)
        self.assertIn('setSource("OwnBlock.qml"', f)
        self.assertIn('place("own", undefined, { id: b.id, name: b.name })', read('BlockEditor.qml'))

    def test_one_way_in(self):
        # the owner, Dec 22: "yeah everyhting needs to be inder the new one": one Edit desktop…, and Settings' Desktop
        # layout page opens the same editors instead of having its own
        d = read('Desktop.qml')
        self.assertEqual(d.count('label: "Edit desktop…"'), 1)
        self.assertNotIn('"deskedit"', d)
        self.assertNotIn('label: "Arrange the bar…"', read('Islands.qml'))
        q = read('SetDesktopLayout.qml')
        rs = (SHELL.parents[2] / 'hearth-ui/apps/settings/src/cats/pers/layout.rs').read_text()
        for x in ('"blocks", "editSurf", "desktop"', '"bardock", "open"', '"blocks", "editSurf", "today"', '"quick", "edit"',
                  '"blocks", "editSurf", "lock"', '"blocks", "editSurf", "gamemode.home"'):
            self.assertIn(x, q)
            self.assertIn(x, rs)
        self.assertNotIn('DropArea', q)
        self.assertIn('function editSurf(', read('Blocks.qml'))
        self.assertIn('quick.startEdit()', read('shell.qml'))
        lay = json.loads((SHELL.parent / 'layouts/liquid-glass.json').read_text())
        self.assertEqual(lay['desktop'], {'barLayout': 'liquid'})


if __name__ == '__main__':
    unittest.main()
