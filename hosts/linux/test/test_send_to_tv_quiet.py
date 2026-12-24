#!/usr/bin/env python3
"""Send to TV (os/system_files/usr/bin/hearth-send-to-tv) without Hearth Link: asking which TVs there are says nothing on the screen
("Couldn't send it to the TV" came up twice at sign-in without anybody asking, Dec 24, 2026); sending something does."""
import json
import os
import subprocess
import sys
import tempfile
import unittest

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'os', 'system_files', 'usr', 'bin', 'hearth-send-to-tv')


class Quiet(unittest.TestCase):
    def run_tool(self, *args):
        """(code, what it printed, the notices it showed)"""
        with tempfile.TemporaryDirectory() as d:
            said = os.path.join(d, 'said')
            with open(os.path.join(d, 'notify-send'), 'w') as f:
                f.write('#!/bin/sh\necho "$@" >> "%s"\n' % said)
            os.chmod(os.path.join(d, 'notify-send'), 0o755)
            env = dict(os.environ, PATH=d + ':' + os.environ['PATH'], HEARTH_LINK_SOCKET=os.path.join(d, 'nobody.sock'))
            r = subprocess.run([sys.executable, TOOL, *args], capture_output=True, text=True, env=env, timeout=30)
            for _ in range(40):
                if os.path.exists(said) or '--list' in args or '--json' in args:
                    break
                import time
                time.sleep(0.05)
            return r.returncode, r.stdout, open(said).read() if os.path.exists(said) else ''

    def test_asking_which_tvs_shows_nothing(self):
        code, out, said = self.run_tool('--list')
        self.assertEqual((code, said), (1, ''))
        self.assertEqual(json.loads(out)['tvs'], [])
        self.assertIn('Hearth Link', json.loads(out)['error'])

    def test_sending_says_why_it_could_not(self):
        code, _, said = self.run_tool('https://example.com/a.mp4')
        self.assertEqual(code, 1)
        self.assertIn("Couldn't send it to the TV", said)


if __name__ == '__main__':
    unittest.main()
