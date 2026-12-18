#!/usr/bin/env python3
"""The one block system (the Mantel overhaul, docs/BLOCKS.md, checklist docs/mockups/checklists/mantel-overhaul.md):
blocks.js's rules run with node (format, per-room state, grid, placement with no overlaps, sizes, stacks, undo/redo,
the controller and keyboard keys), the walk-in rules in activities.js, and the one-time move (hearth_blocks_move.py)
with real old files: the old files are kept, no widget is lost, an unreadable file is never written over."""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.path.insert(0, str(SHELL))
import hearth_blocks_move as mv  # noqa: E402

LOAD = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const B = {};
new Function('exports', src + '; for (const k of ["parse","surface","onPage","record","entryFor","copyRoom","fit","rect","cellAt","sizeLabel","minSize","tooSmall","snapSize","sizeStep","overlaps","findSpot","makeRoom","moveTo","resize","alignLines","biggestGap","makeStack","turn","history","remember","undo","redo","keyAction","nearest","gallery","ready","info","CATALOG","KINDS","fitLayout","extent","handInset"]) exports[k] = eval(k);')(B);
const out = {};
'''


def node(body, path='blocks.js'):
    r = subprocess.run(['node', '-e', LOAD + body + '\nconsole.log(JSON.stringify(out));', str(SHELL / path)], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


def blk(i, x, y, w, h, kind='weather', page=0, **kw):
    d = {'id': i, 'kind': kind, 'page': page, 'x': x, 'y': y, 'w': w, 'h': h, 'float': False, 'items': [], 'cfg': {}, 'from': None}
    d.update(kw)
    return d


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Format(unittest.TestCase):
    def test_one_key_per_block_per_room_and_surface(self):
        f = {'b:default|desktop|a': {'kind': 'clock', 'x': 0, 'y': 0, 'w': 3, 'h': 2},
             'b:c|desktop|b': {'kind': 'weather', 'x': 1, 'y': 1, 'w': 2, 'h': 2, 'page': 1},
             's:c|desktop': {'pages': 2, 'density': 'roomy'},
             'b:default|desktop|odd': {'kind': 'from-a-newer-hearth', 'x': 2, 'y': 2, 'w': 2, 'h': 2, 'extra': 1},
             'b:bad': {'kind': 'clock'}, 'moved': {'widgets.json': 'x'}, 'other': 1}
        o = node('const p = B.parse(%s); out.p = p; out.desk = B.surface(p, "default", "desktop"); out.couch = B.surface(p, "c", "desktop");'
                 'out.none = B.surface(p, "nope", "desktop"); out.rec = B.record(out.desk.blocks.find(b => b.id === "odd"));' % json.dumps(f))
        self.assertEqual(sorted(b['id'] for b in o['desk']['blocks']), ['a', 'odd'])
        self.assertEqual((o['couch']['pages'], o['couch']['density'], o['couch']['blocks'][0]['page']), (2, 'roomy', 1))
        self.assertEqual(o['none']['blocks'], [], 'a new room starts empty')
        self.assertEqual(o['rec']['kind'], 'from-a-newer-hearth', 'a block this Mantel can\'t draw keeps its kind when written back')
        self.assertEqual(o['p']['moved'], {'widgets.json': 'x'})

    def test_bad_files_read_safely(self):
        o = node('out.a = B.parse(null); out.b = B.parse([1]); out.c = B.parse({"b:r|desktop|x": "text"});')
        self.assertEqual(o['a']['rooms'], {})
        self.assertEqual(o['c']['skipped'], 1)

    def test_entry_for_keeps_fields_a_newer_hearth_added(self):
        o = node('out.e = B.entryFor({"b:r|desktop|x": {"kind": "clock", "newer": 7}}, "b:r|desktop|x", {"x": 3});')
        self.assertEqual(o['e'], {'kind': 'clock', 'newer': 7, 'x': 3})

    def test_copy_a_rooms_desktop(self):
        f = {'b:default|desktop|a': {'kind': 'clock', 'from': {'file': 'widgets.json'}}, 's:default|desktop': {'pages': 2}, 'b:default|lock|z': {'kind': 'clock'}}
        o = node('out.c = B.copyRoom(%s, "default", "c", "desktop");' % json.dumps(f))
        self.assertEqual(o['c'], {'b:c|desktop|a': {'kind': 'clock'}, 's:c|desktop': {'pages': 2}})

    def test_catalog_every_block_has_sizes_and_the_gallery_kinds(self):
        o = node('out.c = B.CATALOG; out.k = B.KINDS.map(k => k.name); out.s = B.gallery("suggested", "").map(t => t.id);'
                 'out.q = B.gallery("", "folder").map(t => t.id); out.media = B.gallery("media", "").map(t => t.id);')
        self.assertEqual(o['k'], ['Suggested', 'Info', 'Media', 'Games', 'Apps', 'Hearth', 'People', 'Your AI'])
        for t in o['c']:
            self.assertTrue(t['sizes'], t['id'])
        for want in ('calendar', 'pcs', 'stack', 'folder', 'media', 'photos', 'timer', 'continue'):
            self.assertIn(want, o['s'], 'desk-03 More for you')
        self.assertIn('folder', o['q'])
        self.assertNotIn('kept', o['s'] + o['q'] + o['media'])


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Grid(unittest.TestCase):
    def test_the_grid_fits_every_screen_and_scale(self):
        # logical sizes: 1920x1080 at 100, 125, 150, 200 %; the handheld's 1280x800
        cases = [(1920, 1080), (1536, 864), (1280, 720), (960, 540), (1280, 800), (3840, 2160)]
        o = node('out.g = %s.map(s => [B.fit(s[0], s[1], "snug", {bottom: 72}), B.fit(s[0], s[1], "roomy", {bottom: 72})]);' % json.dumps(cases))
        for (w, h), (snug, roomy) in zip(cases, o['g']):
            for g in (snug, roomy):
                self.assertLessEqual(g['x0'] + g['cols'] * (g['cell'] + g['gap']) - g['gap'], w, (w, h))
                self.assertLessEqual(g['y0'] + g['rows'] * (g['cell'] + g['gap']) - g['gap'], h - 72, (w, h))
                self.assertGreaterEqual(g['cols'], 4)
            self.assertGreaterEqual(snug['cols'], roomy['cols'])

    def test_couch_fits_one_screen_on_the_handheld(self):
        # hand-2: on the 1280x800 handheld all six of Couch's blocks on one screen (pictures run 22 put Now playing and
        # Remote Play on page 2); a 1080p screen keeps its own grid; a layout far too big still reflows
        for bottom in (72, 96, 110):
            o = node('const r = B.ready("couch"); const g = B.fit(1280, 800, "snug", {bottom: %d}, B.extent(r)); out.g = g;'
                     'out.l = B.fitLayout(r, g.cols, g.rows); out.e = B.extent(r);' % bottom)
            g = o['g']
            self.assertEqual(o['e'], {'cols': 12, 'rows': 6})
            self.assertEqual({b['page'] for b in o['l']}, {0}, (bottom, g))
            self.assertFalse(any(b.get('moved') for b in o['l']), 'every block stays where Couch put it')
            self.assertGreaterEqual(g['cell'], round(92 * 0.78))
            self.assertLessEqual(g['x0'] + g['cols'] * (g['cell'] + g['gap']) - g['gap'], 1280)
            self.assertLessEqual(g['y0'] + g['rows'] * (g['cell'] + g['gap']) - g['gap'], 800 - bottom)
        o = node('out.a = B.fit(1920, 1080, "snug", {bottom: 72}); out.b = B.fit(1920, 1080, "snug", {bottom: 72}, B.extent(B.ready("couch")));'
                 'out.c = B.fit(960, 540, "snug", {}, {cols: 30, rows: 30}); out.d = B.fit(960, 540, "snug", {});')
        self.assertEqual(o['a'], o['b'], 'a screen that already fits keeps its grid')
        self.assertEqual(o['c'], o['d'], 'never squares too small to read: it reflows instead')
        o = node('const r = B.ready("couch"); out.ok = r.every((a, i) => r.every((b, j) => i === j || !B.overlaps(a, b)));')
        self.assertTrue(o['ok'], "Couch's ready layout never puts one block on another (Friends sat on Remote Play)")
        # the hints along the top on a handheld: the grid starts under them, and Couch still fits one screen
        o = node('const r = B.ready("couch"); const t = B.handInset(1280, 800, false); const g = B.fit(1280, 800, "snug", {top: t, bottom: 96}, B.extent(r));'
                 'out.t = t; out.g = g; out.p = B.fitLayout(r, g.cols, g.rows).map(b => b.page); out.big = B.handInset(1920, 1080, false); out.named = B.handInset(1920, 1080, true);')
        self.assertEqual((o['t'], o['big'], o['named']), (56, 0, 56))
        self.assertGreaterEqual(o['g']['y0'], 56)
        self.assertEqual(set(o['p']), {0})
        f = (SHELL / 'Blocks.qml').read_text()
        self.assertIn('B.extent(s.blocks));', f)
        self.assertIn('top: DeskState.topInset + B.handInset(', f)
        self.assertIn('top: DeskState.topInset + B.handInset(width, height, Theme.handheld)', (SHELL / 'BlockEditor.qml').read_text())
        self.assertIn('B.extent(BlockStore.surface(room, surf).blocks)', (SHELL / 'BlockEditor.qml').read_text(), 'the editor draws the same grid')

    def test_python_and_js_grids_agree(self):
        o = node('out.g = B.fit(1920, 1080, "snug", {bottom: 72});')
        self.assertEqual(o['g'], mv.fit(1920, 1080, 'snug', {'bottom': 72}))

    def test_a_block_past_the_edge_is_drawn_inside_without_changing_it(self):
        o = node('const g = B.fit(960, 540, "snug", {}); out.g = g; out.r = B.rect({x: 30, y: 30, w: 4, h: 2}, g);')
        g, r = o['g'], o['r']
        self.assertEqual((r['cx'] + r['cw'], r['cy'] + r['ch']), (g['cols'], g['rows']))


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Placement(unittest.TestCase):
    def test_a_new_block_never_lands_on_another(self):
        l = [blk('a', 0, 0, 4, 2), blk('b', 4, 0, 4, 2)]
        o = node('out.s = B.findSpot(%s, 4, 2, 8, 4, 0, 1); out.full = B.findSpot(%s, 4, 2, 8, 2, 0, 1);' % (json.dumps(l), json.dumps(l)))
        self.assertEqual(o['s'], {'page': 0, 'x': 0, 'y': 2, 'newPage': False})
        self.assertEqual(o['full']['page'], 1, 'no room: the next page, never 0,0 on top')
        self.assertTrue(o['full']['newPage'])

    def test_others_make_room_and_nothing_overlaps(self):
        l = [blk('w', 0, 0, 2, 2), blk('cal', 4, 0, 3, 2, 'calendar'), blk('m', 0, 2, 3, 1, 'media')]
        o = node('const r = B.moveTo(%s, "w", 4, 0, 12, 6); out.r = r;'
                 'out.ov = []; for (const a of r.blocks) for (const b of r.blocks) if (a.id < b.id && B.overlaps(a, b)) out.ov.push([a.id, b.id]);' % json.dumps(l))
        self.assertEqual(o['ov'], [])
        self.assertIn('cal', o['r']['slid'], '"Calendar slid over"')
        me = [b for b in o['r']['blocks'] if b['id'] == 'w'][0]
        self.assertEqual((me['x'], me['y']), (4, 0))

    def test_a_floating_block_may_overlap(self):
        l = [blk('w', 0, 0, 2, 2), blk('f', 1, 1, 2, 2, float=True)]
        o = node('out.r = B.makeRoom(%s, "w", 8, 4);' % json.dumps(l))
        self.assertEqual(o['r']['slid'], [])

    def test_moves_are_clamped_inside_the_grid(self):
        o = node('out.r = B.moveTo([%s], "a", 99, -3, 8, 4);' % json.dumps(blk('a', 0, 0, 3, 2)))
        a = o['r']['blocks'][0]
        self.assertEqual((a['x'], a['y']), (5, 0))

    def test_align_lines_and_the_empty_space(self):
        l = [blk('a', 0, 0, 2, 2), blk('b', 2, 0, 2, 2)]
        o = node('out.l = B.alignLines(%s, {id: "m", page: 0, x: 4, y: 0, w: 2, h: 2}); out.gap = B.biggestGap(%s, 8, 4, 0);' % (json.dumps(l), json.dumps(l)))
        self.assertIn(0, o['l']['ys'])
        self.assertEqual(o['gap']['w'] * o['gap']['h'], 16)


@unittest.skipUnless(shutil.which('node'), 'needs node')
class SmallScreens(unittest.TestCase):
    def test_a_smaller_screen_reflows_without_overlaps_and_keeps_the_file(self):
        l = [blk('clock', 0, 0, 4, 2), blk('next', 0, 2, 4, 2), blk('play', 0, 4, 4, 1), blk('dl', 0, 5, 4, 2), blk('pcs', 13, 0, 4, 2)]
        o = node('const l = %s; const f = B.fitLayout(l, 11, 6); out.f = f; out.ov = [];'
                 'for (const a of f) for (const b of f) if (a.id < b.id && B.overlaps(a, b)) out.ov.push([a.id, b.id]); out.same = JSON.stringify(l);' % json.dumps(l))
        self.assertEqual(o['ov'], [])
        f = {b['id']: b for b in o['f']}
        self.assertEqual((f['clock']['x'], f['clock']['y']), (0, 0), 'what fits stays')
        self.assertTrue(f['pcs'].get('moved'))
        self.assertTrue(all(b['x'] + b['w'] <= 11 and b['y'] + b['h'] <= 6 for b in o['f']))
        self.assertEqual(json.loads(o['same'])[4]['x'], 13, 'the blocks themselves are not changed')


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Sizes(unittest.TestCase):
    def test_sizes_snap_to_the_blocks_own_and_never_too_small(self):
        o = node('out.a = B.snapSize("weather", 3.4, 2.2); out.b = B.snapSize("weather", 1, 1); out.alt = B.snapSize("weather", 5, 1, true);'
                 'out.small = B.tooSmall("weather", 1, 2); out.label = B.sizeLabel("weather", 3, 2); out.label2 = B.sizeLabel("jump", 8, 2);')
        self.assertEqual(o['a'], {'w': 3, 'h': 2})
        self.assertEqual(o['b'], {'w': 2, 'h': 2}, 'too small to read: it won\'t go smaller')
        self.assertEqual(o['alt'], {'w': 5, 'h': 2}, 'Alt: any size, but still readable')
        self.assertTrue(o['small'])
        self.assertEqual(o['label'], 'Medium 3×2')
        self.assertEqual(o['label2'], 'Wide 8×2', 'desk-03: "Jump back in · Wide 8×2"')

    def test_lb_rb_step_through_its_sizes(self):
        o = node('out.up = B.sizeStep("weather", 2, 2, 1); out.down = B.sizeStep("weather", 2, 2, -1); out.top = B.sizeStep("weather", 4, 3, 1);')
        self.assertEqual((o['up']['w'], o['up']['h']), (3, 2))
        self.assertTrue(o['down']['last'])
        self.assertTrue(o['top']['last'])


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Stacks(unittest.TestCase):
    def test_drop_one_on_another_makes_a_stack_that_takes_turns(self):
        l = [blk('w', 0, 0, 3, 2), blk('c', 3, 0, 3, 2, 'calendar'), blk('m', 0, 2, 3, 2, 'media')]
        o = node('let s = B.makeStack(%s, "w", "c", "s1"); s = B.makeStack(s, "s1", "m", "s2"); out.s = s;'
                 'const st = s.find(b => b.kind === "stack"); out.items = st.items.map(i => i.kind);'
                 'out.morning = B.turn(st.items, {hour: 8}); out.near = B.turn(st.items, {hour: 8, nextEventMin: 30});'
                 'out.playing = B.turn(st.items, {hour: 8, nextEventMin: 30, playing: true}); out.stopped = B.turn(st.items, {playing: true}, {turns: false, at: 1});' % json.dumps(l))
        self.assertEqual(o['items'], ['weather', 'calendar', 'media'])
        self.assertEqual(len(o['s']), 1)
        self.assertEqual((o['morning'], o['near'], o['playing'], o['stopped']), (0, 1, 2, 1))


@unittest.skipUnless(shutil.which('node'), 'needs node')
class UndoRedo(unittest.TestCase):
    def test_undo_and_redo_until_done(self):
        o = node('let h = B.history(); h = B.remember(h, [1]); h = B.remember(h, [1, 2]); let now = [1, 2, 3];'
                 'let u = B.undo(h, now); out.u1 = u.state; u = B.undo(u.h, u.state); out.u2 = u.state; out.none = B.undo(u.h, u.state);'
                 'let r = B.redo(u.h, u.state); out.r1 = r.state; r = B.redo(r.h, r.state); out.r2 = r.state; out.cleared = B.remember(r.h, [9]).future;')
        self.assertEqual((o['u1'], o['u2'], o['none']), ([1, 2], [1], None))
        self.assertEqual((o['r1'], o['r2'], o['cleared']), ([1, 2], [1, 2, 3], []))


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Keys(unittest.TestCase):
    def test_controller_keys_as_the_boards_say(self):
        o = node('const k = (x, h, m) => B.keyAction(x, h, m).act; out.k = {a: k("a", false), a2: k("a", true), lb: B.keyAction("lb").dir, rb: B.keyAction("rb").dir,'
                 'x: k("x"), y: k("y"), view: k("view"), hold: k("view-hold"), b: k("b", false), b2: k("b", true), up: k("up", false), up2: k("up", true),'
                 'shift: B.keyAction("right", true, {shift: true}).act, z: k("z", false, {ctrl: true}), zs: k("z", false, {ctrl: true, shift: true}), del: k("delete")};')
        self.assertEqual(o['k'], {'a': 'pick', 'a2': 'drop', 'lb': -1, 'rb': 1, 'x': 'options', 'y': 'gallery', 'view': 'undo', 'hold': 'redo',
                                  'b': 'done', 'b2': 'putback', 'up': 'focus', 'up2': 'move', 'shift': 'size', 'z': 'undo', 'zs': 'redo', 'del': 'remove'})

    def test_the_d_pad_goes_to_the_next_block_that_way(self):
        l = [blk('a', 0, 0, 2, 2), blk('b', 3, 0, 2, 2), blk('c', 0, 3, 2, 2)]
        o = node('const l = %s; out.r = B.nearest(l, "a", 1, 0); out.d = B.nearest(l, "a", 0, 1); out.none = B.nearest(l, "a", -1, 0);' % json.dumps(l))
        self.assertEqual((o['r'], o['d'], o['none']), ('b', 'c', 'a'))


@unittest.skipUnless(shutil.which('node'), 'needs node')
class WalkIn(unittest.TestCase):
    JS = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', '');
const A = {}; new Function('exports', src + '; exports.parse = parse; exports.matchRule = matchRule; exports.ruleStopped = ruleStopped; exports.ruleLine = ruleLine; exports.ruleWords = ruleWords; exports.rules = rules;')(A);
const out = {};
const f = {"act:c": {"name": "Couch", "screen": "HDMI-A-2", "ask": "ask", "rules": [{"when": "tv", "on": true}, {"when": "controller", "on": false}, {"when": "time", "on": true, "from": "19:00", "days": [5, 6]}]},
           "act:g": {"name": "Game", "ask": "tell", "rules": [{"when": "game", "on": true}]},
           "act:w": {"name": "Work", "rules": [{"when": "wifi", "on": true, "ssid": "Office"}, {"when": "power", "on": false}]},
           "act:old": {"name": "Night", "auto": {"time": "22:30"}}};
const L = A.parse(f).list;
out.tv = A.matchRule(L, "default", {kind: "tv", detail: "HDMI-A-2"});
out.tvOther = A.matchRule(L, "default", {kind: "tv", detail: "DP-1"});
out.ctrlOff = A.matchRule(L, "default", {kind: "controller", detail: ""});
out.fri = A.matchRule(L, "default", {kind: "time", day: 5, now: "19:00"});
out.mon = A.matchRule(L, "default", {kind: "time", day: 1, now: "19:00"});
out.old = A.matchRule(L, "default", {kind: "time", day: 1, now: "22:30"});
out.game = A.matchRule(L, "default", {kind: "game"});
out.here = A.matchRule(L, "g", {kind: "game"});
out.wifi = A.matchRule(L, "default", {kind: "wifi", ssid: "Office"});
out.powerOff = A.matchRule(L, "default", {kind: "power", plugged: true});
const walked = {room: "g", rule: out.game.rule, back: "default"};
out.outEnd = A.ruleStopped(walked, "g", {kind: "game-end"});
out.outElsewhere = A.ruleStopped(walked, "c", {kind: "game-end"});
out.lines = L.map(r => A.ruleLine(r));
out.words = A.ruleWords({when: "time", from: "19:00", until: "", days: [5, 6]});
out.unknown = A.rules({rules: [{when: "lasers", on: true}]});
console.log(JSON.stringify(out));
'''

    def test_rules_act_only_when_turned_on(self):
        o = json.loads(subprocess.run(['node', '-e', self.JS, str(SHELL / 'activities.js')], capture_output=True, text=True, check=True).stdout)
        self.assertEqual((o['tv']['room'], o['tv']['mode']), ('c', 'ask'))
        self.assertIsNone(o['tvOther'], 'Couch\'s TV only')
        self.assertIsNone(o['ctrlOff'], 'a rule that is off never moves you')
        self.assertEqual(o['fri']['room'], 'c')
        self.assertIsNone(o['mon'])
        self.assertEqual(o['old']['room'], 'old', 'the 1.18 switches read as rules')
        self.assertEqual((o['game']['room'], o['game']['mode']), ('g', 'tell'))
        self.assertIsNone(o['here'], 'never the room you\'re in')
        self.assertEqual(o['wifi']['room'], 'w')
        self.assertIsNone(o['powerOff'])
        self.assertTrue(o['outEnd'], 'walks you back out when the game ends')
        self.assertFalse(o['outElsewhere'], 'not if you went somewhere else yourself')
        self.assertEqual(o['words'], 'After 7 PM on Fri and Sat')
        self.assertIn('You start a game · walks out after', o['lines'])
        self.assertEqual(o['unknown'], [])


