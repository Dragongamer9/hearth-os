"""Hearth Forge's Rig it and Animate it (helper/forge_rig.py, hearth-forge.py's rig and move jobs; checklist
docs/mockups/checklists/forge-rig-animate.md): a rigger's skin put onto the model's own points whatever it did to its
copy, the choices (bones, skin, mirror, names, what you told it), edits with undo, moves for every kind of body with
the feet down where they should be, Puppeteer's rig.txt both ways, and the service's jobs with a pretend rigger."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import sys
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
HELPER = ROOT / 'hosts/hearth-ui/apps/forge/helper'
sys.path.insert(0, str(HELPER))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import forge_creatures as C  # noqa: E402
import forge_rig as R  # noqa: E402


def made(kind, says=''):
    d = tempfile.mkdtemp()
    sk = C.skeleton(kind)
    pts, tris, own = C.mesh(sk)
    open(os.path.join(d, 'model.glb'), 'wb').write(C.model_glb(pts, tris))
    open(os.path.join(d, 'rig-unirig.glb'), 'wb').write(C.rigger_glb(sk, pts, tris, own))
    json.dump({'title': C.TITLES[kind], 'at': 1}, open(os.path.join(d, 'ask.json'), 'w'))
    return d, sk, pts


def dist(a, b):
    return sum((a[i] - b[i]) ** 2 for i in range(3)) ** 0.5


class TwoWritersAtOnce(unittest.TestCase):
    def test_two_writers_of_one_file_never_trip_each_other(self):
        # A rig job finishing while a move is made: both write moves.json. They shared one temporary name, and the
        # second found it already moved into place (CI, Dec 5, 2026: FileNotFoundError in test_rig_job_then_its_moves).
        import threading
        d = tempfile.mkdtemp()
        try:
            p = os.path.join(d, 'moves.json')
            errors = []

            def write(n):
                try:
                    for i in range(150):
                        R.write_json(p, {'by': n, 'i': i, 'pad': 'x' * 2000})
                except Exception as e:  # noqa: BLE001
                    errors.append(repr(e))
            ts = [threading.Thread(target=write, args=(n,)) for n in range(4)]
            for t in ts:
                t.start()
            for t in ts:
                t.join()
            self.assertEqual(errors, [])
            with open(p, encoding='utf-8') as f:
                self.assertEqual(json.load(f)['i'], 149, 'whole, and the last one written')
            self.assertEqual([n for n in os.listdir(d) if n.endswith('.part')], [], 'no temporary file left behind')
        finally:
            shutil.rmtree(d, ignore_errors=True)


class OntoTheModel(unittest.TestCase):
    def test_every_body_is_put_back_in_place(self):
        for kind in C.KINDS:
            with self.subTest(kind=kind):
                d, sk, pts = made(kind)
                rig, verts, tris = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
                self.assertEqual(len(rig.vj), len(pts))
                # the joints back where the skeleton has them (the rigger moved and scaled its copy, and turned them)
                for k, (_, _, p) in enumerate(sk):
                    self.assertLess(dist(rig.pos[k], p), 1e-3, (kind, k))
                # each point weighted to the bones its tube is around
                own = C.mesh(sk)[2]
                for v in range(0, len(pts), 7):
                    a, b, t = own[v]
                    top = rig.vj[v][0]
                    self.assertIn(top, (a, b))
                    self.assertAlmostEqual(sum(rig.vw[v]), 1.0, places=4)

    def test_rigged_glb_is_the_model_at_rest(self):
        d, sk, pts = made('crawler')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        R.finish(d, rig, v, t, opts={}, rigger='UniRig', secs=38)
        names, par, pos, rest, vj, vw = R.read_skinned(os.path.join(d, 'rigged.glb'))
        self.assertEqual(len(rest), len(pts))
        for a, b in zip(rest[::11], pts[::11]):
            self.assertLess(dist(a, b), 1e-4)
        back = R.read_rigged(os.path.join(d, 'rigged.glb'))
        self.assertEqual(len(back.names), len(par))


class WhatItFound(unittest.TestCase):
    def test_board_one(self):
        d, _, _ = made('crawler')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        out = R.finish(d, rig, v, t, opts={}, rigger='UniRig', secs=38)
        self.assertEqual(out['says'], 'A long body on 10 legs, a head, no tail')
        self.assertEqual(out['detail'], '5 legs a side · 2 joints each · mirrored left and right')
        self.assertTrue(out['bonesWords'].startswith('40 bones · 10 legs × 3 + spine'))
        self.assertEqual((out['feetFound'], out['feetOnFloor'], out['weightedUpTo']), (10, 10, 4))
        self.assertEqual([l['name'] for l in out['legs']], ['Left %d' % i for i in range(1, 6)] + ['Right %d' % i for i in range(1, 6)])
        self.assertEqual(set(out['bonesFor']), {'fewer', 'usual', 'more'})
        pr = json.load(open(os.path.join(d, 'preview-rig.json')))
        self.assertEqual(len(pr['j']), 4 * pr['n'])

    def test_tell_it(self):
        self.assertEqual(R.hints_from_words('it has 12 legs and a tail'), {'legs': 12, 'tail': True})
        self.assertEqual(R.hints_from_words('six arms, no legs'), {'arms': 6, 'legs': 0})
        self.assertEqual(R.hints_from_words('no legs, two wings, no tail'), {'legs': 0, 'wings': 2, 'tail': False})
        d, _, _ = made('tendril')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        out = R.finish(d, rig, v, t, opts={'says': 'six arms, no legs'})
        self.assertEqual(out['body']['arms'], 6)
        self.assertEqual(out['body']['legs'], 0)

    def test_names(self):
        d, _, _ = made('agent')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        mx = [j['name'] for j in R.finish(d, rig, v, t, opts={'names': 'mixamo'})['joints']]
        for nm in ('mixamorig:Hips', 'mixamorig:LeftUpLeg', 'mixamorig:LeftLeg', 'mixamorig:LeftFoot', 'mixamorig:Head', 'mixamorig:RightForeArm'):
            self.assertIn(nm, mx)
        ue = [j['name'] for j in R.finish(d, opts={'names': 'unreal'})['joints']]
        for nm in ('pelvis', 'thigh_l', 'calf_r', 'head', 'upperarm_l'):
            self.assertIn(nm, ue)
        self.assertEqual(len(set(mx)), len(mx))

    def test_bones_skin_mirror(self):
        d, _, _ = made('crawler')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        usual = R.finish(d, rig, v, t, opts={})['bones']
        self.assertLess(R.finish(d, opts={'bones': 'fewer'})['bones'], usual)
        self.assertGreater(R.finish(d, opts={'bones': 'more'})['bones'], usual)
        self.assertIn('each side its own', R.finish(d, opts={'mirror': 'each'})['detail'])
        R.finish(d, opts={'skin': 'soft'})
        soft = R.read_rigged(os.path.join(d, 'rigged.glb'))
        R.finish(d, opts={'skin': 'stiff'})
        stiff = R.read_rigged(os.path.join(d, 'rigged.glb'))
        top = lambda r: sum(w[0] for w in r.vw) / len(r.vw)
        self.assertGreater(top(stiff), top(soft))


class Edits(unittest.TestCase):
    def test_move_add_paint_smooth_undo(self):
        d, _, _ = made('beetle')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        first = R.finish(d, rig, v, t, opts={})
        knee = next(i for i, j in enumerate(first['joints']) if j['part'] == 'knee')
        to = [x + 0.05 for x in first['joints'][knee]['p']]
        out = R.edit(d, {'op': 'move', 'joint': knee, 'to': to})
        self.assertLess(dist(out['joints'][knee]['p'], to), 1e-3)
        n = R.edit(d, {'op': 'add', 'parent': knee, 'at': to})['bones']
        self.assertEqual(n, first['bones'] + 1)
        R.edit(d, {'op': 'paint', 'joint': knee, 'at': to, 'radius': 0.2, 'amount': 0.5})
        R.edit(d, {'op': 'smooth', 'leg': 'Left 2'})
        for _ in range(3):
            R.edit(d, {'op': 'undo'})
        back = R.edit(d, {'op': 'undo'})
        self.assertEqual(back['bones'], first['bones'])
        self.assertLess(dist(back['joints'][knee]['p'], first['joints'][knee]['p']), 1e-6)


class Moves(unittest.TestCase):
    def test_every_body_moves(self):
        want = {'agent': 'mocap', 'crawler': 'gait', 'eel': 'gait', 'crow': 'gait'}
        for kind, k in want.items():
            with self.subTest(kind=kind):
                d, _, _ = made(kind)
                rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
                R.finish(d, rig, v, t, opts={})
                m = R.animate(d)
                walk = [x for x in m['moves'] if x['state'] == 'made']
                self.assertTrue(walk)
                self.assertEqual(walk[1 if kind != 'eel' else 0]['kind'] if kind == 'agent' else k, k)
                js = R.G.glb_read(os.path.join(d, 'animated.glb'))[0]
                self.assertEqual(sorted(a['name'] for a in js['animations']), sorted(x['name'] for x in walk))
                mj = json.load(open(os.path.join(d, 'moves.json')))
                for x in mj['moves']:
                    if x['state'] == 'made':
                        self.assertEqual(len(x['q'][0]), 4 * mj['joints'])
                        self.assertEqual(len(x['p'][0]), 3 * mj['joints'])

    def test_crawler_on_stairs_keeps_its_feet_down(self):
        d, _, _ = made('crawler')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        R.finish(d, rig, v, t, opts={})
        json.dump({'moves': [{'name': 'Walk', 'kind': 'auto'}], 'opts': {'gait': 'wave', 'speed': 0.9, 'floor': 'stairs', 'feel': 'creepy'}}, open(os.path.join(d, 'moves-ask.json'), 'w'))
        m = R.animate(d)
        w = m['moves'][0]
        self.assertEqual((w['gait'], w['floor']), ('wave', 'stairs'))
        self.assertAlmostEqual(w['speed'], 0.9, places=2)
        self.assertEqual(len(w['phases']), 10)
        # a wave gait: most feet down at once
        downs = [sum(f) for f in w['feet']]
        self.assertGreaterEqual(min(downs), 5)

    def test_words_moves_wait_for_their_film(self):
        d, _, _ = made('spider')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        R.finish(d, rig, v, t, opts={})
        json.dump({'moves': [{'name': 'Walk', 'kind': 'auto'}, {'name': 'Drop from the ceiling', 'kind': 'words', 'state': 'making', 'pct': 40}]}, open(os.path.join(d, 'moves-ask.json'), 'w'))
        m = R.animate(d)
        self.assertEqual([(x['name'], x['state']) for x in m['moves']], [('Walk', 'made'), ('Drop from the ceiling', 'making')])
        # its fit (as Puppeteer's comes back): every joint's world turn and the root's movement
        rr = R.read_rigged(os.path.join(d, 'rigged.glb'))
        fr = [[[0.0, 0.0, 0.0, 1.0] for _ in rr.names] for _ in range(6)]
        json.dump({'name': 'Drop from the ceiling', 'from': 'words', 'fps': 10, 'names': rr.names, 'q': fr, 'root': [[0, -0.01 * k, 0] for k in range(6)]}, open(os.path.join(d, 'move-drop-from-the-ceiling.json'), 'w'))
        m = R.animate(d)
        self.assertEqual(m['moves'][1]['state'], 'made')
        self.assertEqual(m['moves'][1]['kind'], 'words')


class Puppeteer(unittest.TestCase):
    def test_rig_txt_both_ways(self):
        d, sk, pts = made('mech')
        rig, v, t = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        self.assertEqual(R.export_obj(os.path.join(d, 'model.glb'), os.path.join(d, 'm.obj')), len(pts))
        R.rig_txt_write(os.path.join(d, 'rig.txt'), rig, verts=True)
        back, v2, _ = R.rig_from_txt(os.path.join(d, 'model.glb'), os.path.join(d, 'rig.txt'))
        self.assertEqual(len(back.names), len(rig.names))
        for a, b in zip(back.pos, rig.pos):
            self.assertLess(dist(a, b), 1e-5)
        self.assertEqual(back.vj[5][0], rig.vj[5][0])


class Service(unittest.TestCase):
    """hearth-forge.py's own rig job, the rigger pretended (it hands back what UniRig would)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        os.environ['HEARTH_FORGE_DIR'] = os.path.join(self.tmp, 'Forge')
        os.environ['XDG_STATE_HOME'] = os.path.join(self.tmp, 'state')
        loader = importlib.machinery.SourceFileLoader('hearth_forge_rig_t', str(HELPER / 'hearth-forge.py'))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        self.h = importlib.util.module_from_spec(spec)
        loader.exec_module(self.h)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)
        for k in ('HEARTH_FORGE_DIR', 'XDG_STATE_HOME'):
            os.environ.pop(k, None)

    def test_rig_job_then_its_moves(self):
        h = self.h
        d0, sk, pts = made('crawler')
        d = os.path.join(h.FORGE, 'backrooms-crawler')
        shutil.copytree(d0, d)
        rigger = open(os.path.join(d, 'rig-unirig.glb'), 'rb').read()
        os.unlink(os.path.join(d, 'rig-unirig.glb'))
        h.installed = lambda m, lk=None: True
        h.runner_ready = lambda rid, cat=None: True
        h.comfy_free = lambda: None

        def spawn(dd, rid, args, cat, log='log.txt'):
            self.assertEqual(args[:2], ['rig', dd])
            open(os.path.join(dd, 'rig-unirig.glb'), 'wb').write(rigger)
            return 0
        h.spawn = spawn
        r = h.rig_post(None, d, ['made', 'backrooms-crawler', 'rig'], {'rigger': 'unirig', 'says': ''})
        self.assertTrue(r['queued'])
        self.assertEqual(h.queue(), ['backrooms-crawler@rig'])
        h.run_rig(d)
        self.assertTrue(json.load(open(os.path.join(d, 'rig-done.json')))['ok'])
        self.assertEqual(json.load(open(os.path.join(d, 'rig.json')))['rigger'], 'UniRig')
        self.assertTrue(os.path.isfile(os.path.join(d, 'animated.glb')))
        # a choice after rigging: put on again at once, no rigger
        r = h.rig_post(None, d, ['made', 'backrooms-crawler', 'rig'], {'rigger': 'unirig', 'names': 'unreal'})
        self.assertTrue(r['now'])
        self.assertIn('pelvis', [j['name'] for j in r['rig']['joints']])
        # a move from words: waiting in the queue after the rig, shown as waiting
        r = h.rig_post(None, d, ['made', 'backrooms-crawler', 'move'], {'from': 'words', 'words': 'Crawls up a wall', 'name': 'Crawl up a wall'})
        self.assertIn('backrooms-crawler@move-crawl-up-a-wall', h.queue())
        mv = json.load(open(os.path.join(d, 'moves.json')))
        self.assertIn(('Crawl up a wall', 'waiting'), [(x['name'], x['state']) for x in mv['moves']])
        st = h.status()
        self.assertTrue(any(q['title'].endswith('· a move') for q in st['queue']))

    def test_a_move_waits_for_a_running_animate_pass(self):
        # A background Animate it pass that began before a move was added wrote moves.json without it afterwards
        # (CI, Dec 16, 2026: "Crawl up a wall" lost). Adding a move waits for that pass, then its own pass has it.
        import threading
        h = self.h
        d0, sk, pts = made('crawler')
        d = os.path.join(h.FORGE, 'backrooms-crawler')
        shutil.copytree(d0, d)
        rigger = open(os.path.join(d, 'rig-unirig.glb'), 'rb').read()
        os.unlink(os.path.join(d, 'rig-unirig.glb'))
        h.installed = lambda m, lk=None: True
        h.runner_ready = lambda rid, cat=None: True
        h.comfy_free = lambda: None

        def spawn(dd, rid, args, cat, log='log.txt'):
            open(os.path.join(dd, 'rig-unirig.glb'), 'wb').write(rigger)
            return 0
        h.spawn = spawn
        h.rig_post(None, d, ['made', 'backrooms-crawler', 'rig'], {'rigger': 'unirig', 'says': ''})
        h.run_rig(d)
        done = []
        with h._anim_lock:   # an Animate it pass running
            t = threading.Thread(target=lambda: done.append(h.rig_post(None, d, ['made', 'backrooms-crawler', 'move'],
                                                                         {'from': 'words', 'words': 'Leaps', 'name': 'Leap'})))
            t.start()
            time.sleep(0.3)
            self.assertEqual(done, [], 'the move waited for the running pass')
            ask = json.load(open(os.path.join(d, 'moves-ask.json')))
            self.assertNotIn('Leap', [x['name'] for x in ask.get('moves') or []], 'not even written to the list yet')
        t.join(30)
        self.assertEqual(done[0]['name'], 'Leap')
        mv = json.load(open(os.path.join(d, 'moves.json')))
        self.assertIn(('Leap', 'waiting'), [(x['name'], x['state']) for x in mv['moves']])

    def test_both_keeps_the_better(self):
        h = self.h
        d0, sk, pts = made('mech')
        d = os.path.join(h.FORGE, 'mech-walker')
        shutil.copytree(d0, d)
        rigger = open(os.path.join(d, 'rig-unirig.glb'), 'rb').read()
        h.installed = lambda m, lk=None: True
        h.runner_ready = lambda rid, cat=None: True
        h.comfy_free = lambda: None

        def spawn(dd, rid, args, cat, log='log.txt'):
            if args[3] == 'unirig':
                open(os.path.join(dd, 'rig-unirig.glb'), 'wb').write(rigger)
                return 0
            open(os.path.join(dd, log), 'w').write('CUDA out of memory\n')
            return 1
        h.spawn = spawn
        json.dump({'rigger': 'both'}, open(os.path.join(d, 'rig-ask.json'), 'w'))
        h.run_rig(d)
        rj = json.load(open(os.path.join(d, 'rig.json')))
        self.assertEqual(rj['rigger'], 'UniRig')
        self.assertEqual([x['rigger'] for x in rj['tried']], ['UniRig', 'Puppeteer'])

    def test_riggers_are_in_the_list(self):
        cat = self.h.catalog()
        for mid in ('unirig', 'puppeteer', 'wan-2-2'):
            m = self.h.model_of(mid, cat)
            self.assertEqual(m['group'], 'rig')
        self.assertEqual(cat['runners']['unirig']['commit'], '6793c6640ff01c8fb389f3993434124bb43d2933')
        self.assertTrue(cat['runners']['puppeteer'].get('submodules'))



