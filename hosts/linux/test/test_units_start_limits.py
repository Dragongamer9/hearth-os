"""systemd only reads StartLimitIntervalSec / StartLimitBurst in [Unit]; in [Service] they're ignored (the owner's
Dec 5 log: "hearth-vnc.service:13: Unknown key 'StartLimitIntervalSec' in section [Service], ignoring")."""
import glob
import os
import re
import unittest

ROOT = os.path.join(os.path.dirname(__file__), '..', '..', '..')


class StartLimits(unittest.TestCase):
    def test_start_limits_are_in_the_unit_section(self):
        files = [f for pat in ('os/system_files/**/*.service', 'os-bases/peppermint/system_files/**/*.service')
                 for f in glob.glob(os.path.join(ROOT, pat), recursive=True)]
        self.assertTrue(files)
        for f in files:
            sec = None
            with open(f, encoding='utf-8') as fh:
                for n, line in enumerate(fh, 1):
                    m = re.match(r'\[(\w+)\]', line)
                    if m:
                        sec = m.group(1)
                    if re.match(r'StartLimit(IntervalSec|Burst|Action)=', line):
                        self.assertEqual(sec, 'Unit', '%s:%d: %s belongs in [Unit]' % (f, n, line.strip()))


if __name__ == '__main__':
    unittest.main()
