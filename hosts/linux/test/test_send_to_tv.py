"""hearth-send-to-tv: only asking which TVs there are never puts a notice on the screen (Dec 24, 2026: everybody new was told
"Couldn't send it to the TV" on their first desktop, because Mantel's clipboard asks while Hearth Link is off)."""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

TOOL = pathlib.Path(__file__).resolve().parents[3] / 'os/system_files/usr/bin/hearth-send-to-tv'


class SendToTv(unittest.TestCase):
    def run_it(self, *args):
        with tempfile.TemporaryDirectory() as d:
            said = os.path.join(d, 'said')
            for n in ('notify-send', 'kdialog', 'zenity', 'gdbus', 'qdbus'):
                p = os.path.join(d, n)
                with open(p, 'w', encoding='utf-8') as f:
                    f.write('#!/bin/sh\necho "$0 $*" >> "%s"\n' % said)
                os.chmod(p, 0o755)
            e = {'PATH': d + ':/usr/bin:/bin', 'HOME': d, 'XDG_RUNTIME_DIR': d, 'HEARTH_LINK_SOCKET': os.path.join(d, 'none')}
            r = subprocess.run([sys.executable, '-B', str(TOOL), *args], capture_output=True, text=True, env=e, timeout=30)
            return r, os.path.exists(said)

    def test_asking_says_nothing_on_the_screen(self):
        r, said = self.run_it('--list')
        self.assertEqual(json.loads(r.stdout)['tvs'], [])
        self.assertFalse(said)

    def test_sending_that_fails_is_said(self):
        r, said = self.run_it('--tv', 'x', 'https://example.org/')
        self.assertEqual(r.returncode, 1)
        self.assertTrue(said, r.stderr)


if __name__ == '__main__':
    unittest.main()
