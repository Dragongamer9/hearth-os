"""Model storage (hosts/linux/desktop/shell/hearth_model_store.py, docs/MODEL-STORAGE.md): the owner's own Cloudflare
R2 bucket for every AI model file Hearth downloads (Dec 20, 2026). Against a stand-in R2 (fake_s3.py) that checks every
signature: SigV4 (and AWS's own published example), connect / test / wrong key, R2 first then the source, a copy from
R2 that doesn't match its published hash thrown away, R2 down, a download from R2 resumed, multipart upload and its
resume, uploads waiting while a game runs, Upload what this PC has, Keep uploading new ones, the cost estimate."""
import datetime
import hashlib
import importlib
import json
import os
import shutil
import sys
import tempfile
import threading
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SHELL = os.path.join(HERE, '..', 'desktop', 'shell')
sys.path.insert(0, SHELL)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True

TMP = tempfile.mkdtemp(prefix='hearth-ms-')
ENV = {'HOME': TMP, 'XDG_CONFIG_HOME': os.path.join(TMP, 'config'), 'XDG_STATE_HOME': os.path.join(TMP, 'state'),
       'XDG_DATA_HOME': os.path.join(TMP, 'data'), 'XDG_CACHE_HOME': os.path.join(TMP, 'cache'),
       'HEARTH_MODEL_STORE_TEST': '1', 'HEARTH_MODEL_STORE_KEYS': os.path.join(TMP, 'keys.json'),
       'HEARTH_FORGE_DIR': os.path.join(TMP, 'forge'), 'HEARTH_LISTEN_DATA': os.path.join(TMP, 'listen'),
       'HEARTH_COMFY_DIR': os.path.join(TMP, 'comfy'), 'HEARTH_AI_MODELS': os.path.join(TMP, 'none.json'),
       'HEARTH_MODEL_STORE_PLAYING': os.path.join(TMP, 'playing'), 'HEARTH_MODEL_STORE_WAIT': '0.05',
       'HEARTH_MODEL_STORE_INLINE': '1', 'XDG_RUNTIME_DIR': os.path.join(TMP, 'run')}
import fake_s3  # noqa: E402
import hearth_model_store as ms  # noqa: E402

SAVED = dict(os.environ)


def setUpModule():
    # this file's own pretend home, only while its tests run (the whole suite shares one process)
    global ms
    for k in ('HF_HOME', 'HEARTH_MODEL_STORE_OFF', 'HEARTH_FORGE_MODELS', 'HEARTH_MODEL_STORE_NO_UNIT'):
        os.environ.pop(k, None)
    os.environ.update(ENV)
    ms = importlib.reload(ms)
    for mod in list(sys.modules.values()):
        if getattr(mod, '__name__', '') in ('test_model_store', __name__):
            mod.ms = ms
    fake_s3.ms = ms


def tearDownModule():
    os.environ.clear()
    os.environ.update(SAVED)
    importlib.reload(ms)
    shutil.rmtree(TMP, ignore_errors=True)


def sha(b):
    return hashlib.sha256(b).hexdigest()


class Base(unittest.TestCase):
    def setUp(self):
        for d in ('config', 'state', 'data', 'listen', 'forge', 'comfy', 'cache'):
            shutil.rmtree(os.path.join(TMP, d), ignore_errors=True)
        for f in ('keys.json', 'playing'):
            try:
                os.remove(os.path.join(TMP, f))
            except OSError:
                pass
        self.s3 = fake_s3.FakeS3()
        self.addCleanup(self.s3.close)
        self.part = ms.PART
        self.addCleanup(setattr, ms, 'PART', self.part)
        self.work = tempfile.mkdtemp(dir=TMP)

    def connect(self, secret=fake_s3.SECRET):
        return ms.connect(json.dumps({'endpoint': self.s3.endpoint, 'bucket': 'hearth-models',
                                      'accessKeyId': fake_s3.ACCESS, 'secretAccessKey': secret}))


