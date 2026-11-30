#!/usr/bin/env python3
"""Hearth Forge's moves for any body (docs/mockups/checklists/forge-rig-animate.md; the owner, Nov 29: "needs to work on
anything from 2 legged things to 10 legged things and whatever else we create").

A rigged .glb in (UniRig's, Puppeteer's, or anyone's), its body worked out from the skeleton alone, and moves made for
that body written back into it as named glTF animations (Idle, Walk, Run, Turn left, Turn right, …) that games find by
name. Pure Python (no numpy): it runs in Hearth's own Python, and its tests run anywhere.

  forge_gait.py body IN.glb                       what the body is, as JSON (legs a side, arms, wings, tail, head)
  forge_gait.py animate IN.glb OUT.glb [--moves idle,walk,run,turn-left,turn-right] [--gait auto|steps|trot|tripod|
      wave|ripple] [--speed 0.9] [--stride short|usual|long] [--lift low|usual|high] [--body steady|sways|bobs]
      [--feel calm|creepy|hurt] [--fps 30] [--legs "0,0.5,…"]   the moves added (a move of the same name replaced)

How it moves: legs are the limbs whose ends rest on the floor; each gets a phase in the step (2 legs: steps; 4: trot;
6: tripod; more: wave or ripple, rear to front), is planted for the stance part of it and swung forward with a lift for
the rest, its chain bent to reach the foot (FABRIK, bone lengths kept, the knee kept on its own side). No legs: a wave
down the spine (slither). Wings flap, arms swing against the legs (or reach, with no legs). The moves are made in place
(the body stays where it is; the game moves it, at the speed the move says in its "extras").
"""
import json
import math
import os
import struct
import sys

UP = (0.0, 1.0, 0.0)

# ------------------------------------------------------------------ small vector and quaternion maths


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def length(a):
    return math.sqrt(dot(a, a))


def norm(a):
    n = length(a)
    return (a[0] / n, a[1] / n, a[2] / n) if n > 1e-9 else (0.0, 0.0, 0.0)


def qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)


def qinv(q):
    return (-q[0], -q[1], -q[2], q[3])


def qrot(q, v):
    t = qmul(qmul(q, (v[0], v[1], v[2], 0.0)), qinv(q))
    return (t[0], t[1], t[2])


def qaxis(axis, ang):
    a = norm(axis)
    s = math.sin(ang / 2)
    return (a[0] * s, a[1] * s, a[2] * s, math.cos(ang / 2))


def qnorm(q):
    n = math.sqrt(sum(x * x for x in q)) or 1.0
    return tuple(x / n for x in q)


def qarc(a, b):
    """The shortest turn taking direction a onto direction b."""
    a, b = norm(a), norm(b)
    d = dot(a, b)
    if d > 0.999999:
        return (0.0, 0.0, 0.0, 1.0)
    if d < -0.999999:
        ax = cross(a, (1.0, 0.0, 0.0))
        if length(ax) < 1e-6:
            ax = cross(a, (0.0, 0.0, 1.0))
        return qaxis(ax, math.pi)
    c = cross(a, b)
    return qnorm((c[0], c[1], c[2], 1.0 + d))


def mat_from_trs(t, r, s):
    x, y, z, w = r
    return [[(1 - 2 * (y * y + z * z)) * s[0], (2 * (x * y - z * w)) * s[1], (2 * (x * z + y * w)) * s[2], t[0]],
            [(2 * (x * y + z * w)) * s[0], (1 - 2 * (x * x + z * z)) * s[1], (2 * (y * z - x * w)) * s[2], t[1]],
            [(2 * (x * z - y * w)) * s[0], (2 * (y * z + x * w)) * s[1], (1 - 2 * (x * x + y * y)) * s[2], t[2]],
            [0.0, 0.0, 0.0, 1.0]]


