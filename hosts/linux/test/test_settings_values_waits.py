#!/usr/bin/env python3
"""Settings' pages never wait for what isn't in the PC (hearth-settings-values): without Bluetooth, bluetoothctl isn't even asked."""
import importlib.machinery
import importlib.util
import pathlib
import tempfile
import unittest
from unittest import mock

F = pathlib.Path(__file__).resolve().parents[1] / 'desktop' / 'shell' / 'hearth-settings-values'
L = importlib.machinery.SourceFileLoader('hearth_settings_values_waits', str(F))
V = importlib.util.module_from_spec(importlib.util.spec_from_loader(L.name, L))
L.exec_module(V)


class NoBluetooth(unittest.TestCase):
    def test_it_isnt_waited_for(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(V, 'BLUETOOTH', d), mock.patch.object(V, 'has', lambda n: True), mock.patch.object(V, 'run', side_effect=AssertionError('asked')):
            V.r_bt()
            self.assertEqual((V.OUT['bt_on'], V.OUT['bt_line']), ('off', '0 paired · 0 connected'))

    def test_with_it_it_is_asked(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(V, 'BLUETOOTH', d), mock.patch.object(V, 'has', lambda n: True), mock.patch.object(V, 'run', lambda c, *a: (0, 'Powered: yes' if c[-1] == 'show' else 'Device AA Pad', '')):
            (pathlib.Path(d) / 'hci0').mkdir()
            V.r_bt()
            self.assertEqual((V.OUT['bt_on'], V.OUT['bt_line']), ('on', '1 paired · 1 connected'))


if __name__ == '__main__':
    unittest.main()
