"""Hearth Forge's texture step on every core, with the full-detail mesh kept (the owner, Dec 20, 2026: "should not have
to shrink the model to use all cpu cores"; a 740k-face model at "highest" took 589 s of textures on one core of 28).

Where the time went (Hunyuan3D 2.0's painter, hy3dgen.texgen, at the pinned commit) and what's done here:

* unwrap: `mesh_uv_wrap` is one xatlas.parametrize call over the whole mesh. A figure is one connected piece, so xatlas
  works on it with one thread, and its time grows faster than the face count (measured: 82k faces 17-29 s, 327k
  faces 108 s; about 6 minutes expected at 740k; a 25k-face part 6 s). Here the surface is cut into compact parts, each part is unwrapped in its own process (a pool of the PC's
  cores less 2), and xatlas then packs every part's charts into one atlas with its usual pack settings. The charts are
  xatlas's own (same chart settings); the parts only add seams where two parts meet (on 327k faces in 6 parts: 13 %
  more seam length, on 82k faces in 2-8 parts: less). Under 60k faces, or with
  one core, it's the single xatlas run as before. If the pool fails in any way, it's the single run as before.
* bake: back-projecting the views onto the atlas already runs on the graphics card (custom_rasterizer and torch);
  it's timed and counted per view here.
* inpaint: the per-vertex fill runs in numpy when the compiled mesh_processor isn't there (its Python copy loops over
  every face corner), and OpenCV's fill of the empty atlas space runs in tiles on a thread per core.
* every sub-step is timed and reported in progress.json ("sub": its name, done of total, seconds left), and the
  progress line's words name it, so the line never sits at 55 % with no sign of life.
* while Game Mode or a game runs, the unwrap pool is paused (the same "waits while you play" rule as the queue) and
  carries on after.

No face reduction anywhere: the mesh keeps every face.
"""
import json
import math
import os
import signal
import sys
import time

SINGLE_UNDER = 60000     # faces: under this, one xatlas run is quick and the parts' start-up isn't worth it
PART_FACES = 50000       # faces per part: smaller parts are quicker but add seams (measured on 327k faces: 13 parts of
                         # 25k +30 % seam length, 6 parts of 55k +13 %, against the single run's own seams)
KEEP_FREE = 2            # cores left for the PC itself (the owner's request)


# ------------------------------------------------------------------ how many processes, how many parts

def available_cpus():
    try:
        return max(1, len(os.sched_getaffinity(0)))
    except (AttributeError, OSError):
        return max(1, os.cpu_count() or 1)


def pool_size(cpus=None, playing=False):
    """Processes for the unwrap: every core less two (at least one); none while a game runs (the pool waits)."""
    if playing:
        return 0
    cpus = available_cpus() if cpus is None else int(cpus)
    env = os.environ.get('HEARTH_FORGE_TEX_WORKERS')
    if env and env.isdigit() and int(env) > 0:
        return min(int(env), max(1, cpus))
    return max(1, cpus - KEEP_FREE)


def part_count(n_faces, workers):
    """Parts to cut the surface into: about PART_FACES each (at least 2), never more than the processes; 1 means the
    single run."""
    if n_faces < SINGLE_UNDER or workers < 2:
        return 1
    return max(2, min(int(workers), int(round(n_faces / float(PART_FACES)))))


def split_faces(vertices, faces, parts):
    """The faces cut into `parts` compact pieces of near-equal size: the face centres split again and again across their
    longest side (at the share that keeps the pieces equal). Returns a list of face index arrays covering every face
    exactly once."""
    import numpy as np
    faces = np.asarray(faces)
    cen = np.asarray(vertices, dtype=np.float64)[faces].mean(axis=1)
    out = []
    stack = [(np.arange(len(faces)), int(parts))]
    while stack:
        idx, k = stack.pop()
        if k <= 1 or len(idx) < 2:
            out.append(idx)
            continue
        c = cen[idx]
        axis = int(np.argmax(c.max(axis=0) - c.min(axis=0)))
        k1 = k // 2
        cut = int(round(len(idx) * k1 / k))
        order = np.argpartition(c[:, axis], cut) if 0 < cut < len(idx) else np.arange(len(idx))
        stack.append((idx[order[cut:]], k - k1))
        stack.append((idx[order[:cut]], k1))
    return [x for x in out if len(x)]


