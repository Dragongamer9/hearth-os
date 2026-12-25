"""The Store's "Open" on Session started a whole second desktop in a window of the first (an HP Chromebook, Dec 24, 2026:
"labwc - WL-1"). The session says no when a desktop of Hearth's started it, and only then."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
TEXT = (ROOT / 'hosts/linux/session/nimbus-session').read_text()
GUARD = TEXT[TEXT.index('have() {'):TEXT.index("\nfi\n", TEXT.index('# Never a desktop inside the desktop')) + 4]


class Nested(unittest.TestCase):
    def go(self, **env):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d, 'labwc')
            p.write_bytes(Path('/bin/sleep').resolve().read_bytes())
            p.chmod(0o755)
            multi = Path('/bin/sleep').resolve().name != 'sleep'
            wm = subprocess.Popen([str(p)] + (['sleep'] if multi else []) + ['20'])
            try:
                e = {'PATH': '/usr/bin:/bin', 'HEARTH_DESKTOP_PID': str(wm.pid), 'WAYLAND_DISPLAY': 'wayland-0', **env}
                return subprocess.run(['sh', '-c', GUARD + 'echo started'], capture_output=True, text=True, env=e).stdout.strip()
            finally:
                wm.kill()
                wm.wait()

    def test_never_inside_a_desktop(self):
        self.assertEqual(self.go(), '')

    def test_a_sign_in_always_starts(self):
        self.assertEqual(self.go(HEARTH_DESKTOP_PID='', WAYLAND_DISPLAY=''), 'started')
        self.assertEqual(self.go(WAYLAND_DISPLAY=''), 'started')
        self.assertEqual(self.go(HEARTH_DESKTOP_PID='999999999'), 'started', 'a left-over number')
        self.assertEqual(self.go(HEARTH_DESKTOP_PID=str(os.getpid())), 'started', 'some other program')

    def test_second_screens_and_players_start(self):
        self.assertEqual(self.go(HEARTH_SEAT='2'), 'started')
        self.assertEqual(self.go(HEARTH_SIDE='1'), 'started')


if __name__ == '__main__':
    unittest.main()
