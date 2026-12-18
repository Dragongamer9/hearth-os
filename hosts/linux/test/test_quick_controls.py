#!/usr/bin/env python3
"""Quick settings (the Mantel overhaul, desk-06 and hand-4; checklist docs/mockups/checklists/mantel-overhaul.md):
quick.js's controls, sizes, Hearth's set, a room's own set kept as blocks on the "quick" surface (blocks.js), the
gallery's groups, editing (add, take out, next size, order), the controller's rows; and QuickAccess.qml has every part
of the boards, reads states live, dims what can't work, and writes nothing until you change something."""
import json
import pathlib
import re
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
QA = (SHELL / 'QuickAccess.qml').read_text()

LOAD = r'''
const fs = require('fs');
function lib(p, names) { const src = fs.readFileSync(p, 'utf8').replace('.pragma library', ''); const o = {};
  new Function('exports', src + '; for (const k of ' + JSON.stringify(names) + ') exports[k] = eval(k);')(o); return o; }
const Q = lib(process.argv[1], ["CONTROLS","GROUPS","DEFAULT","SHAPES","info","place","toBlocks","fromBlocks","defaults","pick","add","remove","resize","move","gallery","rows","nextShape","shapeOf","fromTime","hm"]);
const B = lib(process.argv[2], ["parse","surface","record","normalize","blockKey","surfaceKey"]);
const out = {};
'''


