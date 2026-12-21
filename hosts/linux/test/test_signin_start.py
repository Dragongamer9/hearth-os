import importlib.util
import os
from pathlib import Path
import shlex
import shutil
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

    def start_session(self, *args, up_secs=2):
        runtime = self.root / 'runtime'
        runtime.mkdir(exist_ok=True)
        return subprocess.run(
            ['sh', self.start, *args], check=True, text=True, capture_output=True, timeout=10,
            env={**os.environ, 'XDG_STATE_HOME': str(self.state.parent),
                 'XDG_RUNTIME_DIR': str(runtime), 'HEARTH_SIGNIN_UP_SECS': str(up_secs)},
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
        self.assertEqual((self.state / 'signin-crash').read_text(), f'blocked {self.store}\n')
        self.assertIn('signin twice ', (self.state / 'desktop-notice').read_text())

    def test_quick_sign_out_is_not_a_crash(self):
        # Signing out (status 0) within a minute ends the sign-in: no built-in session after it, nothing counted.
        script(self.store, 'echo store; exit 0')
        for _ in range(3):
            self.assertEqual(self.start_session(), ['store'])
        self.assertFalse((self.state / 'signin-crash').exists())

    def test_hung_store_falls_back_and_counts_toward_crash_guard(self):
        script(self.store, 'echo store; sleep 30')
        self.assertEqual(self.start_session(), ['store', 'builtin'])
        self.assertTrue((self.state / 'signin-crash').read_text().strip().isdigit())
        self.assertEqual(self.start_session(), ['store', 'builtin'])
        self.assertEqual((self.state / 'signin-crash').read_text(), f'blocked {self.store}\n')
        self.assertIn('signin twice ', (self.state / 'desktop-notice').read_text())

    def test_stale_shell_marker_cannot_hide_a_hung_session(self):
        runtime = self.root / 'runtime'
        runtime.mkdir()
        marker = runtime / 'hearth-shell-up'
        marker.touch()
        script(self.store, 'echo store; sleep 30')
        self.assertEqual(self.start_session(), ['store', 'builtin'])
        self.assertFalse(marker.exists())

    def test_fresh_shell_marker_keeps_desktop_running(self):
        script(self.store, 'echo store; touch "$XDG_RUNTIME_DIR/hearth-shell-up"; sleep 3')
        self.assertEqual(self.start_session(), ['store'])
        self.assertFalse((self.state / 'signin-crash').exists())

    def test_game_mode_in_this_session_is_ready_without_a_shell_marker(self):
        # A script named gamescope (its process name is the file's): a copied sleep isn't one on every runner
        # (a multi-call coreutils looks at its own name and quits).
        gamescope = self.root / 'gamescope'
        script(gamescope, 'sleep 4')
        script(self.store, f'echo store; exec {shlex.quote(str(gamescope))}')
        # up_secs well past the fake Game Mode's start: on a busy CI machine (the full suite) 2 s could run out first
        self.assertEqual(self.start_session(up_secs=8), ['store'])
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

    # ---- the owner's NVIDIA PC, Dec 20, 2026: after Set up sign-in every sign-in was still the built-in session, and
    # nothing said why. Now each sign-in says which session it starts and why, and nothing blocks for good.
    def runtime_note(self):
        return (self.root / 'runtime' / 'hearth-signin-now').read_text().strip()

    def session_log(self):
        p = self.state.parent.parent / 'share/nimbus/session.log'
        return p.read_text() if p.exists() else ''

    def start_logged(self, **kw):
        runtime = self.root / 'runtime'
        runtime.mkdir(exist_ok=True)
        return subprocess.run(
            ['sh', self.start], check=True, text=True, capture_output=True, timeout=10,
            env={**os.environ, 'XDG_STATE_HOME': str(self.state.parent), 'XDG_DATA_HOME': str(self.state.parent.parent / 'share'),
                 'XDG_RUNTIME_DIR': str(runtime), 'HEARTH_SIGNIN_UP_SECS': '2', **kw},
        ).stdout.splitlines()

    def test_every_sign_in_says_which_session_and_why(self):
        self.assertEqual(self.start_logged(), ['builtin'])
        self.assertTrue(self.runtime_note().startswith('builtin '), self.runtime_note())
        self.assertIn("sign-in: the session built into Hearth OS (the Store's Session isn't installed", self.session_log())
        script(self.store, 'echo store; touch "$XDG_RUNTIME_DIR/hearth-shell-up"; sleep 3')
        self.assertEqual(self.start_logged(), ['store'])
        self.assertEqual(self.runtime_note(), f'store {self.store}')
        self.assertIn(f"sign-in: the Store's Session ({self.store})", self.session_log())

    def test_the_block_says_why_and_ends_with_a_new_version(self):
        script(self.store, 'echo store; exit 1')
        self.start_logged(); self.start_logged()
        self.assertEqual(self.start_logged(), ['builtin'])
        self.assertIn('stopped right after starting twice', self.runtime_note())
        self.assertIn('stopped right after starting twice', self.session_log())
        # The Store installs another version (another folder): it's tried again.
        newer = self.root / 'store-1.18.10'
        script(newer, 'echo newer; touch "$XDG_RUNTIME_DIR/hearth-shell-up"; sleep 3')
        script(self.part, 'printf "%s\\n" ' + shlex.quote(str(newer)))
        self.assertEqual(self.start_logged(), ['newer'])

    def test_an_older_helpers_block_gets_one_more_try(self):
        # chris-hearth may have "blocked" from the helper before this one, which never let go.
        self.state.mkdir(parents=True)
        (self.state / 'signin-crash').write_text('blocked\n')
        script(self.store, 'echo store; touch "$XDG_RUNTIME_DIR/hearth-shell-up"; sleep 3')
        self.assertEqual(self.start_logged(), ['store'])
        self.assertFalse((self.state / 'signin-crash').exists())

    def test_an_older_setup_is_brought_up_to_date(self):
        # A PC set up before this (no "Hearth (built-in)" entry of its own, nimbus.desktop the built-in session): the
        # Session update's Update sign-in (the package's install again) makes nimbus.desktop the starter too.
        builtin = self.root / setup.BUILTIN
        builtin.parent.mkdir(parents=True)
        script(builtin, 'exit 0')
        entry = self.root / setup.BUILTIN_ENTRY
        entry.parent.mkdir(parents=True)
        original_entry = b'[Desktop Entry]\nName=Hearth\nExec=/usr/bin/nimbus-session\n'
        entry.write_bytes(original_entry)
        (self.root / setup.DROP_IN.parent).mkdir(parents=True)
        setup.install(self.root, START)
        (self.root / setup.BUILTIN_CHOICE).unlink()
        entry.write_bytes(setup.desktop('Hearth (built-in)', 'usr/bin/env HEARTH_SESSION_BUILTIN_FLAG=/dev/null /usr/bin/nimbus-session'))
        setup.install(self.root, START)
        self.assertIn(b'hearth-signin-start', entry.read_bytes())
        self.assertIn(b'Hearth (built-in)', (self.root / setup.BUILTIN_CHOICE).read_bytes())
        setup.restore(self.root)
        self.assertEqual(entry.read_bytes(), original_entry)
        self.assertFalse((self.root / setup.BUILTIN_CHOICE).exists())

    def test_the_store_page_checks_the_sign_in_live(self):
        main = (Path(__file__).resolve().parents[3] / 'hosts/hearth-ui/apps/store/src/main.rs').read_text()
        live = (Path(__file__).resolve().parents[3] / 'hosts/hearth-ui/apps/store/src/signin_live.rs').read_text()
        view = (Path(__file__).resolve().parents[3] / 'hosts/hearth-ui/apps/store/src/view.rs').read_text()
        self.assertIn('mod signin_live;', main)
        self.assertIn('"hearth-signin-now"', live)
        self.assertIn('/parts/hearth-session/', live)
        self.assertIn(str(setup.STARTER), live, 'the Store reads the starter the setup installs')
        card = view.split('fn signin_card', 1)[1].split('\nfn ', 1)[0]
        self.assertIn('crate::signin_live_line()', card)
        self.assertIn('Msg::SigninRetry', card)
        self.assertIn('Msg::SigninUpdate', card)
        start = START.read_text()
        self.assertIn('$XDG_RUNTIME_DIR/hearth-signin-now', start)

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
        # Every "Hearth" entry goes through the starter; the built-in session is its own choice.
        self.assertIn(str(setup.STARTER).encode(), entry.read_bytes())
        self.assertIn(b'Hearth (built-in)', (self.root / setup.BUILTIN_CHOICE).read_bytes())

        setup.restore(self.root)
        self.assertFalse(drop_in.exists())
        self.assertFalse((self.root / setup.STARTER).exists())
        self.assertFalse((self.root / setup.BUILTIN_CHOICE).exists())
        self.assertEqual(entry.read_bytes(), original_entry)
        self.assertEqual(autologin.read_bytes(), original)
        self.assertEqual(workaround.read_bytes(), override)

        marker = self.root / setup.OWNER_OFF
        self.assertEqual(marker.read_text(), 'turned off by owner\n')
        setup.restore(self.root)
        setup.install(self.root, START)
        self.assertFalse(drop_in.exists())
        self.assertTrue(marker.exists())
        self.assertEqual(autologin.read_bytes(), original)

        setup.install(self.root, START, explicit=True)
        self.assertEqual(drop_in.read_bytes(), setup.SELECTION)
        self.assertFalse(marker.exists())
        self.assertEqual(autologin.read_bytes(), original)
        self.assertEqual(workaround.read_bytes(), override)

    def test_package_configure_does_not_opt_back_in(self):
        repo = Path(__file__).resolve().parents[3]
        admin = (NIMBUS / 'hearth-admin').read_text()
        deb = (repo / '.github/scripts/hearth-signin-deb.sh').read_text()
        signin_action = admin.split("elif cmd == 'signin-session'", 1)[1].split('elif', 1)[0]
        self.assertIn("action = 'enable' if argv[2] == 'install' else 'undo'", signin_action)
        postinst = deb.split('DEBIAN/postinst', 1)[1].split('DEBIAN/prerm', 1)[0]
        self.assertIn('hearth-signin-setup.py install', postinst)
        self.assertNotIn('hearth-signin-setup.py enable', postinst)
        prerm = deb.split('DEBIAN/prerm', 1)[1].split("cat >", 1)[0]
        self.assertNotIn('deconfigure', prerm)


# Dec 17, 2026: the package's postinst ran with `set -eu`, so a refused check (check_sddm) failed it. dpkg then left the
# package half-configured, and hearth-unlock starts the PC without your packages while dpkg is half done (red flag 2).
# Now its scripts always end well and the reason goes to status.json for the Store's Set up sign-in card.
REPO = Path(__file__).resolve().parents[3]
DEB = REPO / '.github/scripts/hearth-signin-deb.sh'
SETUP_CMD = '/usr/bin/python3 -I /usr/libexec/hearth-signin-bootstrap/hearth-signin-setup.py'


def package_script(name):
    text = DEB.read_text()
    return text.split(f'cat >"$root/DEBIAN/{name}" <<\'SCRIPT\'\n', 1)[1].split('\nSCRIPT\n', 1)[0] + '\n'


class PackageNeverFails(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.t = Path(tmp.name)
        self.root = self.t / 'root'

    def sddm_root(self, later_drop_in=False):
        """A system where installing is possible, or refused by check_sddm (a later SDDM drop-in takes priority)."""
        builtin = self.root / setup.BUILTIN
        builtin.parent.mkdir(parents=True)
        script(builtin, 'exit 0')
        entry = self.root / setup.BUILTIN_ENTRY
        entry.parent.mkdir(parents=True)
        entry.write_text('[Desktop Entry]\nName=Hearth\n')
        (self.root / setup.DROP_IN.parent).mkdir(parents=True)
        if later_drop_in:
            (self.root / setup.DROP_IN.parent / 'zzzzzz-other.conf').write_text('[Autologin]\nSession=x.desktop\n')

    def run_package_script(self, name, arg, action_root=None, starter=START):
        """The package's script as dpkg runs it, with its setup call pointed at this made-up system."""
        runner = self.t / 'runner.py'
        runner.write_text(
            'import importlib.util, sys\n'
            f'spec = importlib.util.spec_from_file_location("s", {str(NIMBUS / "hearth-signin-setup.py")!r})\n'
            's = importlib.util.module_from_spec(spec); spec.loader.exec_module(s)\n'
            'from pathlib import Path\n'
            'try:\n'
            f'    s.act(Path({str(action_root or self.root)!r}), sys.argv[1], Path({str(starter)!r}))\n'
            'except Exception as e:\n'
            '    sys.exit(str(e))\n')
        body = package_script(name)
        self.assertIn(SETUP_CMD, body)
        path = self.t / name
        path.write_text(body.replace(SETUP_CMD, f'{shlex.quote(os.sys.executable)} {shlex.quote(str(runner))}'))
        return subprocess.run(['sh', str(path), arg], capture_output=True, text=True, timeout=60)

    def status(self):
        import json
        return json.loads((self.root / setup.STATUS).read_text())

    def test_scripts_have_no_set_e_and_always_end_well(self):
        for name in ('postinst', 'prerm'):
            body = package_script(name)
            self.assertNotIn('set -e', body, name)
            self.assertIn('|| true', body, name)
            self.assertTrue(body.rstrip().endswith('exit 0'), name)
            path = self.t / (name + '-false')
            path.write_text(body.replace(SETUP_CMD, 'false'))
            for arg in ('configure', 'remove', 'upgrade', 'abort-upgrade'):
                self.assertEqual(subprocess.run(['sh', str(path), arg]).returncode, 0, (name, arg))

    def test_a_failing_check_sddm_leaves_dpkg_configured_and_tells_the_store(self):
        self.sddm_root(later_drop_in=True)
        r = self.run_package_script('postinst', 'configure')
        self.assertEqual(r.returncode, 0, 'dpkg marks the package configured only when postinst ends with 0')
        self.assertIn('later SDDM drop-in', r.stderr, 'the reason is still printed for the install log')
        st = self.status()
        self.assertEqual(st['state'], 'refused')
        self.assertIn('A later SDDM drop-in takes priority', st['message'])
        self.assertIn("wasn't changed", st['message'])
        self.assertFalse((self.root / setup.DROP_IN).exists(), 'nothing was changed')
        self.assertFalse((self.root / setup.STARTER).exists())

    def test_a_failing_install_leaves_dpkg_configured_and_tells_the_store(self):
        self.sddm_root()
        r = self.run_package_script('postinst', 'configure', starter=self.t / 'no-such-starter')
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.status()['state'], 'refused')
        self.assertFalse((self.root / setup.DROP_IN).exists())

    def test_a_good_install_and_a_failing_undo_both_end_well(self):
        self.sddm_root()
        self.assertEqual(self.run_package_script('postinst', 'configure').returncode, 0)
        self.assertEqual(self.status()['state'], 'on')
        self.assertEqual((self.root / setup.DROP_IN).read_bytes(), setup.SELECTION)
        self.assertEqual(self.run_package_script('prerm', 'remove').returncode, 0)
        self.assertEqual(self.status()['state'], 'off')
        self.assertFalse((self.root / setup.DROP_IN).exists())
        # an undo that can't work (the root is a file) still lets the package go, and says why
        bad = self.t / 'not-a-folder'
        bad.write_text('')
        r = self.run_package_script('prerm', 'remove', action_root=bad)
        self.assertEqual(r.returncode, 0)

    def test_the_store_card_shows_the_installers_reason(self):
        main = (REPO / 'hosts/hearth-ui/apps/store/src/main.rs').read_text()
        view = (REPO / 'hosts/hearth-ui/apps/store/src/view.rs').read_text()
        self.assertIn('"/var/lib/hearth/signin/status.json"', main)
        self.assertEqual(str(setup.STATUS), 'var/lib/hearth/signin/status.json', 'the Store reads where the installer writes')
        self.assertIn('signin_reason(', main.split('fn signin_change', 1)[1].split('\n}\n', 1)[0])
        card = view.split('fn signin_card', 1)[1].split('\nfn ', 1)[0]
        self.assertIn('crate::signin_status()', card)
        self.assertIn('"refused"', card)
