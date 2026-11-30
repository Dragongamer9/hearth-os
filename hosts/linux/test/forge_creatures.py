"""Made-up creatures for Hearth Forge's Rig it / Animate it tests and pictures (test_forge_rig.py, the CI pictures'
forge-fixture.py): the eight bodies of board 03-any-body (two legs and two arms, 4, 6, 8 and 10 legs, no legs, two
legs and two wings, six arms), each a skeleton, a model made of tubes around its bones (model.glb, no skin), and what a
rigger would hand back (a skinned .glb of its own copy of the model, moved and scaled, its points in another order)."""
import math
import struct

KINDS = ('agent', 'mech', 'beetle', 'spider', 'crawler', 'eel', 'crow', 'tendril')
TITLES = {'agent': 'SCP agent', 'mech': 'Mech walker', 'beetle': 'Vent beetle', 'spider': 'Ceiling spider', 'crawler': 'Backrooms crawler',
          'eel': 'Ceiling eel', 'crow': 'Stairwell crow', 'tendril': 'Pipe tendril'}


def skeleton(kind):
    """[(name, parent index or -1, (x, y, z))]: faces +Z, feet on y = 0, about 1 to 2 units long."""
    out = []

    def j(name, p, parent=-1):
        out.append((name, parent, p))
        return len(out) - 1
    if kind == 'agent':
        hips = j('hips', (0, 1.0, 0))
        s1 = j('spine', (0, 1.2, 0), hips)
        s2 = j('chest', (0, 1.45, 0), s1)
        nk = j('neck', (0, 1.62, 0), s2)
        hd = j('head', (0, 1.78, 0.02), nk)
        j('head.top', (0, 1.95, 0.02), hd)
        for s, x in (('L', 1), ('R', -1)):
            th = j('thigh.' + s, (0.11 * x, 0.95, 0), hips)
            kn = j('knee.' + s, (0.12 * x, 0.52, 0.03), th)
            ft = j('foot.' + s, (0.12 * x, 0.08, 0), kn)
            j('toe.' + s, (0.12 * x, 0.0, 0.14), ft)
            sh = j('shoulder.' + s, (0.2 * x, 1.5, 0), s2)
            el = j('elbow.' + s, (0.44 * x, 1.26, 0), sh)
            j('hand.' + s, (0.56 * x, 1.0, 0.03), el)
        return out
    if kind == 'eel':
        prev = -1
        for k in range(9):
            prev = j('spine.%d' % k, (0.12 * math.sin(k * 0.7), 0.12, -1.0 + 2.0 * k / 8), prev)
        return out
    if kind == 'tendril':
        c = j('core', (0, 1.1, 0))
        for a in range(6):
            ang = 2 * math.pi * a / 6
            prev = c
            for k in range(1, 4):
                prev = j('arm%d.%d' % (a, k), (0.28 * k * math.cos(ang), 1.1 + 0.28 * k * math.sin(ang) * 0.9, 0.05 * k), prev)
        return out
    legs = {'mech': 4, 'beetle': 6, 'spider': 8, 'crawler': 10, 'crow': 2}[kind]
    n = max(4, legs // 2 + 3)
    length = 2.0 if kind != 'crow' else 0.6
    height = 0.6 if kind != 'crow' else 0.5
    spine = []
    prev = -1
    for k in range(n):
        z = -length / 2 + length * k / (n - 1)
        prev = j('spine.%d' % k, (0, height + 0.06 * k / (n - 1), z), prev)
        spine.append(prev)
    pairs = legs // 2
    for p in range(pairs):
        s = spine[1 + round(p * (n - 3) / max(1, pairs - 1))] if pairs > 1 else spine[n // 2]
        sp = out[s][2]
        for side, x in (('L', 1), ('R', -1)):
            if kind == 'crow':
                hip = j('leg%d.%s.hip' % (p, side), (0.08 * x, sp[1] - 0.05, sp[2]), s)
                knee = j('leg%d.%s.knee' % (p, side), (0.1 * x, sp[1] - 0.28, sp[2] + 0.04), hip)
            else:
                hip = j('leg%d.%s.hip' % (p, side), (0.15 * x, sp[1], sp[2]), s)
                knee = j('leg%d.%s.knee' % (p, side), (0.45 * x, sp[1] + 0.25, sp[2]), hip)
            j('leg%d.%s.foot' % (p, side), ((0.7 if kind != 'crow' else 0.1) * x, 0.0, sp[2]), knee)
    if kind == 'crow':
        mid = spine[n // 2]
        mp = out[mid][2]
        for side, x in (('L', 1), ('R', -1)):
            w0 = j('wing.%s' % side, (0.12 * x, mp[1] + 0.08, mp[2]), mid)
            w1 = j('wing.%s.1' % side, (0.55 * x, mp[1] + 0.35, mp[2]), w0)
            j('wing.%s.2' % side, (1.0 * x, mp[1] + 0.5, mp[2]), w1)
    head = j('head', (0, out[spine[-1]][2][1] + 0.05, out[spine[-1]][2][2] + 0.22), spine[-1])
    j('jaw', (0, out[head][2][1] - 0.06, out[head][2][2] + 0.12), head)
    return out


def tube(a, b, r, sides=8):
    """Points and triangles of a tube from a to b."""
    ax = [b[i] - a[i] for i in range(3)]
    L = math.sqrt(sum(x * x for x in ax)) or 1e-6
    d = [x / L for x in ax]
    up = (0, 1, 0) if abs(d[1]) < 0.9 else (1, 0, 0)
    u = [up[1] * d[2] - up[2] * d[1], up[2] * d[0] - up[0] * d[2], up[0] * d[1] - up[1] * d[0]]
    lu = math.sqrt(sum(x * x for x in u))
    u = [x / lu for x in u]
    v = [d[1] * u[2] - d[2] * u[1], d[2] * u[0] - d[0] * u[2], d[0] * u[1] - d[1] * u[0]]
    pts, tris = [], []
    for ring in range(3):
        c = [a[i] + ax[i] * ring / 2 for i in range(3)]
        for s in range(sides):
            t = 2 * math.pi * s / sides
            pts.append(tuple(c[i] + r * (math.cos(t) * u[i] + math.sin(t) * v[i]) for i in range(3)))
    for ring in range(2):
        for s in range(sides):
            a0 = ring * sides + s
            a1 = ring * sides + (s + 1) % sides
            b0, b1 = a0 + sides, a1 + sides
            tris += [(a0, a1, b1), (a0, b1, b0)]
    return pts, tris


def mesh(sk):
    """The model: a tube around every bone (thicker along the body), each point's own bone kept for the rigger."""
    pts, tris, owner = [], [], []
    spine_names = ('spine', 'hips', 'chest', 'neck', 'core')
    for k, (name, parent, p) in enumerate(sk):
        if parent < 0:
            continue
        q = sk[parent][2]
        r = 0.11 if name.split('.')[0] in spine_names or name.startswith('spine') else 0.035
        if name.startswith('wing'):
            r = 0.05
        tp, tt = tube(q, p, r)
        base = len(pts)
        pts += tp
        tris += [(a + base, b + base, c + base) for a, b, c in tt]
        for i in range(len(tp)):
            ring = i // 8
            owner.append((parent, k, ring / 2.0))
    return pts, tris, owner


def glb(js, bn):
    while len(bn) % 4:
        bn.append(0)
    js['buffers'] = [{'byteLength': len(bn)}]
    import json
    text = json.dumps(js, separators=(',', ':')).encode()
    while len(text) % 4:
        text += b' '
    return b'glTF' + struct.pack('<II', 2, 12 + 8 + len(text) + 8 + len(bn)) + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(bn), 0x004E4942) + bytes(bn)


def _view(js, bn, data, fmt, count, kind, ct, minmax=None):
    while len(bn) % 4:
        bn.append(0)
    off = len(bn)
    bn += struct.pack('<%d%s' % (len(data), fmt), *data)
    js['bufferViews'].append({'buffer': 0, 'byteOffset': off, 'byteLength': len(bn) - off})
    a = {'bufferView': len(js['bufferViews']) - 1, 'componentType': ct, 'count': count, 'type': kind}
    if minmax:
        a['min'], a['max'] = minmax
    js['accessors'].append(a)
    return len(js['accessors']) - 1


def model_glb(pts, tris, colour=(0.42, 0.27, 0.17)):
    js = {'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': [0]}], 'nodes': [{'name': 'creature', 'mesh': 0}], 'bufferViews': [], 'accessors': [],
          'materials': [{'pbrMetallicRoughness': {'baseColorFactor': list(colour) + [1.0]}}]}
    bn = bytearray()
    lo = [min(p[i] for p in pts) for i in range(3)]
    hi = [max(p[i] for p in pts) for i in range(3)]
    pa = _view(js, bn, [x for p in pts for x in p], 'f', len(pts), 'VEC3', 5126, (lo, hi))
    ia = _view(js, bn, [i for t in tris for i in t], 'I', len(tris) * 3, 'SCALAR', 5125)
    js['meshes'] = [{'primitives': [{'attributes': {'POSITION': pa}, 'indices': ia, 'material': 0}]}]
    return glb(js, bn)


