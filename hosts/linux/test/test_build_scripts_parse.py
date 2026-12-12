#!/usr/bin/env python3
"""Bug hunt #56: a merge left a stray quote in the Debian image's build.sh, so the image couldn't be built at all.
Every shell script outside archive/ must at least parse."""
import pathlib
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]


class ScriptsParse(unittest.TestCase):
    def test_every_shell_script_parses(self):
        files = subprocess.run(['git', 'ls-files', '*.sh'], cwd=ROOT, capture_output=True, text=True).stdout.split()
        bad = []
        for f in files:
            if f.startswith('archive/'):
                continue
            r = subprocess.run(['bash', '-n', str(ROOT / f)], capture_output=True, text=True)
            if r.returncode:
                bad.append(f + ': ' + r.stderr.strip().splitlines()[0])
        self.assertEqual(bad, [])


if __name__ == '__main__':
    unittest.main()