def write(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(obj if isinstance(obj, str) else json.dumps(obj))


class OneTimeMove(unittest.TestCase):
    """With real old files: Build anything's console desktop and lock screen, 1.14 widgets in two rooms and the bar,
    Game Mode's blocks and an app's layout."""

    def setUp(self):
        self.home = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home)
        self.cfg = self.home / '.config/nimbus'
        self.share = self.home / '.local/share/nimbus'
        os.environ.pop('XDG_CONFIG_HOME', None)
        self.widgets = {'w:a1': {'type': 'clock', 'place': 'desk', 'screen': 'HDMI-A-1', 'x': 40, 'y': 40, 'w': 300, 'h': 220, 'activity': 'default', 'cfg': {'style': 'digital'}},
                        'w:b2': {'type': 'weather', 'place': 'desk', 'screen': 'HDMI-A-1', 'x': 60, 'y': 60, 'w': 330, 'h': 230, 'activity': 'aCouch', 'cfg': {'place': 'Springfield'}},
                        'w:c3': {'type': 'timer', 'place': 'bar', 'activity': '*', 'order': 2},
                        'w:d4': {'type': 'hologram', 'place': 'desk', 'x': 5, 'y': 5, 'w': 100, 'h': 100}}
        write(self.cfg / 'widgets.json', self.widgets)
        write(self.share / 'screen.json', {'on': True, 'from': 'console', 'chosen': True, 'screen': json.loads((SHELL / 'screens/console.json').read_text())})
        write(self.share / 'lock-screen.json', {'on': True, 'screen': json.loads((SHELL / 'lock-screens/hearth.json').read_text())})
        write(self.cfg / 'bar.json', {'items': {'start': ['menu'], 'end': ['clock']}, 'p:x': {'edge': 'top'}})
        write(self.cfg / 'game-mode-ui.json', {'nimbus.gmblocks': json.dumps({'home': [{'id': 'hero', 'block': 'hero', 'x': 0, 'y': 0, 'w': 9, 'h': 6}]}), 'other': 1})
        write(self.cfg / 'apps/hearth-files.json', {'layout': {'blocks': {'mantel-home': {'quick': {'x': 0, 'y': 0, 'w': 12, 'h': 6}}}}})
        self.before = {p: p.read_bytes() for p in self.home.rglob('*.json')}

    def blocks(self):
        return json.loads((self.cfg / 'blocks.json').read_text())

    def test_moves_everything_once_and_keeps_the_old_files(self):
        r = mv.run(str(self.home))
        self.assertEqual(sorted(r['moved']), sorted(['widgets.json', 'screen.json', 'lock-screen.json', 'bar.json', 'game-mode-ui.json', 'apps/hearth-files.json']))
        for p, data in self.before.items():
            self.assertEqual(p.read_bytes(), data, 'the old file is never changed: %s' % p)
            self.assertEqual((pathlib.Path(str(p) + '.pre-blocks.bak')).read_bytes(), data, 'a copy beside it')
        b = self.blocks()
        # no widget lost: every one is there, with the record it came from
        found = {v['from']['key'] for k, v in b.items() if k.startswith('b:') and v.get('from', {}).get('file') == 'widgets.json'}
        self.assertEqual(found, set(self.widgets))
        self.assertEqual(b['b:aCouch|desktop|w-b2']['kind'], 'weather', 'per room: Couch keeps its weather')
        self.assertEqual(b['b:aCouch|desktop|w-b2']['cfg']['place'], 'Springfield')
        self.assertEqual(b['b:*|bar|w-c3']['kind'], 'timer')
        kept = b['b:default|desktop|w-d4']
        self.assertEqual((kept['kind'], kept['from']['rec']['type']), ('kept', 'hologram'), 'a widget it can\'t draw is kept, not dropped')
        console = json.loads((SHELL / 'screens/console.json').read_text())
        self.assertEqual(len([k for k in b if k.startswith('b:default|desktop|') and not k.startswith('b:default|desktop|w-')]), len(console['blocks']))
        self.assertEqual(b['s:default|desktop']['from']['rec']['from'], 'console')
        self.assertTrue(any(k.startswith('b:default|lock|') for k in b))
        self.assertIn('bar', b['s:default|bar'])
        self.assertIn('b:*|gamemode.home|hero', b)
        self.assertIn('b:*|app.hearth-files.mantel-home|quick', b)
        # once: a second run moves nothing and changes nothing (your changes after the move stay)
        b2 = dict(b)
        b2['b:default|desktop|w-a1'] = dict(b['b:default|desktop|w-a1'], x=7)
        write(self.cfg / 'blocks.json', b2)
        self.assertEqual(mv.run(str(self.home))['moved'], [])
        self.assertEqual(self.blocks()['b:default|desktop|w-a1']['x'], 7)

    def test_an_unreadable_old_file_is_left_alone_and_tried_again(self):
        write(self.cfg / 'widgets.json', '{"w:a1": {"type": "clo')
        r = mv.run(str(self.home))
        self.assertNotIn('widgets.json', r['moved'])
        self.assertEqual(r['skipped'][0]['file'], 'widgets.json')
        self.assertEqual((self.cfg / 'widgets.json').read_text(), '{"w:a1": {"type": "clo', 'never written over')
        self.assertNotIn('widgets.json', self.blocks()['moved'])
        write(self.cfg / 'widgets.json', self.widgets)          # fixed (put back from its .bak): it moves next time
        self.assertEqual(mv.run(str(self.home))['moved'], ['widgets.json'])

    def test_an_unreadable_blocks_file_stops_everything(self):
        write(self.cfg / 'blocks.json', 'not json')
        r = mv.run(str(self.home))
        self.assertEqual(r['moved'], [])
        self.assertIn('error', r)
        self.assertEqual((self.cfg / 'blocks.json').read_text(), 'not json')
        self.assertFalse((self.cfg / 'widgets.json.pre-blocks.bak').exists())

    def test_plan_writes_nothing(self):
        r = mv.run(str(self.home), write=False)
        self.assertTrue(r['moved'])
        self.assertFalse((self.cfg / 'blocks.json').exists())

    def test_a_new_pc_with_no_old_files_writes_nothing(self):
        empty = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, empty)
        self.assertEqual(mv.run(str(empty)), {'moved': [], 'skipped': [], 'blocks': 0})
        self.assertFalse((empty / '.config/nimbus/blocks.json').exists())


