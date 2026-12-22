#!/usr/bin/env python3
"""Hearth Forge's generators (docs/mockups/checklists/forge-generators.md; boards 01-characters, 02-clothing,
03-weapons-items, 04-monsters). Built into the app with hearth-forge.py and written next to it.

Random + sliders: a weapon, an item or a monster made from parts here, in pure Python (no numpy, no graphics card;
it runs on the device Forge is open on, in well under a second, and its tests run anywhere). Each one is a folder
in ~/Hearth/Forge/<weapons|items|monsters>/<name>/ with:

  - model.glb: the shape, its parts each with their own material (colour, metal, roughness, glow);
  - gen.json: what it was made from (the kind, every slider, the locks, the seed), its name, its card and its game
    numbers (attack, speed, weight in pounds, where it drops; a monster's level, health, attacks and drops);
  - a monster also gets its skeleton and skin here (rig-raw.json, then forge_rig.py's rigged.glb, rig.json and its
    moves: Idle, Walk, Run, Attack, Hit, Die), so Rig it and Animate it show it like any rigged model.

Characters and clothing are recipes for the anime game's character creator (hearth-engine hearth-charmaker): which
hair, outfit pieces, colours, extras and body, picked from the creator's own part packs (its mods folder), and drawn
by the creator itself. Every character is an adult and always clothed: no slider or word changes that.

  forge_gen.py roll KIND [SETTINGS.json] [--n 6] [--into DIR]   six (or n) new ones; prints their folders
  forge_gen.py make KIND SETTINGS.json --into DIR                 one, exactly as asked (the picked one again)
  forge_gen.py words KIND "a cursed black axe"                    what the words set (the sliders, as JSON)
  forge_gen.py monster-asks SETTINGS.json [--n 6] [--roll off]    what the Nvidia PC is asked for AI monsters (prompts)
  forge_gen.py kinds                                              every kind and its choices (the app's lists)
  forge_gen.py picture DIR                                        a character's or outfit's pictures, by the creator
  forge_gen.py send-character DIR [--as hero]                     into the creator's own characters folder
"""
import json
import math
import os
import random
import re
import struct
import sys
import time

HERE = os.path.dirname(os.path.realpath(__file__))
HOME = os.path.expanduser('~')
FORGE = os.environ.get('HEARTH_FORGE_DIR') or os.path.join(HOME, 'Hearth', 'Forge')
IN = 0.0254  # metres in an inch
FT = 0.3048
LB = 0.45359237


class Fail(Exception):
    pass


# ---------------------------------------------------------------- materials

def mat(color, metal=0.0, rough=0.6, glow=None, alpha=1.0):
    return {'color': list(color), 'metal': metal, 'rough': rough, 'glow': list(glow) if glow else None, 'alpha': alpha}


METALS = {
    'Steel': mat((0.72, 0.74, 0.78), 1.0, 0.32),
    'Black iron': mat((0.16, 0.16, 0.18), 1.0, 0.45),
    'Moon steel': mat((0.78, 0.86, 0.96), 1.0, 0.22),
    'Mithril': mat((0.86, 0.9, 0.92), 1.0, 0.15),
    'Bronze': mat((0.72, 0.48, 0.24), 1.0, 0.38),
    'Bone': mat((0.86, 0.82, 0.7), 0.0, 0.7),
    'Crystal': mat((0.62, 0.86, 1.0), 0.0, 0.05, alpha=0.75),
    'Obsidian': mat((0.06, 0.05, 0.08), 0.0, 0.12),
    'Wood': mat((0.42, 0.27, 0.14), 0.0, 0.8),
}
GUARDS = {'Gold': mat((0.86, 0.66, 0.28), 1.0, 0.28), 'Silver': mat((0.86, 0.86, 0.88), 1.0, 0.25), 'Steel': METALS['Steel'],
          'Black iron': METALS['Black iron'], 'Bronze': METALS['Bronze'], 'Bone': METALS['Bone']}
GRIPS = {'Leather': mat((0.22, 0.13, 0.08), 0.0, 0.85), 'Wrapped cloth': mat((0.5, 0.1, 0.12), 0.0, 0.9), 'Wood': METALS['Wood'],
         'Sharkskin': mat((0.85, 0.85, 0.8), 0.0, 0.7), 'Black leather': mat((0.06, 0.05, 0.05), 0.0, 0.8)}
ELEMENTS = {'None': None, 'Fire': (1.0, 0.42, 0.12), 'Ice': (0.5, 0.85, 1.0), 'Lightning': (0.95, 0.9, 0.35), 'Dark': (0.55, 0.2, 0.9),
            'Holy': (1.0, 0.92, 0.6)}
RARITIES = ('Common', 'Rare', 'Epic', 'Legendary', 'Mythic')
GEM = {'None': (0.8, 0.1, 0.15), 'Fire': (1.0, 0.25, 0.08), 'Ice': (0.45, 0.85, 1.0), 'Lightning': (1.0, 0.9, 0.2), 'Dark': (0.5, 0.1, 0.85),
       'Holy': (1.0, 0.95, 0.75)}


# ---------------------------------------------------------------- the mesh

class Model:
    """Parts with their own material; points in metres, Y up, the front +Z. Each point can carry its bones."""

    def __init__(self):
        self.parts = []  # (material, points, triangles)
        self.bones = []  # for each part: per point [(joint, weight)…] or None

    def add(self, m, pts, tris, bones=None):
        if pts and tris:
            self.parts.append((m, [tuple(map(float, p)) for p in pts], [tuple(t) for t in tris]))
            self.bones.append(bones)

    def faces(self):
        return sum(len(t) for _, _, t in self.parts)

    def points(self):
        return sum(len(p) for _, p, _ in self.parts)

    def bounds(self):
        lo, hi = [1e9] * 3, [-1e9] * 3
        for _, pts, _ in self.parts:
            for p in pts:
                for i in range(3):
                    lo[i], hi[i] = min(lo[i], p[i]), max(hi[i], p[i])
        return lo, hi

    def volume(self):
        """The closed parts' volume (m³), by the divergence theorem; open parts count as nothing."""
        v = 0.0
        for _, pts, tris in self.parts:
            for a, b, c in tris:
                pa, pb, pc = pts[a], pts[b], pts[c]
                v += (pa[0] * (pb[1] * pc[2] - pb[2] * pc[1]) - pa[1] * (pb[0] * pc[2] - pb[2] * pc[0]) + pa[2] * (pb[0] * pc[1] - pb[1] * pc[0])) / 6.0
        return abs(v)


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def add3(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def norm(a):
    L = math.sqrt(dot(a, a)) or 1e-9
    return (a[0] / L, a[1] / L, a[2] / L)


def frame(d):
    d = norm(d)
    up = (0, 1, 0) if abs(d[1]) < 0.9 else (1, 0, 0)
    u = norm(cross(up, d))
    v = cross(d, u)
    return d, u, v


def lathe(profile, sides=16, y0=0.0, x=0.0, z=0.0, squash=1.0):
    """Turned round the Y axis: profile is [(radius, height)…] bottom to top; closed with caps."""
    pts, tris = [], []
    for r, h in profile:
        for s in range(sides):
            t = 2 * math.pi * s / sides
            pts.append((x + r * math.cos(t), y0 + h, z + r * math.sin(t) * squash))
    for k in range(len(profile) - 1):
        for s in range(sides):
            a, b = k * sides + s, k * sides + (s + 1) % sides
            tris += [(a, b + sides, b), (a, a + sides, b + sides)]
    bot = len(pts)
    pts.append((x, y0 + profile[0][1], z))
    top = len(pts)
    pts.append((x, y0 + profile[-1][1], z))
    last = (len(profile) - 1) * sides
    for s in range(sides):
        tris.append((bot, s, (s + 1) % sides))
        tris.append((top, last + (s + 1) % sides, last + s))
    return pts, tris


def sweep(path, radii, sides=10, squash=1.0, cap=True, closed=False):
    """A tube along path with a radius at each point (squash: its width across against up; closed: a ring whose
    last point is its first)."""
    pts, tris = [], []
    n = len(path)
    u = None
    for i, c in enumerate(path):
        if closed:
            d = sub(path[(i + 1) % (n - 1)], path[(i - 1) % (n - 1)])
        else:
            d = sub(path[min(i + 1, n - 1)], path[max(i - 1, 0)])
        # the ring's own frame carried along the path (never flips, so nothing twists or cracks)
        d = norm(d)
        if u is None:
            _, u, v = frame(d)
        else:
            u = sub(u, mul(d, dot(u, d)))
            u = norm(u) if dot(u, u) > 1e-12 else frame(d)[1]
            v = cross(d, u)
        r = radii[i]
        for s in range(sides):
            t = 2 * math.pi * s / sides
            pts.append(add3(c, add3(mul(u, r * math.cos(t)), mul(v, r * math.sin(t) * squash))))
    for i in range(n - 1):
        for s in range(sides):
            a, b = i * sides + s, i * sides + (s + 1) % sides
            tris += [(a, b, b + sides), (a, b + sides, a + sides)]
    if cap:
        b0 = len(pts)
        pts.append(path[0])
        b1 = len(pts)
        pts.append(path[-1])
        last = (n - 1) * sides
        for s in range(sides):
            tris.append((b0, (s + 1) % sides, s))
            tris.append((b1, last + s, last + (s + 1) % sides))
    return pts, tris


def ellipsoid(c, r, rings=10, sides=14):
    pts, tris = [], []
    for i in range(rings + 1):
        th = math.pi * i / rings
        for s in range(sides):
            ph = 2 * math.pi * s / sides
            pts.append((c[0] + r[0] * math.sin(th) * math.cos(ph), c[1] + r[1] * math.cos(th), c[2] + r[2] * math.sin(th) * math.sin(ph)))
    for i in range(rings):
        for s in range(sides):
            a, b = i * sides + s, i * sides + (s + 1) % sides
            tris += [(a, b, b + sides), (a, b + sides, a + sides)]
    return pts, tris


def box(c, h, rot_y=0.0):
    """A box centred at c with half-sizes h, turned about Y."""
    cs, sn = math.cos(rot_y), math.sin(rot_y)
    pts = []
    for x in (-1, 1):
        for y in (-1, 1):
            for z in (-1, 1):
                px, pz = x * h[0], z * h[2]
                pts.append((c[0] + px * cs + pz * sn, c[1] + y * h[1], c[2] - px * sn + pz * cs))
    f = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]
    return pts, f


def cone(base, tip, r, sides=10):
    return sweep([base, tip], [r, 0.0005], sides)


def slab(outline, thick, y_axis=(0, 1, 0), x_axis=(1, 0, 0), origin=(0, 0, 0), bevel=0.35):
    """A flat shape (outline [(x, y)…] counter-clockwise, as a fan from its middle) with a thickness that thins to
    its edges (a blade: the middle `thick`, the edge thick * bevel)."""
    z_axis = norm(cross(x_axis, y_axis))
    cx = sum(p[0] for p in outline) / len(outline)
    cy = sum(p[1] for p in outline) / len(outline)
    n = len(outline)

    def at(x, y, z):
        return add3(origin, add3(add3(mul(x_axis, x), mul(y_axis, y)), mul(z_axis, z)))
    pts = [at(cx, cy, thick / 2), at(cx, cy, -thick / 2)]
    for x, y in outline:
        pts.append(at(x, y, thick * bevel / 2))
    for x, y in outline:
        pts.append(at(x, y, -thick * bevel / 2))
    tris = []
    for i in range(n):
        a, b = 2 + i, 2 + (i + 1) % n
        tris.append((0, a, b))
        tris.append((1, b + n, a + n))
        tris += [(a, a + n, b + n), (a, b + n, b)]
    return pts, tris


def turned(pts, ang, axis='y', about=(0, 0, 0)):
    c, s = math.cos(ang), math.sin(ang)
    out = []
    for p in pts:
        x, y, z = sub(p, about)
        if axis == 'y':
            x, z = x * c + z * s, -x * s + z * c
        elif axis == 'x':
            y, z = y * c - z * s, y * s + z * c
        else:
            x, y = x * c - y * s, x * s + y * c
        out.append(add3((x, y, z), about))
    return out


def moved(pts, d):
    return [add3(p, d) for p in pts]


# ---------------------------------------------------------------- glb

def write_glb(path, model, name='model'):
    """model.glb: one mesh, a primitive per part, each with its material (PBR factors, glow as emissive)."""
    bn = bytearray()
    js = {'asset': {'version': '2.0', 'generator': 'Hearth Forge generators'}, 'scene': 0, 'scenes': [{'nodes': [0]}],
          'nodes': [{'name': name, 'mesh': 0}], 'meshes': [{'name': name, 'primitives': []}], 'materials': [], 'accessors': [], 'bufferViews': []}
    mats = {}

    def view(data, target):
        while len(bn) % 4:
            bn.append(0)
        off = len(bn)
        bn.extend(data)
        js['bufferViews'].append({'buffer': 0, 'byteOffset': off, 'byteLength': len(data), 'target': target})
        return len(js['bufferViews']) - 1

    for m, pts, tris in model.parts:
        key = json.dumps(m, sort_keys=True)
        if key not in mats:
            mm = {'name': 'm%d' % len(mats), 'doubleSided': True,
                  'pbrMetallicRoughness': {'baseColorFactor': m['color'] + [m.get('alpha', 1.0)], 'metallicFactor': m['metal'], 'roughnessFactor': m['rough']}}
            if m.get('glow'):
                mm['emissiveFactor'] = m['glow']
            if m.get('alpha', 1.0) < 1.0:
                mm['alphaMode'] = 'BLEND'
            js['materials'].append(mm)
            mats[key] = len(js['materials']) - 1
        nrm = normals(pts, tris)
        pv = view(b''.join(struct.pack('<3f', *p) for p in pts), 34962)
        nv = view(b''.join(struct.pack('<3f', *n) for n in nrm), 34962)
        iv = view(b''.join(struct.pack('<3I', *t) for t in tris), 34963)
        lo = [min(p[i] for p in pts) for i in range(3)]
        hi = [max(p[i] for p in pts) for i in range(3)]
        js['accessors'] += [{'bufferView': pv, 'componentType': 5126, 'count': len(pts), 'type': 'VEC3', 'min': lo, 'max': hi},
                            {'bufferView': nv, 'componentType': 5126, 'count': len(pts), 'type': 'VEC3'},
                            {'bufferView': iv, 'componentType': 5125, 'count': len(tris) * 3, 'type': 'SCALAR'}]
        a = len(js['accessors'])
        js['meshes'][0]['primitives'].append({'attributes': {'POSITION': a - 3, 'NORMAL': a - 2}, 'indices': a - 1, 'material': mats[key]})
    while len(bn) % 4:
        bn.append(0)
    js['buffers'] = [{'byteLength': len(bn)}]
    text = json.dumps(js, separators=(',', ':')).encode()
    while len(text) % 4:
        text += b' '
    out = b'glTF' + struct.pack('<II', 2, 12 + 8 + len(text) + 8 + len(bn)) + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(bn), 0x004E4942) + bytes(bn)
    tmp = path + '.tmp'
    with open(tmp, 'wb') as f:
        f.write(out)
    os.replace(tmp, path)


def normals(pts, tris):
    acc = [[0.0, 0.0, 0.0] for _ in pts]
    for a, b, c in tris:
        n = cross(sub(pts[b], pts[a]), sub(pts[c], pts[a]))
        for k in (a, b, c):
            acc[k][0] += n[0]
            acc[k][1] += n[1]
            acc[k][2] += n[2]
    return [norm(tuple(n)) if any(n) else (0.0, 1.0, 0.0) for n in acc]


def preview_plain(model):
    """The same preview without the glow (Show the glow off)."""
    plain = Model()
    for (m, pts, tris), b in zip(model.parts, model.bones):
        plain.add(dict(m, glow=None), pts, tris, b)
    return preview(plain)


def preview(model, max_faces=14000):
    """The app's preview.json, as hearth-forge.py's make_preview writes it (flat lists: points, faces, a colour per
    face; at most 14 000 faces, the same ones and in the same order forge_rig.py's preview_points keeps, so a rigged
    monster's preview-rig.json lines up): each face the part's colour, lit a little by its glow."""
    verts, faces, cols = [], [], []
    for m, pts, tris in model.parts:
        base = len(verts)
        verts += list(pts)
        c = m['color']
        if m.get('glow'):
            c = [min(1.0, c[i] * 0.5 + m['glow'][i] * 0.6) for i in range(3)]
        for t in tris:
            faces.append((t[0] + base, t[1] + base, t[2] + base))
            cols.append(c)
    keep = faces if len(faces) <= max_faces else [faces[int(i * len(faces) / max_faces)] for i in range(max_faces)]
    kcol = cols if len(faces) <= max_faces else [cols[int(i * len(faces) / max_faces)] for i in range(max_faces)]
    used = sorted({i for f in keep for i in f})
    remap = {o: n for n, o in enumerate(used)}
    return {'v': [round(c, 5) for i in used for c in verts[i]], 'f': [remap[i] for f in keep for i in f],
            'c': [int(max(0.0, min(1.0, c)) * 255) for col in kcol for c in col], 'up': 'y'}


# ---------------------------------------------------------------- names and words

ADJ = {'Fire': ['Ember', 'Cinder', 'Blaze', 'Flame', 'Scorch'], 'Ice': ['Frost', 'Rime', 'Glacier', 'Winter', 'Snow'],
       'Lightning': ['Storm', 'Thunder', 'Spark', 'Volt', 'Tempest'], 'Dark': ['Void', 'Shade', 'Night', 'Dusk', 'Grave'],
       'Holy': ['Dawn', 'Sun', 'Saint', 'Halo', 'Radiant'], 'None': ['Iron', 'Old', 'Knight', 'Wolf', 'Stone', 'Silver']}
SECOND = ['moon', 'fang', 'song', 'heart', 'wind', 'thorn', 'crest', 'veil', 'brand', 'wake', 'fall', 'bite']
NOUN = {'Sword': 'Blade', 'Greatsword': 'Greatsword', 'Dagger': 'Dagger', 'Spear': 'Spear', 'Axe': 'Axe', 'Bow': 'Bow', 'Staff': 'Staff',
        'Shield': 'Aegis', 'Hammer': 'Maul', 'Scythe': 'Scythe', 'Wand': 'Wand', 'Gun': 'Pistol', 'Katana': 'Katana',
        'Potion': 'Draught', 'Ring': 'Ring', 'Amulet': 'Amulet', 'Key': 'Key', 'Chest': 'Chest', 'Scroll': 'Scroll', 'Food': 'Ration'}
SKILLS = {'Fire': ['Ember Rush', 'Searing Arc', 'Cinder Wake'], 'Ice': ['Moonlit Cleave', 'Frost Lance', 'Glacial Bind'],
          'Lightning': ['Thunder Step', 'Chain Spark', 'Stormcall'], 'Dark': ['Shadow Rend', 'Void Drain', 'Night Veil'],
          'Holy': ['Dawnbreak', 'Sacred Ward', 'Light Lance'], 'None': ['Heavy Swing', 'Quick Slash', 'Guard Break']}


def item_name(kind, element, r):
    a = r.choice(ADJ.get(element, ADJ['None']))
    if r.random() < 0.5:
        a += r.choice(SECOND)
    return '%s %s' % (a, NOUN.get(kind, kind))