def mmul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def quat_from_mat(m):
    """The rotation of a matrix (scale taken out of its columns first)."""
    cols = [norm((m[0][j], m[1][j], m[2][j])) for j in range(3)]
    r = [[cols[j][i] for j in range(3)] for i in range(3)]
    tr = r[0][0] + r[1][1] + r[2][2]
    if tr > 0:
        s = math.sqrt(tr + 1.0) * 2
        q = ((r[2][1] - r[1][2]) / s, (r[0][2] - r[2][0]) / s, (r[1][0] - r[0][1]) / s, 0.25 * s)
    elif r[0][0] > r[1][1] and r[0][0] > r[2][2]:
        s = math.sqrt(1.0 + r[0][0] - r[1][1] - r[2][2]) * 2
        q = (0.25 * s, (r[0][1] + r[1][0]) / s, (r[0][2] + r[2][0]) / s, (r[2][1] - r[1][2]) / s)
    elif r[1][1] > r[2][2]:
        s = math.sqrt(1.0 + r[1][1] - r[0][0] - r[2][2]) * 2
        q = ((r[0][1] + r[1][0]) / s, 0.25 * s, (r[1][2] + r[2][1]) / s, (r[0][2] - r[2][0]) / s)
    else:
        s = math.sqrt(1.0 + r[2][2] - r[0][0] - r[1][1]) * 2
        q = ((r[0][2] + r[2][0]) / s, (r[1][2] + r[2][1]) / s, 0.25 * s, (r[1][0] - r[0][1]) / s)
    return qnorm(q)


# ------------------------------------------------------------------ the .glb


class Fail(Exception):
    pass


def glb_read(path):
    with open(path, 'rb') as f:
        data = f.read()
    if data[:4] != b'glTF':
        raise Fail('not a .glb')
    js, bn, off = None, b'', 12
    while off + 8 <= len(data):
        ln, kind = struct.unpack_from('<II', data, off)
        chunk = data[off + 8: off + 8 + ln]
        if kind == 0x4E4F534A:
            js = json.loads(chunk.decode('utf-8'))
        elif kind == 0x004E4942:
            bn = chunk
        off += 8 + ln
    if js is None:
        raise Fail('a .glb without its JSON')
    return js, bytearray(bn)


def glb_write(path, js, bn):
    while len(bn) % 4:
        bn.append(0)
    if js.get('buffers'):
        js['buffers'][0]['byteLength'] = len(bn)
    else:
        js['buffers'] = [{'byteLength': len(bn)}]
    text = json.dumps(js, separators=(',', ':')).encode('utf-8')
    while len(text) % 4:
        text += b' '
    out = b'glTF' + struct.pack('<II', 2, 12 + 8 + len(text) + 8 + len(bn))
    out += struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(bn), 0x004E4942) + bytes(bn)
    tmp = path + '.part'
    with open(tmp, 'wb') as f:
        f.write(out)
    os.replace(tmp, path)


def add_floats(js, bn, values, kind, minmax=False):
    """Floats appended to the binary chunk as an accessor (SCALAR, VEC3 or VEC4); returns its index."""
    n = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[kind]
    while len(bn) % 4:
        bn.append(0)
    off = len(bn)
    flat = [float(x) for v in values for x in (v if isinstance(v, (tuple, list)) else (v,))]
    bn += struct.pack('<%df' % len(flat), *flat)
    js.setdefault('bufferViews', []).append({'buffer': 0, 'byteOffset': off, 'byteLength': len(flat) * 4})
    acc = {'bufferView': len(js['bufferViews']) - 1, 'componentType': 5126, 'count': len(values), 'type': kind}
    if minmax:
        cols = list(zip(*[(v if isinstance(v, (tuple, list)) else (v,)) for v in values]))
        acc['min'] = [min(c) for c in cols]
        acc['max'] = [max(c) for c in cols]
    js.setdefault('accessors', []).append(acc)
    return len(js['accessors']) - 1


# ------------------------------------------------------------------ the skeleton and the body


