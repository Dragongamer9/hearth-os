"""The first-run tour comes up once. Mantel starts it (FirstTour.qml), but Mantel comes from the Hearth Store and labwc's autostart with
Hearth OS: next to an autostart that still starts the tour, Mantel leaves it to that one."""
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
# (as released, and as it was for a while after)
RELEASED = '  (sleep 6; hearth-tools --app welcome --first-run >/dev/null 2>&1) &\n'
WAITING = '   done\n   hearth-tools --app welcome --first-run >/dev/null 2>&1) &\n'


class TourOnce(unittest.TestCase):
    def due(self, autostart, seen=False):
        """Whether Mantel would show the tour: its own check, run for real."""
        qml = (ROOT / 'hosts/linux/desktop/shell/FirstTour.qml').read_text(encoding='utf-8')
        check = json.loads(re.search(r'command: (\["sh", "-c", ".*"\])\n', qml)[1])
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            (d / 'bin').mkdir(); (d / 'data/nimbus').mkdir(parents=True); (d / 'share/desktop/labwc').mkdir(parents=True)
            (d / 'bin/hearth-tools').write_text('#!/bin/sh\n'); (d / 'bin/hearth-tools').chmod(0o755)
            if autostart is not None:
                (d / 'share/desktop/labwc/autostart').write_text(autostart)
            if seen:
                (d / 'data/nimbus/welcome-done').write_text('x')
            env = dict(os.environ, PATH=f"{d}/bin:{os.environ['PATH']}", XDG_DATA_HOME=str(d / 'data'), NIMBUS_SHARE=str(d / 'share'))
            return subprocess.run(check, env=env).returncode == 0

    def test_todays_autostart_leaves_it_to_mantel(self):
        self.assertTrue(self.due((ROOT / 'hosts/linux/desktop/labwc/autostart').read_text(encoding='utf-8')))
        self.assertTrue(self.due(None))

    def test_an_older_autostart_keeps_it(self):
        self.assertFalse(self.due(RELEASED))
        self.assertFalse(self.due(WAITING))
        self.assertTrue(self.due('# ' + RELEASED))

    def test_not_again(self):
        self.assertFalse(self.due(None, seen=True))


if __name__ == '__main__':
    unittest.main()