class Signing(unittest.TestCase):
    def test_aws_published_example(self):
        # AWS's own example (S3 docs, "Signature Calculations for the Authorization Header", GET Object)
        h = ms.sign('GET', 'https://examplebucket.s3.amazonaws.com/test.txt', {'Range': 'bytes=0-9'}, ms.EMPTY_SHA,
                    'AKIAIOSFODNN7EXAMPLE', 'wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY',
                    now=datetime.datetime(2013, 5, 24, tzinfo=datetime.timezone.utc), region='us-east-1')
        self.assertEqual(h['Authorization'], 'AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, '
                         'SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, '
                         'Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41')

    def test_only_r2_endpoints(self):
        self.assertTrue(ms.endpoint_ok('https://d1a0347b6b65a678762f776709121b4c.r2.cloudflarestorage.com'))
        self.assertTrue(ms.endpoint_ok('https://d1a0347b6b65a678762f776709121b4c.eu.r2.cloudflarestorage.com'))
        for bad in ('http://d1a0347b6b65a678762f776709121b4c.r2.cloudflarestorage.com', 'https://example.com',
                    'https://d1a0347b6b65a678762f776709121b4c.r2.cloudflarestorage.com/hearth-models', 'https://pub-x.r2.dev'):
            self.assertFalse(ms.endpoint_ok(bad), bad)

    def test_keys(self):
        self.assertTrue(ms.key_ok('hf/tencent/Hunyuan3D-2/' + 'a' * 40 + '/hunyuan3d-dit-v2-0/model.fp16.safetensors'))
        self.assertTrue(ms.key_ok('ollama/library/qwen3/sha256-' + 'b' * 64))
        for bad in ('hf/../x', '/hf/x', 'other/x', 'hf/a b'):
            self.assertFalse(ms.key_ok(bad), bad)

    def test_cost(self):
        self.assertEqual(ms.cost(5), 0)
        self.assertEqual(ms.cost(110), 1.5)
        self.assertEqual(ms.cost(110, ms.PRICE_GB_MONTH_2027), 1.85)


class Connect(Base):
    def test_connect_keeps_the_key_out_of_the_settings_file(self):
        r = self.connect()
        self.assertTrue(r['ok'], r)
        text = open(ms.SETTINGS).read()
        self.assertNotIn(fake_s3.SECRET, text)
        self.assertNotIn(fake_s3.ACCESS, text)
        self.assertEqual(json.load(open(ms.SETTINGS))['bucket'], 'hearth-models')
        st = ms.status()
        self.assertTrue(st['connected'], st)
        self.assertEqual(st['keyHint'], '…' + fake_s3.ACCESS[-4:])
        self.assertFalse(st['keepUploading'])                 # off until he turns it on

    def test_wrong_key_says_so_and_falls_back(self):
        r = self.connect(secret='wrongWrongWrongWrong/123456')
        self.assertFalse(r['ok'])
        self.assertIn('didn\'t take your key', r['why'])
        st = ms.status()
        self.assertFalse(st['connected'])
        self.assertIn('didn\'t take your key', st['why'])
        dest = os.path.join(self.work, 'f.bin')
        data = b'model' * 100
        self.assertEqual(ms.get('hf/a/b/' + 'c' * 40 + '/f.bin', dest, {'sha256': sha(data), 'size': len(data)},
                                lambda: open(dest, 'wb').write(data)), 'source')
        self.assertIn('didn\'t take your key', ms.state()['fallbacks'][-1]['why'])

    def test_remove_forgets_the_key(self):
        self.connect()
        ms.set_key('keepUploading', 'on')
        ms.remove()
        self.assertEqual(ms.keys(), ('', ''))
        self.assertIsNone(ms.config())
        self.assertFalse(ms.load()['keepUploading'])
        self.assertFalse(ms.status()['setUp'])

    def test_not_set_up_uses_the_source(self):
        dest = os.path.join(self.work, 'f.bin')
        self.assertEqual(ms.get('hf/a/b/main/f.bin', dest, {'sha256': sha(b'x')}, lambda: open(dest, 'wb').write(b'x')), 'source')
        self.assertEqual(self.s3.log, [])
        self.assertEqual(ms.main(['fetch', 'hf/a/b/main/f.bin', dest + '2', '--sha256', sha(b'x')]), 3)