WORDS_KIND = {'sword': 'Sword', 'blade': 'Sword', 'greatsword': 'Greatsword', 'claymore': 'Greatsword', 'dagger': 'Dagger', 'knife': 'Dagger',
              'spear': 'Spear', 'lance': 'Spear', 'axe': 'Axe', 'bow': 'Bow', 'staff': 'Staff', 'shield': 'Shield', 'hammer': 'Hammer',
              'maul': 'Hammer', 'scythe': 'Scythe', 'wand': 'Wand', 'gun': 'Gun', 'pistol': 'Gun', 'katana': 'Katana', 'potion': 'Potion',
              'ring': 'Ring', 'amulet': 'Amulet', 'necklace': 'Amulet', 'key': 'Key', 'chest': 'Chest', 'scroll': 'Scroll', 'food': 'Food',
              'bread': 'Food', 'meat': 'Food'}
WORDS_ELEMENT = {'fire': 'Fire', 'flame': 'Fire', 'burning': 'Fire', 'ice': 'Ice', 'frost': 'Ice', 'frozen': 'Ice', 'lightning': 'Lightning',
                 'thunder': 'Lightning', 'storm': 'Lightning', 'dark': 'Dark', 'cursed': 'Dark', 'shadow': 'Dark', 'void': 'Dark', 'holy': 'Holy',
                 'light': 'Holy', 'sacred': 'Holy', 'blessed': 'Holy'}
WORDS_RARITY = {'common': 0, 'plain': 0, 'rare': 1, 'epic': 2, 'legendary': 3, 'mythic': 4, 'godly': 4}
WORDS_METAL = {'black': 'Black iron', 'iron': 'Black iron', 'steel': 'Steel', 'mithril': 'Mithril', 'bronze': 'Bronze', 'bone': 'Bone',
               'crystal': 'Crystal', 'obsidian': 'Obsidian', 'wooden': 'Wood', 'wood': 'Wood', 'moon': 'Moon steel', 'silver': 'Moon steel'}


def words_of(s):
    return re.findall(r"[a-z]+", (s or '').lower())


# ---------------------------------------------------------------- weapons and items

WEAPONS = ('Sword', 'Greatsword', 'Dagger', 'Spear', 'Axe', 'Bow', 'Staff', 'Shield', 'Hammer', 'Scythe', 'Wand', 'Gun', 'Katana')
ITEMS = ('Potion', 'Ring', 'Amulet', 'Key', 'Chest', 'Scroll', 'Food')
# each kind's length range in inches, and what its sliders mean
LENGTH = {'Sword': (26, 44), 'Greatsword': (48, 68), 'Dagger': (9, 16), 'Spear': (66, 96), 'Axe': (20, 40), 'Bow': (44, 70), 'Staff': (54, 76),
          'Shield': (20, 40), 'Hammer': (24, 48), 'Scythe': (54, 78), 'Wand': (10, 16), 'Gun': (8, 16), 'Katana': (36, 44),
          'Potion': (4, 9), 'Ring': (0.8, 1.2), 'Amulet': (1.5, 3), 'Key': (3, 7), 'Chest': (14, 30), 'Scroll': (8, 14), 'Food': (3, 8)}
SLIDERS = {'length': 0.5, 'width': 0.4, 'curve': 0.1, 'guard': 0.6, 'grip': 0.4, 'engraving': 0.5, 'gems': 0.3}


def weapon_defaults():
    return {'kind': 'Sword', 'blade': 'Moon steel', 'guard_mat': 'Gold', 'grip_mat': 'Leather', 'rarity': 3, 'element': 'Ice', **SLIDERS}


def build_weapon(s):
    """The weapon or item from its settings (all sliders 0..1): a Model, with its grip point (the hand) in metres."""
    k = s['kind']
    r = random.Random(s.get('seed', 1))
    lo, hi = LENGTH[k]
    L = (lo + (hi - lo) * s['length']) * IN
    blade = dict(METALS.get(s['blade'], METALS['Steel']))
    guard = dict(GUARDS.get(s['guard_mat'], GUARDS['Gold']))
    grip = GRIPS.get(s['grip_mat'], GRIPS['Leather'])
    rar = int(s.get('rarity', 0))
    el = s.get('element', 'None')
    glow = ELEMENTS.get(el)
    if glow and rar >= 2:
        blade['glow'] = [g * (0.12 + 0.1 * (rar - 2)) for g in glow]
    gem_m = mat(GEM.get(el, GEM['None']), 0.0, 0.08, glow=[g * 0.6 for g in GEM.get(el, GEM['None'])] if rar >= 3 else None)
    m = Model()
    hand = (0.0, 0.0, 0.0)
    n_gems = int(round(s['gems'] * min(4, rar + 1)))

    def blade_shape(length, width, curve, base_y, tip='point', thick=None):
        # an outline up the Y axis, bent by curve (a saber or katana)
        steps = 12
        left, right = [], []
        for i in range(steps + 1):
            t = i / steps
            w = width * (1 - t ** 3 * 0.85) if tip == 'point' else width
            if t > 0.86 and tip == 'point':
                w *= (1 - t) / 0.14
            bend = curve * 0.18 * length * t * t
            y = base_y + length * t
            left.append((bend - w / 2, y))
            right.append((bend + w / 2 * (1 - 0.3 * curve), y))
        out = right + list(reversed(left))
        return slab(out, thick or max(0.004, width * 0.18))

    if k in ('Sword', 'Greatsword', 'Dagger', 'Katana'):
        grip_l = (0.12 + 0.22 * s['grip']) * (1.8 if k == 'Greatsword' else 1.0) * (0.6 if k == 'Dagger' else 1.0)
        blade_l = max(0.08, L - grip_l - 0.05)
        width = (1.0 + 2.6 * s['width']) * IN * (1.4 if k == 'Greatsword' else 0.8 if k == 'Katana' else 0.55 if k == 'Dagger' else 1.0)
        curve = s['curve'] if k != 'Katana' else max(0.45, s['curve'])
        pts, tris = blade_shape(blade_l, width, curve, 0.03)
        m.add(blade, pts, tris)
        # the fuller (a groove line) and engraving: thin darker strips
        if s['engraving'] > 0.2 and rar >= 1:
            ln = blade_l * (0.3 + 0.4 * s['engraving'])
            p2, t2 = box((curve * 0.02 * blade_l, 0.03 + ln / 2 + 0.04, 0), (width * 0.08, ln / 2, width * 0.1 + 0.002))
            m.add(dict(blade, color=[c * 0.6 for c in blade['color']], glow=blade.get('glow') and [g * 2.0 for g in blade['glow']]), p2, t2)
        gw = width * (1.4 + 3.2 * s['guard']) if k != 'Katana' else width * 1.6
        if k == 'Katana':
            pts, tris = lathe([(gw / 2, 0), (gw / 2, 0.012)], 18, y0=0.012, squash=0.7)
        else:
            path = [(-gw / 2, 0.02 + 0.03 * s['guard'], 0), (-gw / 4, 0.015, 0), (0, 0.012, 0), (gw / 4, 0.015, 0), (gw / 2, 0.02 + 0.03 * s['guard'], 0)]
            pts, tris = sweep(path, [0.006, 0.009, 0.012, 0.009, 0.006], 8, squash=0.6)
        m.add(guard, pts, tris)
        pts, tris = sweep([(0, 0.01, 0), (0, -grip_l, 0)], [0.014, 0.013], 10)
        m.add(grip, pts, tris)
        # the wrap: rings down the grip
        for i in range(int(grip_l / 0.018)):
            y = -0.01 - i * 0.018
            pts, tris = lathe([(0.0155, 0), (0.0155, 0.006)], 10, y0=y - 0.003)
            m.add(dict(grip, color=[c * 0.7 for c in grip['color']]), pts, tris)
        pts, tris = ellipsoid((0, -grip_l - 0.016, 0), (0.02, 0.022, 0.02), 6, 10)
        m.add(guard, pts, tris)
        if n_gems:
            pts, tris = ellipsoid((0, 0.016, 0.012), (0.011, 0.011, 0.006), 6, 10)
            m.add(gem_m, pts, tris)
            pts, tris = ellipsoid((0, -grip_l - 0.016, 0.018), (0.008, 0.008, 0.005), 6, 8)
            if n_gems > 1:
                m.add(gem_m, pts, tris)
        hand = (0, -grip_l / 2, 0)
    elif k in ('Spear', 'Staff', 'Scythe', 'Wand'):
        shaft = METALS['Wood'] if k != 'Wand' else METALS.get(s['blade'], METALS['Wood'])
        if k == 'Wand':
            shaft = mat((0.3, 0.18, 0.1), 0.0, 0.6)
        rad = (0.014 + 0.01 * s['width']) * (0.6 if k == 'Wand' else 1.0)
        bend = s['curve'] * 0.08 * L
        path = [(bend * math.sin(math.pi * t) * 0.3, L * t, 0) for t in [i / 8 for i in range(9)]]
        m.add(shaft, *sweep(path, [rad * (1.05 - 0.2 * t) for t in [i / 8 for i in range(9)]], 10))
        top = path[-1]
        if k == 'Spear':
            pts, tris = blade_shape(0.26 + 0.2 * s['guard'], (1.4 + 1.8 * s['width']) * IN, 0, 0)
            m.add(blade, moved(pts, top), tris)
            m.add(guard, *lathe([(rad * 1.4, 0), (rad * 1.6, 0.02), (rad * 1.2, 0.05)], 10, y0=top[1] - 0.05))
        elif k == 'Scythe':
            bl = 0.35 + 0.3 * s['guard']
            out = []
            for i in range(13):
                t = i / 12
                a = -0.2 + 1.9 * t
                rr = bl * (1 - 0.15 * t)
                out.append((-math.cos(a) * rr * 0.9 - 0.02, -math.sin(a) * rr * 0.35 + 0.02 + 0.06 * (1 - t)))
            inner = [(x * 0.82 + 0.01, y * 0.7 + 0.01) for x, y in reversed(out)]
            pts, tris = slab(out + inner, 0.006)
            m.add(blade, moved(pts, top), tris)
        else:
            # a staff's or wand's head: a gem in prongs
            gr = (0.035 + 0.04 * s['guard']) * (0.45 if k == 'Wand' else 1.0)
            pts, tris = ellipsoid((top[0], top[1] + gr * 1.1, 0), (gr, gr * 1.3, gr), 8, 12)
            m.add(gem_m, pts, tris)
            for a in range(4 if k == 'Staff' else 3):
                ang = 2 * math.pi * a / (4 if k == 'Staff' else 3)
                p = [(top[0], top[1] - gr * 0.3, 0), (top[0] + math.cos(ang) * gr * 1.2, top[1] + gr * 0.8, math.sin(ang) * gr * 1.2),
                     (top[0] + math.cos(ang) * gr * 0.4, top[1] + gr * 2.4, math.sin(ang) * gr * 0.4)]
                m.add(guard, *sweep(p, [rad * 0.6, rad * 0.45, 0.002], 6))
        hand = (0, L * 0.4, 0)
    elif k == 'Axe':
        rad = 0.016
        m.add(METALS['Wood'], *sweep([(0, 0, 0), (0, L, 0)], [rad, rad * 0.9], 10))
        hw = (0.12 + 0.12 * s['width']) * (1.0 + s['guard'] * 0.4)
        hh = 0.14 + 0.1 * s['width']
        out = [(0.02, -hh * 0.25), (hw, -hh * 0.5 - s['curve'] * 0.05), (hw + 0.02, 0), (hw, hh * 0.5 + s['curve'] * 0.05), (0.02, hh * 0.25)]
        pts, tris = slab(out, 0.02)
        m.add(blade, moved(pts, (0, L - hh * 0.6, 0)), tris)
        if s['guard'] > 0.5:
            pts, tris = slab([(-x, y) for x, y in reversed(out)], 0.02)
            m.add(blade, moved(pts, (0, L - hh * 0.6, 0)), tris)
        m.add(guard, *box((0, L - hh * 0.6, 0), (rad * 1.6, hh * 0.3, rad * 1.6)))
        hand = (0, L * 0.25, 0)
    elif k == 'Hammer':
        m.add(METALS['Wood'], *sweep([(0, 0, 0), (0, L, 0)], [0.018, 0.016], 10))
        hw = 0.1 + 0.1 * s['width']
        m.add(blade, *box((0, L - 0.04, 0), (hw, 0.05 + 0.04 * s['guard'], 0.06 + 0.03 * s['guard']), 0.0))
        m.add(guard, *box((0, L - 0.04, 0), (0.03, 0.06 + 0.04 * s['guard'], 0.07 + 0.03 * s['guard'])))
        hand = (0, L * 0.25, 0)
    elif k == 'Bow':
        bend = 0.12 + 0.18 * s['curve']
        path = []
        for i in range(13):
            t = i / 12 * 2 - 1
            path.append((0, t * L / 2, -bend * (1 - t * t) * L * 0.35 + 0.04 * t ** 4 * L))
        radii = [0.008 + 0.012 * (1 - abs(i / 6 - 1)) for i in range(13)]
        m.add(METALS.get(s['blade'], METALS['Wood']) if s['blade'] in ('Bone', 'Crystal', 'Obsidian') else METALS['Wood'], *sweep(path, radii, 8, squash=0.6))
        m.add(grip, *sweep([(0, -0.07, path[6][2]), (0, 0.07, path[6][2])], [0.02, 0.02], 10))
        m.add(mat((0.9, 0.88, 0.8), 0, 0.5), *sweep([path[0], path[-1]], [0.0015, 0.0015], 4))
        if n_gems:
            m.add(gem_m, *ellipsoid((0, 0.09, path[6][2]), (0.01, 0.012, 0.008), 6, 8))
        hand = (0, 0, path[6][2])
    elif k == 'Shield':
        R = L / 2
        out = []
        for i in range(24):
            a = 2 * math.pi * i / 24
            x, y = math.cos(a) * R * (0.8 + 0.2 * s['width']), math.sin(a) * R
            if y < 0:
                y *= 1 + 0.6 * s['curve']  # a kite shield's point
            out.append((x, y))
        m.add(blade, *slab(out, 0.03 + 0.02 * s['guard'], bevel=0.6))
        rim = [(x, y, 0.0) for x, y in out] + [(out[0][0], out[0][1], 0.0)]
        m.add(guard, *sweep(rim, [0.012] * len(rim), 6, cap=False))
        m.add(guard, *ellipsoid((0, 0, 0.02), (R * 0.22, R * 0.22, 0.05), 8, 12))
        if n_gems:
            m.add(gem_m, *ellipsoid((0, 0, 0.065), (0.03, 0.03, 0.015), 6, 10))
        hand = (0, 0, -0.04)
    elif k == 'Gun':
        bl = L * (0.6 + 0.2 * s['width'])
        m.add(blade, *sweep([(0, 0.05, 0), (0, 0.05, bl)], [0.016, 0.014], 12))
        m.add(blade, *box((0, 0.04, bl * 0.25), (0.02, 0.035, bl * 0.28)))
        path = [(0, 0.02, 0.02), (0, -0.05, -0.01), (0, -0.11, -0.04 - 0.03 * s['curve'])]
        m.add(grip, *sweep(path, [0.022, 0.02, 0.02], 8, squash=0.55))
        m.add(guard, *sweep([(0, 0.0, 0.03), (0, -0.03, 0.06), (0, 0.0, 0.08)], [0.004] * 3, 6))
        if n_gems:
            m.add(gem_m, *ellipsoid((0, 0.06, bl * 0.5), (0.006, 0.006, 0.02), 6, 8))
        hand = (0, -0.05, -0.01)
    elif k == 'Potion':
        h = L
        neck = 0.015 + 0.01 * s['width']
        body = h * (0.22 + 0.16 * s['width'])
        prof = [(body * 0.7, 0), (body, h * 0.08), (body * (1.05 + 0.2 * s['curve']), h * 0.3), (body * 0.9, h * 0.55), (neck * 1.4, h * 0.72),
                (neck, h * 0.78), (neck, h * 0.9), (neck * 1.3, h * 0.93)]
        m.add(mat((0.85, 0.92, 0.95), 0, 0.05, alpha=0.35), *lathe(prof, 20))
        liquid = GEM.get(el, (0.8, 0.1, 0.15))
        m.add(mat(liquid, 0, 0.2, glow=[x * 0.5 for x in liquid] if rar >= 2 else None, alpha=0.9),
              *lathe([(p[0] * 0.9, p[1] * 0.98 + h * 0.01) for p in prof[:4]] + [(body * 0.7, h * (0.45 + 0.2 * s['length']))], 18))
        m.add(mat((0.55, 0.38, 0.22), 0, 0.9), *lathe([(neck * 0.95, 0), (neck * 1.05, h * 0.12)], 12, y0=h * 0.9))
        hand = (0, h * 0.3, 0)
    elif k in ('Ring', 'Amulet'):
        R = L / 2 if k == 'Ring' else 0.012
        ring = [(math.cos(2 * math.pi * i / 24) * R, math.sin(2 * math.pi * i / 24) * R, 0) for i in range(25)]
        m.add(guard, *sweep(ring, [0.0018 + 0.002 * s['width']] * 25, 8, cap=False, closed=True))
        if k == 'Ring':
            m.add(gem_m, *ellipsoid((0, R + 0.004, 0), (0.004 + 0.003 * s['guard'], 0.004, 0.004 + 0.003 * s['guard']), 6, 10))
        else:
            chain = [(math.sin(2 * math.pi * t) * 0.075, 0.014 + (1 - math.cos(2 * math.pi * t)) * 0.1, 0.004 * math.sin(4 * math.pi * t)) for t in [i / 40 for i in range(41)]]
            m.add(guard, *sweep(chain, [0.0012] * 41, 5, cap=False, closed=True))
            m.add(gem_m, *ellipsoid((0, -0.001, 0.002), (L / 4, L / 3, 0.006), 8, 12))
        hand = (0, 0, 0)
    elif k == 'Key':
        m.add(guard, *sweep([(0, 0, 0), (0, L * 0.7, 0)], [0.004, 0.004], 8))
        bow = [(math.cos(2 * math.pi * i / 20) * L * 0.14, L * 0.7 + L * 0.14 + math.sin(2 * math.pi * i / 20) * L * 0.14, 0) for i in range(21)]
        m.add(guard, *sweep(bow, [0.004] * 21, 6, cap=False))
        for i in range(2 + int(2 * s['guard'])):
            m.add(guard, *box((0.008 + 0.004 * (i % 2), 0.006 + i * 0.01, 0), (0.008 + 0.004 * (i % 2), 0.004, 0.003)))
        if n_gems:
            m.add(gem_m, *ellipsoid((0, L * 0.84, 0), (0.006, 0.006, 0.004), 6, 8))
        hand = (0, L * 0.8, 0)
    elif k == 'Chest':
        w, d, h = L / 2, L * 0.33, L * 0.3
        wood = METALS['Wood'] if s['blade'] not in ('Black iron', 'Steel', 'Bronze', 'Mithril', 'Moon steel') else blade
        m.add(wood, *box((0, h / 2, 0), (w, h / 2, d)))
        lid = [(-w, h), (-w, h + d * 0.3), (-w * 0.6, h + d * 0.55), (0, h + d * 0.62), (w * 0.6, h + d * 0.55), (w, h + d * 0.3), (w, h)]
        arc = [(x, y, -d) for x, y in lid]
        pts, tris = sweep([(-w, h, 0), (w, h, 0)], [d, d], 16, squash=0.45)
        m.add(wood, [p for p in pts], tris)
        for x in (-w * 0.7, w * 0.7, 0)[:2 + int(s['guard'] + 0.5)]:
            m.add(guard, *box((x, h / 2, 0), (0.012, h / 2 + 0.003, d + 0.004)))
            m.add(guard, *sweep([(x, h, -d - 0.004), (x, h + 0.001, 0), (x, h, d + 0.004)], [0.012, 0.012, 0.012], 4, squash=1.0))
        m.add(guard, *box((0, h * 0.95, d + 0.006), (0.03, 0.04, 0.006)))
        if n_gems:
            m.add(gem_m, *ellipsoid((0, h * 0.95, d + 0.014), (0.012, 0.012, 0.006), 6, 8))
        del arc
        hand = (0, h, 0)
    elif k == 'Scroll':
        w = L
        paper = mat((0.9, 0.84, 0.66), 0, 0.85)
        m.add(paper, *sweep([(-w / 2, 0, 0), (w / 2, 0, 0)], [0.02 + 0.01 * s['width']] * 2, 14))
        for x in (-w / 2 - 0.01, w / 2 + 0.01):
            m.add(METALS['Wood'], *sweep([(x - 0.012, 0, 0), (x + 0.012, 0, 0)], [0.008, 0.008], 8))
        m.add(mat(GEM.get(el, (0.6, 0.1, 0.1)), 0, 0.6), *sweep([(0, -0.032, 0), (0, 0.032, 0)], [0.006, 0.006], 6, squash=0.4))
        m.add(mat((0.6, 0.08, 0.08), 0, 0.4), *ellipsoid((0, 0, 0.032), (0.012, 0.012, 0.004), 6, 10))
        hand = (0, 0, 0)
    else:  # Food
        bread = mat((0.78, 0.5, 0.24), 0, 0.8)
        m.add(bread, *ellipsoid((0, L * 0.2, 0), (L / 2, L * 0.22, L * 0.3), 8, 14))
        for i in range(3):
            m.add(mat((0.95, 0.85, 0.6), 0, 0.8), *ellipsoid((-L * 0.25 + i * L * 0.25, L * 0.39, 0), (L * 0.035, L * 0.02, L * 0.18), 4, 8))
        hand = (0, L * 0.2, 0)
    return m, hand


