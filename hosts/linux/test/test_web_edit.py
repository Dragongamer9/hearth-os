"""Blocks in Hearth's web apps (the owner, Dec 22, 2026: "The edit needs to work in all the hearth apps", "The new edit"):
hosts/hearth-apptheme/edit.js, put in every window by apptheme.rs. Its rules with node; and, where Playwright and a
browser are there, the editor itself on the apps' own pages: sizing, moving, taking away, undo, Describe it, Done, and the
app opened again with the layout."""
import json
import pathlib
import re
import shutil
import subprocess
import sys
import unittest

HOSTS = pathlib.Path(__file__).resolve().parents[2]
EDIT = HOSTS / 'hearth-apptheme/edit.js'
sys.path.insert(0, str(pathlib.Path(__file__).parent))


def node(js):
    r = subprocess.run(['node', '-e', f'const M = require({json.dumps(str(EDIT))});\n{js}'], capture_output=True, text=True, timeout=30)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


LAID = 'const P = {w: 1000, h: 700}; const R = [{x:0,y:0,w:1000,h:50},{x:0,y:50,w:250,h:610},{x:250,y:50,w:750,h:610},{x:0,y:660,w:1000,h:40}];'


@unittest.skipUnless(shutil.which('node'), 'node')
class Rules(unittest.TestCase):
    def test_an_edge_moves_the_whole_line(self):
        o = node(LAID + 'M.sizeSide(R, 1, "right", 330, P); console.log(JSON.stringify([R, M.over(R)]))')
        self.assertEqual((o[0][1]['w'], o[0][2]['x'], o[0][2]['w']), (330, 330, 670))
        self.assertFalse(o[1])
        o = node(LAID + 'M.sizeSide(R, 1, "bottom", 600, P); console.log(JSON.stringify(R))')
        self.assertEqual((o[1]['h'], o[2]['h'], o[3]['y'], o[3]['h']), (550, 550, 600, 100), 'everything on the line')
        o = node(LAID + 'M.sizeSide(R, 1, "right", 5000, P); console.log(JSON.stringify(R))')
        self.assertGreaterEqual(o[2]['w'], 40, 'never squeezed to nothing')

    def test_taking_away_and_docking_leave_no_hole_and_no_overlap(self):
        o = node(LAID + '''const a = R.map(r => ({...r})); M.closeGap(a, 1); const one = a[2];
            const b = R.map(r => ({...r})); M.dock(b, 1, M.dockAt(b, 1, false, 900, 300)); const c = R.map(r => ({...r})); M.dock(c, 1, M.dockAt(c, 1, false, 620, 350));
            const area = l => l.reduce((n, r) => n + r.w * r.h, 0); console.log(JSON.stringify([one, b, M.over(b), area(b), c, M.over(c), area(c)]))''')
        self.assertEqual((o[0]['x'], o[0]['w']), (0, 1000))
        self.assertEqual(o[1][1], {'x': 750, 'y': 50, 'w': 250, 'h': 610}, 'the side list on the other side')
        self.assertEqual((o[2], o[3]), (False, 700000))
        self.assertEqual((o[4][1]['x'], o[4][1]['w'], o[5], o[6]), (250, 750, False, 700000), 'in its middle: they change places')

    def test_a_bar_keeps_its_height_in_another_window(self):
        o = node(LAID + 'const l = R.map(r => M.toLines(r, P)); console.log(JSON.stringify(l.map(a => M.fromLines(a, {w: 1600, h: 1000}))))')
        self.assertEqual(o[0], {'x': 0, 'y': 0, 'w': 1600, 'h': 50})
        self.assertEqual(o[1], {'x': 0, 'y': 50, 'w': 250, 'h': 910})
        self.assertEqual(o[3], {'x': 0, 'y': 960, 'w': 1600, 'h': 40})

    def test_a_layout_is_used_only_for_parts_it_knows(self):
        o = node('''const L = {a: {parts: {x: 1, y: 1, z: 1}}, b: {parts: {x: 1, y: 1}}};
            console.log(JSON.stringify([M.pick(L, ["x", "y"]), M.pick(L, ["x", "z"]), M.pick(L, ["x", "q"]), M.pick({}, ["x"])]))''')
        self.assertEqual(o, ['b', 'a', None, None])


