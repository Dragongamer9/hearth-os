"""Settings › Updates on Hearth from scratch: hearth-admin asks hearth-update, never bootc (Dec 23, 2026: the page said
"FileNotFoundError: No such file or directory: 'bootc'")."""
import json
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..')
ADMIN = os.path.join(ROOT, 'os/system_files/usr/libexec/nimbus/hearth-admin')
FAKE = '''#!/bin/sh
echo "$@" >> "%(d)s/asked"
case "$1" in
  status) echo '{"running": {"entry": "g2", "slot": "a", "title": "Mantel 9", "made": 1766500000, "parts": []}, "main": null, "before": {"entry": "a", "slot": "a", "title": "", "made": 0, "parts": []}, "waiting": %(w)s, "failed": null, "versions": {}}' ;;
  updates) echo '[{"id": "mesa", "name": "Graphics drivers", "version": "2", "newer": true}, {"id": "kernel", "name": "Kernel", "version": "1", "newer": false}]' ;;
  install) echo 'stage: {"stage": "download", "pct": 41.5, "text": "Getting Mesa: 41 of 100 MB"}'; echo 'stage: {broken'
     [ -e "%(d)s/nonet" ] && { echo "error: Mesa couldn't be downloaded: nothing more arrives"; exit 1; }; echo "result: {}" ;;
  back) [ -e "%(d)s/noback" ] && { echo "error: there is no Hearth before this one"; exit 1; }; echo "result: {}" ;;
esac
'''


class ScratchUpdates(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.fake('null')

    def fake(self, waiting):
        p = os.path.join(self.d, 'hearth-update')
        with open(p, 'w') as f:
            f.write(FAKE % {'d': self.d, 'w': waiting})
        os.chmod(p, 0o755)

    def ask(self, *words):
        code = ('import importlib.machinery, importlib.util, sys; sys.dont_write_bytecode = True; l = importlib.machinery.SourceFileLoader("a", %r); '
                's = importlib.util.spec_from_loader("a", l); m = importlib.util.module_from_spec(s); l.exec_module(m); %s') % (ADMIN, '; '.join(words))
        return subprocess.run([sys.executable, '-c', code], capture_output=True, text=True, env={'PATH': self.d + ':/usr/bin:/bin'})

    def last(self, r):
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return json.loads(r.stdout.strip().splitlines()[-1])

    def test_status_is_hearth_updates(self):
        s = self.last(self.ask('import json; print(json.dumps(m.bootc_status()))'))
        self.assertEqual((s['booted']['version'], s['staged'], s['available']), ('Mantel 9', None, None))
        self.assertEqual(s['rollback']['version'], 'the system it came with')

    def test_looking_and_getting(self):
        self.assertEqual(self.last(self.ask('m.update_check()'))['available']['version'], 'Graphics drivers 2')
        self.last(self.ask('m.update()'))
        self.assertIn('install mesa', open(os.path.join(self.d, 'asked')).read().splitlines())

    def test_a_download_says_how_far_it_is_and_why_it_stopped(self):
        r = self.ask('m.update()')
        self.assertIn('Getting Mesa: 41 of 100 MB', r.stdout)
        open(os.path.join(self.d, 'nonet'), 'w').close()
        r = self.ask('m.update()')
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("nothing more arrives", r.stdout + r.stderr)

    def test_waiting_for_a_restart(self):
        self.fake('{"entry": "g3", "slot": "a", "title": "Graphics drivers 2", "made": 1766600000, "parts": []}')
        s = self.last(self.ask('m.update_check()'))
        self.assertEqual((s['staged']['version'], s['available']), ('Graphics drivers 2', None))

    def test_going_back_says_why_not(self):
        self.last(self.ask('m.rollback()'))
        open(os.path.join(self.d, 'noback'), 'w').close()
        r = self.ask('m.rollback()')
        self.assertNotEqual(r.returncode, 0)
        self.assertIn('there is no Hearth before this one', r.stdout + r.stderr)


if __name__ == '__main__':
    unittest.main()
