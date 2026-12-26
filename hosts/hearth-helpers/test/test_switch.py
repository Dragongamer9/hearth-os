"""Which one runs, and what happens when the Rust one fails: the Python one always answers (docs/RUST-MOVE.md)."""
import json
import os
import shutil
import signal
import subprocess
import tempfile
import time
import unittest

from pair import BIN, CRASH_BIN, SHELL

LIGHTS = os.path.join(SHELL, 'hearth-kbd-lights')
POWER = os.path.join(SHELL, 'hearth-screen-power')
POSTURE = os.path.join(SHELL, 'hearth-posture')
AS_ROOT = os.geteuid() == 0


def children(pid):
    with open('/proc/%d/task/%d/children' % (pid, pid)) as f:
        return [int(x) for x in f.read().split()]


def exe(pid):
    return os.path.basename(os.readlink('/proc/%d/exe' % pid))


def gone(pid):
    """Ended (in CI's container nobody may collect it: then it stays listed as a zombie)."""
    try:
        with open('/proc/%d/stat' % pid) as f:
            return f.read().rsplit(')', 1)[1].split()[0] == 'Z'
    except OSError:
        return True


def until(what, seconds=5.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            r = what()
        except OSError:
            r = None
        if r:
            return r
        time.sleep(0.005)
    raise AssertionError('not within %s s' % seconds)


class Switch(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix='hh-')
        self.notes = '/run/hearth-helpers-rust' if AS_ROOT else os.path.join(self.home, 'hearth', 'helpers-rust')
        shutil.rmtree(self.notes, ignore_errors=True)

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)
        shutil.rmtree(self.notes, ignore_errors=True)

    def env(self, binary, **more):
        e = {'PATH': self.home + ':/usr/bin:/bin', 'HOME': self.home, 'XDG_RUNTIME_DIR': self.home, 'LANG': 'C.UTF-8', 'PYTHONDONTWRITEBYTECODE': '1',
             'HEARTH_LEDS_DIR': self.home, 'HEARTH_HELPERS_BIN': binary, 'HEARTH_WM': 'labwc'}
        e.update(more)
        return e

    def ask(self, binary, cmd=(LIGHTS, 'status'), **more):
        return subprocess.run(list(cmd), env=self.env(binary, **more), capture_output=True, text=True, timeout=30)

    def right(self, r):
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout), {'on': False, 'way': 'none', 'openrgb': False, 'leds': []})

    def test_the_rust_one_runs_when_its_there(self):
        self.right(self.ask(BIN))
        with open(os.path.join(self.notes, 'checked')) as f:
            self.assertIn('hearth-kbd-lights', f.read())
        # Shown to be the Rust one: its crash build crashes.
        self.assertIn('asked to', self.ask(CRASH_BIN, HEARTH_HELPERS_CRASH='panic').stderr)

    def test_nothing_there_or_something_broken_there(self):
        self.right(self.ask(os.path.join(self.home, 'missing')))
        good = open(BIN, 'rb').read()
        for i, (content, mode) in enumerate(((b'', 0o755), (b'not a program', 0o755), (good[:5000], 0o755), (good[:len(good) // 2], 0o755), (good, 0o644),
                                             (b'#!/bin/sh\nexit 0\n', 0o755), (b'#!/bin/sh\nkill -SEGV $$\n', 0o755), (b'#!/bin/sh\necho hearth-helpers ok other\n', 0o755))):
            p = os.path.join(self.home, 'bad%d' % i)
            with open(p, 'wb') as f:
                f.write(content)
            os.chmod(p, mode)
            r = self.ask(p)
            self.right(r)
            self.assertNotIn('Traceback', r.stderr)
            self.assertEqual(self.ask(p, (POWER, 'nope')).returncode, 1)

    def test_asked_for_python(self):
        r = self.ask(CRASH_BIN, HEARTH_HELPERS='python', HEARTH_HELPERS_CRASH='panic')
        self.right(r)
        self.assertEqual(r.stderr, '')

    def test_a_crash_is_answered_by_python_and_not_tried_again(self):
        r = self.ask(CRASH_BIN, HEARTH_HELPERS_CRASH='panic')
        self.right(r)
        self.assertIn('takes over', r.stderr)
        r = self.ask(CRASH_BIN, HEARTH_HELPERS_CRASH='panic')
        self.right(r)
        self.assertEqual(r.stderr, '')
        # A new copy gets a new chance.
        new = os.path.join(self.home, 'new')
        shutil.copy(BIN, new)
        self.right(self.ask(new))

    def test_a_shell_one_crashing(self):
        with open(os.path.join(self.home, 'wlopm'), 'w') as f:
            f.write('#!/bin/sh\necho "$@"\n')
        os.chmod(os.path.join(self.home, 'wlopm'), 0o755)
        r = self.ask(CRASH_BIN, (POWER, 'on'), HEARTH_HELPERS_CRASH='panic')
        self.assertEqual((r.returncode, r.stdout), (0, '--on *\n'), r.stderr)
        self.assertIn('takes over', r.stderr)
        r = self.ask(CRASH_BIN, (POWER, 'on'), HEARTH_HELPERS_CRASH='panic')
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, '--on *\n', ''))

    def start(self, binary=BIN, **more):
        p = subprocess.Popen([POSTURE, 'watch'], env=self.env(binary, **more), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.poll() is None and p.kill(), p.wait(), p.stdout.close(), p.stderr.close()))
        return p

    def test_one_that_stays_is_replaced_within_a_second_however_it_dies(self):
        for sig in (signal.SIGKILL, signal.SIGSEGV, signal.SIGABRT):
            shutil.rmtree(self.notes, ignore_errors=True)
            p = self.start()
            kid = until(lambda: exe(p.pid) == 'hearth-helpers' and children(p.pid))[0]
            t = time.monotonic()
            os.kill(kid, sig)
            if sig == signal.SIGSEGV:
                # Rust's own handler looks at the first (is it a full stack?) and steps aside; a real fault comes again.
                time.sleep(0.05)
                os.kill(kid, sig)
            until(lambda: exe(p.pid).startswith('python'))
            took = time.monotonic() - t
            self.assertLess(took, 1.0)
            self.assertIsNone(p.poll())
            self.assertTrue(gone(kid), 'the old one is gone')
            self.assertTrue(os.path.exists(os.path.join(self.notes, 'hearth-posture.failed')))
            print('::notice title=takeover::after %s the Python one was started in %d ms' % (signal.Signals(sig).name, took * 1000))
            p.kill()

    def test_a_stuck_one_is_replaced(self):
        p = self.start(CRASH_BIN, HEARTH_HELPERS_CRASH='stuck')
        until(lambda: exe(p.pid).startswith('python') and len(children(p.pid)) == 0, 9)
        p = self.start(CRASH_BIN, HEARTH_HELPERS_CRASH='panic')
        until(lambda: exe(p.pid).startswith('python'))

    def test_asked_to_stop_it_stops_and_nothing_is_left(self):
        for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            p = self.start()
            kid = until(lambda: exe(p.pid) == 'hearth-helpers' and children(p.pid))[0]
            p.send_signal(sig)
            self.assertEqual(p.wait(5), -sig)
            until(lambda: gone(kid))
            self.assertFalse(os.path.exists(os.path.join(self.notes, 'hearth-posture.failed')))

    def test_the_keeper_killed_takes_it_along(self):
        p = self.start()
        kid = until(lambda: exe(p.pid) == 'hearth-helpers' and children(p.pid))[0]
        p.kill()
        until(lambda: gone(kid))


if __name__ == '__main__':
    unittest.main()