def rigger_glb(sk, pts, tris, owner, scale=0.5, move=(0.3, -0.1, 0.2)):
    """What a rigger hands back: its own copy of the model (scaled and moved, its points reversed), a skeleton whose
    joints turn (as UniRig's do), and a skin: each point on its bone and the next."""
    f = lambda p: tuple(p[i] * scale + move[i] for i in range(3))
    order = list(range(len(pts)))[::-1]
    back = {o: n for n, o in enumerate(order)}
    P = [f(pts[o]) for o in order]
    T = [(back[a], back[b], back[c]) for a, b, c in tris]
    js = {'asset': {'version': '2.0'}, 'scene': 0, 'nodes': [], 'bufferViews': [], 'accessors': []}
    bn = bytearray()
    # the joints: each turned a little about Y in its own frame (the skin's inverse binds take it out again)
    turn = (0.0, math.sin(0.15), 0.0, math.cos(0.15))
    nodes = []
    world = [f(p) for _, _, p in sk]
    for k, (name, parent, p) in enumerate(sk):
        nodes.append({'name': name})
    # world joint matrices: T(world) R(turn); local = inv(parent world) world
    import importlib.util
    import os
    here = os.path.dirname(os.path.realpath(__file__))
    spec = importlib.util.spec_from_file_location('forge_gait', os.path.join(here, '../../hearth-ui/apps/forge/helper/forge_gait.py'))
    G = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(G)
    wq = {}
    for k, (name, parent, p) in enumerate(sk):
        wq[k] = turn if parent < 0 else G.qmul(wq[parent], turn)
        if parent < 0:
            nodes[k]['translation'] = list(world[k])
        else:
            off = G.sub(world[k], world[parent])
            nodes[k]['translation'] = list(G.qrot(G.qinv(wq[parent]), off))
        nodes[k]['rotation'] = list(turn)
        if parent >= 0:
            nodes[parent].setdefault('children', []).append(k)
    mesh_node = len(nodes)
    nodes.append({'name': 'body', 'mesh': 0, 'skin': 0})
    js['nodes'] = nodes
    js['scenes'] = [{'nodes': [0, mesh_node]}]
    lo = [min(p[i] for p in P) for i in range(3)]
    hi = [max(p[i] for p in P) for i in range(3)]
    pa = _view(js, bn, [x for p in P for x in p], 'f', len(P), 'VEC3', 5126, (lo, hi))
    ia = _view(js, bn, [i for t in T for i in t], 'I', len(T) * 3, 'SCALAR', 5125)
    J, W = [], []
    for o in order:
        a, b, t = owner[o]
        J += [a, b, 0, 0]
        W += [1 - t, t, 0.0, 0.0]
    ja = _view(js, bn, J, 'H', len(P), 'VEC4', 5123)
    wa = _view(js, bn, W, 'f', len(P), 'VEC4', 5126)
    ibm = []
    for k in range(len(sk)):
        # inverse of T(world) R(wq)
        q = G.qinv(wq[k])
        m = G.mat_from_trs((0, 0, 0), q, (1, 1, 1))
        t = G.qrot(q, world[k])
        cols = [m[r][c] for c in range(3) for r in range(3)]
        ibm += [cols[0], cols[1], cols[2], 0.0, cols[3], cols[4], cols[5], 0.0, cols[6], cols[7], cols[8], 0.0, -t[0], -t[1], -t[2], 1.0]
    ib = _view(js, bn, ibm, 'f', len(sk), 'MAT4', 5126)
    js['meshes'] = [{'primitives': [{'attributes': {'POSITION': pa, 'JOINTS_0': ja, 'WEIGHTS_0': wa}, 'indices': ia}]}]
    js['skins'] = [{'joints': list(range(len(sk))), 'inverseBindMatrices': ib, 'skeleton': 0}]
    return glb(js, bn)
