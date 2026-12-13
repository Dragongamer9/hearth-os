import importlib.util
import os
from pathlib import Path
import shlex
import subprocess
import tempfile
import unittest

NIMBUS = Path(__file__).resolve().parents[3] / 'os/system_files/usr/libexec/nimbus'
START = NIMBUS / 'hearth-signin-start'
spec = importlib.util.spec_from_file_location('signin_setup', NIMBUS / 'hearth-signin-setup.py')
setup = importlib.util.module_from_spec(spec)
spec.loader.exec_module(setup)


def script(path, body):
    path.write_text('#!/bin/sh\n' + body + '\n')
    path.chmod(0o755)


class SignInTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.builtin = self.root / 'builtin'
        self.store = self.root / 'store'
        self.part = self.root / 'part'
        self.start = self.root / 'start'
        self.state = self.root / 'state/hearth'
        script(self.builtin, 'printf "builtin\\n"')
        script(self.part, 'printf "%s\\n" ' + shlex.quote(str(self.store)))
        self.start.write_text(
            START.read_text().replace('builtin=/usr/bin/nimbus-session', f'builtin={self.builtin}')
            .replace('part=/usr/libexec/hearth/hearth-part', f'part={self.part}')
            .replace('/run/hearth/', str(self.root) + '/')
            .replace('$(id -u)', '1000')
        )

    def start_session(self, *args):
        return subprocess.run(
            ['sh', self.start, *args], check=True, text=True, capture_output=True, timeout=10,
            env={**os.environ, 'XDG_STATE_HOME': str(self.state.parent)},
        ).stdout.splitlines()

    def test_missing_and_broken_store_fall_back(self):
        self.assertEqual(self.start_session(), ['builtin'])
        script(self.store, 'if')
        self.assertEqual(self.start_session(), ['builtin'])
        script(self.store, 'echo store')
        self.store.chmod(0o644)
        self.assertEqual(self.start_session(), ['builtin'])

    def test_second_quick_exit_disables_store_and_leaves_notice(self):
        script(self.store, 'echo store; exit 1')
        self.assertEqual(self.start_session(), ['store', 'builtin'])
        self.assertEqual(self.start_session(), ['store', 'builtin'])
        self.assertEqual(self.start_session(), ['builtin'])
        self.assertEqual((self.state / 'signin-crash').read_text(), 'blocked\n')
        self.assertIn('signin twice ', (self.state / 'desktop-notice').read_text())

    def test_quick_sign_out_is_not_a_crash(self):
        # Signing out (status 0) within a minute ends the sign-in: no built-in session after it, nothing counted.
        script(self.store, 'echo store; exit 0')
        for _ in range(3):
            self.assertEqual(self.start_session(), ['store'])
        self.assertFalse((self.state / 'signin-crash').exists())

    def test_the_notice_can_try_the_store_session_again(self):
        # No dead end (red flag 20): the block is only the signin-crash file, and the notice's button removes it.
        qml = (Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell/DesktopNotice.qml').read_text()
        self.assertIn('signin-retry', qml)
        self.assertIn('hearth/signin-crash', qml)
        script(self.store, 'echo store; exit 1')
        self.start_session(); self.start_session()
        (self.state / 'signin-crash').unlink()
        self.assertEqual(self.start_session(), ['store', 'builtin'])

    def test_old_quick_exit_does_not_block_store(self):
        self.state.mkdir(parents=True)
        (self.state / 'signin-crash').write_text('1\n')
        script(self.store, 'echo store; exit 1')
        self.assertEqual(self.start_session(), ['store', 'builtin'])
        self.assertNotIn('blocked', (self.state / 'signin-crash').read_text())

    def test_install_and_undo_preserve_autologin_and_original_entry(self):
        builtin = self.root / setup.BUILTIN
        builtin.parent.mkdir(parents=True)
        script(builtin, 'exit 0')
        entry = self.root / setup.BUILTIN_ENTRY
        entry.parent.mkdir(parents=True)
        original_entry = b'[Desktop Entry]\nName=Hearth\nExec=/usr/bin/nimbus-session\n'
        entry.write_bytes(original_entry)
        drop_in = self.root / setup.DROP_IN
        drop_in.parent.mkdir(parents=True)
        autologin = drop_in.with_name('zzz-nimbus-autologin.conf')
        workaround = drop_in.with_name('zzzz-hearth-store-session.conf')
        original = b'[Autologin]\nUser=chris\nRelogin=true\nSession=nimbus.desktop\n'
        override = b'[Autologin]\nSession=hearth-store.desktop\n'
        autologin.write_bytes(original)
        workaround.write_bytes(override)

        setup.install(self.root, START)
        setup.install(self.root, START)
        self.assertEqual(autologin.read_bytes(), original)
        self.assertEqual(workaround.read_bytes(), override)
        self.assertEqual(drop_in.read_bytes(), b'[Autologin]\nSession=hearth-signin.desktop\n')
        self.assertIn(b'Hearth (built-in)', entry.read_bytes())

        setup.restore(self.root)
        self.assertFalse(drop_in.exists())
        self.assertFalse((self.root / setup.STARTER).exists())
        self.assertEqual(entry.read_bytes(), original_entry)
        self.assertEqual(autologin.read_bytes(), original)
        self.assertEqual(workaround.read_bytes(), override)