# ------------------------------------------------------------------ one part, in its own process

def _pack_options(xatlas, texels_per_unit=0.0):
    po = xatlas.PackOptions()
    if texels_per_unit:
        po.texels_per_unit = float(texels_per_unit)
    return po


def unwrap_part(job):
    """One part's charts (runs in a pool process): xatlas with its usual chart settings, packed at a shared texel size
    so every part's charts come back at the same scale. Returns (vertex map, faces, uv in texels, charts)."""
    import numpy as np
    import xatlas
    pos, tri, tpu = job
    if os.environ.get('HEARTH_FORGE_TEX_FAIL') == 'part':  # the tests' broken pool
        raise RuntimeError('a part failed on purpose')
    atlas = xatlas.Atlas()
    atlas.add_mesh(np.ascontiguousarray(pos, dtype=np.float32), np.ascontiguousarray(tri, dtype=np.uint32))
    atlas.generate(xatlas.ChartOptions(), _pack_options(xatlas, tpu))
    vmap, idx, uv = atlas.get_mesh(0)
    uv = uv.astype(np.float64) * np.array([atlas.width, atlas.height], dtype=np.float64)
    return vmap.astype(np.int64), idx.astype(np.int64), uv, int(atlas.chart_count)


def chart_count(indices):
    """Charts of an unwrapped mesh: its faces grouped by the UV vertices they share."""
    import numpy as np
    idx = np.asarray(indices, dtype=np.int64)
    n = int(idx.max()) + 1 if idx.size else 0
    parent = np.arange(n)

    def find(a):
        while True:
            p = parent[a]
            pp = parent[p]
            if np.array_equal(p, pp):
                return p
            parent[a] = pp
            a = pp

    for a, b in ((0, 1), (1, 2)):
        for _ in range(64):
            ra, rb = find(idx[:, a]), find(idx[:, b])
            diff = ra != rb
            if not diff.any():
                break
            lo, hi = np.minimum(ra[diff], rb[diff]), np.maximum(ra[diff], rb[diff])
            parent[hi] = lo
    roots = find(idx[:, 0])
    return int(len(np.unique(roots)))


# ------------------------------------------------------------------ the whole surface

def _signal_all(procs, sig):
    for pr in procs:
        try:
            os.kill(pr.pid, sig)
        except OSError:
            pass


