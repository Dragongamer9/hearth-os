"""hearth-greeter-pad stays quiet while you're signed in (Dec 22, 2026: it read every process each second, 1.7 % of the
owner's laptop's processor), and still notices the login screen."""
import importlib.machinery
import importlib.util
import pathlib
import sys
import types
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
PAD = ROOT / 'os/system_files/usr/libexec/nimbus/hearth-greeter-pad'


def load():
    class Codes:
        def __getattr__(self, n):
            return n
    fake = types.ModuleType('evdev')
    fake.ecodes = Codes()
    had = sys.modules.get('evdev')
    sys.modules['evdev'] = fake
    try:
        loader = importlib.machinery.SourceFileLoader('greeter_pad', str(PAD))
        m = importlib.util.module_from_spec(importlib.util.spec_from_loader('greeter_pad', loader))
        sys.dont_write_bytecode, was = True, sys.dont_write_bytecode
        try:
            loader.exec_module(m)
        finally:
            sys.dont_write_bytecode = was
        return m
    finally:
        if had is None:
            del sys.modules['evdev']
        else:
            sys.modules['evdev'] = had


class Scratch(unittest.TestCase):
    """Hearth OS from scratch (Dec 27, 2026: a controller did nothing at its sign-in, because the login screen there runs in no window manager of its own)."""
    def test_only_the_login_screens_own(self):
        import os
        import pwd
        import tempfile
        m = load()
        with tempfile.TemporaryDirectory() as d:
            os.mkdir(os.path.join(d, '7'))
            real = pwd.getpwuid
            try:
                m.pwd.getpwuid = lambda u: types.SimpleNamespace(pw_name='greeter')
                self.assertTrue(m.scratch_greeter('quickshell', '7', d))
                self.assertFalse(m.scratch_greeter('labwc', '7', d))
                self.assertFalse(m.scratch_greeter('quickshell', '8', d))
                m.pwd.getpwuid = lambda u: types.SimpleNamespace(pw_name='sam')
                self.assertFalse(m.scratch_greeter('quickshell', '7', d), "somebody's own desktop is not the login screen")
            finally:
                m.pwd.getpwuid = real

    def test_it_is_started_there(self):
        s = (ROOT / 'os-bases/scratch/services/greeter-pad.service').read_text()
        self.assertIn('run = /usr/bin/python3 /usr/libexec/nimbus/hearth-greeter-pad', s)


class Quiet(unittest.TestCase):
    def setUp(self):
        self.m = load()
        self.scans = 0
        self.up = False

    def scan(self):
        self.scans += 1
        return self.up

    def test_signed_in_it_hardly_looks(self):
        w = self.m.Watch()
        for t in range(600):
            w.look(float(t), ('seat', 1), self.scan)
        self.assertLess(self.scans, 40, 'ten minutes signed in')

    def test_the_login_screen_is_noticed_within_a_second(self):
        w = self.m.Watch()
        for t in range(100):
            w.look(float(t), ('seat', 1), self.scan)
        self.up = True
        self.assertTrue(w.look(100.0, ('seat', 2), self.scan))
        self.up = False
        self.assertFalse(w.look(101.0, ('seat', 2), self.scan), 'and gone again as soon as it is')

    def test_a_greeter_that_starts_late_or_an_unknown_seat(self):
        w = self.m.Watch()
        w.look(0.0, ('seat', 1), self.scan)
        self.up = True
        self.assertTrue(w.look(10.0, ('seat', 1), self.scan))
        w, self.up, self.scans = self.m.Watch(), False, 0
        for t in range(100):
            w.look(float(t), None, self.scan)
        self.assertEqual(self.scans, 100, 'no seat file: as before')

    def test_it_ships_with_the_sign_in_update(self):
        s = (ROOT / '.github/scripts/hearth-signin-deb.sh').read_text()
        self.assertIn('install -Dm755 "$src/hearth-greeter-pad"', s)
        self.assertIn('f=/usr/libexec/nimbus/hearth-greeter-pad; exec "$f"', s, 'the built-in one when it is gone')


if __name__ == '__main__':
    unittest.main()