def node(body):
    r = subprocess.run(['node', '-e', LOAD + body + '\nconsole.log(JSON.stringify(out));', str(SHELL / 'quick.js'), str(SHELL / 'blocks.js')],
                       capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


@unittest.skipUnless(shutil.which('node'), 'needs node')
class Controls(unittest.TestCase):
    def test_board_controls_and_groups(self):
        o = node('out.ids = Q.CONTROLS.map(c => c.id); out.groups = Q.gallery("").map(g => [g.name, g.items.map(i => i.name)]);')
        groups = dict((g[0], g[1]) for g in o['groups'])
        self.assertEqual(list(groups), ['Connect', 'Sound and picture', 'Hearth', 'From your apps'])
        for name in ['Wi-Fi', 'Bluetooth', 'Hearth Link', 'Hotspot', 'VPN', 'Flight mode']:
            self.assertIn(name, groups['Connect'])
        for name in ['Volume', 'Microphone', 'Brightness', 'Night light', 'Screens', 'Dark']:
            self.assertIn(name, groups['Sound and picture'])
        for name in ['Rooms', 'Game Mode', 'Remote Play', 'Helper', 'Edit desktop', 'Performance']:
            self.assertIn(name, groups['Hearth'])
        for name in ['Music: play list', 'Home server', 'Printer camera', 'Timer']:
            self.assertIn(name, groups['From your apps'])

    def test_find_a_control(self):
        o = node('out.f = Q.gallery("blue"); out.none = Q.gallery("zzzz");')
        self.assertEqual([i['id'] for g in o['f'] for i in g['items']], ['bluetooth'])
        self.assertEqual(o['none'], [])

    def test_hearths_set_is_the_board(self):
        o = node('out.p = Q.place(Q.defaults());')
        p = {x['id']: x for x in o['p']}
        self.assertEqual((p['wifi']['shape'], p['wifi']['w'], p['bluetooth']['x']), ('pill', 2, 2), 'Wi-Fi and Bluetooth: wide pills side by side')
        self.assertEqual([p[i]['y'] for i in ('link', 'quiet', 'night', 'gamemode')], [1, 1, 1, 1], 'four round ones in a row')
        self.assertEqual([p[i]['y'] for i in ('mouse', 'keyboard', 'capture', 'dark')], [2, 2, 2, 2])
        self.assertEqual((p['volume']['w'], p['brightness']['w'], p['media']['shape']), (4, 4, 'big'))
        self.assertEqual((p['tdp']['y'], p['fan']['y']), (p['tdp']['y'], p['tdp']['y']), 'power and fan side by side (hand-4)')

    def test_never_overlap(self):
        o = node('const l = Q.CONTROLS.map(c => ({ id: c.id, shape: c.shapes[c.shapes.length - 1] })); out.p = Q.place(l);')
        cells = set()
        for x in o['p']:
            for i in range(x['x'], x['x'] + x['w']):
                for j in range(x['y'], x['y'] + x['h']):
                    self.assertNotIn((i, j), cells)
                    self.assertLess(i, 4)
                    cells.add((i, j))

    def test_editing(self):
        o = node('let l = Q.defaults(); out.add = Q.add(l, "vpn").map(x => x.id).slice(-1); out.dup = Q.add(l, "wifi").length === l.length;'
                 'out.rm = Q.remove(l, "wifi").some(x => x.id === "wifi"); out.size = Q.resize(l, "wifi").find(x => x.id === "wifi").shape;'
                 'out.sizeBack = Q.resize(Q.resize(l, "wifi"), "wifi").find(x => x.id === "wifi").shape;'
                 'out.mv = Q.move(l, "dark", 0)[0].id; out.bad = Q.add(l, "nope").length === l.length; out.untouched = l.length === Q.defaults().length;')
        self.assertEqual(o['add'], ['vpn'])
        self.assertTrue(o['dup'] and o['bad'] and o['untouched'])
        self.assertFalse(o['rm'])
        self.assertEqual((o['size'], o['sizeBack'], o['mv']), ('round', 'pill', 'dark'))

    def test_a_rooms_set_is_blocks(self):
        o = node('const l = Q.add(Q.remove(Q.defaults(), "capture"), "timer"); const bl = Q.toBlocks(l);'
                 'const file = {}; for (const b of bl) file[B.blockKey("couch", "quick", b.id)] = B.record(b); file[B.surfaceKey("couch", "quick")] = { own: true };'
                 'const p = B.parse(JSON.parse(JSON.stringify(file))); const s = B.surface(p, "couch", "quick"); out.own = s.own; out.kinds = s.blocks.map(b => b.kind);'
                 'out.back = Q.fromBlocks(s.blocks); out.same = JSON.stringify(out.back) === JSON.stringify(l);'
                 'const e = B.surface(p, "*", "quick"); out.couch = Q.pick(s.blocks, s.own === true, e.blocks, e.own === true).from;'
                 'const d = B.surface(p, "default", "quick"); out.desk = Q.pick(d.blocks, d.own === true, e.blocks, e.own === true);'
                 'out.every = Q.pick([], false, s.blocks, true).from;')
        self.assertTrue(o['own'])
        self.assertEqual(set(o['kinds']), {'control'}, 'one block kind for every control')
        self.assertTrue(o['same'], 'the set comes back as it was kept, in order, with its sizes')
        self.assertEqual(o['couch'], 'room')
        self.assertEqual(o['desk']['from'], 'hearth', 'a room without its own set shows Hearth\'s, nothing written')
        self.assertEqual(len(o['desk']['list']), 15)
        self.assertEqual(o['every'], 'every')

    def test_handhelds_set_is_hand4(self):
        o = node('out.p = Q.place(Q.defaults(true)); out.pick = Q.pick([], false, [], false, true).list.length;')
        p = {x['id']: x for x in o['p']}
        self.assertEqual([p[i]['shape'] for i in ('wifi', 'bluetooth', 'link', 'quiet', 'night', 'mouse', 'keyboard', 'capture')], ['round'] * 8)
        self.assertEqual([p[i]['y'] for i in ('wifi', 'bluetooth', 'link', 'quiet')], [0] * 4)
        self.assertNotIn('gamemode', p, 'Game Mode is the sheet\'s own button along the bottom')
        self.assertEqual(o['pick'], 13)

    def test_controller_rows(self):
        o = node('out.r = Q.rows(Q.place(Q.defaults()));')
        self.assertEqual(o['r'][0], ['wifi', 'bluetooth'])
        self.assertEqual(o['r'][1], ['link', 'quiet', 'night', 'gamemode'])
        self.assertIn(['volume'], o['r'])

    def test_words(self):
        o = node('out.a = Q.fromTime("21:00"); out.b = Q.fromTime("06:30"); out.c = Q.hm(15000);')
        self.assertEqual((o['a'], o['b'], o['c']), ('from 9 PM', 'from 6:30 AM', '4 h 10 min'))


class Panel(unittest.TestCase):
    def test_the_board_parts_are_there(self):
        for part in ['label: root.editing ? "Done" : "Edit"', '"All settings"', '"Add a control"', '"Find a control"', '"This room only"', '"Every room"',
                     '"Put back Hearth\'s set"', '" ▾"', '"Game Mode"', 'Pipewire.preferredDefaultAudioSink', 'GlassMorph', 'FireboxBlur.qml', 'GelPress']:
            self.assertIn(part, QA, part)

    def test_every_control_does_something(self):
        # every control in quick.js has a state and an action (red flag 17)
        js = (SHELL / 'quick.js').read_text()
        ids = re.findall(r'\{ id: "([a-z]+)", name: "[^"]+", icon:', js[js.index('var CONTROLS'):js.index('var DEFAULT')])
        self.assertGreater(len(ids), 25)
        state = QA[QA.index('function stateOf'):QA.index('function list(')]
        act = QA[QA.index('function activate'):QA.index('function header')]
        for i in ids:
            self.assertIn('case "%s"' % i, state, i)
            self.assertRegex(act, r'case "%s"|"%s"' % (i, i), i)

    def test_states_read_live_and_dimmed_with_why(self):
        for p in ['nmcli -t radio all', 'bluetoothctl', 'hearth-link-settings', 'hearth-power', 'hearth-hhd', 'brightnessctl']:
            self.assertIn(p, QA)
        self.assertIn('if (s.why) { SettingsNav.toast(s.why); return; }', QA, 'one that can\'t work says why instead of doing nothing')
        self.assertIn('opacity: rs.can || root.editing ? 1 : 0.5', QA)

    def test_nothing_written_until_changed(self):
        fin = QA[QA.index('function finishEdit'):QA.index('function putBackHearth')]
        self.assertIn('if (!past.length && !putBack) return;', fin)
        self.assertIn('BlockStore.keep', fin)
        self.assertNotIn('Settings.quickHidden =', QA)

    def test_handheld_parts_only_where_the_device_has_them(self):
        self.assertIn('!Q.info(it.id).device || has(it.id)', QA)
        self.assertIn('"tdp", String(v)', QA)


if __name__ == '__main__':
    unittest.main()
