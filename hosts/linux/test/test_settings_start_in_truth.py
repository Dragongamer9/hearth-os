#!/usr/bin/env python3
"""The owner's report of Dec 9, 2026 (Settings 1.18.14 on chris-hearth): Settings > Hearth > Game Mode said "Start this
PC in: Game Mode" while session.conf had NIMBUS_START_MODE=desktop (red flag 18: the real state, never a guess). The row
fell back to the words "Game Mode" whenever the values helper hadn't answered. It reads session.conf itself then."""
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]


class StartInTruth(unittest.TestCase):
    def test_the_row_reads_what_is_saved_when_the_helper_has_not_answered(self):
        t = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/sections.rs').read_text()
        block = t.split('("gamemode", "Starting") => {')[1].split('("accounts", "Online accounts")')[0]
        self.assertIn('crate::data::start_mode()', block)
        self.assertNotIn('let cur = s(v, "startup");', block, 'an empty value must never be shown as Game Mode')

    def test_the_values_helper_reads_session_conf(self):
        t = (ROOT / 'hosts/linux/desktop/shell/hearth-settings-values').read_text()
        self.assertIn("sc.get('NIMBUS_START_MODE') or 'game'", t)


if __name__ == '__main__':
    unittest.main()
