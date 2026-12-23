#!/usr/bin/env python3
"""One edit system everywhere (the owner, Dec 22, 2026: "yeah everything needs to be under the new one", "The edit needs to
work in all the hearth apps", "the blocks are confusing, mainly when editing / resizing"): the older editors' files are
gone, each way in opens the new one on the right thing, and what the old ones could do still works: the rules run with
node, the lock screen's keeping with Python."""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.path.insert(0, str(SHELL))
import hearth_blocks_move as mv  # noqa: E402


def read(n):
    return (SHELL / n).read_text()


def node(js, names, body):
    src = ('const fs = require("fs"); const X = {}; new Function("exports", fs.readFileSync(process.argv[1], "utf8").replace(".pragma library", "") + '
           '"; for (const k of ' + json.dumps(names).replace('"', '\\"') + ') exports[k] = eval(k);")(X); const out = {};\n'
           + body + '\nconsole.log(JSON.stringify(out));')
    r = subprocess.run(['node', '-e', src, str(SHELL / js)], capture_output=True, text=True, timeout=60)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


class WaysIn(unittest.TestCase):
    def test_the_older_editors_are_gone_and_nothing_loads_them(self):
        for f in ('DesktopEditor', 'BarArrange', 'ScreenEditor'):
            self.assertFalse((SHELL / (f + '.qml')).exists(), f)
            for q in SHELL.glob('*.qml'):
                self.assertNotRegex(q.read_text(), r'\b%s(\.qml"|\s*\{)' % f, q.name)

    def test_the_bars_right_click(self):
        i = read('Islands.qml')
        self.assertRegex(i, r'"How its items look…".*"call", "bardock", "items"\]')
        self.assertRegex(i, r'"Add a panel…".*"call", "bardock", "panels", "all"\]')
        self.assertIn('"call", "bardock", "items"]', read('SetBarDock.qml'), 'Settings › Bar and dock › Arrange the bar')
        self.assertIn('"call", "bardock", "panels", pw.p.id]', read('ExtraPanels.qml'), "a panel's own right-click: that panel")

    def test_older_names_still_open_it(self):
        s = read('shell.qml')
        d = s[s.index('target: "deskedit"'):]
        self.assertIn('barDockEdit.item.open("items")', d[:400])
        self.assertIn('function arrange(tab: string)', read('ExtraPanels.qml'), 'the Rust Settings app calls "panels arrange"')

    def test_build_anything_and_the_lock_screen(self):
        s = read('shell.qml')
        self.assertIn('function edit(): void { if (SettingsNav.blocks) SettingsNav.blocks.editScreen(null, "", false); }', s)
        self.assertIn('SettingsNav.blocks.editReadyScreen(name)', s)
        self.assertIn('SettingsNav.blocks.startEdit("", "", "", "lock")', s)
        f = read('FirstStart.qml')
        self.assertIn('SettingsNav.blocks.editScreen(SettingsNav.blocks.noScreen, "Start from nothing", say)', f)
        self.assertIn('SettingsNav.blocks.editReadyScreen(', f)

    def test_describe_it_is_in_each(self):
        for f in ('BlockEditor.qml', 'BarDockEdit.qml', 'QuickAccess.qml', 'AppBlocksEditor.qml'):
            self.assertIn('SayBox {', read(f), f)

    def test_every_change_of_the_bar_can_be_undone_and_done_again(self):
        b = read('BarDockEdit.qml')
        for s in ('function onChangedFrom(', 'function undo()', 'function redo()', 'function putAllBack()'):
            self.assertIn(s, b)

    def test_another_surface_is_opened_once_everything_has_followed(self):
        # the first pictures: Build anything and the lock screen opened empty (what's worked out from the surface was still
        # the last one's), and going back could have put a whole-screen layout's blocks on the desktop
        b = read('BlockEditor.qml')
        self.assertIn('onSurfChanged: reload()', b)
        self.assertIn('onRoomChanged: reload()', b)
        self.assertRegex(b, r'function reload\(\) \{ settling = true; draft = \[\];.*Qt\.callLater\(loadNow\); \}')
        self.assertIn('if (settling) { close(); return; }', b, 'nothing is kept before it has opened')

    def test_going_to_another_tab_with_nothing_changed_keeps_nothing(self):
        # Quick settings used to keep a lock screen that was only looked at, so it was in use from then on
        b = read('BlockEditor.qml')
        for tab in ('bardock', 'quick'):
            self.assertIn('if (id === "%s") { if (scr && dirty) { se.keep("%s"); return; } if (scr) close(); else finish();' % (tab, tab), b)
        self.assertIn('if (scr) { if (dirty) se.keep(id); else goTo(id); return; }', b)

    def test_no_function_has_a_propertys_name(self):
        # QML keeps the property and the function is never there: "Qt.callLater: first argument not a function" left the
        # editor empty in the second pictures
        for f in ('BlockEditor.qml', 'ScreenEdit.qml', 'ScreenView.qml', 'BlockInspect.qml', 'MadeCard.qml', 'BarDockEdit.qml', 'BarDraft.qml',
                  'BarItemsEdit.qml', 'BarLayout.qml', 'QuickAccess.qml', 'AppBlocksEditor.qml', 'AppBlocks.qml', 'SayBox.qml', 'Blocks.qml'):
            top = [l for l in read(f).splitlines() if re.match(r'    \S', l)]
            fns = [m.group(1) for l in top for m in [re.match(r'    function (\w+)\(', l)] if m]
            props = [m.group(1) for l in top for m in [re.match(r'    (?:readonly |required |default )*property (?:alias|[\w.<>]+) (\w+)', l)] if m]
            self.assertEqual(sorted(set(fns) & set(props)), [], f)
            self.assertEqual(len(fns), len(set(fns)), f)

    def test_every_tab_of_an_item_is_in_the_part_that_scrolls(self):
        q, depth, at = read('BarItemsEdit.qml'), 0, {}
        for line in q.splitlines():
            c = re.sub(r'//.*', '', re.sub(r'"(\\.|[^"\\])*"', '""', line))
            m = re.search(r'visible: (iv\.forBlock && ed\.tab === "(\w+)"|iv\.forBar)$', line)
            if m:
                at[m.group(2) or 'bar'] = depth
            depth += c.count('{') - c.count('}')
        self.assertEqual(depth, 0)
        self.assertEqual(sorted(at), ['bar', 'does', 'look', 'motion', 'place', 'shows', 'when'])
        self.assertEqual(len(set(at.values())), 1, at)

    def test_a_looks_own_bar_settings_stay_when_one_is_changed(self):
        # Liquid Glass gives the bar its own settings; the first change of one used to drop the others
        self.assertIn('Theme.lookBar.own', read('BarDraft.qml'))