class Skeleton:
    """The first skin's joints: rest (local and world) and the tree."""

    def __init__(self, js):
        skins = js.get('skins') or []
        if not skins:
            raise Fail('it has no skeleton yet (rig it first)')
        nodes = js.get('nodes') or []
        self.joints = list(skins[0]['joints'])
        jset = set(self.joints)
        self.parent = {}
        for i, nd in enumerate(nodes):
            for c in nd.get('children') or []:
                self.parent[c] = i
        self.children = {j: [c for c in (nodes[j].get('children') or []) if c in jset] for j in self.joints}
        self.name = {j: nodes[j].get('name') or 'joint %d' % j for j in self.joints}
        self.lt, self.lr, self.ls = {}, {}, {}
        for j in self.joints:
            nd = nodes[j]
            if 'matrix' in nd:
                m = nd['matrix']
                mm = [[m[c * 4 + r] for c in range(4)] for r in range(4)]
                self.lt[j] = (mm[0][3], mm[1][3], mm[2][3])
                self.lr[j] = quat_from_mat(mm)
                self.ls[j] = tuple(length((mm[0][c], mm[1][c], mm[2][c])) for c in range(3))
            else:
                self.lt[j] = tuple(nd.get('translation') or (0.0, 0.0, 0.0))
                self.lr[j] = tuple(nd.get('rotation') or (0.0, 0.0, 0.0, 1.0))
                self.ls[j] = tuple(nd.get('scale') or (1.0, 1.0, 1.0))
        # the world above the skeleton (its parents outside the skin)
        def world_of(i):
            m = [[1.0 if r == c else 0.0 for c in range(4)] for r in range(4)]
            chain = []
            while i is not None:
                chain.append(i)
                i = self.parent.get(i)
            for k in reversed(chain):
                nd = nodes[k]
                if 'matrix' in nd:
                    mm = nd['matrix']
                    m = mmul(m, [[mm[c * 4 + r] for c in range(4)] for r in range(4)])
                else:
                    m = mmul(m, mat_from_trs(nd.get('translation') or (0, 0, 0), nd.get('rotation') or (0, 0, 0, 1), nd.get('scale') or (1, 1, 1)))
            return m
        self.roots = [j for j in self.joints if self.parent.get(j) not in jset]
        self.above = {r: (world_of(self.parent[r]) if r in self.parent else None) for r in self.roots}
        self.wp, self.wr = {}, {}
        for r in self.roots:
            base = self.above[r]
            bp = (base[0][3], base[1][3], base[2][3]) if base else (0.0, 0.0, 0.0)
            br = quat_from_mat(base) if base else (0.0, 0.0, 0.0, 1.0)
            bs = tuple(length((base[0][c], base[1][c], base[2][c])) for c in range(3)) if base else (1.0, 1.0, 1.0)
            self._walk(r, bp, br, bs)
        self.order = []
        for r in self.roots:
            self._order(r)

    def _walk(self, j, pp, pr, ps):
        t = self.lt[j]
        self.wp[j] = add(pp, qrot(pr, (t[0] * ps[0], t[1] * ps[1], t[2] * ps[2])))
        self.wr[j] = qnorm(qmul(pr, self.lr[j]))
        s = (ps[0] * self.ls[j][0], ps[1] * self.ls[j][1], ps[2] * self.ls[j][2])
        for c in self.children[j]:
            self._walk(c, self.wp[j], self.wr[j], s)

    def _order(self, j):
        self.order.append(j)
        for c in self.children[j]:
            self._order(c)

    def path_up(self, j, stop=None):
        out = [j]
        while self.parent.get(out[-1]) in self.children and out[-1] != stop:
            out.append(self.parent[out[-1]])
        return out