def _run_parts(jobs, workers, progress=None, playing=None, tmp=None):
    """Every part unwrapped by `python forge_texture.py part IN OUT`, at most `workers` at once: each its own program
    (nothing of the painter's is loaded in it), in the painter's process group so Stop ends them too; paused with
    SIGSTOP while a game runs and carried on with SIGCONT. Raises if any part fails."""
    import subprocess
    import tempfile
    import numpy as np
    own = tmp is None
    tmp = tmp or tempfile.mkdtemp(prefix='hearth-unwrap-')
    results = [None] * len(jobs)
    running = {}
    todo = list(range(len(jobs)))
    t0 = time.time()
    paused = False
    try:
        for i, (pos, tri, tpu) in enumerate(jobs):
            np.savez(os.path.join(tmp, 'in-%d.npz' % i), pos=pos, tri=tri, tpu=np.float64(tpu))
        while todo or running:
            if playing is not None:
                now = bool(playing())
                if now != paused:
                    _signal_all(running.values(), signal.SIGSTOP if now else signal.SIGCONT)
                    paused = now
            while todo and len(running) < max(1, workers) and not paused:
                i = todo.pop(0)
                with open(os.path.join(tmp, 'err-%d.txt' % i), 'w') as err:
                    running[i] = subprocess.Popen([sys.executable, os.path.abspath(__file__), 'part', os.path.join(tmp, 'in-%d.npz' % i),
                                                   os.path.join(tmp, 'out-%d.npz' % i)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err)
            for i, pr in list(running.items()):
                code = pr.poll()
                if code is None:
                    continue
                del running[i]
                if code != 0:
                    try:
                        with open(os.path.join(tmp, 'err-%d.txt' % i), errors='replace') as f:
                            why = (f.read().strip().splitlines() or ['no reason given'])[-1]
                    except OSError:
                        why = 'no reason given'
                    raise RuntimeError('part %d stopped (%d): %s' % (i + 1, code, why[:150]))
                with np.load(os.path.join(tmp, 'out-%d.npz' % i)) as z:
                    results[i] = (z['vmap'].astype(np.int64), z['idx'].astype(np.int64), z['uv'].astype(np.float64), int(z['charts']))
            if progress:
                n = sum(r is not None for r in results)
                left = (time.time() - t0) / n * (len(jobs) - n) if n else None
                progress.sub('unwrap', n, len(jobs), eta=left, paused=paused)
            if todo or running:
                time.sleep(0.2)
    finally:
        for pr in running.values():
            try:
                os.kill(pr.pid, signal.SIGCONT)
                pr.kill()
                pr.wait(5)
            except (OSError, Exception):  # noqa: BLE001
                pass
        if own:
            import shutil
            shutil.rmtree(tmp, ignore_errors=True)
    return results


def unwrap_parallel(vertices, faces, workers, progress=None, playing=None, parts=None):
    """xatlas.parametrize's answer (vertex map, faces, uv in 0..1) made by up to `workers` programs, one part each,
    packed into one atlas by xatlas. Raises on any trouble (the caller falls back to the single run)."""
    import numpy as np
    import xatlas
    V = np.asarray(vertices, dtype=np.float64)
    F = np.asarray(faces, dtype=np.int64)
    k = parts or part_count(len(F), workers)
    pieces = split_faces(V, F, k)
    tri = V[F]
    area = float(np.linalg.norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1).sum() / 2.0)
    # the shared texel size: the whole surface at about 1024 x 1024, as xatlas's own estimate (any shared size packs the same)
    tpu = 1024.0 / math.sqrt(max(area, 1e-12))
    jobs, verts_of = [], []
    for p in pieces:
        uniq, local = np.unique(F[p].reshape(-1), return_inverse=True)
        verts_of.append(uniq)
        jobs.append((V[uniq].astype(np.float32), local.reshape(-1, 3).astype(np.uint32), tpu))
    if progress:
        progress.sub('unwrap', 0, len(jobs), force=True)
    results = _run_parts(jobs, workers, progress, playing)
    # every part's charts, at the same texel size, into one UV mesh; xatlas packs it as parametrize would
    if progress:
        progress.sub('pack', 0, 1)
    vmaps, idxs, uvs, order = [], [], [], []
    off = 0
    for p, uniq, (vmap, idx, uv, _) in zip(pieces, verts_of, results):
        vmaps.append(uniq[vmap])
        idxs.append(idx + off)
        uvs.append(uv)
        order.append(p)
        off += len(vmap)
    vmap_all = np.concatenate(vmaps)
    idx_all = np.concatenate(idxs)
    uv_all = np.concatenate(uvs)
    order = np.concatenate(order)
    atlas = xatlas.Atlas()
    atlas.add_uv_mesh(np.ascontiguousarray(uv_all, dtype=np.float32), np.ascontiguousarray(idx_all, dtype=np.uint32))
    atlas.generate(xatlas.ChartOptions(), _pack_options(xatlas))
    vmap2, idx2, uv2 = atlas.get_mesh(0)
    vmap2 = np.asarray(vmap2, dtype=np.int64)
    idx2 = np.asarray(idx2, dtype=np.int64)
    if len(idx2) != len(F) or not np.isfinite(uv2).all() or uv2.min() < -1e-4 or uv2.max() > 1 + 1e-4:
        raise RuntimeError('the packed atlas came out wrong')
    out_faces = np.empty_like(idx2)
    out_faces[order] = idx2           # back in the mesh's own face order
    if progress:
        progress.sub('pack', 1, 1)
    return vmap_all[vmap2], out_faces, np.asarray(uv2, dtype=np.float32), {'parts': len(pieces), 'charts': int(atlas.chart_count)}