@unittest.skipUnless(shutil.which('node'), 'needs node')
class QuickSettings(unittest.TestCase):
    N = ['CONTROLS', 'SHAPES', 'defaults', 'place', 'setShape', 'sizesOf', 'stepShape', 'nearestShape', 'moveBeside', 'applySay', 'sayContext', 'info']

    def test_dragged_beside_another_the_rest_make_room(self):
        o = node('quick.js', self.N, '''
            const l = X.defaults(false); const ids = x => x.map(c => c.id);
            out.was = ids(l); out.before = ids(X.moveBeside(l, "volume", "wifi", false)); out.after = ids(X.moveBeside(l, "wifi", "volume", true));
            out.same = ids(X.moveBeside(l, "wifi", "wifi", true)); out.odd = ids(X.moveBeside(l, "toaster", "wifi", true));
            out.kept = X.moveBeside(l, "volume", "wifi", false).find(c => c.id === "volume").shape === l.find(c => c.id === "volume").shape;''')
        self.assertEqual(sorted(o['was']), sorted(o['before']))
        self.assertEqual(o['before'].index('volume') + 1, o['before'].index('wifi'))
        self.assertEqual(o['after'].index('volume') + 1, o['after'].index('wifi'))
        self.assertEqual(o['same'], o['was'])
        self.assertEqual(o['odd'], o['was'])
        self.assertTrue(o['kept'], 'its size goes with it')

    def test_sizes_only_ones_it_has(self):
        o = node('quick.js', self.N, '''
            out.bad = []; for (const c of X.CONTROLS) { const s = X.sizesOf(c.id);
              for (let w = 0.5; w < 5; w += 0.5) for (let h = 0.5; h < 3; h += 0.5) if (s.indexOf(X.nearestShape(c.id, w, h)) < 0) out.bad.push(c.id);
              for (const z of s) { const [w, h] = X.SHAPES[z]; const n = X.SHAPES[X.nearestShape(c.id, w, h)]; if (n[0] !== w || n[1] !== h) out.bad.push(c.id + z); }
              if (X.stepShape(c.id, s[0], -1) !== s[0] || X.stepShape(c.id, s[s.length - 1], 1) !== s[s.length - 1]) out.bad.push(c.id); }''')
        self.assertEqual(o['bad'], [])

    def test_say_it(self):
        o = node('quick.js', self.N, '''
            const l = [{ id: "wifi", shape: X.info("wifi").shapes[0] }, { id: "volume", shape: X.info("volume").shapes[0] }];
            const r = X.applySay(l, [{ op: "remove", block: "wifi" }, { op: "add", block: "timer", where: "top" }, { op: "add", block: "toaster" }]);
            out.ids = r.list.map(c => c.id); out.did = r.did; out.was = l.length;
            out.not = X.applySay(l, [{ op: "remove", block: "timer" }]).did;''')
        self.assertEqual(o['ids'], ['timer', 'volume'])
        self.assertEqual(len(o['did']), 2, 'each change is said, what it has not got is skipped')
        self.assertEqual(o['was'], 2)
        self.assertIn("isn't in it", o['not'][0])


