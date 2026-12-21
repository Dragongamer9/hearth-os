"""Hearth Forge's generators for the CI pictures (boards forge-generators/01-characters … 04-monsters): a made-up
character creator folder (part packs of empty .vrm files, a base character, and a stand-in `creator` that answers
--shot with real pictures the creator drew of characters and outfits: forge-gen-pictures/), then six of each kind
rolled into the Forge folder by the generator's own helper (helper/forge_gen.py): weapons, items and monsters made
from parts (the monsters rigged, with their moves), characters and outfits as creator recipes drawn by the stand-in.
The last one made of each kind is the one each board shows (a legendary ice sword; the crimson spider).

  forge-gen-fixture.py FORGEDIR CREATORDIR
  forge-gen-fixture.py busy PORT making|failed     a stand-in Nvidia PC for the Monsters pictures
"""
import json
import struct
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.realpath(__file__))
ROOT = os.path.realpath(os.path.join(HERE, '..', '..', '..'))
GEN = os.path.join(ROOT, 'hosts/hearth-ui/apps/forge/helper/forge_gen.py')
PICS = os.path.join(HERE, 'forge-gen-pictures')

CREATOR = r'''#!/usr/bin/env python3
# a stand-in for the anime game's character creator (CI only): --shot OUT SPEC… copies real pictures it drew
import hashlib, os, shutil, sys
pics = %r
a = sys.argv[1:]
all_ = sorted(f for f in os.listdir(pics) if f.endswith('.jpg') and '-face' not in f)
if '--turn' in a:
    # --turn OUT N SPEC: N frames of the one picture (CI has no graphics card for the creator's own turn)
    out, n, spec = a[a.index('--turn') + 1], int(a[a.index('--turn') + 2]), a[a.index('--turn') + 3]
    os.makedirs(out, exist_ok=True)
    k = int(hashlib.sha1(spec.split('+clay')[0].split('+wire')[0].split('+light:')[0].encode()).hexdigest(), 16) %% len(all_)
    for i in range(n):
        shutil.copyfile(os.path.join(pics, all_[k]), os.path.join(out, 'turn-%%02d.png' %% i))
    sys.exit(0)
if '--shot' not in a:
    sys.exit(2)
out = a[a.index('--shot') + 1]
specs = a[a.index('--shot') + 2:]
os.makedirs(out, exist_ok=True)
all_ = sorted(f for f in os.listdir(pics) if f.endswith('.jpg') and '-face' not in f)
key = specs[0].split('+portrait')[0] if specs else ''
k = int(hashlib.sha1(key.encode()).hexdigest(), 16) %% len(all_)
for i, spec in enumerate(specs):
    src = all_[k].replace('.jpg', '-face.jpg') if 'close' in spec else all_[k]
    shutil.copyfile(os.path.join(pics, src), os.path.join(out, '%%02d-shot.png' %% i))
'''


def run(args, env):
    r = subprocess.run([sys.executable, '-I', GEN] + args, env=env, capture_output=True, text=True, timeout=600)
    if r.returncode != 0:
        print('::error title=forge generators::%s: %s' % (' '.join(args[:2]), (r.stdout + r.stderr)[-600:]))
    return json.loads(r.stdout or '{}') if r.stdout.strip().startswith('{') else {}


def png(w, h, px):
    """A small PNG from a pixel function (x, y) -> (r, g, b)."""
    import zlib
    raw = b''.join(b'\0' + bytes(c for x in range(w) for c in px(x, y)) for y in range(h))
    def chunk(k, d):
        return struct.pack('>I', len(d)) + k + d + struct.pack('>I', zlib.crc32(k + d) & 0xffffffff)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')