def body(sk):
    """What the body is: the spine, the legs (limbs whose ends rest on the floor), arms, wings, tail, head; which way
    it faces; left and right."""
    pts = [sk.wp[j] for j in sk.joints]
    floor = min(p[1] for p in pts)
    top = max(p[1] for p in pts)
    height = max(top - floor, 1e-6)
    size = max(max(p[i] for p in pts) - min(p[i] for p in pts) for i in range(3))
    leaves = [j for j in sk.joints if not sk.children[j]]
    root = max(sk.roots, key=lambda r: len(sk.order))
    # branch points: a joint with two or more children
    def is_branch(j):
        return len(sk.children[j]) >= 2
    # each leaf's limb: from the leaf up to the first branch point (not included)
    limbs = []
    for lf in leaves:
        chain = [lf]
        while chain[-1] in sk.parent and sk.parent[chain[-1]] in sk.children and not is_branch(sk.parent[chain[-1]]):
            chain.append(sk.parent[chain[-1]])
        base = sk.parent.get(chain[-1]) if sk.parent.get(chain[-1]) in sk.children else None
        limbs.append({'chain': list(reversed(chain)), 'base': base, 'leaf': lf})
    # the trunk: what's left once every limb (a leaf's chain up to its branch point) is taken off; the spine is the
    # longest path through it, carried on into a head and a tail (the end limbs that go on the same way and don't
    # reach the floor). A body with no branches at all (a snake) is all spine.
    in_limb = set(j for lm in limbs for j in lm['chain'])

    def is_leg(ch):
        """A limb that comes down to the floor from where it joins the body (not a tail lying along it)."""
        if len(ch) < 2:
            return False
        top, foot = sk.wp[ch[0]], sk.wp[ch[-1]]
        span = sum(length(sub(sk.wp[ch[i + 1]], sk.wp[ch[i]])) for i in range(len(ch) - 1))
        return foot[1] - floor < 0.12 * max(height, span) and top[1] - foot[1] > 0.4 * span
    core = [j for j in sk.joints if j not in in_limb]

    def adj(j, allowed):
        nb = list(sk.children[j]) + ([sk.parent[j]] if sk.parent.get(j) in sk.children else [])
        return [k for k in nb if k in allowed]

    def far(j0, allowed):
        dist, prev, stack = {j0: 0.0}, {j0: None}, [j0]
        while stack:
            j = stack.pop()
            for k in adj(j, allowed):
                if k not in dist:
                    dist[k] = dist[j] + length(sub(sk.wp[k], sk.wp[j]))
                    prev[k] = j
                    stack.append(k)
        end = max(dist, key=dist.get)
        path, k = [], end
        while k is not None:
            path.append(k)
            k = prev[k]
        return end, path
    if not core:
        allowed = set(sk.joints)
        a, _ = far(root, allowed)
        _, spine = far(a, allowed)
    else:
        allowed = set(core)
        a, _ = far(core[0], allowed)
        _, spine = far(a, allowed)
        if len(spine) == 1:
            spine = list(spine)
        # carry the spine on through the end limbs that go its way (a neck and head, a tail)
        def extend(end, inner):
            d0 = norm(sub(sk.wp[end], sk.wp[inner])) if inner is not None else None
            best, score = None, 0.0
            for lm in limbs:
                if lm['base'] != end or is_leg(lm['chain']):
                    continue
                d = norm(sub(sk.wp[lm['leaf']], sk.wp[end]))
                c = dot(d, d0) if d0 else (1.0 if d[1] > 0.7 else 0.0)
                if c > max(score, 0.6):
                    best, score = lm, c
            return best['chain'] if best else []
        if len(spine) == 1:
            # one joint where everything meets (a snake whose tail branches at its root): the spine is the two
            # limbs from it that go most opposite ways, longest first, neither of them a leg
            c = spine[0]
            cand = [lm for lm in limbs if lm['base'] == c and not is_leg(lm['chain'])]
            best, bscore = None, 0.4
            for x in range(len(cand)):
                for y in range(x + 1, len(cand)):
                    dx = norm(sub(sk.wp[cand[x]['leaf']], sk.wp[c]))
                    dy = norm(sub(sk.wp[cand[y]['leaf']], sk.wp[c]))
                    sc = -dot(dx, dy)
                    if sc > bscore:
                        best, bscore = (cand[x], cand[y]), sc
            if best:
                a_, b_ = sorted(best, key=lambda lm: -sum(length(sub(sk.wp[lm['chain'][i + 1]], sk.wp[lm['chain'][i]])) for i in range(len(lm['chain']) - 1)))
                spine = list(reversed(b_['chain'])) + [c] + a_['chain']
        else:
            head_end = extend(spine[-1], spine[-2])
            tail_end = extend(spine[0], spine[1])
            spine = list(reversed(tail_end)) + spine + head_end
    sset = set(spine)
    # facing: along the spine, flat on the floor; its front is the end that's higher (heads ride above tails), or,
    # level, the end nearer the legs' middle reaching forward
    fa, fb = sk.wp[spine[0]], sk.wp[spine[-1]]
    along = (fb[0] - fa[0], 0.0, fb[2] - fa[2])
    upright = length(along) < 0.35 * height  # a body standing up (two legs, a person): face +Z, the glTF front
    if upright:
        fwd = (0.0, 0.0, 1.0)
    else:
        fwd = norm(along)
        if fa[1] > fb[1] + 0.05 * height:
            fwd = mul(fwd, -1.0)
    side_ax = norm(cross(UP, fwd))  # +: the body's left (glTF: +X is left when facing +Z)
    centre = mul(add(fa, fb), 0.5) if not upright else sk.wp[root]
    out = {'legs': [], 'arms': [], 'wings': [], 'tail': None, 'head': None, 'spine': spine, 'floor': floor,
           'height': height, 'size': size, 'forward': fwd, 'left': side_ax, 'upright': upright, 'root': root}
    for lm in limbs:
        lf = lm['leaf']
        if lf in sset:
            continue
        ch = lm['chain']
        p = sk.wp[lf]
        reach = length(sub(p, sk.wp[ch[0]])) if len(ch) > 1 else 0.0
        if len(ch) < 2 or reach < 0.04 * size:
            continue  # a jaw, a toe, a finger: not a limb that moves the body
        lat = dot(sub(p, centre), side_ax)
        fwdpos = dot(sub(sk.wp[ch[0]], centre), fwd)
        rec = {'chain': ch, 'side': 'left' if lat > 0 else 'right', 'along': fwdpos, 'name': sk.name[lf]}
        if is_leg(ch):
            out['legs'].append(rec)
        elif p[1] - sk.wp[ch[0]][1] > 0.25 * reach and abs(lat) > 0.6 * reach and reach > 0.35 * size:
            out['wings'].append(rec)
        else:
            out['arms'].append(rec)
    # spine ends: the head is the front one, the tail the back one (when there's more spine past the legs)
    if len(spine) >= 2:
        front = spine[-1] if dot(sub(sk.wp[spine[-1]], sk.wp[spine[0]]), fwd) >= 0 else spine[0]
        back = spine[0] if front == spine[-1] else spine[-1]
        out['head'] = front
        if not upright:
            # a tail: two or more joints of spine behind the back legs (or, with no legs, past the body's back end)
            back_leg = min(l['along'] for l in out['legs']) if out['legs'] else None
            behind = [j for j in spine if back_leg is not None and dot(sub(sk.wp[j], centre), fwd) < back_leg - 0.05 * size]
            if back_leg is None:
                behind = [j for j in spine if sk.parent.get(j) in sk.children and len(sk.children[sk.parent[j]]) >= 2 and j != spine[-1]]
            if len(behind) >= 2 and length(sub(sk.wp[back], sk.wp[behind[-1] if back == spine[0] else behind[0]])) >= 0.0:
                out['tail'] = back
        if upright:
            out['head'] = max(spine, key=lambda j: sk.wp[j][1])
            out['tail'] = None
    # a leg's pair number, rear to front, per side
    for side in ('left', 'right'):
        ls = sorted([l for l in out['legs'] if l['side'] == side], key=lambda l: l['along'])
        for i, l in enumerate(ls):
            l['index'] = i
    out['legs'].sort(key=lambda l: (l['side'], l['index']))
    return out