class GetFromR2(Base):
    def setUp(self):
        super().setUp()
        self.connect()
        self.data = os.urandom(300000)
        self.key = 'hf/tencent/Hunyuan3D-2/' + 'd' * 40 + '/model.safetensors'
        self.check = {'sha256': sha(self.data), 'size': len(self.data)}
        self.dest = os.path.join(self.work, 'model.safetensors')

    def source(self):
        self.called = True
        with open(self.dest, 'wb') as f:
            f.write(self.data)

    def test_r2_first(self):
        self.s3.objects[self.key] = self.data
        self.called = False
        self.assertEqual(ms.get(self.key, self.dest, self.check, self.source), 'r2')
        self.assertFalse(self.called)
        self.assertEqual(open(self.dest, 'rb').read(), self.data)

    def test_not_there_then_source(self):
        self.called = False
        self.assertEqual(ms.get(self.key, self.dest, self.check, self.source), 'source')
        self.assertTrue(self.called)
        self.assertNotIn(self.key, self.s3.objects)          # Keep uploading is off

    def test_a_copy_that_doesnt_match_is_thrown_away(self):
        self.s3.objects[self.key] = self.data[:-1] + b'\0'
        self.called = False
        self.assertEqual(ms.get(self.key, self.dest, self.check, self.source), 'source')
        self.assertTrue(self.called)
        self.assertFalse(os.path.exists(self.dest + '.r2part'))
        self.assertIn('didn\'t match', ms.state()['fallbacks'][-1]['why'])
        self.assertEqual(open(self.dest, 'rb').read(), self.data)

    def test_git_blob_and_sha1_checks(self):
        small = b'{"a": 1}\n'
        self.s3.objects['hf/x/y/' + 'e' * 40 + '/config.json'] = small
        blob = hashlib.sha1(b'blob %d\0' % len(small) + small).hexdigest()
        self.assertTrue(ms.from_r2('hf/x/y/' + 'e' * 40 + '/config.json', self.dest, {'blob': blob, 'size': len(small)}))
        self.s3.objects[ms.listen_key('tiny')] = small
        self.assertTrue(ms.from_r2(ms.listen_key('tiny'), self.dest, {'sha1': hashlib.sha1(small).hexdigest()}))

    def test_r2_down(self):
        self.s3.objects[self.key] = self.data
        self.s3.down = True
        self.called = False
        self.assertEqual(ms.get(self.key, self.dest, self.check, self.source), 'source')
        self.assertIn('R2', ms.state()['fallbacks'][-1]['why'])

    def test_resumed(self):
        self.s3.objects[self.key] = self.data
        with open(self.dest + '.r2part', 'wb') as f:
            f.write(self.data[:100000])
        self.assertTrue(ms.from_r2(self.key, self.dest, self.check))
        self.assertEqual(open(self.dest, 'rb').read(), self.data)

    def test_cli_fetch(self):
        self.s3.objects[self.key] = self.data
        self.assertEqual(ms.main(['fetch', self.key, self.dest, '--sha256', self.check['sha256'], '--size', str(len(self.data))]), 0)