def unwrap(vertices, faces, progress=None, playing=None, workers=None, log=print):
    """The mesh's UVs as xatlas.parametrize gives them: in parts on every core for a big mesh, else (and whenever the
    pool fails) the single xatlas run, so a broken pool never costs the textures (red flag 22)."""
    import numpy as np
    import xatlas
    n = len(faces)
    w = pool_size() if workers is None else int(workers)
    info = {'faces': int(n), 'workers': int(w), 'parts': 1}
    t = time.time()
    if part_count(n, w) > 1:
        try:
            vmap, idx, uv, more = unwrap_parallel(vertices, faces, w, progress, playing)
            info.update(more)
            info['secs'] = round(time.time() - t, 1)
            return vmap, idx, uv, info
        except Exception as e:  # noqa: BLE001 - any trouble: the single run, as before
            info['fallback'] = ('%s: %s' % (type(e).__name__, e))[:200]
            log('hearth-forge: unwrapping in parts didn\'t work (%s); one xatlas run instead' % info['fallback'])
    info['parts'] = 1
    if progress:
        progress.sub('unwrap', 0, 1)
    vmap, idx, uv = xatlas.parametrize(np.asarray(vertices, dtype=np.float32), np.asarray(faces, dtype=np.uint32))
    info['secs'] = round(time.time() - t, 1)
    if progress:
        progress.sub('unwrap', 1, 1)
    return vmap, idx, uv, info


def mesh_uv_wrap(mesh, progress=None, playing=None, info=None):
    """hy3dgen's mesh_uv_wrap, on every core (same result shape: the mesh's vertices split at the seams, its UVs set)."""
    import trimesh
    if isinstance(mesh, trimesh.Scene):
        mesh = mesh.dump(concatenate=True)
    vmap, idx, uv, got = unwrap(mesh.vertices, mesh.faces, progress, playing)
    if info is not None:
        info.update(got)
    mesh.vertices = mesh.vertices[vmap]
    mesh.faces = idx
    mesh.visual.uv = uv
    return mesh


# ------------------------------------------------------------------ inpaint

def vertex_inpaint(texture, mask, vtx_pos, vtx_uv, pos_idx, uv_idx):
    """mesh_processor's meshVerticeInpaint ("smooth"), in numpy: each vertex outside the baked area takes its baked
    neighbours' colours (by inverse squared distance), ring after ring, then every vertex's colour is stamped at its UV.
    The same steps as the compiled one, done a ring at a time instead of a corner at a time."""
    import numpy as np
    H, W, C = texture.shape
    V = len(vtx_pos)
    pi = np.asarray(pos_idx, dtype=np.int64)
    ui = np.asarray(uv_idx, dtype=np.int64).reshape(-1)
    uvs = np.asarray(vtx_uv, dtype=np.float64)
    col = np.clip(np.rint(uvs[ui, 0] * (W - 1)).astype(np.int64), 0, W - 1)
    row = np.clip(np.rint((1.0 - uvs[ui, 1]) * (H - 1)).astype(np.int64), 0, H - 1)
    flat = pi.reshape(-1)
    ok = mask[row, col] > 0
    vmask = np.zeros(V, dtype=bool)
    vcol = np.zeros((V, C), dtype=np.float32)
    vcol[flat[ok]] = texture[row[ok], col[ok]]
    vmask[flat[ok]] = True
    todo = np.unique(flat[~ok])
    src = pi.reshape(-1)
    dst = np.roll(pi, -1, axis=1).reshape(-1)
    pos = np.asarray(vtx_pos, dtype=np.float64)
    w_edge = 1.0 / np.maximum(np.linalg.norm(pos[src] - pos[dst], axis=1), 1e-4) ** 2
    in_todo = np.zeros(V, dtype=bool)
    in_todo[todo] = True
    sel = in_todo[src]
    src, dst, w_edge = src[sel], dst[sel], w_edge[sel]
    smooth, last = 2, 0
    for _ in range(100000):
        if smooth <= 0:
            break
        live = vmask[dst]
        tw = np.bincount(src[live], weights=w_edge[live], minlength=V)
        sums = np.stack([np.bincount(src[live], weights=w_edge[live] * vcol[dst[live], c], minlength=V) for c in range(C)], axis=1)
        got = todo[tw[todo] > 0]
        vcol[got] = (sums[got] / tw[got, None]).astype(np.float32)
        vmask[got] = True
        count = int(len(todo) - len(got))
        smooth = smooth - 1 if count == last else smooth + 1
        last = count
    new_tex = texture.copy()
    new_mask = mask.copy()
    good = vmask[flat]
    new_tex[row[good], col[good]] = vcol[flat[good]]
    new_mask[row[good], col[good]] = 255
    return new_tex, new_mask


