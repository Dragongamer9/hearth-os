#!/usr/bin/env python3
"""Hearth Forge's Rig it and Animate it (docs/mockups/checklists/forge-rig-animate.md; boards 01-rig, 02-animate and
03-any-body). Built into the app with hearth-forge.py and written next to it.

A made model (its model.glb) gets a skeleton and skin from UniRig (VAST, MIT) or Puppeteer (Seed3D, Apache 2.0), or
both with the better kept, each run by its maker's own code in its own runtime (hearth-forge.py `rig JOBDIR`, inside
the rigger's Python). What they make is then put onto the model itself here, in pure Python (no numpy; it runs in the
service, and its tests run anywhere):

  - the rigger's skin moved onto model.glb's own points (nearest point; the rigger's copy of the mesh is never kept),
    the model's own materials and textures untouched, every point weighted to at most 4 bones;
  - what you asked for: Bones (fewer, usual, more), Skin (stiff, natural, soft), Left and right (mirror, each its
    own), bone names (plain, Mixamo, Unreal), what you told it the body is ("it has 12 legs and a tail");
  - rigged.glb (one skin, joints in the model's own space with no turn of their own, so any engine and the gait engine
    read it the same), rig.json (what was found: the body, the legs, each joint's part, the bones in words) and
    preview-rig.json (each preview point's 4 bones, for the app's skin view and bend test);
  - edits from the viewport (move a joint, add a bone, paint weights, smooth a leg, undo), each kept as a version;
  - its moves: walk-type moves from forge_gait.py for any number of legs, real motion-capture walks put onto
    two-legged bodies (forge_mocap.json: CMU's motion capture, free for any use), and moves from words or a video
    (Wan 2.2 films the model through ComfyUI, then Puppeteer fits the rig to the film); animated.glb with every move
    named (Idle, Walk, Run, Turn left…) and moves.json (each move as the app plays it, the feet down in each frame).

  forge_rig.py finish MADEDIR             rig.json etc. again from the rigger's own result (the choices changed)
  forge_rig.py animate MADEDIR            animated.glb and moves.json from moves-ask.json
  forge_rig.py edit MADEDIR EDIT.json     one edit
  forge_rig.py hints "it has 12 legs"     what the words say the body is
"""
import json
import math
import os
import re
import shutil
import struct
import sys
import threading
import time

HERE = os.path.dirname(os.path.realpath(__file__))


def _gait():
    import importlib.util
    spec = importlib.util.spec_from_file_location('forge_gait', os.path.join(HERE, 'forge_gait.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


G = _gait()
Fail = G.Fail


def read_json(p, default):
    try:
        with open(p, encoding='utf-8') as f:
            v = json.load(f)
        return v if isinstance(v, type(default)) else default
    except (OSError, ValueError):
        return default


def write_json(p, v):
    """Whole and atomically, the old one kept as .bak. The temporary file is this writer's own: two at once (a rig
    job finishing while a move is made) shared one name, and the second found it already moved into place
    (FileNotFoundError; test_rig_job_then_its_moves failed in CI on Dec 5, 2026)."""
    tmp = '%s.%d.%d.part' % (p, os.getpid(), threading.get_ident())
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(v, f, separators=(',', ':'), ensure_ascii=False)
        f.flush()
        os.fsync(f.fileno())
    if os.path.exists(p):
        try:
            shutil.copy2(p, p + '.bak')
        except OSError:
            pass
    os.replace(tmp, p)


# ------------------------------------------------------------------ glTF: reading and writing accessors

FMT = {5120: 'b', 5121: 'B', 5122: 'h', 5123: 'H', 5125: 'I', 5126: 'f'}
NCOMP = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}
NORM = {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}


def acc(js, bn, i):
    """An accessor as a list of tuples (normalised integers made floats)."""
    a = js['accessors'][i]
    n = NCOMP[a['type']]
    ct = a['componentType']
    out_n = a['count']
    if 'bufferView' not in a:
        return [tuple([0] * n) for _ in range(out_n)]
    v = js['bufferViews'][a['bufferView']]
    off = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    size = struct.calcsize('<' + FMT[ct])
    stride = v.get('byteStride') or size * n
    out = []
    if stride == size * n:
        flat = struct.unpack_from('<%d%s' % (out_n * n, FMT[ct]), bn, off)
        out = [flat[k * n:(k + 1) * n] for k in range(out_n)]
    else:
        for k in range(out_n):
            out.append(struct.unpack_from('<%d%s' % (n, FMT[ct]), bn, off + k * stride))
    if a.get('normalized') and ct in NORM:
        d = NORM[ct]
        out = [tuple(max(-1.0, x / d) for x in t) for t in out]
    return out


def put(js, bn, values, kind, ct=5126, minmax=False, target=None):
    """Values appended as an accessor; its index."""
    n = NCOMP[kind]
    while len(bn) % 4:
        bn.append(0)
    off = len(bn)
    flat = [x for v in values for x in (v if isinstance(v, (tuple, list)) else (v,))]
    bn += struct.pack('<%d%s' % (len(flat), FMT[ct]), *flat)
    bv = {'buffer': 0, 'byteOffset': off, 'byteLength': len(bn) - off}
    if target:
        bv['target'] = target
    js.setdefault('bufferViews', []).append(bv)
    a = {'bufferView': len(js['bufferViews']) - 1, 'componentType': ct, 'count': len(values), 'type': kind}
    if minmax and values:
        cols = list(zip(*values))
        a['min'] = [min(c) for c in cols]
        a['max'] = [max(c) for c in cols]
    js.setdefault('accessors', []).append(a)
    return len(js['accessors']) - 1


def ident():
    return [[1.0 if r == c else 0.0 for c in range(4)] for r in range(4)]


def node_mat(nd):
    if 'matrix' in nd:
        m = nd['matrix']
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    return G.mat_from_trs(nd.get('translation') or (0, 0, 0), nd.get('rotation') or (0, 0, 0, 1), nd.get('scale') or (1, 1, 1))


def world_mats(js):
    """Every node's world matrix (row-major 4x4), and each node's parent."""
    nodes = js.get('nodes') or []
    parent = {}
    for i, nd in enumerate(nodes):
        for c in nd.get('children') or []:
            parent[c] = i
    out = {}

    def w(i):
        if i in out:
            return out[i]
        m = node_mat(nodes[i])
        if i in parent:
            m = G.mmul(w(parent[i]), m)
        out[i] = m
        return m
    for i in range(len(nodes)):
        w(i)
    return out, parent


def xform(m, p):
    return (m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3], m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3])


def xdir(m, p):
    return G.norm((m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2], m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2], m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2]))


def scene_instances(js):
    """The mesh nodes, in the order make_preview walks them (the scene's nodes, depth first), each with its world
    matrix: [(node, matrix)]."""
    nodes = js.get('nodes') or []
    scene = (js.get('scenes') or [{'nodes': list(range(len(nodes)))}])[js.get('scene', 0)]
    out = []

    def walk(i, m):
        nd = nodes[i]
        m = G.mmul(m, node_mat(nd))
        if 'mesh' in nd:
            out.append((i, m))
        for c in nd.get('children') or []:
            walk(c, m)
    for i in scene.get('nodes') or []:
        walk(i, ident())
    return out


def model_points(js, bn):
    """Every triangle primitive's points in the world, one after another as make_preview counts them, the triangles
    over them, and each primitive's place: (verts, tris, blocks [(node, prim index, start, count)])."""
    verts, tris, blocks = [], [], []
    for ni, m in scene_instances(js):
        mesh = js['meshes'][js['nodes'][ni]['mesh']]
        for pi, prim in enumerate(mesh['primitives']):
            if prim.get('mode', 4) != 4:
                continue
            pos = acc(js, bn, prim['attributes']['POSITION'])
            base = len(verts)
            verts.extend(xform(m, p) for p in pos)
            idx = [i[0] for i in acc(js, bn, prim['indices'])] if 'indices' in prim else list(range(len(pos)))
            for k in range(0, len(idx) - 2, 3):
                tris.append((base + idx[k], base + idx[k + 1], base + idx[k + 2]))
            blocks.append((ni, pi, base, len(pos)))
    return verts, tris, blocks


def preview_points(tris, max_faces=14000):
    """The points make_preview keeps, in its order (preview.json's v): the same faces picked the same way."""
    keep = tris if len(tris) <= max_faces else [tris[int(i * len(tris) / max_faces)] for i in range(max_faces)]
    return sorted({i for f in keep for i in f})


# ------------------------------------------------------------------ nearest points (a grid; no numpy)


