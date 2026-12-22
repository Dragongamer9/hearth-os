"""Hearth Forge's generators (helper/forge_gen.py; checklist docs/mockups/checklists/forge-generators.md): Roll makes
six of each kind from parts with their locks kept, every weapon, item and monster kind makes a real model (a glb that
reads, its preview, its card and game numbers in US units), every monster is rigged with its moves (Idle, Walk or
its body's own, Attack, Hit, Die), the words set the sliders, and characters are always adults, always clothed."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import struct
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
HELPER = ROOT / 'hosts/hearth-ui/apps/forge/helper'


def load():
    loader = importlib.machinery.SourceFileLoader('forge_gen', str(HELPER / 'forge_gen.py'))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


G = load()


def glb_json(path):
    with open(path, 'rb') as f:
        b = f.read()
    assert b[:4] == b'glTF', 'not a glb'
    n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n])


class Gen(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.creator = os.path.join(self.tmp, 'creator')
        for kind, names in (('hair', 'ABC'), ('outfits', 'DEF')):
            d = os.path.join(self.creator, 'mods', 'vroid-samples', 'creator', kind)
            os.makedirs(d)
            for n in names:
                open(os.path.join(d, 'AvatarSample_%s.vrm' % n), 'wb').close()
        os.environ['HEARTH_CREATOR_DIR'] = self.creator

    def tearDown(self):
        shutil.rmtree(self.tmp)
        os.environ.pop('HEARTH_CREATOR_DIR', None)

    def test_every_weapon_and_item_makes_a_model(self):
        for kind in G.WEAPONS + G.ITEMS:
            group = 'weapons' if kind in G.WEAPONS else 'items'
            d = G.make_one(group, {'kind': kind, 'seed': 4, 'rarity': 3, 'element': 'Ice'}, os.path.join(self.tmp, group))
            js = glb_json(os.path.join(d, 'model.glb'))
            self.assertTrue(js['meshes'][0]['primitives'], kind)
            g = json.load(open(os.path.join(d, 'gen.json')))
            self.assertGreater(g['faces'], 20, kind)
            self.assertIn('lb', g['card']['line2'], kind)
            self.assertRegex(g['numbers']['length'], r'^(\d+ ft )?\d+ in$', kind)
            self.assertTrue(g['name'], kind)
            p = json.load(open(os.path.join(d, 'preview.json')))
            self.assertEqual(len(p['f']), len(p['c']))
            self.assertLess(max(p['f']), len(p['v']) // 3)
            if kind in G.WEAPONS:
                self.assertGreater(g['numbers']['attack'], 0)
                self.assertIn('ice', g['card']['line1'])

    def test_length_is_its_slider(self):
        short = G.make_one('weapons', {'kind': 'Sword', 'length': 0.0, 'seed': 1}, self.tmp)
        long_ = G.make_one('weapons', {'kind': 'Sword', 'length': 1.0, 'seed': 1}, self.tmp)
        hs = [json.load(open(os.path.join(d, 'gen.json')))['size'][1] for d in (short, long_)]
        self.assertAlmostEqual(hs[0] / G.IN, G.LENGTH['Sword'][0], delta=3)
        self.assertAlmostEqual(hs[1] / G.IN, G.LENGTH['Sword'][1], delta=3)

    def test_roll_keeps_locks(self):
        made = G.roll('weapons', {'kind': 'Axe', 'element': 'Fire', 'locks': ['kind', 'element'], 'roll': 9}, 6, self.tmp)
        self.assertEqual(len(made), 6)
        for d in made:
            s = json.load(open(os.path.join(d, 'gen.json')))['settings']
            self.assertEqual((s['kind'], s['element']), ('Axe', 'Fire'))
        seeds = {json.load(open(os.path.join(d, 'gen.json')))['settings']['seed'] for d in made}
        self.assertEqual(len(seeds), 6)

    def test_every_monster_is_rigged_and_moves(self):
        for kind, (plan, skin, parts, *_rest) in G.KINDS.items():
            d = G.make_one('monsters', {'kind': kind, 'plan': plan, 'skin': skin, 'parts': list(parts), 'size': 0.3, 'seed': 2}, os.path.join(self.tmp, 'm'))
            g = json.load(open(os.path.join(d, 'gen.json')))
            moves = json.load(open(os.path.join(d, 'moves.json')))
            made = [m['name'] for m in moves['moves'] if m['state'] == 'made']
            self.assertEqual(made, G.monster_moves(plan), kind)
            for name in ('Hit', 'Die'):
                self.assertFalse([m for m in moves['moves'] if m['name'] == name][0]['loop'], kind)
            js = glb_json(os.path.join(d, 'animated.glb'))
            self.assertEqual(len(js['skins']), 1, kind)
            self.assertEqual({a['name'] for a in js['animations']}, set(made), kind)
            self.assertTrue(os.path.isfile(os.path.join(d, 'rig.json')), kind)
            # the preview's points line up with the rig's (preview-rig.json: 4 bones a point)
            pv = json.load(open(os.path.join(d, 'preview.json')))
            pr = json.load(open(os.path.join(d, 'preview-rig.json')))
            self.assertEqual(pr['n'], len(pv['v']) // 3, kind)
            self.assertTrue(g['numbers']['attacks'] and g['numbers']['drops'], kind)
            lo, hi = g['size'], None
            self.assertAlmostEqual(max(g['size']) / G.FT, G.size_ft(g['settings']), delta=0.2, msg=kind)

    def test_legs_follow_the_body(self):
        for plan, n in (('2 legs', 2), ('4 legs', 4), ('6 legs', 6), ('8 legs', 8), ('10 legs', 10)):
            kind = {'2 legs': 'Orc', '4 legs': 'Wolf', '6 legs': 'Beetle', '8 legs': 'Spider (Taratect)', '10 legs': 'Crab'}[plan]
            d = G.make_one('monsters', {'kind': kind, 'plan': plan, 'seed': 3}, os.path.join(self.tmp, 'm'))
            rig = json.load(open(os.path.join(d, 'rig.json')))
            self.assertEqual(rig['body']['legs'], n, plan)

    def test_monster_size_rolls_around_its_kind(self):
        made = G.roll('monsters', {'kind': 'Goblin', 'locks': ['kind'], 'roll': 3}, 6, self.tmp, rig=False)
        for d in made:
            ft = G.size_ft(json.load(open(os.path.join(d, 'gen.json')))['settings'])
            self.assertTrue(2.5 <= ft <= 6.0, ft)

    def test_words_set_the_sliders(self):
        s = G.from_words('weapons', 'a cursed black axe with a screaming skull')
        self.assertEqual((s['kind'], s['element'], s['blade']), ('Axe', 'Dark', 'Black iron'))
        s = G.from_words('monsters', 'a giant spider with wings and horns')
        self.assertEqual(s['kind'], 'Spider (Taratect)')
        self.assertTrue({'Wings', 'Horns'} <= set(s['parts']))
        self.assertGreater(s['size'], 0.5)
        s = G.from_words('characters', 'A calm adult elf swordswoman with long silver hair, ice-blue eyes')
        self.assertEqual(s['kind'], 'Elf')
        self.assertEqual(s['hair_colours'][0], G.HAIR_COLOURS['silver'])
        self.assertEqual(s['eyes'], G.EYE_COLOURS['ice'])
        s = G.from_words('clothing', 'Gothic striped corset dress with black lace trim, frilled skirt')
        self.assertEqual((s['style'], s['pattern'], s['material']), ('Goth', 'Stripes', 'Lace'))
        self.assertGreater(s['frills'], 0.8)

    def test_characters_are_adults_and_clothed(self):
        made = G.roll('characters', {'roll': 5}, 6, self.tmp)
        for d in made:
            g = json.load(open(os.path.join(d, 'gen.json')))
            rec = g['recipe']
            self.assertTrue(rec['outfit'].startswith('file:'), 'always clothed')
            self.assertTrue(rec['adult'] and rec['clothed'])
            body = dict(x.split('=') for x in rec['body'].split(','))
            self.assertGreaterEqual(float(body['height']), 0.85, 'an adult height')
            self.assertRegex(g['height'], r'^5 ft|^6 ft')
            self.assertIn('outfit:file:', g['spec'])
        # even with the outfit locked to nothing
        d = G.make_one('characters', {'locks': ['outfit'], 'outfit': '', 'seed': 2}, self.tmp)
        self.assertTrue(json.load(open(os.path.join(d, 'gen.json')))['recipe']['outfit'])

    def test_clothing_is_made_whole(self):
        made = G.roll('clothing', {'roll': 2}, 6, self.tmp)
        for d in made:
            s = json.load(open(os.path.join(d, 'gen.json')))['settings']
            self.assertEqual(set(s['pieces']), set(G.PIECES))
            self.assertTrue(all(s['pieces'].values()))

    def test_an_ai_made_model_comes_in_with_its_numbers(self):
        import shutil as sh
        made = os.path.join(self.tmp, 'made', 'a-cursed-black-axe')
        os.makedirs(made)
        src = G.make_one('weapons', {'kind': 'Axe', 'seed': 2}, os.path.join(self.tmp, 'src'))
        sh.copyfile(os.path.join(src, 'model.glb'), os.path.join(made, 'model.glb'))
        json.dump({'title': 'A cursed black axe', 'words': 'a cursed black axe', 'model': 'hunyuan3d-2'}, open(os.path.join(made, 'ask.json'), 'w'))
        json.dump({'faces': 48210}, open(os.path.join(made, 'stats.json'), 'w'))
        os.environ['HEARTH_FORGE_DIR'] = self.tmp
        try:
            d = G.adopt('weapons', {'kind': 'Axe', 'element': 'Dark', 'rarity': 2}, made)
        finally:
            os.environ.pop('HEARTH_FORGE_DIR', None)
        g = json.load(open(os.path.join(d, 'gen.json')))
        self.assertEqual(g['name'], 'A cursed black axe')
        self.assertEqual(g['made'], 'ai')
        self.assertGreater(g['numbers']['attack'], 0)
        self.assertIn('48 210 faces', g['card']['line2'])
        self.assertTrue(os.path.isfile(os.path.join(d, 'model.glb')))

    def test_command_line(self):
        out = os.path.join(self.tmp, 'cli')
        import subprocess
        import sys
        r = subprocess.run([sys.executable, '-I', str(HELPER / 'forge_gen.py'), 'roll', 'items', '--n', '2', '--into', out], capture_output=True, text=True, timeout=120)
        v = json.loads(r.stdout)
        self.assertTrue(v['ok'])
        self.assertEqual(len(v['made']), 2)
        r = subprocess.run([sys.executable, '-I', str(HELPER / 'forge_gen.py'), 'kinds'], capture_output=True, text=True, timeout=60)
        k = json.loads(r.stdout)
        self.assertEqual(len(k['monsters']), 24)
        self.assertEqual(len(k['hair']), 3)


    def test_an_outfit_from_words_has_a_garment_per_piece(self):
        self.assertEqual([x['piece'] for x in G.pieces_from_words('a gothic corset dress with lace boots and a silver crown')], ['Top', 'Feet', 'Head'])
        s = G.from_words('clothing', 'a red skirt and black boots')
        self.assertEqual([x['piece'] for x in s['aiPieces']], ['Bottom', 'Feet'])
        self.assertEqual(s['aiPiece'], 'Bottom')

    def test_words_say_which_piece(self):
        self.assertEqual(G.piece_from_words('a long red skirt'), 'Bottom')
        self.assertEqual(G.piece_from_words('black leather boots'), 'Feet')
        self.assertEqual(G.piece_from_words('a silver crown'), 'Head')
        self.assertEqual(G.piece_from_words('something shiny'), '')
        self.assertEqual(G.extra_piece('an elf mage with a glowing staff'), ('staff', 'hold'))
        self.assertEqual(G.extra_piece('a knight in a red cape'), ('cape', 'Top'))
        self.assertIsNone(G.extra_piece('a tall elf in a blue dress'))

if __name__ == '__main__':
    unittest.main()


class AIMonsters(unittest.TestCase):
    """Monsters made by AI by default (the owner, Dec 21, 2026: the parts monsters "look fake like toys"; "Yes do it for
    the monsters"): the sliders, locks, kind, rank, element, skin and words become the concept picture's prompt and
    the Nvidia PC's ask; Roll asks for six; the made one comes into the monsters folder with its numbers."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_the_prompt_from_every_setting(self):
        s = dict(G.monster_defaults(), kind='Dragon', plan='4 legs', skin='Scales', parts=['Horns', 'Wings'], element='Fire', scary=1.0, rank=6,
                 size=0.6, words='an obsidian dragon with molten veins')
        p = G.monster_prompt(s)
        w = p['words']
        for want in ('dragon', 'an obsidian dragon with molten veins', 'overlapping scales', 'curved horns', 'membranous wings', 'fire element',
                     'horrifying', 'ancient legendary', 'ft across', 'all four legs', 'plain light grey studio background', 'full body'):
            self.assertIn(want, w)
        self.assertIn('%g ft' % G.size_ft(s), w, 'its size in feet (US units)')
        # the person's own words come straight after what it is, before the rest
        self.assertLess(w.index('obsidian'), w.index('overlapping scales'))
        for never in ('toy', 'plastic', 'figurine', 'cartoon', 'cropped', 'several creatures'):
            self.assertIn(never, p['negative'], 'the owner: "fake like toys"')
        self.assertEqual(p['title'], 'An obsidian dragon with molten veins')

    def test_a_neutral_pose_for_each_body(self):
        self.assertIn('A-pose', G.monster_prompt(dict(G.monster_defaults(), kind='Orc', plan='2 legs'))['words'])
        self.assertIn('T-pose', G.monster_prompt(dict(G.monster_defaults(), kind='Wyvern', plan='Flying'))['words'])
        self.assertIn('S-curve', G.monster_prompt(dict(G.monster_defaults(), kind='Serpent', plan='Snake'))['words'])
        for plan in G.PLANS:
            self.assertIn(G.POSES[plan], G.monster_prompt(dict(G.monster_defaults(), plan=plan))['words'], plan)

    def test_the_ask_full_detail_pbr_rigged_with_its_moves(self):
        a = G.monster_ask(dict(G.monster_defaults(), kind='Wolf', plan='4 legs', seed=7))
        self.assertEqual((a['model'], a['detail'], a['textures'], a['rigger'], a['pipeline'], a['gen'], a['mode']),
                         ('hunyuan3d-2.1', 'highest', 'pbr', 'unirig', 'monster', 'monsters', 'words'))
        self.assertEqual(a['moves'], ['Idle', 'Walk', 'Run', 'Attack', 'Hit', 'Die'])
        self.assertEqual(a['rigSays'], 'it has 4 legs')
        self.assertTrue(a['genSettings']['name'].endswith('Wolf'))
        self.assertNotIn('locks', a['genSettings'])
        b = G.monster_ask(dict(G.monster_defaults(), plan='Snake', seed=7), 'trellis-2', 'puppeteer')
        self.assertEqual((b['model'], b['rigger'], b['moves']), ('trellis-2', 'puppeteer', ['Idle', 'Slither', 'Attack', 'Hit', 'Die']))
        c = G.monster_ask(G.monster_defaults(), 'not-a-model', 'nobody')
        self.assertEqual((c['model'], c['rigger']), ('hunyuan3d-2.1', 'unirig'), 'anything else: the defaults')

    def test_roll_asks_for_six_with_the_locks_kept(self):
        s = dict(G.monster_defaults(), kind='Golem', plan='2 legs', skin='Stone', rank=5, element='Ice', locks=['kind', 'rank', 'element'])
        asks = G.monster_asks(s, 6, seed=11)
        self.assertEqual(len(asks), 6)
        self.assertEqual({a['genSettings']['kind'] for a in asks}, {'Golem'})
        self.assertEqual({a['genSettings']['rank'] for a in asks}, {5})
        self.assertEqual({a['genSettings']['element'] for a in asks}, {'Ice'})
        self.assertTrue(all('ice element' in a['words'] for a in asks))
        self.assertEqual(len({a['genSettings']['seed'] for a in asks}), 6, 'each one its own')
        self.assertGreater(len({a['genSettings']['size'] for a in asks}), 1, 'the unlocked sliders rolled')
        one = G.monster_asks(dict(s, seed=5), 1, roll=False)
        self.assertEqual(len(one), 1)
        self.assertEqual(one[0]['genSettings']['seed'], 5, 'Make: the settings as they are')

    def test_words_set_its_element(self):
        self.assertEqual(G.from_words('monsters', 'a frost wolf')['element'], 'Ice')
        self.assertEqual(G.monster_defaults()['element'], 'None')

    def test_a_made_monster_comes_in_with_its_numbers_rig_and_moves(self):
        src = G.make_one('monsters', {'kind': 'Wolf', 'plan': '4 legs', 'skin': 'Fur', 'parts': ['Fangs', 'Tail'], 'seed': 3}, os.path.join(self.tmp, 'src'))
        made = os.path.join(self.tmp, 'Forge', 'grey-wolf')
        os.makedirs(made)
        for f in ('model.glb', 'preview.json', 'rig.json', 'preview-rig.json', 'rigged.glb', 'animated.glb', 'moves.json'):
            shutil.copyfile(os.path.join(src, f), os.path.join(made, f))
        a = G.monster_ask({'kind': 'Wolf', 'plan': '4 legs', 'skin': 'Fur', 'parts': ['Fangs', 'Tail'], 'rank': 4, 'seed': 9})
        json.dump(a, open(os.path.join(made, 'ask.json'), 'w'))
        json.dump({'faces': 612400}, open(os.path.join(made, 'stats.json'), 'w'))
        json.dump({'ok': True, 'model': 'Hunyuan3D 2.1', 'rigger': 'UniRig', 'secs': 812, 'timing': {'picture': 41, 'shape': 170, 'textures': 430, 'rig': 110, 'moves': 61}},
                  open(os.path.join(made, 'done.json'), 'w'))
        os.environ['HEARTH_FORGE_DIR'] = os.path.join(self.tmp, 'Forge')
        try:
            d = G.adopt('monsters', a['genSettings'], made)
        finally:
            os.environ.pop('HEARTH_FORGE_DIR', None)
        g = json.load(open(os.path.join(d, 'gen.json')))
        self.assertEqual(os.path.dirname(d), os.path.join(self.tmp, 'Forge', 'monsters'))
        self.assertEqual((g['made'], g['name']), ('ai', a['genSettings']['name']))
        self.assertEqual(g['card']['line3'], 'Made by AI: Hunyuan3D 2.1 · rigged by UniRig')
        self.assertIn('612 400 faces · real textures (PBR) · rigged with its moves', g['card']['line2'])
        self.assertIn('ft across', g['card']['line1'])
        self.assertEqual(g['movesMade'], ['Idle', 'Walk', 'Run', 'Attack', 'Hit', 'Die'])
        self.assertEqual(g['steps'], {'picture': 41, 'shape': 170, 'textures': 430, 'rig': 110, 'moves': 61})
        self.assertTrue(g['numbers']['level'] and g['numbers']['health'] and g['numbers']['drops'] and g['numbers']['attacks'])
        for f in ('model.glb', 'rigged.glb', 'animated.glb', 'moves.json'):
            self.assertTrue(os.path.isfile(os.path.join(d, f)), f)
        self.assertTrue(os.path.isfile(os.path.join(made, 'adopted.json')), 'brought in once')

    def test_command_line_asks(self):
        import subprocess
        import sys
        f = os.path.join(self.tmp, 's.json')
        json.dump(dict(G.monster_defaults(), locks=['kind']), open(f, 'w'))
        r = subprocess.run([sys.executable, '-I', str(HELPER / 'forge_gen.py'), 'monster-asks', f, '--n', '6', '--model', 'trellis-2'], capture_output=True, text=True, timeout=60)
        v = json.loads(r.stdout)
        self.assertEqual(len(v['asks']), 6)
        self.assertEqual({x['model'] for x in v['asks']}, {'trellis-2'})
        self.assertEqual({x['genSettings']['kind'] for x in v['asks']}, {'Spider (Taratect)'})


class PictureAcrossDrives(unittest.TestCase):
    """Dec 21: every character since Dec 20 had only gen.json. The creator's shots were made in /tmp (tmpfs, another
    drive) and os.replace can't move a file across drives (Error 18, EXDEV). The shot folder must be on the
    character's own drive, so a move never crosses drives."""

    def test_shots_are_made_beside_the_character(self):
        import errno
        import subprocess
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d, True)
        json.dump({'kind': 'characters', 'spec': 'x'}, open(os.path.join(d, 'gen.json'), 'w'))
        real_replace, real_run = os.replace, subprocess.run
        orig = (G.creator_program, G.creator_base, G.creator_dir, G.maps)

        def replace(a, b):
            # Any move that doesn't stay inside the character's folder is a move across drives on the owner's PC.
            if os.path.commonpath([os.path.realpath(a), os.path.realpath(d)]) != os.path.realpath(d):
                raise OSError(errno.EXDEV, 'Invalid cross-device link', a)
            return real_replace(a, b)

        def run(args, **kw):
            out = args[args.index('--shot') + 1]
            for n in ('0.png', '1.png'):
                open(os.path.join(out, n), 'wb').write(b'\x89PNG\r\n\x1a\n')
            return subprocess.CompletedProcess(args, 0, b'', b'')

        os.replace, subprocess.run = replace, run
        G.creator_program, G.creator_base, G.creator_dir, G.maps = (lambda: '/bin/true'), (lambda: 'base'), (lambda: d), (lambda _d: None)
        try:
            made = G.picture(d)
        finally:
            os.replace, subprocess.run = real_replace, real_run
            G.creator_program, G.creator_base, G.creator_dir, G.maps = orig
        self.assertEqual(made, ['picture.png', 'face.png'])
        self.assertTrue(os.path.isfile(os.path.join(d, 'picture.png')))
        self.assertTrue(os.path.isfile(os.path.join(d, 'face.png')))
        self.assertEqual([f for f in os.listdir(d) if f.startswith('.forge-shot-')], [], 'the shot folder is cleaned up')
