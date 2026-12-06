"""Every setting in Settings in Rust runs something that's there (red flag 17; the owner, Dec 5, 2026: "Check all the
settings to make sure they work", "not just the one i found"): each helper a row calls exists in Mantel's shell folder
or /usr/libexec, and knows the command the row gives it. A row calling a helper or command that isn't there would be a
control that does nothing."""
import glob
import os
import re
import unittest

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
SHELL = os.path.join(ROOT, 'hosts/linux/desktop/shell')
LIBEXEC = [os.path.join(ROOT, p) for p in ('os/system_files/usr/libexec/nimbus', 'os-bases/peppermint/system_files/usr/libexec/nimbus', 'os/system_files/usr/libexec/hearth')]
HMAP = {'Hs': 'hearth-home-server', 'ServerMode': 'hearth-server-mode', 'Apps': 'hearth-server-apps', 'Colibri': 'hearth-colibri',
        'AiShare': 'hearth-ai-share', 'Link': 'hearth-link-settings', 'DevStatus': 'hearth-device-status', 'Files': 'hearth-files',
        'Desk': 'hearth-desk', 'Admin': 'hearth-admin', 'Decky': 'hearth-decky', 'Restore': 'hearth_restore.py', 'Io': 'hearth_settings_io.py'}


def find(h):
    for d in [SHELL] + LIBEXEC:
        p = os.path.join(d, h)
        if os.path.exists(p):
            return p
    return None


def pairs():
    out = []
    for f in glob.glob(os.path.join(ROOT, 'hosts/hearth-ui/apps/settings/src/**/*.rs'), recursive=True):
        s = open(f, encoding='utf-8').read()
        rel = os.path.relpath(f, ROOT)
        for m in re.finditer(r'\b(py|py_s|lx|adm)\("([^"]+)",\s*(?:&\[|vec!\[|sv\(&\[)\s*"([^"]+)"', s):
            out.append((m.group(2), m.group(3), rel))
        for m in re.finditer(r'\b(?:act|rd|act_v|kit::job|job)\(\s*(?:"[^"]*",\s*)?H::(\w+),\s*(?:&\[|vec!\[|kit::a\(&\[|a\(&\[)\s*"([^"]+)"', s):
            if m.group(1) in HMAP:
                out.append((HMAP[m.group(1)], m.group(2), rel))
        consts = dict(re.findall(r'const (\w+): &str = "([a-z0-9_.-]+)";', s))
        for m in re.finditer(r'\bjob\(\s*(\w+),\s*(?:kit::)?a\(&\["([^"]+)"', s):
            if m.group(1) in consts:
                out.append((consts[m.group(1)], m.group(2), rel))
    return out


class EverySettingRunsSomethingThatsThere(unittest.TestCase):
    def test_helpers_and_their_commands_exist(self):
        ps = pairs()
        self.assertGreater(len(ps), 200, 'the rows were found')
        bad = []
        for h, sub, rel in sorted(set(ps)):
            p = find(h)
            if not p:
                bad.append('%s: the helper %s isn\'t there' % (rel, h))
                continue
            if sub.startswith(('-', '@')) or '/' in sub:
                continue
            t = open(p, encoding='utf-8', errors='ignore').read()
            if not (("'%s'" % sub) in t or ('"%s"' % sub) in t or re.search(r'^\s*' + re.escape(sub) + r'\)', t, re.M)):
                bad.append('%s: %s doesn\'t know "%s"' % (rel, h, sub))
        self.assertEqual(bad, [], '\n'.join(bad))


if __name__ == '__main__':
    unittest.main()
