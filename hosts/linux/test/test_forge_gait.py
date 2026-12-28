"""Hearth Forge's moves for any body (helper/forge_gait.py; checklist docs/mockups/checklists/forge-rig-animate.md): made-up
skeletons from 0 to 10 legs, a person standing up, a bird and a many-armed thing are read for what they are, and the
moves made for them keep every foot on the floor while it's down, lift it while it swings, and keep bone lengths."""
import importlib.machinery
import importlib.util
import json
import math
import os
import pathlib
import shutil
import struct
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
GAIT = ROOT / 'hosts/hearth-ui/apps/forge/helper/forge_gait.py'


def load():
    loader = importlib.machinery.SourceFileLoader('forge_gait', str(GAIT))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


G = load()


def creature(legs=0, upright=False, wings=False, arms=0, tail=False, length=2.0, height=0.6):
    """A rigged .glb's JSON (no mesh: the skin's joints are all the moves need). Nodes in parent-relative positions;
    the body faces +Z, its head end a little higher; legs in pairs from the back to the front, feet on the floor (y=0)."""
    nodes, joints = [], []

    def node(name, t, parent=None):
        nodes.append({'name': name, 'translation': list(t)})
        i = len(nodes) - 1
        joints.append(i)
        if parent is not None:
            nodes[parent].setdefault('children', []).append(i)
        return i

    world = {}

    def at(i, p, parent):
        world[i] = p
        if parent is not None:
            q = world[parent]
            nodes[i]['translation'] = [p[0] - q[0], p[1] - q[1], p[2] - q[2]]

    def j(name, p, parent=None):
        i = node(name, (0, 0, 0), parent)
        at(i, p, parent)
        return i

    if upright:
        hips = j('hips', (0, 1.0, 0))
        sp = j('spine', (0, 1.3, 0), hips)
        chest = j('chest', (0, 1.5, 0), sp)
        neck = j('neck', (0, 1.65, 0), chest)
        j('head', (0, 1.8, 0.02), neck)
        for side in (1, -1):
            th = j('thigh.%s' % 'LR'[side < 0], (0.12 * side, 0.95, 0), hips)
            kn = j('shin.%s' % 'LR'[side < 0], (0.12 * side, 0.5, 0.04), th)
            j('foot.%s' % 'LR'[side < 0], (0.12 * side, 0.05, 0), kn)
            sh = j('shoulder.%s' % 'LR'[side < 0], (0.2 * side, 1.5, 0), chest)
            el = j('elbow.%s' % 'LR'[side < 0], (0.42 * side, 1.25, 0), sh)
            j('hand.%s' % 'LR'[side < 0], (0.5 * side, 1.0, 0), el)
    else:
        n = max(4, legs // 2 + 3)
        prev = None
        spine = []
        z0 = -length / 2
        for k in range(n):
            z = z0 + length * k / (n - 1)
            prev = j('spine.%d' % k, (0, height + 0.08 * k / (n - 1), z), prev)
            spine.append(prev)
        if tail:
            t1 = j('tail.0', (0, height - 0.05, z0 - 0.4), spine[0])
            j('tail.1', (0, height - 0.1, z0 - 0.8), t1)
        pairs = legs // 2
        for p in range(pairs):
            s = spine[1 + round(p * (n - 3) / max(1, pairs - 1))] if pairs > 1 else spine[n // 2]
            sp = world[s]
            for side in (1, -1):
                hip = j('leg%d.%s.hip' % (p, 'LR'[side < 0]), (0.15 * side, sp[1], sp[2]), s)
                knee = j('leg%d.%s.knee' % (p, 'LR'[side < 0]), (0.45 * side, sp[1] + 0.25, sp[2]), hip)
                j('leg%d.%s.foot' % (p, 'LR'[side < 0]), (0.7 * side, 0.0, sp[2]), knee)
        if wings:
            mid = spine[n // 2]
            mp = world[mid]
            for side in (1, -1):
                w0 = j('wing.%s' % 'LR'[side < 0], (0.2 * side, mp[1] + 0.1, mp[2]), mid)
                w1 = j('wing.%s.1' % 'LR'[side < 0], (1.0 * side, mp[1] + 0.4, mp[2]), w0)
                j('wing.%s.2' % 'LR'[side < 0], (1.8 * side, mp[1] + 0.6, mp[2]), w1)
        for a in range(arms):
            ang = 2 * math.pi * a / arms
            mid = spine[n // 2]
            mp = world[mid]
            a0 = j('arm%d' % a, (mp[0] + 0.2 * math.cos(ang), mp[1] + 0.2 * math.sin(ang), mp[2]), mid)
            a1 = j('arm%d.1' % a, (mp[0] + 0.6 * math.cos(ang), mp[1] + 0.6 * math.sin(ang) - 0.05, mp[2]), a0)
            j('arm%d.2' % a, (mp[0] + 1.0 * math.cos(ang), mp[1] + 1.0 * math.sin(ang) - 0.1, mp[2]), a1)
    return {'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': [0]}], 'nodes': nodes, 'skins': [{'joints': joints}]}


def write(tmp, js, name='in.glb'):
    p = os.path.join(tmp, name)
    G.glb_write(p, js, bytearray())
    return p


def frames(js, bn, anim):
    """World positions of every joint for each frame of one animation (forward kinematics from its tracks)."""
    acc = js['accessors']
    views = js['bufferViews']

    def read(i):
        a = acc[i]
        v = views[a['bufferView']]
        n = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[a['type']]
        vals = struct.unpack_from('<%df' % (a['count'] * n), bn, v.get('byteOffset', 0))
        return [vals[k * n:(k + 1) * n] for k in range(a['count'])]
    rot, tr = {}, {}
    times = None
    for ch in anim['channels']:
        s = anim['samplers'][ch['sampler']]
        times = read(s['input'])
        (rot if ch['target']['path'] == 'rotation' else tr)[ch['target']['node']] = read(s['output'])
    nodes = js['nodes']
    out = []
    for f in range(len(times)):
        wp, wr = {}, {}

        def walk(i, pp, pr):
            t = tr[i][f] if i in tr else nodes[i]['translation']
            r = rot[i][f] if i in rot else (0, 0, 0, 1)
            wp[i] = G.add(pp, G.qrot(pr, tuple(t)))
            wr[i] = G.qmul(pr, tuple(r))
            for c in nodes[i].get('children') or []:
                walk(c, wp[i], wr[i])
        walk(0, (0, 0, 0), (0, 0, 0, 1))
        out.append(wp)
    return out


class Bodies(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='forge-gait-')
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def read(self, js):
        sk = G.Skeleton(js)
        return G.describe(sk, G.body(sk))

    def test_legs_from_two_to_ten(self):
        for n in (4, 6, 8, 10):
            d = self.read(creature(legs=n))
            self.assertEqual((d['legs'], d['legsLeft'], d['legsRight']), (n, n // 2, n // 2), n)
            self.assertTrue(d['mirrored'])
            self.assertTrue(d['head'], n)
            self.assertIn('on %d legs' % n, d['says'])
        self.assertEqual(self.read(creature(legs=4))['gait'], 'trot')
        self.assertEqual(self.read(creature(legs=6))['gait'], 'tripod')
        self.assertEqual(self.read(creature(legs=10))['gait'], 'wave')

    def test_a_person_standing_up(self):
        d = self.read(creature(upright=True))
        self.assertTrue(d['upright'])
        self.assertEqual((d['legs'], d['arms']), (2, 2))
        self.assertEqual(d['gait'], 'steps')
        self.assertIn('Walk', d['moves'])

    def test_no_legs_slithers(self):
        d = self.read(creature(legs=0, tail=True))
        self.assertEqual(d['legs'], 0)
        self.assertEqual(d['gait'], 'slither')
        self.assertIn('Slither', d['moves'])

    def test_wings_and_arms(self):
        d = self.read(creature(legs=2, wings=True))
        self.assertEqual(d['wings'], 2)
        d = self.read(creature(legs=0, arms=6))
        self.assertEqual(d['arms'] + d['legs'] + d['wings'], 6, 'all six found (which ones reach the floor: "Tell it" can say)')
        d = self.read(creature(legs=0, arms=2))
        self.assertEqual(d['arms'], 2)
        self.assertIn('Reach', d['moves'])

    def test_a_tail_is_found(self):
        self.assertTrue(self.read(creature(legs=4, tail=True))['tail'])
        self.assertFalse(self.read(creature(legs=4))['tail'])

    def test_toes_and_fingers_dont_hide_a_limb(self):
        """A dragon whose feet each fork into toes was said to have no legs (Dec 23, 2026)."""
        js = creature(legs=4, tail=True)
        nodes, sk = js['nodes'], G.Skeleton(creature(legs=4, tail=True))
        for i in [i for i, n in enumerate(nodes) if n['name'].endswith('.foot')]:
            for k, (x, z) in enumerate(((0.05, 0.08), (-0.05, 0.08), (0.0, -0.05))):
                nodes.append({'name': '%s.toe%d' % (nodes[i]['name'], k), 'translation': [x, -0.02 * (k + 1), z]})
                nodes[i].setdefault('children', []).append(len(nodes) - 1)
                js['skins'][0]['joints'].append(len(nodes) - 1)
        d, was = self.read(js), G.describe(sk, G.body(sk))
        self.assertEqual((d['legs'], d['legsLeft'], d['tail'], d['gait']), (4, 2, True, was['gait']))
        self.assertTrue(all(sk2 >= 3 for sk2 in d['jointsPerLeg']), 'each leg goes on to its lowest toe: %s' % d['jointsPerLeg'])

    def test_a_picture_says_which_way_it_faces(self):
        """A wolf whose raised tail was higher than its head walked backwards (Dec 23, 2026)."""
        sk = G.Skeleton(creature(legs=4, tail=True))
        was = G.body(sk)['forward']
        for front in (was, G.mul(was, -1.0)):
            bd = G.body(sk, {'front': list(front)})
            self.assertGreater(G.dot(bd['forward'], front), 0.99)
            self.assertEqual(len(bd['legs']), 4)
            self.assertLess(G.dot(G.body(sk, {'front': list(front), 'turned': True})['forward'], front), -0.99, 'told it faces the other way')
        side = (was[2], 0.0, -was[0])
        self.assertGreater(G.dot(G.body(sk, {'front': list(side)})['forward'], was), 0.99, 'drawn from the side: its shape decides')

    def test_no_skeleton_says_so(self):
        with self.assertRaises(G.Fail):
            G.Skeleton({'nodes': [], 'skins': []})


class Moves(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='forge-gait-')
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def run_moves(self, js, moves, **opts):
        src = write(self.tmp, js)
        dst = os.path.join(self.tmp, 'out.glb')
        r = G.animate(src, dst, moves, **opts)
        out, bn = G.glb_read(dst)
        return r, out, bn

    def feet(self, js):
        sk = G.Skeleton(js)
        return [l['chain'][-1] for l in G.body(sk)['legs']], sk

    def test_named_moves_are_written(self):
        r, out, _ = self.run_moves(creature(legs=10), ['idle', 'walk', 'run', 'turn-left', 'turn-right'])
        self.assertEqual([a['name'] for a in out['animations']], ['Idle', 'Walk', 'Run', 'Turn left', 'Turn right'])
        walk = [m for m in r['moves'] if m['name'] == 'Walk'][0]
        self.assertEqual(walk['gait'], 'wave')
        self.assertGreater(walk['speed'], 0)
        self.assertTrue(all(a['extras']['hearthForge']['loop'] for a in out['animations']))

    def test_again_replaces_a_move_of_the_same_name(self):
        src = write(self.tmp, creature(legs=4))
        G.animate(src, src, ['walk'])
        G.animate(src, src, ['walk', 'idle'])
        out, _ = G.glb_read(src)
        self.assertEqual(sorted(a['name'] for a in out['animations']), ['Idle', 'Walk'])

    def check_walk(self, n, gait='auto'):
        js = creature(legs=n)
        r, out, bn = self.run_moves(js, ['walk'], gait=gait)
        feet, sk = self.feet(js)
        fr = frames(out, bn, out['animations'][0])
        floor = min(sk.wp[j][1] for j in sk.joints)
        lifted = {f: [] for f in feet}
        for wp in fr:
            for f in feet:
                lifted[f].append(wp[f][1] - floor)
        for f in feet:
            self.assertGreater(max(lifted[f]), 0.01, 'every foot lifts while it swings (%d legs)' % n)
            down = sum(1 for h in lifted[f] if h < 0.01)
            self.assertGreater(down / len(lifted[f]), 0.4, 'and is on the floor most of the step (%d legs)' % n)
        # never too many feet up at once: the body stays held up
        for k in range(len(fr)):
            up = sum(1 for f in feet if lifted[f][k] >= 0.01)
            self.assertLessEqual(up, max(1, n // 2 + 1), 'frame %d of %d legs' % (k, n))
        # bones keep their lengths
        for wp in fr[::5]:
            for j in sk.joints:
                p = sk.parent.get(j)
                if p in sk.children:
                    self.assertAlmostEqual(G.length(G.sub(wp[j], wp[p])), G.length(G.sub(sk.wp[j], sk.wp[p])), places=3)
        return r

    def test_walks_on_any_number_of_legs(self):
        for n in (2, 4, 6, 8, 10):
            self.check_walk(n)

    def test_paws_stay_flat(self):
        """Paws flopped to any angle as they reached (a wolf, Dec 23, 2026): on the floor a foot keeps its own angle."""
        js = creature(legs=4)
        nodes = js['nodes']
        toes = {}
        for i in [i for i, n in enumerate(nodes) if n['name'].endswith('.foot')]:
            nodes.append({'name': nodes[i]['name'] + '.toe', 'translation': [0.0, 0.0, 0.12]})
            nodes[i].setdefault('children', []).append(len(nodes) - 1)
            js['skins'][0]['joints'].append(len(nodes) - 1)
            toes[i] = len(nodes) - 1
        _, out, bn = self.run_moves(js, ['walk'])
        fr = frames(out, bn, out['animations'][0])
        for a, t in toes.items():
            flat = [f for f in fr if f[t][1] < 0.005 and abs(f[a][1] - f[t][1]) < 0.01]
            self.assertGreater(len(flat), len(fr) * 0.4, 'flat while it carries the body')
            for f in fr:
                self.assertGreater(G.sub(f[t], f[a])[2], 0.06, 'its toes always ahead of its ankle')

    def test_each_gait(self):
        for g in ('tripod', 'wave', 'ripple'):
            self.assertEqual(self.check_walk(6, g)['moves'][0]['gait'], g)

    def test_a_person_walks_and_swings_its_arms(self):
        js = creature(upright=True)
        r, out, bn = self.run_moves(js, ['walk'])
        fr = frames(out, bn, out['animations'][0])
        names = {n['name']: i for i, n in enumerate(js['nodes'])}
        hand = [wp[names['hand.L']][2] for wp in fr]
        self.assertGreater(max(hand) - min(hand), 0.05, 'the arm swings')
        foot = [wp[names['foot.L']][1] for wp in fr]
        self.assertGreater(max(foot) - min(foot), 0.02, 'the foot lifts')

    def test_no_legs_slither_moves_the_spine(self):
        js = creature(legs=0, tail=True)
        r, out, bn = self.run_moves(js, ['walk'])
        self.assertEqual(out['animations'][0]['name'], 'Slither')
        fr = frames(out, bn, out['animations'][0])
        names = {n['name']: i for i, n in enumerate(js['nodes'])}
        xs = [wp[names['spine.3']][0] for wp in fr]
        self.assertGreater(max(xs) - min(xs), 0.05, 'the body waves side to side')

    def test_wings_flap(self):
        js = creature(legs=2, wings=True)
        r, out, bn = self.run_moves(js, ['fly'])
        fr = frames(out, bn, out['animations'][0])
        names = {n['name']: i for i, n in enumerate(js['nodes'])}
        ys = [wp[names['wing.L.2']][1] for wp in fr]
        self.assertGreater(max(ys) - min(ys), 0.2)

    def test_the_command_line(self):
        import subprocess
        import sys
        src = write(self.tmp, creature(legs=8))
        out = subprocess.run([sys.executable, str(GAIT), 'body', src], capture_output=True, text=True, timeout=60)
        self.assertEqual(json.loads(out.stdout)['legs'], 8)
        dst = os.path.join(self.tmp, 'o.glb')
        out = subprocess.run([sys.executable, str(GAIT), 'animate', src, dst, '--moves', 'idle,walk', '--stride', 'long', '--feel', 'creepy'],
                             capture_output=True, text=True, timeout=120)
        self.assertEqual([m['name'] for m in json.loads(out.stdout)['moves']], ['Idle', 'Walk'])


if __name__ == '__main__':
    unittest.main()
