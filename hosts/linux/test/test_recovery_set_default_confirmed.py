#!/usr/bin/env python3
"""Bug hunt #111: Recovery's "Start the previous version" sent only the version's place in the list, and Recovery
read the list again and changed whatever was there. Now the confirmed version (its checksum and serial) goes along,
and nothing changes when the version at that place isn't it."""
import importlib.machinery
import importlib.util
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SCRIPT = ROOT / 'os/recovery/src/hearth-recovery'


def load():
    loader = importlib.machinery.SourceFileLoader('hearth_recovery_sd', str(SCRIPT))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class FakeSystem:
    def __init__(self, deps):
        self.deps, self.sysroot, self.boot = deps, '/x', '/x/boot'

    def open(self, **_):
        import contextlib
        return contextlib.nullcontext()


class SetDefaultConfirmed(unittest.TestCase):
    def test_a_different_version_at_that_place_changes_nothing(self):
        m = load()
        deps = [{'checksum': 'aaa', 'serial': 0, 'entry': 'e0', 'path': '/x/a'}, {'checksum': 'bbb', 'serial': 0, 'entry': 'e1', 'path': '/x/b'}]
        m.get_system = lambda sid: FakeSystem(deps)
        ran = []
        m.sh = lambda *a, **k: ran.append(a) or (_ for _ in ()).throw(AssertionError('nothing may run'))
        with self.assertRaises(m.Fail) as e:
            m.set_default('sys', '1', 'ccc', '0')
        self.assertIn('changed since you looked', str(e.exception))
        self.assertEqual(ran, [], 'the boot menu was not touched')

    def test_the_screen_sends_the_confirmed_version(self):
        qml = (ROOT / 'os/recovery/src/ui/shell.qml').read_text()
        self.assertIn('run: ["set-default", sys.id, String(i), String(d.checksum || ""), String(d.serial)]', qml)


if __name__ == '__main__':
    unittest.main()