def describe(sk, bd):
    nl = len(bd['legs'])
    left = sum(1 for l in bd['legs'] if l['side'] == 'left')
    words = []
    words.append('a body standing up' if bd['upright'] else 'a long body')
    words.append('on %d legs' % nl if nl else 'with no legs')
    if bd['arms']:
        words.append('%d arm%s' % (len(bd['arms']), '' if len(bd['arms']) == 1 else 's'))
    if bd['wings']:
        words.append('%d wing%s' % (len(bd['wings']), '' if len(bd['wings']) == 1 else 's'))
    words.append('a head' if bd['head'] is not None else 'no head')
    words.append('a tail' if bd['tail'] is not None else 'no tail')
    joints = sorted({len(l['chain']) - 1 for l in bd['legs']}) if bd['legs'] else []
    return {
        'says': (words[0] + ' ' + ', '.join(words[1:])).capitalize(),
        'legs': nl, 'legsLeft': left, 'legsRight': nl - left, 'arms': len(bd['arms']), 'wings': len(bd['wings']),
        'head': bd['head'] is not None, 'tail': bd['tail'] is not None, 'upright': bd['upright'],
        'mirrored': left == nl - left, 'jointsPerLeg': joints, 'bones': len(sk.joints),
        'gait': default_gait(bd), 'moves': default_moves(bd),
        'legNames': [('%s %d' % (l['side'].capitalize(), l['index'] + 1)) for l in bd['legs']],
    }


def default_gait(bd):
    n = len(bd['legs'])
    if n == 0:
        return 'slither' if not bd['wings'] else 'flap'
    if n <= 2:
        return 'steps'
    if n <= 4:
        return 'trot'
    if n <= 6:
        return 'tripod'
    return 'wave'


def default_moves(bd):
    n = len(bd['legs'])
    if n == 0 and bd['wings']:
        return ['Idle', 'Fly', 'Glide', 'Land']
    if n == 0 and bd['arms']:
        return ['Idle', 'Reach', 'Pull itself']
    if n == 0:
        return ['Idle', 'Slither', 'Turn left', 'Turn right']
    out = ['Idle', 'Walk', 'Run', 'Turn left', 'Turn right']
    if bd['wings']:
        out += ['Fly']
    return out


# ------------------------------------------------------------------ gaits


def phases(bd, gait):
    """Each leg's place in the step (0…1) and the part of the step its foot is down (duty)."""
    legs = bd['legs']
    n = len(legs)
    ph = {}
    if gait == 'steps' or n <= 2:
        for l in legs:
            ph[id(l)] = (0.0 if l['side'] == 'left' else 0.5) + 0.0 * l['index']
        return ph, 0.62
    per = {}
    for l in legs:
        per.setdefault(l['side'], []).append(l)
    if gait == 'trot' or n <= 4:
        # diagonals together: left front with right back
        for l in legs:
            k = per[l['side']]
            front = l['index'] == len(k) - 1
            ph[id(l)] = 0.0 if (l['side'] == 'left') == front else 0.5
        return ph, 0.6
    if gait == 'tripod':
        for l in legs:
            ph[id(l)] = 0.0 if (l['index'] + (0 if l['side'] == 'left' else 1)) % 2 == 0 else 0.5
        return ph, 0.55
    # wave (metachronal, rear to front; the sides half a step apart) or ripple (a quarter apart)
    off = 0.5 if gait == 'wave' else 0.25
    for side, k in per.items():
        m = len(k)
        for l in k:
            ph[id(l)] = ((l['index'] / m) + (0.0 if side == 'left' else off)) % 1.0
    return ph, 0.72 if gait == 'wave' else 0.66


