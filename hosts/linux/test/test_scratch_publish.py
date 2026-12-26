"""Updates for Hearth from scratch, on their way to the Hearth Store: made ready (os-bases/scratch/publish/publish.py), put into the
list, and the list checked (tools/store-check.py). Nothing is published or signed here."""
import copy
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..')
PUBLISH = os.path.join(ROOT, 'os-bases/scratch/publish/publish.py')
CHECK = os.path.join(ROOT, 'tools/store-check.py')
URL = 'https://github.com/x/y/releases/download/t'
spec = importlib.util.spec_from_file_location('store_check', CHECK)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


class ScratchPublish(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.d = t.name
        for n, b in (('system', b'hsqs' + bytes(range(256)) * 12000), ('kernel', b'MZ' + b'k' * 5000), ('ucode', b'u' * 700), ('part', b'hsqs' + b'p' * 900)):
            with open(os.path.join(self.d, n), 'wb') as f:
                f.write(b)
        with open(os.path.join(self.d, 'list.json'), 'w') as f:
            json.dump({'serial': 7, 'apps': [{'id': 'a', 'name': 'A'}]}, f)

    def run_(self, *a, ok=True):
        r = subprocess.run([sys.executable, PUBLISH, *a], cwd=self.d, capture_output=True, text=True, env=dict(os.environ, PIECE_MB='1'))
        self.assertEqual(r.returncode == 0, ok, r.stdout + r.stderr)
        return r.stdout

    def lst(self):
        with open(os.path.join(self.d, 'list.json')) as f:
            return json.load(f)

    def test_a_system_and_a_part_go_into_the_list_and_replace_older_ones(self):
        self.run_('system', '1', 'system', 'kernel', 'ucode', URL, 'out', 'First')
        self.run_('part', 'hearth-boot', '1', 'part', URL, 'boot')
        self.run_('add', 'list.json', 'out/entry.json', 'boot/entry.json')
        self.run_('system', '2', 'system', 'kernel', '-', URL, 'out')
        self.run_('part', 'mesa', '2', 'part', URL, 'mesa', '--needs', 'hearth-boot=1')
        self.run_('add', 'list.json', 'out/entry.json', 'mesa/entry.json')
        v = self.lst()
        self.assertEqual((v['serial'], [s['version'] for s in v['systems']], [l['id'] for l in v['layers']]), (9, ['2'], ['hearth-boot', 'mesa']))
        self.assertEqual(check.problems(v), [])
        f = v['systems'][0]['files']['system.sqfs']
        self.assertEqual(len(f['pieces']), 3)
        whole = b''.join(open(os.path.join(self.d, 'out', p['url'].rsplit('/', 1)[1]), 'rb').read() for p in f['pieces'])
        self.assertEqual(whole, open(os.path.join(self.d, 'system'), 'rb').read())

    def test_what_a_pc_would_refuse_never_gets_into_the_list(self):
        self.run_('system', '1', 'kernel', 'kernel', '-', URL, 'out', ok=False)
        self.run_('system', '../1', 'system', 'kernel', '-', URL, 'out', ok=False)
        self.run_('system', '1', 'system', 'kernel', '-', 'http://x', 'out', ok=False)
        self.run_('part', 'system', '1', 'part', URL, 'out', ok=False)
        self.run_('system', '1', 'system', 'kernel', '-', URL, 'out')
        self.run_('part', 'mesa', '1', 'part', URL, 'mesa')
        self.run_('add', 'list.json', 'out/entry.json', 'mesa/entry.json')
        good = self.lst()
        self.assertEqual(check.problems(good), [])
        for change in (lambda v: v['systems'][0]['files']['system.sqfs']['pieces'].pop(), lambda v: v['systems'][0]['files'].pop('linux.efi'), lambda v: v['systems'].append(v['systems'][0]), lambda v: v['layers'][0].update(url='http://x'),
                       lambda v: v['layers'][0].update(sha256='x'), lambda v: v['layers'][0].update(needs={'glibc': '3'}), lambda v: v['layers'][0].update(version='a b'), lambda v: v.update(layers={})):
            v = copy.deepcopy(good)
            change(v)
            self.assertTrue(check.problems(v))


if __name__ == '__main__':
    unittest.main()
