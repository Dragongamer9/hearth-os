"""Hearth Forge (hosts/hearth-ui/apps/forge; docs/mockups/checklists/hearth-forge.md): its list of every model (the
board's 22, each a real entry), its helper (hearth-forge.py: Get checks every file's SHA-256 and keeps nothing that
doesn't match, the preview of a .glb, the service only answering this PC and Tailscale, its user service guarded so it
can never stop the PC or Game Mode from starting), and that it stays private (never in the Store's public list)."""
import hashlib
import http.server
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import struct
import sys
import tempfile
import threading
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
APP = ROOT / 'hosts/hearth-ui/apps/forge'
HELPER = APP / 'helper/hearth-forge.py'
MODELS_ALL = json.loads((APP / 'helper/models.json').read_text())
# the board's 22 models; Rig it's riggers (group "rig": UniRig, Puppeteer, Wan 2.2) are tested in test_forge_rig.py
MODELS = dict(MODELS_ALL, models=[m for m in MODELS_ALL['models'] if m.get('group') != 'rig'])

# the board's rows (02-models.html), in its order
BOARD = ['Hunyuan3D 2.0', 'Hunyuan3D 2.0 mini', 'Hunyuan3D 2.0 Turbo', 'Hunyuan3D 2.1', 'TRELLIS.2', 'TRELLIS', 'Stable Fast 3D', 'SPAR3D', 'Pixal3D',
         'Step1X-3D', 'TripoSR', 'TripoSG', 'Direct3D-S2', 'Hi3DGen', 'Hi3D 1.0', 'UltraShape', 'SAM 3D Objects', 'SAM 3D Body', 'TripoSplat',
         'HY-World 2.0', 'Lyra 2.0', 'SHARP']


def helper(tmp):
    os.environ['HEARTH_FORGE_DIR'] = os.path.join(tmp, 'Forge')
    os.environ['XDG_STATE_HOME'] = os.path.join(tmp, 'state')
    os.environ['HEARTH_FORGE_DATA'] = os.path.join(tmp, 'data')
    loader = importlib.machinery.SourceFileLoader('hearth_forge_%d' % id(tmp), str(HELPER))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


class Catalog(unittest.TestCase):
    def test_every_model_on_the_board(self):
        self.assertEqual([m['name'] for m in MODELS['models']], BOARD)

    def test_each_is_a_real_entry(self):
        for m in MODELS['models']:
            with self.subTest(m=m['id']):
                for k in ('maker', 'makes', 'memory', 'fit', 'fitWords', 'licence', 'page'):
                    self.assertTrue(m.get(k), k)
                self.assertIn(m['fit'], ('ok', 'warn', 'bad', 'unknown', 'gated'))
                self.assertFalse(m.get('noSource'), 'every model can be got')
                self.assertTrue(m['files'], 'every model has its own files to get')
                for f in m['files']:
                    self.assertRegex(f['repo'], r'^[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*$')
                    self.assertTrue(f['include'])
                    self.assertTrue(f['revision'] == '' or len(f['revision']) == 40)
                r = MODELS['runners'][m['runner']]
                self.assertRegex(r['commit'], r'^[0-9a-f]{40}$')
                self.assertTrue(r['git'].startswith('https://github.com/'))
                self.assertNotIn('code', m)

    def test_the_boards_four_and_its_default(self):
        self.assertEqual([m['id'] for m in MODELS['models'] if m.get('default')], ['hunyuan3d-2'])
        self.assertEqual(sorted(m['best'] for m in MODELS['models'] if m.get('best')), [1, 2, 3, 4])