class NoDeadWidgetMenus(unittest.TestCase):
    """Red flag 17: once the blocks own the desktop, the old "Add widgets…" gallery and "Arrange widgets" added or moved
    widgets nothing draws. They open the one block editor instead, and the desktop's menu names it."""

    def test_old_gallery_opens_the_block_editor(self):
        w = (SHELL / 'Widgets.qml').read_text()
        self.assertIn('function openGallery(n) { if (blocksEdit(n)) return;', w)
        self.assertIn('function startArrange(n) { if (blocksEdit(n)) return;', w)
        self.assertIn('SettingsNav.blocks.startEdit(n || "", "")', w)
        d = (SHELL / 'Desktop.qml').read_text()
        self.assertIn('if (wg && wg.blocksOwn) {', d)
        self.assertIn('"Edit this room\'s desktop…"', d)


class NoReservedNames(unittest.TestCase):
    """CI's QML check (Build and release, Dec 18): BlockFaceFiles.qml's `function short(p)` didn't parse, because
    `short` is a reserved word in QML. No Mantel function may be named with one."""

    def test_no_function_named_with_a_reserved_word(self):
        import re
        bad = re.compile(r'\bfunction (short|int|long|byte|char|float|double|boolean|native|final|abstract|synchronized|'
                         r'transient|volatile|goto|package|private|protected|public|static|enum|interface|implements)\s*\(')
        hits = [f.name for f in SHELL.glob('*.qml') if bad.search(f.read_text())]
        self.assertEqual(hits, [])


if __name__ == '__main__':
    unittest.main()