STRIDE = {'short': 0.16, 'usual': 0.26, 'long': 0.38}     # of the body's size
LIFT = {'low': 0.04, 'usual': 0.08, 'high': 0.14}         # of the body's height


def fabrik(chain_pts, lens, target, pole, iters=12):
    """Joint positions reaching for target, the first one fixed, bone lengths kept, bent toward pole."""
    p = [tuple(x) for x in chain_pts]
    root = p[0]
    total = sum(lens)
    if length(sub(target, root)) >= total * 0.9999:
        d = norm(sub(target, root))
        out = [root]
        for L in lens:
            out.append(add(out[-1], mul(d, L)))
        return out
    # start bent toward the pole so the knee keeps its side
    for i in range(1, len(p) - 1):
        p[i] = add(p[i], mul(norm(sub(pole, p[i])), 0.05 * total))
    for _ in range(iters):
        p[-1] = target
        for i in range(len(p) - 2, -1, -1):
            p[i] = add(p[i + 1], mul(norm(sub(p[i], p[i + 1])), lens[i]))
        p[0] = root
        for i in range(1, len(p)):
            p[i] = add(p[i - 1], mul(norm(sub(p[i], p[i - 1])), lens[i - 1]))
        if length(sub(p[-1], target)) < 1e-4 * total:
            break
    return p


class Pose:
    """World turns per joint for one frame, made into the joints' own (local) turns at the end."""

    def __init__(self, sk):
        self.sk = sk
        self.world = dict(sk.wr)
        self.root_move = (0.0, 0.0, 0.0)

    def turn_subtree(self, j, q, about=None):
        """Turns joint j (and so everything under it) by q in the world, about j itself."""
        for k in self._sub(j):
            self.world[k] = qnorm(qmul(q, self.world[k]))

    def _sub(self, j):
        out, stack = [], [j]
        while stack:
            k = stack.pop()
            out.append(k)
            stack.extend(self.sk.children[k])
        return out

    def positions(self):
        """World positions from the world turns (rest lengths)."""
        sk = self.sk
        pos = {}
        for r in sk.roots:
            pos[r] = add(sk.wp[r], self.root_move)
        for j in sk.order:
            for c in sk.children[j]:
                off = sub(sk.wp[c], sk.wp[j])
                q = qmul(self.world[j], qinv(sk.wr[j]))
                pos[c] = add(pos[j], qrot(q, off))
        return pos

    def local(self):
        sk = self.sk
        out = {}
        for j in sk.joints:
            p = sk.parent.get(j)
            if p in sk.children:
                out[j] = qnorm(qmul(qinv(self.world[p]), self.world[j]))
            else:
                base = sk.above.get(j)
                br = quat_from_mat(base) if base else (0.0, 0.0, 0.0, 1.0)
                out[j] = qnorm(qmul(qinv(br), self.world[j]))
        return out


def reach(pose, chain, target, pole):
    """Bends a limb chain (root first) so its end reaches target, each joint turned in the world."""
    sk = pose.sk
    pos = pose.positions()
    pts = [pos[j] for j in chain]
    lens = [length(sub(sk.wp[chain[i + 1]], sk.wp[chain[i]])) for i in range(len(chain) - 1)]
    new = fabrik(pts, lens, target, pole)
    for i in range(len(chain) - 1):
        pos = pose.positions()
        cur = sub(pos[chain[i + 1]], pos[chain[i]])
        want = sub(new[i + 1], new[i])
        q = qarc(cur, want)
        pose.turn_subtree(chain[i], q)