class Get(unittest.TestCase):
    """Get against a pretend Hugging Face: the files at the pinned commit, each checked against its hash."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.h = helper(self.tmp)
        self.good = b'weights' * 1000
        self.small = b'{"a": 1}\n'
        commit = 'c' * 40
        files = {'dit/model.fp16.safetensors': self.good, 'dit/config.yaml': self.small, 'other/big.bin': b'x'}
        self.bad = False
        outer = self

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                if self.path.startswith('/api/models/'):
                    sib = []
                    for p, b in files.items():
                        e = {'rfilename': p, 'size': len(b), 'blobId': hashlib.sha1(b'blob %d\0' % len(b) + b).hexdigest()}
                        if p.endswith('.safetensors'):
                            e['lfs'] = {'sha256': hashlib.sha256(b).hexdigest(), 'size': len(b)}
                        sib.append(e)
                    body = json.dumps({'sha': commit, 'siblings': sib}).encode()
                else:
                    p = self.path.split('/resolve/%s/' % commit, 1)[1]
                    body = files[p]
                    if outer.bad and p.endswith('.safetensors'):
                        body = b'Weights' + body[7:]
                self.send_response(200)
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)
        self.srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H)
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        self.h.HF = 'http://127.0.0.1:%d' % self.srv.server_address[1]
        self.h.secret = lambda k: ''
        self.h.game_running = lambda: False
        self.h.free_gb = lambda p: 1000.0
        self.cat = {'models': [{'id': 'm', 'name': 'M', 'files': [{'repo': 'org/m', 'revision': '', 'include': ['dit/*']}]}], 'runners': {}}

    def tearDown(self):
        self.srv.shutdown()

    def test_only_the_files_it_needs_each_checked_and_pinned(self):
        self.h.get_model('m', self.cat)
        snap = os.path.join(self.h.HUB, 'models--org--m', 'snapshots', 'c' * 40)
        self.assertEqual(open(os.path.join(snap, 'dit/model.fp16.safetensors'), 'rb').read(), self.good)
        self.assertFalse(os.path.exists(os.path.join(snap, 'other/big.bin')))
        self.assertEqual(open(os.path.join(self.h.HUB, 'models--org--m', 'refs', 'main')).read(), 'c' * 40)
        lk = self.h.lock()
        self.assertEqual(lk['m']['sources'][0]['commit'], 'c' * 40)
        self.assertTrue(self.h.installed(self.cat['models'][0], lk))

    def test_a_file_that_doesnt_match_is_never_kept(self):
        self.bad = True
        with self.assertRaises(self.h.Fail):
            self.h.get_model('m', self.cat)
        snap = os.path.join(self.h.HUB, 'models--org--m', 'snapshots', 'c' * 40, 'dit')
        self.assertFalse(os.path.exists(os.path.join(snap, 'model.fp16.safetensors')))
        self.assertFalse(os.path.exists(os.path.join(snap, 'model.fp16.safetensors.part')))
        self.assertNotIn('m', self.h.lock())

    def test_a_pinned_revision_is_kept_to(self):
        self.cat['models'][0]['files'][0]['revision'] = 'd' * 40
        with self.assertRaises(self.h.Fail):
            self.h.get_model('m', self.cat)


def tiny_glb(path):
    v = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]
    f = [(0, 2, 1), (0, 1, 3), (0, 3, 2), (1, 2, 3)]
    pos = b''.join(struct.pack('<3f', *x) for x in v)
    idx = b''.join(struct.pack('<3I', *x) for x in f)
    binb = pos + idx
    js = {'asset': {'version': '2.0'}, 'scenes': [{'nodes': [0]}], 'nodes': [{'mesh': 0, 'scale': [2, 2, 2]}], 'meshes': [{'primitives': [{'attributes': {'POSITION': 0}, 'indices': 1}]}],
          'buffers': [{'byteLength': len(binb)}], 'bufferViews': [{'buffer': 0, 'byteOffset': 0, 'byteLength': len(pos)}, {'buffer': 0, 'byteOffset': len(pos), 'byteLength': len(idx)}],
          'accessors': [{'bufferView': 0, 'componentType': 5126, 'count': 4, 'type': 'VEC3'}, {'bufferView': 1, 'componentType': 5125, 'count': 12, 'type': 'SCALAR'}]}
    j = json.dumps(js).encode()
    j += b' ' * ((4 - len(j) % 4) % 4)
    with open(path, 'wb') as fh:
        fh.write(struct.pack('<III', 0x46546C67, 2, 28 + len(j) + len(binb)) + struct.pack('<II', len(j), 0x4E4F534A) + j + struct.pack('<II', len(binb), 0x004E4942) + binb)


class Preview(unittest.TestCase):
    def test_a_glb_read_with_python_alone(self):
        tmp = tempfile.mkdtemp()
        h = helper(tmp)
        tiny_glb(os.path.join(tmp, 'model.glb'))
        h.make_preview(tmp)
        st = json.load(open(os.path.join(tmp, 'stats.json')))
        self.assertEqual((st['faces'], st['points']), (4, 4))
        self.assertTrue(st['closed'], 'a closed shape prints solid')
        self.assertEqual([round(x, 3) for x in st['size']], [2.0, 2.0, 2.0], 'the node\'s scale is applied')
        pv = json.load(open(os.path.join(tmp, 'preview.json')))
        self.assertEqual(len(pv['f']), 12)


class Service(unittest.TestCase):
    def test_only_this_pc_and_tailscale(self):
        h = helper(tempfile.mkdtemp())
        self.assertRegex('100.64.1.2', h.TS_IP_RE)
        self.assertIsNone(h.TS_IP_RE.fullmatch('192.168.1.5'))
        src = HELPER.read_text()
        self.assertIn("ip.startswith('127.') or ip == '::1' or TS_IP_RE.fullmatch(ip) is not None", src)

    def test_its_user_service_can_never_stop_starting(self):
        h = helper(tempfile.mkdtemp())
        self.assertNotIn('[Install]', h.UNIT_TEXT, 'the service is started by its timer or the app only')
        self.assertIn('ConditionPathExists=', h.UNIT_TEXT)
        self.assertIn('IOSchedulingClass=idle', h.UNIT_TEXT)
        self.assertIn('WantedBy=timers.target', h.TIMER_TEXT)
        self.assertNotIn('default.target', h.UNIT_TEXT + h.TIMER_TEXT)
        self.assertFalse(list((ROOT / 'os/system_files').rglob('hearth-forge.service')), 'nothing of it starts from the image')

    def test_waits_while_you_play_and_gets_only_when_asked(self):
        src = HELPER.read_text()
        self.assertIn("while game_running():", src)
        self.assertIn("if len(parts) == 3 and parts[0] == 'models' and parts[2] in ('get', 'remove'):", src)
        self.assertNotIn('snapshot_download(', src.split('def job_run')[0], 'Hearth downloads by itself, checked; the models\' own code never does')
        self.assertIn("HF_HUB_OFFLINE='1'", src)

    def test_keys_never_leave_the_password_store(self):
        src = HELPER.read_text()
        self.assertIn("['secret-tool', 'lookup', 'hearth-app', 'forge', 'key', key]", src)
        for bad in ('print(key', 'print(k)', "write(key", 'log(key'):
            self.assertNotIn(bad, src)


RUNNERS_PY = APP / 'helper/forge_runners.py'
BUILTIN = ('hunyuan3d2', 'triposr', 'sf3d')


def runners_module():
    loader = importlib.machinery.SourceFileLoader('forge_runners_%d' % len(sys.modules), str(RUNNERS_PY))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


class EveryModelMakes(unittest.TestCase):
    """The owner, Nov 26: "Yes every model need to be able to make suff": each of the 22 has its own code to make with."""

    def test_each_has_a_runner_with_its_own_code(self):
        fr = runners_module()
        for m in MODELS['models']:
            with self.subTest(m=m['id']):
                rid = m['runner']
                self.assertIn(rid, MODELS['runners'])
                self.assertTrue(rid in BUILTIN or rid in fr.RUNNERS, 'a make path in forge_runners.py')
                r = MODELS['runners'][rid]
                self.assertIn(r.get('python', ''), ('3.10', '3.11', '3.13'), 'the Python its maker names')

    def test_every_git_requirement_is_a_pinned_commit(self):
        for rid, r in MODELS['runners'].items():
            for line in list(r.get('pip') or []) + list(r.get('late') or []) + list((r.get('replace') or {}).values()):
                with self.subTest(r=rid, line=line):
                    if 'git+' in line:
                        self.assertRegex(line, r'@[0-9a-f]{40}(#|$)')
                    if line.startswith('https://'):
                        self.assertRegex(line, r'#sha256=[0-9a-f]{64}$', 'a download is checked by its hash')
            for h in r.get('hub') or []:
                self.assertRegex(h['commit'], r'^[0-9a-f]{40}$')

    def test_the_makers_own_releases(self):
        by = {m['id']: m for m in MODELS['models']}
        self.assertEqual(by['hi3d']['files'][0]['repo'], 'hi3d-official/Hi3Dv1.0', "Hi3D's own release (its maker's org)")
        self.assertEqual(MODELS['runners']['hi3d']['git'], 'https://github.com/hi3d-official/Hi3Dv1.0.git')
        self.assertEqual(by['hy-world-2']['files'][0]['include'][0], 'HY-WorldMirror-2.0/*', 'only WorldMirror (its world generation is far beyond 12 GB)')
        for mid in ('hi3d', 'ultrashape'):
            for c in by[mid]['coarse']:
                self.assertFalse(by[c].get('coarse'), 'a first shape is made by a model that needs none')
        for m in MODELS['models']:
            if m.get('paint'):
                self.assertEqual(m['paint'], 'hunyuan3d2', "the board's \"2.0 paints them\"")
        self.assertIn('hunyuan3d2', by['hunyuan3d-2.1']['alsoRunners'])
        self.assertEqual(by['sam-3d-objects']['vramMin'], 32)

    def test_the_app_writes_the_runners_beside_its_helper(self):
        src = (APP / 'src/forge.rs').read_text()
        self.assertIn('include_str!("../helper/forge_runners.py")', src)
        self.assertIn('("forge_runners.py", RUNNERS_PY)', src)


class Requirements(unittest.TestCase):
    def setUp(self):
        self.h = helper(tempfile.mkdtemp())

    def test_the_makers_own_list_as_hearth_installs_it(self):
        text = '\n'.join(['--extra-index-url https://mirrors.example/simple', '# a note', 'torch==2.5.1', 'torchvision==0.20.1', 'numpy==1.26.4',
                          'gradio==5.0', 'nvidia-cuda-nvcc-cu12==12.1.105', 'git+https://github.com/openai/CLIP.git', './texture_baker/', 'diso',
                          'MoGe @ git+https://github.com/microsoft/MoGe.git@' + 'a' * 40, 'flash_attn==2.8.3'])
        r = {'skip': ['gradio'], 'replace': {'git+https://github.com/openai/CLIP.git': 'git+https://github.com/openai/CLIP.git@' + 'b' * 40}, 'late': ['diso', 'flash-attn']}
        now, late, dropped = self.h.filter_requirements(text, r)
        self.assertEqual(now, ['numpy==1.26.4', 'git+https://github.com/openai/CLIP.git@' + 'b' * 40, 'MoGe @ git+https://github.com/microsoft/MoGe.git@' + 'a' * 40])
        self.assertEqual(late, ['./texture_baker/', 'diso', 'flash_attn==2.8.3'])
        self.assertIn('torch==2.5.1', dropped, "PyTorch's CUDA 12.8 build stays")
        self.assertIn('--extra-index-url https://mirrors.example/simple', dropped, 'only PyPI and PyTorch\'s own index')
        self.assertIn('nvidia-cuda-nvcc-cu12==12.1.105', dropped)

    def test_an_unpinned_git_requirement_is_refused(self):
        with self.assertRaises(self.h.Fail):
            self.h.filter_requirements('git+https://github.com/NVlabs/nvdiffrast.git', {})

    def test_every_runner_names_what_it_replaces_as_its_maker_wrote_it(self):
        repos = pathlib.Path(os.environ.get('HEARTH_FORGE_REPOS', '/nonexistent'))
        for rid, r in MODELS['runners'].items():
            for k, v in (r.get('replace') or {}).items():
                # a loose line pinned, or a pin that no longer works raised: the same package, a higher version
                raised = '==' in k and '==' in v and k.split('==')[0] == v.split('==')[0] and \
                    tuple(int(x) for x in v.split('==')[1].split('.')) > tuple(int(x) for x in k.split('==')[1].split('.'))
                # or a package that only comes as source swapped for its maker's own prebuilt build of the same version
                # (HY-World 2.0's cupy, which needs the CUDA toolkit to build: cupy-cuda12x)
                prebuilt = '==' in k and '==' in v and v.split('==')[0].startswith(k.split('==')[0] + '-cuda') and k.split('==')[1] == v.split('==')[1]
                self.assertTrue(k.split('@')[0].split('#')[0] in v or raised or prebuilt, '%s: %s → %s' % (rid, k, v))

    def test_what_it_builds_for(self):
        self.assertEqual(self.h.cuda_arch('12.8'), '12.0', "the RTX 5070's own sm_120")
        self.assertEqual(self.h.cuda_arch('12.9'), '12.0')
        self.assertEqual(self.h.cuda_arch('12.4'), '8.9+PTX', "an older toolkit: PTX the card's driver compiles")


class Runtime(unittest.TestCase):
    """Get installs the model's own code into ~/Hearth/Forge/runtimes/<runner> (no network: every program faked)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.h = helper(self.tmp)
        self.calls = []
        self.repo_files = {}
        h = self.h

        def fake(args, timeout=60, cwd=None, env=None):
            self.calls.append((list(args), cwd, dict(env or {})))
            a = list(args)
            if a[:2] == ['git', 'init']:
                os.makedirs(os.path.join(a[3], '.git'), exist_ok=True)
            if a[:1] == ['git'] and 'checkout' in a:
                root = a[2]
                for rel, text in self.repo_files.items():
                    os.makedirs(os.path.dirname(os.path.join(root, rel)), exist_ok=True)
                    open(os.path.join(root, rel), 'w').write(text)
            if a[:1] == ['git'] and 'rev-parse' in a:
                return 0, self.commit + '\n'
            if 'venv' in a:
                vp = a[-1]
                os.makedirs(os.path.join(vp, 'bin'), exist_ok=True)
                open(os.path.join(vp, 'bin', 'python'), 'w').close()
                if a[0].endswith('python3') and len(a) > 3:
                    pass
            if a[-1] == self.h.UV_PIN:
                open(os.path.join(os.path.dirname(a[0]), 'uv'), 'w').close()
            if a[-1] == '--version':
                return 0, 'Cuda compilation tools, release 12.8, V12.8.93'
            if 'show' in a:
                return 1, ''
            if '-c' in a and a[0].endswith('python') and 'import json, torch' in a[-1]:
                return 0, '{"torch": "2.7.1+cu128", "cuda": true, "gpu": "NVIDIA GeForce RTX 5070"}'
            return 0, ''
        h.cmd = fake
        self.have_nvcc = True
        from unittest import mock
        real_isfile = os.path.isfile
        for target, fn in (('shutil.which', lambda n: '/usr/bin/' + n if n == 'git' or (n in ('nvcc', 'g++') and self.have_nvcc) else None),
                           ('os.path.isfile', lambda p: (self.have_nvcc if p.endswith('/nvcc') else real_isfile(p)))):
            pt = mock.patch(target, fn)
            pt.start()
            self.addCleanup(pt.stop)

    def cat(self, rid, r):
        self.commit = r['commit']
        return {'runners': {rid: r}, 'models': []}

    def test_its_own_code_its_python_its_requirements_then_its_parts(self):
        r = {'name': 'SPAR3D', 'git': 'https://github.com/Stability-AI/stable-point-aware-3d.git', 'commit': 'f' * 40, 'python': '3.10',
             'requirements': ['requirements.txt'], 'replace': {'git+https://github.com/openai/CLIP.git': 'git+https://github.com/openai/CLIP.git@' + 'c' * 40},
             'late': ['natten==0.21.0'], 'build': ['uv_unwrapper'], 'env': {'ATTN_BACKEND': 'xformers'}}
        self.repo_files = {'requirements.txt': 'einops==0.7.0\ntorch==2.5.1\ngit+https://github.com/openai/CLIP.git\n./texture_baker/\n'}
        steps = []
        self.h.install_runner('spar3d', self.cat('spar3d', r), steps.append)
        d = os.path.join(self.h.RUNTIMES, 'spar3d')
        self.assertTrue(d.startswith(os.path.join(self.tmp, 'Forge', 'runtimes')), '~/Hearth/Forge/runtimes/<runner>')
        argv = [c[0] for c in self.calls]
        fetch = next(a for a in argv if 'fetch' in a)
        self.assertEqual(fetch[-1], 'f' * 40, 'its pinned commit')
        venv = next(a for a in argv if 'venv' in a and a[0].endswith('/uv'))
        self.assertEqual(venv[1:5], ['venv', '--seed', '--python', '3.10'])
        tor = next(a for a in argv if '--index-url' in a)
        self.assertEqual(tor[tor.index('--index-url') + 1], 'https://download.pytorch.org/whl/cu128')
        self.assertIn('torch==2.7.1', tor)
        pips = [a for a in argv if 'install' in a and a[0] == os.path.join(d, 'venv', 'bin', 'python')]
        self.assertTrue(all('-c' in a for a in pips), 'PyTorch kept by a constraint every time')
        req = open(os.path.join(d, 'requirements-hearth.txt')).read()
        self.assertEqual(req, 'einops==0.7.0\ngit+https://github.com/openai/CLIP.git@' + 'c' * 40 + '\n')
        late = [a for a in pips if '--no-build-isolation' in a]
        self.assertEqual([a[-1] for a in late], ['natten==0.21.0', './texture_baker', './uv_unwrapper'])
        env = next(c[2] for c in self.calls if c[0][-1] == 'natten==0.21.0')
        self.assertEqual((env['TORCH_CUDA_ARCH_LIST'], env['NATTEN_CUDA_ARCH'], env['ATTN_BACKEND']), ('12.0', '12.0', 'xformers'))
        ready = json.load(open(os.path.join(d, 'ready.json')))
        self.assertEqual((ready['commit'], ready['python'], ready['arch']), ('f' * 40, '3.10', '12.0'))
        self.assertTrue(self.h.runner_ready('spar3d', self.cat('spar3d', r)))
        self.assertTrue(any('PyTorch' in s for s in steps) and any('building' in s for s in steps), 'how far it is, shown while it gets')

    def test_a_part_with_no_prebuilt_wheel_offers_the_build_tools(self):
        # TripoSR's Get on the owner's RTX 5070 (Dec 20, 2026): all 1.7 GB of weights, then "it needs NVIDIA's CUDA
        # toolkit (nvcc) on this PC first", a dead end. Now a part with no prebuilt wheel says so with a fix.
        self.have_nvcc = False
        r = {'name': 'TRELLIS.2', 'git': 'https://github.com/microsoft/TRELLIS.2.git', 'commit': 'e' * 40, 'python': '3.10', 'late': ['git+https://x/y.git@' + 'a' * 40]}
        with self.assertRaises(self.h.Fail) as e:
            self.h.install_runner('trellis2', self.cat('trellis2', r), lambda s: None)
        self.assertIn('build tools', str(e.exception))
        self.assertEqual(e.exception.fix, {'kind': 'buildTools'}, 'a button that fixes it (red flag 20)')
        self.assertIn('y', str(e.exception), 'names the part')
        with self.assertRaises(self.h.Fail) as e:
            self.h.runner_preflight('trellis2', self.cat('trellis2', r))
        self.assertEqual(e.exception.fix, {'kind': 'buildTools'})

    def wheel(self, rid, name):
        data = ('a wheel: %s' % name).encode()
        d = os.path.join(self.h.runner_dir(rid), 'prebuilt')
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, name), 'wb').write(data)
        return {'url': 'https://github.com/Dragongamer9/hearth-os/releases/download/forge-parts/' + name, 'sha256': hashlib.sha256(data).hexdigest()}

    def test_a_runner_with_prebuilt_wheels_never_asks_for_nvcc(self):
        # the owner's PC has no CUDA toolkit and no C++ compiler: every part comes prebuilt, nothing is compiled
        self.have_nvcc = False
        late = 'git+https://github.com/tatsy/torchmcubes.git@' + 'b' * 40
        r = {'name': 'TripoSR (tsr)', 'git': 'https://github.com/VAST-AI-Research/TripoSR.git', 'commit': 'a' * 40, 'python': '3.10',
             'requirements': ['requirements.txt'], 'late': [late], 'build': ['uv_unwrapper'],
             'wheels': [dict(self.wheel('triposr', 'torchmcubes-0.1.0-cp310-cp310-linux_x86_64.whl'), name='torchmcubes', **{'for': [late]}),
                        dict(self.wheel('triposr', 'texture_baker-0.0.1-1t-cp310-cp310-linux_x86_64.whl'), name='texture_baker', **{'for': ['./texture_baker/']}),
                        dict(self.wheel('triposr', 'uv_unwrapper-0.0.1-1t-cp310-cp310-linux_x86_64.whl'), name='uv_unwrapper', **{'for': ['uv_unwrapper']}),
                        dict(self.wheel('triposr', 'diso-0.1.4-cp310-cp310-linux_x86_64.whl'), name='diso')]}
        self.repo_files = {'requirements.txt': 'trimesh\ndiso==0.1.4\n./texture_baker/\n'}
        self.h.runner_preflight('triposr', self.cat('triposr', r))
        self.h.install_runner('triposr', self.cat('triposr', r), lambda s: None)
        argv = [c[0] for c in self.calls]
        self.assertFalse([a for a in argv if '--version' in a and a[0].endswith('nvcc')], 'nvcc never asked for')
        self.assertFalse([a for a in argv if '--no-build-isolation' in a], 'nothing built on the PC')
        got = [a[-1].rsplit('/', 1)[-1] for a in argv if 'install' in a and a[-1].endswith('.whl')]
        self.assertEqual(sorted(got), sorted(x['url'].rsplit('/', 1)[-1] for x in r['wheels']), 'each prebuilt wheel installed')
        req = open(os.path.join(self.h.runner_dir('triposr'), 'requirements-hearth.txt')).read()
        self.assertEqual(req, 'trimesh\n', "what a wheel stands in for isn't installed from the maker's list")
        self.assertTrue(self.h.runner_ready('triposr', self.cat('triposr', r)))

    def test_a_wheel_that_isnt_the_file_hearth_built_is_refused(self):
        self.have_nvcc = False
        w = self.wheel('triposr', 'torchmcubes-0.1.0-cp310-cp310-linux_x86_64.whl')
        r = {'name': 'TripoSR (tsr)', 'git': 'https://github.com/VAST-AI-Research/TripoSR.git', 'commit': 'a' * 40, 'python': '3.10',
             'late': ['git+https://x/torchmcubes.git@' + 'b' * 40], 'wheels': [dict(w, name='torchmcubes', sha256='0' * 64, **{'for': ['git+https://x/torchmcubes.git@' + 'b' * 40]})]}
        import urllib.request
        from unittest import mock
        with mock.patch.object(self.h.urllib.request, 'urlopen', side_effect=lambda *a, **k: __import__('io').BytesIO(b'something else')):
            with self.assertRaises(self.h.Fail) as e:
                self.h.install_runner('triposr', self.cat('triposr', r), lambda s: None)
        self.assertIn('SHA-256', str(e.exception))

    def test_torch_hub_repos_pinned_in_the_runtime(self):
        r = {'name': 'Hi3DGen', 'git': 'https://github.com/Stable-X/Hi3DGen.git', 'commit': 'd' * 40, 'python': '3.10',
             'hub': [{'repo': 'hugoycj/StableNormal', 'commit': 'd' * 40}]}
        self.h.install_runner('hi3dgen', self.cat('hi3dgen', r), lambda s: None)
        hd = os.path.join(self.h.RUNTIMES, 'hi3dgen', 'torch', 'hub', 'hugoycj_StableNormal_main')
        self.assertTrue(os.path.isdir(hd), "torch.hub finds it there (TORCH_HOME is the runtime's own)")
        self.assertIn(['git', '-C', hd + '.new', 'fetch', '-q', '--depth', '1', 'https://github.com/hugoycj/StableNormal.git', 'd' * 40], [c[0] for c in self.calls])


