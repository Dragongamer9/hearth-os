"""Tests for os/system_files/usr/libexec/nimbus/hearth-flatpak-setup: a never-initialised /var/lib/flatpak/repo
(Peppermint up to 0.6.0: "opening repo: openat(config)") moved aside when empty and given its config back when it
has objects, and when Bazaar gets installed."""
import sys
sys.dont_write_bytecode = True
import contextlib
import importlib.machinery
import importlib.util
import io
import os
import pathlib
import shutil
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parents[3]


def load():
    path = REPO / 'os' / 'system_files' / 'usr' / 'libexec' / 'nimbus' / 'hearth-flatpak-setup'
    loader = importlib.machinery.SourceFileLoader('hearth_flatpak_setup', str(path))
    spec = importlib.util.spec_from_loader('hearth_flatpak_setup', loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


fs = load()


class Repo(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='hearth-flatpak-test-')
        self.repo = os.path.join(self.tmp, 'var/lib/flatpak/repo')

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def quiet(self, fn, *a):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            return fn(*a), out.getvalue()

    def test_states(self):
        self.assertEqual(fs.repo_state(self.repo), 'missing')
        os.makedirs(os.path.join(self.repo, 'objects', 'ab'))
        os.makedirs(os.path.join(self.repo, 'tmp'))
        self.assertEqual(fs.repo_state(self.repo), 'empty-no-config')
        open(os.path.join(self.repo, 'objects', 'ab', 'cdef.file'), 'w').close()
        self.assertEqual(fs.repo_state(self.repo), 'objects-no-config')
        open(os.path.join(self.repo, 'config'), 'w').close()
        self.assertEqual(fs.repo_state(self.repo), 'ok')

    def test_empty_repo_moved_aside(self):
        os.makedirs(os.path.join(self.repo, 'objects', 'ab'))     # what tmpfiles.d made at boot
        r, out = self.quiet(fs.fix_repo, self.repo, 1234)
        self.assertEqual(r, 'moved-aside')
        self.assertFalse(os.path.exists(self.repo))
        self.assertTrue(os.path.isdir(self.repo + '.broken-1234'))
        self.assertIn('never initialised', out)

    def test_repo_with_objects_kept_and_config_written(self):
        os.makedirs(os.path.join(self.repo, 'objects', 'ab'))
        open(os.path.join(self.repo, 'objects', 'ab', 'cdef.file'), 'w').close()
        r, out = self.quiet(fs.fix_repo, self.repo)
        self.assertEqual(r, 'config-written')
        self.assertIn('WARNING', out)
        self.assertIn('mode=bare-user-only', pathlib.Path(self.repo, 'config').read_text())
        self.assertTrue(os.path.exists(os.path.join(self.repo, 'objects', 'ab', 'cdef.file')))
        self.assertEqual(self.quiet(fs.fix_repo, self.repo)[0], 'ok')

    def test_main_with_a_fake_root(self):
        os.makedirs(os.path.join(self.repo, 'objects'))
        r, out = self.quiet(fs.main, ['x', '--root', self.tmp])
        self.assertEqual(r, 0)
        self.assertIn('moved-aside', out)


NEW = """[core]
repo_version=1
mode=bare-user-only
min-free-space-size=500MB
xa.applied-remotes=flathub;

[remote "flathub"]
url=https://dl.flathub.org/repo/
xa.title=Flathub
"""


class YourOwnSetup(unittest.TestCase):
    """What a person did to Flathub stays (red flag 9): it was put back at every start (Dec 27, 2026)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='hearth-flatpak-own-')
        self.addCleanup(shutil.rmtree, self.tmp, True)
        os.makedirs(os.path.join(self.tmp, fs.REPO))
        self.config = pathlib.Path(self.tmp, fs.REPO, 'config')
        self.asked = []
        old = fs.ROOT, fs.flatpak
        self.addCleanup(lambda: (setattr(fs, 'ROOT', old[0]), setattr(fs, 'flatpak', old[1])))
        fs.ROOT = self.tmp

        def flatpak(args, timeout=0):
            self.asked.append(args[0])
            if args[0] == 'remote-add':
                self.config.write_text(self.config.read_text() + '\n[remote "flathub"]\nurl=x\n')
            return 0, ''
        fs.flatpak = flatpak

    def setup(self, text):
        self.config.write_text(text)
        self.asked.clear()
        with contextlib.redirect_stdout(io.StringIO()):
            r = fs.ensure_remote()
        return r, 'remote-add' in self.asked, self.config.read_text() == text

    def test_a_new_one_is_left_as_flatpak_made_it(self):
        self.assertEqual(self.setup(NEW), (True, False, True))

    def test_turned_off_stays_off(self):
        self.assertEqual(self.setup(NEW + 'xa.disable=true\n'), (True, False, True))

    def test_taken_out_stays_out(self):
        self.assertEqual(self.setup(NEW.split('\n[remote')[0] + '\n[remote "mine"]\nurl=https://example.org/\n'), (None, False, True))

    def test_never_there_it_comes_once(self):
        old = '[core]\nrepo_version=1\nmode=bare-user-only\n'
        self.assertEqual(self.setup(old), (True, True, False))
        self.assertEqual(self.setup(old), (None, False, True), 'taken out after that: left out')


class BazaarPlan(unittest.TestCase):
    def test_plan(self):
        self.assertEqual(fs.bazaar_plan(True, False, False), 'skip-packaged')
        self.assertEqual(fs.bazaar_plan(False, True, True), 'override')
        self.assertEqual(fs.bazaar_plan(False, False, True), 'skip-removed')
        self.assertEqual(fs.bazaar_plan(False, False, False), 'install')

    def test_state_is_kept_for_settings(self):
        tmp = tempfile.mkdtemp(prefix='hearth-flatpak-state-')
        self.addCleanup(shutil.rmtree, tmp, True)
        old = fs.ROOT
        fs.ROOT = tmp
        try:
            fs.save_state(False, 'bazaar', 'offline')
        finally:
            fs.ROOT = old
        import json
        st = json.loads(pathlib.Path(tmp, 'var/lib/hearth/flatpak-setup.json').read_text())
        self.assertEqual((st['ok'], st['step'], st['message']), (False, 'bazaar', 'offline'))

    def test_bazaar_gets_hearths_gtk_colours(self):
        src = (REPO / 'os' / 'system_files' / 'usr' / 'libexec' / 'nimbus' / 'hearth-flatpak-setup').read_text()
        self.assertIn("BAZAAR = 'io.github.kolunmi.Bazaar'", src)
        self.assertIn('xdg-config/gtk-4.0:ro', src)

    def test_service_retries_and_runs_every_boot(self):
        unit = (REPO / 'os' / 'system_files' / 'usr' / 'lib' / 'systemd' / 'system' / 'hearth-flatpak-setup.service').read_text()
        self.assertIn('Restart=on-failure', unit)
        self.assertIn('WantedBy=multi-user.target', unit)
        for b in ('anatase', 'peppermint'):
            build = (REPO / 'os-bases' / b / 'build.sh').read_text()
            self.assertIn('systemctl enable hearth-flatpak-setup.service', build, b)


if __name__ == '__main__':
    unittest.main()
