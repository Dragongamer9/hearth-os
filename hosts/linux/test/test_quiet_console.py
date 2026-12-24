#!/usr/bin/env python3
"""The screen between two modes and at sign-out is black, not a wall of text (the owner, Dec 24, 2026: "when he uses game
mode it works but first shows a wall of text, same for logging out"). nimbus-session's own lines, between its marks."""
import os
import pathlib
import subprocess
import tempfile
import unittest

SESSION = (pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/session/nimbus-session').read_text()
BLOCK = SESSION.split('# >>> quiet console\n')[1].split('# <<< quiet console')[0]


def run(d, body, env=None, tty=None):
    # `tty` stands in for the real one: a path here plays /dev/ttyN (the case line is told about it)
    block = BLOCK if tty is None else BLOCK.replace('/dev/tty[0-9]*)', '%s)' % tty).replace('[ -t 1 ]', 'true')
    fake = '' if tty is None else 'tty() { echo %s; }\n' % tty
    e = dict(os.environ, **(env or {}))
    e.pop('HEARTH_CONSOLE', None) if not (env or {}).get('HEARTH_CONSOLE') else None
    return subprocess.run(['sh', '-c', 'LOG=%s/session.log\n%s%s\n%s' % (d, fake, block, body)], capture_output=True, text=True, env=e, stdin=subprocess.DEVNULL)


class QuietConsole(unittest.TestCase):
    def test_what_programs_print_goes_to_the_log_and_the_console_is_cleared(self):
        with tempfile.TemporaryDirectory() as d:
            con = d + '/console'
            open(con, 'w').close()
            r = run(d, 'echo wall of text; echo more >&2; console_clear', tty=con)
            self.assertEqual((r.returncode, r.stdout, r.stderr), (0, '', ''))
            self.assertIn('wall of text\nmore\n', open(d + '/console.log').read())
            shown = open(con).read()
            self.assertIn('\033[2J', shown)
            self.assertIn('\033[?25l', shown)
            self.assertNotIn('wall', shown)

    def test_the_stores_newer_copy_keeps_clearing_it(self):
        with tempfile.TemporaryDirectory() as d:
            con = d + '/console'
            open(con, 'w').close()
            r = run(d, 'console_clear', env={'HEARTH_CONSOLE': con})
            self.assertEqual(r.returncode, 0)
            self.assertIn('\033[2J', open(con).read())

    def test_run_by_hand_or_by_the_other_login_screen_nothing_changes(self):
        with tempfile.TemporaryDirectory() as d:
            r = run(d, 'console_clear; echo still here')
            self.assertEqual(r.stdout, 'still here\n')
            self.assertFalse(os.path.exists(d + '/console.log'))

    def test_a_log_that_cant_be_written_never_stops_the_session(self):
        r = run('/proc/nowhere', 'echo on', tty='/dev/null')
        self.assertEqual((r.returncode, r.stdout), (0, 'on\n'))

    def test_it_is_cleared_at_each_switch_and_at_sign_out(self):
        self.assertIn('log "switching to $to"; console_clear; settle', SESSION)
        self.assertIn('rm -f "$RUN/nimbus-mode-now"; console_clear; exit 0 ;;', SESSION)
        self.assertIn("trap 'kill $BG_PIDS 2>/dev/null; console_clear' EXIT", SESSION)


if __name__ == '__main__':
    unittest.main()
