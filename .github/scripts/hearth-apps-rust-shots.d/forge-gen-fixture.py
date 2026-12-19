"""Hearth Forge's generators for the CI pictures (boards forge-generators/01-characters … 04-monsters): a made-up
character creator folder (part packs of empty .vrm files, a base character, and a stand-in `creator` that answers
--shot with real pictures the creator drew of characters and outfits: forge-gen-pictures/), then six of each kind
rolled into the Forge folder by the generator's own helper (helper/forge_gen.py): weapons, items and monsters made
from parts (the monsters rigged, with their moves), characters and outfits as creator recipes drawn by the stand-in.
The last one made of each kind is the one each board shows (a legendary ice sword; the crimson spider).

  forge-gen-fixture.py FORGEDIR CREATORDIR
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
    for kind in ('characters', 'clothing'):
        made = run(['roll', kind, settings(kind, {'roll': 3}), '--n', '6'], env).get('made', [])
        for d in made:
            run(['picture', d], env)


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