def weapon_numbers(s, m):
    """Its game numbers: attack, speed, element damage, skill; where it drops; its price; its weight from its volume."""
    k, rar, el = s['kind'], int(s.get('rarity', 0)), s.get('element', 'None')
    r = random.Random(s.get('seed', 1) * 7 + 3)
    lo, hi = LENGTH[k]
    L = lo + (hi - lo) * s['length']
    dens = {'Steel': 7850, 'Black iron': 7870, 'Moon steel': 7400, 'Mithril': 4500, 'Bronze': 8800, 'Bone': 1900, 'Crystal': 2650,
            'Obsidian': 2400, 'Wood': 700}.get(s.get('blade'), 7800)
    lb = max(0.05, m.volume() * dens * 0.55 / LB)
    out = {'weight': round(lb, 1), 'length': in_ft(L)}
    if k in WEAPONS:
        base = {'Sword': 70, 'Greatsword': 110, 'Dagger': 42, 'Spear': 76, 'Axe': 86, 'Bow': 64, 'Staff': 52, 'Shield': 24, 'Hammer': 98,
                'Scythe': 90, 'Wand': 40, 'Gun': 88, 'Katana': 78}[k]
        mult = (1.0, 1.35, 1.75, 2.1, 2.6)[rar]
        out['attack'] = int(round(base * mult * (0.85 + 0.3 * s['length'])))
        out['speed'] = round(max(0.3, 2.2 - lb * 0.18 - (0.4 if k in ('Greatsword', 'Hammer', 'Scythe') else 0)), 1)
        if el != 'None':
            out['element'] = '+%d, %s' % (int(round(out['attack'] * (0.15 + 0.06 * rar))),
                                          {'Fire': 'burns', 'Ice': 'slows', 'Lightning': 'chains', 'Dark': 'drains', 'Holy': 'heals you'}[el])
        out['skill'] = r.choice(SKILLS.get(el, SKILLS['None']))
        out['hands'] = 'two hands' if k in ('Greatsword', 'Spear', 'Bow', 'Staff', 'Scythe', 'Hammer') or s['grip'] > 0.7 else 'one hand'
    else:
        out['use'] = {'Potion': 'heals %d' % (40 + 60 * rar), 'Ring': '+%d%% %s' % (4 + 4 * rar, el.lower() if el != 'None' else 'luck'),
                      'Amulet': '+%d%% defence' % (5 + 5 * rar), 'Key': 'opens a %s door' % RARITIES[rar].lower(),
                      'Chest': 'holds %d things' % (4 + 4 * rar), 'Scroll': 'casts %s' % r.choice(SKILLS.get(el, SKILLS['None'])),
                      'Food': 'restores %d stamina' % (20 + 20 * rar)}[k]
    floors = [(1, 10), (8, 20), (18, 30), (30, 45), (45, 60)][rar]
    out['drops'] = '%s and up · Labyrinth floor %d+' % ('Rank %s' % 'FDCBS'[rar], floors[0])
    out['shop'] = 'yes' if rar <= 1 else 'no'
    out['price'] = int(round([60, 400, 1500, 4800, 15000][rar] * (0.8 + 0.4 * r.random()), -1))
    return out


def in_ft(inches):
    ft, i = divmod(int(round(inches)), 12)
    return ('%d ft %d in' % (ft, i)) if ft else '%d in' % i


def describe_item(s, name, nums):
    el = s.get('element', 'None')
    rar = RARITIES[int(s.get('rarity', 0))]
    kind = s['kind'].lower()
    bits = {'Fire': 'still warm from the forge that never cooled', 'Ice': 'cold to the touch, frost creeping along its edge',
            'Lightning': 'humming faintly, sparks jumping at its tip', 'Dark': 'swallowing the light around it', 'Holy': 'giving off a soft, steady light',
            'None': 'well made and well used'}[el]
    return '%s: a %s %s, %s.' % (name, rar.lower(), kind, bits)


# ---------------------------------------------------------------- monsters

PLANS = ('2 legs', '4 legs', '6 legs', '8 legs', '10 legs', 'Snake', 'Slime', 'Flying')
SKINS = {'Scales': mat((0.25, 0.42, 0.28), 0.1, 0.45), 'Fur': mat((0.38, 0.3, 0.22), 0.0, 0.95), 'Chitin': mat((0.14, 0.1, 0.16), 0.2, 0.3),
         'Bone': mat((0.84, 0.8, 0.68), 0.0, 0.7), 'Stone': mat((0.46, 0.46, 0.44), 0.0, 0.95), 'Slime': mat((0.35, 0.75, 0.55), 0.0, 0.08, alpha=0.8)}
PARTS = ('Horns', 'Wings', 'Tail', 'Extra eyes', 'Fangs', 'Armour plates', 'Spikes', 'Pincers')
RANKS = ('F', 'E', 'D', 'C', 'B', 'A', 'S', 'SS')
# kind: (plan, skin, parts, colour, accent, size in feet, name words)
KINDS = {
    'Spider (Taratect)': ('8 legs', 'Chitin', ('Extra eyes', 'Fangs'), (0.14, 0.1, 0.16), (0.75, 0.12, 0.18), 6, 'Taratect'),
    'Wolf': ('4 legs', 'Fur', ('Fangs', 'Tail'), (0.34, 0.34, 0.38), (0.9, 0.85, 0.7), 5, 'Wolf'),
    'Goblin': ('2 legs', 'Scales', ('Fangs',), (0.36, 0.52, 0.26), (0.5, 0.32, 0.2), 4, 'Goblin'),
    'Kobold': ('2 legs', 'Scales', ('Tail', 'Horns'), (0.6, 0.4, 0.22), (0.3, 0.2, 0.15), 3.5, 'Kobold'),
    'Orc': ('2 legs', 'Scales', ('Fangs', 'Armour plates'), (0.3, 0.45, 0.25), (0.35, 0.3, 0.25), 7, 'Orc'),
    'Ogre': ('2 legs', 'Stone', ('Horns',), (0.55, 0.48, 0.38), (0.4, 0.3, 0.2), 10, 'Ogre'),
    'Troll': ('2 legs', 'Fur', ('Fangs', 'Spikes'), (0.32, 0.4, 0.34), (0.5, 0.45, 0.35), 11, 'Troll'),
    'Minotaur': ('2 legs', 'Fur', ('Horns', 'Tail'), (0.36, 0.24, 0.16), (0.9, 0.85, 0.75), 9, 'Minotaur'),
    'Lizard': ('4 legs', 'Scales', ('Tail', 'Spikes'), (0.28, 0.48, 0.3), (0.85, 0.75, 0.3), 6, 'Lizard'),
    'Golem': ('2 legs', 'Stone', ('Armour plates',), (0.48, 0.48, 0.46), (0.3, 0.85, 1.0), 12, 'Golem'),
    'Skeleton': ('2 legs', 'Bone', (), (0.86, 0.82, 0.7), (0.3, 0.9, 0.9), 6, 'Skeleton'),
    'Slime': ('Slime', 'Slime', (), (0.35, 0.75, 0.55), (0.1, 0.3, 0.2), 3, 'Slime'),
    'Dragon': ('4 legs', 'Scales', ('Horns', 'Wings', 'Tail', 'Spikes', 'Fangs'), (0.55, 0.12, 0.1), (0.95, 0.75, 0.3), 30, 'Dragon'),
    'Wyvern': ('Flying', 'Scales', ('Wings', 'Tail', 'Fangs'), (0.3, 0.38, 0.22), (0.8, 0.7, 0.3), 18, 'Wyvern'),
    'Giant bat': ('Flying', 'Fur', ('Wings', 'Fangs'), (0.18, 0.14, 0.16), (0.7, 0.2, 0.25), 5, 'Bat'),
    'Beetle': ('6 legs', 'Chitin', ('Armour plates', 'Horns'), (0.12, 0.2, 0.3), (0.3, 0.8, 0.6), 4, 'Beetle'),
    'Centipede': ('10 legs', 'Chitin', ('Pincers', 'Armour plates'), (0.45, 0.16, 0.1), (0.95, 0.7, 0.2), 9, 'Centipede'),
    'Scorpion': ('8 legs', 'Chitin', ('Pincers', 'Tail'), (0.4, 0.3, 0.14), (0.2, 0.15, 0.1), 7, 'Scorpion'),
    'Giant ant': ('6 legs', 'Chitin', ('Pincers',), (0.4, 0.1, 0.08), (0.2, 0.1, 0.08), 4, 'Ant'),
    'Crab': ('10 legs', 'Chitin', ('Pincers', 'Armour plates'), (0.75, 0.3, 0.18), (0.95, 0.85, 0.75), 6, 'Crab'),
    'Serpent': ('Snake', 'Scales', ('Fangs',), (0.2, 0.32, 0.22), (0.85, 0.8, 0.3), 20, 'Serpent'),
    'Basilisk': ('Snake', 'Scales', ('Horns', 'Spikes', 'Fangs'), (0.3, 0.4, 0.2), (0.9, 0.85, 0.2), 25, 'Basilisk'),
    'Mantis': ('6 legs', 'Chitin', ('Pincers', 'Wings'), (0.4, 0.6, 0.3), (0.85, 0.85, 0.4), 6, 'Mantis'),
    'Sandworm': ('Snake', 'Stone', ('Fangs', 'Armour plates'), (0.6, 0.5, 0.36), (0.9, 0.4, 0.3), 40, 'Sandworm'),
}
NAME_FIRST = {'F': ['Small', 'Young', 'Lesser'], 'E': ['Cave', 'Wild', 'Lesser'], 'D': ['Ashen', 'Moss', 'Grey'], 'C': ['Crimson', 'Venom', 'Shadow'],
              'B': ['Elder', 'Iron', 'Blood'], 'A': ['Abyssal', 'Storm', 'Dread'], 'S': ['Ancient', 'Void', 'Sovereign'], 'SS': ['Calamity', 'Primordial', 'Eclipse']}


def monster_defaults():
    return {'kind': 'Spider (Taratect)', 'plan': '8 legs', 'skin': 'Chitin', 'parts': ['Extra eyes', 'Fangs', 'Armour plates'], 'size': 0.35, 'scary': 0.75,
            'rank': 3, 'element': 'None'}


def size_ft(s):
    """The size slider (0..1) as feet: 1 ft to 60 ft, closer together at the small end."""
    return round(1 + 59 * s['size'] ** 2.2, 1)


class Skel:
    def __init__(self):
        self.names, self.parent, self.pos = [], [], []

    def j(self, name, p, parent=-1):
        self.names.append(name)
        self.parent.append(parent)
        self.pos.append(tuple(p))
        return len(self.names) - 1


