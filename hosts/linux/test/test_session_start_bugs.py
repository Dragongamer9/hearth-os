#!/usr/bin/env python3
"""Bug hunt #93 (hearth-logs #118 and #137): when KDE Plasma ended at once, the session sent the PC to Steam Game Mode,
Steam Game Mode failed and sent it back, round and round every 1 to 3 s, past the pause after two Steam failures. The
Plasma branch now checks the same two things the no-KDE branch does."""
import pathlib
import re
import unittest

SESSION = (pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/session/nimbus-session').read_text()


class PlasmaNoLoop(unittest.TestCase):
    def test_kde_plasma_is_gone_so_it_can_never_loop_with_steam_game_mode(self):
        # bug hunt #93 was KDE Plasma and Steam Game Mode sending each other round; Plasma was removed (Dec 10, 2026)
        self.assertNotIn('startplasma-wayland', SESSION)
        self.assertNotIn('run_plasma', SESSION)


class PowerServiceNeverWaitedFor(unittest.TestCase):
    def test_game_mode_never_waits_for_steamos_manager(self):
        # bug hunt #99
        self.assertIn('systemctl --user --no-block start steamos-manager.service', SESSION)
        self.assertNotIn('systemctl --user start steamos-manager.service', SESSION)


if __name__ == '__main__':
    unittest.main()