@unittest.skipUnless(shutil.which('node'), 'needs node')
class AppWindows(unittest.TestCase):
    N = ['dockAt', 'docked', 'toSide', 'sizeRoom', 'grown', 'applySay']
    # as Hearth Files': a toolbar over a sidebar, the files and the preview, a status line under them
    START = '''const W = 1200, H = 800, P = [{ id: "bar", x: 0, y: 0, w: 1200, h: 50 }, { id: "side", x: 0, y: 50, w: 220, h: 720 },
        { id: "files", x: 220, y: 50, w: 700, h: 720 }, { id: "prev", x: 920, y: 50, w: 280, h: 720 }, { id: "status", x: 0, y: 770, w: 1200, h: 30 }];
        const over = l => { const s = l.filter(p => !p.hidden); let n = 0; s.forEach((a, i) => s.forEach((b, j) => { if (j > i && a.x < b.x + b.w - 1 && b.x < a.x + a.w - 1 && a.y < b.y + b.h - 1 && b.y < a.y + a.h - 1) n++; })); return n; };
        const area = l => l.filter(p => !p.hidden).reduce((n, p) => n + p.w * p.h, 0); const by = (l, id) => l.find(p => p.id === id);
        const out_ = l => l.some(p => p.x < 0 || p.y < 0 || p.x + p.w > W + 1 || p.y + p.h > H + 1);
    '''

    def test_a_part_let_go_beside_another_never_covers_or_leaves_a_hole(self):
        o = node('app-blocks.js', self.N, self.START + '''
            out.bad = []; for (const p of P) for (let x = 10; x < W; x += 90) for (let y = 10; y < H; y += 60) {
              const d = X.dockAt(P, p.id, x, y); if (!d) continue; const l = X.docked(P, p.id, d);
              if (over(l) || out_(l) || l.length !== P.length) out.bad.push([p.id, x, y]); }
            const l = X.docked(P, "side", X.dockAt(P, "side", 910, 400)); out.side = by(l, "side"); out.files = by(l, "files"); out.area = area(l) === W * H; out.same = by(P, "side").x;''')
        self.assertEqual(o['bad'], [])
        self.assertEqual(o['files']['x'], 0, 'the files grow into the place it left')
        self.assertEqual(o['side']['x'] + o['side']['w'], 920)
        self.assertTrue(o['area'])
        self.assertEqual(o['same'], 0, "the kept layout isn't touched by trying")

    def test_sizing_the_others_make_room(self):
        o = node('app-blocks.js', self.N, self.START + '''
            out.bad = []; for (const p of P) for (const e of [{ l: 1 }, { r: 1 }, { t: 1 }, { b: 1 }, { r: 1, b: 1 }, { l: 1, t: 1 }]) for (const d of [-900, -120, -7, 7, 120, 900]) {
              const l = X.sizeRoom(P, p.id, e, d, d, W, H, { grid: 0 }).list; if (over(l) || out_(l) || l.some(q => q.w < 20 || q.h < 20)) out.bad.push([p.id, e, d]); }
            const l = X.sizeRoom(P, "side", { r: 1 }, 100, 0, W, H, { grid: 0 }).list; out.side = by(l, "side").w; out.files = by(l, "files");''')
        self.assertEqual(o['bad'], [])
        self.assertEqual((o['side'], o['files']['x'], o['files']['w']), (320, 320, 600))

    def test_say_it(self):
        o = node('app-blocks.js', self.N, self.START + '''
            const r = X.applySay(P, [{ op: "move", block: "side", where: "right" }], W, H, id => id); out.side = by(r.list, "side"); out.over = over(r.list); out.did = r.did;
            let l = P; for (const p of P) l = X.applySay(l, [{ op: "remove", block: p.id }], W, H, id => id).list; out.left = l.filter(p => !p.hidden).length;''')
        self.assertGreater(o['side']['x'], 800)
        self.assertEqual(o['over'], 0)
        self.assertTrue(o['did'])
        self.assertEqual(o['left'], 1, 'one part always stays')


