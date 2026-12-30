#!/usr/bin/env python3
"""hearth_log.py: helpers started as Python starts them there, with a keeper of the test's own listening."""
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SHELL = os.path.abspath(os.path.join(HERE, '../../../../hosts/linux/desktop/shell'))


class Helpers(unittest.TestCase):
    def setUp(self):
        self.t = tempfile.TemporaryDirectory()
        self.d = os.path.join(self.t.name, 'hearth-log-test')
        self.run = os.path.join(self.t.name, 'run')
        os.makedirs(self.d)
        os.makedirs(os.path.join(self.run, 'waiting'))
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.s.bind(os.path.join(self.run, 'in'))
        self.s.setblocking(False)

    def tearDown(self):
        self.s.close()
        self.t.cleanup()

    def helper(self, text, *args, name='hearth-thing'):
        p = os.path.join(self.d, name)
        with open(p, 'w') as f:
            f.write(text)
        # (what the .pth does: the module first, then the program)
        boot = 'import sys; sys.orig_argv = ["python3"] + sys.argv[1:]; sys.path.insert(0, %r); import hearth_log; sys.path[0] = %r; sys.argv = sys.argv[1:]; import runpy; runpy.run_path(sys.argv[0], run_name="__main__")' % (HERE, SHELL)
        r = subprocess.run([sys.executable, '-B', '-c', boot, p, *args], capture_output=True, text=True, env=dict(os.environ, HEARTH_LOG_RUN=self.run, HOME=self.t.name, XDG_STATE_HOME=os.path.join(self.t.name, '.st')))
        out = []
        while True:
            try:
                out.append(json.loads(self.s.recv(65536)))
            except BlockingIOError:
                return r, out

    def test_one_that_went_well_says_nothing(self):
        self.assertEqual(self.helper('import sys\nprint("{}")\nsys.exit(0)')[1], [])

    def test_what_broke_it_and_where_without_names(self):
        r, v = self.helper('def f(n):\n    raise ValueError("The printer %s is out of paper" % n)\nf("Grandma" + "Q")', 'print')
        self.assertIn('Traceback', r.stderr)
        self.assertEqual((v[0]['l'], v[0]['p'], v[0]['w']), ('crash', 'thing', 'hearth-thing print broke: ValueError: The printer […] is out of paper at hearth-thing:2'))
        self.assertEqual(len(v), 1)

    def test_how_it_ended_when_not_well(self):
        v = self.helper('import sys\nsys.exit(3)', 'join', 'My Network')[1]
        self.assertEqual((v[0]['l'], v[0]['w'], v[0]['e']), ('error', 'hearth-thing join', 'it ended with 3'))
        self.assertNotIn('My Network', str(v))

    def test_one_that_stays(self):
        v = self.helper('import sys\nsys.exit(0)', 'serve')[1]
        self.assertEqual([x['w'] for x in v], ['hearth-thing serve starts', 'hearth-thing serve ends'])

    def test_one_that_changes_the_pc_says_what_it_did(self):
        v = self.helper('import sys\nsys.exit(0)', 'person-add', name='hearth-home-server-helper')[1]
        self.assertEqual([(x['p'], x['w'], x['e']) for x in v], [('home-server-helper', 'hearth-home-server-helper person-add', 'done')])
        self.assertEqual(self.helper('import sys\nsys.exit(0)', 'services', 'run', name='hearth-home-server-helper')[1], [])

    def test_settings_old_and_new(self):
        f = os.path.join(self.t.name, 'desktop.json')
        with open(f, 'w') as h:
            json.dump({'nightLight': False, 'wallpaper': '/home/x/a.png'}, h)
        v = self.helper('import hearth_settings_io as s\ns.merge_json(%r, {"nightLight": True, "wallpaper": "/home/x/me.png"}, "you")' % f)[1]
        self.assertEqual([x['w'] for x in v], ['a setting is saved in desktop.json: nightLight was false, now true; wallpaper was (their own), now (their own)'])

    def test_without_a_keeper_it_waits_in_the_file(self):
        self.s.close()
        os.unlink(os.path.join(self.run, 'in'))
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.s.setblocking(False)
        self.s.bind(os.path.join(self.t.name, 'other'))
        self.helper('import sys\nsys.exit(4)')
        with open(os.path.join(self.run, 'waiting', '%d.jsonl' % os.getuid())) as h:
            self.assertIn('it ended with 4', h.read())

    def test_somebody_elses_program_is_left_alone_and_costs_nothing(self):
        t = time.perf_counter()
        r = subprocess.run([sys.executable, '-B', '-c', 'import sys; sys.path.insert(0, %r); n = set(sys.modules); h = sys.excepthook; import hearth_log; print(sorted(set(sys.modules) - n), sys.excepthook is h)' % HERE], capture_output=True, text=True)
        self.assertEqual(r.stdout.strip(), "['hearth_log'] True")
        self.assertLess(time.perf_counter() - t, 5)


if __name__ == '__main__':
    unittest.main()
