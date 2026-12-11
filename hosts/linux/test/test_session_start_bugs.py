#!/usr/bin/env python3
"""Bug hunt #93 (hearth-logs #118 and #137): when KDE Plasma ended at once, the session sent the PC to Steam Game Mode,
Steam Game Mode failed and sent it back, round and round every 1 to 3 s, past the pause after two Steam failures. The
Plasma branch now checks the same two things the no-KDE branch does."""
import pathlib
import re
import unittest

SESSION = (pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/session/nimbus-session').read_text()


class PlasmaNoLoop(unittest.TestCase):
    def test_a_plasma_that_ends_at_once_never_goes_back_to_a_failed_steam_game_mode(self):
        plasma = re.search(r'^run_plasma\(\) \{\n.*?^\}\n', SESSION, re.M | re.S).group(0)
        tail = plasma[plasma.index('KDE Plasma ended within 20 s of starting; Steam Game Mode instead') - 200:]
        self.assertIn('[ ! -s "$RUN/hearth-steam-mode-failed" ] && ! steam_paused', tail)
        self.assertIn('last resort: Hearth\'s Game Mode', tail)
        self.assertIn('echo logout >"$NEXT"', tail, 'nothing else can start: it stops instead of going round')


class PowerServiceNeverWaitedFor(unittest.TestCase):
    def test_game_mode_never_waits_for_steamos_manager(self):
        # bug hunt #99
        self.assertIn('systemctl --user --no-block start steamos-manager.service', SESSION)
        self.assertNotIn('systemctl --user start steamos-manager.service', SESSION)


if __name__ == '__main__':
    unittest.main()
