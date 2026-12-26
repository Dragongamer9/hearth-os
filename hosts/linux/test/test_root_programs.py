"""docs/ROOT-PROGRAMS.md says what every program may do as root. This keeps it true: every command in the code is written
there, the polkit rules let nobody run anything it doesn't say, and an unknown command does nothing."""
import ast
import os
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..')
LIB = os.path.join(ROOT, 'os', 'system_files', 'usr', 'libexec', 'nimbus')
RULES = os.path.join(ROOT, 'os', 'system_files', 'usr', 'share', 'polkit-1', 'rules.d')
with open(os.path.join(ROOT, 'docs', 'ROOT-PROGRAMS.md'), encoding='utf-8') as f:
    DOC = f.read()
PARTS = {h.split('\n', 1)[0].strip(): h for h in DOC.split('\n### ')[1:]}
# Words in main() that aren't commands: values, and keys of its answers.
OTHER = {
    'hearth-admin': 'on off resume dismiss reapply install undo ok message status test hearth hearth-steam hearth-minimal hearth-aurora hearth-starlight hearth-orbit',
    'hearth-home-server-helper': 'run ok error on off forgotten test app local load',
    'hearth-storage-helper': 'ok error', 'hearth-hwset': 'cpu net', 'hearth-memory': 'on off', 'hearth-files-admin': 'ok path deleted mode owner group',
    'hearth-sysset-admin': 'suspend hibernate lock poweroff ignore', 'hearth-usb': 'ok', 'hearth-server-dns': 'ok sure on off pause lan adult blizzard epic games main phone scam steam tv xbox',
    'hearth-server-rules': 'id name from to days on jobs downloads when do', 'hearth-ai-share-helper': 'on off ok error', 'hearth-link-firewall': 'ok firewall error',
    'hearth-lights-admin': 'ok loaded conf', 'hearth-hwinfo': 'ok error', 'hearth-decky': 'on off ok auto', 'hearth-screen-psr': 'told'}


def words(n):
    if isinstance(n, ast.Constant) and isinstance(n.value, str):
        yield n.value
    elif isinstance(n, (ast.List, ast.Tuple, ast.Set)):
        for e in n.elts:
            yield from words(e)
    elif isinstance(n, ast.Dict):
        for k in n.keys:
            yield from words(k)


def source(name):
    with open(os.path.join(LIB, name), encoding='utf-8') as f:
        return f.read()


def commands(name):
    """What main() compares its arguments with, and the lists of commands it looks in."""
    t, out = ast.parse(source(name)), set()
    lists = {x.id: n.value for n in t.body if isinstance(n, ast.Assign) for x in n.targets if isinstance(x, ast.Name)}
    for n in t.body:
        if isinstance(n, ast.FunctionDef) and n.name == 'main':
            for c in ast.walk(n):
                if isinstance(c, ast.Compare):
                    for x in [c.left] + c.comparators:
                        out.update(words(lists.get(x.id, x) if isinstance(x, ast.Name) and x.id.isupper() else x))
                elif isinstance(c, ast.Dict):
                    out.update(words(c))
    return {w for w in out if re.fullmatch(r'[a-z][a-z0-9-]+', w)} - set(OTHER.get(name, '').split())


class RootPrograms(unittest.TestCase):
    def test_every_command_is_written_down(self):
        self.assertGreater(len(PARTS), 15)
        for name, part in PARTS.items():
            with self.subTest(name):
                got = commands(name)
                missing = sorted(c for c in got if '`%s`' % c not in part)
                self.assertEqual(missing, [], '%s can do something docs/ROOT-PROGRAMS.md doesn\'t say' % name)
        self.assertIn('write-file', commands('hearth-admin'))
        self.assertIn('journal-read', commands('hearth-admin'))        # one from a list of its own

    def test_the_rules_let_in_only_who_the_page_says(self):
        table = DOC.split('## Who may run them', 1)[1].split('## What each may do', 1)[0]
        text = ''
        for n in sorted(os.listdir(RULES)):
            with open(os.path.join(RULES, n), encoding='utf-8') as f:
                text += re.sub(r'(?m)^\s*//.*$', '', f.read())
        for p in set(re.findall(r'"/usr/libexec/[a-z]+/([\w.-]+)"', text)):
            self.assertIn(p, table, 'a rule lets %s run: write down who may' % p)
        # Every one that's let in without a password is for someone at the PC, in the active session.
        for block in text.split('polkit.addRule')[1:]:
            if 'Result.YES' in block and 'policykit.exec' in block:
                self.assertIn('subject.local && subject.active', block)
                if 'hearth-hwinfo' not in block:
                    self.assertIn('isInGroup("wheel")', block)
        # The ones that always need a password (hearth-admin), one by one.
        asks = ' '.join(re.findall(r'/\^\\S\+\\s\+(.*?)/\.test\(action\.lookup\("command_line"\)[^{]*\{\s*return polkit\.Result\.AUTH_ADMIN', text, re.S))
        for c in ('write-file', 'user-type', 'user-add', 'user-remove', '--allow-internal', 'decky-install', 'dvd-decoding', 'firmware-update', 'firewall-', 'system-part-', 'deb-', 'signin-session', 'driver-install'):
            self.assertIn(c, asks)

    def test_no_shell_and_who_asked_is_never_an_argument(self):
        for name in PARTS:
            self.assertNotIn('shell=True', source(name), name)
            self.assertNotIn('os.system(', source(name), name)
        for name in ('hearth-admin', 'hearth-home-server-helper', 'hearth-storage-helper', 'hearth-files-admin'):
            self.assertIn('PKEXEC_UID', source(name), name)

    def test_an_unknown_command_does_nothing(self):
        """Run as whoever runs the tests, with no programs to call: refused, and not with a crash."""
        with tempfile.TemporaryDirectory() as t:
            for name in PARTS:
                if name == 'hearth-hwinfo':       # takes none
                    continue
                for a in (['hearth-no-such-command'], ['--help-me', 'x']):
                    with self.subTest('%s %s' % (name, a)):
                        r = subprocess.run([sys.executable, '-B', os.path.join(LIB, name)] + a, capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL,
                                           env={'PATH': t, 'HOME': t, 'XDG_RUNTIME_DIR': t, 'LANG': 'C.UTF-8'})
                        # Most end with an error; hearth-ai-share-helper answers {"ok": false} and how it's used.
                        self.assertTrue(r.returncode != 0 or '"ok": false' in r.stdout, r.stdout)
                        self.assertNotIn('Traceback', r.stderr)
            self.assertEqual(os.listdir(t), [])


if __name__ == '__main__':
    unittest.main()