class Upload(Base):
    def setUp(self):
        super().setUp()
        self.connect()
        ms.PART = 4096
        self.data = os.urandom(4096 * 5 + 100)
        self.path = os.path.join(self.work, 'big.bin')
        open(self.path, 'wb').write(self.data)
        self.c = ms.config()

    def test_multipart(self):
        ms.upload_file(self.c, 'hf/a/b/main/big.bin', self.path, len(self.data))
        self.assertEqual(self.s3.objects['hf/a/b/main/big.bin'], self.data)
        self.assertEqual(self.s3.parts_put, 6)
        self.assertNotIn('hf/a/b/main/big.bin', ms.state().get('multipart') or {})

    def test_resumed(self):
        self.s3.fail_part_after = 2
        with self.assertRaises(Exception):
            ms.upload_file(self.c, 'hf/a/b/main/big.bin', self.path, len(self.data), resume=ms.state().get('multipart'))
        self.assertIn('hf/a/b/main/big.bin', ms.state()['multipart'])
        self.s3.fail_part_after = None
        ms.upload_file(self.c, 'hf/a/b/main/big.bin', self.path, len(self.data), resume=ms.state().get('multipart'))
        self.assertEqual(self.s3.objects['hf/a/b/main/big.bin'], self.data)
        self.assertEqual(self.s3.parts_put, 6)               # the 2 R2 had weren't sent again

    def test_waits_while_a_game_runs(self):
        open(os.environ['HEARTH_MODEL_STORE_PLAYING'], 'w').close()
        t = threading.Thread(target=ms.upload_file, args=(self.c, 'hf/a/b/main/big.bin', self.path, len(self.data)),
                             kwargs={'wait': ms._waiter()})
        t.start()
        time.sleep(0.5)
        self.assertEqual(self.s3.parts_put, 0)
        self.assertTrue(ms.state()['upload']['waiting'])
        os.remove(os.environ['HEARTH_MODEL_STORE_PLAYING'])
        t.join(10)
        self.assertEqual(self.s3.objects['hf/a/b/main/big.bin'], self.data)
        self.assertFalse(ms.state()['upload']['waiting'])

    def test_upload_what_this_pc_has(self):
        models = os.path.join(TMP, 'listen', 'models')
        os.makedirs(models)
        open(os.path.join(models, 'ggml-tiny.bin'), 'wb').write(self.data)
        snap = os.path.join(TMP, 'forge', 'models', 'hub', 'models--tencent--Hunyuan3D-2', 'snapshots', 'f' * 40, 'sub')
        os.makedirs(snap)
        open(os.path.join(snap, 'config.json'), 'wb').write(b'{}')
        open(os.path.join(snap, 'half.bin.part'), 'wb').write(b'not yet')
        st = ms.status()
        self.assertEqual(st['local']['missing'], 2)
        r = ms.upload_all()
        self.assertEqual(r.get('sent'), 2, r)
        self.assertEqual(self.s3.objects[ms.listen_key('tiny')], self.data)
        self.assertEqual(self.s3.objects['hf/tencent/Hunyuan3D-2/' + 'f' * 40 + '/sub/config.json'], b'{}')
        self.assertEqual(len(self.s3.objects), 2)               # never a half-downloaded file
        n = self.s3.parts_put
        r = ms.upload_all()
        self.assertEqual(r['sent'], 0)                          # only what's missing
        self.assertEqual(self.s3.parts_put, n)
        st = ms.status()
        self.assertEqual(st['local']['missing'], 0)
        self.assertEqual(st['stored']['objects'], 2)

    def test_keep_uploading_new_ones(self):
        dest = os.path.join(self.work, 'new.bin')
        key = 'hf/a/b/' + '1' * 40 + '/new.bin'
        ms.get(key, dest, {'sha256': sha(self.data)}, lambda: open(dest, 'wb').write(self.data))
        self.assertNotIn(key, self.s3.objects)                  # off: nothing sent
        ms.set_key('keepUploading', 'on')
        os.remove(dest)
        ms.get(key, dest, {'sha256': sha(self.data)}, lambda: open(dest, 'wb').write(self.data))
        self.assertEqual(self.s3.objects[key], self.data)

    def test_keep_uploading_needs_a_bucket(self):
        ms.remove()
        with self.assertRaises(ms.Fail):
            ms.set_key('keepUploading', 'on')


