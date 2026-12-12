#!/usr/bin/env python3
"""The owner's report of Dec 9, 2026 (chris-hearth): an Xbox Wireless Controller that had lost its bond couldn't be
paired from Settings > Bluetooth; bluetoothd said "No agent available for request type 2". Pairing ran
`bluetoothctl pair` with no pairing agent. Every place Hearth pairs a device asks bluetoothctl for one."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
PLACES = ['hosts/linux/desktop/shell', 'hosts/hearth-ui/apps', 'hosts/linux/session', 'os/system_files']


class PairingAgent(unittest.TestCase):
    def test_every_pair_has_a_pairing_agent(self):
        found = 0
        for place in PLACES:
            for f in (ROOT / place).rglob('*'):
                if not f.is_file() or f.suffix in ('.png', '.jpg', '.svg', '.ttf', '.wav', '.ogg') or f.name == 'settings-index.js':
                    continue
                try:
                    text = f.read_text(encoding='utf-8')
                except (UnicodeDecodeError, OSError):
                    continue
                for m in re.finditer(r'bluetoothctl(?: --[\w=-]+(?: \d+)?)* pair\b', text):
                    found += 1
                    self.assertIn('--agent=', m.group(0), '%s pairs with no pairing agent: %s' % (f.relative_to(ROOT), m.group(0)))
        self.assertGreaterEqual(found, 2, "Mantel's Settings and the Rust Settings both pair devices")


if __name__ == '__main__':
    unittest.main()