class EveryWebApp(unittest.TestCase):
    def test_every_app_gets_it_from_the_shared_file(self):
        a = (HOSTS / 'hearth-apptheme/apptheme.rs').read_text()
        self.assertIn('mod editlayout;', a)
        self.assertIn('editlayout::script()', a)
        for c in sorted(HOSTS.glob('*/tauri.conf.json')):
            if c.parent.name == 'hearth-rs':
                continue    # Hearth's older Game Mode: not an app with a window
            src = '\n'.join(p.read_text() for p in (c.parent / 'src').rglob('*.rs'))
            self.assertIn('hearth-apptheme/apptheme.rs', src, c.parent.name)
            self.assertRegex(src, r'apptheme::plugin\(\)|apptheme::edit_plugin\(\)', c.parent.name)
        self.assertIn("coreCall('edit_script'", (HOSTS / 'hearth-theater/electron/main.js').read_text())

    def test_what_is_kept_is_safe(self):
        r = (HOSTS / 'hearth-apptheme/editlayout.rs').read_text()
        for x in ('appfile::update(', 'fn ok_layout'):
            self.assertIn(x, r)


    def test_pages_laid_over_the_app_and_small_windows(self):
        """Dec 22: Office's start page ran under the panel, Maps and Emoji never opened the editor."""
        o = (HOSTS / 'hearth-office/ui/index.html').read_text()
        self.assertIn('<section id="start" data-part="Start page" hidden>', o)
        self.assertLess(o.index('<section id="start"'), o.index('<div id="layer">'))
        self.assertIn('</section>\n</div>', o, 'the start page is inside the app')
        self.assertIn('<body data-small>', (HOSTS / 'hearth-emoji/ui/index.html').read_text())
        m = (HOSTS / 'hearth-maps/ui/index.html').read_text()
        for x in ('data-part="Search"', 'data-part="Map buttons" data-pen'):
            self.assertIn(x, m)


def browser():
    try:
        from playwright.sync_api import sync_playwright
        import web_edit_probe as probe
        p = sync_playwright().start()
        try:
            return p, probe.launch(p), probe
        except Exception:
            p.stop()
    except Exception:
        pass
    return None


