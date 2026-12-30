#!/usr/bin/env python3
"""Bug hunt #93 (hearth-logs #118 and #137): when KDE Plasma ended at once, the session sent the PC to Steam Game Mode,
Steam Game Mode failed and sent it back, round and round every 1 to 3 s, past the pause after two Steam failures. The
Plasma branch now checks the same two things the no-KDE branch does."""
import pathlib
import re
import subprocess
import tempfile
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


class SigningOutHolds(unittest.TestCase):
    """Dec 30, 2026 (Hearth from scratch, in a virtual PC): signing out in the seconds between two modes was forgotten, and the desktop came up."""

    def watch(self, next_file, alive_for):
        """switch_watch for the desktop with a clock of its own; the desktop closes at the ALIVE_FOR-th thing it's asked. What was done, in order."""
        fn = SESSION[SESSION.index('end_desktop() {'):SESSION.index('SWITCH_WATCH=$!')].replace(') >/dev/null 2>&1 &', ')')
        script = 'NEXT=%s; RUN=/tmp; T=%s.t; echo 100 > $T; date() { cat $T; }; sleep() { echo $(( $(cat $T) + 1 )) > $T; [ $(cat $T) -lt 200 ] || exit 0; }; log() { echo "$@"; }; session_part_ok() { :; }; pgrep() { return 0; }\n' % (next_file, next_file) \
            + 'n=0; pkill() { [ "$5" = firebox ] || return 1; echo "$1"; n=$((n + 1)); [ $n -ge %d ] && exit 0; return 0; }\n' % alive_for + fn + '\n}\nswitch_watch desktop'
        return subprocess.run(['bash', '-c', script], capture_output=True, text=True, timeout=60).stdout.split('\n')

    def test_a_desktop_that_came_up_after_that_is_ended(self):
        with tempfile.NamedTemporaryFile('w') as f:
            f.write('logout\n')
            f.flush()
            out = self.watch(f.name, 1)
            self.assertIn('-TERM', out)
            self.assertNotIn('-KILL', out)
            out = self.watch(f.name, 2)
            self.assertLess(out.index('-TERM'), out.index('-KILL'))

    def test_nothing_is_ended_when_nobody_asked(self):
        with tempfile.NamedTemporaryFile('w') as f:
            out = self.watch(f.name, 1)
            self.assertNotIn('-TERM', out)

    def test_asked_for_before_the_next_mode_starts(self):
        loop = SESSION[SESSION.index('rm -f "$NEXT"\nwhile :; do'):]
        self.assertLess(loop.index('= logout ]; then log "signing out: asked for between two modes"'), loop.index('run_hearth_mode'))


if __name__ == '__main__':
    unittest.main()