def ready():
    return sorted((SHELL / 'screens').glob('*.json')) + [p for p in sorted(SHELL.glob('lock-screens/*.json'))]


def load(p):
    try:
        return json.loads(p.read_text())
    except ValueError:
        return None


@unittest.skipUnless(shutil.which('node'), 'needs node')
class WholeScreens(unittest.TestCase):
    N = ['fromScreen', 'toScreen', 'movesPassword', 'screenGallery', 'screenNew', 'LOCK_BLOCKS']

    def test_every_ready_made_screen_opens_and_is_kept_as_it_was(self):
        l = ready()
        self.assertGreaterEqual(len(l), 3, 'the ready-made screens')
        for p in l:
            o = node('blocks.js', self.N, 'const s = %s; const f = X.fromScreen(s); out.back = X.toScreen(f.rest, f.blocks);' % p.read_text())
            was = load(p)
            self.assertEqual({k: v for k, v in o['back'].items() if k != 'blocks'}, {k: v for k, v in was.items() if k != 'blocks'}, p.name)
            self.assertEqual(len(o['back']['blocks']), len(was['blocks']), p.name)
            for b in was['blocks']:
                self.assertTrue(any(all(k in c and c[k] == v for k, v in b.items()) for c in o['back']['blocks']), (p.name, b))

    def test_nothing_covers_or_removes_the_password_block(self):
        o = node('blocks.js', self.N, '''const P = { id: "pw", kind: "scr:password", x: 10, y: 8, w: 7, h: 5 }, C = { id: "c", kind: "scr:clock", x: 0, y: 0, w: 6, h: 3 };
            const at = (b, x, y) => Object.assign({}, b, { x: x, y: y });
            out.on = X.movesPassword([P, C], [P, at(C, 11, 9)], "c"); out.pushed = X.movesPassword([P, C], [at(P, 0, 0), at(C, 10, 8)], "c"); out.gone = X.movesPassword([P, C], [C], "c");
            out.free = X.movesPassword([P, C], [P, at(C, 1, 1)], "c"); out.itself = X.movesPassword([P, C], [at(P, 2, 8), C], "pw");
            out.gallery = X.screenGallery(true, "").map(g => g.id);''')
        self.assertEqual((o['on'], o['pushed'], o['gone'], o['free'], o['itself']), (True, True, True, False, False))
        self.assertNotIn('scr:password', o['gallery'])
        for opens in ('scr:hero', 'scr:search', 'scr:menu', 'scr:gamemode', 'scr:windows', 'scr:icons'):
            self.assertNotIn(opens, o['gallery'], 'only blocks that show things')


