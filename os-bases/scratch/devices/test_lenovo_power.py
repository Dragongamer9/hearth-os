#!/usr/bin/env python3
"""A Legion Go's power modes and limits through Linux's own drivers (handheld-lenovo-linux.patch): the real Handheld Daemon on made-up
files that answer as the kernel's do: a limit is refused outside the custom mode and outside the firmware's range.
Run in the started system (checks.d/62-handheld.sh); elsewhere: HHD_SITE=folder with the patched daemon."""
import glob
import os
import sys
import tempfile
import time
import unittest

sys.path.insert(0, os.environ.get('HHD_SITE', '/usr/lib/hhd/site'))
from adjustor import hhd as start  # noqa: E402
from adjustor.core import lenovo_wmi as wmi  # noqa: E402
from adjustor.drivers import lenovo as driver  # noqa: E402
from hhd.plugins.conf import Config  # noqa: E402

RANGE = {'ppt_pl1_spl': (5, 40), 'ppt_pl2_sppt': (5, 43), 'ppt_pl3_fppt': (5, 53)}


class Power(unittest.TestCase):
    def setUp(self):
        self.t = tempfile.TemporaryDirectory()
        t = self.t.name
        self.prof, self.lim = t + '/pp/platform-profile-1', t + '/fw/lenovo-wmi-other-0/attributes'
        # (another driver's profile is there too, first in the list: never that one)
        for d, name, choices in ((t + '/pp/platform-profile-0', 'amd-pmf', 'low-power balanced performance'), (self.prof, 'lenovo-wmi-gamezone', 'low-power balanced performance custom')):
            os.makedirs(d)
            self.put(d + '/name', name)
            self.put(d + '/choices', choices)
            self.put(d + '/profile', 'balanced')
        for a, (low, high) in RANGE.items():
            os.makedirs('%s/%s' % (self.lim, a))
            for f, v in (('current_value', 15), ('min_value', low), ('max_value', high)):
                self.put('%s/%s/%s' % (self.lim, a, f), v)
        self.was = wmi.PROFILES, wmi.LIMITS, wmi._write
        wmi.PROFILES, wmi.LIMITS, wmi._enabled = t + '/pp/platform-profile-*', t + '/fw/lenovo-wmi-other-*/attributes', False
        self.refused, really = [], wmi._write

        def kernel(fn, val):
            if fn.endswith('current_value'):
                low, high = RANGE[fn.split('/')[-2]]
                if self.get(self.prof + '/profile') != 'custom' or not low <= int(val) <= high:
                    self.refused.append((fn, val))
                    return False
            return really(fn, val)
        wmi._write = kernel

    def tearDown(self):
        wmi.PROFILES, wmi.LIMITS, wmi._write = self.was
        wmi._enabled = False
        self.t.cleanup()

    def put(self, f, v):
        with open(f, 'w') as h:
            h.write('%s\n' % v)

    def get(self, f):
        with open(f) as h:
            return h.read().strip()

    def limits(self):
        return [int(self.get('%s/%s/current_value' % (self.lim, a))) for a in RANGE]

    def plugin(self, model='gos'):
        """The daemon's own driver, with its settings page filled in as a new install has it."""
        wmi.enable()
        p = driver.LenovoDriverPlugin(go_model=model)
        self.said = []
        p.open(self.said.append, None)
        self.c = Config({'hhd': {'settings': {'tdp_ready': True, 'enforce_limits': True}}, 'tdp': {'lenovo': {}}})
        p.update(self.c)
        page = p.settings()['tdp']['lenovo']['children']
        self.c['tdp.lenovo'] = {'tdp': {'mode': 'balanced', 'custom': {'tdp': 25, 'boost': True}}, 'tdp_rgb': False}
        self.rounds(p, 2)
        return p, page

    def rounds(self, p, n):
        for _ in range(n):
            p.update(self.c)
            time.sleep(driver.APPLY_DELAY + 0.05)

    def test_there_or_not(self):
        self.assertTrue(wmi.available())
        self.put(self.prof + '/choices', 'low-power balanced performance')
        self.assertFalse(wmi.available(), 'no custom mode: no limits either')
        self.put(self.prof + '/choices', 'low-power balanced performance custom')
        os.remove(self.lim + '/ppt_pl3_fppt/current_value')
        self.assertFalse(wmi.available())

    def test_only_what_works_is_shown(self):
        _, page = self.plugin()
        self.assertIn('tdp', page)
        for dead in ('ffss', 'fan', 'charge_limit', 'power_light', 'power_light_sleep'):
            self.assertNotIn(dead, page)

    def test_modes(self):
        p, _ = self.plugin()
        for mode, name in (('quiet', 'low-power'), ('performance', 'performance'), ('balanced', 'balanced')):
            self.c['tdp.lenovo.tdp.mode'] = mode
            self.rounds(p, 1)
            self.assertEqual(self.get(self.prof + '/profile'), name)
        self.assertEqual(self.get(os.path.dirname(self.prof) + '/platform-profile-0/profile'), 'balanced')
        self.put(self.prof + '/profile', 'low-power')       # the handheld's own button
        self.rounds(p, 1)
        self.assertEqual(self.c['tdp.lenovo.tdp.mode'].to(str), 'quiet')

    def test_slider(self):
        p, _ = self.plugin()
        p.notify([{'type': 'tdp', 'tdp': 20}])              # Steam's slider
        self.rounds(p, 3)
        self.assertEqual(self.get(self.prof + '/profile'), 'custom')
        self.assertEqual(self.limits(), [20, 23, 26])
        self.c['tdp.lenovo.tdp.custom.tdp'] = 40            # all of it
        self.rounds(p, 3)
        self.assertEqual(self.limits(), [40, 43, 53])
        self.c['tdp.lenovo.tdp.custom.boost'] = False
        self.c['tdp.lenovo.tdp.custom.tdp'] = 4             # lower than the firmware takes: its lowest, not refused
        self.rounds(p, 3)
        self.assertEqual(self.limits(), [5, 5, 5])
        self.assertEqual(self.refused, [])

    def test_never_outside_custom(self):
        self.plugin()
        self.assertEqual(self.limits(), [15, 15, 15])
        self.assertEqual(self.refused, [])

    def test_which_one_the_daemon_takes(self):
        real, calls = open, []

        def files(f, *a, **k):
            if f == '/sys/devices/virtual/dmi/id/product_name':
                return real(self.t.name + '/prod')
            if f == '/sys/devices/virtual/dmi/id/board_name':
                return real(self.t.name + '/prod')
            return real(f, *a, **k)
        self.put(self.t.name + '/prod', '83N6')
        old = start.initialize, start.check_perms
        start.open = files
        try:
            for there in (False, True):
                wmi._enabled = False
                start.initialize, start.check_perms = lambda: calls.append(1) or True, lambda: there
                got = start.autodetect([])
                init = [p for p in got if isinstance(p, start.AdjustorInitPlugin)][0]
                self.assertEqual(init.use_acpi_call, there, 'acpi_call goes on being used where it is')
                self.assertEqual(wmi.enabled(), not there)
        finally:
            del start.open
            start.initialize, start.check_perms = old


if __name__ == '__main__':
    unittest.main(verbosity=2)