class Pictures(Base):
    """His own picture models (ComfyUI's models folders, put there by hand): sent under their SHA-256 and brought
    back onto another PC from the bucket, checked (the owner, Dec 20: "That include my picture models")."""
    def setUp(self):
        super().setUp()
        self.connect()
        self.comfy = os.path.join(TMP, 'comfy')
        self.ckpt = os.urandom(9000)
        self.lora = os.urandom(3000)
        for folder, name, data in (('checkpoints', 'juggernaut-xl.safetensors', self.ckpt), ('loras', 'style/ink.safetensors', self.lora)):
            p = os.path.join(self.comfy, 'models', folder, *name.split('/'))
            os.makedirs(os.path.dirname(p), exist_ok=True)
            with open(p, 'wb') as f:
                f.write(data)
        with open(os.path.join(self.comfy, 'models', 'checkpoints', 'put_checkpoints_here'), 'w') as f:
            f.write('')

    def test_sent_under_their_hash_and_brought_back(self):
        st = ms.status()
        self.assertEqual(st['pictures']['here'], 2)
        self.assertEqual(st['local']['missing'], 2)
        r = ms.upload_all()
        self.assertEqual(r.get('sent'), 2, r)
        ck = 'comfy/checkpoints/%s/juggernaut-xl.safetensors' % sha(self.ckpt)
        self.assertEqual(self.s3.objects[ck], self.ckpt)
        self.assertEqual(self.s3.objects['comfy/loras/%s/style/ink.safetensors' % sha(self.lora)], self.lora)
        self.assertEqual(ms.status()['local']['missing'], 0)          # its hash is remembered, not worked out again
        # another PC (nothing in its ComfyUI): Put them on this PC
        shutil.rmtree(os.path.join(self.comfy, 'models'))
        st = ms.status()
        self.assertEqual(st['pictures']['notHere'], 2)
        r = ms.main(['pictures-restore'])
        self.assertEqual(r, 0)
        self.assertEqual(open(os.path.join(self.comfy, 'models', 'checkpoints', 'juggernaut-xl.safetensors'), 'rb').read(), self.ckpt)
        self.assertEqual(open(os.path.join(self.comfy, 'models', 'loras', 'style', 'ink.safetensors'), 'rb').read(), self.lora)
        self.assertEqual(ms.status()['pictures']['notHere'], 0)

    def test_a_bad_copy_isnt_put_in_place(self):
        bad = 'comfy/checkpoints/%s/other.safetensors' % ('0' * 64)
        self.s3.objects[bad] = b'not that file'
        r = ms.restore_run()
        self.assertFalse(os.path.exists(os.path.join(self.comfy, 'models', 'checkpoints', 'other.safetensors')))
        self.assertIn('didn\'t come', r['error'])

    def test_one_already_there_is_never_replaced(self):
        ms.upload_all()
        p = os.path.join(self.comfy, 'models', 'checkpoints', 'juggernaut-xl.safetensors')
        with open(p, 'wb') as f:
            f.write(b'his newer file')
        ms.restore_run()
        self.assertEqual(open(p, 'rb').read(), b'his newer file')


class HfCache(Base):
    def test_seeds_hugging_faces_own_cache(self):
        self.connect()
        data = b'weights' * 1000
        commit = '2' * 40
        self.s3.objects['hf/k2-fsa/OmniVoice/%s/model.safetensors' % commit] = data
        hub = os.path.join(TMP, 'cache', 'huggingface', 'hub')
        n = ms.hf_seed('k2-fsa/OmniVoice', [{'path': 'model.safetensors', 'size': len(data), 'sha256': sha(data)},
                                           {'path': 'other.bin', 'size': 3, 'sha256': sha(b'abc')}], commit, hub)
        self.assertEqual(n, 1)
        p = os.path.join(hub, 'models--k2-fsa--OmniVoice', 'snapshots', commit, 'model.safetensors')
        self.assertEqual(open(p, 'rb').read(), data)
        self.assertTrue(os.path.islink(p))
        self.assertEqual(open(os.path.join(hub, 'models--k2-fsa--OmniVoice', 'refs', 'main')).read(), commit)


if __name__ == '__main__':
    unittest.main()