class FakeCtx:
    """What hearth-forge.py hands a runner, with its command line and its files faked."""

    class Fail(Exception):
        pass

    def __init__(self, tmp, model, vram=12.0, detail='high', **ask):
        self.d = tmp
        self.work = os.path.join(tmp, '.work')
        os.makedirs(self.work, exist_ok=True)
        self.m = next(m for m in MODELS['models'] if m['id'] == model)
        self.run = self.m.get('run') or {}
        self.ask = dict({'mode': 'photo', 'textures': 'pbr', 'detail': detail}, **ask)
        self.src = os.path.join(tmp, 'src')
        self.py = '/rt/venv/bin/python'
        self.bin = '/rt/venv/bin'
        self.seed, self.detail = 71204, detail
        self.res, self.steps = {'draft': (192, 20), 'good': (256, 30), 'high': (320, 40), 'highest': (384, 50)}[detail]
        self.tex, self.tsize, self.vram = self.ask['textures'], 2048, vram
        self.photo = os.path.join(tmp, 'photo.png')
        open(self.photo, 'wb').write(b'png')
        self.photos = [self.photo]
        self.words = self.ask.get('words', '')
        self.out = os.path.join(tmp, 'model.glb')
        self.coarse = os.path.join(tmp, 'coarse.glb') if ask.get('coarse') else ''
        self.timing, self.stages, self.calls, self.outputs = {}, [], [], {}

    def stage(self, s, pct):
        self.stages.append(s)

    def snapshot(self, repo):
        return '/hub/' + repo

    def links(self, mapping, folder):
        base = folder if os.path.isabs(folder) else os.path.join(self.work, folder)
        self.linked = dict(getattr(self, 'linked', {}), **{os.path.join(base, k): v for k, v in mapping.items()})
        return base

    def cli(self, argv, cwd=None, env=None, timeout=0):
        self.calls.append((argv, cwd, env))
        for p, data in self.outputs.items():
            os.makedirs(os.path.dirname(p), exist_ok=True)
            open(p, 'wb').write(data)

    def cutout(self, remover=None):
        open(os.path.join(self.d, 'photo-cut.png'), 'wb').write(b'cut')
        return FakeImage()


class FakeImage:
    def convert(self, mode):
        return self

    def save(self, p):
        open(p, 'wb').write(b'img')


class Rec:
    """Any class or function of a model's own code: it remembers how it was made and called."""
    log = []

    def __init__(self, name, ret=None):
        self.name, self.ret = name, ret

    def __call__(self, *a, **k):
        Rec.log.append((self.name, a, k))
        return self.ret(*a, **k) if callable(self.ret) else self.ret

    def __getattr__(self, attr):
        if attr.startswith('__'):
            raise AttributeError(attr)
        return Rec('%s.%s' % (self.name, attr))


class FakeMesh:
    def __init__(self):
        self.exported = []

    def export(self, p, **k):
        self.exported.append(p)
        open(p, 'wb').write(b'glTF')


def fake_modules(**mods):
    """sys.modules entries for a model's own packages (and torch, PIL), each a module whose names are Recs."""
    import types
    out = {}
    for name, attrs in mods.items():
        m = types.ModuleType(name)
        m.__path__ = []
        for k, v in (attrs or {}).items():
            setattr(m, k, v)
        out[name] = m
    torch = types.ModuleType('torch')
    torch.Generator = lambda device='cpu': Rec('Generator', lambda *a, **k: 'gen')(device) and type('G', (), {'manual_seed': lambda self, s: 'gen-%d' % s})()
    torch.float16 = 'fp16'
    torch.cuda = type('C', (), {'is_available': staticmethod(lambda: True), 'empty_cache': staticmethod(lambda: None)})
    torch.hub = type('H', (), {'get_dir': staticmethod(lambda: '/rt/torch/hub'), 'load': staticmethod(Rec('torch.hub.load', lambda *a, **k: Rec('normal', lambda *a, **k: FakeImage())))})
    out.setdefault('torch', torch)
    pil = types.ModuleType('PIL')
    pil.Image = type('I', (), {'open': staticmethod(lambda p: FakeImage())})
    out.setdefault('PIL', pil)
    return out