class InAWindow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        got = browser()
        if not got:
            raise unittest.SkipTest('no browser here')
        cls.p, cls.b, cls.t = got

    @classmethod
    def tearDownClass(cls):
        cls.b.close()
        cls.p.stop()

    def test_a_bar_is_never_squashed_and_bigger_says_when_it_cant(self):
        t = self.t
        pg = t.page(self.b, 'hearth-player/ui/index.html')
        was = t.boxes(pg)
        pg.keyboard.press('Control+Shift+L')
        pg.wait_for_timeout(150)
        self.assertEqual([p['name'] for p in pg.evaluate('window.__hearthEdit.state().parts')][1], 'Video')
        s = t.bx(pg, 'p-video')
        pg.mouse.click(s[0] + s[2] / 2, s[1] + s[3] / 2)
        pg.wait_for_timeout(100)
        dis = 'return Array.from(r.querySelectorAll("button")).filter(b => b.textContent === "%s").map(b => b.disabled)[0]'
        self.assertTrue(t.ed(pg, dis % 'Bigger'), 'between two bars there is no more room')
        self.assertFalse(t.ed(pg, dis % 'Smaller'))
        t.drag(pg, s[0] + s[2] / 2, s[1] + s[3], s[0] + s[2] / 2, s[1] + s[3] + 60)
        self.assertAlmostEqual(t.bx(pg, 'p-video')[3], s[3], delta=3, msg='the controls keep their height')
        self.assertTrue(was)

    def test_an_app_that_draws_itself_again_keeps_its_layout(self):
        t = self.t
        pg = t.page(self.b, 'hearth-calculator/ui/index.html')
        pg.keyboard.press('Control+Shift+L')
        pg.wait_for_timeout(120)
        s = t.bx(pg, '#side')
        pg.mouse.click(s[0] + s[2] / 2, s[1] + s[3] / 2)
        pg.keyboard.press('Delete')
        new = '(() => { const s = document.getElementById("display"), n = s.cloneNode(true); n.removeAttribute("data-he"); s.replaceWith(n); })()'
        pg.evaluate(new)
        pg.wait_for_timeout(60)
        self.assertIsNone(t.bx(pg, '#side'))
        t.press(pg, 'Done')
        w = t.boxes(pg)['#display'][2]
        pg.evaluate(new)
        self.assertEqual(pg.evaluate('new Promise(r => queueMicrotask(() => r(Math.round(document.getElementById("display").getBoundingClientRect().width))))'), w, 'before it is painted')
        self.assertEqual(pg.errors, [])
        a = (HOSTS / 'hearth-trivet/ui/app.js').read_text()
        self.assertIn('window.__hearthEdit.editing()', a, "Trivet's chats step aside while its layout is edited")

    def test_size_move_take_away_undo_and_done(self):
        t = self.t
        pg = t.page(self.b, 'hearth-calculator/ui/index.html')
        was = t.boxes(pg)
        self.assertEqual(pg.evaluate('document.getElementById("hearth-edit-css") ? document.getElementById("hearth-edit-css").textContent : ""'), '', 'untouched: not a line of CSS')
        pg.keyboard.press('Control+Shift+L')
        pg.wait_for_timeout(120)
        self.assertTrue(pg.evaluate('window.__hearthEdit.state().editing'))
        s = t.bx(pg, '#side')
        pg.mouse.click(s[0] + s[2] / 2, s[1] + s[3] / 2)
        t.drag(pg, s[0], s[1] + s[3] / 2, s[0] - 80, s[1] + s[3] / 2)
        n = t.bx(pg, '#side')
        self.assertAlmostEqual(n[2], s[2] + 80, delta=6)
        self.assertAlmostEqual(n[0] + n[2], s[0] + s[2], delta=1, msg='its other side stays')
        d = t.bx(pg, '#display')
        self.assertAlmostEqual(d[0] + d[2], n[0], delta=1, msg='the display made room')
        t.drag(pg, n[0] + n[2] / 2, n[1] + n[3] / 2, d[0] + 6, t.bx(pg, '#pad')[1] + 150)
        m = t.bx(pg, '#side')
        self.assertLess(m[0], n[0] - 200, 'docked on the left of the keypad')
        t.press(pg, 'Undo')
        self.assertAlmostEqual(t.bx(pg, '#side')[0], n[0], delta=1)
        pg.keyboard.press('Delete')
        self.assertIsNone(t.bx(pg, '#side'))
        self.assertGreater(t.bx(pg, '#display')[2], d[2] + 100, 'what is left fills its place')
        t.press(pg, 'Put back')
        self.assertIsNotNone(t.bx(pg, '#side'))
        pg.keyboard.press('Delete')
        t.press(pg, 'Done')
        kept = pg.evaluate('window.__kept')
        self.assertEqual(kept['page'], 'index')
        self.assertTrue(kept['layout']['parts']['#side']['off'])
        after = t.boxes(pg)
        self.assertGreater(after['#display'][2], was['#display'][2] + 200)
        self.assertEqual(pg.errors, [])
        # the app opened again, in a bigger window, has it; Cancel afterwards changes nothing
        again = t.page(self.b, 'hearth-calculator/ui/index.html', kept={'pages': {'index': {kept['key']: kept['layout']}}}, size=(1500, 900))
        b = t.boxes(again)
        self.assertGreater(b['#display'][2], 1400)
        self.assertEqual(b['#hints'][3], after['#hints'][3], 'the bar is as tall as it was')
        self.assertEqual(again.evaluate('getComputedStyle(document.getElementById("side")).display'), 'none')
        small = t.page(self.b, 'hearth-calculator/ui/index.html', kept={'pages': {'index': {kept['key']: kept['layout']}}}, size=(420, 640))
        self.assertIsNone(small.evaluate('window.__hearthEdit.state().using'), "a small window has the app's own small layout")

    def test_cancel_and_original_leave_the_app_as_it_was(self):
        t = self.t
        pg = t.page(self.b, 'hearth-paint/ui/index.html')
        was = t.boxes(pg)
        pg.evaluate('window.__hearthEdit.open()')
        b = t.bx(pg, '#props')
        t.drag(pg, b[0], b[1] + b[3] / 2, b[0] - 60, b[1] + b[3] / 2)
        pg.keyboard.press('Escape')
        pg.wait_for_timeout(120)
        self.assertIsNone(pg.evaluate('window.__kept'))
        self.assertEqual(t.boxes(pg), was)

    def test_opening_it_moves_nothing_by_itself(self):
        t = self.t
        for app in ('hearth-calculator/ui/index.html', 'hearth-paint/ui/index.html', 'hearth-text/ui/index.html', 'hearth-time/ui/calendar.html', 'hearth-office/ui/index.html'):
            pg = t.page(self.b, app)
            was = t.boxes(pg)
            pg.evaluate('window.__hearthEdit.open()')
            k = pg.evaluate('(() => { const m = /scale\\(([\\d.]+)\\)/.exec(document.getElementById("hearth-edit-css").textContent); return +m[1]; })()')
            now = t.boxes(pg)
            x0, y0 = min(v[0] for v in now.values()), min(v[1] for v in now.values())
            for i, w in was.items():
                n = now[i]
                for a, c in ((n[2] / k, w[2]), (n[3] / k, w[3]), ((n[0] - x0) / k, w[0] - min(v[0] for v in was.values()))):
                    self.assertAlmostEqual(a, c, delta=4, msg=f'{app} {i}')

    def test_describe_it_is_one_undo(self):
        t = self.t
        pg = t.page(self.b, 'hearth-paint/ui/index.html')
        pg.evaluate('window.__hearthEdit.open()')
        before = pg.evaluate('JSON.stringify(window.__hearthEdit.state().lay)')
        t.ed(pg, 'r.querySelector("input").value = "bigger tools"; [...r.querySelectorAll("button")].find(x => x.textContent === "Make it").click();')
        pg.wait_for_timeout(150)
        self.assertIn('bigger', pg.evaluate('window.__hearthEdit.state().note'))
        self.assertNotEqual(pg.evaluate('JSON.stringify(window.__hearthEdit.state().lay)'), before)
        t.press(pg, 'Undo')
        self.assertEqual(pg.evaluate('JSON.stringify(window.__hearthEdit.state().lay)'), before)

    def test_every_page_has_parts_and_a_way_in(self):
        t = self.t
        skip = {'hearth-time/ui/ring.html': 'the ringing alarm, a small window', 'hearth-trivet/ui/index.html': 'its page is drawn once it reaches its server', 'hearth-theater/ui/index.html': 'the Electron window has its own', 'hearth-theater/ui/hud.html': 'the small panel over a video'}
        pages = [f for f in sorted(HOSTS.glob('*/ui/*.html')) if str(f.relative_to(HOSTS)) not in skip]
        self.assertGreater(len(pages), 28)
        for f in pages:
            with self.subTest(app=str(f.relative_to(HOSTS))):
                pg = t.page(self.b, str(f.relative_to(HOSTS)))
                self.assertGreaterEqual(len(pg.evaluate('window.__hearthEdit.state().parts')), 2)
                self.assertTrue(pg.evaluate('(() => { const b = document.getElementById("hearth-edit-pen"); if (!b) return false; const r = b.getBoundingClientRect(); return r.width > 20 && r.right <= innerWidth && r.bottom <= innerHeight; })()'))
                pg.close()


if __name__ == '__main__':
    unittest.main()
