"""The installer's log as the tests read it (os-bases/scratch/session/by_hand.py): put aside and begun again at 2 MB, nothing in it may be
missed. A finger once went where the time zones had been (Dec 27, 2026)."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[3] / 'os-bases/scratch/session'))
import by_hand  # noqa: E402


class Shell:
    """The virtual PC's shell, here; every `drops`th answer comes with a letter missing."""

    def __init__(self, drops=0):
        self.drops, self.n = drops, 0

    def run(self, cmd, limit=60):
        r = subprocess.run(['sh', '-c', '{ %s\n} 2>&1' % cmd], capture_output=True, text=True)
        self.n += 1
        t = r.stdout.strip()
        if self.drops and self.n % self.drops == 0 and ' 206 ' in t:
            t = t.replace(' 206 ', ' 26 ', 1)
        return t, r.returncode


class Log(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.log = pathlib.Path(d.name) / 'installer.log'
        self.log.write_text('at time focus tzmore\nstop tzmore 1258 90 137 54 page\n')

    def app(self, **k):
        a = by_hand.Installer(Shell(**k), 'touch')
        a.LOG = str(self.log)
        return a

    def add(self, text):
        with open(self.log, 'a') as f:
            f.write(text)

    def aside(self):
        (self.log.parent / 'installer.log.1').write_bytes(self.log.read_bytes())
        self.log.write_text('')

    def test_the_end_of_the_old_one_is_read_too(self):
        a = self.app()
        self.assertTrue(a.read())
        self.assertFalse(a.read())
        self.add('stop tzmore 1258 206 137 54 page\nstop rg-Europe 1064 301 81 40 page\n')
        self.aside()
        self.add('finger FingerPressed x\n')
        self.assertTrue(a.read())
        self.assertEqual((a.stops['tzmore'][1], a.stops['rg-Europe'][1], a.emptied, a.line), (206, 301, 1, 2))
        self.add('finger FingerLifted x\nat time focus rg-Europe\n')
        self.assertTrue(a.read())
        self.assertEqual((a.lifted, a.focus, a.line), (1, 'rg-Europe', 4))
        self.assertFalse(a.read())

    def test_put_aside_with_nothing_new_yet(self):
        a = self.app()
        a.read()
        self.add('stop tzmore 1258 206 137 54 page\n')
        self.aside()
        self.assertTrue(a.read())
        self.assertEqual((a.stops['tzmore'][1], a.line), (206, 1))

    def test_a_letter_lost_on_the_line_is_asked_for_again(self):
        a = self.app(drops=2)
        a.read()
        self.add('stop tzmore 1258 206 137 54 page\n')
        a.read()
        self.assertEqual(a.stops['tzmore'][1], 206)


if __name__ == '__main__':
    unittest.main()
