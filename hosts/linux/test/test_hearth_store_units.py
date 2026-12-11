"""hearth-store-units: Hearth's user services that run a Mantel helper start the Mantel in use (the Hearth Store's copy
or the built-in one), so a Store update reaches them (the owner, Dec 11, 2026: the Hearth network move ships through the
Store; red flags 13 and 14). Each drop-in runs the same helper and arguments as the image's unit, falls back to the
built-in copy when anything is missing (red flag 2), and only a running unit whose drop-in changed is restarted."""
import importlib.machinery
import importlib.util
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
UNITS = ROOT / 'os' / 'system_files' / 'usr' / 'lib' / 'systemd' / 'user'


def load():
    loader = importlib.machinery.SourceFileLoader('hearth_store_units_t', str(SHELL / 'hearth-store-units'))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


class StoreUnits(unittest.TestCase):
    def setUp(self):
        self.m = load()
        self.d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.d, True)
        self.m.UNIT_DIR = os.path.join(self.d, 'systemd', 'user')

    def test_the_same_helper_and_arguments_as_the_image_units(self):
        for unit, (script, args) in self.m.UNITS.items():
            line = next(l for l in (UNITS / (unit + '.service')).read_text().splitlines() if l.startswith('ExecStart='))
            self.assertEqual(line, 'ExecStart=/usr/bin/python3 /usr/share/nimbus/desktop/shell/' + ' '.join([script] + args), unit)

    def sh_of(self, text):
        line = re.search(r"^ExecStart=/bin/sh -c '(.*)'$", text, re.M).group(1)
        return line.replace('$$', '$')

    def run_line(self, text, part_says, store_has):
        """Runs the drop-in's line with python3 replaced by echo and a stand-in hearth-part."""
        store = tempfile.mkdtemp(dir=self.d)
        if store_has:
            open(os.path.join(store, 'hearth-ai-share'), 'w').close()
        part = os.path.join(self.d, 'hearth-part')
        with open(part, 'w') as f:
            f.write('#!/bin/sh\n' + ('echo %s\n' % store if part_says else 'exit 1\n'))
        os.chmod(part, 0o755)
        sh = self.sh_of(text).replace(self.m.PART, part).replace('exec /usr/bin/python3', 'echo')
        return subprocess.run(['sh', '-c', sh], capture_output=True, text=True, timeout=10).stdout.strip(), store

    def test_the_store_copy_when_there_else_the_built_in_one(self):
        text = self.m.plan()['hearth-ai-share']
        self.assertIn('ExecStart=\nExecStart=/bin/sh -c', text, 'the image line is replaced, not added to')
        out, store = self.run_line(text, True, True)
        self.assertEqual(out, store + '/hearth-ai-share serve')
        out, _ = self.run_line(text, True, False)
        self.assertEqual(out, '/usr/share/nimbus/desktop/shell/hearth-ai-share serve', "the Store's copy without it: the built-in one")
        out, _ = self.run_line(text, False, True)
        self.assertEqual(out, '/usr/share/nimbus/desktop/shell/hearth-ai-share serve', 'no Store copy: the built-in one')

    def test_written_once_and_only_a_changed_unit_restarted(self):
        calls = []
        r = self.m.apply(run=lambda *a: calls.append(a) or 0)
        self.assertEqual(sorted(r['changed']), sorted(self.m.UNITS))
        self.assertEqual(calls[0], ('daemon-reload',))
        self.assertTrue(all(c[0] == 'try-restart' for c in calls[1:]), 'never starts one that is off')
        calls.clear()
        self.assertEqual(self.m.apply(run=lambda *a: calls.append(a) or 0), {'changed': []})
        self.assertEqual(calls, [], 'nothing again when nothing changed')
        with self.assertRaises(ValueError):
            self.m.dropin('../x', [])

    def test_mantel_runs_it_and_it_never_stops_mantel(self):
        q = (SHELL / 'shell.qml').read_text()
        self.assertIn('hearth-store-units" >/dev/null 2>&1 || true', q)
        self.assertEqual(self.m.main(['x', 'bad']), 2)


if __name__ == '__main__':
    unittest.main()