class Runners(unittest.TestCase):
    """Each model's own code, called as its README says, with its low-memory settings on 12 GB (and not on a big card),
    its outputs kept the same way (model.glb, splat.ply). Fakes stand in for the models; real making needs the PC."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.fr = runners_module()
        Rec.log = []

    def run_with(self, ctx, mods):
        from unittest import mock
        with mock.patch.dict(sys.modules, mods):
            return self.fr.make(ctx)

    def calls(self, name):
        return [c for c in Rec.log if c[0] == name]

    # -- command-line runners: the exact command, its offload flags, what it made kept

    def test_spar3d(self):
        for vram, low in ((12.0, True), (24.0, False)):
            c = FakeCtx(tempfile.mkdtemp(), 'spar3d', vram=vram)
            c.outputs = {os.path.join(c.work, 'spar3d', '0', 'mesh.glb'): b'glTF'}
            res = self.run_with(c, {})
            argv = c.calls[0][0]
            self.assertEqual(argv[:3], [c.py, os.path.join(c.src, 'run.py'), c.photo])
            self.assertEqual(argv[argv.index('--pretrained-model') + 1], '/hub/stabilityai/stable-point-aware-3d')
            self.assertEqual('--low-vram-mode' in argv, low, "Stability's ~7 GB low-memory mode on 12 GB")
            self.assertTrue(os.path.isfile(c.out) and res['mesh'] and not res['shapeOnly'])

    def test_pixal3d(self):
        c = FakeCtx(self.tmp, 'pixal3d')
        c.outputs = {os.path.join(c.work, 'pixal3d.glb'): b'glTF'}
        self.run_with(c, {})
        argv = c.calls[0][0]
        self.assertEqual(argv[1], os.path.join(c.src, 'inference.py'))
        self.assertEqual(argv[argv.index('--model_path') + 1], '/hub/TencentARC/Pixal3D')
        self.assertIn('--low_vram', argv)
        self.assertEqual(argv[argv.index('--resolution') + 1], '1024')
        self.assertTrue(os.path.isfile(c.out))

    def test_hi3d_refines_another_models_shape(self):
        c = FakeCtx(self.tmp, 'hi3d', coarse=True)
        c.outputs = {os.path.join(c.work, 'hi3d.glb'): b'glTF'}
        res = self.run_with(c, {})
        argv = c.calls[0][0]
        self.assertEqual(argv[1], os.path.join(c.src, 'demo', 'refine_mesh.py'))
        self.assertEqual(argv[argv.index('--coarse-mesh') + 1], c.coarse)
        self.assertEqual(argv[argv.index('--model') + 1], '/hub/hi3d-official/Hi3Dv1.0')
        for f in ('--local-files-only', '--sequential-cpu-offload', '--remove-background'):
            self.assertIn(f, argv)
        self.assertEqual(argv[argv.index('--dino-model') + 1], '/hub/facebook/dinov2-large')
        self.assertTrue(res['shapeOnly'])
        c2 = FakeCtx(tempfile.mkdtemp(), 'hi3d')
        with self.assertRaises(FakeCtx.Fail):
            self.run_with(c2, {})

    def test_ultrashape(self):
        c = FakeCtx(self.tmp, 'ultrashape', coarse=True)
        snap = os.path.join(self.tmp, 'snap')
        os.makedirs(snap)
        open(os.path.join(snap, 'ultrashape_v1.pt'), 'w').close()
        c.snapshot = lambda repo: snap
        c.outputs = {os.path.join(c.work, 'ultrashape', 'photo_refined.glb'): b'glTF'}
        self.run_with(c, {})
        argv = c.calls[0][0]
        self.assertEqual(argv[1], os.path.join(c.src, 'scripts', 'infer_dit_refine.py'))
        self.assertEqual(argv[argv.index('--ckpt') + 1], os.path.join(snap, 'ultrashape_v1.pt'))
        self.assertEqual(argv[argv.index('--mesh') + 1], c.coarse)
        for f, v in (('--num_latents', '8192'), ('--chunk_size', '2048')):
            self.assertEqual(argv[argv.index(f) + 1], v, 'its README\'s low-VRAM settings')
        self.assertIn('--low_vram', argv)
        self.assertTrue(os.path.isfile(c.out))

    def test_lyra2_two_steps_with_its_offload(self):
        c = FakeCtx(self.tmp, 'lyra-2')
        c.outputs = {os.path.join(c.work, 'zoomgs', 'videos', '0.mp4'): b'mp4', os.path.join(c.work, 'recon', 'reconstructed_scene.ply'): b'ply'}
        res = self.run_with(c, {})
        a1, a2 = c.calls[0][0], c.calls[1][0]
        self.assertEqual(a1[1:3], ['-m', 'lyra_2._src.inference.lyra2_zoomgs_inference'])
        for f in ('--offload', '--offload_when_prompt', '--offload_da3_diffusion', '--use_dmd'):
            self.assertIn(f, a1)
        self.assertEqual(a1[a1.index('--checkpoint_dir') + 1], '/hub/nvidia/Lyra-2.0/checkpoints/model')
        self.assertEqual(a2[1:3], ['-m', 'lyra_2._src.inference.vipe_da3_gs_recon'])
        self.assertEqual(c.calls[0][2]['PYTHONPATH'], c.src)
        self.assertTrue(res['splat'] and os.path.isfile(os.path.join(c.d, 'splat.ply')) and not res['mesh'], 'its splat kept; the service makes its mesh')
        c2 = FakeCtx(tempfile.mkdtemp(), 'lyra-2', vram=80.0)
        c2.outputs = c.outputs and {os.path.join(c2.work, 'zoomgs', 'videos', '0.mp4'): b'mp4', os.path.join(c2.work, 'recon', 'reconstructed_scene.ply'): b'ply'}
        self.run_with(c2, {})
        self.assertNotIn('--offload', c2.calls[0][0])

    def test_sharp(self):
        c = FakeCtx(self.tmp, 'sharp')
        snap = os.path.join(self.tmp, 'snap')
        os.makedirs(snap)
        open(os.path.join(snap, 'sharp_2572gikvuh.pt'), 'w').close()
        c.snapshot = lambda repo: snap
        c.outputs = {os.path.join(c.work, 'sharp', 'view-00.ply'): b'ply'}
        res = self.run_with(c, {})
        argv = c.calls[0][0]
        self.assertEqual(argv[:2], ['/rt/venv/bin/sharp', 'predict'])
        self.assertEqual(argv[argv.index('-c') + 1], os.path.join(snap, 'sharp_2572gikvuh.pt'))
        self.assertEqual(argv[argv.index('--device') + 1], 'cuda')
        self.assertTrue(os.path.isfile(os.path.join(c.work, 'input', 'view-00.png')))
        self.assertTrue(res['splat'])

    # -- Python-API runners: the maker's own classes, its low-memory switches

    def test_hunyuan3d_2_1_shape_with_its_offload(self):
        pipe = Rec('pipe', lambda *a, **k: [FakeMesh()])
        P = Rec('Hunyuan3DDiTFlowMatchingPipeline')
        P.from_pretrained = Rec('from_pretrained', lambda *a, **k: pipe)
        pipe.enable_model_cpu_offload = Rec('offload')
        c = FakeCtx(self.tmp, 'hunyuan3d-2.1')
        res = self.run_with(c, fake_modules(**{'hy3dshape': {}, 'hy3dshape.rembg': {'BackgroundRemover': Rec('BR')}, 'hy3dshape.pipelines': {'Hunyuan3DDiTFlowMatchingPipeline': P}}))
        fp = self.calls('from_pretrained')[0]
        self.assertEqual(fp[1], ('tencent/Hunyuan3D-2.1',))
        self.assertEqual(fp[2]['subfolder'], 'hunyuan3d-dit-v2-1')
        self.assertTrue(self.calls('offload'), 'its model offload on a card under 16 GB')
        call = self.calls('pipe')[0][2]
        self.assertEqual((call['octree_resolution'], call['num_inference_steps']), (320, 40))
        self.assertTrue(res['shapeOnly'], 'Hunyuan3D 2.0 paints it')
        self.assertEqual(c.linked[os.path.join(c.work, 'hy3dgen', 'tencent/Hunyuan3D-2.1')], '/hub/tencent/Hunyuan3D-2.1')
        self.assertTrue(os.path.isfile(c.out))

    def test_trellis2_1024_with_its_low_vram(self):
        mesh = Rec('mesh')
        pipe = Rec('pipe')
        pipe.run = Rec('run', lambda *a, **k: [mesh])
        P = Rec('Trellis2ImageTo3DPipeline')
        P.from_pretrained = Rec('from_pretrained', lambda *a, **k: pipe)
        glb = FakeMesh()
        ov = fake_modules(o_voxel={'postprocess': type('PP', (), {'to_glb': staticmethod(Rec('to_glb', lambda *a, **k: glb))})})['o_voxel']
        c = FakeCtx(self.tmp, 'trellis-2')
        self.run_with(c, dict(fake_modules(**{'trellis2': {}, 'trellis2.pipelines': {'Trellis2ImageTo3DPipeline': P}}), o_voxel=ov))
        self.assertEqual(self.calls('run')[0][2]['pipeline_type'], '1024', "the board's \"Fits at 1024 only\"")
        self.assertIs(pipe.__dict__.get('low_vram'), True)
        self.assertEqual(self.calls('to_glb')[0][2]['texture_size'], 2048)
        self.assertEqual(glb.exported, [c.out])

    def test_trellis_from_words_photo_and_its_splat(self):
        out = {'gaussian': [Rec('g')], 'mesh': [Rec('m')]}
        out['gaussian'][0].save_ply = lambda p: open(p, 'wb').write(b'ply')
        img_pipe, txt_pipe = Rec('img'), Rec('txt')
        img_pipe.run = Rec('img.run', lambda *a, **k: out)
        txt_pipe.run = Rec('txt.run', lambda *a, **k: out)
        I, T = Rec('I'), Rec('T')
        I.from_pretrained = Rec('I.from', lambda *a, **k: img_pipe)
        T.from_pretrained = Rec('T.from', lambda *a, **k: txt_pipe)
        glb = FakeMesh()
        mods = fake_modules(**{'trellis': {}, 'trellis.pipelines': {'TrellisImageTo3DPipeline': I, 'TrellisTextTo3DPipeline': T},
                               'trellis.utils': {'postprocessing_utils': type('U', (), {'to_glb': staticmethod(lambda *a, **k: glb)})}})
        c = FakeCtx(self.tmp, 'trellis')
        res = self.run_with(c, mods)
        self.assertEqual(self.calls('I.from')[0][1], ('/hub/microsoft/TRELLIS-image-large',))
        self.assertEqual(self.calls('img.run')[0][2]['formats'], ['gaussian', 'mesh'], 'no radiance field: within 12 GB')
        self.assertTrue(res['splat'] and os.path.isfile(os.path.join(c.d, 'splat.ply')))
        c2 = FakeCtx(tempfile.mkdtemp(), 'trellis', mode='words', words='a dented knight\'s helmet')
        os.unlink(c2.photo)
        self.run_with(c2, mods)
        self.assertEqual(self.calls('txt.run')[0][1], ("a dented knight's helmet",), 'its own words → 3D')

    def test_step1x3d_offload_on_12_gb_its_own_textures_on_27(self):
        geo = Rec('geo', lambda *a, **k: type('O', (), {'mesh': [FakeMesh()]})())
        geo.enable_model_cpu_offload = Rec('geo.offload')
        geo.to = Rec('geo.to', lambda *a: geo)
        G = Rec('G')
        G.from_pretrained = Rec('G.from', lambda *a, **k: geo)
        tex = Rec('tex', lambda *a, **k: FakeMesh())
        T = Rec('T')
        T.from_pretrained = Rec('T.from', lambda *a, **k: tex)
        mods = fake_modules(**{'step1x3d_geometry': {}, 'step1x3d_geometry.models': {}, 'step1x3d_geometry.models.pipelines': {},
                               'step1x3d_geometry.models.pipelines.pipeline': {'Step1X3DGeometryPipeline': G},
                               'step1x3d_geometry.models.pipelines.pipeline_utils': {'reduce_face': lambda m: m, 'remove_degenerate_face': lambda m: m},
                               'step1x3d_texture': {}, 'step1x3d_texture.pipelines': {}, 'step1x3d_texture.pipelines.step1x_3d_texture_synthesis_pipeline': {'Step1X3DTexturePipeline': T}})
        c = FakeCtx(self.tmp, 'step1x-3d', vram=12.0)
        res = self.run_with(c, mods)
        self.assertEqual(self.calls('G.from')[0][2]['subfolder'], 'Step1X-3D-Geometry-1300m')
        self.assertTrue(self.calls('geo.offload'), "its geometry pipeline's own offload on 12 GB")
        self.assertFalse(self.calls('T.from'), 'its 27 GB texturing isn\'t tried on 12 GB')
        self.assertTrue(res['shapeOnly'] and '27 GB' in res['note'])
        Rec.log = []
        c2 = FakeCtx(tempfile.mkdtemp(), 'step1x-3d', vram=48.0)
        res2 = self.run_with(c2, mods)
        self.assertTrue(self.calls('geo.to') and self.calls('T.from') and not res2['shapeOnly'])

    def test_triposg(self):
        pipe = Rec('pipe')
        pipe.to = Rec('to', lambda *a: pipe)
        P = Rec('P')
        P.from_pretrained = Rec('P.from', lambda *a, **k: pipe)
        rmbg = Rec('rmbg')
        rmbg.to = Rec('rmbg.to', lambda *a: rmbg)
        B = Rec('B')
        B.from_pretrained = Rec('B.from', lambda *a, **k: rmbg)
        mods = fake_modules(**{'triposg': {}, 'triposg.pipelines': {}, 'triposg.pipelines.pipeline_triposg': {'TripoSGPipeline': P}, 'briarmbg': {'BriaRMBG': B},
                               'inference_triposg': {'run_triposg': Rec('run_triposg', lambda *a, **k: FakeMesh())}})
        c = FakeCtx(self.tmp, 'triposg')
        res = self.run_with(c, mods)
        self.assertEqual(self.calls('P.from')[0][1], ('/hub/VAST-AI/TripoSG',))
        self.assertEqual(self.calls('B.from')[0][1], ('/hub/briaai/RMBG-1.4',))
        self.assertEqual(self.calls('run_triposg')[0][2]['seed'], 71204)
        self.assertTrue(res['shapeOnly'])

    def test_direct3d_s2_at_512_on_12_gb(self):
        pipe = Rec('pipe', lambda *a, **k: {'mesh': FakeMesh()})
        pipe.to = Rec('to')
        P = Rec('P')
        P.from_pretrained = Rec('P.from', lambda *a, **k: pipe)
        mods = fake_modules(**{'direct3d_s2': {}, 'direct3d_s2.pipeline': {'Direct3DS2Pipeline': P}})
        for vram, sdf in ((12.0, 512), (32.0, 1024)):
            Rec.log = []
            c = FakeCtx(tempfile.mkdtemp(), 'direct3d-s2', vram=vram)
            self.run_with(c, mods)
            self.assertEqual(self.calls('P.from')[0][1], ('/hub/wushuang98/Direct3D-S2/direct3d-s2-v-1-1',))
            self.assertEqual(self.calls('pipe')[0][2]['sdf_resolution'], sdf)

    def test_hi3dgen_normals_then_its_shape(self):
        m = Rec('m')
        m.to_trimesh = lambda **k: FakeMesh()
        pipe = Rec('pipe')
        pipe.run = Rec('run', lambda *a, **k: {'mesh': [m]})
        pipe.preprocess_image = Rec('pre', lambda *a, **k: FakeImage())
        P = Rec('P')
        P.from_pretrained = Rec('P.from', lambda *a, **k: pipe)
        c = FakeCtx(self.tmp, 'hi3dgen')
        res = self.run_with(c, fake_modules(**{'hi3dgen': {}, 'hi3dgen.pipelines': {'Hi3DGenPipeline': P}}))
        hub = self.calls('torch.hub.load')[0]
        self.assertEqual(hub[1][:2], ('/rt/torch/hub/hugoycj_StableNormal_main', 'StableNormal_turbo'))
        self.assertEqual(hub[2]['source'], 'local', 'StableNormal at its pinned commit, never fetched')
        self.assertEqual(self.calls('P.from')[0][1], (os.path.join(c.work, 'weights', 'trellis-normal-v0-1'),))
        self.assertTrue(res['shapeOnly'] and os.path.isfile(c.out))

    def test_sam_3d_objects_mask_from_the_cutout(self):
        class Arr:
            def __init__(self):
                self.shape = (2, 2, 4)

            def __getitem__(self, k):
                return Arr()

            def __gt__(self, o):
                return 'mask'
        np = type('np', (), {'array': staticmethod(lambda x: Arr())})
        gs = Rec('gs')
        gs.save_ply = lambda p: open(p, 'wb').write(b'ply')
        inf = Rec('inf', lambda *a, **k: {'gs': gs, 'glb': FakeMesh()})
        mods = fake_modules(inference={'Inference': Rec('Inference', lambda *a, **k: inf)}, numpy={'array': np.array})
        c = FakeCtx(self.tmp, 'sam-3d-objects')
        res = self.run_with(c, mods)
        self.assertEqual(self.calls('Inference')[0][1], (os.path.join(c.src, 'checkpoints', 'hf', 'pipeline.yaml'),))
        self.assertEqual(c.linked[os.path.join(c.src, 'checkpoints', 'hf')], '/hub/facebook/sam-3d-objects/checkpoints')
        self.assertEqual(self.calls('inf')[0][1][1], 'mask')
        self.assertTrue(res['splat'] and res['mesh'])

    def test_sam_3d_body_people_upright(self):
        import types
        tm = types.ModuleType('trimesh')
        tm.Trimesh = Rec('Trimesh', lambda *a, **k: FakeMesh())
        tm.util = type('U', (), {'concatenate': staticmethod(lambda ms: ms[0])})

        class V(list):
            def __add__(self, o):
                return V(a + b for a, b in zip(self, o))

            def __mul__(self, o):
                return V(a * b for a, b in zip(self, o))
        np = types.ModuleType('numpy')
        np.array = lambda x: V(x)
        np.asarray = lambda x: V(x)
        est = Rec('est')
        est.process_one_image = Rec('process', lambda *a, **k: [{'pred_vertices': [1.0, 2.0, 3.0], 'pred_cam_t': [0.0, 0.0, 1.0]}])
        est.faces = 'faces'
        mods = fake_modules(**{'sam_3d_body': {'load_sam_3d_body': Rec('load', lambda *a, **k: ('model', 'cfg')), 'SAM3DBodyEstimator': Rec('Est', lambda *a, **k: est)},
                               'tools': {}, 'tools.build_detector': {'HumanDetector': Rec('Det')}, 'tools.build_fov_estimator': {'FOVEstimator': Rec('Fov')}})
        mods.update(trimesh=tm, numpy=np)
        c = FakeCtx(self.tmp, 'sam-3d-body')
        res = self.run_with(c, mods)
        self.assertEqual(self.calls('load')[0][1], ('/hub/facebook/sam-3d-body-dinov3/model.ckpt',))
        self.assertEqual(self.calls('Fov')[0][2]['path'], '/hub/Ruicheng/moge-2-vitl-normal')
        self.assertEqual(list(self.calls('Trimesh')[0][1][0]), [1.0, -2.0, -4.0], 'turned upright')
        self.assertEqual(res['note'], '1 person')

    def test_triposplat_its_splat(self):
        g = Rec('g')
        g.save_ply = lambda p: open(p, 'wb').write(b'ply')
        pipe = Rec('pipe')
        pipe.run = Rec('run', lambda *a, **k: (g, FakeImage()))
        c = FakeCtx(self.tmp, 'triposplat')
        res = self.run_with(c, fake_modules(triposplat={'TripoSplatPipeline': Rec('TP', lambda *a, **k: pipe)}))
        self.assertEqual(self.calls('TP')[0][2]['ckpt_path'], '/hub/VAST-AI/TripoSplat/diffusion_models/triposplat_fp16.safetensors')
        self.assertEqual(self.calls('run')[0][2]['num_gaussians'], 131072)
        self.assertTrue(res['splat'] and not res['mesh'])

    def test_hy_world_worldmirror_in_bf16(self):
        world = os.path.join(self.tmp, 'world-out')
        os.makedirs(world)
        open(os.path.join(world, 'gaussians.ply'), 'wb').write(b'ply')
        pipe = Rec('pipe', lambda *a, **k: world)
        W = Rec('W')
        W.from_pretrained = Rec('W.from', lambda *a, **k: pipe)
        c = FakeCtx(self.tmp, 'hy-world-2')
        res = self.run_with(c, fake_modules(**{'hyworld2': {}, 'hyworld2.worldrecon': {}, 'hyworld2.worldrecon.pipeline': {'WorldMirrorPipeline': W}}))
        k = self.calls('W.from')[0][2]
        self.assertEqual((k['subfolder'], k['enable_bf16']), ('HY-WorldMirror-2.0', True))
        self.assertEqual(self.calls('pipe')[0][2]['target_size'], 700, 'a smaller inference size on 12 GB')
        self.assertTrue(res['splat'])

    def test_a_mesh_file_of_another_kind_becomes_a_glb(self):
        import types
        tm = types.ModuleType('trimesh')
        tm.load = Rec('load', lambda *a, **k: FakeMesh())
        c = FakeCtx(self.tmp, 'trellis')
        obj = os.path.join(self.tmp, 'x.obj')
        open(obj, 'w').close()
        from unittest import mock
        with mock.patch.dict(sys.modules, {'trimesh': tm}):
            res = self.fr.finish(c, {'mesh': obj})
        self.assertEqual(self.calls('load')[0][2], {'force': 'mesh'})
        self.assertTrue(os.path.isfile(c.out) and res['mesh'])
        with self.assertRaises(FakeCtx.Fail):
            self.fr.finish(c, {})


def splat_ply(path, pts, ascii=False):
    """A Gaussian splat as the makers save it (x y z, nx ny nz, f_dc_0..2, opacity, scale, rot)."""
    props = ['x', 'y', 'z', 'nx', 'ny', 'nz', 'f_dc_0', 'f_dc_1', 'f_dc_2', 'opacity', 'scale_0', 'scale_1', 'scale_2', 'rot_0', 'rot_1', 'rot_2', 'rot_3']
    head = 'ply\nformat %s 1.0\nelement vertex %d\n%send_header\n' % ('ascii' if ascii else 'binary_little_endian', len(pts), ''.join('property float %s\n' % p for p in props))
    with open(path, 'wb') as f:
        f.write(head.encode())
        for x, y, z, op in pts:
            row = (x, y, z, 0, 0, 0, (1.0 - 0.5) / 0.28209479177387814, (0.2 - 0.5) / 0.28209479177387814, (0.1 - 0.5) / 0.28209479177387814, op, -5, -5, -5, 1, 0, 0, 0)
            f.write((' '.join('%g' % v for v in row) + '\n').encode() if ascii else struct.pack('<17f', *row))


class Splats(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.h = helper(self.tmp)

    def cube(self, n=24, op=4.0):
        return [(i / n, j / n, k / n, op) for i in range(n) for j in range(n) for k in range(n)]

    def test_its_points_and_colours(self):
        for ascii in (False, True):
            p = os.path.join(self.tmp, 'a.ply')
            splat_ply(p, [(1, 2, 3, 4.0), (4, 5, 6, -4.0)], ascii)
            pts = self.h.ply_points(p)
            self.assertEqual([round(v, 3) for v in pts[0][:6]], [1, 2, 3, 1.0, 0.2, 0.1], 'its colour from the SH DC term')
            self.assertGreater(pts[0][6], 0.95)
            self.assertLess(pts[1][6], 0.05, 'opacity from its logit')

    def test_a_mesh_from_a_splat(self):
        p, g = os.path.join(self.tmp, 'splat.ply'), os.path.join(self.tmp, 'model.glb')
        splat_ply(p, self.cube() + [(9, 9, 9, -6.0)] * 50)
        n = self.h.splat_to_mesh(p, g, up='y', detail='draft')
        self.assertGreater(n, 100)
        js, bn = self.h.glb_read(g)
        self.assertIn('COLOR_0', js['meshes'][0]['primitives'][0]['attributes'], 'the splat\'s colours on the mesh')
        os.makedirs(os.path.join(self.tmp, 'm'))
        shutil.copyfile(g, os.path.join(self.tmp, 'm', 'model.glb'))
        shutil.copyfile(p, os.path.join(self.tmp, 'm', 'splat.ply'))
        self.h.make_preview(os.path.join(self.tmp, 'm'))
        st = json.load(open(os.path.join(self.tmp, 'm', 'stats.json')))
        self.assertTrue(st['closed'], 'a closed mesh: it prints solid')
        self.assertTrue(st['splat'])
        self.assertLess(max(st['size']), 1.2, 'the see-through points (opacity under 0.3) left out')
        pv = json.load(open(os.path.join(self.tmp, 'm', 'preview.json')))
        self.assertEqual(len(pv['s']) // 3, len(pv['sc']) // 3)
        self.assertEqual(pv['sc'][:3], [255, 51, 25], 'the Splat view: its own points and colours')

    def test_a_camera_frame_splat_turned_upright(self):
        p, g = os.path.join(self.tmp, 'splat.ply'), os.path.join(self.tmp, 'model.glb')
        splat_ply(p, [(x, y * 3, z, 4.0) for x, y, z, _ in self.cube(12)])
        self.h.splat_to_mesh(p, g, up='-y', detail='draft')
        js, bn = self.h.glb_read(g)
        a = js['accessors'][0]
        self.assertLess(a['max'][1], 0.3, 'y down in the camera frame: turned the right way up')


class MakeFlow(unittest.TestCase):
    """The service's part of making (run_one) with the model's own program faked: a size check, a refiner's first
    shape, a splat's mesh, Hunyuan3D 2.0 painting a shape-only model."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.h = helper(self.tmp)
        self.h.installed = lambda m, lk=None: True
        self.h.ready_to_make = lambda m, cat, lk=None: True
        self.h.picture_from_words = lambda *a, **k: None
        self.spawned = []

    def job(self, model, **ask):
        d = os.path.join(self.h.FORGE, model + '-job')
        os.makedirs(d)
        open(os.path.join(d, 'photo.png'), 'wb').write(b'png')
        json.dump(dict({'model': model, 'mode': 'photo', 'textures': 'pbr', 'detail': 'draft', 'photos': ['photo.png']}, **ask), open(os.path.join(d, 'ask.json'), 'w'))
        return d

    def fake(self, outputs):
        def spawn(d, rid, args, cat, log='log.txt'):
            self.spawned.append((rid, args))
            for name, how in outputs.get(args[0] + (':' + args[args.index('--out') + 1] if '--out' in args else ''), {}).items():
                how(os.path.join(d, name))
            return 0
        self.h.spawn = spawn

    def test_a_card_too_small_says_so(self):
        os.environ['HEARTH_FORGE_VRAM'] = '12.8'
        try:
            d = self.job('sam-3d-objects')
            self.h.run_one(d)
        finally:
            del os.environ['HEARTH_FORGE_VRAM']
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertFalse(done['ok'])
        self.assertIn('32 GB', done['error'])
        self.assertIn('bigger PC', done['error'], 'made on a bigger PC of yours over Hearth Link')

    def test_a_splat_made_kept_and_given_a_mesh(self):
        os.environ['HEARTH_FORGE_VRAM'] = '12.8'
        try:
            d = self.job('sharp')
            self.fake({'run': {'splat.ply': lambda p: splat_ply(p, [(i / 10, j / 10, k / 10, 4.0) for i in range(10) for j in range(10) for k in range(10)]),
                               'result.json': lambda p: json.dump({'mesh': False, 'splat': True, 'shapeOnly': False}, open(p, 'w'))}})
            self.h.run_one(d)
        finally:
            del os.environ['HEARTH_FORGE_VRAM']
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertTrue(done['ok'], done)
        self.assertTrue(os.path.isfile(os.path.join(d, 'model.glb')) and os.path.isfile(os.path.join(d, 'splat.ply')))
        self.assertTrue(json.load(open(os.path.join(d, 'stats.json')))['meshFromSplat'])
        self.assertEqual(self.spawned, [('sharp', ['run', d])])

    def test_a_refiner_starts_from_another_models_shape_and_is_painted(self):
        os.environ['HEARTH_FORGE_VRAM'] = '12.8'
        self.h.painter_ready = lambda cat, lk=None: True
        glb = lambda p: tiny_glb(p)
        try:
            d = self.job('hi3d')
            self.fake({'run:coarse.glb': {'coarse.glb': glb}, 'run': {'model.glb': glb, 'result.json': lambda p: json.dump({'mesh': True, 'shapeOnly': True}, open(p, 'w'))},
                       'paint': {'model.glb': glb}})
            self.h.run_one(d)
        finally:
            del os.environ['HEARTH_FORGE_VRAM']
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertTrue(done['ok'], done)
        self.assertEqual(self.spawned, [('hunyuan3d2', ['run', d, '--as', 'hunyuan3d-2-mini', '--out', 'coarse.glb', '--textures', 'none']), ('hi3d', ['run', d]),
                                        ('hunyuan3d2', ['paint', d])])
        self.assertIn('textures', done['timing'])
        self.assertTrue(os.path.isfile(os.path.join(d, 'model-shape.glb')), 'its shape kept beside the painted one')

    def test_without_the_painter_it_says_so(self):
        os.environ['HEARTH_FORGE_VRAM'] = '12.8'
        self.h.painter_ready = lambda cat, lk=None: False
        try:
            d = self.job('triposg')
            self.fake({'run': {'model.glb': lambda p: tiny_glb(p), 'result.json': lambda p: json.dump({'mesh': True, 'shapeOnly': True}, open(p, 'w'))}})
            self.h.run_one(d)
        finally:
            del os.environ['HEARTH_FORGE_VRAM']
        done = json.load(open(os.path.join(d, 'done.json')))
        self.assertTrue(done['ok'])
        self.assertIn('Get Hunyuan3D 2.0', done['timing']['note'])

    def test_its_program_runs_offline_with_its_own_settings(self):
        cat = json.loads((APP / 'helper/models.json').read_text())
        env, src = self.h.runner_env('trellis2', cat)
        self.assertEqual((env['HF_HUB_OFFLINE'], env['ATTN_BACKEND'], env['SPARSE_ATTN_BACKEND']), ('1', 'xformers', 'xformers'))
        self.assertEqual(env['TORCH_HOME'], os.path.join(self.h.RUNTIMES, 'trellis2', 'torch'))
        env, src = self.h.runner_env('lyra2', cat)
        self.assertTrue(src.endswith(os.path.join('runtimes', 'lyra2', 'src', 'Lyra-2')), 'Lyra 2.0 runs from its Lyra-2 folder')
        self.assertIn("start_new_session=True", HELPER.read_text(), 'Stop ends the model and everything it started')


