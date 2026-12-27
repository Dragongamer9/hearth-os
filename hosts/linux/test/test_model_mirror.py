"""The model mirror (.github/scripts/model-mirror.py, model-mirror.yml): each file streamed from its source into
hearth-models a part at a time, checked against its published hash before the upload completes (a wrong one aborted:
the bucket never holds it), what's there skipped, only ever hearth-models, and the shards cut to size. Against the
stand-in R2 (fake_s3.py) and a stand-in source; nothing leaves this PC."""
import hashlib
import importlib.machinery
import importlib.util
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import fake_s3  # noqa: E402

loader = importlib.machinery.SourceFileLoader('model_mirror', os.path.join(ROOT, '.github', 'scripts', 'model-mirror.py'))
spec = importlib.util.spec_from_loader('model_mirror', loader)
mm = importlib.util.module_from_spec(spec)
loader.exec_module(mm)


MIRROR_ENV = {'R2_ACCOUNT_ID': 'test', 'R2_ACCESS_KEY_ID': fake_s3.ACCESS, 'R2_SECRET_ACCESS_KEY': fake_s3.SECRET}


class Mirror(unittest.TestCase):
    def setUp(self):
        saved = {k: os.environ.get(k) for k in list(MIRROR_ENV) + ['HF_TOKEN', 'MODEL_MIRROR_ENDPOINT']}
        self.addCleanup(lambda: [os.environ.pop(k, None) if v is None else os.environ.__setitem__(k, v) for k, v in saved.items()])
        os.environ.update(MIRROR_ENV)
        os.environ.pop('HF_TOKEN', None)
        self.s3 = fake_s3.FakeS3()
        self.addCleanup(self.s3.close)
        os.environ['MODEL_MIRROR_ENDPOINT'] = self.s3.endpoint
        self.big = os.urandom(5000 * 4 + 7)
        self.src = fake_s3.Files({'/big.bin': self.big, '/small.json': b'{"x": 1}'})
        self.addCleanup(self.src.close)
        self.part = mm.ms.PART
        mm.ms.PART = 5000
        self.addCleanup(setattr, mm.ms, 'PART', self.part)
        self.c = mm.r2()

    def item(self, **kw):
        it = {'group': 'forge:test', 'key': 'hf/a/b/' + '0' * 40 + '/big.bin', 'size': len(self.big),
              'url': self.src.base + '/big.bin', 'sha256': hashlib.sha256(self.big).hexdigest(), 'auth': 'hf'}
        it.update(kw)
        return it

    def test_streamed_in_parts_and_checked(self):
        n = mm.copy_one(self.c, self.item(), False)
        self.assertEqual(n, len(self.big))
        self.assertEqual(self.s3.objects['hf/a/b/' + '0' * 40 + '/big.bin'], self.big)
        self.assertEqual(self.s3.parts_put, 5)

    def test_a_wrong_hash_is_never_kept(self):
        with self.assertRaises(mm.ms.Fail):
            mm.copy_one(self.c, self.item(sha256='0' * 64), False)
        self.assertEqual(self.s3.objects, {})
        self.assertEqual(self.s3.uploads, {})                    # the multipart upload was aborted
        with self.assertRaises(mm.ms.Fail):
            mm.copy_one(self.c, self.item(key='hf/a/b/main/small.json', url=self.src.base + '/small.json', size=8, sha256='1' * 64), False)
        self.assertEqual(self.s3.objects, {})

    def test_small_with_git_blob_hash(self):
        data = b'{"x": 1}'
        blob = hashlib.sha1(b'blob %d\0' % len(data) + data).hexdigest()
        mm.copy_one(self.c, self.item(key='hf/a/b/main/small.json', url=self.src.base + '/small.json', size=len(data), sha256='', blob=blob), False)
        self.assertEqual(self.s3.objects['hf/a/b/main/small.json'], data)

    def test_dry_run_copies_nothing(self):
        self.assertEqual(mm.copy_one(self.c, self.item(), True), len(self.big))
        self.assertEqual(self.s3.objects, {})
        self.assertEqual(self.src.hits, [])

    def test_only_hearth_models(self):
        self.assertEqual(mm.BUCKET, 'hearth-models')
        bad = dict(self.c, bucket='hearth-os')
        with self.assertRaises(SystemExit):
            mm.copy_one(bad, self.item(), False)
        self.assertEqual(self.s3.log, [])

    def test_plan_skips_whats_there_and_cuts_shards(self):
        items = [self.item(key='hf/a/b/main/f%d.bin' % i, size=400) for i in range(5)]
        self.s3.objects['hf/a/b/main/f0.bin'] = b'x' * 400

        def fake_part(want, skipped):
            skipped.append({'group': 'forge:gated', 'repo': 'x/y', 'why': 'gated'})
            return [i for i in items if want(i['group'])]
        old = mm.PARTS
        mm.PARTS = (fake_part,)
        try:
            p = mm.plan('all', 1000 / 1e9)
            self.assertEqual(p['items'], 5)
            self.assertEqual(p['there'], 1)
            self.assertEqual([len(s) for s in p['shards']], [2, 2])
            self.assertEqual(p['skipped'][0]['why'], 'gated')
            self.assertEqual(mm.plan('listen', 1)['items'], 0)
            self.assertEqual(mm.plan('forge', 1)['items'], 5)
            self.assertEqual(mm.plan('forge:test', 1)['items'], 5)
            self.assertEqual(mm.plan('imagine', 1)['items'], 0)
            items[0]['group'] = 'video'
            items[1]['group'] = 'forge:wan-2-2'
            self.assertEqual(mm.plan('imagine', 1)['items'], 2)
        finally:
            mm.PARTS = old

    def test_secrets_never_printed(self):
        with tempfile.TemporaryDirectory() as d:
            pth = os.path.join(d, 'plan.json')
            json.dump({'shards': [[self.item()]]}, open(pth, 'w'))
            import io
            import contextlib
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                mm.copy(pth, 0, False)
            self.assertNotIn(fake_s3.SECRET, out.getvalue())
            self.assertNotIn(fake_s3.ACCESS, out.getvalue())
            self.assertIn('copied', out.getvalue())

    def refuse(self, *codes):
        """The source answers these codes first, then the real file."""
        real, left = mm._opener, list(codes)

        class Op:
            def open(self, req, timeout=0):
                if left:
                    raise mm.urllib.error.HTTPError(req.full_url, left.pop(0), 'no', {}, None)
                return real().open(req, timeout=timeout)
        mm._opener = Op
        self.addCleanup(setattr, mm, '_opener', real)

    def test_a_gated_model_is_never_blamed_on_the_r2_key(self):
        # Dec 21: 46 of Meta's and Stability's gated files said "R2 didn't take your key (401)"
        self.refuse(401)
        with self.assertRaises(mm.ms.Fail) as e:
            mm.copy_retry(self.c, self.item(), False, sleep=lambda s: None)
        self.assertIn('HF_TOKEN', str(e.exception))
        self.assertNotIn('R2', str(e.exception))

    def test_a_stumble_is_tried_again(self):
        # Dec 21: one 502 lost Hunyuan3D 2 turbo's VAE
        self.refuse(502, 503)
        self.assertEqual(mm.copy_retry(self.c, self.item(), False, sleep=lambda s: None), len(self.big))
        self.assertEqual(self.s3.objects[self.item()['key']], self.big)

    def test_a_missing_file_is_not_tried_again(self):
        self.refuse(404)
        waits = []
        with self.assertRaises(mm.ms.Fail):
            mm.copy_retry(self.c, self.item(), False, sleep=waits.append)
        self.assertEqual(waits, [])


if __name__ == '__main__':
    unittest.main()