class LockKept(unittest.TestCase):
    """The lock screen reads blocks.json first, so what the editor keeps has to get there."""
    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.old = os.environ.get('XDG_CONFIG_HOME')
        os.environ['XDG_CONFIG_HOME'] = os.path.join(self.home, '.config')
        os.makedirs(os.path.join(self.home, '.config/nimbus'))
        self.f = os.path.join(self.home, '.config/nimbus/blocks.json')
        self.lock = {'on': True, 'match': False, 'screen': {'grid': {'cols': 24, 'rows': 14}, 'blocks': [
            {'id': 'pw', 'block': 'password', 'x': 16, 'y': 8, 'w': 7, 'h': 5}]}}

    def tearDown(self):
        shutil.rmtree(self.home)
        if self.old is None:
            os.environ.pop('XDG_CONFIG_HOME', None)
        else:
            os.environ['XDG_CONFIG_HOME'] = self.old

    def put(self, o):
        with open(self.f, 'w') as f:
            f.write(o if isinstance(o, str) else json.dumps(o))

    def got(self):
        with open(self.f) as f:
            return json.load(f)

    def test_there_already_though_the_old_file_never_moved(self):
        self.put({'s:default|lock': {'on': True}, 'b:default|lock|x': {'kind': 'clock'}, 'b:default|desktop|c': {'kind': 'clock'}})
        self.assertTrue(mv.sync('lock-screen.json', self.lock, home=self.home)['ok'])
        g = self.got()
        self.assertIn('b:default|lock|pw', g)
        self.assertNotIn('b:default|lock|x', g)
        self.assertEqual(g['b:default|desktop|c'], {'kind': 'clock'}, 'nothing else changes')

    def test_never_moved_and_not_there_changes_nothing(self):
        self.put({'b:default|desktop|c': {'kind': 'clock'}})
        self.assertFalse(mv.sync('lock-screen.json', self.lock, home=self.home)['ok'])
        self.assertEqual(self.got(), {'b:default|desktop|c': {'kind': 'clock'}})

    def test_a_rooms_own_only_changes_that_room(self):
        self.put({'s:default|lock': {'on': True}, 'b:default|lock|x': {'kind': 'clock'}})
        self.assertTrue(mv.sync('lock-screen.json', self.lock, home=self.home, room='couch')['ok'])
        g = self.got()
        self.assertIn('b:couch|lock|pw', g)
        self.assertEqual(g['b:default|lock|x'], {'kind': 'clock'})

    def test_a_file_that_cant_be_read_is_never_written_over(self):
        self.put('{"b:default|lock|x": {')
        self.assertFalse(mv.sync('lock-screen.json', self.lock, home=self.home, room='couch')['ok'])
        with open(self.f) as f:
            self.assertEqual(f.read(), '{"b:default|lock|x": {')


if __name__ == '__main__':
    unittest.main()
