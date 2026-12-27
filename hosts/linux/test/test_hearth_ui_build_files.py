#!/usr/bin/env python3
"""The Rust apps are built for Debian from a copy with only some of the repo in it (.github/scripts/hearth-ui-build.sh). A file an
app takes in while it's compiled (include_str!) has to be in that copy: hearth-wifi-join wasn't (Dec 26, 2026), so Settings didn't build."""
import os
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
UI = ROOT / 'hosts/hearth-ui'


class BuildFiles(unittest.TestCase):
    def test_what_the_apps_take_in_is_copied(self):
        script = (ROOT / '.github/scripts/hearth-ui-build.sh').read_text()
        copied = re.findall(r'/src/([^\s"]+)', script)
        lost, seen = [], 0
        for f in UI.rglob('*.rs'):
            if 'target' in f.parts:
                continue
            for inc in re.findall(r'include_(?:str|bytes)!\("(\.\./[^"]+)"\)', re.split(r'(?m)^#\[cfg\(test\)\]\nmod tests', f.read_text())[0]):      # (its own tests aren't built there)
                to = os.path.relpath(os.path.normpath(f.parent / inc), ROOT)
                if to.startswith('hosts/hearth-ui/'):
                    continue
                seen += 1
                if not any(to == c or to.startswith(c.rstrip('/') + '/') or (c.endswith('*') and to.startswith(c[:-1])) for c in copied):
                    lost.append('%s takes in %s' % (f.relative_to(ROOT), to))
        self.assertGreater(seen, 5)
        self.assertEqual(lost, [])


if __name__ == '__main__':
    unittest.main()
