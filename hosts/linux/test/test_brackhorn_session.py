"""Brackhorn Desktop as Desktop Mode (nimbus-session): used wherever it's installed; the desktop from before when it doesn't come up or keeps
stopping (red flag 2). The session runs for real with stand-ins."""
import sys
sys.dont_write_bytecode = True
import os
import subprocess
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_kwin_session import Base  # noqa: E402

RAN = '#!/bin/sh\necho "args=$* pid=$$ desktop_pid=$HEARTH_DESKTOP_PID wm=$HEARTH_WM game=$BRACKHORN_GAME_MODE" >> "$HOME/b-ran"\n'
UP = RAN + ': > "$BRACKHORN_READY"\nsleep 2\n'


class Brackhorn(Base):
    def env(self, **kw):
        kw.setdefault('BRACKHORN_UP_SECS', '2')
        kw.setdefault('BRACKHORN_BIN', os.path.join(self.bin, 'brackhorn'))
        return super().env(**kw)

    def test_it_is_the_desktop_where_its_installed(self):
        self.write_bin('brackhorn', UP)
        _, log = self.session()
        self.assertIn('brackhorn: up after', log)
        ran = self.lines('b-ran')
        self.assertEqual(len(ran), 1, log)
        words = dict(w.split('=', 1) for w in ran[0].split() if '=' in w)
        self.assertEqual((words['args'], words['wm']), ('--tty', 'brackhorn'))
        self.assertEqual(words['pid'], words['desktop_pid'])
        self.assertEqual(words['game'], '', 'no Game Mode on this PC: nothing to offer')
        self.assertFalse(self.lines('labwc-ran'))

    def test_the_start_line_can_ask_for_the_desktop_from_before(self):
        self.write_bin('brackhorn', UP)
        line = os.path.join(self.tmp, 'cmdline')
        with open(line, 'w') as f:
            f.write('quiet hearth.desktop=before\n')
        _, log = self.session(HEARTH_CMDLINE=line)
        self.assertFalse(self.lines('b-ran'), log)
        self.assertTrue(self.lines('labwc-ran'))

    def test_nothing_changes_without_it(self):
        _, log = self.session()
        self.assertNotIn('Brackhorn', log)
        self.assertTrue(self.lines('labwc-ran'))

    def test_one_that_doesnt_start_gives_way_to_the_desktop_from_before(self):
        for body in (RAN + 'exit 1\n', RAN + 'exec sleep 60\n'):
            self.write_bin('brackhorn', body)
            _, log = self.session()
            self.assertIn("Brackhorn Desktop didn't start; the desktop from before", log)
            self.assertTrue(self.lines('labwc-ran'))
            os.remove(os.path.join(self.run_dir, 'brackhorn-failed'))
        n = len(self.lines('b-ran'))
        _, log = self.session()
        self.assertIn('twice in a row', log)
        self.assertEqual(len(self.lines('b-ran')), n, 'not tried a third time')

    def test_one_that_stops_starts_again_and_twice_gives_way(self):
        self.write_bin('brackhorn', UP + 'exit 134\n')
        _, log = self.session()
        self.assertEqual(len(self.lines('b-ran')), 2, log)
        self.assertIn('starting it again', log)
        self.assertIn('stopped twice within five minutes', log)
        self.assertTrue(self.lines('labwc-ran'))


TELL = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'shell', 'hearth-desktop-tell')


class Tell(unittest.TestCase):
    """Why Game Mode didn't open is said on Brackhorn Desktop too (Dec 30, 2026: the desktop came back and said nothing)."""
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(); self.addCleanup(self.dir.cleanup)
        self.note = os.path.join(self.dir.name, 'hearth-steam-mode-failed'); self.shown = os.path.join(self.dir.name, 'hearth-steam-notice-shown')

    def say(self, why):
        with open(self.note, 'w') as f:
            f.write(why + '\n')
        r = subprocess.run(['sh', TELL, '--say'], env={'PATH': os.environ['PATH'], 'XDG_RUNTIME_DIR': self.dir.name}, capture_output=True, text=True)
        self.assertEqual((r.returncode, r.stderr), (0, ''))
        return r.stdout.splitlines()

    def test_each_reason_has_its_next_step(self):
        got = self.say("Steam isn't on this PC yet. Get it in the Hearth Store, open it and sign in once, then switch to Game Mode")
        self.assertEqual(got[0], 'Game Mode needs Steam')
        self.assertTrue(got[1].startswith('Click here to get it. ') and got[1].endswith('switch to Game Mode.'), got)
        self.assertEqual(got[2], 'hearth-store-app --app steam')
        self.assertEqual(self.say('Nobody is signed in to Steam on this PC yet. Sign in once')[2], 'steam')
        self.assertEqual(self.say('gamescope ended after 2 seconds')[::2], ["Game Mode didn't start", 'nimbus-mode steam'])

    def test_the_reasons_are_the_sessions_own_words(self):
        with open(os.path.join(os.path.dirname(TELL), '..', '..', 'session', 'nimbus-session')) as f:
            s = f.read()
        for w in ("Steam isn't on this PC yet", 'Nobody is signed in to Steam', "Steam isn't set up", 'desktop/shell/hearth-desktop-tell'):
            self.assertIn(w, s)

    def test_said_once_and_again_for_a_new_one(self):
        self.assertTrue(self.say('x'))
        with open(self.shown, 'w'):
            pass
        os.utime(self.note, (1, 1))
        r = subprocess.run(['sh', TELL, '--say'], env={'PATH': os.environ['PATH'], 'XDG_RUNTIME_DIR': self.dir.name}, capture_output=True, text=True)
        self.assertEqual(r.stdout, '')


if __name__ == '__main__':
    unittest.main()
