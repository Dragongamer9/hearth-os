#!/usr/bin/env python3
"""Bug hunt #97: leaving Steam Game Mode closed every gamescope of the user (pkill -x gamescope), a separate gamescope
window included. Now only the gamescope under Steam Game Mode's session is closed, and not one a game started inside it."""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import time
import unittest

MODE = (pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/session/nimbus-mode').read_text()


class OnlyTheModesGamescope(unittest.TestCase):
    def test_no_name_wide_kill_when_leaving_steam_game_mode(self):
        branch = MODE[MODE.index('    elif steam_up; then\n'):]
        branch = branch[:branch.index('    else')]
        self.assertNotIn('pkill', branch)
        self.assertIn('gs="$(mode_gamescopes)"', branch)

    def test_it_finds_the_modes_gamescope_and_not_others(self):
        fn = re.search(r'^mode_gamescopes\(\) \{\n.*?^\}\n', MODE, re.M | re.S).group(0)
        d = tempfile.mkdtemp()
        gs = os.path.join(d, 'gamescope')
        # a script named gamescope (its process name is the file's): a copied sleep quits on runners whose coreutils
        # is one multi-call program that looks at its own name
        with open(gs, 'w') as f:
            f.write('#!/bin/sh\nsleep "$@"\n')
        os.chmod(gs, 0o755)
        procs = []
        try:
            # the mode's session: a shell whose child is gamescope, which has a game's own gamescope inside it
            inner = subprocess.Popen(['sh', '-c', f'"{gs}" 30 & wait'])
            procs.append(inner)
            other = subprocess.Popen([gs, '30'])   # a separate gamescope window
            procs.append(other)
            time.sleep(0.5)
            out = subprocess.run(['sh', '-c', fn + f'steam_pid={inner.pid}; mode_gamescopes'], capture_output=True, text=True).stdout.split()
            self.assertEqual(len(out), 1)
            self.assertNotIn(str(other.pid), out)
        finally:
            for p in procs:
                subprocess.run(['pkill', '-P', str(p.pid)])
                p.kill()
            shutil.rmtree(d, ignore_errors=True)


if __name__ == '__main__':
    unittest.main()
