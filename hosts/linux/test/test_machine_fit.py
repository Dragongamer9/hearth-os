"""hearth-machine-fit: Handheld Daemon goes off by itself on a PC that isn't a handheld (the owner's laptop, Dec 2026: about
4 % of the processor for nothing), stays on for every handheld and anything unsure, and never undoes a person's choice."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
FIT = ROOT / 'os/system_files/usr/libexec/nimbus/hearth-machine-fit'


class Fit(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.r = Path(t.name) / 'root'
        self.r.mkdir()
        self.calls = Path(t.name) / 'calls'
        self.ctl = Path(t.name) / 'systemctl'
        self.enabled('enabled')

    def enabled(self, word):
        self.ctl.write_text('#!/bin/sh\necho "$*" >>"%s"\n[ "$1" = is-enabled ] && echo %s\nexit 0\n' % (self.calls, word))
        self.ctl.chmod(0o755)

    def put(self, path, text):
        p = self.r / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(text) if isinstance(text, bytes) else p.write_text(text)

    def pc(self, vendor='LENOVO', name='82XX', family='IdeaPad 5 15', case='10', cm=(34, 19)):
        shutil.rmtree(self.r / 'sys', ignore_errors=True)
        for k, v in (('sys_vendor', vendor), ('product_name', name), ('product_family', family), ('chassis_type', case)):
            self.put('sys/class/dmi/id/' + k, v + '\n')
        if cm:
            self.put('sys/class/drm/card1-eDP-1/status', 'connected\n')
            self.put('sys/class/drm/card1-eDP-1/edid', bytes(21) + bytes(cm) + bytes(105))

    def run_fit(self, what='apply'):
        return subprocess.run([sys.executable, '-I', str(FIT), what], capture_output=True, text=True, check=True,
                              env={**os.environ, 'HEARTH_FIT_ROOT': str(self.r), 'HEARTH_FIT_SYSTEMCTL': str(self.ctl)}).stdout

    def off(self):
        return (self.r / 'etc/hearth/no-hhd').exists()

    def test_a_laptop_and_a_desktop_turn_it_off_and_power_modes_go_on(self):
        for pc in ({}, {'vendor': 'ASUS', 'name': 'ROG Strix', 'family': '', 'case': '3', 'cm': None}):
            with self.subTest(pc):
                shutil.rmtree(self.r / 'etc', ignore_errors=True)
                shutil.rmtree(self.r / 'var', ignore_errors=True)
                self.calls.write_text('')
                self.pc(**pc)
                self.run_fit()
                self.assertTrue(self.off())
                c = self.calls.read_text()
                self.assertLess(c.index('stop hhd.service'), c.index('power-profiles-daemon.service'))

    def test_every_handheld_and_anything_unsure_keeps_it(self):
        for pc in ({'vendor': 'ASUSTeK COMPUTER INC.', 'name': 'ROG Ally RC71L_RC71L', 'cm': (16, 9)},
                   {'vendor': 'ASUS', 'name': 'ROG Xbox Ally X RC73XA'}, {'vendor': 'Valve', 'name': 'Jupiter'},
                   {'vendor': 'Valve', 'name': 'Galileo'}, {'name': '83E1', 'family': 'Legion Go 8APU1'}, {'name': '83N6'},
                   {'vendor': 'Micro-Star', 'name': 'Claw A1M'}, {'vendor': 'AYANEO', 'name': 'FLIP'}, {'vendor': 'GPD', 'name': 'G1618-04'},
                   {'vendor': 'New Maker', 'name': 'Thing 1', 'cm': (15, 10)},      # an unknown one, by its screen
                   {'case': '11'}, {'case': '30'}, {'case': ''}, {'case': '2'}, {'cm': (0, 0)},
                   {'vendor': '', 'name': '', 'family': ''}):
            with self.subTest(pc):
                self.pc(**pc)
                out = self.run_fit()
                self.assertFalse(self.off(), out)
                self.assertFalse((self.r / 'var/lib/hearth/machine-fit.json').exists(), 'looked at again next time')

    def test_a_choice_the_person_made_is_never_changed(self):
        self.pc()
        self.run_fit()
        (self.r / 'etc/hearth/no-hhd').unlink()          # they want hhd after all
        self.run_fit()
        self.assertFalse(self.off())
        self.run_fit('undo')
        self.put('etc/hearth/no-hhd', '')                # they turned it off themselves
        self.run_fit()
        self.run_fit('undo')
        self.assertTrue(self.off())
        (self.r / 'etc/hearth/no-hhd').unlink()
        self.enabled('masked')
        self.run_fit()
        self.assertFalse(self.off())

    def test_undo_brings_it_back(self):
        self.pc()
        self.run_fit()
        self.run_fit('undo')
        self.assertFalse(self.off())
        self.assertIn('start --no-block hhd.service', self.calls.read_text())

    def test_the_fingerprint_lists_are_there_and_empty_and_kept(self):
        self.pc()
        self.put('etc/nimbus/fingerprint/lock', 'chris\n')
        self.run_fit()
        d = self.r / 'etc/nimbus/fingerprint'
        self.assertEqual((d / 'lock').read_text(), 'chris\n')
        names = [l for l in (d / 'polkit').read_text().splitlines() if l and not l.startswith('#')]
        self.assertEqual(names, [])
        self.assertEqual((d / 'polkit').stat().st_mode & 0o777, 0o644)

    def test_status(self):
        self.pc(name='ROG Ally RC71L')
        self.assertTrue(json.loads(self.run_fit('status'))['handheld'])

    def test_it_ships_with_the_session_and_nothing_runs_at_start(self):
        deb = (ROOT / '.github/scripts/hearth-signin-deb.sh').read_text()
        self.assertIn('hearth-machine-fit apply || true', deb)
        self.assertIn('hearth-machine-fit undo || true', deb)
        self.assertIn('/tmp/part/hearth-machine-fit', (ROOT / '.github/workflows/quick-update.yml').read_text())

    @unittest.skipUnless(shutil.which('dpkg-deb'), 'needs dpkg-deb')
    def test_the_package_builds_with_it(self):
        out = self.r / 'x.deb'
        subprocess.run(['sh', str(ROOT / '.github/scripts/hearth-signin-deb.sh'), '1', str(out)], cwd=ROOT, check=True, capture_output=True)
        have = subprocess.run(['dpkg-deb', '-c', str(out)], capture_output=True, text=True, check=True).stdout
        self.assertIn('/usr/libexec/hearth-signin-bootstrap/hearth-machine-fit', have)


if __name__ == '__main__':
    unittest.main()