def make_move(sk, bd, move, opts):
    """A move as frames: (times, {joint: [local turns]}, [root moves])."""
    fps = int(opts.get('fps', 30))
    gait = opts.get('gait', 'auto')
    if gait == 'auto':
        gait = default_gait(bd)
    size, height = bd['size'], bd['height']
    fwd, left = bd['forward'], bd['left']
    stride = STRIDE.get(opts.get('stride', 'usual'), 0.26) * size
    lift = LIFT.get(opts.get('lift', 'usual'), 0.08) * height
    feel = opts.get('feel', 'calm')
    sway = {'steady': 0.0, 'sways': 1.0, 'bobs': 0.6}.get(opts.get('body', 'sways'), 1.0)
    bob = {'steady': 0.0, 'sways': 0.35, 'bobs': 1.0}.get(opts.get('body', 'sways'), 0.35)
    m = move.lower()
    run = m == 'run'
    turn = 1 if m == 'turn left' else -1 if m == 'turn right' else 0
    idle = m == 'idle'
    if run:
        stride *= 1.5
        lift *= 1.4
    cycle = {'idle': 3.0, 'run': 0.7, 'turn left': 1.2, 'turn right': 1.2}.get(m, 1.2)
    if feel == 'creepy':
        cycle *= 1.1
    elif feel == 'hurt':
        cycle *= 1.35
    frames = max(2, int(round(cycle * fps)))
    ph, duty = phases(bd, gait) if bd['legs'] else ({}, 0.6)
    if run:
        duty = max(0.35, duty - 0.22)
    if opts.get('legs'):
        try:
            given = [float(x) for x in str(opts['legs']).split(',')]
            for l, v in zip(bd['legs'], given):
                ph[id(l)] = v % 1.0
        except ValueError:
            pass
    rest_feet = {id(l): sk.wp[l['chain'][-1]] for l in bd['legs']}
    times, tracks, roots = [], {j: [] for j in sk.joints}, []
    import random
    rnd = random.Random(7)
    twitch = {id(l): rnd.random() for l in bd['legs']}
    for f in range(frames + 1):
        t = (f % frames) / frames
        pose = Pose(sk)
        # the body: bob and sway (twice a step for two legs, once for more), a slow breath when idle
        if idle:
            breathe = math.sin(2 * math.pi * t)
            pose.root_move = mul(UP, 0.012 * height * breathe)
        else:
            beats = 2 if len(bd['legs']) <= 2 else 1
            pose.root_move = mul(UP, -bob * 0.03 * height * abs(math.sin(math.pi * beats * t)))
            if sway and bd['spine']:
                q = qaxis(fwd, sway * 0.05 * math.sin(2 * math.pi * t))
                pose.turn_subtree(bd['root'], q)
        if turn:
            pose.turn_subtree(bd['root'], qaxis(UP, turn * 0.18 * math.sin(math.pi * t)))
        # no legs: a wave down the spine (slither); a head that looks about when idle
        if not bd['legs'] and bd['spine'] and not bd['wings']:
            n = len(bd['spine'])
            amp = (0.04 if idle else 0.22) * (1.0 if feel != 'hurt' else 0.6)
            for i, j in enumerate(bd['spine'][1:], 1):
                a = amp * math.sin(2 * math.pi * (t - i / max(n, 1) * 1.5)) + turn * 0.04
                pose.turn_subtree(j, qaxis(UP, a))
        # wings: flap (a slow fold when idle)
        for w in bd['wings']:
            sign = 1.0 if w['side'] == 'left' else -1.0
            a = (0.08 if idle else 0.6) * math.sin(2 * math.pi * t) * sign
            pose.turn_subtree(w['chain'][0], qaxis(fwd, a))
        # arms: swing against the legs; with no legs, reach and pull
        for k, ar in enumerate(bd['arms']):
            sign = 1.0 if ar['side'] == 'left' else -1.0
            if idle:
                a = 0.03 * math.sin(2 * math.pi * (t + k * 0.13))
            elif bd['legs']:
                a = (0.45 if run else 0.3) * math.sin(2 * math.pi * t) * sign
            else:
                a = 0.5 * math.sin(2 * math.pi * (t + k / max(1, len(bd['arms']))))
            pose.turn_subtree(ar['chain'][0], qaxis(left, a))
        # legs: planted in stance, swung forward with a lift; feet found by reaching for them
        pos = pose.positions()
        for l in bd['legs']:
            ch = l['chain']
            foot0 = rest_feet[id(l)]
            hip = pos[ch[0]]
            if idle:
                u = (t + twitch[id(l)]) % 1.0
                tw = 0.0
                if feel == 'creepy' and u < 0.08:
                    tw = math.sin(u / 0.08 * math.pi) * lift * 0.6
                target = add(foot0, mul(UP, tw))
            else:
                u = (t - ph.get(id(l), 0.0)) % 1.0
                if turn:
                    tang = norm(cross(UP, sub(foot0, sk.wp[bd['root']])))
                    dirv = mul(tang, turn)
                else:
                    dirv = fwd
                if u < duty:
                    s = u / duty
                    target = add(foot0, mul(dirv, stride * (0.5 - s)))
                else:
                    s = (u - duty) / (1 - duty)
                    target = add(add(foot0, mul(dirv, stride * (-0.5 + s))), mul(UP, lift * math.sin(math.pi * s)))
            target = (target[0], max(target[1], bd['floor']), target[2])
            # the knee's side: where it was at rest, past the line hip … foot
            mid = sk.wp[ch[len(ch) // 2]] if len(ch) > 2 else add(mul(add(sk.wp[ch[0]], sk.wp[ch[-1]]), 0.5), mul(UP, 0.1 * height))
            pole = add(mid, mul(UP, 0.2 * height))
            reach(pose, ch, target, add(pole, pose.root_move))
            pos = pose.positions()
        loc = pose.local()
        times.append(f / fps)
        for j in sk.joints:
            tracks[j].append(loc[j])
        roots.append(pose.root_move)
    speed = 0.0 if (idle or turn) else stride / (cycle * duty)
    return times, tracks, roots, {'gait': gait if bd['legs'] else default_gait(bd), 'speed': round(speed, 4), 'loop': True,
                                  'seconds': round(cycle, 3), 'frames': frames}


def add_moves(js, bn, sk, bd, moves, opts):
    """Each move written as a glTF animation (one turn track per joint, the root's movement), named as asked; a move
    of the same name is replaced. Returns what was made."""
    anims = [a for a in (js.get('animations') or []) if a.get('name') not in moves]
    made = []
    for mv in moves:
        times, tracks, roots, info = make_move(sk, bd, mv, opts)
        tin = add_floats(js, bn, times, 'SCALAR', minmax=True)
        samplers, channels = [], []
        for j in sk.joints:
            out = add_floats(js, bn, tracks[j], 'VEC4')
            samplers.append({'input': tin, 'output': out, 'interpolation': 'LINEAR'})
            channels.append({'sampler': len(samplers) - 1, 'target': {'node': j, 'path': 'rotation'}})
        for r in sk.roots:
            base = sk.lt[r]
            vals = [add(base, rm) if sk.above.get(r) is None else add(base, qrot(qinv(quat_from_mat(sk.above[r])), rm)) for rm in roots]
            out = add_floats(js, bn, vals, 'VEC3')
            samplers.append({'input': tin, 'output': out, 'interpolation': 'LINEAR'})
            channels.append({'sampler': len(samplers) - 1, 'target': {'node': r, 'path': 'translation'}})
        anims.append({'name': mv, 'samplers': samplers, 'channels': channels, 'extras': {'hearthForge': info}})
        made.append(dict(info, name=mv))
    js['animations'] = anims
    return made


MOVE_NAMES = {'idle': 'Idle', 'walk': 'Walk', 'run': 'Run', 'turn-left': 'Turn left', 'turn-right': 'Turn right',
              'slither': 'Slither', 'fly': 'Fly'}


def animate(src, dst, moves=None, **opts):
    js, bn = glb_read(src)
    sk = Skeleton(js)
    bd = body(sk)
    names = [MOVE_NAMES.get(m.strip().lower(), m.strip()) for m in (moves or [])] or default_moves(bd)
    # walking moves for a body with no legs are its slither
    if not bd['legs']:
        names = ['Slither' if n in ('Walk', 'Run') else n for n in names]
    made = add_moves(js, bn, sk, bd, names, opts)
    glb_write(dst, js, bn)
    return {'body': describe(sk, bd), 'moves': made}


def main(argv):
    if len(argv) >= 2 and argv[0] == 'body':
        js, _ = glb_read(argv[1])
        sk = Skeleton(js)
        print(json.dumps(describe(sk, body(sk))))
        return 0
    if len(argv) >= 3 and argv[0] == 'animate':
        opts, i = {}, 3
        while i < len(argv):
            if argv[i].startswith('--') and i + 1 < len(argv):
                opts[argv[i][2:]] = argv[i + 1]
                i += 2
            else:
                i += 1
        moves = [m for m in opts.pop('moves', '').split(',') if m.strip()]
        print(json.dumps(animate(argv[1], argv[2], moves, **opts)))
        return 0
    print(__doc__.strip(), file=sys.stderr)
    return 2


if __name__ == '__main__':
    try:
        sys.exit(main(sys.argv[1:]))
    except Fail as e:
        print(json.dumps({'ok': False, 'error': str(e)}))
        sys.exit(1)