class Monsters(unittest.TestCase):
    """Make › Monsters by AI (the owner, Dec 21, 2026): POST /monsters queues one job a monster (Roll: six), or says
    in plain words why it can't now with Quick sketch offered; each job's steps and whole percent in its progress."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.h = helper(self.tmp)
        self.h.COMFY = 'http://127.0.0.1:9'   # no picture maker here

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_not_ready_says_why_and_offers_quick_sketch(self):
        r = self.h.monsters_post({'settings': {'kind': 'Wolf'}, 'n': 6, 'roll': True})
        self.assertFalse(r['ok'])
        self.assertEqual(r['fallback'], 'quick')
        self.assertEqual(r['error'], 'Get Hunyuan3D 2.1 first (All models)')
        self.assertIn('Get UniRig first, to rig it (Rig it › Rig with)', r['problems'])
        self.assertIn("Hearth Imagine's picture maker (ComfyUI) isn't on: turn it on in Hearth Imagine", r['problems'])
        self.assertEqual(self.h.queue(), [], 'nothing queued')
        with self.assertRaises(self.h.Fail):
            self.h.monsters_post({'model': 'sharp'})

    def test_roll_queues_six_one_job_each(self):
        self.h.monster_ready = lambda model, rigger, cat=None: []
        self.h.game_running = lambda: True
        r = self.h.monsters_post({'settings': {'kind': 'Orc', 'plan': '2 legs', 'locks': ['kind']}, 'n': 6, 'roll': True, 'model': 'trellis-2', 'rigger': 'puppeteer'})
        self.assertTrue(r['ok'])
        self.assertTrue(r['playing'], 'it says it waits while you play')
        self.assertEqual(len(r['ids']), 6)
        self.assertEqual(self.h.queue(), r['ids'])
        asks = [json.load(open(os.path.join(self.h.FORGE, i, 'ask.json'))) for i in r['ids']]
        self.assertEqual({(a['pipeline'], a['model'], a['rigger'], a['genSettings']['kind']) for a in asks}, {('monster', 'trellis-2', 'puppeteer', 'Orc')})
        self.assertEqual([a['batch']['i'] for a in asks], [1, 2, 3, 4, 5, 6])
        self.assertEqual({a['batch']['n'] for a in asks}, {6})
        st = self.h.status()
        self.assertTrue(all(q['monster'] for q in st['queue']))
        one = self.h.monsters_post({'settings': {'kind': 'Orc'}, 'n': 1, 'roll': False})
        self.assertEqual(len(one['ids']), 1)

    def test_the_progress_shape(self):
        d = os.path.join(self.h.FORGE, 'grey-wolf')
        os.makedirs(d)
        P = self.h.MonsterSteps(d, {'batch': {'id': 'b', 'n': 6, 'i': 2}})
        P.start('picture')
        P.end()
        P.start('shape')
        P.end()
        P.start('textures')
        # the painter's own writer (forge_texture.Progress) and the model's (Ctx.stage) keep the steps
        self.h.set_progress(d, {'stage': 'painting its textures: unwrap, part 3 of 8', 'progress': 78.5, 'sub': {'name': 'unwrap', 'done': 3, 'total': 8}})
        pr = json.load(open(os.path.join(d, 'progress.json')))
        self.assertEqual(pr['pipeline']['now'], 'textures')
        self.assertEqual([(x['name'], x['state']) for x in pr['pipeline']['steps']],
                         [('picture', 'done'), ('shape', 'done'), ('textures', 'running'), ('rig', 'waiting'), ('moves', 'waiting')])
        for x in pr['pipeline']['steps']:
            self.assertTrue(x['label'] and x['est'] > 0)
        self.assertEqual(pr['pipeline']['batch'], {'id': 'b', 'n': 6, 'i': 2})
        pct, left = self.h.pipeline_overall(pr['pipeline'], 78.5)
        # picture 40 + shape 180 done, textures 420 half done, rig 120 and moves 90 to go, of 850
        self.assertAlmostEqual(pct, 100 * (40 + 180 + 210) / 850, delta=0.2)
        self.assertEqual(left, 210 + 120 + 90)
        self.h.state_set(lambda s: s.__setitem__('queue', ['grey-wolf']))
        json.dump({'title': 'Grey Wolf', 'pipeline': 'monster'}, open(os.path.join(d, 'ask.json'), 'w'))
        run = self.h.status()['running']
        self.assertEqual((run['id'], run['stepProgress'], run['left']), ('grey-wolf', 78.5, 420))
        self.assertEqual(run['pipeline']['now'], 'textures')
        self.assertEqual(run['sub']['name'], 'unwrap')

    def test_the_picture_model_in_either_answer(self):
        self.assertEqual(self.h.checkpoints({'CheckpointLoaderSimple': {'input': {'required': {'ckpt_name': [['a.safetensors', 'hearth-xl-1.0.safetensors']]}}}}),
                         ['a.safetensors', 'hearth-xl-1.0.safetensors'])
        self.assertEqual(self.h.checkpoints({'CheckpointLoaderSimple': {'input': {'required': {'ckpt_name': ['COMBO', {'options': ['b.safetensors']}]}}}}), ['b.safetensors'])
        self.assertEqual(self.h.checkpoints({}), [])
        self.assertEqual(self.h.pick_checkpoint(['a.safetensors', 'sd_xl_refiner.safetensors', 'juggernautXL.safetensors']), 'juggernautXL.safetensors')
        self.assertEqual(self.h.pick_checkpoint(['juggernautXL.safetensors', 'hearth-xl-1.0.safetensors']), 'hearth-xl-1.0.safetensors')
        self.assertEqual(self.h.pick_checkpoint(['v1-5.ckpt']), 'v1-5.ckpt')

    def test_a_monsters_picture_uses_its_own_prompt(self):
        sent = []

        class C(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def reply(self, v, ctype='application/json'):
                b = v if isinstance(v, bytes) else json.dumps(v).encode()
                self.send_response(200)
                self.send_header('Content-Type', ctype)
                self.send_header('Content-Length', str(len(b)))
                self.end_headers()
                self.wfile.write(b)

            def do_GET(self):
                if self.path.startswith('/object_info'):
                    return self.reply({'CheckpointLoaderSimple': {'input': {'required': {'ckpt_name': ['COMBO', {'options': ['v1-5.ckpt', 'hearth-xl-1.0.safetensors']}]}}}})
                if self.path.startswith('/history'):
                    return self.reply({'p1': {'outputs': {'7': {'images': [{'filename': 'x.png', 'subfolder': '', 'type': 'output'}]}}}})
                return self.reply(b'png', 'image/png')

            def do_POST(self):
                sent.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
                return self.reply({'prompt_id': 'p1'})
        srv = http.server.HTTPServer(('127.0.0.1', 0), C)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.h.COMFY = 'http://127.0.0.1:%d' % srv.server_address[1]
        self.h.time.sleep = lambda s: None
        try:
            d = os.path.join(self.h.FORGE, 'm')
            os.makedirs(d)
            ask = {'pipeline': 'monster', 'words': 'Detailed fantasy creature concept art of a wolf', 'negative': 'toy, plastic', 'seed': 3}
            json.dump(ask, open(os.path.join(d, 'ask.json'), 'w'))
            self.h.picture_from_words(ask, d)
        finally:
            import time as _t
            self.h.time.sleep = _t.sleep
            srv.shutdown()
        g = sent[0]['prompt']
        self.assertEqual(g['1']['inputs']['ckpt_name'], 'hearth-xl-1.0.safetensors')
        self.assertEqual(g['2']['inputs']['text'], 'Detailed fantasy creature concept art of a wolf')
        self.assertEqual(g['3']['inputs']['text'], 'toy, plastic')
        self.assertNotIn('product photo', g['2']['inputs']['text'])
        self.assertTrue(os.path.isfile(os.path.join(d, 'photo.png')))


class Public(unittest.TestCase):
    """It started private and went public (the owner, Nov 26: "push it to the public")."""
    def test_in_the_public_list(self):
        cat = json.loads((ROOT / 'os/system_files/usr/share/hearth/store/catalog.json').read_text())
        f = [a for a in cat['apps'] if a['id'] == 'forge']
        self.assertEqual(len(f), 1)
        self.assertEqual(f[0]['partId'], 'hearth-forge-app')

    def test_its_store_updates_go_to_the_public_list(self):
        q = (ROOT / '.github/workflows/quick-update.yml').read_text()
        self.assertIn('hearth-forge-app,', q)
        self.assertNotIn('private_apps = ("hearth-forge-app",)', q)

    def test_shown_in_everyones_menu(self):
        d = (ROOT / 'os/system_files/usr/share/applications/hearth-forge.desktop').read_text()
        self.assertNotIn('NoDisplay=true', d)


class PipCommand(unittest.TestCase):
    """The owner, Nov 28: every model failed at "downloading PyTorch for CUDA 12.8" with "pip: no such option:
    --progress-bar" (it stood before 'install'). The real command line is run by pip itself (--dry-run, offline)."""

    def test_progress_bar_after_install(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            c = m.pip_install_cmd('python3', 'c.txt', ['--find-links', 'x'])
            self.assertLess(c.index('install'), c.index('--progress-bar'), ' '.join(c))
            self.assertEqual(c[-2:], ['--find-links', 'x'])

    def test_pip_accepts_the_command_line(self):
        import subprocess
        if subprocess.run([sys.executable, '-m', 'pip', '--version'], capture_output=True).returncode != 0:
            self.skipTest('no pip here')
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            cons = os.path.join(tmp, 'constraints.txt')
            pathlib.Path(cons).write_text('torch==2.7.1\n')
            links = os.path.join(tmp, 'links')
            os.mkdir(links)
            c = m.pip_install_cmd(sys.executable, cons, ['--find-links', links])
            r = subprocess.run(c + ['--dry-run', '--no-index', 'pip'], capture_output=True, text=True, timeout=300)
            out = r.stdout + r.stderr
            self.assertNotIn('no such option', out)
            self.assertEqual(r.returncode, 0, out[-600:])


class OwnersFixes(unittest.TestCase):
    """The owner's fixes from the Nvidia PC (Nov 28): Hunyuan3D 2's transformers held below 4.50, a changed install
    list installs again, no "people" in the negative words when a character is asked for, out of memory said plainly."""

    def test_painter_trusts_only_its_own_pinned_pipeline(self):
        # Dec 19: every model came out unpainted: newer diffusers wants trust_remote_code for Hunyuan3D 2's own
        # multiview pipeline (custom_pipeline= a folder in its runtime). Trusted there, nowhere else.
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            seen = []

            class Pipe:
                @classmethod
                def from_pretrained(cls, *a, **kw):
                    seen.append(kw.get('trust_remote_code'))
                    return cls

            own = os.path.join(m.RUNTIMES, 'hunyuan3d2', 'src', 'hy3dgen', 'texgen', 'hunyuanpaint')
            os.makedirs(own)
            other = os.path.join(tmp, 'elsewhere')
            os.makedirs(other)
            m.trust_own_pipelines(Pipe)
            m.trust_own_pipelines(Pipe)  # twice is the same as once
            self.assertIs(Pipe.from_pretrained('x', custom_pipeline=os.path.join(own, '..', 'hunyuanpaint')), Pipe)
            Pipe.from_pretrained('x', custom_pipeline=other)
            Pipe.from_pretrained('x')
            self.assertEqual(seen, [True, None, None])

    def test_hunyuan3d21_onnxruntime_new_enough_for_this_linux(self):
        # Dec 19: Hunyuan3D 2.1's own list pins onnxruntime 1.16.3, whose library asks for an executable stack that
        # newer Linux refuses ("cannot enable executable stack"), so 2.1 stopped before making anything
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            now, _, _ = m.filter_requirements('torch==2.0.0\nonnxruntime==1.16.3\ntrimesh\n', MODELS['runners']['hunyuan3d21'])
            self.assertIn('onnxruntime==1.23.2', now)
            self.assertNotIn('onnxruntime==1.16.3', now)

    def test_hunyuan3d21_offloads_only_when_its_pipeline_can(self):
        # Dec 19: 2.1's enable_model_cpu_offload reads self.components, which its pipeline never sets, so every 2.1
        # model stopped on a 12 GB card; it's used only when the pipeline has components
        import inspect
        src = inspect.getsource(runners_module().hunyuan3d21)
        self.assertIn("hasattr(pipe, 'components')", src.split('enable_model_cpu_offload()')[0])

    def test_painter_gets_its_prompt_on_the_card(self):
        # Dec 19: with offload on, the multiview painter's prompt stayed in memory and denoise mixed devices
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)

            class T:
                def __init__(self, dev):
                    self.device = dev

                def to(self, dev):
                    return T(dev)

            class Pipe:
                _execution_device = 'cuda:0'

                def denoise(self, *a, **kw):
                    return {k: getattr(v, 'device', v) for k, v in kw.items()}

            p = Pipe()
            m.onto_card(p)
            m.onto_card(p)  # twice is once
            got = p.denoise(None, prompt_embeds=T('cpu'), negative_prompt_embeds=T('cuda:0'), width=512)
            self.assertEqual(got, {'prompt_embeds': 'cuda:0', 'negative_prompt_embeds': 'cuda:0', 'width': 512})

    def test_hunyuan3d2_transformers_below_4_50(self):
        self.assertIn('transformers>=4.48.0,<4.50', MODELS['runners']['hunyuan3d2']['pip'])

    def test_changed_pip_list_isnt_ready(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            cat = {'runners': {'r': {'commit': 'abc', 'pip': ['a', 'b<2']}}}
            d = m.runner_dir('r')
            py = m.runner_python('r')
            os.makedirs(os.path.dirname(py), exist_ok=True)
            pathlib.Path(py).write_text('')
            m.write_json(os.path.join(d, 'ready.json'), {'commit': 'abc', 'pip': ['a', 'b<2']})
            self.assertTrue(m.runner_ready('r', cat))
            cat['runners']['r']['pip'] = ['a', 'b<3']
            self.assertFalse(m.runner_ready('r', cat))
            m.write_json(os.path.join(d, 'ready.json'), {'commit': 'abc'})
            self.assertTrue(m.runner_ready('r', cat))

    def test_negative_words(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            self.assertNotIn('people', m.negative_words({'words': 'a sci-fi soldier character'}))
            self.assertIn('people', m.negative_words({'words': 'a wooden chair'}))

    def test_hunyuan3d2_loads_by_free_memory_and_falls_back(self):
        import types
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)

            class OOM(Exception):
                pass
            tried = []
            free = {'gb': 4.0}
            torch = types.SimpleNamespace(cuda=types.SimpleNamespace(is_available=lambda: True, mem_get_info=lambda: (free['gb'] * 1e9, 12e9),
                                                                      empty_cache=lambda: None, OutOfMemoryError=OOM),
                                          float16='fp16', float32='fp32', device=lambda x: x, Generator=lambda: types.SimpleNamespace(manual_seed=lambda s: None))
            sys.modules['accelerate'] = types.SimpleNamespace(cpu_offload_with_hook=lambda part, dev, prev_module_hook=None: (part, 'hook'))

            class Pipe:
                conditioner = model = vae = object()

                @classmethod
                def from_pretrained(cls, repo, subfolder, variant, device='cuda', dtype=None):
                    p = cls()
                    p.how = 'card' if device == 'cuda' else ('shared' if dtype == 'fp16' else 'cpu')
                    tried.append(p.how)
                    return p

                def __call__(self, **kw):
                    if self.how == 'shared':
                        raise OOM('CUDA out of memory')
                    return ['mesh-%s-%s' % (self.how, kw['octree_resolution'])]
            mesh, how = m.hy3d2_shape(torch, Pipe, {'shape': 's'}, None, 20, 384, 1)
            self.assertEqual((mesh, how, tried), ('mesh-cpu-256', 'cpu', ['shared', 'cpu']))
            free['gb'] = 9.0
            tried.clear()
            self.assertEqual(m.hy3d2_shape(torch, Pipe, {'shape': 's'}, None, 20, 384, 1), ('mesh-card-384', 'card'))

    def test_out_of_memory_said_plainly(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = helper(tmp)
            m.gpu_users = lambda: ['python3 main.py --listen (9000 MB)']
            self.assertIn('Also using it: python3 main.py', m.out_of_memory_words('torch.OutOfMemoryError: CUDA out of memory.'))
            self.assertIsNone(m.out_of_memory_words('some other error'))

class PrebuiltParts(unittest.TestCase):
    """The owner, Nov 29: Forge paints textures again on PCs without NVIDIA's CUDA toolkit (Hunyuan3D 2's
    custom_rasterizer and differentiable_renderer, prebuilt by Actions › Hearth Forge parts)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='hearth-forge-pre-')
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.h = helper(self.tmp)

    def test_pinned_to_hearths_own_release(self):
        r = MODELS['runners']['hunyuan3d2']
        pre = r.get('prebuilt') or []
        self.assertEqual(sorted(x['part'] for x in pre), sorted(r['build']), 'every part the runner builds has a prebuilt one')
        for x in pre:
            self.assertTrue(x['url'].startswith('https://github.com/Dragongamer9/hearth-os/releases/download/forge-parts/'), x['url'])
            self.assertTrue(x['url'].endswith('.whl'), x['url'])
            self.assertRegex(x['sha256'], r'^[0-9a-f]{64}$')
        dr = [x for x in pre if x['part'].endswith('differentiable_renderer')][0]
        self.assertEqual(dr.get('into'), 'hy3dgen/texgen/differentiable_renderer', 'loaded from its own folder (from .mesh_processor import ...)')

    def runner(self, missing, tried=()):
        r = {'prebuilt': [{'part': 'a/one', 'url': 'https://github.com/Dragongamer9/hearth-os/releases/download/forge-parts/one.whl', 'sha256': '1' * 64},
                          {'part': 'a/two', 'url': 'https://github.com/Dragongamer9/hearth-os/releases/download/forge-parts/two.whl', 'sha256': '2' * 64}]}
        return r, {'missing': list(missing), 'prebuiltTried': list(tried)}

    def test_only_missing_parts_are_wanted(self):
        r, ready = self.runner([])
        self.assertFalse(self.h.prebuilt_wanted(r, ready), 'nothing missing: nothing done')
        r, ready = self.runner(['a/other'])
        self.assertFalse(self.h.prebuilt_wanted(r, ready), 'a missing part with no prebuilt one')
        r, ready = self.runner(['a/two'])
        self.assertTrue(self.h.prebuilt_wanted(r, ready))

    def test_a_file_is_tried_once(self):
        r, ready = self.runner(['a/two'], tried=['2' * 64])
        self.assertFalse(self.h.prebuilt_wanted(r, ready), 'tried with these files: not again at every make')
        r, ready = self.runner(['a/two'], tried=['1' * 64])
        self.assertTrue(self.h.prebuilt_wanted(r, ready), 'the other part installed; this one not tried yet')

    def test_ensure_acts_only_on_missing_parts(self):
        rid = 'hunyuan3d2'
        d = self.h.runner_dir(rid)
        os.makedirs(d)
        r, ready = self.runner(['a/two'])
        self.h.write_json(os.path.join(d, 'ready.json'), dict(ready, commit='c', built=['a/one']))
        asked = []
        self.h.install_prebuilt = lambda rid_, r_, py, missing, step: asked.append(list(missing)) or ['a/two']
        self.h.ensure_prebuilt(rid, {'runners': {rid: r}}, lambda s: None)
        self.assertEqual(asked, [['a/two']])
        after = self.h.read_json(os.path.join(d, 'ready.json'), {})
        self.assertEqual(after['missing'], [])
        self.assertEqual(sorted(after['built']), ['a/one', 'a/two'])
        self.assertEqual(after['prebuiltTried'], ['2' * 64])
        self.h.ensure_prebuilt(rid, {'runners': {rid: r}}, lambda s: None)
        self.assertEqual(len(asked), 1, 'nothing missing any more: not asked again')

    def test_nothing_from_anywhere_else_or_with_another_sha(self):
        rid = 'hunyuan3d2'
        os.makedirs(self.h.runner_dir(rid))
        r = {'prebuilt': [{'part': 'a/one', 'url': 'https://example.com/one.whl', 'sha256': '1' * 64}]}
        self.assertEqual(self.h.install_prebuilt(rid, r, '/nope', ['a/one'], lambda s: None), [])
        # a download that doesn't match its SHA-256 is thrown away, never installed
        import io
        import urllib.request
        real = urllib.request.urlopen
        urllib.request.urlopen = lambda *a, **k: io.BytesIO(b'not the wheel')
        try:
            r = {'prebuilt': [{'part': 'a/one', 'url': 'https://github.com/Dragongamer9/hearth-os/releases/download/forge-parts/one.whl', 'sha256': '1' * 64}]}
            ran = []
            self.h.cmd = lambda *a, **k: ran.append(a) or (0, '')
            self.assertEqual(self.h.install_prebuilt(rid, r, '/nope', ['a/one'], lambda s: None), [])
            self.assertEqual(ran, [])
            self.assertFalse(os.listdir(os.path.join(self.h.runner_dir(rid), 'prebuilt')))
        finally:
            urllib.request.urlopen = real

    def test_a_part_loaded_from_its_folder_goes_there(self):
        import zipfile
        whl = os.path.join(self.tmp, 'mesh_processor-0.0.0-cp310-cp310-linux_x86_64.whl')
        with zipfile.ZipFile(whl, 'w') as z:
            z.writestr('mesh_processor.cpython-310-x86_64-linux-gnu.so', b'ELF')
            z.writestr('mesh_processor-0.0.0.dist-info/METADATA', 'x')
            z.writestr('../evil.so', b'no')
        folder = os.path.join(self.tmp, 'pkg')
        os.makedirs(folder)
        self.assertTrue(self.h.place_from_wheel(whl, folder))
        self.assertEqual(sorted(os.listdir(folder)), ['mesh_processor.cpython-310-x86_64-linux-gnu.so'])
        self.assertFalse(self.h.place_from_wheel(whl, os.path.join(self.tmp, 'gone')), 'no folder: nothing written')

    def test_paint_tries_once_more_a_layer_at_a_time(self):
        src = HELPER.read_text()
        self.assertIn("enable_sequential_cpu_offload()", src)
        self.assertIn("torch.cuda.OutOfMemoryError", src.split('def paint_mesh', 1)[1].split('def paint_run', 1)[0])


class AnimeFinish(unittest.TestCase):
    """The Anime finish (forge_anime.py, Send to › Anime finish): a painted model comes back with a few flat colours,
    ink lines where they meet, its stand gone and fewer triangles; Forge ships it and has a button for it."""

    def test_forge_ships_it_and_has_its_button(self):
        rs = (APP / 'src/forge.rs').read_text()
        main = (APP / 'src/main.rs').read_text()
        self.assertIn('include_str!("../helper/forge_anime.py")', rs)
        self.assertIn('("forge_anime.py", ANIME_PY)', rs)
        self.assertIn('Msg::Send("anime")', main)
        self.assertIn('"anime" =>', main)
        self.assertIn("elif c == 'anime':", HELPER.read_text())

    def test_it_flattens_inks_and_lightens_a_painted_model(self):
        try:
            import cv2  # noqa: F401
            import numpy as np
            import trimesh
        except ImportError:
            self.skipTest('needs OpenCV and trimesh')
        from PIL import Image
        spec = importlib.util.spec_from_file_location('forge_anime', APP / 'helper/forge_anime.py')
        fa = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(fa)
        tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, tmp, True)
        body = trimesh.creation.icosphere(subdivisions=5, radius=1.0)
        body.apply_translation([0, 1.2, 0])
        stand = trimesh.creation.box(extents=[2.4, 0.04, 2.4])
        mesh = trimesh.util.concatenate([body, stand])
        uv = np.stack([(mesh.vertices[:, 0] + 1.3) / 2.6, (mesh.vertices[:, 1] + 0.1) / 2.4], 1).clip(0, 1)
        # a noisy two-colour paint, as an AI painter leaves it: red top, blue bottom, speckles everywhere
        rng = np.random.default_rng(1)
        tex = np.zeros((256, 256, 3), np.uint8)
        tex[:128] = (200, 40, 40)
        tex[128:] = (40, 60, 200)
        tex = np.clip(tex.astype(int) + rng.integers(-40, 40, tex.shape), 0, 255).astype(np.uint8)
        mesh.visual = trimesh.visual.TextureVisuals(uv=uv, material=trimesh.visual.material.PBRMaterial(baseColorTexture=Image.fromarray(tex)))
        src, dst = os.path.join(tmp, 'model.glb'), os.path.join(tmp, 'anime.glb')
        mesh.export(src)
        info = fa.finish(src, dst, faces=2000, colours=6, width=2, log=lambda *a: None)
        self.assertTrue(os.path.isfile(dst))
        out = trimesh.load(dst, force='mesh')
        self.assertLess(len(out.faces), len(mesh.faces))
        self.assertLess(out.bounds[0][1], 0.3, 'the body is kept')
        self.assertGreater(out.bounds[0][1], 0.05, 'the flat stand under it is taken away')
        img = np.asarray(out.visual.material.baseColorTexture.convert('RGB'))
        _, counts = np.unique(img.reshape(-1, 3), axis=0, return_counts=True)
        top = np.sort(counts)[::-1][:8].sum() / counts.sum()
        _, before = np.unique(tex.reshape(-1, 3), axis=0, return_counts=True)
        self.assertLess(np.sort(before)[::-1][:8].sum() / before.sum(), 0.05)
        self.assertGreater(top, 0.4, 'its colours are flat now, not speckled (the painted noise had thousands)')
        self.assertLessEqual(info['colours'], 6)


if __name__ == '__main__':
    unittest.main()


class PrebuiltParts(unittest.TestCase):
    """Every runner's GPU parts come prebuilt (Actions › Hearth Forge parts, part: runners): no model needs NVIDIA's CUDA
    toolkit on the PC (the owner's TripoSR Get, Dec 20, 2026), except the ones named here, which offer the build tools."""

    # Lyra 2.0: NVIDIA's Transformer Engine, FlashAttention 2.6.3 and its own ViPE are each hours of compiling for every
    # card; it keeps building them on the PC (with the build tools Forge gets for it).
    # Pixal3D: NATTEN 0.21 for every card takes most of a GitHub runner's six hours; until its wheel is on the release
    # (forge-parts.json has it) Pixal3D builds that one part with the build tools.
    STILL_BUILT_ON_THE_PC = {'lyra2', 'pixal3d'}

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.h = helper(self.tmp)

    def test_every_part_a_runner_compiles_has_a_prebuilt_wheel(self):
        for rid, r in MODELS_ALL['runners'].items():
            with self.subTest(r=rid):
                need = self.h.must_compile(r)
                if rid in self.STILL_BUILT_ON_THE_PC:
                    self.assertTrue(need)
                else:
                    self.assertEqual(need, [], 'a part with no prebuilt wheel: %s' % need)

    def test_each_wheel_is_hearths_own_checked_file(self):
        for rid, r in MODELS_ALL['runners'].items():
            for w in r.get('wheels') or []:
                with self.subTest(r=rid, w=w['name']):
                    self.assertRegex(w['url'], r'^https://github\.com/Dragongamer9/hearth-os/releases/download/forge-parts/[A-Za-z0-9_.+-]+\.whl$')
                    self.assertRegex(w['sha256'], r'^[0-9a-f]{64}$')
                    py = r.get('python', '3.10').replace('.', '')
                    self.assertIn('-cp%s-cp%s-' % (py, py), w['url'], "built for this runner's own Python")

    def test_the_parts_list_matches_the_wheels(self):
        parts = {p['id']: p for p in json.load(open(ROOT / '.github/forge-parts.json'))['parts']}
        for rid, r in MODELS_ALL['runners'].items():
            for w in r.get('wheels') or []:
                if 'part' in w:
                    with self.subTest(r=rid, w=w['part']):
                        self.assertIn(w['part'], parts)
                        self.assertEqual(parts[w['part']]['python'], r.get('python'), 'the same Python')

    def test_cards_it_is_built_for(self):
        arch = json.load(open(ROOT / '.github/forge-parts.json'))['arch']
        for a in ('8.6', '8.9', '9.0', '12.0'):
            self.assertIn(a, arch.split(';')[-1].replace('+PTX', '') + ';' + arch)
        self.assertTrue(arch.endswith('+PTX'))

    def test_a_gated_model_names_its_page_and_your_key(self):
        import urllib.error
        from unittest import mock

        def deny(*a, **k):
            raise urllib.error.HTTPError('https://huggingface.co/api/models/x', 401, 'no', {}, None)
        with mock.patch.object(self.h, 'hf_get', deny):
            with self.assertRaises(self.h.Fail) as e:
                self.h.hf_files('stabilityai/stable-fast-3d', '', '')
            self.assertEqual(e.exception.fix, {'kind': 'gated', 'page': 'https://huggingface.co/stabilityai/stable-fast-3d', 'key': False})
            self.assertIn('key', str(e.exception))
            with self.assertRaises(self.h.Fail) as e:
                self.h.hf_files('facebook/sam-3d-objects', '', 'a-key')
            self.assertEqual(e.exception.fix['key'], True)
            self.assertIn('licence', str(e.exception))

    def test_the_build_tools_are_checked_before_the_weights_download(self):
        from unittest import mock
        cat = {'runners': {'lyra2': MODELS_ALL['runners']['lyra2']}, 'models': [dict(m) for m in MODELS_ALL['models'] if m['id'] == 'lyra-2']}
        asked = []
        with mock.patch.object(self.h, 'nvcc', lambda: ('', '')), mock.patch.object(self.h, 'hf_files', lambda *a: asked.append(a)):
            with self.assertRaises(self.h.Fail) as e:
                self.h.get_model('lyra-2', cat)
        self.assertEqual(e.exception.fix, {'kind': 'buildTools'})
        self.assertEqual(asked, [], 'nothing downloaded first')

    def test_the_build_tools_are_hearths_pinned_ones_in_forges_folder(self):
        url, sha = self.h.MICROMAMBA
        self.assertTrue(url.startswith('https://github.com/mamba-org/micromamba-releases/releases/download/'))
        self.assertRegex(sha, r'^[0-9a-f]{64}$')
        self.assertTrue(self.h.build_tools_dir().startswith(self.h.RUNTIMES))
        self.assertIn('cuda-version=12.8', self.h.BUILD_TOOLS_PKGS, 'the CUDA PyTorch is built with (the RTX 50s need 12.8)')


class WordsMakeCharacters(unittest.TestCase):
    """Dec 21: "from words" made coins for characters. Every run of "Eris Grey rat, Adult" got the same seed (71204) and a
    square product-photo picture with a 315 px figure in a 1024 px frame, so the model came out coin-shaped."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.h = helper(self.tmp)

    def graph_for(self, ask):
        h, sent = self.h, {}
        d = os.path.join(self.tmp, 'job')
        os.makedirs(d, exist_ok=True)

        class R:
            def __init__(self, data): self.data = data
            def read(self): return self.data
            def __enter__(self): return self
            def __exit__(self, *a): return False

        def urlopen(req, timeout=0):
            url = req if isinstance(req, str) else req.full_url
            if url.endswith('/object_info/CheckpointLoaderSimple'):
                return R(json.dumps({'CheckpointLoaderSimple': {'input': {'required': {'ckpt_name': [['model.safetensors']]}}}}).encode())
            if url.endswith('/prompt'):
                sent['g'] = json.loads(req.data)['prompt']
                return R(b'{"prompt_id": "p"}')
            if '/history/' in url:
                return R(json.dumps({'p': {'outputs': {'7': {'images': [{'filename': 'a.png'}]}}}}).encode())
            return R(b'\x89PNG')

        real, h.urllib.request.urlopen = h.urllib.request.urlopen, urlopen
        real_sleep, h.time.sleep = h.time.sleep, lambda s: None
        try:
            h.picture_from_words(ask, d)
        finally:
            h.urllib.request.urlopen, h.time.sleep = real, real_sleep
        return sent['g'], h.read_json(os.path.join(d, 'ask.json'), {})

    def test_a_character_gets_a_tall_full_body_picture(self):
        g, _ = self.graph_for({'words': 'Eris Grey rat, Adult', 'seed': 71204})
        self.assertEqual((g['4']['inputs']['width'], g['4']['inputs']['height']), (832, 1216))
        self.assertIn('full body from head to feet', g['2']['inputs']['text'])
        self.assertNotIn('product photo', g['2']['inputs']['text'])

    def test_an_object_keeps_the_square_product_photo(self):
        g, _ = self.graph_for({'words': 'a rusty iron lantern', 'seed': 5})
        self.assertEqual((g['4']['inputs']['width'], g['4']['inputs']['height']), (1024, 1024))
        self.assertIn('product photo', g['2']['inputs']['text'])

    def test_characters_page_counts_as_a_character(self):
        self.assertTrue(self.h.is_person({'words': 'Eris', 'page': 'characters'}))

    def test_a_new_picture_each_run_unless_same_again(self):
        seeds = {self.graph_for({'words': 'Eris Grey rat, Adult', 'seed': 71204})[0]['5']['inputs']['seed'] for _ in range(4)}
        self.assertGreater(len(seeds), 1, 'every run got the same picture')

    def test_same_result_again_brings_the_last_picture_back(self):
        # Off: the app picks a new seed for the Make; then On: it sends that same seed again
        first = self.graph_for({'words': 'Eris Grey rat, Adult', 'seed': 5150, 'sameAgain': False})[0]['5']['inputs']['seed']
        again = self.graph_for({'words': 'Eris Grey rat, Adult', 'seed': 5150, 'sameAgain': True})[0]['5']['inputs']['seed']
        self.assertEqual(first, again)

    def test_a_monster_keeps_its_own_prompt_canvas_and_seed(self):
        g, _ = self.graph_for({'words': 'a snake monster, full body', 'negative': 'toy', 'pipeline': 'monster', 'seed': 77})
        self.assertEqual((g['4']['inputs']['width'], g['4']['inputs']['height']), (1024, 1024))
        self.assertNotIn('arms slightly away', g['2']['inputs']['text'])
        self.assertEqual((g['3']['inputs']['text'], g['5']['inputs']['seed']), ('toy', 77))

    def test_a_small_figure_in_a_big_frame_is_refused(self):
        from PIL import Image
        img = Image.new('RGBA', (1024, 1024), (0, 0, 0, 0))
        img.paste((200, 100, 50, 255), (450, 360, 580, 675))  # 130 x 315 px, like the coin's picture
        self.assertLess(self.h.figure_cover(img), self.h.MIN_COVER)
        sword = Image.new('RGBA', (1024, 1024), (0, 0, 0, 0))
        sword.paste((200, 200, 200, 255), (60, 480, 960, 540))  # long and thin, across the frame
        self.assertGreaterEqual(self.h.figure_cover(sword), self.h.MIN_COVER)
        tall = Image.new('RGBA', (832, 1216), (0, 0, 0, 0))
        tall.paste((90, 90, 90, 255), (280, 60, 560, 1160))  # a full-body character
        self.assertGreaterEqual(self.h.figure_cover(tall), self.h.MIN_COVER)