class MonsterJob(unittest.TestCase):
    """A monster made by AI on the Nvidia PC (hearth-forge.py run_monster; the owner, Dec 21, 2026: "Yes do it for the
    monsters"): its concept picture, shape, textures, rig and moves as one job, on a small stand-in body (every model's
    own program pretended: the shape and the rigger hand back the stand-in, as Hunyuan3D 2.1 and UniRig would)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        os.environ['HEARTH_FORGE_DIR'] = os.path.join(self.tmp, 'Forge')
        os.environ['XDG_STATE_HOME'] = os.path.join(self.tmp, 'state')
        loader = importlib.machinery.SourceFileLoader('hearth_forge_monster_t', str(HELPER / 'hearth-forge.py'))
        spec = importlib.util.spec_from_loader(loader.name, loader)
        self.h = h = importlib.util.module_from_spec(spec)
        loader.exec_module(h)
        h.installed = lambda m, lk=None: True
        h.runner_ready = lambda rid, cat=None: True
        h.ready_to_make = lambda m, cat, lk=None: True
        h.painter_ready = lambda cat, lk=None: True
        h.ensure_prebuilt = lambda *a, **k: None
        h.comfy_free = lambda: None
        h.game_running = lambda: False
        h.vram_gb = lambda: 12.0
        self.pictured = []

        def picture(ask, d, start=None):
            self.pictured.append(ask)
            open(os.path.join(d, 'photo.png'), 'wb').write(b'png')
        h.picture_from_words = picture
        sk = C.skeleton('crawler')
        pts, tris, own = C.mesh(sk)
        self.model, self.rigger = C.model_glb(pts, tris), C.rigger_glb(sk, pts, tris, own)
        self.spawned = []
        self.fail = {}

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)
        for k in ('HEARTH_FORGE_DIR', 'XDG_STATE_HOME'):
            os.environ.pop(k, None)

    def spawn(self, d, rid, args, cat, log='log.txt'):
        self.spawned.append((rid, args[0]))
        # each step sees its own step running in progress.json's pipeline
        pl = json.load(open(os.path.join(d, 'progress.json'))).get('pipeline') or {}
        self.seen.append(pl.get('now'))
        if args[0] in self.fail:
            open(os.path.join(d, log), 'a').write(self.fail[args[0]] + '\n')
            return 1
        if args[0] == 'run':
            open(os.path.join(d, 'model.glb'), 'wb').write(self.model)
            json.dump({'mesh': True, 'shapeOnly': True}, open(os.path.join(d, 'result.json'), 'w'))
        elif args[0] == 'rig':
            open(os.path.join(d, 'rig-unirig.glb'), 'wb').write(self.rigger)
        return 0

    def job(self, plan='6 legs', **kw):
        G = self.h.gen_mod()
        a = G.monster_ask(dict(G.monster_defaults(), kind='Beetle', plan=plan, skin='Chitin', parts=['Armour plates'], seed=4, **kw))
        name = self.h.add_job(dict(a, batch={'id': 'b1', 'n': 6, 'i': 2}), [])
        self.seen = []
        self.h.spawn = self.spawn
        return os.path.join(self.h.FORGE, name), a

    def test_picture_shape_textures_rig_and_moves(self):
        d, a = self.job()
        self.h.run_one(d)
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertTrue(done['ok'], done)
        self.assertNotIn('rigFailed', done)
        self.assertEqual(self.pictured[0]['negative'], a['negative'], 'its own prompt and what it must never look like')
        self.assertEqual(self.spawned, [('hunyuan3d21', 'run'), ('hunyuan3d2', 'paint'), ('unirig', 'rig')])
        self.assertEqual(self.seen, ['shape', 'textures', 'rig'])
        self.assertEqual([(x['name'], x['state']) for x in done['pipeline']], [('picture', 'done'), ('shape', 'done'), ('textures', 'done'), ('rig', 'done'), ('moves', 'done')])
        self.assertEqual(done['moves'][:2], ['Idle', 'Walk'])
        self.assertTrue({'Attack', 'Hit', 'Die'} <= set(done['moves']), done['moves'])
        self.assertEqual(done['rigger'], 'UniRig')
        for k in ('picture', 'shape', 'textures', 'rig', 'moves'):
            self.assertIn(k, done['timing'])
        for f in ('rigged.glb', 'animated.glb', 'rig.json', 'moves.json', 'preview.json', 'rig-done.json'):
            self.assertTrue(os.path.isfile(os.path.join(d, f)), f)
        self.assertFalse(os.path.exists(os.path.join(d, 'progress.json')))
        rask = json.load(open(os.path.join(d, 'rig-ask.json')))
        self.assertEqual((rask['rigger'], rask['says']), ('unirig', 'it has 6 legs'))

    def test_trellis_makes_its_own_textures(self):
        d, a = self.job()
        ask = json.load(open(os.path.join(d, 'ask.json')))
        ask['model'] = 'trellis-2'
        json.dump(ask, open(os.path.join(d, 'ask.json'), 'w'))
        orig = self.spawn

        def spawn(dd, rid, args, cat, log='log.txt'):
            r = orig(dd, rid, args, cat, log)
            if args[0] == 'run':
                json.dump({'mesh': True, 'shapeOnly': False}, open(os.path.join(dd, 'result.json'), 'w'))
            return r
        self.h.spawn = spawn
        self.h.run_one(d)
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertTrue(done['ok'], done)
        self.assertEqual([x[0] for x in self.spawned], ['trellis2', 'unirig'])
        tex = [x for x in done['pipeline'] if x['name'] == 'textures'][0]
        self.assertEqual((tex['state'], tex['why']), ('skipped', 'made with its shape (TRELLIS.2)'))

    def test_a_shape_that_stops_says_why_and_offers_quick_sketch(self):
        d, a = self.job()
        self.fail = {'run': 'CUDA out of memory'}
        self.h.gpu_users = lambda: []
        self.h.run_one(d)
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertFalse(done['ok'])
        self.assertEqual((done['step'], done['fallback']), ('shape', 'quick'))
        self.assertIn('ran out of memory', done['error'])

    def test_a_rig_that_stops_keeps_the_model(self):
        d, a = self.job()
        self.fail = {'rig': 'it broke'}
        self.h.run_one(d)
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertTrue(done['ok'], 'the textured model is kept (the long part)')
        self.assertIn('rig it again in Rig it', done['rigFailed'])
        self.assertEqual([x['state'] for x in done['pipeline']][-2:], ['failed', 'waiting'])

    def test_it_waits_while_you_play_between_steps(self):
        d, a = self.job()
        playing = [True, True, False]
        self.h.game_running = lambda: playing.pop(0) if playing else False
        slept = []
        self.h.time.sleep = lambda s: slept.append(s)
        try:
            self.h.run_one(d)
        finally:
            import time as _t
            self.h.time.sleep = _t.sleep
        self.assertEqual(slept, [20, 20])
        self.assertTrue(json.load(open(os.path.join(d, 'done.json')))['ok'])


if __name__ == '__main__':
    unittest.main()