def build_monster(s):
    """The monster from its settings: (Model with every point's bones, Skel). Faces +Z, feet on y = 0, its size in
    metres (the size slider's feet, across its longest side)."""
    r = random.Random(s.get('seed', 1))
    kind = KINDS.get(s['kind'], KINDS['Wolf'])
    plan = s.get('plan') or kind[0]
    skin = dict(SKINS.get(s.get('skin') or kind[1], SKINS['Chitin']))
    col = s.get('color') or [min(1, max(0, c + r.uniform(-0.06, 0.06))) for c in kind[3]]
    skin['color'] = list(col)
    acc = s.get('accent') or list(kind[4])
    accent = mat(acc, 0.1, 0.4)
    parts = set(s.get('parts') if s.get('parts') is not None else kind[2])
    scary = s.get('scary', 0.5)
    eye = mat((1.0, 0.18, 0.22) if scary > 0.5 else (1.0, 0.8, 0.2), 0, 0.1, glow=(0.9, 0.1, 0.12) if scary > 0.5 else (0.8, 0.6, 0.1))
    tooth = mat((0.92, 0.9, 0.82), 0, 0.4)
    horn = mat((0.2, 0.18, 0.16) if s.get('skin') != 'Bone' else (0.6, 0.5, 0.4), 0.1, 0.35)
    sk = Skel()
    m = Model()
    unit = 1.0  # built about a metre long, scaled at the end
    legs = {'2 legs': 2, '4 legs': 4, '6 legs': 6, '8 legs': 8, '10 legs': 10}.get(plan, 0)
    bulk = 0.9 + 0.3 * r.random()

    def part(material, pts, tris, j0, j1=None, t_of=None):
        """A part bound to j0, or blended j0 → j1 along t_of(point) in 0..1."""
        if j1 is None:
            w = [[(j0, 1.0)] for _ in pts]
        else:
            w = []
            for p in pts:
                t = min(1.0, max(0.0, t_of(p)))
                w.append([(j0, 1 - t), (j1, t)] if 0 < t < 1 else [(j1 if t >= 1 else j0, 1.0)])
        m.add(material, pts, tris, w)

    def along(a, b):
        ab = sub(b, a)
        L2 = dot(ab, ab) or 1e-9
        return lambda p: dot(sub(p, a), ab) / L2

    def limb(chain, radii, material=None, sides=8):
        for k in range(len(chain) - 1):
            a, b = sk.pos[chain[k]], sk.pos[chain[k + 1]]
            pts, tris = sweep([a, b], [radii[k], radii[k + 1]], sides)
            part(material or skin, pts, tris, chain[k], chain[k + 1] if k + 2 < len(chain) else None, along(a, b) if k + 2 < len(chain) else None)

    head = None
    spine = []
    kn = s['kind']
    if plan == '2 legs':
        # a body that stands: hunched for the brutes, upright for the rest; a skeleton is all bone
        hunch = {'Goblin': 0.55, 'Orc': 0.4, 'Ogre': 0.6, 'Troll': 0.75, 'Kobold': 0.35, 'Minotaur': 0.25, 'Golem': 0.2}.get(kn, 0.1)
        bony = kn == 'Skeleton'
        stocky = {'Ogre': 1.45, 'Troll': 1.25, 'Golem': 1.5, 'Orc': 1.2, 'Minotaur': 1.3, 'Goblin': 0.9, 'Kobold': 0.85}.get(kn, 1.0) * bulk
        hip_y = 0.46 - 0.04 * hunch
        hips = sk.j('hips', (0, hip_y, 0))
        sp = sk.j('spine', (0, hip_y + 0.17, 0.02 + 0.05 * hunch), hips)
        ch = sk.j('chest', (0, hip_y + 0.33 - 0.03 * hunch, 0.05 + 0.13 * hunch), sp)
        nk = sk.j('neck', (0, hip_y + 0.45 - 0.07 * hunch, 0.07 + 0.2 * hunch), ch)
        head = sk.j('head', (0, hip_y + 0.53 - 0.09 * hunch, 0.1 + 0.24 * hunch), nk)
        sk.j('head.top', (0, hip_y + 0.67 - 0.09 * hunch, 0.1 + 0.24 * hunch), head)
        spine = [hips, sp, ch, nk]
        P = [sk.pos[x] for x in (hips, sp, ch, nk)]
        if bony:
            part(skin, *sweep([P[0], P[1], P[2], P[3]], [0.018, 0.016, 0.016, 0.014], 6), hips, ch, along(P[0], P[2]))
            for k in range(5):
                y = 0.08 + 0.035 * k
                ring = [(math.cos(2 * math.pi * t / 16) * (0.1 - 0.008 * abs(k - 2)), hip_y + 0.14 + y, P[2][2] - 0.01 + math.sin(2 * math.pi * t / 16) * 0.07) for t in range(17)]
                part(skin, *sweep(ring, [0.008] * 17, 5, cap=False, closed=True), ch)
            part(skin, *lathe([(0.0, 0), (0.11, 0.02), (0.12, 0.05), (0.0, 0.07)], 12, y0=hip_y - 0.03), hips)
        else:
            w = 0.15 * stocky
            path = [add3(P[0], (0, -0.04, 0)), P[0], P[1], P[2], add3(P[2], (0, 0.06, 0.02)), P[3]]
            radii = [w * 0.6, w * 0.82, w * 0.86, w * 1.05, w * 0.95, w * 0.42]
            ts = [0.0, 0.1, 0.4, 0.75, 0.9, 1.0]
            pts, tris = sweep(path, radii, 16, squash=0.72)
            part(skin, pts, tris, hips, ch, along(P[0], P[2]))
        # the head: a skull, a snout or a jaw, pointed ears
        hp = sk.pos[head]
        snout = kn in ('Kobold', 'Minotaur')
        part(skin, *ellipsoid(hp, (0.075 * (1.1 if kn in ('Ogre', 'Troll') else 1.0), 0.085, 0.085)), head)
        if snout:
            part(skin, *ellipsoid(add3(hp, (0, -0.025, 0.08)), (0.05, 0.045, 0.07)), head)
        elif not bony:
            part(skin, *ellipsoid(add3(hp, (0, -0.045, 0.03)), (0.06, 0.035, 0.06)), head)
        if kn in ('Goblin', 'Orc', 'Troll'):
            for x in (-1, 1):
                part(skin, *cone(add3(hp, (0.065 * x, 0.01, -0.01)), add3(hp, (0.16 * x * (1.2 if kn == 'Goblin' else 0.8), 0.05, -0.05)), 0.025, 6), head)
        if kn == 'Minotaur' or kn == 'Ogre':
            parts.add('Horns')
        for side, x in (('L', 1), ('R', -1)):
            th = sk.j('thigh.' + side, (0.08 * x * stocky, hip_y, 0), hips)
            kj = sk.j('knee.' + side, (0.09 * x * stocky, hip_y * 0.52, 0.04), th)
            ft = sk.j('foot.' + side, (0.09 * x * stocky, 0.05, 0), kj)
            to = sk.j('toe.' + side, (0.09 * x * stocky, 0.0, 0.11), ft)
            if bony:
                limb([th, kj, ft], [0.014, 0.012, 0.01], None, 6)
                part(skin, *box(add3(sk.pos[ft], (0, -0.02, 0.05)), (0.03, 0.015, 0.06)), ft)
            else:
                limb([th, kj, ft], [0.065 * stocky, 0.05 * stocky, 0.035 * stocky], None, 10)
                part(skin, *ellipsoid(add3(sk.pos[ft], (0, -0.02, 0.05)), (0.045 * stocky, 0.03, 0.08)), ft, to, lambda q: 0.0)
            arm = 1.0 + 0.25 * hunch
            shy = sk.pos[ch][1] + 0.06
            shz = sk.pos[ch][2]
            sh = sk.j('shoulder.' + side, (0.16 * x * stocky, shy, shz), ch)
            el = sk.j('elbow.' + side, (0.24 * x * stocky, shy - 0.22 * arm, shz + 0.02), sh)
            hd = sk.j('hand.' + side, (0.28 * x * stocky, shy - 0.43 * arm, shz + 0.07), el)
            tip = sk.j('fingers.' + side, (0.29 * x * stocky, shy - 0.5 * arm, shz + 0.09), hd)
            if bony:
                limb([sh, el, hd], [0.013, 0.011, 0.009], None, 6)
            else:
                part(skin, *ellipsoid(sk.pos[sh], (0.052 * stocky, 0.05 * stocky, 0.05 * stocky)), sh)
                limb([sh, el, hd], [0.055 * stocky, 0.045 * stocky, 0.035 * stocky], None, 10)
            part(skin, *ellipsoid(sk.pos[hd], (0.035 * stocky, 0.045 * stocky, 0.03 * stocky)), hd)
            for f in range(3):
                base = add3(sk.pos[hd], ((f - 1) * 0.015 * stocky * x, -0.04 * stocky, 0.015))
                part(horn if scary > 0.5 else skin, *cone(base, add3(base, (0, -0.035 - 0.02 * scary, 0.015)), 0.008 * stocky, 5), hd, tip, lambda q: 0.0)
        if kn in ('Goblin', 'Orc', 'Ogre', 'Troll') and not bony:
            # a loincloth: they're monsters, but they're dressed
            part(mat((0.32, 0.22, 0.14), 0, 0.9), *lathe([(0.14 * stocky, -0.12), (0.145 * stocky, -0.04), (0.135 * stocky, 0.03)], 14, y0=hip_y, squash=0.8), hips)
    elif plan == '4 legs':
        # a four-legged animal (or a dragon): one smooth body from the tail's root to the neck, a raised head with a
        # snout, legs under it (a lizard's splay out)
        reptile = (s.get('skin') or kind[1]) in ('Scales',) and kn != 'Dragon'
        height = 0.3 if reptile else 0.48
        length = 1.0
        back = sk.j('spine.0', (0, height, -length * 0.42))
        mid = sk.j('spine.1', (0, height + 0.03, -length * 0.12), back)
        chest = sk.j('spine.2', (0, height + 0.05, length * 0.18), mid)
        neck = sk.j('spine.3', (0, height + (0.08 if reptile else 0.2), length * 0.34), chest)
        head = sk.j('head', (0, height + (0.1 if reptile else 0.27), length * 0.46), neck)
        spine = [back, mid, chest, neck]
        P = [sk.pos[x] for x in spine] + [sk.pos[head]]
        w = 0.13 * bulk * (0.8 if reptile else 1.0)
        pts, tris = sweep([add3(P[0], (0, 0, -0.06)), P[0], P[1], P[2], add3(P[2], (0, 0.03, 0.08)), P[3]],
                          [w * 0.55, w * 0.9, w * 1.0, w * 1.1, w * 0.8, w * 0.5], 16, squash=1.15 if not reptile else 0.7)
        part(skin, pts, tris, back, neck, along(P[0], P[3]))
        hp = P[4]
        part(skin, *ellipsoid(hp, (0.065, 0.06, 0.075)), head)
        part(skin, *ellipsoid(add3(hp, (0, -0.015, 0.09)), (0.04, 0.035, 0.07)), head)
        part(mat((0.08, 0.06, 0.06), 0, 0.3), *ellipsoid(add3(hp, (0, -0.005, 0.158)), (0.015, 0.012, 0.01), 4, 8), head)
        if (s.get('skin') or kind[1]) == 'Fur':
            for x in (-1, 1):
                part(skin, *cone(add3(hp, (0.035 * x, 0.04, -0.01)), add3(hp, (0.05 * x, 0.11, -0.03)), 0.025, 5), head)
        for p, sj in ((0, chest), (1, back)):
            spp = sk.pos[sj]
            for side, x in (('L', 1), ('R', -1)):
                hip = sk.j('leg%d.%s.hip' % (p, side), (0.08 * x, spp[1] - 0.02, spp[2]), sj)
                if reptile:
                    knee = sk.j('leg%d.%s.knee' % (p, side), (0.2 * x, spp[1] - 0.05, spp[2] + 0.04), hip)
                    foot = sk.j('leg%d.%s.foot' % (p, side), (0.24 * x, 0.0, spp[2] + 0.06), knee)
                else:
                    back_bend = -1 if p == 1 else 1
                    knee = sk.j('leg%d.%s.knee' % (p, side), (0.09 * x, spp[1] * 0.5, spp[2] - 0.05 * back_bend), hip)
                    foot = sk.j('leg%d.%s.foot' % (p, side), (0.09 * x, 0.0, spp[2] + 0.02), knee)
                limb([hip, knee, foot], [0.06 * bulk, 0.04, 0.026], None, 10)
                part(skin, *ellipsoid(add3(sk.pos[foot], (0, 0.015, 0.025)), (0.035, 0.02, 0.05)), foot)
        if 'Tail' in parts:
            prev = back
            tail = []
            for t in range(5):
                prev = sk.j('tail.%d' % t, (0, P[0][1] - (0.04 if reptile else -0.02) * (t + 1) * 0.6, P[0][2] - 0.13 * (t + 1)), prev)
                tail.append(prev)
            limb([back] + tail, [w * 0.6, w * 0.45, w * 0.35, w * 0.25, w * 0.15, 0.004], None, 8)
            parts.discard('Tail')
    elif plan in ('6 legs', '8 legs', '10 legs'):
        pairs = legs // 2
        n = max(4, pairs + 3)
        length = 1.0 if legs <= 4 else 0.9 + 0.05 * pairs
        height = 0.4
        prev = -1
        for k in range(n):
            z = -length / 2 + length * k / (n - 1)
            prev = sk.j('spine.%d' % k, (0, height + 0.03 * math.sin(k), z), prev)
            spine.append(prev)
        # the body: a segment round each spine bone (a spider: a big round abdomen and a smaller front)
        for k, sj in enumerate(spine):
            c = sk.pos[sj]
            if s['kind'].startswith('Spider') or plan == '8 legs' and 'Scorpion' not in s['kind']:
                rr = (0.26, 0.22, 0.28) if k < n // 2 else (0.15, 0.12, 0.16)
            else:
                rr = (0.13 * bulk, 0.11 * bulk, length / (n - 1) * 0.75)
            part(skin, *ellipsoid(c, rr), sj)
        for p in range(pairs):
            sj = spine[1 + round(p * (n - 3) / max(1, pairs - 1))] if pairs > 1 else spine[n // 2]
            spp = sk.pos[sj]
            spread = 0.15 if legs <= 4 else 0.35 + 0.05 * pairs
            for side, x in (('L', 1), ('R', -1)):
                hip = sk.j('leg%d.%s.hip' % (p, side), (0.1 * x, spp[1], spp[2]), sj)
                if legs <= 4:
                    knee = sk.j('leg%d.%s.knee' % (p, side), (0.12 * x, spp[1] * 0.5, spp[2] + 0.03), hip)
                    foot = sk.j('leg%d.%s.foot' % (p, side), (0.12 * x, 0.0, spp[2] + 0.02), knee)
                    limb([hip, knee, foot], [0.05 * bulk, 0.035, 0.025])
                else:
                    zs = (p - (pairs - 1) / 2) * 0.12
                    knee = sk.j('leg%d.%s.knee' % (p, side), (spread * 0.6 * x, spp[1] + 0.12, spp[2] + zs), hip)
                    foot = sk.j('leg%d.%s.foot' % (p, side), (spread * x, 0.0, spp[2] + zs * 1.5), knee)
                    limb([hip, knee, foot], [0.03, 0.022, 0.008], accent if s.get('skin') == 'Chitin' and p % 2 else None, 6)
        head = sk.j('head', (0, sk.pos[spine[-1]][1] + 0.04, sk.pos[spine[-1]][2] + 0.14), spine[-1])
        hr = 0.1 if legs <= 4 else 0.08
        part(skin, *ellipsoid(sk.pos[head], (hr, hr * 0.85, hr * 1.25)), head)
    elif plan == 'Snake':
        prev = -1
        for k in range(12):
            z = -1.0 + 2.0 * k / 11
            prev = sk.j('spine.%d' % k, (0.12 * math.sin(k * 0.8), 0.08 + (0.25 if k > 9 else 0.0) * (k - 9) / 2 if k > 9 else 0.08, z * 0.8), prev)
            spine.append(prev)
        path = [sk.pos[j] for j in spine]
        radii = [0.03 + 0.07 * math.sin(math.pi * (k + 1) / 13) for k in range(12)]
        for k in range(11):
            pts, tris = sweep([path[k], path[k + 1]], [radii[k], radii[k + 1]], 12)
            part(skin, pts, tris, spine[k], spine[k + 1], along(path[k], path[k + 1]))
        head = sk.j('head', add3(path[-1], (0, 0.02, 0.1)), spine[-1])
        part(skin, *ellipsoid(sk.pos[head], (0.08, 0.06, 0.12)), head)
    elif plan == 'Slime':
        core = sk.j('core', (0, 0.3, 0))
        topj = sk.j('top', (0, 0.6, 0), core)
        head = topj
        spine = [core]
        pts, tris = lathe([(0.0, 0.0), (0.42, 0.02), (0.48, 0.12), (0.42, 0.32), (0.28, 0.5), (0.1, 0.6), (0.0, 0.62)], 24)
        part(skin, pts, tris, core, topj, lambda p: p[1] / 0.62)
        part(mat((1, 1, 1), 0, 0.05, glow=(0.2, 0.5, 0.3)), *ellipsoid((0, 0.22, 0), (0.12, 0.1, 0.12)), core)
    else:  # Flying: two legs and two big wings, a short body
        hips = sk.j('hips', (0, 0.5, 0))
        ch = sk.j('chest', (0, 0.62, 0.12), hips)
        head = sk.j('head', (0, 0.7, 0.3), ch)
        spine = [hips, ch]
        part(skin, *ellipsoid((0, 0.56, 0.05), (0.14 * bulk, 0.13, 0.25)), hips, ch, along((0, 0.5, -0.1), (0, 0.62, 0.2)))
        part(skin, *ellipsoid(sk.pos[head], (0.07, 0.07, 0.1)), head)
        for side, x in (('L', 1), ('R', -1)):
            th = sk.j('leg0.%s.hip' % side, (0.06 * x, 0.45, 0.0), hips)
            kn = sk.j('leg0.%s.knee' % side, (0.08 * x, 0.24, 0.06), th)
            ft = sk.j('leg0.%s.foot' % side, (0.08 * x, 0.0, 0.02), kn)
            limb([th, kn, ft], [0.035, 0.025, 0.015])
        parts.add('Wings')
    # the face: eyes, fangs, horns
    hp = sk.pos[head]
    hr = 0.08 if plan != 'Slime' else 0.3
    front = hp[2] + (hr * 1.1 if plan != 'Slime' else 0.35)
    ey = hp[1] + (0.02 if plan != 'Slime' else -0.02)
    eyes = [(-0.035, 0), (0.035, 0)]
    if 'Extra eyes' in parts:
        eyes += [(-0.06, -0.025), (0.06, -0.025), (-0.018, 0.03), (0.018, 0.03)]
    for ex, dy in eyes:
        er = 0.014 if abs(dy) < 0.01 else 0.009
        part(eye, *ellipsoid((ex * (1 if plan != 'Slime' else 2.5), ey + dy, front - 0.01), (er, er, er * 0.6), 5, 8), head)
    if 'Fangs' in parts:
        for x in (-0.022, 0.022):
            part(tooth, *cone((x, ey - 0.04, front - 0.01), (x * 0.8, ey - 0.075 - 0.02 * scary, front + 0.01), 0.008, 6), head)
    if 'Horns' in parts:
        for x in (-1, 1):
            path = [(0.04 * x, hp[1] + 0.05, hp[2]), (0.09 * x, hp[1] + 0.11, hp[2] - 0.03), (0.11 * x, hp[1] + 0.18 + 0.06 * scary, hp[2] - 0.08)]
            part(horn, *sweep(path, [0.018, 0.012, 0.001], 7), head)
    if 'Pincers' in parts and plan not in ('Slime',):
        for x in (-1, 1):
            base = (0.05 * x, hp[1] - 0.02, front)
            p1 = sk.j('pincer.%s' % ('L' if x > 0 else 'R'), base, head)
            pts, tris = sweep([base, (0.12 * x, hp[1], front + 0.12), (0.06 * x, hp[1] - 0.01, front + 0.22)], [0.02, 0.016, 0.002], 7)
            part(accent if s.get('skin') == 'Chitin' else horn, pts, tris, p1)
    if 'Tail' in parts:
        root = spine[0]
        rp = sk.pos[root]
        prev = root
        tail = []
        scorp = 'Scorpion' in s['kind']
        for t in range(5):
            if scorp:
                pos = (0, rp[1] + 0.08 * (t + 1) ** 1.2, rp[2] - 0.12 + (-0.06 * t if t < 3 else 0.05 * (t - 3)))
            else:
                pos = (0, rp[1] - 0.03 * t, rp[2] - 0.14 * (t + 1))
            prev = sk.j('tail.%d' % t, pos, prev)
            tail.append(prev)
        limb([root] + tail, [0.06, 0.05, 0.04, 0.03, 0.02, 0.006], None, 7)
        if scorp:
            part(accent, *cone(sk.pos[tail[-1]], add3(sk.pos[tail[-1]], (0, -0.05, 0.08)), 0.02, 6), tail[-1])
    if 'Wings' in parts and plan != 'Slime':
        anchor = spine[min(len(spine) - 1, max(1, len(spine) // 2))]
        ap = sk.pos[anchor]
        span = 0.7 if plan == 'Flying' else 0.5
        membrane = dict(skin, color=[c * 0.7 for c in skin['color']], alpha=0.92)
        for side, x in (('L', 1), ('R', -1)):
            w0 = sk.j('wing.%s' % side, (0.1 * x, ap[1] + 0.08, ap[2]), anchor)
            w1 = sk.j('wing.%s.1' % side, (span * 0.5 * x, ap[1] + 0.28, ap[2] - 0.05), w0)
            w2 = sk.j('wing.%s.2' % side, (span * x, ap[1] + 0.34, ap[2] - 0.12), w1)
            limb([w0, w1, w2], [0.02, 0.014, 0.004], horn, 6)
            # the membrane: a fan from the arm down to the body, scalloped
            p0, p1, p2 = sk.pos[w0], sk.pos[w1], sk.pos[w2]
            pts = [p0, p1, p2]
            for k in range(5):
                t = k / 4
                pts.append((x * (span * (1 - t) + 0.12 * t), ap[1] + 0.05 - 0.12 * math.sin(math.pi * t) - 0.06 * (k % 2), ap[2] - 0.1 - 0.05 * (1 - t)))
            tris = [(0, 1, 7), (1, 2, 3), (1, 3, 4), (1, 4, 5), (1, 5, 6), (1, 6, 7)]
            if x < 0:
                tris = [(a, c, b) for a, b, c in tris]
            w = [[(w0, 1.0)], [(w1, 1.0)], [(w2, 1.0)]] + [[(w2, 1 - k / 4), (w1, k / 4)] if k < 4 else [(w0, 1.0)] for k in range(5)]
            m.add(membrane, pts, tris, w)
    if 'Armour plates' in parts:
        for k, sj in enumerate(spine[:-1] if len(spine) > 2 else spine):
            c = sk.pos[sj]
            part(dict(accent, color=[min(1, x * 0.8) for x in skin['color']], metal=0.3, rough=0.3),
                 *box((c[0], c[1] + (0.12 if plan != '2 legs' else 0.0), c[2] + (0 if plan != '2 legs' else 0.1)), (0.11, 0.02, 0.06)), sj)
    if 'Spikes' in parts:
        for sj in spine:
            c = sk.pos[sj]
            up = 0.14 if plan not in ('2 legs',) else 0.12
            base = (c[0], c[1] + up * 0.8, c[2] - (0.08 if plan == '2 legs' else 0))
            part(horn, *cone(base, (base[0], base[1] + 0.06 + 0.06 * scary, base[2] - 0.03), 0.02, 6), sj)
    # scale to its size (its longest side)
    lo, hi = m.bounds()
    longest = max(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) or 1.0
    k = size_ft(s) * FT / longest
    m.parts = [(mm, [(p[0] * k, p[1] * k, p[2] * k) for p in pts], tris) for mm, pts, tris in m.parts]
    sk.pos = [(p[0] * k, p[1] * k, p[2] * k) for p in sk.pos]
    # feet on the floor
    lo, _ = m.bounds()
    dy = -lo[1]
    m.parts = [(mm, [(p[0], p[1] + dy, p[2]) for p in pts], tris) for mm, pts, tris in m.parts]
    sk.pos = [(p[0], p[1] + dy, p[2]) for p in sk.pos]
    return m, sk


def monster_numbers(s, m):
    r = random.Random(s.get('seed', 1) * 13 + 5)
    kind = KINDS.get(s['kind'], KINDS['Wolf'])
    rank = int(s.get('rank', 3))
    parts = set(s.get('parts') if s.get('parts') is not None else kind[2])
    lvl = int(3 + rank * 7 + r.randint(0, 5))
    hp = int(round((120 + 220 * rank ** 1.6) * (0.7 + 0.6 * s['size']) * (1.3 if s.get('skin') in ('Stone', 'Bone') else 1.0), -1))
    attacks = []
    if 'Fangs' in parts:
        attacks.append('Bite (venom)' if s.get('skin') == 'Chitin' else 'Bite')
    if s['kind'].startswith('Spider'):
        attacks.append('web shot')
    if 'Pincers' in parts:
        attacks.append('pinch')
    if 'Tail' in parts:
        attacks.append('sting' if 'Scorpion' in s['kind'] else 'tail sweep')
    if 'Horns' in parts:
        attacks.append('charge')
    if 'Wings' in parts:
        attacks.append('dive')
    if s['kind'] in ('Dragon', 'Wyvern', 'Basilisk'):
        attacks.append({'Dragon': 'fire breath', 'Wyvern': 'poison spit', 'Basilisk': 'stone gaze'}[s['kind']])
    if (s.get('plan') or kind[0]) == '2 legs':
        attacks.append('club swing' if s['kind'] in ('Ogre', 'Troll', 'Orc', 'Goblin') else 'claw')
    if (s.get('plan') or kind[0]) == 'Slime':
        attacks.append('engulf')
    if len(attacks) < 2:
        attacks.append('pounce')
    weak = {'Chitin': 'Fire', 'Fur': 'Fire', 'Scales': 'Ice', 'Bone': 'Holy', 'Stone': 'Lightning', 'Slime': 'Lightning'}.get(s.get('skin') or kind[1], 'Fire')
    lo_floor = 1 + rank * 6
    drops = {'Chitin': ['Chitin shard (common)'], 'Fur': ['Thick pelt (common)'], 'Scales': ['Scale (common)'], 'Bone': ['Old bone (common)'],
             'Stone': ['Stone core (common)'], 'Slime': ['Slime jelly (common)']}.get(s.get('skin') or kind[1], [])
    if s['kind'].startswith('Spider'):
        drops = ['Spider silk (common)', 'Venom sac (rare)']
    elif 'Fangs' in parts:
        drops.append('%s fang (rare)' % kind[6])
    # a weapon drop, made in Weapons & items from these numbers
    wk = r.choice(['Dagger', 'Sword', 'Spear', 'Axe', 'Bow'])
    rar = min(4, max(0, rank // 2))
    el = {'Fire': 'Ice', 'Ice': 'Fire', 'Holy': 'Dark', 'Lightning': 'Lightning'}.get(weak, 'None') if rank >= 3 else 'None'
    weapon = dict(weapon_defaults(), kind=wk, rarity=rar, element=el, seed=r.randint(1, 10 ** 6), blade=r.choice(['Steel', 'Black iron', 'Bone', 'Obsidian']))
    weapon['name'] = '%s %s %s' % (s.get('name', kind[6]).split()[0], (kind[6] + ' fang') if 'Fangs' in parts else kind[6].lower(), wk.lower())
    return {'level': lvl, 'health': hp, 'attacks': ' · '.join(attacks[:3]), 'weak': weak, 'floors': 'Labyrinth floors %d–%d' % (lo_floor, lo_floor + 12),
            'drops': drops, 'weapon': {'name': weapon['name'].capitalize(), 'rarity': RARITIES[rar].lower(), 'settings': weapon},
            'xp': int(round(40 * (1 + rank) ** 2, -1)), 'gold': '%d–%d' % (20 * (1 + rank) ** 1.5 // 1, 50 * (1 + rank) ** 1.5 // 1)}


def monster_moves(plan):
    """The moves a monster gets (Animate it's gait moves): Idle, Walk, Run, Attack, Hit, Die where its body has them."""
    if plan == 'Slime':
        return ['Idle', 'Crawl', 'Attack', 'Hit', 'Die']
    if plan == 'Snake':
        return ['Idle', 'Slither', 'Attack', 'Hit', 'Die']
    if plan == 'Flying':
        return ['Idle', 'Walk', 'Fly', 'Attack', 'Hit', 'Die']
    return ['Idle', 'Walk', 'Run', 'Attack', 'Hit', 'Die']


# ---------------------------------------------------------------- monsters made by AI (the owner, Dec 21, 2026)
#
# The owner: the monsters made from parts look "super low quality and fake like toys", and yes to making them with the
# AI instead. By default a monster is now made on the Nvidia PC (hearth-forge.py's monster job, one queue entry each):
#   1. its settings and words become a prompt (monster_prompt) and Hearth Imagine's picture model draws a detailed
#      concept of it: full body, a neutral pose (A or T pose where the body allows), a plain background;
#   2. Hunyuan3D 2.1 (or TRELLIS.2, Forge › Settings › Monsters) makes the model from that picture at full detail, with
#      its PBR textures (Hunyuan3D 2.0's painter, the texture step on every core, no face reduction);
#   3. UniRig (or Puppeteer) rigs it, and forge_rig gives it its moves (Idle, Walk, Run, Attack, Hit, Die where its body
#      has them), the same files Rig it and Animate it make;
#   4. adopt() brings it into ~/Hearth/Forge/monsters with its numbers (monster_numbers: level, health, attacks, drops).
# The parts generator above stays as Quick sketch: picked on the Monsters tab, or offered when the Nvidia PC is off or
# can't make it.

MONSTER_MODELS = ('hunyuan3d-2.1', 'trellis-2')
MONSTER_RIGGERS = ('unirig', 'puppeteer')
# how each body stands for its concept picture: neutral, limbs apart, so the shape comes out whole and riggable
POSES = {'2 legs': 'standing upright in a neutral A-pose, arms held out from the body, legs slightly apart, facing the viewer',
         '4 legs': 'standing still on all four legs, legs straight and apart, head forward, tail out straight, seen from the front three-quarter side',
         '6 legs': 'standing still on all six legs spread evenly apart, body level, seen from the front three-quarter side from slightly above',
         '8 legs': 'standing still on all eight legs spread evenly apart, body level, seen from the front three-quarter side from slightly above',
         '10 legs': 'standing still on all ten legs spread evenly apart, body level, seen from the front three-quarter side from slightly above',
         'Snake': 'lying in a loose open S-curve with its head raised, the whole length of the body in view, seen from the front three-quarter side',
         'Slime': 'resting on the ground in a rounded mound, its whole body in view, facing the viewer',
         'Flying': 'standing in a neutral T-pose with both wings spread wide open, legs apart, facing the viewer'}
MONSTER_SKIN = {'Scales': 'overlapping scales', 'Fur': 'thick matted fur', 'Chitin': 'glossy hard chitin plates', 'Bone': 'bare weathered bone',
              'Stone': 'cracked rough stone', 'Slime': 'translucent wet slime'}
PART_WORDS = {'Horns': 'curved horns', 'Wings': 'large membranous wings', 'Tail': 'a long tail', 'Extra eyes': 'many eyes', 'Fangs': 'sharp fangs',
              'Armour plates': 'heavy armour plates', 'Spikes': 'rows of spikes', 'Pincers': 'big pincers'}
ELEMENT_WORDS = {'Fire': 'glowing embers in the cracks of its body, fire element', 'Ice': 'frost and ice crystals on its body, ice element',
                 'Lightning': 'crackling arcs of lightning over its body, lightning element', 'Dark': 'dark purple shadow wisps, dark element',
                 'Holy': 'soft golden light from within, holy element'}
SCARY_WORDS = ('cute and harmless looking', 'odd and unsettling', 'mean and aggressive', 'nasty, menacing and battle-scarred', 'horrifying, nightmarish and terrifying')
# what the picture must never be (the owner: "fake like toys")
MONSTER_NEGATIVE = ('toy, plastic, figurine, action figure, miniature, low poly, cartoon, chibi, cel shading, flat colours, blurry, out of focus, '
                    'cropped, cut off, partial body, close-up, several creatures, duplicate, people, person, rider, text, words, watermark, logo, frame, '
                    'busy background, scenery, landscape, ground clutter, motion blur, action pose, jumping, deformed, extra limbs, fused limbs')


def colour_words(rgb):
    """A colour as plain words for a prompt ((0.55, 0.12, 0.1) → "dark red")."""
    import colorsys
    r, g, b = [min(1.0, max(0.0, float(x))) for x in list(rgb)[:3]]
    h, sat, v = colorsys.rgb_to_hsv(r, g, b)
    if sat < 0.18:
        return 'black' if v < 0.22 else 'white' if v > 0.85 else 'dark grey' if v < 0.4 else 'grey'
    deg = h * 360
    name = next(n for top, n in ((15, 'red'), (40, 'orange'), (65, 'yellow'), (90, 'yellow-green'), (160, 'green'), (200, 'teal'), (255, 'blue'),
                                 (290, 'purple'), (335, 'magenta'), (361, 'red')) if deg < top)
    if v < 0.35:
        return 'black' if v < 0.18 else 'dark ' + name
    if sat < 0.35 and v > 0.75:
        return 'pale ' + name
    return name


def monster_prompt(s):
    """The concept picture's prompt from the monster's settings and words: its kind, body, skin, parts, size, how
    scary, rank and element, its colours, and what the person typed (kept as they wrote it). Returns {title, words,
    negative, pose}."""
    s = dict(monster_defaults(), **{k: v for k, v in (s or {}).items() if v is not None})
    kind = KINDS.get(s.get('kind'), KINDS['Wolf'])
    plan = s.get('plan') or kind[0]
    skin = s.get('skin') or kind[1]
    parts = [p for p in PARTS if p in set(s.get('parts') if s.get('parts') is not None else kind[2])]
    rank = min(len(RANKS) - 1, max(0, int(s.get('rank', 3))))
    scary = SCARY_WORDS[min(4, max(0, int(round(float(s.get('scary', 0.5)) * 4))))]
    ft = size_ft(s)
    kname = s['kind'].split('(')[0].strip().lower() if s.get('kind') in KINDS else kind[6].lower()
    legs = {'2 legs': 'two-legged', '4 legs': 'four-legged', '6 legs': 'six-legged', '8 legs': 'eight-legged', '10 legs': 'ten-legged',
            'Snake': 'legless serpentine', 'Slime': 'limbless', 'Flying': 'winged flying'}.get(plan, '')
    rank_words = {'F': 'a weak young', 'E': 'a common', 'D': 'a seasoned', 'C': 'a dangerous', 'B': 'an elite', 'A': 'a fearsome boss',
                  'S': 'an ancient legendary', 'SS': 'a calamity-class primordial'}[RANKS[rank]]
    own = (s.get('words') or '').strip().rstrip('.')
    # the most important first (the picture model weighs the start most): what it is, the pose and the plain background
    bits = ['Detailed fantasy creature concept art of %s %s %s' % (rank_words, legs, kname)]
    if own:
        bits.append(own)
    bits.append(POSES.get(plan, POSES['4 legs']))
    bits.append('one creature alone, full body in frame from head to feet and tail, centred, plain light grey studio background')
    bits.append('its body covered in %s' % MONSTER_SKIN.get(skin, skin.lower()))
    if parts:
        bits.append('with ' + ', '.join(PART_WORDS[p] for p in parts))
    col = s.get('color') or kind[3]
    acc = s.get('accent') or kind[4]
    bits.append('mostly %s with %s markings' % (colour_words(col), colour_words(acc)))
    if ELEMENT_WORDS.get(s.get('element')):
        bits.append(ELEMENT_WORDS[s['element']])
    bits.append(scary)
    bits.append('about %s ft %s' % (('%g' % ft), 'tall' if plan in ('2 legs', 'Flying') else 'long' if plan == 'Snake' else 'across'))
    bits.append('soft even lighting, realistic anatomy, photoreal skin and material textures, sharp fine detail, high resolution game asset reference')
    title = (own.split(',')[0].split('.')[0].strip()[:60] if own else '') or s.get('name') or kind[6]
    return {'title': title[:1].upper() + title[1:], 'words': ', '.join(bits), 'negative': MONSTER_NEGATIVE, 'pose': POSES.get(plan, POSES['4 legs'])}


def rig_says(plan):
    """What the rigger is told about the body (forge_rig.hints_from_words), as Rig it's "Tell Forge" says it."""
    return {'Snake': "it has no legs, it's a snake", 'Slime': 'it has no legs', 'Flying': 'it has two legs and two wings'}.get(plan, 'it has %s' % plan)


def monster_ask(s, model='hunyuan3d-2.1', rigger='unirig'):
    """What the Nvidia PC's Forge service is asked for one AI monster (hearth-forge.py run_monster): the prompt, the
    model at full detail with its PBR textures, the rigger, the moves its body gets, and the settings kept with it."""
    s = dict(monster_defaults(), **{k: v for k, v in (s or {}).items() if v is not None})
    s.setdefault('seed', int(time.time()))
    kind = KINDS.get(s['kind'], KINDS['Wolf'])
    plan = s.get('plan') or kind[0]
    if not s.get('name'):
        r = random.Random(s['seed'])
        s['name'] = '%s %s' % (r.choice(NAME_FIRST[RANKS[min(len(RANKS) - 1, max(0, int(s.get('rank', 3))))]]), kind[6])
    p = monster_prompt(s)
    model = model if model in MONSTER_MODELS else MONSTER_MODELS[0]
    rigger = rigger if rigger in MONSTER_RIGGERS else MONSTER_RIGGERS[0]
    clean = {k: v for k, v in s.items() if k not in ('locks', 'roll', 'mode', 'view', 'light', 'maker', '_rolled')}
    return {'title': s['name'], 'mode': 'words', 'words': p['words'], 'negative': p['negative'],
            'model': model, 'detail': 'highest', 'textures': 'pbr', 'textureSize': '2k', 'seed': int(s['seed']) % 99991 or 1, 'gen': 'monsters',
            'pipeline': 'monster', 'rigger': rigger, 'rigSays': rig_says(plan), 'moves': monster_moves(plan), 'genSettings': clean}


def monster_asks(s, n=6, model='hunyuan3d-2.1', rigger='unirig', roll=True, seed=None):
    """Roll: n monsters' asks, the locked choices kept and the rest rolled (roll_settings); Make: the settings as
    they are (n = 1)."""
    r = random.Random(seed if seed is not None else (s.get('roll') or int(time.time() * 1000)))
    out = []
    for _ in range(max(1, min(6, int(n)))):
        rs = roll_settings('monsters', dict(monster_defaults(), **s), r) if roll else dict(s, seed=s.get('seed') or r.randint(1, 10 ** 9))
        if roll:
            rs.pop('name', None)
            if 'element' not in set(s.get('locks') or []):
                rs['element'] = r.choice(['None', 'None', 'None'] + [e for e in ELEMENTS if e != 'None'])
        out.append(monster_ask(rs, model, rigger))
    return out


def skin_of(m):
    """Every point's bones in model order (as model.glb's points come out), at most 4, weights summing to 1."""
    vj, vw = [], []
    for (_, pts, _), bones in zip(m.parts, m.bones):
        for k in range(len(pts)):
            b = (bones[k] if bones else [(0, 1.0)])[:4]
            tot = sum(w for _, w in b) or 1.0
            j = [x for x, _ in b] + [0] * (4 - len(b))
            w = [x / tot for _, x in b] + [0.0] * (4 - len(b))
            vj.append(j)
            vw.append(w)
    return vj, vw


# ---------------------------------------------------------------- characters and clothing (creator recipes)

CHAR_KINDS = ('Human', 'Elf', 'Beastkin', 'Demon', 'Dragonkin', 'Any')
HAIR_COLOURS = {'black': '#1a1a22', 'silver': '#e6e6ee', 'white': '#f2f2f4', 'blonde': '#f0d070', 'gold': '#e8c050', 'red': '#c23a4a', 'crimson': '#9a1e2a',
                'pink': '#f08cb4', 'blue': '#3a6ad8', 'navy': '#1e2a5a', 'purple': '#9a6ad0', 'violet': '#8a5ad8', 'green': '#3a9a5a', 'brown': '#6a4028',
                'orange': '#e87a2a', 'teal': '#2aa8a0', 'grey': '#8a8a92', 'gray': '#8a8a92'}
EYE_COLOURS = {'ice': '#7fd8ff', 'icy': '#7fd8ff', 'blue': '#3a7ad8', 'red': '#d03030', 'crimson': '#b01828', 'green': '#40a060', 'gold': '#e0a030',
               'golden': '#e0a030', 'amber': '#d89030', 'purple': '#9050d0', 'violet': '#9050d0', 'pink': '#e070a0', 'grey': '#8a8a9a', 'brown': '#6a4a30'}
FIRST_NAMES = ['Akane', 'Rin', 'Mimi', 'Kuro', 'Aoi', 'Yuki', 'Nyx', 'Sera', 'Lyra', 'Hana', 'Mira', 'Eris', 'Kaede', 'Noa', 'Riku', 'Sora', 'Ren', 'Asha',
               'Iris', 'Luna', 'Vale', 'Elowen', 'Shiori', 'Tsubaki']
CLASSES = ['Swordswoman', 'Shadow mage', 'Archer', 'Cleric', 'Knight', 'Thief', 'Summoner', 'Monk', 'Ranger', 'Alchemist', 'Bard', 'Lancer']
VOICES = ['soft', 'bright', 'low', 'calm', 'playful', 'cold']
OUTFIT_STYLES = ('Goth', 'Fantasy', 'Armour', 'School', 'Casual', 'Kimono')
CLOTH = ('Cotton', 'Satin', 'Leather', 'Lace', 'Metal')
PATTERNS = ('Plain', 'Stripes', 'Plaid', 'Floral')
PIECES = ('Top', 'Bottom', 'Legs', 'Feet', 'Neck', 'Head')


def creator_dir():
    """Where the anime game's character creator lives (its mods/ holds the part packs): $HEARTH_CREATOR_DIR, then
    ~/Hearth/Creator, then ~/hearth-creator (the owner's PC)."""
    for d in (os.environ.get('HEARTH_CREATOR_DIR'), os.path.join(HOME, 'Hearth', 'Creator'), os.path.join(HOME, 'hearth-creator')):
        if d and os.path.isdir(os.path.join(d, 'mods')):
            return d
    return ''


def packs(kind):
    """The creator's parts of a kind ('hair' or 'outfits'): [(pack, name, path to .vrm, picture or '')]."""
    d = creator_dir()
    out = []
    if not d:
        return out
    mods = os.path.join(d, 'mods')
    for pack in sorted(os.listdir(mods)):
        folder = os.path.join(mods, pack, 'creator', kind)
        if not os.path.isdir(folder):
            continue
        for f in sorted(os.listdir(folder)):
            if f.lower().endswith('.vrm'):
                p = os.path.join(folder, f)
                pic = p[:-4] + '.png'
                out.append((pack, os.path.splitext(f)[0], os.path.realpath(p) if os.path.islink(p) else p, pic if os.path.isfile(pic) else ''))
    return out


def part_label(name):
    m = re.match(r'AvatarSample_([A-Z])$', name)
    return m.group(1) if m else name.replace('_', ' ')


def kind_extras(kind, r):
    """What a kind wears on its head and back (the creator's extras)."""
    return {'Human': [], 'Elf': ['elf ears'], 'Beastkin': r.choice([['ears', 'tail'], ['ears'], ['ears', 'tail', 'fox']]),
            'Demon': ['horns', 'tail'] + (['wings'] if r.random() < 0.6 else []), 'Dragonkin': ['horns', 'tail', 'scales']}.get(kind, [])


def character_defaults():
    return {'kind': 'Any', 'hair': '', 'hair_colours': ['#eeeef2', '#1a1a26'], 'outfit': '', 'face': 'Soft', 'eyes': '#7fd8ff', 'extras': [],
            'height': 0.55, 'build': 0.4, 'bust': 0.45, 'hips': 0.5, 'variety': 0.7}


def build_character(s, r):
    """A character recipe from settings; unlocked parts picked by r. Always an adult (height and build kept in the
    creator's adult range), always clothed (an outfit is always picked)."""
    locks = set(s.get('locks') or [])
    hair = packs('hair')
    outfits = packs('outfits')
    out = dict(s)
    kind = s.get('kind') or 'Any'
    if kind == 'Any' and 'kind' not in locks:
        kind = r.choice(CHAR_KINDS[:-1])
    out['kind_rolled'] = kind
    wild = s.get('variety', 0.7)
    if 'hair' not in locks or not s.get('hair'):
        if hair:
            out['hair'] = r.choice(hair)[2]
        cols = list(HAIR_COLOURS.values())
        a = r.choice(cols)
        out['hair_colours'] = [a, r.choice(cols) if r.random() < 0.3 * wild else a]
    if 'outfit' not in locks or not s.get('outfit'):
        if outfits:
            out['outfit'] = r.choice(outfits)[2]
    if not out.get('outfit') and outfits:
        out['outfit'] = outfits[0][2]  # always clothed
    if 'face' not in locks:
        out['eyes'] = r.choice(list(EYE_COLOURS.values()))
        out['face'] = r.choice(['Soft', 'Sharp', 'Round', 'Cool'])
    if 'extras' not in locks:
        out['extras'] = kind_extras(kind, r)
    for k, spread in (('height', 0.35), ('build', 0.35), ('bust', 0.4), ('hips', 0.35)):
        if k not in locks:
            out[k] = min(1.0, max(0.0, s.get(k, 0.5) + r.uniform(-spread, spread) * wild))
    # an adult's height: 5 ft 0 in to 6 ft 2 in
    out['height'] = min(1.0, max(0.0, out['height']))
    out['name'] = r.choice(FIRST_NAMES)
    out['class'] = r.choice(CLASSES)
    out['voice'] = r.choice(VOICES)
    out['story'] = story(out, r)
    return out


def height_text(h):
    inches = 60 + h * 14
    return in_ft(inches)


def story(c, r):
    k = c.get('kind_rolled') or c.get('kind') or 'Human'
    home = r.choice(['a village at the edge of the labyrinth', 'the sealed fortress\'s outer town', 'a mountain shrine', 'the royal capital',
                     'a port city in the south'])
    want = r.choice(['to find a sister lost on the twentieth floor', 'to pay back a debt to the guild', 'to break a curse on her family',
                     'to see the labyrinth\'s last floor', 'to master the old sword style of her teacher'])
    return '%s, a %s %s from %s, came to the labyrinth %s.' % (c.get('name', 'She'), k.lower(), c.get('class', 'adventurer').lower(), home, want)


def creator_recipe(c):
    """The creator's own Character (hearth-engine hearth-game creator.rs) for this recipe: what its save holds."""
    hc = c.get('hair_colours') or ['#6a4028']
    extras = []
    ex = set(c.get('extras') or [])
    if ex & {'ears', 'fox'}:
        extras.append('ears')
    if 'tail' in ex:
        extras.append('tail')
    if 'wings' in ex:
        extras.append('wings')
    if 'horns' in ex:
        extras.append('horns')
    if len(hc) > 1 and hc[1] != hc[0]:
        extras.append('hair2=%s' % hc[1])
    b = c.get('build', 0.5)
    body = 'height=%.3f,weight=%.3f,muscle=%.3f,bust=%.3f,hips=%.3f' % (0.85 + 0.3 * c.get('height', 0.5), 0.85 + 0.3 * b, 0.9 + 0.3 * max(0.0, b - 0.5),
                                                                       0.6 + 1.4 * c.get('bust', 0.45) ** 1.1, 0.8 + 0.4 * c.get('hips', 0.5))
    face = 'ear_point=1.000' if 'elf ears' in ex else ''
    return {'name': c.get('name', ''), 'face': face, 'hair': 'file:' + c['hair'] if c.get('hair') else '', 'outfit': 'file:' + c['outfit'] if c.get('outfit') else '',
            'colors': 'hair=%s,eyes=%s' % (hc[0], c.get('eyes', '#6a4a30')), 'body': body, 'extras': ','.join(extras), 'adult': True, 'clothed': True}


def creator_base():
    """The creator's base character (the first .vrm beside it: Molly on the owner's PC), or ''."""
    d = creator_dir()
    if not d:
        return ''
    vrms = sorted(f for f in os.listdir(d) if f.lower().endswith('.vrm'))
    return os.path.join(d, vrms[0]) if vrms else ''


def creator_program():
    """The creator itself: $HEARTH_CREATOR, then creator or hearth-creator beside its mods folder, then on the PATH."""
    import shutil
    d = creator_dir()
    for p in [os.environ.get('HEARTH_CREATOR')] + ([os.path.join(d, n) for n in ('creator', 'hearth-creator')] if d else []) + [shutil.which('hearth-creator')]:
        if p and os.path.isfile(p) and os.access(p, os.X_OK):
            return p
    return ''


def physics_off(body):
    """A body spec with its chest and hips held still (Physics off)."""
    parts = [x for x in (body or '').split(',') if x and not x.startswith(('bust_soft=', 'butt_soft='))]
    return ','.join(parts + ['bust_soft=0.000', 'butt_soft=0.000'])


def send_character(d, hero=False, physics=True):
    """The character into the creator's own folder (characters/<Name>.json, the creator's Character), to keep
    editing there or play as; returns that file."""
    g = read_json(os.path.join(d, 'gen.json'), {})
    rec = g.get('recipe') or {}
    cd = creator_dir()
    if not cd:
        raise Fail("the character creator wasn't found")
    folder = os.path.join(cd, 'characters')
    os.makedirs(folder, exist_ok=True)
    name = re.sub(r'[^A-Za-z0-9 _-]+', '', rec.get('name') or g.get('name') or 'Character').strip() or 'Character'
    ch = {'name': name, 'base': creator_base(), 'body': rec.get('body', '') if physics else physics_off(rec.get('body', '')), 'face': rec.get('face', ''), 'hair': rec.get('hair', ''),
          'colors': rec.get('colors', ''), 'outfit': rec.get('outfit', ''), 'makeup': rec.get('makeup', ''), 'extras': rec.get('extras', ''), 'hidden': []}
    if not ch['outfit']:
        raise Fail('a character is always clothed: pick an outfit')
    p = os.path.join(folder, name + '.json')
    write_json(p, ch)
    if hero:
        write_json(os.path.join(cd, 'hero.json'), {'character': p, 'at': int(time.time())})
    return p


def picture(d, size='600x900'):
    """picture.png (the whole character) and face.png, drawn by the creator itself (its --shot, without its panels).
    Returns the pictures made; none when the creator isn't there (the app says so, with where to find it)."""
    import subprocess
    import tempfile
    prog, base = creator_program(), creator_base()
    g = read_json(os.path.join(d, 'gen.json'), {})
    spec = g.get('spec')
    if g.get('kind') == 'clothing':
        st = g.get('settings') or {}
        on = read_json(os.path.join(st['on'], 'gen.json'), {}).get('recipe') if st.get('on') else None
        spec = outfit_spec(st, on)
    if not (prog and base and spec):
        return []
    # Made inside the character's own folder: /tmp is another drive (tmpfs), and os.replace can't move across drives
    # (Error 18, every character since Dec 20 had only gen.json).
    out = tempfile.mkdtemp(prefix='.forge-shot-', dir=d)
    try:
        env = dict(os.environ, CREATOR_SHOT_SIZE=size)
        r = subprocess.run([prog, base, '--shot', out, spec + '+portrait', spec + '+portrait+close'], cwd=creator_dir(), env=env, capture_output=True, timeout=600)
        shots = sorted(f for f in os.listdir(out) if f.endswith('.png'))
        made = []
        for f, name in zip(shots, ('picture.png', 'face.png')):
            os.replace(os.path.join(out, f), os.path.join(d, name))
            made.append(name)
        if g.get('kind') in ('clothing', 'characters'):
            maps(d)
        if not made and r.returncode != 0:
            raise Fail('the character creator stopped: ' + (r.stderr or b'').decode(errors='replace').strip()[-200:])
        return made
    finally:
        import shutil
        shutil.rmtree(out, ignore_errors=True)


SKIN_WORDS = ('body', 'skin', 'face', 'hair', 'eye', 'brow', 'lash', 'mouth', 'teeth', 'tongue')


def glb_parts(path):
    """A .glb/.vrm file's JSON and its binary chunk."""
    with open(path, 'rb') as f:
        b = f.read()
    if b[:4] != b'glTF':
        raise Fail('not a glTF file')
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    rest = 20 + n
    bin_ = b[rest + 8:rest + 8 + struct.unpack_from('<I', b, rest)[0]] if rest + 8 <= len(b) else b''
    return j, bin_


def maps(d):
    """The outfit's own material maps (colour, roughness, normal) taken out of its pieces' files into
    map-colour/-rough/-normal, and what each is, in gen.json 'maps'. A map a piece doesn't have is said so (an
    anime outfit is often colour alone), never made up."""
    g = read_json(os.path.join(d, 'gen.json'), {})
    st = g.get('settings') or {}
    pieces = st.get('pieces') or {}
    if g.get('kind') == 'characters':
        # a character's outfit: its pieces' files from the creator recipe (file:A|top=file:B|…)
        outfit = (g.get('recipe') or {}).get('outfit') or ''
        pieces = {('Top' if i == 0 else part.split('=', 1)[0].capitalize()): part.split('file:', 1)[1] for i, part in enumerate(outfit.split('|')) if 'file:' in part}
    found, where = {}, ''
    for piece, f in pieces.items():
        if not f or not os.path.isfile(f) or len(found) == 3:
            continue
        try:
            j, bin_ = glb_parts(f)
        except (OSError, ValueError, Fail, struct.error):
            continue
        for m in j.get('materials', []):
            name = (m.get('name') or '').lower()
            if any(w in name for w in SKIN_WORDS) or (f.endswith('.worn.vrm') and not name.startswith('forge_')):
                continue
            pbr = m.get('pbrMetallicRoughness') or {}
            for key, ref in (('colour', pbr.get('baseColorTexture')), ('rough', pbr.get('metallicRoughnessTexture')), ('normal', m.get('normalTexture'))):
                if key in found or not ref:
                    continue
                try:
                    img = j['images'][j['textures'][ref['index']]['source']]
                    bv = j['bufferViews'][img['bufferView']]
                except (KeyError, IndexError, TypeError):
                    continue
                data = bin_[bv.get('byteOffset', 0):bv.get('byteOffset', 0) + bv['byteLength']]
                if data[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack_from('>I', data, 16)[0] <= 16:
                    continue  # a tiny placeholder (VRoid's flat 8×8 normal), not a real map
                ext = 'jpg' if img.get('mimeType') == 'image/jpeg' else 'png'
                out = os.path.join(d, 'map-%s.%s' % (key, ext))
                with open(out, 'wb') as fh:
                    fh.write(data)
                found[key] = {'file': out, 'from': '%s · %s' % (piece, m.get('name') or 'material')}
                where = where or piece
    g['maps'] = {k: found.get(k) or {'file': '', 'from': {'colour': 'No colour map: plain colours', 'rough': 'No roughness map: one shine all over', 'normal': 'No normal map: smooth cloth'}[k]}
                 for k in ('colour', 'rough', 'normal')}
    write_json(os.path.join(d, 'gen.json'), g)
    return g['maps']


TURN_FRAMES = 24
LOOKS = ('real', 'clay', 'wire')
LIGHT_NAMES = ('workshop', 'daylight', 'studio', 'candle', 'stage')


def drawn_spec(d):
    """The creator's spec for a drawn character or outfit (an outfit on whom it's shown on)."""
    g = read_json(os.path.join(d, 'gen.json'), {})
    if g.get('kind') == 'clothing':
        st = g.get('settings') or {}
        on = read_json(os.path.join(st['on'], 'gen.json'), {}).get('recipe') if st.get('on') else None
        return outfit_spec(st, on)
    return g.get('spec')


def turn(d, look='real', light='stage', still=False, size='480x720'):
    """A full turn of a drawn character or outfit by the creator (its --turn): TURN_FRAMES pictures in
    turn/<look>-<light>[-still]/, turning all the while so hair, clothes and body swing (still: Physics off, held).
    Returns the folder; kept, so it's drawn once."""
    import subprocess
    look = look if look in LOOKS else 'real'
    light = light if light in LIGHT_NAMES else 'stage'
    out = os.path.join(d, 'turn', '%s-%s%s' % (look, light, '-still' if still else ''))
    if os.path.isfile(os.path.join(out, 'turn-%02d.png' % (TURN_FRAMES - 1))):
        return out
    prog, base, spec = creator_program(), creator_base(), drawn_spec(d)
    if not (prog and base and spec):
        raise Fail("the character creator wasn't found, so it can't be turned")
    extra = {'clay': '+clay', 'wire': '+wire'}.get(look, '') + '+light:' + light + ('+still' if still else '')
    env = dict(os.environ, CREATOR_SHOT_SIZE=size)
    r = subprocess.run([prog, base, '--turn', out, str(TURN_FRAMES), spec + extra], cwd=creator_dir(), env=env, capture_output=True, timeout=900)
    if not os.path.isfile(os.path.join(out, 'turn-%02d.png' % (TURN_FRAMES - 1))):
        raise Fail('the character creator stopped: ' + (r.stderr or b'').decode(errors='replace').strip()[-200:])
    return out


def outfit_spec(c, base_rec=None):
    """The creator's spec for an outfit on a character: each piece from its outfit (outfit:file:A|top=file:B|…), its
    pattern and colours as the creator's extras and cloth colours."""
    pieces = c.get('pieces') or {}
    # a garment the AI made (.worn.vrm) is only ever its own piece; the outfit around it comes from a pack outfit
    first = next((v for v in pieces.values() if v and not v.endswith('.worn.vrm')), '') or next((v for v in pieces.values() if v), '')
    parts = ['file:' + first] + ['%s=file:%s' % ('feet' if k == 'Feet' else k.lower(), v) for k, v in pieces.items() if v and v != first]
    rec = base_rec or {}
    spec = ['reset']
    if rec.get('hair'):
        spec.append('hair:' + rec['hair'])
    spec.append('outfit:' + '|'.join(parts))
    cols = c.get('colours') or []
    cloth = ','.join('%s=%s' % (slot, x) for slot, x in zip(('top', 'bottom', 'shoes'), cols[:3]))
    spec.append('colors:' + ','.join(x for x in (rec.get('colors', ''), cloth) if x))
    if rec.get('body'):
        spec.append('body:' + rec['body'])
    ex = []
    if c.get('pattern') == 'Stripes':
        ex.append('stripes')
    if (c.get('pieces') or {}).get('Legs') and 'fishnet' in str(c.get('words', '')).lower():
        ex.append('fishnets')
    spec.append('extras:' + ','.join(ex))
    spec.append('noui')
    return '+'.join(spec)


def adopt(kind, s, made):
    """A model the AI made (Make: on the Nvidia PC or Tripo3D) brought into the generator's own folder: its files,
    its name, card and game numbers from the generator's settings (a weapon's weight from the parts' shape of the
    same settings; a monster's numbers from its kind, rank and parts)."""
    import shutil
    root = kind_dir(kind)
    os.makedirs(root, exist_ok=True)
    ask = read_json(os.path.join(made, 'ask.json'), {})
    st = read_json(os.path.join(made, 'stats.json'), {})
    s = dict(s)
    s.setdefault('seed', int(time.time()))
    r = random.Random(s['seed'])
    if kind in ('weapons', 'items'):
        for k, v in dict(weapon_defaults(), **SLIDERS).items():
            s.setdefault(k, v)
        m, hand = build_weapon(s)
        nums = weapon_numbers(s, m)
        name = (ask.get('title') or '').strip() or item_name(s['kind'], s.get('element', 'None'), r)
    elif kind == 'monsters':
        for k, v in monster_defaults().items():
            s.setdefault(k, v)
        # an AI monster keeps the name it was asked with (its words are its prompt, not its name)
        name = ((s.get('name') or '') if ask.get('pipeline') == 'monster' else '').strip() or (ask.get('title') or '').strip() or \
            '%s %s' % (r.choice(NAME_FIRST[RANKS[int(s.get('rank', 3))]]), KINDS.get(s['kind'], KINDS['Wolf'])[6])
        s['name'] = name
        nums = monster_numbers(s, None)
        hand = None
    elif kind == 'characters':
        return adopt_piece(s, made)
    elif kind == 'clothing' and s.get('into') and os.path.isfile(os.path.join(s['into'], 'gen.json')):
        return adopt_into(s, made)
    else:
        name = (ask.get('title') or '').strip() or 'Outfit'
        nums, hand = {}, None
    name = name[:1].upper() + name[1:]
    d = new_dir(root, name)
    for f in ('model.glb', 'preview.json', 'rig.json', 'preview-rig.json', 'rigged.glb', 'animated.glb', 'moves.json', 'moves-ask.json', 'rig-raw.json', 'photo.png'):
        if os.path.isfile(os.path.join(made, f)):
            shutil.copyfile(os.path.join(made, f), os.path.join(d, f))
    faces = st.get('faces') or 0
    moves = [m['name'] for m in read_json(os.path.join(d, 'moves.json'), {}).get('moves', []) if m.get('state') == 'made']
    done = read_json(os.path.join(made, 'done.json'), {})
    maker = done.get('model') or {'hunyuan3d-2': 'Hunyuan3D 2.0', 'hunyuan3d-2.1': 'Hunyuan3D 2.1', 'trellis-2': 'TRELLIS.2', 'tripo3d': 'Tripo3D'}.get(ask.get('model') or '', ask.get('model') or 'Hunyuan3D')
    card = {'name': name, 'line1': ask.get('words', '')[:80], 'line2': '%s faces · made from your words' % spaced(faces), 'line3': 'Made by %s' % maker}
    if kind == 'monsters':
        plan = s.get('plan') or KINDS.get(s['kind'], KINDS['Wolf'])[0]
        card['line1'] = 'Rank %s · %s · %s ft %s' % (RANKS[int(s.get('rank', 3))], plan, size_ft(s), 'tall' if plan in ('2 legs', 'Flying') else 'across')
        card['line2'] = '%s faces · real textures (PBR) · %s' % (spaced(faces), 'rigged with its moves' if moves else 'Rig it on the Nvidia PC')
        if ask.get('pipeline') == 'monster':
            card['line3'] = 'Made by AI: %s · rigged by %s' % (maker, done.get('rigger') or {'puppeteer': 'Puppeteer'}.get(ask.get('rigger'), 'UniRig'))
    g = {'kind': kind, 'settings': s, 'name': name, 'card': card, 'numbers': nums, 'faces': faces, 'made': 'ai', 'from': os.path.basename(made),
         'movesMade': moves, 'at': int(time.time())}
    if kind == 'monsters':
        g['moves'] = monster_moves(s.get('plan') or KINDS.get(s['kind'], KINDS['Wolf'])[0])
        t = done.get('timing') or {}
        if ask.get('pipeline') == 'monster' and t:
            g['steps'] = {k: t[k] for k in ('picture', 'shape', 'textures', 'rig', 'moves') if isinstance(t.get(k), (int, float))}
            g['secs'] = done.get('secs')
    if hand:
        g['hand'] = list(hand)
    if kind in ('weapons', 'items'):
        g['description'] = describe_item(s, name, nums)
    if kind == 'clothing':
        # the garment fitted on the creator's base as its piece; the rest of the outfit from the packs
        piece = s.get('aiPiece') or 'Top'
        worn = wear_garment(os.path.join(d, 'model.glb'), piece, os.path.join(d, 'garment.worn.vrm'))
        st = build_clothing(dict(clothing_defaults(), **s), random.Random(s['seed']))
        st['pieces'] = dict(st.get('pieces') or {}, **{piece: worn})
        st['name'] = name
        g['settings'] = st
        g['card'] = {'name': name, 'line1': '%s made by AI · the rest from your packs · worn whole' % piece, 'line2': 'Fitted to our body: follows the height, bust and hips sliders',
                     'line3': 'Made by %s' % maker}
    write_json(os.path.join(d, 'gen.json'), g)
    if ask.get('pipeline') == 'monster':
        # brought in once: the app looks for this beside what was made before bringing it in again
        write_json(os.path.join(made, 'adopted.json'), {'into': d, 'at': int(time.time())})
    return d


def adopt_into(s, made):
    """Another AI-made piece of an outfit being made (the words named several): fitted and worn in that outfit."""
    import shutil
    d = s['into']
    g = read_json(os.path.join(d, 'gen.json'), {})
    piece = s.get('aiPiece') or 'Top'
    glb = os.path.join(d, 'model-%s.glb' % piece.lower())
    shutil.copyfile(os.path.join(made, 'model.glb'), glb)
    worn = wear_garment(glb, piece, os.path.join(d, 'garment-%s.worn.vrm' % piece.lower()))
    st = g.get('settings') or {}
    st['pieces'] = dict(st.get('pieces') or {}, **{piece: worn})
    g['settings'] = st
    ai = [p for p, f in st['pieces'].items() if f and f.endswith('.worn.vrm')]
    g['card']['line1'] = '%s made by AI · the rest from your packs · worn whole' % ' and '.join(ai)
    write_json(os.path.join(d, 'gen.json'), g)
    for f in ('picture.png', 'face.png'):
        try:
            os.remove(os.path.join(d, f))
        except OSError:
            pass
    shutil.rmtree(os.path.join(d, 'turn'), ignore_errors=True)
    return d


def wear_garment(glb, piece, out):
    """A garment the AI made fitted on the creator's base as a piece of her outfit (the creator's --wear)."""
    import subprocess
    prog, base = creator_program(), creator_base()
    if not (prog and base):
        raise Fail("the character creator wasn't found, so it can't be fitted")
    r = subprocess.run([prog, base, '--wear', out, glb, piece.lower()], cwd=creator_dir(), capture_output=True, timeout=600)
    if r.returncode != 0 or not os.path.isfile(out):
        raise Fail('it could not be fitted on her: ' + (r.stderr or b'').decode(errors='replace').strip()[-200:])
    return out


def adopt_piece(s, made):
    """A character's piece the parts didn't have (its words: a crown, a cape, a sword), made by the AI, put on the
    character it was made for: worn as its piece, or held in her hand; its picture drawn again."""
    import shutil
    target = s.get('for') or ''
    g = read_json(os.path.join(target, 'gen.json'), {})
    if not g:
        raise Fail('the character it was made for is gone')
    ex = (g.get('settings') or {}).get('extraPiece') or s.get('extraPiece') or {}
    glb = os.path.join(target, 'piece.glb')
    shutil.copyfile(os.path.join(made, 'model.glb'), glb)
    rec = g.get('recipe') or {}
    if ex.get('as') == 'hold':
        rec['hold'] = 'file:%s@0,0,0' % glb
        g['spec'] = creator_spec(rec) + '+hold:' + rec['hold']
    else:
        piece = ex.get('as') or 'Head'
        worn = wear_garment(glb, piece, os.path.join(target, 'piece.worn.vrm'))
        rec['outfit'] = (rec.get('outfit') or '') + '|%s=file:%s' % ('feet' if piece == 'Feet' else piece.lower(), worn)
        g['spec'] = creator_spec(rec)
    g['recipe'] = rec
    g['card']['line3'] = '%s made by AI and %s' % ((ex.get('what') or 'a piece').capitalize(), 'held' if ex.get('as') == 'hold' else 'worn')
    write_json(os.path.join(target, 'gen.json'), g)
    for f in ('picture.png', 'face.png'):
        try:
            os.remove(os.path.join(target, f))
        except OSError:
            pass
    picture(target)
    return target


def set_field(d, key, value):
    """A character's class or voice picked from its menu (Name and story)."""
    g = read_json(os.path.join(d, 'gen.json'), {})
    if not g or key not in ('class', 'voice'):
        raise Fail('only a class or a voice can be picked here')
    choices = CLASSES if key == 'class' else VOICES
    if value not in choices:
        raise Fail('%s is not a %s' % (value, key))
    g.setdefault('settings', {})[key] = value
    write_json(os.path.join(d, 'gen.json'), g)
    return d


def held_picture(item, char):
    """The weapon or item in the character's right hand, drawn by the creator: held-<character>.png beside the item."""
    import subprocess
    import tempfile
    import shutil
    gi = read_json(os.path.join(item, 'gen.json'), {})
    gc = read_json(os.path.join(char, 'gen.json'), {})
    prog, base = creator_program(), creator_base()
    model = os.path.join(item, 'model.glb')
    if not (prog and base and gc.get('spec') and os.path.isfile(model)):
        return item
    grip = ','.join('%.4f' % x for x in (gi.get('hand') or [0, 0, 0]))
    spec = gc['spec'] + '+hold:file:%s@%s+portrait' % (model, grip)
    out = tempfile.mkdtemp(prefix='forge-held-')
    try:
        subprocess.run([prog, base, '--shot', out, spec], cwd=creator_dir(), env=dict(os.environ, CREATOR_SHOT_SIZE='600x900'), capture_output=True, timeout=600)
        shots = sorted(f for f in os.listdir(out) if f.endswith('.png'))
        if shots:
            shutil.move(os.path.join(out, shots[0]), os.path.join(item, 'held-%s.png' % os.path.basename(char)))
    finally:
        shutil.rmtree(out, ignore_errors=True)
    return item


def fitcheck(d, chars):
    """Try it on everyone: the outfit on each character (the newest four when none are given), each checked by the
    creator for cloth inside the body; written into gen.json as its fit check."""
    import subprocess
    g = read_json(os.path.join(d, 'gen.json'), {})
    prog, base = creator_program(), creator_base()
    if not (prog and base):
        raise Fail("the character creator wasn't found")
    if not chars:
        root = kind_dir('characters')
        found = [os.path.join(root, x) for x in os.listdir(root)] if os.path.isdir(root) else []
        found = [x for x in found if os.path.isfile(os.path.join(x, 'gen.json'))]
        chars = sorted(found, key=lambda x: -os.path.getmtime(os.path.join(x, 'gen.json')))[:4]
    who = []
    for c in chars:
        gc = read_json(os.path.join(c, 'gen.json'), {})
        spec = outfit_spec(g.get('settings') or {}, gc.get('recipe'))
        r = subprocess.run([prog, base, '--fit', spec], cwd=creator_dir(), capture_output=True, text=True, timeout=600)
        try:
            v = json.loads(r.stdout.strip().splitlines()[-1])
        except (ValueError, IndexError):
            who.append({'name': gc.get('name', '?'), 'ok': False, 'worst': 'it could not be checked'})
            continue
        share = v['inside'] / max(1, v['cloth'])
        worst = v['where'][0][0] if v.get('where') else ''
        who.append({'name': gc.get('name', '?'), 'ok': share < 0.05, 'worst': worst, 'share': round(share, 3)})
    bad = [w for w in who if not w['ok']]
    note = 'Nothing clips: the cloth stays outside the body on everyone' if not bad else '; '.join('%s: clips at the %s' % (w['name'], w['worst']) for w in bad)
    g['fit'] = {'who': who, 'note': note, 'at': int(time.time())}
    write_json(os.path.join(d, 'gen.json'), g)
    return d


def reroll(d, what):
    """A new name, story, skill or description for the one in d (the rest kept)."""
    g = read_json(os.path.join(d, 'gen.json'), {})
    if not g:
        raise Fail('nothing there')
    r = random.Random(int(time.time() * 1000))
    st = g.setdefault('settings', {})
    if what == 'name':
        if g.get('kind') == 'characters':
            st['name'] = r.choice([n for n in FIRST_NAMES if n != st.get('name')])
            st['story'] = story(st, r)
            g['recipe'] = creator_recipe(st)
            g['name'] = st['name']
            g['card']['name'] = '%s · %s' % (st['name'], (st.get('kind_rolled') or st.get('kind', '')).lower())
        else:
            g['name'] = item_name(st.get('kind', 'Sword'), st.get('element', 'None'), r)
            g['card']['name'] = g['name']
    elif what == 'story':
        st['story'] = story(st, r)
    elif what == 'skill':
        g.setdefault('numbers', {})['skill'] = r.choice(SKILLS.get(st.get('element', 'None'), SKILLS['None']))
    elif what == 'description':
        bits = ['found in a sealed vault', 'carried by a fallen knight', 'traded once for a kingdom', 'said to hum before a storm', 'older than the labyrinth itself']
        g['description'] = '%s: %s %s, %s.' % (g.get('name', ''), 'a', RARITIES[int(st.get('rarity', 0))].lower() + ' ' + st.get('kind', 'blade').lower(), r.choice(bits))
    else:
        raise Fail('nothing to roll again: ' + what)
    write_json(os.path.join(d, 'gen.json'), g)
    return d


def send_outfit(d, pack=False):
    """The outfit into the creator's own Outfit list: a recipe (<name>.json: its creator spec) and its picture, in a
    mods pack of its own (forge, or my-clothing: a pack others can use, with its mod.json)."""
    g = read_json(os.path.join(d, 'gen.json'), {})
    cd = creator_dir()
    if not cd:
        raise Fail("the character creator wasn't found")
    st = g.get('settings') or {}
    pieces = st.get('pieces') or {}
    first = next((v for v in pieces.values() if v and not v.endswith('.worn.vrm')), '') or next((v for v in pieces.values() if v), '')
    if not first:
        raise Fail('an outfit is worn whole: it needs its pieces')
    name = re.sub(r'[^A-Za-z0-9 _-]+', '', g.get('name') or 'Outfit').strip() or 'Outfit'
    packname = 'my-clothing' if pack else 'forge'
    folder = os.path.join(cd, 'mods', packname, 'creator', 'outfits')
    os.makedirs(folder, exist_ok=True)
    outfit = '|'.join(['file:' + first] + ['%s=file:%s' % ('feet' if k == 'Feet' else k.lower(), v) for k, v in pieces.items() if v and v != first])
    cols = st.get('colours') or []
    write_json(os.path.join(folder, name + '.json'), {'name': name, 'outfit': outfit, 'colors': ','.join('%s=%s' % (k, v) for k, v in zip(('top', 'bottom', 'shoes'), cols)),
                                                       'extras': 'stripes' if st.get('pattern') == 'Stripes' else '', 'style': st.get('style', ''), 'material': st.get('material', '')})
    if os.path.isfile(os.path.join(d, 'picture.png')):
        import shutil
        shutil.copyfile(os.path.join(d, 'picture.png'), os.path.join(folder, name + '.png'))
    if pack:
        write_json(os.path.join(cd, 'mods', packname, 'mod.json'), {'name': 'My clothing', 'by': 'Made in Hearth Forge', 'kind': 'creator-pack',
                                                                     'about': 'Outfits made in Hearth Forge from the packs they name; share this folder with the packs it uses.'})
    return os.path.join(folder, name + '.json')


def export_vrm(d, out=None):
    """The character (or an outfit on the base) as a .vrm, written by the creator itself (its --export)."""
    import subprocess
    g = read_json(os.path.join(d, 'gen.json'), {})
    prog, base = creator_program(), creator_base()
    if not (prog and base):
        raise Fail("the character creator wasn't found")
    spec = g.get('spec') or outfit_spec(g.get('settings') or {})
    name = re.sub(r'[^A-Za-z0-9_-]+', '-', g.get('name') or 'character').strip('-') or 'character'
    out = out or os.path.join(HOME, 'Downloads', name + '.vrm')
    os.makedirs(os.path.dirname(out), exist_ok=True)
    r = subprocess.run([prog, base, '--export', out, spec], cwd=creator_dir(), capture_output=True, timeout=600)
    if r.returncode != 0 or not os.path.isfile(out):
        raise Fail('the character creator couldn\'t write it: ' + (r.stderr or b'').decode(errors='replace').strip()[-200:])
    return out


def creator_spec(rec):
    """The creator's --shot spec for a recipe (its keys joined with +)."""
    parts = ['reset']
    for k in ('hair', 'outfit'):
        if rec.get(k):
            parts.append('%s:%s' % (k, rec[k]))
    parts += ['colors:' + rec['colors'], 'body:' + rec['body'], 'extras:' + rec.get('extras', '')]
    if rec.get('face'):
        parts.append('face:' + rec['face'])
    parts.append('noui')
    return '+'.join(parts)


def clothing_defaults():
    return {'pieces': {p: '' for p in PIECES}, 'style': 'Goth', 'material': 'Satin', 'pattern': 'Stripes', 'colours': ['#111111', '#e8e4f0', '#6b1e2e'],
            'frills': 0.7, 'skirt': 0.3, 'wear': 0.1}


OUTFIT_NAMES = {'Goth': ['Nocturne dress', 'Raven lace', 'Grave rose', 'Black cathedral'], 'Fantasy': ['Wayfarer coat', 'Moonlit robe', 'Ranger leathers'],
                'Armour': ['Knight plate', 'Valkyrie mail', 'Iron vow'], 'School': ['School uniform', 'Varsity skirt', 'Academy blazer'],
                'Casual': ['Street hoodie', 'Techwear', 'Summer day'], 'Kimono': ['Shrine kimono', 'Summer yukata', 'Festival haori']}


def build_clothing(s, r):
    """An outfit recipe: each piece from an outfit in the packs (unlocked ones rolled), its style, cloth, pattern and
    colours. An outfit is always made and worn whole: every piece is filled."""
    locks = set(s.get('locks') or [])
    outfits = packs('outfits')
    out = dict(s)
    pieces = dict(s.get('pieces') or {})
    for p in PIECES:
        if p not in locks or not pieces.get(p):
            pieces[p] = r.choice(outfits)[2] if outfits else ''
    out['pieces'] = pieces
    for k, opts in (('style', OUTFIT_STYLES), ('material', CLOTH), ('pattern', PATTERNS)):
        if k not in locks:
            out[k] = r.choice(opts)
    if 'colours' not in locks:
        cols = ['#111111', '#e8e4f0', '#6b1e2e', '#1e2a4a', '#f0e8d0', '#b02a30', '#2a1a3a', '#6a4a2a', '#3a5a3a', '#c8a050', '#d870a0']
        out['colours'] = [r.choice(cols) for _ in range(3)]
    for k in ('frills', 'skirt', 'wear'):
        if k not in locks:
            out[k] = round(r.random(), 2)
    out['name'] = r.choice(OUTFIT_NAMES.get(out['style'], ['Outfit']))
    return out


# ---------------------------------------------------------------- words (what Type it sets before the AI makes it)

PIECE_WORDS = (('Feet', ('boots', 'boot', 'shoes', 'shoe', 'heels', 'sandals', 'greaves')), ('Legs', ('stockings', 'thigh', 'tights', 'socks', 'leggings')),
               ('Bottom', ('skirt', 'pants', 'trousers', 'shorts', 'kilt')), ('Neck', ('choker', 'necklace', 'scarf', 'collar', 'amulet')),
               ('Head', ('crown', 'hat', 'helmet', 'hood', 'tiara', 'headband', 'mask', 'glasses', 'circlet', 'horns')),
               ('Top', ('dress', 'corset', 'shirt', 'blouse', 'jacket', 'coat', 'robe', 'armour', 'armor', 'cape', 'cloak', 'top', 'kimono', 'tunic')))
HELD_WORDS = ('sword', 'staff', 'spear', 'axe', 'bow', 'dagger', 'wand', 'shield', 'hammer', 'scythe', 'katana', 'lantern', 'book', 'orb')


def piece_from_words(text):
    """Which piece of an outfit the words make (a skirt: Bottom), or '' when none says."""
    ws = set(words_of(text))
    for piece, keys in PIECE_WORDS:
        if ws & set(keys):
            return piece
    return ''


def pieces_from_words(text):
    """Every piece of an outfit the words name, in the outfit's order, each with its word (a corset dress with lace
    boots: Top 'dress', Feet 'boots')."""
    ws = words_of(text)
    out = []
    for piece in ('Top', 'Bottom', 'Legs', 'Feet', 'Neck', 'Head'):
        keys = dict(PIECE_WORDS)[piece]
        w = next((x for x in ws if x in keys), None)
        if w:
            out.append({'piece': piece, 'word': w})
    return out


def extra_piece(text):
    """What a character's words ask for that the parts don't have: (what, 'Head'/'Top'/… or 'hold'), or None."""
    w = words_of(text)
    for x in w:
        if x in HELD_WORDS:
            return (x, 'hold')
    for piece, keys in PIECE_WORDS:
        for x in w:
            if x in keys and x not in ('dress', 'top', 'shirt', 'blouse', 'horns'):
                return (x, piece)
    return None


def from_words(kind, text, base=None):
    """The sliders the words set (anything the words don't say is kept): used by Make before the AI makes the
    pieces the parts can't, and shown as the settings it used."""
    w = words_of(text)
    ws = set(w)
    if kind in ('weapons', 'items'):
        s = dict(base or weapon_defaults())
        for x in w:
            if x in WORDS_KIND:
                s['kind'] = WORDS_KIND[x]
            if x in WORDS_ELEMENT:
                s['element'] = WORDS_ELEMENT[x]
            if x in WORDS_RARITY:
                s['rarity'] = WORDS_RARITY[x]
            if x in WORDS_METAL:
                s['blade'] = WORDS_METAL[x]
        if ws & {'long', 'huge', 'giant', 'great'}:
            s['length'] = 0.9
        if ws & {'short', 'small', 'tiny'}:
            s['length'] = 0.15
        if ws & {'curved', 'bent'}:
            s['curve'] = 0.7
        if ws & {'wide', 'broad', 'heavy'}:
            s['width'] = 0.85
        if ws & {'thin', 'slim', 'narrow'}:
            s['width'] = 0.15
        if ws & {'runes', 'engraved', 'carved'}:
            s['engraving'] = 0.9
        if ws & {'gem', 'gems', 'jewel', 'jeweled', 'jewelled'}:
            s['gems'] = 0.9
        if ws & {'skull', 'screaming', 'cursed'} and 'element' not in s:
            s['element'] = 'Dark'
        return s
    if kind == 'monsters':
        s = dict(base or monster_defaults())
        for name in KINDS:
            key = name.split('(')[0].split()[-1].lower()
            if key in ws or key + 's' in ws or ('taratect' in ws and name.startswith('Spider')):
                s['kind'] = name
                s['plan'], s['skin'] = KINDS[name][0], KINDS[name][1]
                s['parts'] = list(KINDS[name][2])
        for n, plan in (('two', '2 legs'), ('four', '4 legs'), ('six', '6 legs'), ('eight', '8 legs'), ('ten', '10 legs')):
            if n in ws and ('legs' in ws or 'legged' in ws):
                s['plan'] = plan
        for skin, keys in (('Scales', {'scales', 'scaly'}), ('Fur', {'fur', 'furry'}), ('Chitin', {'chitin', 'shell'}), ('Bone', {'bone', 'bones', 'skeletal'}),
                           ('Stone', {'stone', 'rock'}), ('Slime', {'slime', 'slimy'})):
            if ws & keys:
                s['skin'] = skin
        parts = set(s.get('parts') or [])
        for part, keys in (('Horns', {'horn', 'horns', 'horned'}), ('Wings', {'wing', 'wings', 'winged'}), ('Tail', {'tail'}),
                           ('Extra eyes', {'eyes', 'eyed'}), ('Fangs', {'fang', 'fangs', 'teeth'}), ('Armour plates', {'armour', 'armor', 'plates', 'armored'}),
                           ('Spikes', {'spikes', 'spiked', 'spiky'}), ('Pincers', {'pincers', 'claws', 'mandibles'})):
            if ws & keys:
                parts.add(part)
        s['parts'] = sorted(parts)
        if ws & {'giant', 'huge', 'enormous', 'colossal'}:
            s['size'] = 0.8
        if ws & {'small', 'tiny', 'little'}:
            s['size'] = 0.12
        for k, rank in (('boss', 6), ('ancient', 6), ('elite', 5), ('weak', 1)):
            if k in ws:
                s['rank'] = rank
        for x in w:
            if x in WORDS_ELEMENT:
                s['element'] = WORDS_ELEMENT[x]
        return s
    if kind == 'characters':
        s = dict(base or character_defaults())
        for i, x in enumerate(w):
            nxt = w[i + 1] if i + 1 < len(w) else ''
            if x in HAIR_COLOURS and nxt in ('hair', 'haired'):
                s['hair_colours'] = [HAIR_COLOURS[x], HAIR_COLOURS[x]]
            if x in EYE_COLOURS and nxt in ('eyes', 'eyed', 'blue', 'eye') and not (i and w[i - 1] in EYE_COLOURS):
                s['eyes'] = EYE_COLOURS[x] if nxt != 'blue' else EYE_COLOURS.get('ice', '#7fd8ff')
        for k, keys in (('Elf', {'elf', 'elven'}), ('Beastkin', {'catgirl', 'beastkin', 'fox', 'wolf', 'cat', 'bunny'}), ('Demon', {'demon', 'succubus', 'devil'}),
                        ('Dragonkin', {'dragon', 'dragonkin'}), ('Human', {'human'})):
            if ws & keys:
                s['kind'] = k
        ex = set(s.get('extras') or [])
        for e, keys in (('ears', {'cat', 'catgirl', 'fox', 'ears', 'bunny'}), ('tail', {'tail'}), ('wings', {'wings', 'winged'}), ('horns', {'horns', 'horned'})):
            if ws & keys:
                ex.add(e)
        s['extras'] = sorted(ex)
        if ws & {'tall'}:
            s['height'] = 0.85
        if ws & {'short', 'petite'}:
            s['height'] = 0.2
        if ws & {'muscular', 'strong', 'athletic'}:
            s['build'] = 0.75
        if ws & {'slim', 'slender', 'thin'}:
            s['build'] = 0.2
        for c in CLASSES:
            if c.lower().split()[-1] in ws:
                s['class'] = c
        ex = extra_piece(text)
        s['extraPiece'] = {'what': ex[0], 'as': ex[1], 'words': text} if ex else None
        return s
    if kind == 'clothing':
        s = dict(base or clothing_defaults())
        for st in OUTFIT_STYLES:
            if st.lower() in ws or (st == 'Goth' and ws & {'gothic', 'lolita'}) or (st == 'Armour' and ws & {'armor', 'plate', 'knight'}):
                s['style'] = st
        for c in CLOTH:
            if c.lower() in ws:
                s['material'] = c
        for p in PATTERNS:
            if p.lower() in ws or (p == 'Stripes' and 'striped' in ws):
                s['pattern'] = p
        cols = [HAIR_COLOURS[x] for x in w if x in HAIR_COLOURS]
        if cols:
            s['colours'] = (cols + s.get('colours', [])[len(cols):])[:3]
        if ws & {'frilled', 'frills', 'frilly', 'ruffled'}:
            s['frills'] = 0.85
        if ws & {'long'} and ws & {'skirt', 'dress'}:
            s['skirt'] = 0.8
        if ws & {'short', 'mini'} and ws & {'skirt', 'dress'}:
            s['skirt'] = 0.2
        if ws & {'worn', 'old', 'torn', 'ragged'}:
            s['wear'] = 0.8
        s['aiPieces'] = pieces_from_words(text) or [{'piece': 'Top', 'word': ''}]
        s['aiPiece'] = s['aiPieces'][0]['piece']
        return s
    raise Fail('no such generator: %s' % kind)


# ---------------------------------------------------------------- making and keeping

def slug(s):
    return re.sub(r'[^a-z0-9]+', '-', s.lower()).strip('-')[:40] or 'made'


def new_dir(root, name):
    base = slug(name)
    d = os.path.join(root, base)
    n = 2
    while os.path.exists(d):
        d = os.path.join(root, '%s-%d' % (base, n))
        n += 1
    os.makedirs(d)
    return d


def write_json(p, v):
    tmp = p + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(v, f, indent=1)
    os.replace(tmp, p)


def read_json(p, default):
    try:
        with open(p, encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def kind_dir(kind):
    return os.path.join(os.environ.get('HEARTH_FORGE_DIR') or FORGE, kind)


def roll_settings(kind, s, r):
    """Unlocked sliders and choices rolled (how far: Variety for characters; anything for the others)."""
    locks = set(s.get('locks') or [])
    s = dict(s)
    if kind in ('weapons', 'items'):
        if 'kind' not in locks:
            s['kind'] = r.choice(WEAPONS if kind == 'weapons' else ITEMS)
        for k in SLIDERS:
            if k not in locks:
                s[k] = round(r.random(), 2)
        if 'blade' not in locks:
            s['blade'] = r.choice(list(METALS))
        if 'guard_mat' not in locks:
            s['guard_mat'] = r.choice(list(GUARDS))
        if 'grip_mat' not in locks:
            s['grip_mat'] = r.choice(list(GRIPS))
        if 'rarity' not in locks:
            s['rarity'] = r.choice([0, 0, 1, 1, 2, 2, 3, 4])
        if 'element' not in locks:
            s['element'] = r.choice(list(ELEMENTS))
    elif kind == 'monsters':
        if 'kind' not in locks:
            s['kind'] = r.choice(list(KINDS))
            if 'plan' not in locks:
                s['plan'] = KINDS[s['kind']][0]
            if 'skin' not in locks:
                s['skin'] = KINDS[s['kind']][1]
            if 'parts' not in locks:
                extra = {'2 legs': ('Horns', 'Spikes', 'Armour plates'), 'Snake': ('Horns', 'Spikes'), 'Slime': ()}.get(KINDS[s['kind']][0], PARTS)
                s['parts'] = sorted(set(KINDS[s['kind']][2]) | {p for p in extra if r.random() < 0.12})
        if 'size' not in locks:
            ft = KINDS[s['kind']][5] * r.uniform(0.75, 1.35)
            s['size'] = round(((max(1.0, ft) - 1) / 59) ** (1 / 2.2), 3)
        if 'scary' not in locks:
            s['scary'] = round(r.random(), 2)
        if 'rank' not in locks:
            s['rank'] = r.randint(0, 6)
    s['seed'] = r.randint(1, 10 ** 9)
    return s


def make_one(kind, s, into=None, rig=True):
    """One made thing from its settings, kept in its folder; returns the folder."""
    t0 = time.time()
    root = into or kind_dir(kind)
    os.makedirs(root, exist_ok=True)
    s = dict(s)
    s.setdefault('seed', 1)
    if kind in ('weapons', 'items'):
        for k, v in dict(weapon_defaults(), **SLIDERS).items():
            s.setdefault(k, v)
        m, hand = build_weapon(s)
        nums = weapon_numbers(s, m)
        r = random.Random(s['seed'])
        name = s.get('name') or item_name(s['kind'], s.get('element', 'None'), r)
        d = new_dir(root, name)
        write_glb(os.path.join(d, 'model.glb'), m, name)
        write_json(os.path.join(d, 'preview.json'), preview(m))
        write_json(os.path.join(d, 'preview-plain.json'), preview_plain(m))
        lo, hi = m.bounds()
        card = {'name': name, 'line1': '%s · %s · %s' % (RARITIES[int(s.get('rarity', 0))], s.get('element', 'None').lower() if s.get('element') != 'None' else 'no element',
                                                        nums.get('hands', s['kind'].lower())),
                'line2': '%s · %s lb · %s faces' % (nums['length'], nums['weight'], spaced(m.faces())),
                'line3': ('Glow and %s while held' % {'Fire': 'embers', 'Ice': 'frost sparks', 'Lightning': 'sparks', 'Dark': 'shadow', 'Holy': 'light'}.get(s.get('element'), 'shine'))
                if ELEMENTS.get(s.get('element')) and int(s.get('rarity', 0)) >= 2 else 'No glow'}
        gen = {'kind': kind, 'settings': s, 'name': name, 'card': card, 'numbers': nums, 'hand': list(hand), 'description': describe_item(s, name, nums),
               'faces': m.faces(), 'points': m.points(), 'size': [round(hi[i] - lo[i], 4) for i in range(3)], 'secs': round(time.time() - t0, 2), 'at': int(time.time()),
               'made': 'parts'}
        write_json(os.path.join(d, 'gen.json'), gen)
        return d
    if kind == 'monsters':
        for k, v in monster_defaults().items():
            s.setdefault(k, v)
        r = random.Random(s['seed'])
        kname = KINDS.get(s['kind'], KINDS['Wolf'])[6]
        name = s.get('name') or '%s %s' % (r.choice(NAME_FIRST[RANKS[int(s.get('rank', 3))]]), kname)
        s['name'] = name
        m, sk = build_monster(s)
        nums = monster_numbers(s, m)
        d = new_dir(root, name)
        write_glb(os.path.join(d, 'model.glb'), m, name)
        write_json(os.path.join(d, 'preview.json'), preview(m))
        vj, vw = skin_of(m)
        write_json(os.path.join(d, 'rig-raw.json'), {'names': sk.names, 'parent': sk.parent, 'pos': [list(p) for p in sk.pos], 'vj': vj,
                                                     'vw': [[round(x, 4) for x in w] for w in vw], 'rigger': 'forge-gen', 'secs': 0, 'tried': [], 'at': int(time.time())})
        plan = s.get('plan') or KINDS[s['kind']][0]
        write_json(os.path.join(d, 'moves-ask.json'), {'moves': [{'name': n, 'kind': 'auto'} for n in monster_moves(plan)]})
        write_json(os.path.join(d, 'ask.json'), {'title': name, 'words': s.get('words', ''), 'at': int(time.time()), 'gen': 'monsters'})
        card = {'name': name, 'line1': 'Rank %s · %s · %s ft %s' % (RANKS[int(s.get('rank', 3))], plan.replace(' legs', ' legs'), size_ft(s),
                                                                    'across' if plan in ('4 legs', '6 legs', '8 legs', '10 legs', 'Snake') else 'tall'),
                'line2': 'Rigged by the generator · moves by Animate it', 'line3': '%s skin · %s faces' % (s.get('skin', 'Chitin'), spaced(m.faces()))}
        lo, hi = m.bounds()
        gen = {'kind': kind, 'settings': s, 'name': name, 'card': card, 'numbers': nums, 'faces': m.faces(), 'points': m.points(),
               'size': [round(hi[i] - lo[i], 4) for i in range(3)], 'moves': monster_moves(plan), 'secs': round(time.time() - t0, 2), 'at': int(time.time()), 'made': 'parts'}
        write_json(os.path.join(d, 'gen.json'), gen)
        if rig:
            rig_and_move(d)
        return d
    if kind == 'characters':
        r = random.Random(s['seed'])
        c = build_character(dict(character_defaults(), **s), r) if not s.get('_rolled') else s
        rec = creator_recipe(c)
        d = new_dir(root, c['name'])
        hair_label = part_label(os.path.splitext(os.path.basename(c.get('hair') or ''))[0]) if c.get('hair') else 'none'
        outfit_label = part_label(os.path.splitext(os.path.basename(c.get('outfit') or ''))[0]) if c.get('outfit') else 'none'
        ex = ', '.join(c.get('extras') or []) or 'no extras'
        card = {'name': '%s · %s' % (c['name'], c.get('kind_rolled', c.get('kind', '')).lower()), 'line1': 'Hair %s · outfit %s · %s' % (hair_label, outfit_label, ex),
                'line2': 'Rigged (VRoid bones) · face shapes · hair, skirt, tail and chest swing', 'line3': 'Rolled in %.1f s · nothing paid' % (time.time() - t0)}
        write_json(os.path.join(d, 'gen.json'), {'kind': kind, 'settings': c, 'name': c['name'], 'recipe': rec, 'spec': creator_spec(rec), 'card': card,
                                                 'height': height_text(c.get('height', 0.5)), 'made': 'parts', 'at': int(time.time())})
        return d
    if kind == 'clothing':
        r = random.Random(s['seed'])
        c = build_clothing(dict(clothing_defaults(), **s), r) if not s.get('_rolled') else s
        d = new_dir(root, c['name'])
        swing = [x for x, on in (('Skirt', c.get('skirt', 0.5) > 0.05), ('ribbons', c.get('frills', 0) > 0.3), ('lace', c.get('material') == 'Lace' or c.get('frills', 0) > 0.6)) if on]
        card = {'name': c['name'], 'line1': '6 pieces · worn whole', 'line2': 'Fitted to our body: follows the height, bust and hips sliders',
                'line3': (', '.join(swing[:-1]) + ' and ' + swing[-1] if len(swing) > 1 else (swing or ['Cloth'])[0]) + (' swing' if len(swing) > 1 else ' swings'),
                'line4': 'Real materials: %s · %s · %s' % (c['material'].lower(), c['pattern'].lower(), c['style'].lower())}
        write_json(os.path.join(d, 'gen.json'), {'kind': kind, 'settings': c, 'name': c['name'], 'card': card, 'made': 'parts', 'at': int(time.time())})
        return d
    raise Fail('no such generator: %s' % kind)


def spaced(n):
    return '{:,}'.format(int(n)).replace(',', ' ')


def rig_and_move(d):
    """The monster's rig and moves through forge_rig.py (rigged.glb, rig.json, preview-rig.json, animated.glb,
    moves.json), the same files Rig it and Animate it make."""
    import importlib.util
    spec = importlib.util.spec_from_file_location('forge_rig', os.path.join(HERE, 'forge_rig.py'))
    R = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(R)
    raw = read_json(os.path.join(d, 'rig-raw.json'), {})
    t0 = time.time()
    rig = R.Rig(raw['names'], raw['parent'], raw['pos'], raw['vj'], raw['vw'])
    R.write_json(os.path.join(d, 'rig-ask.json'), {'bones': 'usual', 'skin': 'natural', 'mirror': 'mirror', 'names': 'plain'})
    R.finish(d, rig, rigger='Hearth Forge generator', secs=0)
    t1 = time.time()
    out = R.animate(d)
    g = read_json(os.path.join(d, 'gen.json'), {})
    g['steps'] = {'shape': g.get('secs', 0), 'rig': round(t1 - t0, 2), 'moves': round(time.time() - t1, 2)}
    g['movesMade'] = [m['name'] for m in out['moves'] if m.get('state') == 'made']
    write_json(os.path.join(d, 'gen.json'), g)


def roll(kind, s, n=6, into=None, rig=True):
    """n new ones; the locked parts kept. Returns their folders."""
    r = random.Random(s.get('roll') or int(time.time() * 1000))
    out = []
    for _ in range(n):
        rs = roll_settings(kind, s, r)
        if kind == 'characters':
            rs = build_character(dict(character_defaults(), **rs), random.Random(rs['seed']))
            rs['_rolled'] = True
        elif kind == 'clothing':
            rs = build_clothing(dict(clothing_defaults(), **rs), random.Random(rs['seed']))
            rs['_rolled'] = True
        out.append(make_one(kind, rs, into, rig))
    return out


def kinds():
    return {'weapons': list(WEAPONS), 'items': list(ITEMS), 'metals': list(METALS), 'guards': list(GUARDS), 'grips': list(GRIPS), 'rarities': list(RARITIES),
            'elements': list(ELEMENTS), 'lengths': {k: list(v) for k, v in LENGTH.items()}, 'plans': list(PLANS), 'skins': list(SKINS), 'parts': list(PARTS),
            'ranks': list(RANKS), 'monsters': {k: {'plan': v[0], 'skin': v[1], 'parts': list(v[2]), 'feet': v[5]} for k, v in KINDS.items()},
            'characterKinds': list(CHAR_KINDS), 'classes': CLASSES, 'voices': VOICES, 'styles': list(OUTFIT_STYLES), 'cloth': list(CLOTH),
            'patterns': list(PATTERNS), 'pieces': list(PIECES), 'creator': creator_dir(),
            'baseName': (os.path.splitext(os.path.basename(creator_base()))[0].capitalize() if creator_base() else ''),
            'hair': [{'pack': p, 'name': n, 'label': part_label(n), 'path': f, 'picture': pic} for p, n, f, pic in packs('hair')],
            'outfits': [{'pack': p, 'name': n, 'label': part_label(n), 'path': f, 'picture': pic} for p, n, f, pic in packs('outfits')]}


def main(argv):
    if not argv:
        print(__doc__)
        return 0
    try:
        c = argv[0]
        opts = {}
        rest = []
        i = 1
        while i < len(argv):
            if argv[i].startswith('--') and i + 1 < len(argv):
                opts[argv[i][2:]] = argv[i + 1]
                i += 2
            else:
                rest.append(argv[i])
                i += 1
        if opts.get('creator'):
            os.environ['HEARTH_CREATOR_DIR'] = opts['creator']
        if c == 'kinds':
            print(json.dumps(kinds()))
        elif c == 'words':
            print(json.dumps(from_words(rest[0], ' '.join(rest[1:]))))
        elif c == 'roll':
            s = read_json(rest[1], {}) if len(rest) > 1 else {}
            print(json.dumps({'ok': True, 'made': roll(rest[0], s, int(opts.get('n', 6)), opts.get('into'), opts.get('rig', 'on') != 'off')}))
        elif c == 'make':
            s = read_json(rest[1], {})
            print(json.dumps({'ok': True, 'made': make_one(rest[0], s, opts.get('into'), opts.get('rig', 'on') != 'off')}))
        elif c == 'monster-asks':
            s = read_json(rest[0], {}) if rest else {}
            print(json.dumps({'ok': True, 'asks': monster_asks(s, int(opts.get('n', 6)), opts.get('model', MONSTER_MODELS[0]), opts.get('rigger', MONSTER_RIGGERS[0]),
                                                               opts.get('roll', 'on') != 'off')}))
        elif c == 'rig':
            rig_and_move(rest[0])
            print(json.dumps({'ok': True}))
        elif c == 'change':
            s = read_json(rest[1], {})
            s = from_words(rest[0], ' '.join(rest[2:]), s)
            for k in ('name', '_rolled', 'kind_rolled'):
                s.pop(k, None)
            print(json.dumps({'ok': True, 'made': make_one(rest[0], s, opts.get('into'))}))
        elif c == 'adopt':
            print(json.dumps({'ok': True, 'made': adopt(rest[0], read_json(rest[1], {}), rest[2])}))
        elif c == 'reroll':
            print(json.dumps({'ok': True, 'made': reroll(rest[0], rest[1])}))
        elif c == 'send-outfit':
            print(json.dumps({'ok': True, 'file': send_outfit(rest[0], opts.get('as') == 'pack')}))
        elif c == 'export-vrm':
            print(json.dumps({'ok': True, 'file': export_vrm(rest[0], opts.get('out'))}))
        elif c == 'turn':
            print(json.dumps({'ok': True, 'dir': turn(rest[0], opts.get('look', 'real'), opts.get('light', 'stage'), opts.get('physics', 'on') == 'off'), 'frames': TURN_FRAMES}))
        elif c == 'picture':
            print(json.dumps({'ok': True, 'made': picture(rest[0], opts.get('size', '600x900'))}))
        elif c == 'send-character':
            print(json.dumps({'ok': True, 'file': send_character(rest[0], opts.get('as') == 'hero', opts.get('physics', 'on') != 'off')}))
        elif c == 'set':
            print(json.dumps({'ok': True, 'made': set_field(rest[0], rest[1], ' '.join(rest[2:]))}))
        elif c == 'held':
            print(json.dumps({'ok': True, 'made': held_picture(rest[0], rest[1])}))
        elif c == 'fitcheck':
            print(json.dumps({'ok': True, 'made': fitcheck(rest[0], [x for x in opts.get('on', '').split('|') if x])}))
        else:
            print(__doc__)
            return 2
        return 0
    except (Fail, KeyError, IndexError, ValueError) as e:
        print(json.dumps({'ok': False, 'error': str(e) or e.__class__.__name__}))
        return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
