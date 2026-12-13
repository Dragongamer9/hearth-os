"""hearth-link-desktop-env: PC Remote Play said "Could not find wayland compositor" in Desktop Mode on the owner's PC
(Dec 12, 2026): hearth-link.service was restarted during the Firebox → labwc switch with no WAYLAND_DISPLAY and kept
that. Every Mantel start now gives the user manager this desktop's variables and restarts a running Hearth Link only
when its desktop differs (red flag 23: the bug gets a test)."""
import os
import pathlib
import shutil
import stat
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
SCRIPT = SHELL / 'hearth-link-desktop-env'

FAKE_SYSTEMCTL = """#!/bin/sh
echo "$*" >> "$CALLS"
case "$*" in
  *"show -p MainPID --value hearth-link.service"*) cat "$PIDFILE" 2>/dev/null || echo 0 ;;
esac
exit 0
"""


class LinkDesktopEnv(unittest.TestCase):
    def setUp(self):
        self.d = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.d, True)
        b = self.d / 'bin'
        b.mkdir()
        sc = b / 'systemctl'
        sc.write_text(FAKE_SYSTEMCTL)
        sc.chmod(sc.stat().st_mode | stat.S_IEXEC)
        self.calls = self.d / 'calls'
        self.pidfile = self.d / 'pid'
        self.proc = self.d / 'proc'
        self.path = f"{b}:{os.environ.get('PATH', '/usr/bin:/bin')}"

    def link_running_with(self, env):
        (self.proc / '4242').mkdir(parents=True)
        (self.proc / '4242' / 'environ').write_bytes(b''.join(f'{k}={v}'.encode() + b'\0' for k, v in env.items()))
        self.pidfile.write_text('4242\n')

    def run_it(self, **env):
        e = {'PATH': self.path, 'CALLS': str(self.calls), 'PIDFILE': str(self.pidfile), 'HEARTH_PROC': str(self.proc), **env}
        r = subprocess.run(['sh', str(SCRIPT)], env=e, capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        return self.calls.read_text().splitlines() if self.calls.exists() else []

    def test_the_owners_case_link_without_a_desktop_is_restarted(self):
        self.link_running_with({'XDG_RUNTIME_DIR': '/run/user/1000'})  # no WAYLAND_DISPLAY, as on chris-hearth
        calls = self.run_it(WAYLAND_DISPLAY='wayland-0', DISPLAY=':0', XDG_RUNTIME_DIR='/run/user/1000')
        self.assertIn('--user import-environment WAYLAND_DISPLAY DISPLAY XDG_RUNTIME_DIR', calls)
        self.assertIn('--user try-restart hearth-link.service', calls)

    def test_an_old_desktops_socket_is_restarted_too(self):
        self.link_running_with({'WAYLAND_DISPLAY': 'wayland-1', 'DISPLAY': ':0'})
        calls = self.run_it(WAYLAND_DISPLAY='wayland-0', DISPLAY=':0', XDG_RUNTIME_DIR='/run/user/1000')
        self.assertIn('--user try-restart hearth-link.service', calls)

    def test_a_link_that_already_matches_is_left_alone(self):
        # A save sync or a stream running in Hearth Link isn't cut for nothing.
        self.link_running_with({'WAYLAND_DISPLAY': 'wayland-0', 'DISPLAY': ':0'})
        calls = self.run_it(WAYLAND_DISPLAY='wayland-0', DISPLAY=':0', XDG_RUNTIME_DIR='/run/user/1000')
        self.assertFalse([c for c in calls if 'restart' in c], calls)

    def test_a_stopped_link_is_never_started(self):
        calls = self.run_it(WAYLAND_DISPLAY='wayland-0', XDG_RUNTIME_DIR='/run/user/1000')
        self.assertFalse([c for c in calls if 'restart' in c or 'start hearth' in c], calls)
        self.assertIn('--user import-environment WAYLAND_DISPLAY XDG_RUNTIME_DIR', calls)  # unset DISPLAY isn't passed

    def test_no_desktop_changes_nothing(self):
        self.link_running_with({})
        self.assertEqual(self.run_it(XDG_RUNTIME_DIR='/run/user/1000'), [])

    def test_mantel_runs_it_at_every_start(self):
        qml = (SHELL / 'shell.qml').read_text()
        self.assertIn('hearth-link-desktop-env', qml)
        self.assertTrue(os.access(SCRIPT, os.X_OK))


if __name__ == '__main__':
    unittest.main()
