"""Hearth's own programs collect what they start (the owner's laptop, Dec 2026: leftover zombie processes). In Rust a dropped
Child is never collected; in Python one is only when the next program is started."""
import re
import subprocess
import sys
import time
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.dont_write_bytecode = True
sys.path.insert(0, str(SHELL))
import hearth_settings_io as sio  # noqa: E402

RUST = [ROOT / 'hosts/hearth-ui/src', ROOT / 'hosts/hearth-ui/apps', ROOT / 'hosts/hearth-link/src', ROOT / 'hosts/pc-remote-play/src']
# Thrown away right after starting: `let _ = ...spawn();`, `.spawn().is_ok()`, `.spawn().is_err()`, `.spawn().map(|_| ())`.
DROPPED = re.compile(r'(?:let _ = [^;{}]*(?:Command|cmd|stream)\b[^;{}]*\.spawn\(\)\s*;)|\.spawn\(\)\s*\.(?:is_ok|is_err)\(\)|\.spawn\(\)\s*\.map\(\|_\| \(\)\)')


class NoZombies(unittest.TestCase):
    def test_rust_programs_are_collected(self):
        found = []
        for d in RUST:
            for f in sorted(d.rglob('*.rs')):
                if 'apps/settings/' in f.as_posix():
                    continue                             # being reworked on its own branch
                t = f.read_text()
                found += ['%s:%d' % (f.relative_to(ROOT), t.count('\n', 0, m.start()) + 1) for m in DROPPED.finditer(t)]
        self.assertEqual(found, [], 'use hearth_ui::run::reap (hearth_core::procs::detach)')

    def test_reap_collects(self):
        p = subprocess.Popen(['true'])
        sio.reap(p)
        end = time.time() + 5
        while time.time() < end and p.returncode is None:
            time.sleep(0.02)
        self.assertEqual(p.returncode, 0)

    def test_the_services_that_run_all_day_use_it(self):
        self.assertIn('threading.Thread(target=p.wait, daemon=True).start()', (SHELL / 'hearth-portal').read_text())
        self.assertIn('sio.reap(subprocess.Popen([\'notify-send\'', (SHELL / 'hearth-vnc').read_text())
        self.assertIn('sio.reap(holder)', (SHELL / 'hearth-remote-desktop').read_text())


if __name__ == '__main__':
    unittest.main()
