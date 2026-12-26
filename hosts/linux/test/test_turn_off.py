"""Turning off (.github/scripts/debian-turn-off-vm.sh): the check names what it waited for, and leaves nothing of its own in the way (Dec 26,
2026: a test's own root shell, which ignores SIGTERM, was measured as 91 seconds of Hearth OS)."""
import importlib.util
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
WATCH = ROOT / '.github/scripts/turn-off-watch.py'
spec = importlib.util.spec_from_file_location('watch', WATCH)
watch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(watch)


class TurnOff(unittest.TestCase):
    def test_it_names_what_it_waited_for(self):
        r = watch.read([(1, 'Linux'), (60, 'HCI| TURN-OFF 5'), (61, 'systemd[1]: Stopping stubborn.service...'), (62, 'systemd[1]: Stopped sddm.service'),
                        (151, "systemd[1]: stubborn.service: State 'stop-sigterm' timed out. Killing."), (152, 'Power down')], 153)
        self.assertEqual((r['took'], r['gap']), (93, 89))
        self.assertIn('Stopped sddm', r['before'][-1])
        self.assertIn('stubborn.service', r['slow'][0])
        self.assertIsNone(watch.read([(1, 'Linux')], 9)['took'], 'it never got there')
        self.assertIsNone(watch.read([(1, 'HCI| TURN-OFF 1')], None)['took'], 'it was ended by the check')

    def test_it_runs(self):
        with tempfile.TemporaryDirectory() as d:
            r = subprocess.run([sys.executable, str(WATCH), d + '/log', '20', 'sh', '-c', 'echo "HCI| TURN-OFF 1"; sleep 0.6; echo bye'], capture_output=True, text=True, timeout=30)
            v = json.loads(r.stdout)
            self.assertTrue(0.4 < v['took'] < 5, v)
            self.assertIn('bye', pathlib.Path(d, 'log').read_text())

    def test_no_shell_of_its_own_stays(self):
        t = (ROOT / '.github/scripts/debian-turn-off-vm.sh').read_text()
        self.assertNotIn('StandardInput=tty', t)
        self.assertNotIn('--norc', t)


if __name__ == '__main__':
    unittest.main()
