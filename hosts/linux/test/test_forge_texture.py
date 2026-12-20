"""Hearth Forge's texture step on every core (helper/forge_texture.py; the owner, Dec 20, 2026: a 740k-face model at
"highest" took 589 s of textures with one core of 28 busy, "should not have to shrink the model to use all cpu cores").

The unwrap in parts on a pool of processes (cores less 2, none while a game runs), its packing into one atlas with
every face kept and no overlaps, the fall back to the single xatlas run when the pool fails, the gap fill in numpy and
in tiles, and the sub-steps in progress.json. The parts that need numpy, xatlas, trimesh or OpenCV skip without them.
"""
import importlib.util
import json
import os
import pathlib
import sys
import tempfile
import time
import types
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
APP = ROOT / 'hosts/hearth-ui/apps/forge'
TEX = APP / 'helper/forge_texture.py'


def load():
    spec = importlib.util.spec_from_file_location('forge_texture', TEX)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ft = load()


def have(*names):
    for n in names:
        try:
            __import__(n)
        except ImportError:
            return False
    return True


def bumpy_sphere(sub=4):
    """A sphere with bumps (5120 faces at sub 4), like a made shape's surface."""
    import numpy as np
    import trimesh
    m = trimesh.creation.icosphere(subdivisions=sub)
    rng = np.random.default_rng(1)
    v = m.vertices * (1 + 0.15 * np.sin(m.vertices[:, 0:1] * 9) * np.cos(m.vertices[:, 1:2] * 7) + 0.002 * rng.standard_normal((len(m.vertices), 1)))
    return v, np.asarray(m.faces)


def overlaps(uv, idx, res=512):
    """Texel centres inside triangles of two different charts (0 for an overlap-free packing)."""
    import numpy as np
    n = int(idx.max()) + 1
    parent = list(range(n))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    for a, b, c in idx:
        for x, y in ((a, b), (b, c)):
            rx, ry = find(int(x)), find(int(y))
            if rx != ry:
                parent[ry] = rx
    owner = np.full((res, res), -1, dtype=np.int64)
    bad = 0
    p = uv * res
    for f, (a, b, c) in enumerate(idx):
        chart = find(int(a))
        tri = p[[a, b, c]]
        lo = np.floor(tri.min(0)).astype(int).clip(0, res - 1)
        hi = np.ceil(tri.max(0)).astype(int).clip(0, res - 1)
        xs, ys = np.meshgrid(np.arange(lo[0], hi[0] + 1) + 0.5, np.arange(lo[1], hi[1] + 1) + 0.5)
        (x0, y0), (x1, y1), (x2, y2) = tri
        det = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
        if abs(det) < 1e-12:
            continue
        l0 = ((y1 - y2) * (xs - x2) + (x2 - x1) * (ys - y2)) / det
        l1 = ((y2 - y0) * (xs - x2) + (x0 - x2) * (ys - y2)) / det
        l2 = 1 - l0 - l1
        inside = (l0 > 1e-3) & (l1 > 1e-3) & (l2 > 1e-3)
        cy, cx = np.nonzero(inside)
        cy, cx = cy + lo[1], cx + lo[0]
        cur = owner[cy, cx]
        bad += int(((cur >= 0) & (cur != chart)).sum())
        owner[cy, cx] = chart
    return bad


class PoolSize(unittest.TestCase):
    def test_every_core_less_two(self):
        with mock.patch.dict(os.environ, {'HEARTH_FORGE_TEX_WORKERS': ''}):
            self.assertEqual(ft.pool_size(28), 26)  # the owner's i7-14700F
            self.assertEqual(ft.pool_size(8), 6)
            self.assertEqual(ft.pool_size(2), 1)
            self.assertEqual(ft.pool_size(1), 1)

    def test_none_while_you_play(self):
        self.assertEqual(ft.pool_size(28, playing=True), 0)

    def test_parts_one_per_process_never_tiny(self):
        self.assertEqual(ft.part_count(740000, 26), 15)  # the owner's model: about 50k faces a part
        self.assertEqual(ft.part_count(740000, 6), 6)    # never more than the processes
        self.assertEqual(ft.part_count(100000, 26), 2)
        self.assertEqual(ft.part_count(60000, 26), 2)
        self.assertEqual(ft.part_count(50000, 26), 1)    # small: the single run
        self.assertEqual(ft.part_count(740000, 1), 1)    # one core: the single run