class Near:
    def __init__(self, pts):
        self.pts = pts
        lo = [min(p[i] for p in pts) for i in range(3)]
        hi = [max(p[i] for p in pts) for i in range(3)]
        span = max(max(hi[i] - lo[i] for i in range(3)), 1e-9)
        self.cell = span / max(4.0, len(pts) ** (1.0 / 3.0))
        self.lo = lo
        self.g = {}
        for k, p in enumerate(pts):
            self.g.setdefault(self.key(p), []).append(k)

    def key(self, p):
        c = self.cell
        return (int((p[0] - self.lo[0]) // c), int((p[1] - self.lo[1]) // c), int((p[2] - self.lo[2]) // c))

    def find(self, p):
        kx, ky, kz = self.key(p)
        best, bd = -1, float('inf')
        for r in range(0, 64):
            for dx in range(-r, r + 1):
                for dy in range(-r, r + 1):
                    for dz in range(-r, r + 1):
                        if max(abs(dx), abs(dy), abs(dz)) != r:
                            continue
                        for k in self.g.get((kx + dx, ky + dy, kz + dz), ()):
                            q = self.pts[k]
                            d = (q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2 + (q[2] - p[2]) ** 2
                            if d < bd:
                                best, bd = k, d
            if best >= 0 and (r * self.cell) ** 2 >= bd:
                return best
        return best

    def within(self, p, rad):
        c = self.cell
        n = int(rad // c) + 1
        kx, ky, kz = self.key(p)
        out = []
        r2 = rad * rad
        for dx in range(-n, n + 1):
            for dy in range(-n, n + 1):
                for dz in range(-n, n + 1):
                    for k in self.g.get((kx + dx, ky + dy, kz + dz), ()):
                        q = self.pts[k]
                        d = (q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2 + (q[2] - p[2]) ** 2
                        if d <= r2:
                            out.append((k, math.sqrt(d)))
        return out


def bbox(pts):
    lo = [min(p[i] for p in pts) for i in range(3)]
    hi = [max(p[i] for p in pts) for i in range(3)]
    return lo, hi


def aligner(src, dst):
    """The rigger's copy of the model onto the model's own place and size (when a rigger moved or scaled it): a
    function from its space to the model's."""
    (sl, sh), (dl, dh) = bbox(src), bbox(dst)
    se = max(sh[i] - sl[i] for i in range(3))
    de = max(dh[i] - dl[i] for i in range(3))
    sc = [(sl[i] + sh[i]) / 2 for i in range(3)]
    dc = [(dl[i] + dh[i]) / 2 for i in range(3)]
    k = de / se if se > 1e-9 else 1.0
    if abs(k - 1.0) < 0.02 and max(abs(sc[i] - dc[i]) for i in range(3)) < 0.02 * de:
        return lambda p: tuple(p)
    return lambda p: tuple(dc[i] + (p[i] - sc[i]) * k for i in range(3))


# ------------------------------------------------------------------ a rig: joints, and each point's 4 bones


class Rig:
    """Joints (names, parents, places in the model's space) and each of the model's points' bones and weights."""

    def __init__(self, names, parent, pos, vj, vw):
        self.names, self.parent, self.pos, self.vj, self.vw = list(names), list(parent), [tuple(p) for p in pos], vj, vw

    def children(self, j):
        return [k for k, p in enumerate(self.parent) if p == j]

    def roots(self):
        return [k for k, p in enumerate(self.parent) if p < 0]

    def copy(self):
        return Rig(self.names, self.parent, self.pos, [list(x) for x in self.vj], [list(x) for x in self.vw])


def top4(pairs):
    """{joint: weight} → the 4 heaviest, adding up to 1."""
    items = sorted(((j, w) for j, w in pairs.items() if w > 1e-6), key=lambda x: -x[1])[:4]
    s = sum(w for _, w in items)
    if s <= 0:
        return [0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]
    js = [j for j, _ in items] + [0] * (4 - len(items))
    ws = [w / s for _, w in items] + [0.0] * (4 - len(items))
    return js, ws


def read_skinned(path):
    """Any rigger's skinned .glb: its joints (world places, tree, names) and its own points at rest with their
    bones (each point placed by its skin, so it's right whatever turns the rigger gave its joints)."""
    js, bn = G.glb_read(path)
    skins = js.get('skins') or []
    if not skins:
        raise Fail('the rigger made no skin')
    sk = skins[0]
    joints = list(sk['joints'])
    W, parent = world_mats(js)
    ibm = acc(js, bn, sk['inverseBindMatrices']) if 'inverseBindMatrices' in sk else [tuple(1.0 if r == c else 0.0 for c in range(4) for r in range(4))] * len(joints)
    ibm = [[[m[c * 4 + r] for c in range(4)] for r in range(4)] for m in ibm]
    jm = [G.mmul(W[j], ibm[k]) for k, j in enumerate(joints)]
    jset = {j: k for k, j in enumerate(joints)}
    par = []
    for j in joints:
        p = parent.get(j)
        while p is not None and p not in jset:
            p = parent.get(p)
        par.append(jset[p] if p is not None else -1)
    pos = [(W[j][0][3], W[j][1][3], W[j][2][3]) for j in joints]
    names = [(js['nodes'][j].get('name') or 'joint %d' % k) for k, j in enumerate(joints)]
    pts, vj, vw = [], [], []
    for ni, nd in enumerate(js.get('nodes') or []):
        if 'mesh' not in nd or nd.get('skin') != 0:
            continue
        for prim in js['meshes'][nd['mesh']]['primitives']:
            a = prim['attributes']
            if 'JOINTS_0' not in a or 'WEIGHTS_0' not in a:
                continue
            P = acc(js, bn, a['POSITION'])
            J = acc(js, bn, a['JOINTS_0'])
            Wt = acc(js, bn, a['WEIGHTS_0'])
            for p, jj, ww in zip(P, J, Wt):
                s = sum(ww) or 1.0
                x = [0.0, 0.0, 0.0]
                d = {}
                for k in range(4):
                    if ww[k] <= 0:
                        continue
                    q = xform(jm[int(jj[k])], p)
                    for c in range(3):
                        x[c] += q[c] * ww[k] / s
                    d[int(jj[k])] = d.get(int(jj[k]), 0.0) + ww[k]
                pts.append(tuple(x))
                a4, b4 = top4(d)
                vj.append(a4)
                vw.append(b4)
    if not pts:
        raise Fail('the rigger\'s skin has no points')
    # one root (a skeleton with several is given one under them all)
    roots = [k for k, p in enumerate(par) if p < 0]
    if len(roots) > 1:
        c = tuple(sum(pos[r][i] for r in roots) / len(roots) for i in range(3))
        names.append('root')
        pos.append(c)
        par.append(-1)
        for r in roots:
            par[r] = len(names) - 1
    return names, par, pos, pts, vj, vw


def rig_from_rigger(model_glb, rigged_glb):
    """The rigger's result put onto the model's own points (nearest point after lining the two up)."""
    js, bn = G.glb_read(model_glb)
    verts, tris, _ = model_points(js, bn)
    if not verts:
        raise Fail('the model has no points')
    names, par, pos, pts, vj, vw = read_skinned(rigged_glb)
    f = aligner(pts, verts)
    pts = [f(p) for p in pts]
    pos = [f(p) for p in pos]
    near = Near(pts)
    oj, ow = [], []
    for v in verts:
        k = near.find(v)
        oj.append(list(vj[k]))
        ow.append(list(vw[k]))
    return Rig(names, par, pos, oj, ow), verts, tris


# Puppeteer's rig.txt (RigNet's format): joints NAME x y z / root NAME / skin VERTEX NAME W … / hier PARENT CHILD

def rig_txt_read(path):
    names, pos, par, skin, root = [], [], {}, {}, None
    idx = {}
    with open(path, encoding='utf-8', errors='replace') as f:
        for line in f:
            p = line.split()
            if not p:
                continue
            if p[0] == 'joints' and len(p) >= 5:
                idx[p[1]] = len(names)
                names.append(p[1])
                pos.append((float(p[2]), float(p[3]), float(p[4])))
            elif p[0] == 'root' and len(p) >= 2:
                root = p[1]
            elif p[0] == 'hier' and len(p) >= 3:
                par[p[2]] = p[1]
            elif p[0] == 'skin' and len(p) >= 4:
                d = {}
                for k in range(2, len(p) - 1, 2):
                    if p[k] in idx:
                        d[idx[p[k]]] = d.get(idx[p[k]], 0.0) + float(p[k + 1])
                skin[int(p[1])] = d
    parent = [idx[par[n]] if n in par and par[n] in idx else -1 for n in names]
    return names, parent, pos, skin


def rig_txt_write(path, rig, verts=None):
    with open(path, 'w', encoding='utf-8') as f:
        safe = [re.sub(r'\s+', '_', n) or 'joint%d' % k for k, n in enumerate(rig.names)]
        for n, p in zip(safe, rig.pos):
            f.write('joints %s %.6f %.6f %.6f\n' % (n, p[0], p[1], p[2]))
        r = rig.roots()
        if r:
            f.write('root %s\n' % safe[r[0]])
        if verts is not None:
            for v, (jj, ww) in enumerate(zip(rig.vj, rig.vw)):
                parts = ['%s %.4f' % (safe[j], w) for j, w in zip(jj, ww) if w > 0]
                f.write('skin %d %s\n' % (v, ' '.join(parts)))
        for k, p in enumerate(rig.parent):
            if p >= 0:
                f.write('hier %s %s\n' % (safe[p], safe[k]))


def rig_from_txt(model_glb, rig_txt):
    """Puppeteer's rig.txt over the .obj written from model.glb (export_obj: the same points, in the same order)."""
    js, bn = G.glb_read(model_glb)
    verts, tris, _ = model_points(js, bn)
    names, parent, pos, skin = rig_txt_read(rig_txt)
    if not names:
        raise Fail('Puppeteer made no skeleton')
    vj, vw = [], []
    for v in range(len(verts)):
        a, b = top4(skin.get(v) or {0: 1.0})
        vj.append(a)
        vw.append(b)
    roots = [k for k, p in enumerate(parent) if p < 0]
    if len(roots) > 1:
        c = tuple(sum(pos[r][i] for r in roots) / len(roots) for i in range(3))
        names.append('root')
        pos.append(c)
        parent.append(-1)
        for r in roots:
            parent[r] = len(names) - 1
    return Rig(names, parent, pos, vj, vw), verts, tris


def export_obj(model_glb, out):
    """model.glb's points and triangles as an .obj (Puppeteer's input), in the order the skin is counted."""
    js, bn = G.glb_read(model_glb)
    verts, tris, _ = model_points(js, bn)
    with open(out, 'w') as f:
        for v in verts:
            f.write('v %.6f %.6f %.6f\n' % v)
        for t in tris:
            f.write('f %d %d %d\n' % (t[0] + 1, t[1] + 1, t[2] + 1))
    return len(verts)


# ------------------------------------------------------------------ the skeleton as the gait engine reads it


def skeleton_js(rig):
    nodes = []
    for k, (n, p) in enumerate(zip(rig.names, rig.pos)):
        q = rig.pos[rig.parent[k]] if rig.parent[k] >= 0 else (0.0, 0.0, 0.0)
        nodes.append({'name': n, 'translation': [p[0] - q[0], p[1] - q[1], p[2] - q[2]]})
    for k, p in enumerate(rig.parent):
        if p >= 0:
            nodes[p].setdefault('children', []).append(k)
    return {'asset': {'version': '2.0'}, 'nodes': nodes, 'skins': [{'joints': list(range(len(nodes)))}],
            'scenes': [{'nodes': rig.roots()}], 'scene': 0}


def body_of(rig, hints=None):
    sk = G.Skeleton(skeleton_js(rig))
    return sk, G.body(sk, hints)


# ------------------------------------------------------------------ what you asked for: bones, skin, mirror, names


def chain_joints(rig):
    """Joints in the middle of a chain (one child, a parent): the ones Fewer can fold into their parent."""
    return [k for k in range(len(rig.names)) if rig.parent[k] >= 0 and len(rig.children(k)) == 1 and len(rig.children(rig.parent[k])) == 1]


def remove_joint(rig, j):
    """A joint folded into its parent: its weight goes to the parent, its children hang from the parent."""
    p = rig.parent[j]
    if p < 0:
        return
    for c in rig.children(j):
        rig.parent[c] = p
    for v in range(len(rig.vj)):
        d = {}
        for a, w in zip(rig.vj[v], rig.vw[v]):
            a = p if a == j else a
            d[a] = d.get(a, 0.0) + w
        rig.vj[v], rig.vw[v] = top4(d)
    del rig.names[j], rig.pos[j], rig.parent[j]
    rig.parent = [x - 1 if x > j else x for x in rig.parent]
    for v in range(len(rig.vj)):
        rig.vj[v] = [x - 1 if x > j else x for x in rig.vj[v]]


def fewer(rig):
    """Bones: Fewer: every other joint in the middle of a long chain folded into its parent."""
    seen = set()
    for j in sorted(chain_joints(rig), reverse=True):
        if j in seen or rig.parent[j] in seen:
            continue
        # keep short chains as they are (a leg's knee stays)
        depth, k = 0, j
        while k >= 0 and len(rig.children(k)) <= 1:
            depth += 1
            k = rig.parent[k]
        if depth >= 4:
            seen.add(j)
    # short end bones (a toe, a jaw, a head's top) fold into their parent too
    lens = [G.length(G.sub(rig.pos[k], rig.pos[p])) for k, p in enumerate(rig.parent) if p >= 0]
    avg = sum(lens) / len(lens) if lens else 0.0
    for k, p in enumerate(rig.parent):
        if p >= 0 and not rig.children(k) and len(rig.children(p)) >= 1 and G.length(G.sub(rig.pos[k], rig.pos[p])) < 0.5 * avg and rig.parent[p] >= 0:
            seen.add(k)
    for j in sorted(seen, reverse=True):
        remove_joint(rig, j)


def more(rig, verts):
    """Bones: More: the long bones of the spine, tail and neck split in two, each point's weight shared along it."""
    lens = []
    for k, p in enumerate(rig.parent):
        if p >= 0:
            lens.append(G.length(G.sub(rig.pos[k], rig.pos[p])))
    if not lens:
        return
    avg = sum(lens) / len(lens)
    split = [k for k, p in enumerate(rig.parent) if p >= 0 and len(rig.children(p)) <= 2 and G.length(G.sub(rig.pos[k], rig.pos[p])) > 1.15 * avg]
    for k in split:
        p = rig.parent[k]
        a, b = rig.pos[p], rig.pos[k]
        mid = tuple((a[i] + b[i]) / 2 for i in range(3))
        n = len(rig.names)
        rig.names.append('%s mid' % rig.names[p])
        rig.pos.append(mid)
        rig.parent.append(p)
        rig.parent[k] = n
        ab = G.sub(b, a)
        L2 = max(G.dot(ab, ab), 1e-12)
        for v in range(len(rig.vj)):
            if p not in rig.vj[v]:
                continue
            d = dict(zip(rig.vj[v], rig.vw[v]))
            t = G.dot(G.sub(verts[v], a), ab) / L2
            if t <= 0.25:
                continue
            s = min(1.0, (t - 0.25) / 0.5)
            w = d.pop(p, 0.0)
            d[p] = w * (1 - s)
            d[n] = d.get(n, 0.0) + w * s
            rig.vj[v], rig.vw[v] = top4(d)


def neighbours(n, tris):
    nb = [set() for _ in range(n)]
    for a, b, c in tris:
        nb[a].update((b, c))
        nb[b].update((a, c))
        nb[c].update((a, b))
    return nb


def smooth(rig, nb, rounds=2, only=None, keep=0.5):
    """Each point's weights mixed with its neighbours' (Soft, Smooth this leg)."""
    for _ in range(rounds):
        nj, nw = [], []
        for v in range(len(rig.vj)):
            if only is not None and v not in only:
                nj.append(rig.vj[v])
                nw.append(rig.vw[v])
                continue
            d = {}
            for a, w in zip(rig.vj[v], rig.vw[v]):
                d[a] = d.get(a, 0.0) + keep * w
            ns = nb[v]
            if ns:
                k = (1 - keep) / len(ns)
                for u in ns:
                    for a, w in zip(rig.vj[u], rig.vw[u]):
                        d[a] = d.get(a, 0.0) + k * w
            a4, b4 = top4(d)
            nj.append(a4)
            nw.append(b4)
        rig.vj, rig.vw = nj, nw


def stiffen(rig):
    """Skin: Stiff: each point follows its strongest bone more."""
    for v in range(len(rig.vj)):
        d = {}
        for a, w in zip(rig.vj[v], rig.vw[v]):
            d[a] = d.get(a, 0.0) + w ** 3
        rig.vj[v], rig.vw[v] = top4(d)


def even(verts, side, refl, size):
    """Whether the body really is the same left and right. One caught mid-stride, its head turned or its tail to one side
    isn't: mirroring its skin tied paws and ears to the wrong bones (a wolf, Dec 23, 2026)."""
    lv = [v for v in verts if side(v) >= 0]
    rv = [v for v in verts if side(v) < 0]
    if not lv or not rv:
        return False
    near = Near(lv)
    some = rv[::max(1, len(rv) // 400)]
    far = sorted(G.length(G.sub(lv[near.find(refl(v))], refl(v))) for v in some)
    return far[len(far) * 3 // 4] < 0.03 * size


def tidy(rig, verts, size, tris=()):
    """Points tied to a bone far from them, when others are close by, let go of it; and islands of a bone's skin away
    from the rest of it (an ear's tip tied to a front leg, a wolf, Dec 23, 2026) take the bones of the skin around
    them. Both stretched as it moved. How many points changed."""
    kids = {j: rig.children(j) for j in range(len(rig.pos))}

    def off(v, j):
        best = G.length(G.sub(v, rig.pos[j]))
        for k in kids[j]:
            ab = G.sub(rig.pos[k], rig.pos[j])
            t = max(0.0, min(1.0, G.dot(G.sub(v, rig.pos[j]), ab) / max(G.dot(ab, ab), 1e-12)))
            best = min(best, G.length(G.sub(v, G.add(rig.pos[j], G.mul(ab, t)))))
        return best
    n = 0
    for i, v in enumerate(verts):
        mine = [(a, w, off(v, a)) for a, w in zip(rig.vj[i], rig.vw[i]) if w > 1e-6]
        if not mine or max(x[2] for x in mine) < 0.06 * size:
            continue
        near = min((off(v, j), j) for j in range(len(rig.pos)))
        keep = {a: w for a, w, d in mine if d <= 2 * near[0] + 0.06 * size}
        if len(keep) < len(mine):
            rig.vj[i], rig.vw[i] = top4(keep or {near[1]: 1.0})
            n += 1
    if not tris:
        return n
    # one point per place (a picture's seams split them), and who is beside whom
    at, first = [], {}
    for v in verts:
        at.append(first.setdefault(tuple(round(x / size, 5) for x in v), len(first)))
    beside = [set() for _ in first]
    for a, b, c in tris:
        a, b, c = at[a], at[b], at[c]
        beside[a].update((b, c))
        beside[b].update((a, c))
        beside[c].update((a, b))
    skin = [None] * len(first)
    for i, k in enumerate(at):
        if skin[k] is None:
            skin[k] = {a: w for a, w in zip(rig.vj[i], rig.vw[i]) if w > 1e-6}
    lead = [max(d, key=d.get) if d else -1 for d in skin]
    seen, parts = [False] * len(first), {}
    for k0 in range(len(first)):
        if seen[k0]:
            continue
        seen[k0], part, stack = True, [], [k0]
        while stack:
            k = stack.pop()
            part.append(k)
            for u in beside[k]:
                if not seen[u] and lead[u] == lead[k0]:
                    seen[u] = True
                    stack.append(u)
        parts.setdefault(lead[k0], []).append(part)
    lost = set()
    for ps in parts.values():
        most = max(len(p) for p in ps)
        for p in ps:
            if len(p) < 0.25 * most and any(u not in p for k in p for u in beside[k]):
                lost.update(p)
    moved = set(lost)
    while lost:
        edge = {k: [u for u in beside[k] if u not in lost] for k in lost}
        edge = {k: us for k, us in edge.items() if us}
        if not edge:
            break
        for k, us in edge.items():
            d = {}
            for u in us:
                for a, w in skin[u].items():
                    d[a] = d.get(a, 0.0) + w
            js, ws = top4(d)
            skin[k] = {a: w for a, w in zip(js, ws) if w > 0}
        lost -= set(edge)
    for i, k in enumerate(at):
        if k in moved:
            rig.vj[i], rig.vw[i] = top4(skin[k])
            n += 1
    return n


def legs_let_go(rig, verts, bd):
    """Skin well above a leg and far from its bones (a head over a front leg, on a skeleton with no neck) goes with the
    body the leg joins, not the leg: a wolf's ear shot forward with each step."""
    size, over = bd['size'], {}
    for l in bd['legs']:
        up = rig.parent[l['chain'][0]]
        if up >= 0:
            pts = [rig.pos[j] for j in l['chain']]
            for j in l['chain']:
                over[j] = (up, pts)
    for i, v in enumerate(verts):
        d, hit = {}, False
        for a, w in zip(rig.vj[i], rig.vw[i]):
            if a in over and w > 0 and v[1] > over[a][1][0][1] + 0.1 * size:
                up, pts = over[a]
                near = min(G.length(G.sub(v, G.add(p, G.mul(G.sub(q, p), t / 4.0)))) for p, q in zip(pts, pts[1:] or pts) for t in range(5))
                if near > 0.15 * size:
                    a, hit = up, True
            d[a] = d.get(a, 0.0) + w
        if hit:
            rig.vj[i], rig.vw[i] = top4(d)


def mirror(rig, verts, sk, bd):
    """Left and right: Mirror: each joint on one side placed as the other side's reflection, and each point on the
    right weighted as its reflection on the left is (so both sides bend the same)."""
    left = bd['left']
    c = sk.wp[bd['root']]
    side = lambda p: G.dot(G.sub(p, c), left)

    def refl(p):
        s = side(p)
        return G.sub(p, G.mul(left, 2 * s))
    size = bd['size']
    pairs = {}
    if not even(verts, side, refl, size):
        return pairs
    lj = [k for k in range(len(rig.pos)) if side(rig.pos[k]) > 0.02 * size]
    rj = [k for k in range(len(rig.pos)) if side(rig.pos[k]) < -0.02 * size]
    for a in lj:
        if not rj:
            break
        ra = refl(rig.pos[a])
        b = min(rj, key=lambda k: G.length(G.sub(rig.pos[k], ra)))
        if G.length(G.sub(rig.pos[b], ra)) < 0.15 * size:
            pairs[a], pairs[b] = b, a
    for a, b in list(pairs.items()):
        if a in lj:
            m = tuple((rig.pos[a][i] + refl(rig.pos[b])[i]) / 2 for i in range(3))
            rig.pos[a] = m
            rig.pos[b] = refl(m)
    # joints on the middle line stay on it
    for k in range(len(rig.pos)):
        if k not in pairs and abs(side(rig.pos[k])) <= 0.02 * size:
            rig.pos[k] = G.sub(rig.pos[k], G.mul(left, side(rig.pos[k])))
    lv = [v for v in range(len(verts)) if side(verts[v]) >= 0]
    if not lv:
        return pairs
    near = Near([verts[v] for v in lv])
    for v in range(len(verts)):
        if side(verts[v]) >= 0:
            continue
        u = lv[near.find(refl(verts[v]))]
        d = {}
        for a, w in zip(rig.vj[u], rig.vw[u]):
            a = pairs.get(a, a)
            d[a] = d.get(a, 0.0) + w
        rig.vj[v], rig.vw[v] = top4(d)
    return pairs


LEG_PARTS = {1: ['foot'], 2: ['hip', 'foot'], 3: ['hip', 'knee', 'foot'], 4: ['hip', 'knee', 'ankle', 'foot'], 5: ['hip', 'thigh', 'knee', 'ankle', 'foot']}
ARM_PARTS = {1: ['hand'], 2: ['shoulder', 'hand'], 3: ['shoulder', 'elbow', 'hand'], 4: ['shoulder', 'elbow', 'wrist', 'hand']}
WING_PARTS = {1: ['tip'], 2: ['root', 'tip'], 3: ['root', 'middle', 'tip']}


def parts_for(table, n):
    if n in table:
        return table[n]
    base = table[max(table)]
    return base[:1] + ['%s %d' % (base[1], i) for i in range(1, n - 1)] + base[-1:]


def roles(rig, sk, bd):
    """Each joint's part of the body: (kind, limb name, part)."""
    out = [('other', '', '') for _ in rig.names]
    roots = set(rig.roots())
    n = 0
    for j in bd['spine']:
        if j in roots:
            continue
        n += 1
        out[j] = ('spine', '', 'spine %d' % n)
    head, tail = bd.get('head'), bd.get('tail')
    sp = bd['spine']
    if head is not None and len(sp) >= 2:
        # the head end: the spine past the front legs' base, and what hangs off it that isn't a limb (a jaw)
        hi = sp.index(head)
        step = 1 if hi == len(sp) - 1 else -1
        legs_base = [l['chain'][0] for l in bd['legs'] + bd['arms']]
        bases = [sp.index(rig.parent[b]) for b in legs_base if rig.parent[b] in sp]
        front = (max(bases) if step == 1 else min(bases)) if bases else (len(sp) - 2 if step == 1 else 1)
        hj = [sp[k] for k in (range(front + 1, len(sp)) if step == 1 else range(front - 1, -1, -1))]
        for n, j in enumerate(hj):
            out[j] = ('head' if j == head else 'neck', '', 'head' if j == head else ('neck' if n == 0 else 'neck %d' % (n + 1)))
        for c in rig.children(head):
            if out[c][0] == 'other':
                out[c] = ('jaw', '', 'jaw')
        # a head that is the skeleton's very end (a person's head top): its parent is the head
        p = rig.parent[head]
        if not rig.children(head) and p >= 0 and out[p][0] in ('neck', 'spine'):
            out[p] = ('head', '', 'head')
            out[head] = ('head', '', 'head top')
    if tail is not None and len(sp) >= 2:
        ti = sp.index(tail)
        step = -1 if ti == 0 else 1
        bases = [sp.index(rig.parent[l['chain'][0]]) for l in bd['legs'] if rig.parent[l['chain'][0]] in sp]
        back = (min(bases) if step == -1 else max(bases)) if bases else (1 if step == -1 else len(sp) - 2)
        tj = [sp[k] for k in (range(back - 1, -1, -1) if step == -1 else range(back + 1, len(sp)))]
        for n, j in enumerate(tj):
            out[j] = ('tail', '', 'tail %d' % (n + 1))
    for kind, lst, table in (('leg', bd['legs'], LEG_PARTS), ('arm', bd['arms'], ARM_PARTS), ('wing', bd['wings'], WING_PARTS)):
        per = {}
        for l in lst:
            per.setdefault(l['side'], []).append(l)
        even = len(per.get('left', [])) == len(per.get('right', []))
        if not even:
            # not in pairs (a tendril's ring of arms): numbered all together
            per = {'': sorted(lst, key=lambda l: math.atan2(sk.wp[l['chain'][-1]][1] - sk.wp[l['chain'][0]][1], G.dot(G.sub(sk.wp[l['chain'][-1]], sk.wp[l['chain'][0]]), bd['left'])))}
        for side, ls in per.items():
            if even:
                ls.sort(key=lambda l: l.get('index', 0) if kind == 'leg' else l['along'])
            for n, l in enumerate(ls):
                name = ('%s %d' % (side.capitalize(), n + 1)) if side else '%s %d' % (kind.capitalize(), n + 1)
                pts = parts_for(table, len(l['chain']))
                for j, part in zip(l['chain'], pts):
                    out[j] = (kind, name, part)
    for r in rig.roots():
        out[r] = ('root', '', 'root')
    return out


MIXAMO = {'hip': 'UpLeg', 'thigh': 'UpLeg', 'knee': 'Leg', 'ankle': 'Foot', 'foot': 'Foot', 'toe': 'ToeBase', 'shoulder': 'Arm', 'elbow': 'ForeArm', 'wrist': 'Hand', 'hand': 'Hand'}
UNREAL = {'hip': 'thigh', 'thigh': 'thigh', 'knee': 'calf', 'ankle': 'foot', 'foot': 'foot', 'toe': 'ball', 'shoulder': 'upperarm', 'elbow': 'lowerarm', 'wrist': 'hand', 'hand': 'hand'}


def bone_names(rl, scheme, n_legs):
    """Bone names: plain (Left leg 3 knee), Mixamo (mixamorig:LeftLeg) or Unreal (calf_l): two-legged bodies get the
    scheme's own names; more legs are numbered."""
    out, used = [], {}
    ankles = {limb for kind, limb, part in rl if part == 'ankle'}
    for kind, limb, part in rl:
        side = limb.split(' ')[0].lower() if limb else ''
        if side not in ('left', 'right'):
            side = ''
        num = limb.split(' ')[1] if limb and ' ' in limb else ''
        if part == 'foot' and limb in ankles:
            part = 'toe'
        if kind == 'head' and part == 'head top':
            kind, part = 'headtop', 'head top'
        if scheme == 'mixamo':
            if kind == 'root':
                nm = 'mixamorig:Hips'
            elif kind == 'spine':
                k = int(part.split()[-1]) - 1
                nm = 'mixamorig:Spine' + (str(k) if k else '')
            elif kind in ('neck', 'head', 'jaw', 'headtop'):
                nm = 'mixamorig:' + {'neck': 'Neck', 'head': 'Head', 'jaw': 'Jaw', 'headtop': 'HeadTop_End'}[kind] + (part.split()[-1] if part.startswith('neck ') else '')
            elif kind in ('leg', 'arm'):
                base = MIXAMO.get(part.split()[0], part.title().replace(' ', ''))
                extra = '' if (kind == 'leg' and n_legs <= 2) or (kind == 'arm' and num == '1') else '_' + num
                nm = 'mixamorig:%s%s%s' % (side.capitalize(), base, extra if side else '_' + num)
            elif kind == 'tail':
                nm = 'mixamorig:Tail' + part.split()[-1]
            elif kind == 'wing':
                nm = 'mixamorig:%sWing%s%s' % (side.capitalize(), part.title().replace(' ', ''), num)
            else:
                nm = 'mixamorig:Bone'
        elif scheme == 'unreal':
            if kind == 'root':
                nm = 'pelvis'
            elif kind == 'spine':
                nm = 'spine_%02d' % int(part.split()[-1])
            elif kind == 'neck':
                nm = 'neck_%02d' % (int(part.split()[-1]) if part != 'neck' else 1)
            elif kind in ('head', 'jaw'):
                nm = kind
            elif kind == 'headtop':
                nm = 'head_end'
            elif kind in ('leg', 'arm'):
                base = UNREAL.get(part.split()[0], part.replace(' ', '_'))
                extra = '' if (kind == 'leg' and n_legs <= 2) or (kind == 'arm' and num == '1') else '_%02d' % int(num)
                nm = '%s_%s%s' % (base, side[:1], extra) if side else '%s_%02d' % (base, int(num))
            elif kind == 'tail':
                nm = 'tail_%02d' % int(part.split()[-1])
            elif kind == 'wing':
                nm = 'wing_%s_%s_%02d' % (part.replace(' ', '_'), side[:1], int(num))
            else:
                nm = 'bone'
        else:
            if kind in ('leg', 'arm', 'wing'):
                nm = ('%s %s %s %s' % (side.capitalize(), kind, num, part)) if side else '%s %s %s' % (kind.capitalize(), num, part)
            elif kind == 'headtop':
                nm = 'Head top'
            elif kind == 'other':
                nm = 'bone'
            else:
                nm = part[:1].upper() + part[1:]
        k = used.get(nm, 0)
        used[nm] = k + 1
        out.append(nm if k == 0 else '%s %d' % (nm, k + 1))
    return out


# ------------------------------------------------------------------ rigged.glb: the model with its skin


def write_rigged(model_glb, rig, out, anims=None):
    """The model's own meshes (moved into the world, so the skin's rest is the model as it stands), each point's 4
    bones, the joints (no turn of their own) and one skin; animations when given ([(name, times, rot{joint: quats},
    root translations, extras)])."""
    js, bn = G.glb_read(model_glb)
    blocks = []
    verts = 0
    meshes = []
    mesh_nodes = []
    for ni, m in scene_instances(js):
        nd = js['nodes'][ni]
        mesh = js['meshes'][nd['mesh']]
        prims = []
        for prim in mesh['primitives']:
            if prim.get('mode', 4) != 4:
                continue
            a = dict(prim['attributes'])
            P = acc(js, bn, a['POSITION'])
            n = len(P)
            a['POSITION'] = put(js, bn, [xform(m, p) for p in P], 'VEC3', minmax=True, target=34962)
            if 'NORMAL' in a:
                a['NORMAL'] = put(js, bn, [xdir(m, p) for p in acc(js, bn, a['NORMAL'])], 'VEC3', target=34962)
            a.pop('TANGENT', None)
            a.pop('JOINTS_0', None)
            a.pop('WEIGHTS_0', None)
            a['JOINTS_0'] = put(js, bn, [tuple(int(x) for x in rig.vj[verts + k]) for k in range(n)], 'VEC4', ct=5123, target=34962)
            a['WEIGHTS_0'] = put(js, bn, [tuple(float(x) for x in rig.vw[verts + k]) for k in range(n)], 'VEC4', target=34962)
            verts += n
            q = {k: v for k, v in prim.items() if k not in ('attributes', 'targets')}
            q['attributes'] = a
            prims.append(q)
        if prims:
            meshes.append({'name': mesh.get('name') or nd.get('name') or 'model', 'primitives': prims})
            mesh_nodes.append(nd.get('name') or 'model')
    if verts != len(rig.vj):
        raise Fail('the skin doesn\'t fit the model (%d points, %d weighted)' % (verts, len(rig.vj)))
    nodes = []
    for k, nm in enumerate(mesh_nodes):
        nodes.append({'name': nm, 'mesh': k, 'skin': 0})
    base = len(nodes)
    for k, (n, p) in enumerate(zip(rig.names, rig.pos)):
        q = rig.pos[rig.parent[k]] if rig.parent[k] >= 0 else (0.0, 0.0, 0.0)
        nodes.append({'name': n, 'translation': [p[0] - q[0], p[1] - q[1], p[2] - q[2]]})
    for k, p in enumerate(rig.parent):
        if p >= 0:
            nodes[base + p].setdefault('children', []).append(base + k)
    ibm = []
    for p in rig.pos:
        ibm.append((1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -p[0], -p[1], -p[2], 1.0))
    roots = [base + r for r in rig.roots()]
    js['nodes'] = nodes
    js['meshes'] = meshes
    js['skins'] = [{'name': 'Hearth Forge rig', 'joints': [base + k for k in range(len(rig.names))], 'inverseBindMatrices': put(js, bn, ibm, 'MAT4'), 'skeleton': roots[0]}]
    js['scenes'] = [{'nodes': list(range(base)) + roots}]
    js['scene'] = 0
    js.pop('animations', None)
    for a in anims or []:
        name, times, rot, roots_t, extras = a
        tin = put(js, bn, [(t,) for t in times], 'SCALAR', minmax=True)
        samplers, channels = [], []
        for j, qs in rot.items():
            samplers.append({'input': tin, 'output': put(js, bn, qs, 'VEC4'), 'interpolation': 'LINEAR'})
            channels.append({'sampler': len(samplers) - 1, 'target': {'node': base + j, 'path': 'rotation'}})
        if roots_t:
            for r in rig.roots():
                samplers.append({'input': tin, 'output': put(js, bn, roots_t, 'VEC3'), 'interpolation': 'LINEAR'})
                channels.append({'sampler': len(samplers) - 1, 'target': {'node': base + r, 'path': 'translation'}})
        js.setdefault('animations', []).append({'name': name, 'samplers': samplers, 'channels': channels, 'extras': {'hearthForge': extras}})
    js.setdefault('asset', {})['generator'] = 'Hearth Forge (UniRig, Puppeteer, gaits)'
    G.glb_write(out, js, bn)


def read_rigged(path):
    """rigged.glb (Hearth's own: joints with no turn) back as a Rig over its points."""
    js, bn = G.glb_read(path)
    sk = js['skins'][0]
    joints = sk['joints']
    W, parent = world_mats(js)
    jset = {j: k for k, j in enumerate(joints)}
    names = [js['nodes'][j].get('name') or 'joint %d' % k for k, j in enumerate(joints)]
    pos = [(W[j][0][3], W[j][1][3], W[j][2][3]) for j in joints]
    par = []
    for j in joints:
        p = parent.get(j)
        par.append(jset[p] if p in jset else -1)
    vj, vw = [], []
    for ni, m in scene_instances(js):
        nd = js['nodes'][ni]
        for prim in js['meshes'][nd['mesh']]['primitives']:
            if prim.get('mode', 4) != 4:
                continue
            a = prim['attributes']
            vj += [list(int(x) for x in t) for t in acc(js, bn, a['JOINTS_0'])]
            vw += [list(t) for t in acc(js, bn, a['WEIGHTS_0'])]
    return Rig(names, par, pos, vj, vw)


# ------------------------------------------------------------------ the whole finish: what Rig it does after the rigger

BONES_WANTED = ('fewer', 'usual', 'more')


def hints_from_words(s):
    """What the person says the body is: "it has 12 legs and a tail", "no legs, two wings", "six arms"."""
    if not s:
        return {}
    w = s.lower()
    nums = {'no': 0, 'zero': 0, 'none': 0, 'one': 1, 'a': 1, 'an': 1, 'two': 2, 'three': 3, 'four': 4, 'five': 5, 'six': 6, 'seven': 7, 'eight': 8,
            'nine': 9, 'ten': 10, 'eleven': 11, 'twelve': 12, 'fourteen': 14, 'sixteen': 16, 'twenty': 20, 'pair of': 2, 'two pairs of': 4}
    out = {}
    for kind in ('leg', 'arm', 'wing', 'tentacle'):
        m = re.search(r'(\d+|two pairs of|pair of|no|zero|none|one|an|a|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|fourteen|sixteen|twenty)\s+(?:\w+\s+){0,2}?%ss?\b' % kind, w)
        if m:
            v = m.group(1)
            n = int(v) if v.isdigit() else nums[v]
            out['arms' if kind == 'tentacle' else kind + 's'] = n
    if re.search(r'\bno tail\b|\bwithout a tail\b|\btailless\b', w):
        out['tail'] = False
    elif re.search(r'\btail\b', w):
        out['tail'] = True
    if re.search(r'\bno head\b|\bheadless\b', w):
        out['head'] = False
    elif re.search(r'\bhead\b', w):
        out['head'] = True
    if re.search(r'\b(?:faces?|facing|looks?|looking|walks?|goes)\s+(?:the\s+)?(?:other way|wrong way|backwards?|other direction)\b', w):
        out['turned'] = True
    return out


def hints_of(d, says):
    """What the words say the body is, and for one made from a picture, that it looks at whoever looks at the picture
    (its front is the model's +Z): Dec 23, 2026, a wolf with a raised tail walked backwards."""
    out = hints_from_words(says)
    if any(os.path.isfile(os.path.join(d, f)) for f in ('photo.png', 'photo-cut.png')):
        out['front'] = [0.0, 0.0, 1.0]
    return out


def bones_words(rl, n_bones):
    legs = {}
    counts = {'spine': 0, 'head': 0, 'tail': 0}
    arms, wings = {}, {}
    for kind, limb, part in rl:
        if kind == 'leg':
            legs[limb] = legs.get(limb, 0) + 1
        elif kind == 'arm':
            arms[limb] = arms.get(limb, 0) + 1
        elif kind == 'wing':
            wings[limb] = wings.get(limb, 0) + 1
        elif kind in ('neck', 'head', 'jaw'):
            counts['head'] += 1
        elif kind in ('spine', 'tail'):
            counts[kind] += 1
    parts = []
    for name, d in (('legs', legs), ('arms', arms), ('wings', wings)):
        if d:
            each = sorted(set(d.values()))
            parts.append('%d %s × %s' % (len(d), name if len(d) != 1 else name[:-1], each[0] if len(each) == 1 else '/'.join(map(str, each))))
    for k in ('spine', 'head', 'tail'):
        if counts[k]:
            parts.append('%s %d' % (k, counts[k]))
    return '%d bones · %s' % (n_bones, ' + '.join(parts) if parts else 'one chain')


def finish(d, rig=None, verts=None, tris=None, opts=None, rigger='', secs=0, tried=None):
    """From the rigger's rig (or rig-raw.json's kept one) to rigged.glb, rig.json and preview-rig.json, with what
    was asked for (rig-ask.json)."""
    opts = opts or read_json(os.path.join(d, 'rig-ask.json'), {})
    model = os.path.join(d, 'model.glb')
    if rig is None:
        raw = read_json(os.path.join(d, 'rig-raw.json'), {})
        if not raw:
            raise Fail('rig it first')
        rig = Rig(raw['names'], raw['parent'], raw['pos'], raw['vj'], raw['vw'])
        rigger = rigger or raw.get('rigger', '')
        secs = secs or raw.get('secs', 0)
        tried = tried or raw.get('tried')
    else:
        write_json(os.path.join(d, 'rig-raw.json'), {'names': rig.names, 'parent': rig.parent, 'pos': rig.pos, 'vj': rig.vj, 'vw': [[round(x, 4) for x in w] for w in rig.vw],
                                                     'rigger': rigger, 'secs': secs, 'tried': tried or [], 'at': int(time.time())})
    if verts is None or tris is None:
        js, bn = G.glb_read(model)
        verts, tris, _ = model_points(js, bn)
    raw_rig = rig
    rig = rig.copy()
    hints = hints_of(d, opts.get('says', ''))
    bones = opts.get('bones', 'usual')
    if bones == 'fewer':
        fewer(rig)
    elif bones == 'more':
        more(rig, verts)
    tidy(rig, verts, max(hi - lo for lo, hi in zip(*bbox(verts))), tris)
    skin = opts.get('skin', 'natural')
    if skin == 'stiff':
        stiffen(rig)
    elif skin == 'soft':
        smooth(rig, neighbours(len(verts), tris), rounds=2)
    sk, bd = body_of(rig, hints)
    pairs = {}
    if opts.get('mirror', 'mirror') == 'mirror' and (bd['legs'] or bd['arms'] or bd['wings']):
        pairs = mirror(rig, verts, sk, bd)
        sk, bd = body_of(rig, hints)
    legs_let_go(rig, verts, bd)
    rl = roles(rig, sk, bd)
    rig.names = bone_names(rl, opts.get('names', 'plain'), len(bd['legs']))
    write_rigged(model, rig, os.path.join(d, 'rigged.glb'))
    info = G.describe(sk, bd)
    floor = bd['floor']
    feet = [l['chain'][-1] for l in bd['legs']]
    on_floor = [f for f in feet if rig.pos[f][1] - floor < 0.03 * bd['height']]
    left, right = info['legsLeft'], info['legsRight']
    per = info['jointsPerLeg']
    detail = []
    if info['legs']:
        detail.append(('%d leg%s a side' % (left, '' if left == 1 else 's')) if left == right else '%d left, %d right' % (left, right))
        if per:
            detail.append('%d joints each' % per[0] if len(per) == 1 else 'joints %s' % '/'.join(map(str, per)))
    if info['arms']:
        detail.append('%d arm%s' % (info['arms'], '' if info['arms'] == 1 else 's'))
    if info['wings']:
        detail.append('%d wing%s' % (info['wings'], '' if info['wings'] == 1 else 's'))
    if info['legs'] or info['arms'] or info['wings']:
        detail.append('mirrored left and right' if opts.get('mirror', 'mirror') == 'mirror' and (pairs or info['mirrored']) else 'each side its own')
    joints = []
    for k, (n, p, par) in enumerate(zip(rig.names, rig.pos, rig.parent)):
        kind, limb, part = rl[k]
        joints.append({'name': n, 'parent': par, 'p': [round(x, 5) for x in p], 'kind': kind, 'limb': limb, 'part': part, 'foot': k in feet})
    legs = []
    for l in bd['legs']:
        legs.append({'name': '%s %d' % (l['side'].capitalize(), l['index'] + 1), 'side': l['side'], 'index': l['index'], 'joints': l['chain']})
    # the leg buttons go Left 1 … Left N, Right 1 … Right N
    legs.sort(key=lambda x: (x['side'] != 'left', x['index']))
    out = {'rigger': rigger, 'secs': int(secs), 'at': int(time.time()), 'says': info['says'], 'detail': ' · '.join(detail),
           'body': {k: v for k, v in info.items() if k != 'says'}, 'bones': len(rig.names), 'bonesWords': bones_words(rl, len(rig.names)),
           'weightedUpTo': 4, 'feetFound': len(feet), 'feetOnFloor': len(on_floor), 'options': opts, 'hints': hints, 'joints': joints, 'legs': legs,
           'tried': tried or [], 'points': len(verts), 'forward': [round(x, 4) for x in bd['forward']], 'bonesFor': bones_for(raw_rig, verts, bones, len(rig.names))}
    write_json(os.path.join(d, 'rig.json'), out)
    # each preview point's 4 bones (preview.json keeps the same points, in the same order)
    used = preview_points(tris)
    pj, pw = [], []
    for v in used:
        pj += [int(x) for x in rig.vj[v]]
        pw += [int(round(x * 255)) for x in rig.vw[v]]
    write_json(os.path.join(d, 'preview-rig.json'), {'j': pj, 'w': pw, 'n': len(used)})
    return out


def bones_for(raw, verts, picked, now):
    """How many bones each choice gives (Bones Fewer · 24 / Usual · 41 / More · 68)."""
    out = {'usual': len(raw.names)}
    a = raw.copy()
    fewer(a)
    out['fewer'] = len(a.names)
    b = Rig(raw.names, raw.parent, raw.pos, [[0, 0, 0, 0]], [[1.0, 0, 0, 0]])
    more(b, verts[:1])
    out['more'] = len(b.names)
    out[picked] = now
    return out


def score(rig, verts, hints):
    """How good a rig looks, for Both, keep the better: points weighted, feet found as said, both sides alike."""
    try:
        sk, bd = body_of(rig, None)
    except Exception:  # noqa: BLE001
        return 0.0
    # bones that move something (a rig whose skin leaves bones unused bends badly)
    moving = set()
    for jj, ww in zip(rig.vj, rig.vw):
        for a, w in zip(jj, ww):
            if w > 0.2:
                moving.add(a)
    covered = len(moving) / max(1, len(rig.names))
    legs = len(bd['legs'])
    want = hints.get('legs')
    legs_ok = 1.0 if (want is None and (legs % 2 == 0)) or legs == want else max(0.0, 1.0 - abs(legs - (want if want is not None else legs)) / 4.0)
    left = sum(1 for l in bd['legs'] if l['side'] == 'left')
    sym = 1.0 if left * 2 == legs else 0.5
    return round(0.5 * covered + 0.3 * legs_ok + 0.2 * sym, 4)


# ------------------------------------------------------------------ edits from the viewport

HISTORY = '.rig-history'


def keep_version(d):
    h = os.path.join(d, HISTORY)
    os.makedirs(h, exist_ok=True)
    n = 1 + max([int(x) for x in os.listdir(h) if x.isdigit()] or [0])
    v = os.path.join(h, str(n))
    os.makedirs(v)
    for f in ('rigged.glb', 'rig.json', 'preview-rig.json', 'rig-raw.json'):
        if os.path.isfile(os.path.join(d, f)):
            shutil.copy2(os.path.join(d, f), os.path.join(v, f))
    old = sorted(int(x) for x in os.listdir(h) if x.isdigit())
    for x in old[:-20]:
        shutil.rmtree(os.path.join(h, str(x)), ignore_errors=True)


def undo(d):
    h = os.path.join(d, HISTORY)
    vs = sorted(int(x) for x in os.listdir(h) if x.isdigit()) if os.path.isdir(h) else []
    if not vs:
        raise Fail('nothing to undo')
    v = os.path.join(h, str(vs[-1]))
    for f in os.listdir(v):
        shutil.copy2(os.path.join(v, f), os.path.join(d, f))
    shutil.rmtree(v, ignore_errors=True)


def edit(d, e):
    """One edit (Move a joint, Add a bone, Paint weights, Smooth this leg, Undo, or a changed choice), kept as a
    version first. Moves made from the rig are made again after (animate)."""
    op = e.get('op')
    if op == 'undo':
        undo(d)
        return read_json(os.path.join(d, 'rig.json'), {})
    if op == 'options':
        keep_version(d)
        ask = read_json(os.path.join(d, 'rig-ask.json'), {})
        for k in ('bones', 'skin', 'mirror', 'engine', 'names', 'says'):
            if k in e:
                ask[k] = e[k]
        write_json(os.path.join(d, 'rig-ask.json'), ask)
        return finish(d)
    raw = read_json(os.path.join(d, 'rig-raw.json'), {})
    if not raw:
        raise Fail('rig it first')
    keep_version(d)
    rig = Rig(raw['names'], raw['parent'], raw['pos'], raw['vj'], raw['vw'])
    # an edit names a joint as rigged.glb has it (after Fewer / More): find it on the rigger's own rig by place
    cur = read_json(os.path.join(d, 'rig.json'), {}).get('joints') or []

    def raw_joint(i):
        if not (0 <= int(i) < len(cur)):
            raise Fail('no such joint')
        p = cur[int(i)]['p']
        return min(range(len(rig.pos)), key=lambda k: G.length(G.sub(rig.pos[k], tuple(p))))
    js, bn = G.glb_read(os.path.join(d, 'model.glb'))
    verts, tris, _ = model_points(js, bn)
    if op == 'move':
        j = raw_joint(e['joint'])
        to = tuple(float(x) for x in e['to'])
        ask = read_json(os.path.join(d, 'rig-ask.json'), {})
        if ask.get('mirror', 'mirror') == 'mirror':
            # its other side moves with it (Left and right: Mirror)
            sk, bd = body_of(rig, hints_of(d, ask.get('says', '')))
            c, left = sk.wp[bd['root']], bd['left']
            refl = lambda p: G.sub(p, G.mul(left, 2 * G.dot(G.sub(p, c), left)))
            if abs(G.dot(G.sub(rig.pos[j], c), left)) > 0.02 * bd['size']:
                r0 = refl(rig.pos[j])
                o = min(range(len(rig.pos)), key=lambda k: G.length(G.sub(rig.pos[k], r0)))
                if o != j and G.length(G.sub(rig.pos[o], r0)) < 0.15 * bd['size']:
                    rig.pos[o] = refl(to)
        rig.pos[j] = to
    elif op == 'add':
        p = raw_joint(e['parent'])
        at = tuple(float(x) for x in e['at'])
        n = len(rig.names)
        rig.names.append('bone %d' % (n + 1))
        rig.pos.append(at)
        rig.parent.append(p)
        for v in range(len(verts)):
            if p not in rig.vj[v]:
                continue
            if G.length(G.sub(verts[v], at)) < G.length(G.sub(verts[v], rig.pos[p])):
                dd = dict(zip(rig.vj[v], rig.vw[v]))
                w = dd.pop(p)
                dd[p] = 0.3 * w
                dd[n] = dd.get(n, 0.0) + 0.7 * w
                rig.vj[v], rig.vw[v] = top4(dd)
    elif op == 'paint':
        j = raw_joint(e['joint'])
        at = tuple(float(x) for x in e['at'])
        rad = float(e.get('radius') or 0.06)
        amt = float(e.get('amount') or 0.35)
        for v, dist in Near(verts).within(at, rad):
            dd = dict(zip(rig.vj[v], rig.vw[v]))
            dd[j] = max(0.0, dd.get(j, 0.0) + amt * (1 - dist / rad))
            rig.vj[v], rig.vw[v] = top4(dd)
    elif op == 'smooth':
        legs = read_json(os.path.join(d, 'rig.json'), {}).get('legs') or []
        leg = next((l for l in legs if l['name'] == e.get('leg')), None)
        if not leg:
            raise Fail('no such leg')
        lj = {raw_joint(i) for i in leg['joints']}
        only = {v for v in range(len(verts)) if any(a in lj and w > 0.02 for a, w in zip(rig.vj[v], rig.vw[v]))}
        smooth(rig, neighbours(len(verts), tris), rounds=3, only=only)
    else:
        raise Fail('unknown edit')
    write_json(os.path.join(d, 'rig-raw.json'), dict(raw, names=rig.names, parent=rig.parent, pos=rig.pos, vj=rig.vj, vw=[[round(x, 4) for x in w] for w in rig.vw]))
    return finish(d, verts=verts, tris=tris)


# ------------------------------------------------------------------ moves: gaits, motion capture, words and videos


def slug(s):
    s = re.sub(r'[^a-z0-9]+', '-', (s or '').lower()).strip('-')
    return s[:40] or 'move'


def mocap():
    return read_json(os.path.join(HERE, 'forge_mocap.json'), {})


def biped(bd):
    return bd['upright'] and len(bd['legs']) == 2


def retarget(sk, bd, mv, fps=30):
    """A motion-capture move (forge_mocap.json: each body part's way in each frame, and the hips) put onto this
    body: each leg, arm and the spine point the way the person's did, the hips move as theirs did for its own leg
    length. Returns frames as make_move does."""
    seg = mv['seg']
    fwd = bd['forward']
    align = G.qarc((0.0, 0.0, 1.0), fwd)
    legs = sorted(bd['legs'], key=lambda l: l['side'])
    arms = sorted(bd['arms'], key=lambda l: l['side'])
    maps = []
    for l in legs:
        s = 'L' if l['side'] == 'left' else 'R'
        ch = l['chain']
        names = ['thigh.' + s, 'shin.' + s, 'foot.' + s]
        for k in range(min(len(ch) - 1, 3)):
            maps.append((ch[k], ch[k + 1], names[k]))
    for a in arms[:2]:
        s = 'L' if a['side'] == 'left' else 'R'
        ch = a['chain']
        names = ['upperarm.' + s, 'forearm.' + s, 'hand.' + s]
        for k in range(min(len(ch) - 1, 3)):
            maps.append((ch[k], ch[k + 1], names[k]))
    sp = sorted(bd['spine'], key=lambda j: sk.wp[j][1])
    if len(sp) >= 3:
        third = max(1, len(sp) // 3)
        maps.append((sp[0], sp[max(1, len(sp) - 1 - third)], 'spine'))
        maps.append((sp[max(1, len(sp) - 1 - third)], sp[-1], 'neck'))
    leg_len = sum(G.length(G.sub(sk.wp[legs[0]['chain'][k + 1]], sk.wp[legs[0]['chain'][k]])) for k in range(len(legs[0]['chain']) - 1)) if legs else bd['height'] / 2
    n = int(mv['frames'])
    src_fps = float(mv.get('fps', 30))
    out_n = max(2, int(round(n * fps / src_fps)))
    times, tracks, roots = [], {j: [] for j in sk.joints}, []
    hips = mv['hips']
    order = {j: i for i, j in enumerate(sk.order)}
    maps.sort(key=lambda x: order.get(x[0], 0))
    for f in range(out_n + (1 if mv.get('loop') else 0)):
        k = min(n - 1, int(round(f * src_fps / fps)) % n) if mv.get('loop') else min(n - 1, int(round(f * src_fps / fps)))
        pose = G.Pose(sk)
        h = hips[k]
        pose.root_move = G.qrot(align, (h[0] * leg_len, h[1] * leg_len, h[2] * leg_len))
        for j, c, name in maps:
            if name not in seg:
                continue
            want = G.qrot(align, tuple(seg[name][k]))
            pos = pose.positions()
            cur = G.norm(G.sub(pos[c], pos[j]))
            pose.turn_subtree(j, G.qarc(cur, want))
        loc = pose.local()
        times.append(f / fps)
        for j in sk.joints:
            tracks[j].append(loc[j])
        roots.append(pose.root_move)
    info = {'kind': 'mocap', 'loop': bool(mv.get('loop')), 'seconds': round(n / src_fps, 3), 'frames': out_n, 'speed': mv.get('speed', 0.0) * leg_len,
            'gait': 'steps', 'source': mv.get('source', 'CMU motion capture')}
    return times, tracks, roots, info


def video_move(sk, rig, mv, fps=10):
    """A move from words or a video (Puppeteer's fit, kept as move-<name>.json: each joint's turn in the world from
    its rest, by joint name, and the root's movement): onto this skeleton by name."""
    by = {n: i for i, n in enumerate(mv['names'])}
    frames = len(mv['q'])
    times, tracks, roots = [], {j: [] for j in sk.joints}, []
    for f in range(frames):
        pose = G.Pose(sk)
        for j in sk.order:
            nm = sk.name[j]
            if nm in by:
                q = tuple(mv['q'][f][by[nm]])
                pose.world[j] = G.qnorm(G.qmul(q, sk.wr[j]))
            elif sk.parent.get(j) in sk.children:
                p = sk.parent[j]
                dq = G.qmul(pose.world[p], G.qinv(sk.wr[p]))
                pose.world[j] = G.qnorm(G.qmul(dq, sk.wr[j]))
        pose.root_move = tuple(mv['root'][f])
        loc = pose.local()
        times.append(f / float(mv.get('fps', fps)))
        for j in sk.joints:
            tracks[j].append(loc[j])
        roots.append(pose.root_move)
    return times, tracks, roots, {'kind': mv.get('from', 'video'), 'loop': False, 'seconds': round(frames / float(mv.get('fps', fps)), 3), 'frames': frames, 'speed': 0.0}


def fk(sk, tracks, roots, f):
    """World places and turns (from rest) of every joint in frame f of a move."""
    wr, wp = {}, {}
    for r in sk.roots:
        base = sk.above.get(r)
        br = G.quat_from_mat(base) if base else (0.0, 0.0, 0.0, 1.0)
        wr[r] = G.qnorm(G.qmul(br, tracks[r][f]))
        wp[r] = G.add(sk.wp[r], roots[f])
    for j in sk.order:
        for c in sk.children[j]:
            wr[c] = G.qnorm(G.qmul(wr[j], tracks[c][f]))
            off = sk.lt[c]
            wp[c] = G.add(wp[j], G.qrot(wr[j], off))
    return {j: G.qnorm(G.qmul(wr[j], G.qinv(sk.wr[j]))) for j in sk.joints}, wp


def moves_ask(d, bd):
    """The moves you want (moves-ask.json), the body's own to start with."""
    p = os.path.join(d, 'moves-ask.json')
    ask = read_json(p, {})
    kept = [m['name'] for m in ask.get('moves') or []] == ask.get('own') and all(m.get('kind') == 'auto' for m in ask.get('moves') or [])
    if not ask.get('moves') or kept:  # none yet, or only what the body as it was read before does by itself
        names = list(bd and G.default_moves(bd) or ['Idle', 'Walk'])
        if bd and biped(bd):
            names = ['Idle', 'Walk', 'Run', 'Turn left', 'Turn right']
        ask = dict(ask, moves=[{'name': n, 'kind': 'auto'} for n in names], own=names)
        write_json(p, ask)
    return ask


def animate(d, opts=None):
    """animated.glb with every move asked for, and moves.json (each move as the app plays it: 15 frames a second,
    every joint's turn and place, the feet down)."""
    rigged = os.path.join(d, 'rigged.glb')
    if not os.path.isfile(rigged):
        raise Fail('rig it first')
    rj = read_json(os.path.join(d, 'rig.json'), {})
    rig = read_rigged(rigged)
    sk, bd = body_of(rig, rj.get('hints') or None)
    ask = moves_ask(d, bd)
    if opts:
        ask['opts'] = dict(ask.get('opts') or {}, **opts)
        write_json(os.path.join(d, 'moves-ask.json'), ask)
    o = dict(ask.get('opts') or {})
    o.setdefault('fps', 30)
    mc = mocap()
    anims, made = [], []
    for m in ask['moves']:
        name = m['name']
        kind = m.get('kind', 'auto')
        try:
            if kind in ('words', 'video'):
                mv = read_json(os.path.join(d, 'move-%s.json' % slug(name)), {})
                if not mv:
                    made.append({'name': name, 'kind': kind, 'state': m.get('state', 'waiting'), 'pct': m.get('pct', 0), 'why': m.get('why', '')})
                    continue
                times, tracks, roots, info = video_move(sk, rig, mv)
            elif kind != 'gait' and biped(bd) and o.get('mocap', 'on') != 'off' and name in (mc.get('moves') or {}):
                times, tracks, roots, info = retarget(sk, bd, mc['moves'][name])
            else:
                times, tracks, roots, info = G.make_move(sk, bd, name, o)
        except Fail as e:
            made.append({'name': name, 'kind': kind, 'state': 'failed', 'why': str(e)[:200]})
            continue
        info = dict(info, name=name)
        rest_roots = [tuple(sk.lt[r]) for r in sk.roots]
        root_t = [G.add(rest_roots[0], rm) for rm in roots] if sk.roots else []
        anims.append((name, times, {j: [tuple(q) for q in tracks[j]] for j in sk.joints}, root_t, {k: v for k, v in info.items() if k != 'feet'}))
        # the app's copy: at most 15 frames a second
        step = max(1, int(round(len(times) / max(1.0, info.get('seconds', 1.0) * 15))))
        fq, fp, feet = [], [], []
        idx = list(range(0, len(times), step))
        for f in idx:
            q, p = fk(sk, tracks, roots, f)
            fq.append([round(x, 4) for j in sk.joints for x in q[j]])
            fp.append([round(x, 4) for j in sk.joints for x in p[j]])
            if info.get('feet'):
                feet.append(info['feet'][min(f, len(info['feet']) - 1)])
            else:
                floor = bd['floor']
                feet.append([1 if p[l['chain'][-1]][1] - floor < 0.03 * bd['height'] else 0 for l in bd['legs']])
        made.append({'name': name, 'kind': info.get('kind', 'gait'), 'state': 'made', 'seconds': info.get('seconds'), 'loop': info.get('loop', True),
                     'gait': info.get('gait', ''), 'speed': round(float(info.get('speed', 0.0)), 3), 'duty': info.get('duty'), 'phases': info.get('phases'),
                     'floor': info.get('floor', 'flat'), 'fps': round(len(idx) / max(0.001, info.get('seconds', 1.0)), 3), 'q': fq, 'p': fp, 'feet': feet})
    # rigged.glb with every move: animated.glb
    model = os.path.join(d, 'model.glb')
    write_rigged(model, rig, os.path.join(d, 'animated.glb'), anims=anims)
    legs = [{'name': '%s %d' % (l['side'].capitalize(), l['index'] + 1), 'side': l['side']} for l in bd['legs']]
    order = sorted(range(len(legs)), key=lambda k: (legs[k]['side'] != 'left', legs[k]['name']))
    out = {'at': int(time.time()), 'joints': len(sk.joints), 'moves': made, 'opts': o, 'gaitPicked': G.default_gait(bd), 'legs': [legs[k]['name'] for k in order],
           'legOrder': order, 'legsCount': len(bd['legs']), 'biped': biped(bd)}
    write_json(os.path.join(d, 'moves.json'), out)
    return out


def puppeteer_motion(raw_dir, rig_txt, obj, out_json, name, kind):
    """Puppeteer's fit (raw/local_quats.pt, root_quats.pt, root_pos.pt: w x y z, its joints' order in rig.txt, the
    mesh scaled into a unit box) as move-<name>.json: each joint's turn in the world from its rest, and the root's
    movement in the model's own size. Runs inside Puppeteer's Python (torch reads its files)."""
    import torch
    lq = torch.load(os.path.join(raw_dir, 'local_quats.pt'), map_location='cpu').numpy()
    rq = torch.load(os.path.join(raw_dir, 'root_quats.pt'), map_location='cpu').numpy()
    rp = torch.load(os.path.join(raw_dir, 'root_pos.pt'), map_location='cpu').numpy()
    names, parent, pos, _ = rig_txt_read(rig_txt)
    vs = []
    with open(obj) as f:
        for line in f:
            if line.startswith('v '):
                vs.append(tuple(float(x) for x in line.split()[1:4]))
    lo, hi = bbox(vs)
    scale = max(hi[i] - lo[i] for i in range(3))
    root = next((k for k, p in enumerate(parent) if p < 0), 0)
    T = lq.shape[0]
    q_out, r_out = [], []
    rest_root = pos[root]
    for t in range(T):
        world = [None] * len(names)

        def wq(k):
            if world[k] is not None:
                return world[k]
            w, x, y, z = (float(v) for v in lq[t][k])
            local = (x, y, z, w)
            if parent[k] < 0:
                rw, rx, ry, rz = (float(v) for v in rq[t].reshape(-1)[:4])
                world[k] = G.qnorm(G.qmul((rx, ry, rz, rw), local))
            else:
                world[k] = G.qnorm(G.qmul(wq(parent[k]), local))
            return world[k]
        q_out.append([[round(c, 5) for c in wq(k)] for k in range(len(names))])
        p = rp[t].reshape(-1)[:3]
        # its root's place, out of the unit box into the model's own size, as a movement from where it rests
        r_out.append([round(float(p[i]) * scale + (lo[i] + hi[i]) / 2 - rest_root[i], 5) for i in range(3)])
    write_json(out_json, {'name': name, 'from': kind, 'fps': 10, 'names': names, 'q': q_out, 'root': r_out})


def main(argv):
    try:
        if len(argv) >= 2 and argv[0] == 'finish':
            print(json.dumps({'ok': True, 'rig': finish(argv[1])}))
        elif len(argv) >= 2 and argv[0] == 'animate':
            print(json.dumps({'ok': True, 'moves': len(animate(argv[1])['moves'])}))
        elif len(argv) >= 3 and argv[0] == 'edit':
            print(json.dumps({'ok': True, 'rig': edit(argv[1], read_json(argv[2], {}))}))
        elif len(argv) >= 2 and argv[0] == 'hints':
            print(json.dumps(hints_from_words(' '.join(argv[1:]))))
        else:
            print(__doc__.strip(), file=sys.stderr)
            return 2
        return 0
    except Fail as e:
        print(json.dumps({'ok': False, 'error': str(e)}))
        return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