def inpaint_tiled(img, known, radius=3, tile=512, margin=48, workers=None, progress=None):
    """cv2.inpaint(img, 255 - known, radius, INPAINT_NS) in tiles on a thread per core: each tile is filled from its
    own edges plus a margin around it (near the charts, where the texture is ever read, the same as one big fill); a
    tile with nothing baked anywhere near takes a coarse fill of the whole atlas."""
    import concurrent.futures as cf
    import cv2
    import numpy as np
    H, W = known.shape[:2]
    holes = (known == 0)
    if not holes.any():
        return img.copy()
    # the coarse fill for the far empty space (as the whole-atlas fill would give there, a little blurrier)
    f = max(1, int(math.ceil(max(H, W) / 512.0)))
    small_w, small_h = max(1, W // f), max(1, H // f)
    kf = (~holes).astype(np.float32)
    acc = cv2.resize(img.astype(np.float32) * kf[..., None], (small_w, small_h), interpolation=cv2.INTER_AREA)
    cov = cv2.resize(kf, (small_w, small_h), interpolation=cv2.INTER_AREA)
    small = np.where(cov[..., None] > 1e-6, acc / np.maximum(cov[..., None], 1e-6), 0).clip(0, 255).astype(np.uint8)
    small = cv2.inpaint(small, (cov <= 1e-6).astype(np.uint8) * 255, radius, cv2.INPAINT_NS)
    out = cv2.resize(small, (W, H), interpolation=cv2.INTER_LINEAR)
    out[~holes] = img[~holes]
    tiles = [(y, x) for y in range(0, H, tile) for x in range(0, W, tile)]

    def one(yx):
        y, x = yx
        y1, x1 = min(H, y + tile), min(W, x + tile)
        if not holes[y:y1, x:x1].any():
            return
        ya, xa, yb, xb = max(0, y - margin), max(0, x - margin), min(H, y1 + margin), min(W, x1 + margin)
        h = holes[ya:yb, xa:xb]
        if h.all():
            return  # nothing baked near: the coarse fill stays
        filled = cv2.inpaint(np.ascontiguousarray(img[ya:yb, xa:xb]), h.astype(np.uint8) * 255, radius, cv2.INPAINT_NS)
        out[y:y1, x:x1] = filled[y - ya:y1 - ya, x - xa:x1 - xa]

    n = workers or pool_size()
    done = 0
    with cf.ThreadPoolExecutor(max_workers=max(1, n)) as ex:
        for _ in ex.map(one, tiles):
            done += 1
            if progress and done % 8 == 0:
                progress.sub('inpaint', done, len(tiles))
    return out


# ------------------------------------------------------------------ progress.json

STEPS = [  # (name, the words, share of the texture stage's bar)
    ('clean', 'evening out the photo\'s light', 3),
    ('unwrap', 'unwrapping its surface', 30),
    ('pack', 'packing its texture atlas', 4),
    ('views', 'drawing it from six sides', 4),
    ('paint', 'painting the six views', 30),
    ('bake', 'baking the views onto it', 12),
    ('inpaint', 'filling the gaps', 9),
    ('write', 'writing its texture', 8),
]
WORDS = {k: w for k, w, _ in STEPS}


def secs_words(s):
    s = int(round(s))
    return '%d s' % s if s < 90 else '%d min' % int(round(s / 60.0))


class Progress:
    """The texture stage's sub-steps in progress.json: "sub" {name, words, done, total, eta (seconds left or null),
    secs (in this step)}, "steps" {name: seconds} once each is done, the line's words with the sub-step in them, and
    the percent moving through [start, end]. Writes at most twice a second; with no folder it only keeps the times."""

    def __init__(self, d=None, start=55, end=97, label='painting its textures', timing=None, prefix=''):
        self.d, self.start, self.end, self.label, self.prefix = d, float(start), float(end), label, prefix
        self.timing = timing
        self.steps = {}
        self.cur, self.t_cur, self.t_last = None, time.time(), 0.0
        self.total_w = float(sum(x[2] for x in STEPS))

    def path(self):
        return os.path.join(self.d, 'progress.json') if self.d else None

    def begin(self, name):
        self.end_step()
        self.cur, self.t_cur = name, time.time()
        self.sub(name, 0, 0, force=True)

    def end_step(self):
        if self.cur:
            self.steps[self.cur] = round(self.steps.get(self.cur, 0) + time.time() - self.t_cur, 1)
            self.cur = None

    def pct(self, name, done, total):
        before = 0.0
        share = 0.0
        for k, _, w in STEPS:
            if k == name:
                share = w
                break
            before += w
        frac = (done / float(total)) if total else 0.0
        return round(self.start + (self.end - self.start) * (before + share * min(1.0, frac)) / self.total_w, 1)

    def words(self, name, done, total, eta, paused):
        w = WORDS.get(name, name)
        if paused:
            return '%s%s: %s, waiting while you play' % (self.prefix, self.label, w)
        if total and total > 1:
            w += ', part %d of %d' % (done, total) if name == 'unwrap' else ', %d of %d' % (done, total)
        if eta is not None and eta >= 1:
            w += ' (about %s left)' % secs_words(eta)
        elif self.cur == name and time.time() - self.t_cur >= 5:
            w += ' (%s so far)' % secs_words(time.time() - self.t_cur)
        return '%s%s: %s' % (self.prefix, self.label, w)

    def sub(self, name, done, total, eta=None, paused=False, force=False):
        if name != self.cur and name in WORDS and name not in self.steps:
            self.end_step()
            self.cur, self.t_cur = name, time.time()
        now = time.time()
        if not self.d or (not force and now - self.t_last < 0.5 and done != total):
            return
        self.t_last = now
        cur = {}
        try:
            with open(self.path()) as f:
                cur = json.load(f)
        except (OSError, ValueError):
            pass
        timing = dict(self.timing if self.timing is not None else (cur.get('timing') or {}))
        timing['textureSteps'] = dict(self.steps)
        cur.update({'stage': self.words(name, done, total, eta, paused), 'progress': self.pct(name, done, total), 'timing': timing,
                    'sub': {'name': name, 'words': WORDS.get(name, name), 'done': int(done), 'total': int(total),
                            'eta': None if eta is None else int(round(eta)), 'secs': round(now - self.t_cur, 1), 'paused': bool(paused)}})
        tmp = self.path() + '.tmp'
        try:
            with open(tmp, 'w') as f:
                json.dump(cur, f)
            os.replace(tmp, self.path())
        except OSError:
            pass

    def finish(self):
        self.end_step()
        return dict(self.steps)


# ------------------------------------------------------------------ Hunyuan3D 2.0's painter, timed and on every core

class _Timed:
    """A painter part (its light remover, its multiview model) timed as a sub-step; everything else passes through."""

    def __init__(self, inner, name, progress):
        self.__dict__['_inner'], self.__dict__['_name'], self.__dict__['_p'] = inner, name, progress

    def __call__(self, *a, **kw):
        self._p.begin(self._name)
        try:
            return self._inner(*a, **kw)
        finally:
            self._p.end_step()

    def __getattr__(self, k):
        return getattr(self._inner, k)

    def __setattr__(self, k, v):
        setattr(self._inner, k, v)


def _wrap(obj, attr, fn):
    plain = getattr(obj, attr)
    setattr(obj, attr, lambda *a, **kw: fn(plain, *a, **kw))


def instrument(paint, progress, playing=None, log=print, info=None):
    """Hunyuan3D 2.0's painter with its unwrap on every core, its gap fill in tiles (and in numpy when its compiled
    helper isn't there), and every sub-step timed into progress.json. Each change is skipped if the painter's code
    isn't as expected, so painting still works (red flag 22)."""
    info = {} if info is None else info
    p = progress
    try:
        import hy3dgen.texgen.pipelines as P

        def wrap_uv(mesh):
            p.begin('unwrap')
            if getattr(mesh, 'metadata', {}).get('hearth_unwrapped'):
                p.end_step()
                return mesh  # the painter's second try (a layer at a time) keeps the first unwrap
            try:
                out = mesh_uv_wrap(mesh, p, playing, info)
            finally:
                p.end_step()
            try:
                out.metadata['hearth_unwrapped'] = True
            except Exception:  # noqa: BLE001
                pass
            return out
        P.mesh_uv_wrap = wrap_uv
    except Exception as e:  # noqa: BLE001
        log('hearth-forge: the painter\'s unwrap left as it is (%s)' % e)
    for key, name in (('delight_model', 'clean'), ('multiview_model', 'paint')):
        try:
            if not isinstance(paint.models[key], _Timed):
                paint.models[key] = _Timed(paint.models[key], name, p)
        except Exception:  # noqa: BLE001
            pass

    def timed(name):
        def run(plain, *a, **kw):
            p.begin(name)
            try:
                return plain(*a, **kw)
            finally:
                p.end_step()
        return run
    try:
        _wrap(paint, 'render_normal_multiview', timed('views'))
        _wrap(paint, 'render_position_multiview', timed('views'))
        _wrap(paint, 'bake_from_multiview', timed('bake'))
        views = len(getattr(paint.config, 'candidate_camera_azims', []) or []) or 6
        count = [0]

        def back(plain, *a, **kw):
            r = plain(*a, **kw)
            count[0] += 1
            p.sub('bake', count[0] % views or views, views)
            return r
        _wrap(paint.render, 'back_project', back)
        _wrap(paint, 'texture_inpaint', timed('inpaint'))
        render = paint.render

        def uv_inpaint(texture, mask):
            import numpy as np
            import hy3dgen.texgen.differentiable_renderer.mesh_render as MR
            tex = texture.cpu().numpy() if hasattr(texture, 'cpu') else np.asarray(texture)
            vtx_pos, pos_idx, vtx_uv, uv_idx = render.get_mesh()
            mvi = MR.meshVerticeInpaint
            mod = sys.modules.get(getattr(mvi, '__module__', '') or '')
            if str(getattr(mod, '__file__', '')).endswith('.py'):
                mvi = lambda t, m, vp, vu, pi, ui: vertex_inpaint(t, m, vp, vu, pi, ui)  # noqa: E731 - the Python copy loops per corner
            tex, mask = mvi(tex, mask, vtx_pos, vtx_uv, pos_idx, uv_idx)
            return inpaint_tiled((tex * 255).astype(np.uint8), mask, progress=p)
        render.uv_inpaint = uv_inpaint
        _wrap(render, 'save_mesh', timed('write'))
    except Exception as e:  # noqa: BLE001
        log('hearth-forge: some of the painter\'s steps left as they are (%s)' % e)
    return info


def main(argv):
    """`forge_texture.py part IN.npz OUT.npz`: one part's unwrap (a program of the unwrap pool)."""
    if len(argv) == 3 and argv[0] == 'part':
        import numpy as np
        with np.load(argv[1]) as z:
            vmap, idx, uv, charts = unwrap_part((z['pos'], z['tri'], float(z['tpu'])))
        tmp = argv[2] + '.tmp.npz'
        np.savez(tmp, vmap=vmap, idx=idx, uv=uv, charts=np.int64(charts))
        os.replace(tmp, argv[2])
        return 0
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