class Split(unittest.TestCase):
    @unittest.skipUnless(have('numpy', 'trimesh'), 'needs numpy and trimesh')
    def test_every_face_once_in_equal_parts(self):
        import numpy as np
        v, f = bumpy_sphere(5)
        for k in (2, 3, 7, 26):
            parts = ft.split_faces(v, f, k)
            self.assertEqual(len(parts), k)
            allf = np.concatenate(parts)
            self.assertEqual(len(allf), len(f))
            self.assertEqual(len(np.unique(allf)), len(f), 'every face exactly once')
            sizes = [len(p) for p in parts]
            self.assertLessEqual(max(sizes) - min(sizes), 2, sizes)

    @unittest.skipUnless(have('numpy', 'trimesh'), 'needs numpy and trimesh')
    def test_parts_are_compact(self):
        """A part's faces sit together (its box is a fraction of the whole), so the parts add short seams only."""
        import numpy as np
        v, f = bumpy_sphere(5)
        whole = np.ptp(v, axis=0).prod()
        for p in ft.split_faces(v, f, 8):
            box = np.ptp(v[f[p].reshape(-1)], axis=0).prod()
            self.assertLess(box, whole * 0.4)


@unittest.skipUnless(have('numpy', 'trimesh', 'xatlas'), 'needs numpy, trimesh and xatlas')
class Unwrap(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import numpy as np
        import xatlas
        cls.v, cls.f = bumpy_sphere(4)
        cls.single = xatlas.parametrize(cls.v.astype(np.float32), cls.f.astype(np.uint32))

    def check(self, vmap, idx, uv):
        import numpy as np
        self.assertEqual(len(idx), len(self.f), 'every face kept: no face reduction')
        # the same triangles, in the mesh's own face order
        np.testing.assert_allclose(self.v[vmap][idx], self.v[self.f], atol=1e-5)
        self.assertTrue(np.isfinite(uv).all())
        self.assertGreaterEqual(float(uv.min()), 0.0)
        self.assertLessEqual(float(uv.max()), 1.0)
        self.assertEqual(overlaps(uv, idx), 0, 'no two charts on the same texel')

    def test_single_run_is_overlap_free(self):
        self.check(*self.single)

    def test_parts_match_the_single_run(self):
        vmap, idx, uv, info = ft.unwrap_parallel(self.v, self.f, 2, parts=4)
        self.check(vmap, idx, uv)
        self.assertEqual(info['parts'], 4)
        one, many = ft.chart_count(self.single[1]), ft.chart_count(idx)
        # xatlas's own charts in both; the parts' cuts may add a few, never many
        self.assertLessEqual(many, one * 2 + 4 * 2, (one, many))
        self.assertGreaterEqual(many, max(1, one // 3), (one, many))

    def test_unwrap_uses_parts_for_a_big_mesh(self):
        with mock.patch.object(ft, 'SINGLE_UNDER', 1000), mock.patch.object(ft, 'PART_FACES', 1000):
            vmap, idx, uv, info = ft.unwrap(self.v, self.f, workers=3)
        self.assertEqual(info['parts'], 3)
        self.assertNotIn('fallback', info)
        self.check(vmap, idx, uv)

    def test_a_broken_pool_falls_back_to_the_single_run(self):
        """Red flag 22: a part that fails (here on purpose) costs only time, never the textures."""
        said = []
        with mock.patch.object(ft, 'SINGLE_UNDER', 1000), mock.patch.object(ft, 'PART_FACES', 1000), \
                mock.patch.dict(os.environ, {'HEARTH_FORGE_TEX_FAIL': 'part'}):
            vmap, idx, uv, info = ft.unwrap(self.v, self.f, workers=3, log=said.append)
        self.assertIn('fallback', info)
        self.assertIn('on purpose', info['fallback'])
        self.assertEqual(info['parts'], 1)
        self.assertTrue(said and 'one xatlas run' in said[0])
        self.check(vmap, idx, uv)

    def test_no_python_for_the_pool_falls_back(self):
        with mock.patch.object(ft, 'SINGLE_UNDER', 1000), mock.patch.object(ft, 'PART_FACES', 1000), \
                mock.patch.object(ft.sys, 'executable', '/nonexistent/python3'):
            vmap, idx, uv, info = ft.unwrap(self.v, self.f, workers=2, log=lambda m: None)
        self.assertIn('fallback', info)
        self.check(vmap, idx, uv)

    def test_pool_waits_while_you_play(self):
        """The same rule as the queue's "waiting while you play": the pool is paused and carries on after."""
        start = time.time()
        seen = []

        class P:
            def sub(self, name, done, total, eta=None, paused=False, force=False):
                seen.append((name, done, total, paused))
        playing = lambda: time.time() - start < 2.0  # noqa: E731
        vmap, idx, uv, info = ft.unwrap_parallel(self.v, self.f, 2, progress=P(), playing=playing, parts=2)
        self.check(vmap, idx, uv)
        self.assertTrue(any(s[3] for s in seen), 'it said it was waiting while you play')
        paused_done = [s[1] for s in seen if s[0] == 'unwrap' and s[3]]
        self.assertEqual(max(paused_done), 0, 'nothing ran while the game was on')
        self.assertEqual(seen[-1][:3], ('pack', 1, 1))


@unittest.skipUnless(have('numpy', 'cv2'), 'needs numpy and OpenCV')
class Inpaint(unittest.TestCase):
    def setUp(self):
        import numpy as np
        rng = np.random.default_rng(0)
        self.img = (rng.random((1024, 1024, 3)) * 255).astype(np.uint8)
        known = np.zeros((1024, 1024), np.uint8)
        for _ in range(250):
            x, y = rng.integers(0, 1000, 2)
            w, h = rng.integers(8, 60, 2)
            known[y:y + h, x:x + w] = 255
        self.known = known

    def test_tiles_match_one_fill_near_the_charts(self):
        import cv2
        import numpy as np
        whole = cv2.inpaint(self.img, 255 - self.known, 3, cv2.INPAINT_NS)
        tiled = ft.inpaint_tiled(self.img, self.known, tile=256, margin=48, workers=4)
        k = self.known > 0
        self.assertTrue((tiled[k] == self.img[k]).all(), 'baked texels untouched')
        near = cv2.dilate(self.known, np.ones((9, 9), np.uint8)) > 0
        ring = near & ~k
        diff = np.abs(tiled[ring].astype(int) - whole[ring].astype(int)).mean()
        self.assertLess(diff, 6.0, 'the texels around the charts filled as one big fill does')

    def test_nothing_to_fill(self):
        import numpy as np
        full = np.full_like(self.known, 255)
        self.assertTrue((ft.inpaint_tiled(self.img, full) == self.img).all())

    def test_far_empty_space_is_filled(self):
        import numpy as np
        known = np.zeros_like(self.known)
        known[:64, :64] = 255
        out = ft.inpaint_tiled(self.img, known, tile=256, margin=16, workers=2)
        self.assertGreater(out[900:, 900:].mean(), 20, 'not left black')

    def reference(self, texture, mask, vtx_pos, vtx_uv, pos_idx, uv_idx):
        """hy3dgen's mesh_processor.py (the Python copy), corner by corner, for the comparison."""
        import numpy as np
        H, W, C = texture.shape
        vm = np.zeros(len(vtx_pos))
        vc = [np.zeros(C, np.float32) for _ in range(len(vtx_pos))]
        unc, G = [], [[] for _ in range(len(vtx_pos))]
        for i in range(uv_idx.shape[0]):
            for k in range(3):
                u, vv = uv_idx[i, k], pos_idx[i, k]
                c, r = int(round(vtx_uv[u, 0] * (W - 1))), int(round((1.0 - vtx_uv[u, 1]) * (H - 1)))
                if mask[r, c] > 0:
                    vm[vv], vc[vv] = 1.0, texture[r, c]
                else:
                    unc.append(vv)
                G[pos_idx[i, k]].append(pos_idx[i, (k + 1) % 3])
        sc, last = 2, 0
        while sc > 0:
            cnt = 0
            for v in unc:
                s, tw = np.zeros(C, np.float32), 0.0
                for n in G[v]:
                    if vm[n] > 0:
                        w = 1.0 / max(np.sqrt(np.sum((vtx_pos[v] - vtx_pos[n]) ** 2)), 1e-4)
                        s += vc[n] * w * w
                        tw += w * w
                if tw > 0:
                    vc[v], vm[v] = s / tw, 1.0
                else:
                    cnt += 1
            sc = sc - 1 if last == cnt else sc + 1
            last = cnt
        nt, nm = texture.copy(), mask.copy()
        for i in range(uv_idx.shape[0]):
            for k in range(3):
                u, vv = uv_idx[i, k], pos_idx[i, k]
                if vm[vv] == 1.0:
                    c, r = int(round(vtx_uv[u, 0] * (W - 1))), int(round((1.0 - vtx_uv[u, 1]) * (H - 1)))
                    nt[r, c], nm[r, c] = vc[vv], 255
        return nt, nm

    @unittest.skipUnless(have('trimesh'), 'needs trimesh')
    def test_vertex_fill_in_numpy_matches_the_python_copy(self):
        import numpy as np
        v, f = bumpy_sphere(2)
        rng = np.random.default_rng(3)
        uv = rng.random((len(v), 2))
        tex = rng.random((64, 64, 3)).astype(np.float32)
        mask = np.zeros((64, 64), np.uint8)
        mask[:, :40] = 255
        a_tex, a_mask = self.reference(tex, mask, v, uv, f, f)
        b_tex, b_mask = ft.vertex_inpaint(tex, mask, v, uv, f, f)
        self.assertTrue((a_mask == b_mask).all(), 'the same texels filled')
        self.assertLess(float(np.abs(a_tex - b_tex).mean()), 0.02)


class ProgressFile(unittest.TestCase):
    def test_shape_and_words(self):
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, 'progress.json'), 'w') as f:
                json.dump({'stage': 'painting its textures', 'progress': 55, 'timing': {'shape': 78}}, f)
            p = ft.Progress(d, 55, 97)
            p.begin('clean')
            p.sub('unwrap', 12, 26, eta=20, force=True)
            j = json.load(open(os.path.join(d, 'progress.json')))
            self.assertEqual(j['stage'], 'painting its textures: unwrapping its surface, part 12 of 26 (about 20 s left)')
            self.assertEqual(set(j['sub']), {'name', 'words', 'done', 'total', 'eta', 'secs', 'paused'})
            self.assertEqual((j['sub']['name'], j['sub']['done'], j['sub']['total'], j['sub']['eta']), ('unwrap', 12, 26, 20))
            self.assertEqual(j['timing']['shape'], 78, 'the shape\'s time is kept')
            self.assertIn('clean', j['timing']['textureSteps'])
            self.assertTrue(55 < j['progress'] < 97)
            before = j['progress']
            for name in ('pack', 'views', 'paint', 'bake', 'inpaint', 'write'):
                p.sub(name, 1, 1, force=True)
                now = json.load(open(os.path.join(d, 'progress.json')))['progress']
                self.assertGreaterEqual(now, before, 'the bar only moves forward')
                before = now
            self.assertLessEqual(before, 97)
            p.sub('unwrap', 3, 26, paused=True, force=True)
            self.assertIn('waiting while you play', json.load(open(os.path.join(d, 'progress.json')))['stage'])
            steps = p.finish()
            self.assertTrue(all(isinstance(x, float) for x in steps.values()))

    def test_no_folder_keeps_times_only(self):
        p = ft.Progress(None)
        p.begin('bake')
        p.sub('bake', 3, 6)
        self.assertIn('bake', p.finish())

    def test_steps_named_in_order_of_the_painter(self):
        self.assertEqual([s[0] for s in ft.STEPS], ['clean', 'unwrap', 'pack', 'views', 'paint', 'bake', 'inpaint', 'write'])

    def test_words_are_plain(self):
        self.assertEqual(ft.secs_words(42), '42 s')
        self.assertEqual(ft.secs_words(600), '10 min')


class Instrument(unittest.TestCase):
    """The painter's sub-steps timed and its unwrap swapped, on a stand-in painter (hy3dgen isn't on CI)."""

    def fake_painter(self, calls):
        class Model:
            pipeline = object()

            def __init__(self, n):
                self.n = n

            def __call__(self, *a, **kw):
                calls.append(self.n)
                return ['view'] * 6

        class Render:
            def back_project(self, *a):
                calls.append('back')
                return 1, 1, 1

            def get_mesh(self):
                return None

            def save_mesh(self):
                calls.append('save')
                return 'mesh'

        class Paint:
            config = types.SimpleNamespace(candidate_camera_azims=[0, 90, 180, 270, 0, 180])

            def __init__(self):
                self.models = {'delight_model': Model('delight'), 'multiview_model': Model('multiview')}
                self.render = Render()

            def render_normal_multiview(self, *a, **kw):
                return []

            def render_position_multiview(self, *a, **kw):
                return []

            def bake_from_multiview(self, *a, **kw):
                for _ in range(6):
                    self.render.back_project()
                return 't', 'm'

            def texture_inpaint(self, t, m):
                return t

            def __call__(self, mesh, image):
                self.models['delight_model'](image)
                mesh = pipelines.mesh_uv_wrap(mesh)
                self.render_normal_multiview()
                self.render_position_multiview()
                self.models['multiview_model']()
                self.bake_from_multiview()
                self.texture_inpaint(1, 2)
                return self.render.save_mesh()
        pipelines = types.ModuleType('hy3dgen.texgen.pipelines')
        pipelines.mesh_uv_wrap = lambda mesh: calls.append('their-unwrap') or mesh
        return Paint(), pipelines

    def test_every_step_timed_and_unwrap_ours(self):
        calls = []
        paint, pipelines = self.fake_painter(calls)
        mods = {'hy3dgen': types.ModuleType('hy3dgen'), 'hy3dgen.texgen': types.ModuleType('hy3dgen.texgen'), 'hy3dgen.texgen.pipelines': pipelines}
        mods['hy3dgen'].texgen = mods['hy3dgen.texgen']
        mods['hy3dgen.texgen'].pipelines = pipelines
        mesh = types.SimpleNamespace(metadata={'hearth_unwrapped': True})  # as on the painter's second try
        with mock.patch.dict(sys.modules, mods):
            p = ft.Progress(None)
            ft.instrument(paint, p, log=lambda m: None)
            self.assertIsNot(pipelines.mesh_uv_wrap, None)
            self.assertEqual(paint(mesh, 'photo'), 'mesh')
            ft.instrument(paint, p, log=lambda m: None)  # twice: not wrapped twice
        steps = p.finish()
        self.assertNotIn('their-unwrap', calls, 'the painter\'s one-core unwrap is replaced')
        self.assertEqual(calls.count('back'), 6)
        for name in ('clean', 'unwrap', 'views', 'paint', 'bake', 'inpaint', 'write'):
            self.assertIn(name, steps)

    def test_an_unexpected_painter_still_paints(self):
        """Red flag 22: a painter whose code isn't as expected is left as it is."""
        said = []
        info = ft.instrument(object(), ft.Progress(None), log=said.append)
        self.assertEqual(info, {})
        self.assertTrue(said)


class Wiring(unittest.TestCase):
    def test_app_writes_it_next_to_the_helper(self):
        rs = (APP / 'src/forge.rs').read_text()
        self.assertIn('include_str!("../helper/forge_texture.py")', rs)
        self.assertIn('("forge_texture.py", TEXTURE_PY)', rs)

    def test_helper_uses_it_and_keeps_the_full_mesh(self):
        py = (APP / 'helper/hearth-forge.py').read_text()
        self.assertIn('ft.instrument(paint, progress', py)
        self.assertIn("running['sub'] = pr['sub']", py)
        self.assertIn('playing=game_running', py, 'the pool follows "waits while you play"')
        src = TEX.read_text()
        for word in ('simplif', 'decimat', 'reduce_faces', 'fast_simplification', 'face_count'):
            self.assertNotIn(word, src.lower(), 'no face reduction in the texture step')

    def test_workflow_runs_these_tests(self):
        wf = (ROOT / '.github/workflows/forge-test.yml').read_text()
        self.assertIn('test_forge_texture.py', wf)
        self.assertIn('xatlas', wf)


if __name__ == '__main__':
    unittest.main()
