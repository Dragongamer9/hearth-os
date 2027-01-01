"""hearth-fans: as fast as chosen, never so slow or so late that something gets too hot, and the PC's own again whenever it isn't sure."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import json
import pathlib
import subprocess
import tempfile
import time
import unittest
from unittest import mock

WHERE = pathlib.Path(__file__).resolve().parents[3] / 'os/system_files/usr/libexec/nimbus/hearth-fans'


class Fans(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.d = pathlib.Path(t.name)
        l = importlib.machinery.SourceFileLoader('hearth_fans_t', str(WHERE))
        self.m = importlib.util.module_from_spec(importlib.util.spec_from_loader(l.name, l))
        l.exec_module(self.m)
        self.m.FILE, self.m.RUN, self.m.HWMON = str(self.d / 'etc/fans.json'), str(self.d / 'run/fans.json'), str(self.d / 'hwmon')
        self.m.subprocess = mock.Mock(run=mock.Mock(return_value=mock.Mock(returncode=1, stdout='')), SubprocessError=subprocess.SubprocessError, DEVNULL=-3)
        self.put('hwmon0', name='k10temp', temp1_input=40000)
        self.put('hwmon1', name='nct6799', pwm1=100, pwm1_enable=5, fan1_input=820, fan1_label='Processor', pwm2=180, pwm2_enable=5, fan2_input=2100, fan2_label='AIO pump', pwm3=100, pwm3_enable=5, fan3_input=0)
        self.put('hwmon2', name='amdgpu', temp1_input=38000, pwm1=60, pwm1_enable=2, fan1_input=900)

    def put(self, chip, **files):
        (self.d / 'hwmon' / chip).mkdir(parents=True, exist_ok=True)
        for k, v in files.items():
            (self.d / 'hwmon' / chip / k).write_text('%s\n' % v)

    def now(self, name, chip='hwmon1'):
        return int((self.d / 'hwmon' / chip / name).read_text())

    def chose(self, **v):
        self.m.keep(v, self.m.FILE)

    def warm(self, c):
        self.put('hwmon0', temp1_input=c * 1000)

    def test_only_what_is_there_and_can_be_set(self):
        self.assertEqual([(f['name'], f['turns'], f['pump']) for f in self.m.fans()], [('Processor', 820, False), ('AIO pump', 2100, True)])

    def test_nothing_is_touched_until_somebody_chose(self):
        self.assertFalse(self.m.Minder().turn())
        self.assertEqual((self.now('pwm1'), self.now('pwm1_enable')), (100, 5))

    def test_each_way_gets_faster_with_the_heat_and_never_under_what_is_safe(self):
        for way in ('quiet', 'balanced', 'cool', 'own'):
            c = {'mode': way, 'own': [30] * 5, 'held': {}}
            last = 0
            for t in range(10, 120):
                n, pump = (self.m.wanted(c, {'id': 'x', 'pump': p}, t) for p in (False, True))
                self.assertGreaterEqual(n, last, (way, t))
                self.assertGreaterEqual(n, 30)
                self.assertGreaterEqual(pump, 60)
                if t >= 85:
                    self.assertEqual((n, pump), (100, 100), (way, t))
                last = n

    def test_a_held_fan_still_helps_when_it_gets_hot(self):
        c = {'mode': 'balanced', 'own': [30] * 5, 'held': {'x': 34}}
        f = {'id': 'x', 'pump': False}
        self.assertEqual(self.m.wanted(c, f, 60), 34)
        self.assertGreater(self.m.wanted(c, f, 78), 80)
        self.assertEqual(self.m.wanted(c, f, 86), 100)

    def test_faster_at_once_and_slower_bit_by_bit(self):
        self.chose(mode='cool')
        m = self.m.Minder()
        self.warm(80)
        self.assertTrue(m.turn())
        self.assertEqual((self.now('pwm1'), self.now('pwm1_enable')), (255, 1))
        self.warm(30)
        m.turn()
        self.assertEqual(self.now('pwm1'), round(97 * 2.55))
        self.assertEqual(self.now('pwm1', 'hwmon2'), 60, 'the graphics card minds its own')

    def test_too_hot_or_not_readable_is_the_pcs_own_again(self):
        self.chose(mode='quiet')
        m = self.m.Minder()
        m.turn()
        self.assertEqual(self.now('pwm1_enable'), 1)
        self.warm(91)
        m.turn()
        self.assertEqual(self.now('pwm1_enable'), 5)
        self.warm(83)
        m.turn()
        self.assertEqual(self.now('pwm1_enable'), 5, 'not before it has cooled down')
        self.warm(60)
        m.turn()
        self.assertEqual(self.now('pwm1_enable'), 1)
        (self.d / 'hwmon/hwmon0/temp1_input').unlink()
        for _ in range(4):
            m.turn()
        self.assertEqual(self.now('pwm1_enable'), 5, 'the graphics card alone isn\'t enough to go by')

    def test_one_that_died_knows_how_it_was_and_gives_it_back(self):
        self.chose(mode='quiet')
        self.m.Minder().turn()
        m = self.m.Minder()
        m.turn()
        m.give_back()
        self.assertEqual(self.now('pwm1_enable'), 5)
        self.assertFalse((self.d / 'run/fans.json').exists())

    def test_what_is_set_is_checked(self):
        self.assertEqual(self.m.set_('{"mode": "cool"}')['mode'], 'cool')
        self.assertEqual(self.m.set_('{"own": [60, 40, 50, 70, 90]}')['own'], [60, 60, 60, 70, 90])
        self.assertEqual(self.m.set_('{"hold": {"nct6799-1": 40}}')['held'], {'nct6799-1': 40})
        self.assertEqual(self.m.set_('{"hold": {"nct6799-1": null}}')['held'], {})
        for bad in ('x', '[]', '{}', '{"mode": "off"}', '{"own": [0, 0, 0, 0, 0]}', '{"hold": {"nct6799-1": 5}}', '{"hold": {"other": 50}}', '{"path": "/etc/passwd"}'):
            with self.assertRaises(self.m.Fail, msg=bad):
                self.m.set_(bad)
        (self.d / 'hwmon/hwmon0/temp1_input').unlink()
        with self.assertRaises(self.m.Fail):
            self.m.set_('{"mode": "quiet"}')

    def test_a_damaged_file_means_the_pc_minds_them(self):
        pathlib.Path(self.m.FILE).parent.mkdir(parents=True, exist_ok=True)
        pathlib.Path(self.m.FILE).write_text('{"mode": ')
        self.assertEqual(self.m.load()['mode'], 'pc')

    def test_for_real_being_told_to_stop_gives_the_fans_back(self):
        import os
        self.chose(mode='balanced')
        p = subprocess.Popen([sys.executable, str(WHERE), 'run'], env=dict(os.environ, HEARTH_FANS_FILE=self.m.FILE, HEARTH_FANS_RUN=self.m.RUN, HEARTH_FANS_HWMON=self.m.HWMON))
        for _ in range(50):
            time.sleep(0.1)
            if self.now('pwm1_enable') == 1:
                break
        self.assertEqual(self.now('pwm1_enable'), 1)
        p.terminate()
        self.assertEqual(p.wait(10), 0)
        self.assertEqual(self.now('pwm1_enable'), 5)


if __name__ == '__main__':
    unittest.main()