def outfit_file(path):
    """A stand-in outfit .vrm holding one cloth material with real colour, roughness and normal maps (satin stripes,
    a lace dot pattern, a woven bump), so the materials panel shows what it takes out of an outfit."""
    imgs = [png(64, 64, lambda x, y: (17, 17, 17) if (x // 8) % 2 else (232, 228, 240)),
            png(64, 64, lambda x, y: (0, 40, 40) if (x % 10 - 5) ** 2 + (y % 10 - 5) ** 2 < 5 else (0, 90, 90)),
            png(64, 64, lambda x, y: (128 + int(40 * math.sin(x / 3.0)), 128 + int(30 * math.cos(y / 4.0)), 255))]
    bin_, views = b'', []
    for b in imgs:
        views.append({'buffer': 0, 'byteOffset': len(bin_), 'byteLength': len(b)})
        bin_ += b + b'\0' * (-len(b) % 4)
    j = {'asset': {'version': '2.0'}, 'buffers': [{'byteLength': len(bin_)}], 'bufferViews': views,
         'images': [{'bufferView': i, 'mimeType': 'image/png'} for i in range(3)], 'textures': [{'source': i} for i in range(3)],
         'materials': [{'name': 'Body_SKIN'}, {'name': 'Dress_CLOTH', 'pbrMetallicRoughness': {'baseColorTexture': {'index': 0}, 'metallicRoughnessTexture': {'index': 1}}, 'normalTexture': {'index': 2}}]}
    js = json.dumps(j).encode()
    js += b' ' * (-len(js) % 4)
    with open(path, 'wb') as f:
        f.write(b'glTF' + struct.pack('<II', 2, 12 + 8 + len(js) + 8 + len(bin_)) + struct.pack('<I', len(js)) + b'JSON' + js + struct.pack('<I', len(bin_)) + b'BIN\0' + bin_)


def scales_png(size=256):
    """A detail map of overlapping scales with fine grain (grey: each part's own colour shows through it), standing
    in for the PBR colour map Hunyuan3D 2.0's painter bakes (CI has no graphics card for it)."""
    import random
    rnd = random.Random(5)
    grain = [[rnd.random() for _ in range(size)] for _ in range(size)]

    def px(x, y):
        row = y // 12
        cx = (x + (6 if row % 2 else 0)) % 12 - 6
        cy = y % 12 - 2
        d = (cx * cx + cy * cy) ** 0.5
        edge = 0.55 if d > 5.2 else 1.0 - d / 16.0
        g = int(255 * max(0.35, min(1.0, edge * (0.88 + 0.12 * grain[y][x]))))
        return (g, g, g)
    return png(size, size, px)


def textured(src, out):
    """model.glb with UVs wrapped round it and the scales map on every part (multiplied by the part's own colour)."""
    data = open(src, 'rb').read()
    jl = struct.unpack('<I', data[12:16])[0]
    js = json.loads(data[20:20 + jl])
    bn = bytearray(data[20 + jl + 8:])
    acc, views = js['accessors'], js['bufferViews']
    allp = []
    for prim in js['meshes'][0]['primitives']:
        a = acc[prim['attributes']['POSITION']]
        v = views[a['bufferView']]
        o = v.get('byteOffset', 0) + a.get('byteOffset', 0)
        allp.append([struct.unpack_from('<3f', bn, o + 12 * i) for i in range(a['count'])])
    flat = [p for ps in allp for p in ps]
    lo = [min(p[i] for p in flat) for i in range(3)]
    hi = [max(p[i] for p in flat) for i in range(3)]
    c = [(lo[i] + hi[i]) / 2 for i in range(3)]
    tall = max(1e-6, hi[1] - lo[1])
    img = scales_png()
    while len(bn) % 4:
        bn.append(0)
    views.append({'buffer': 0, 'byteOffset': len(bn), 'byteLength': len(img)})
    bn.extend(img)
    js['images'] = [{'bufferView': len(views) - 1, 'mimeType': 'image/png'}]
    js['textures'] = [{'source': 0}]
    for m in js['materials']:
        m['pbrMetallicRoughness']['baseColorTexture'] = {'index': 0}
    for prim, ps in zip(js['meshes'][0]['primitives'], allp):
        uv = b''.join(struct.pack('<2f', 3.0 * ((math.atan2(p[2] - c[2], p[0] - c[0]) / (2 * math.pi)) % 1.0), 3.0 * (p[1] - lo[1]) / tall) for p in ps)
        while len(bn) % 4:
            bn.append(0)
        views.append({'buffer': 0, 'byteOffset': len(bn), 'byteLength': len(uv), 'target': 34962})
        bn.extend(uv)
        acc.append({'bufferView': len(views) - 1, 'componentType': 5126, 'count': len(ps), 'type': 'VEC2'})
        prim['attributes']['TEXCOORD_0'] = len(acc) - 1
    while len(bn) % 4:
        bn.append(0)
    js['buffers'] = [{'byteLength': len(bn)}]
    js['asset']['generator'] = 'forge-gen-fixture (a stand-in for Hunyuan3D 2.1)'
    text = json.dumps(js, separators=(',', ':')).encode()
    while len(text) % 4:
        text += b' '
    with open(out, 'wb') as f:
        f.write(b'glTF' + struct.pack('<II', 2, 12 + 8 + len(text) + 8 + len(bn)) + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(bn), 0x004E4942) + bytes(bn))


def ai_monster(forge, env, settings):
    """A monster as the Nvidia PC's monster job hands it back (CI has no graphics card for the AI: the body is the
    parts generator's, with a baked texture standing in for Hunyuan3D 2.1's), brought into the monsters folder by
    the helper's own adopt, as the app does it. Its made folder sits in .fixture so no page lists it as made."""
    import shutil
    import time
    st = {'kind': 'Basilisk', 'plan': 'Snake', 'skin': 'Scales', 'parts': ['Horns', 'Spikes', 'Fangs'], 'size': 0.55, 'scary': 0.85, 'rank': 6, 'element': 'Dark',
          'seed': 31, 'name': 'Void Basilisk', 'words': 'a basilisk with obsidian scales and violet eyes'}
    src = run(['make', 'monsters', settings('ai-src', st), '--into', os.path.join(forge, '.fixture', 'ai-src')], env).get('made')
    asks = run(['monster-asks', settings('ai-ask', st), '--n', '1', '--roll', 'off'], env).get('asks') or []
    if not src or not asks:
        print('::error title=forge generators::the AI monster stand-in couldn\'t be made')
        return
    made = os.path.join(forge, '.fixture', 'void-basilisk')
    os.makedirs(made, exist_ok=True)
    for f in ('preview.json', 'rig.json', 'preview-rig.json', 'rigged.glb', 'animated.glb', 'moves.json', 'moves-ask.json', 'rig-raw.json'):
        if os.path.isfile(os.path.join(src, f)):
            shutil.copyfile(os.path.join(src, f), os.path.join(made, f))
    textured(os.path.join(src, 'model.glb'), os.path.join(made, 'model.glb'))
    now = int(time.time())
    with open(os.path.join(made, 'ask.json'), 'w') as f:
        json.dump(dict(asks[0], at=now - 900), f)
    with open(os.path.join(made, 'stats.json'), 'w') as f:
        json.dump({'faces': 612404, 'points': 306880}, f)
    timing = {'picture': 38, 'shape': 171, 'textures': 402, 'rig': 96, 'moves': 58}
    with open(os.path.join(made, 'done.json'), 'w') as f:
        json.dump({'ok': True, 'at': now - 60, 'secs': sum(timing.values()), 'model': 'Hunyuan3D 2.1', 'rigger': 'UniRig', 'timing': timing,
                   'moves': ['Idle', 'Slither', 'Attack', 'Hit', 'Die']}, f)
    run(['adopt', 'monsters', settings('ai-st', asks[0]['genSettings']), made], env)


def main(forge, creator):
    for kind, names in (('hair', 'ABCDEFGH'), ('outfits', 'ABCDEFGH')):
        d = os.path.join(creator, 'mods', 'vroid-samples', 'creator', kind)
        os.makedirs(d, exist_ok=True)
        for n in names:
            if kind == 'outfits':
                outfit_file(os.path.join(d, 'AvatarSample_%s.vrm' % n))
            else:
                open(os.path.join(d, 'AvatarSample_%s.vrm' % n), 'wb').close()
    open(os.path.join(creator, 'molly.vrm'), 'wb').close()
    prog = os.path.join(creator, 'creator')
    with open(prog, 'w') as f:
        f.write(CREATOR % PICS)
    os.chmod(prog, 0o755)
    env = dict(os.environ, HEARTH_FORGE_DIR=forge, HEARTH_CREATOR_DIR=creator)
    tmp = os.path.join(forge, '.fixture')
    os.makedirs(tmp, exist_ok=True)

    def settings(name, v):
        p = os.path.join(tmp, name + '.json')
        with open(p, 'w') as f:
            json.dump(v, f)
        return p
    run(['roll', 'weapons', settings('w', {'roll': 11}), '--n', '5'], env)
    run(['make', 'weapons', settings('w1', {'kind': 'Sword', 'blade': 'Moon steel', 'guard_mat': 'Gold', 'grip_mat': 'Leather', 'rarity': 3, 'element': 'Ice',
                                              'length': 0.5, 'width': 0.4, 'curve': 0.1, 'guard': 0.6, 'grip': 0.4, 'engraving': 0.5, 'gems': 0.3, 'seed': 4,
                                              'name': 'Frostmoon Blade'})], env)
    run(['roll', 'monsters', settings('m', {'roll': 5}), '--n', '5'], env)
    run(['make', 'monsters', settings('m1', {'kind': 'Spider (Taratect)', 'plan': '8 legs', 'skin': 'Chitin', 'parts': ['Extra eyes', 'Fangs', 'Armour plates'],
                                              'size': 0.35, 'scary': 0.75, 'rank': 3, 'seed': 9, 'name': 'Crimson Taratect'})], env)
    # the newest monster: one made by AI on the Nvidia PC (the default since the owner's Dec 21, 2026), shown with
    # its real textures
    ai_monster(forge, env, settings)
    for kind in ('characters', 'clothing'):
        made = run(['roll', kind, settings(kind, {'roll': 3}), '--n', '6'], env).get('made', [])
        for d in made:
            run(['picture', d], env)


def busy(port, mode):
    """A stand-in Nvidia PC for the Monsters pictures (CI has no graphics card): "making": Roll's six in its queue, the
    second being made (its textures painting, part 3 of 8 of the unwrap), as the real service's /status says it;
    "failed": one that couldn't be made, as its done.json says it (with Try again and Quick sketch)."""
    import http.server
    import time
    now = int(time.time())
    names = ['Abyssal Wyvern', 'Iron Golem', 'Storm Wolf', 'Dread Scorpion', 'Blood Mantis']
    steps = [{'name': 'picture', 'label': 'Concept picture', 'state': 'done', 'est': 40, 'secs': 37}, {'name': 'shape', 'label': 'Shape', 'state': 'done', 'est': 180, 'secs': 166},
             {'name': 'textures', 'label': 'Textures (PBR)', 'state': 'running', 'est': 420}, {'name': 'rig', 'label': 'Rig', 'state': 'waiting', 'est': 120},
             {'name': 'moves', 'label': 'Moves', 'state': 'waiting', 'est': 90}]
    ids = [n.lower().replace(' ', '-') for n in names]
    models = {m: {'installed': True, 'bytes': 1, 'runner': True, 'getting': None} for m in ('hunyuan3d-2', 'hunyuan3d-2.1', 'trellis-2', 'unirig', 'puppeteer')}
    status = {'protocol': 1, 'host': 'chris-hearth', 'gpu': {'name': 'NVIDIA GeForce RTX 5070', 'vramTotal': 12 * 1073741824, 'vramUsed': 9 * 1073741824},
              'queue': [{'id': i, 'title': n, 'monster': True} for i, n in zip(ids, names)] if mode == 'making' else [],
              'running': {'id': ids[0], 'stage': 'painting its textures: unwrapping, part 3 of 8 (about 1 min left)', 'progress': 46.8, 'stepProgress': 78.5, 'left': 420,
                          'timing': {}, 'sub': {'name': 'unwrap', 'words': 'unwrapping', 'done': 3, 'total': 8, 'eta': 64, 'secs': 21, 'paused': False},
                          'pipeline': {'steps': steps, 'now': 'textures', 'batch': {'id': 'b1', 'n': 6, 'i': 2}}} if mode == 'making' else None,
              'models': models, 'playing': False, 'buildTools': {'busy': False, 'step': '', 'error': '', 'ready': True}, 'kept': {'used': 0, 'free': 4.3e10, 'dir': '/home/chris/Hearth/Forge/models'}}
    if mode == 'making':
        made = [{'id': i, 'title': n, 'ask': {'title': n, 'pipeline': 'monster', 'gen': 'monsters'}, 'stats': {}, 'done': {}, 'files': ['ask.json'], 'at': now - 60}
                for i, n in zip(ids, names)]
    else:
        made = [{'id': 'elder-ogre', 'title': 'Elder Ogre', 'files': ['ask.json', 'done.json'], 'stats': {}, 'at': now,
                 'ask': {'title': 'Elder Ogre', 'pipeline': 'monster', 'gen': 'monsters', 'genSettings': {'kind': 'Ogre', 'plan': '2 legs', 'skin': 'Stone', 'parts': ['Horns'], 'rank': 5, 'name': 'Elder Ogre'}},
                 'done': {'ok': False, 'at': now + 3600, 'step': 'picture', 'fallback': 'quick',
                          'error': "Hearth Imagine's picture maker (ComfyUI) isn't on: turn it on in Hearth Imagine"}}]

    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_GET(self):
            v = status if self.path.startswith('/status') else made if self.path.rstrip('/') == '/made' else None
            b = json.dumps(v if v is not None else {'error': 'no such thing'}).encode()
            self.send_response(200 if v is not None else 404)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Content-Length', str(len(b)))
            self.end_headers()
            self.wfile.write(b)
    http.server.HTTPServer(('127.0.0.1', int(port)), H).serve_forever()


if __name__ == '__main__':
    if sys.argv[1] == 'busy':
        busy(sys.argv[2], sys.argv[3])
    else:
        main(sys.argv[1], sys.argv[2])
