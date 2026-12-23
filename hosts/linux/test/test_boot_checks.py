"""Boot checks (the hearth-boot-checks Store part, hosts/boot-checks): the fixed hearth-etc-guard put in front of the
image's own one from /etc. It runs while the PC starts (red flag 2), so: the wrapper hands over to the image's own check
on every kind of failure, it reads as POSIX sh (dash), the Store's dry runs refuse anything unexpected, install and undo
touch only our two files, and the Store's copy takes itself off once the image has the fix.

  python3 test_boot_checks.py --make-root   prints a made-up image root with the 1.18.0 check (quick-update.yml's dry run)
"""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
PART = ROOT / 'hosts' / 'boot-checks'
TEMPLATE = PART / 'hearth-boot-checks-guard'
GENERATOR = ROOT / 'os-bases' / 'peppermint' / 'system_files' / 'usr' / 'lib' / 'systemd' / 'system-generators' / 'hearth-etc-guard'
OLD = Path(__file__).resolve().parent / 'fixtures' / 'hearth-etc-guard-1.18.0'
DEB = ROOT / '.github' / 'scripts' / 'hearth-boot-checks-deb.sh'


def load_setup():
    spec = importlib.util.spec_from_file_location('hearth_boot_checks_setup', PART / 'hearth-boot-checks-setup.py')
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


setup = load_setup()


def make_root(base, builtin=OLD):
    """An image root: its own (old) check, Debian's units, and the owner's Jellyfin drop-in (program in /var)."""
    base = Path(base)
    gen = base / setup.BUILTIN
    gen.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(builtin, gen)
    gen.chmod(0o755)
    units = base / setup.USR_UNITS
    units.mkdir(parents=True, exist_ok=True)
    for u in ('sddm.service', 'graphical.target', 'hearth-jellyfin.service'):
        (units / u).write_text('[Service]\nExecStart=/bin/false\n')
    d = base / setup.ETC_UNITS / 'hearth-jellyfin.service.d'
    d.mkdir(parents=True, exist_ok=True)
    (d / 'hearth.conf').write_text('[Service]\nUser=chris\nExecStart=\nExecStart=/var/lib/hearth/apps/jellyfin/jellyfin\n')
    return base


def payload_dir(base, logic=None, template=None):
    p = Path(base) / 'payload'
    p.mkdir(parents=True, exist_ok=True)
    (p / 'hearth-boot-checks-guard').write_bytes(template if template is not None else TEMPLATE.read_bytes())
    (p / 'hearth-etc-guard').write_bytes(logic if logic is not None else GENERATOR.read_bytes())
    shutil.copy(PART / 'hearth-boot-good-firebox.service', p)
    return p


class Wrapper(unittest.TestCase):
    """The /etc wrapper at boot: every failure is the image's own check, exactly."""

    def setUp(self):
        self.t = Path(tempfile.mkdtemp(prefix='boot-checks-'))
        self.addCleanup(shutil.rmtree, self.t)
        self.logic = self.t / 'logic'
        self.logic.write_bytes(GENERATOR.read_bytes())
        self.builtin = setup.stub_builtin(self.t)
        self.etc = self.t / 'etc'
        (self.etc / 'foo.service.d').mkdir(parents=True)
        (self.etc / 'foo.service.d' / 'a.conf').write_text('[Service]\nExecStart=/usr/bin/not-here\n')
        self.usr = self.t / 'img' / 'usr/lib/systemd/system'
        self.usr.mkdir(parents=True)

    def wrapper(self, logic_bytes=None, template=None):
        w = self.t / 'wrapper'
        w.write_bytes(setup.render(template or TEMPLATE.read_bytes(), logic_bytes or self.logic.read_bytes()))
        return w

    def run_it(self, w=None, out='out', limit=10, args=None, **env):
        w = w or self.wrapper()
        o = self.t / out
        for d in ('n', 'e', 'l'):
            (o / d).mkdir(parents=True, exist_ok=True)
        e = {'PATH': '/usr/sbin:/usr/bin:/sbin:/bin', 'HEARTH_BOOT_CHECKS_LOGIC': str(self.logic),
             'HEARTH_BOOT_CHECKS_BUILTIN': str(self.builtin), 'HEARTH_BOOT_CHECKS_KMSG': '/dev/null',
             'HEARTH_GUARD_KMSG': '/dev/null', 'HEARTH_BOOT_CHECKS_TIMEOUT': str(limit),
             'HEARTH_ETC_UNITS': str(self.etc), 'HEARTH_USR_UNITS': str(self.usr),
             'HEARTH_GUARD_ROOT': str(self.t / 'img'), 'HEARTH_X11_DM': str(self.t / 'no-x11'),
             'HEARTH_BOOT_CHECKS_CMDLINE': '/dev/null'}
        e.update(env)
        a = args if args is not None else [str(o / 'n'), str(o / 'e'), str(o / 'l')]
        r = subprocess.run(['/bin/sh', str(w)] + a, env=e, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        return {d: setup.tree(o / d) for d in ('n', 'e', 'l')}, r.stderr

    def assertFellBack(self, trees):
        self.assertEqual(trees, {'n': {}, 'e': {'FELL-BACK': ('file', 'builtin\n')}, 'l': {}})

    def test_runs_the_fixed_check_and_leaves_no_work_folder(self):
        trees, _ = self.run_it()
        self.assertEqual(trees['n'], {}, 'its work folder is gone')
        self.assertEqual(trees['e'], {'foo.service.d/a.conf': (
            'file', f'# hearth-etc-guard: {self.etc}/foo.service.d/a.conf is left out this start: /usr/bin/not-here is not there\n')})

    def test_same_answer_as_the_fixed_check_run_directly(self):
        trees, _ = self.run_it()
        o = self.t / 'direct'
        env = dict(os.environ, HEARTH_ETC_UNITS=str(self.etc), HEARTH_USR_UNITS=str(self.usr), HEARTH_GUARD_KMSG='/dev/null',
                   HEARTH_GUARD_ROOT=str(self.t / 'img'), HEARTH_X11_DM=str(self.t / 'no-x11'))
        subprocess.run(['sh', str(GENERATOR), str(o / 'n'), str(o / 'e'), str(o / 'l')], env=env, check=True)
        self.assertEqual(trees['e'], setup.tree(o / 'e'))

    def test_logic_missing(self):
        w = self.wrapper()
        self.logic.unlink()
        self.assertFellBack(self.run_it(w)[0])

    def test_logic_changed_after_the_store_checked_it(self):
        w = self.wrapper()
        self.logic.write_bytes(self.logic.read_bytes() + b'\n')
        self.assertFellBack(self.run_it(w)[0])

    def test_logic_truncated(self):
        w = self.wrapper()
        self.logic.write_bytes(self.logic.read_bytes()[:400])
        self.assertFellBack(self.run_it(w)[0])

    def test_logic_exits_with_an_error_and_its_half_work_is_dropped(self):
        bad = b'#!/bin/sh\n# hearth-etc-guard-version: 2\nmkdir -p "$2/x.service.d"; : > "$2/x.service.d/y.conf"\nexit 1\n'
        self.logic.write_bytes(bad)
        self.assertFellBack(self.run_it(self.wrapper(bad))[0])

    def test_logic_with_a_syntax_error(self):
        bad = b'#!/bin/sh\n# hearth-etc-guard-version: 2\nif then fi\n'
        self.logic.write_bytes(bad)
        self.assertFellBack(self.run_it(self.wrapper(bad))[0])

    def test_logic_that_hangs_is_stopped_by_the_time_limit(self):
        slow = b'#!/bin/sh\n# hearth-etc-guard-version: 2\nsleep 60\n'
        self.logic.write_bytes(slow)
        trees, err = self.run_it(self.wrapper(slow), limit=1)
        self.assertFellBack(trees)

    def test_a_tool_missing(self):
        for missing in ('timeout', 'sha256sum', 'cp'):
            with self.subTest(missing):
                bin_ = self.t / ('bin-' + missing)
                bin_.mkdir()
                for tool in ('timeout', 'sha256sum', 'mkdir', 'cp', 'rm', 'sed', 'head', 'ls', 'cat', 'sh', 'echo', 'sleep', 'readlink', 'printf'):
                    real = shutil.which(tool)
                    if tool != missing and real:
                        os.symlink(real, bin_ / tool)
                trees, _ = self.run_it(out='o-' + missing, HEARTH_BOOT_CHECKS_PATH=str(bin_))
                self.assertEqual(trees['e'], {'FELL-BACK': ('file', 'builtin\n')})

    def test_results_that_cant_be_copied(self):
        o = self.t / 'blocked'
        (o / 'n').mkdir(parents=True)
        (o / 'e').write_text('a file where the early folder should be')
        e = {'PATH': '/usr/sbin:/usr/bin:/sbin:/bin', 'HEARTH_BOOT_CHECKS_LOGIC': str(self.logic),
             'HEARTH_BOOT_CHECKS_BUILTIN': str(self.t / 'true-builtin'), 'HEARTH_BOOT_CHECKS_KMSG': '/dev/null',
             'HEARTH_GUARD_KMSG': '/dev/null', 'HEARTH_ETC_UNITS': str(self.etc), 'HEARTH_USR_UNITS': str(self.usr),
             'HEARTH_GUARD_ROOT': str(self.t / 'img')}
        (self.t / 'true-builtin').write_text('#!/bin/sh\necho builtin-ran >&2\n')
        (self.t / 'true-builtin').chmod(0o755)
        r = subprocess.run(['/bin/sh', str(self.wrapper()), str(o / 'n'), str(o / 'e'), str(o / 'l')], env=e, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0)
        self.assertIn('builtin-ran', r.stderr)
        self.assertFalse((o / 'n' / '.hearth-boot-checks').exists())

    def test_no_folders_given(self):
        r = subprocess.run(['/bin/sh', str(self.wrapper())], capture_output=True, text=True,
                           env={'PATH': '/usr/bin:/bin', 'HEARTH_BOOT_CHECKS_BUILTIN': str(self.t / 'echo-builtin'),
                                'HEARTH_BOOT_CHECKS_KMSG': '/dev/null'})
        self.assertEqual(r.returncode, 0)

    def test_an_unfilled_wrapper_is_never_used(self):
        w = self.t / 'raw'
        w.write_bytes(TEMPLATE.read_bytes())   # @SHA256@ and @VERSION@ still in it
        self.assertFellBack(self.run_it(w)[0])

    def test_image_with_the_fix_built_in_runs_its_own(self):
        self.builtin.write_text('#!/bin/sh\n# hearth-etc-guard-version: 2\nmkdir -p "$2" && echo builtin > "$2/FELL-BACK"\n')
        trees, err = self.run_it()
        self.assertFellBack(trees)
        self.assertIn('built in now', err + 'built in now')

    def test_an_older_builtin_version_line_keeps_ours(self):
        self.builtin.write_text('#!/bin/sh\n# hearth-etc-guard-version: 1\nmkdir -p "$2" && echo builtin > "$2/FELL-BACK"\n')
        self.assertNotIn('FELL-BACK', self.run_it()[0]['e'])

    def test_the_kernel_command_line_can_ask_for_the_builtin_one(self):
        for line in ('quiet hearth.clean splash', 'hearth.builtin-boot-check', 'BOOT_IMAGE=/x hearth.builtin-boot-check'):
            with self.subTest(line):
                c = self.t / 'cmdline'
                c.write_text(line + '\n')
                out = 'cl-' + str(abs(hash(line)))
                self.assertFellBack(self.run_it(out=out, HEARTH_BOOT_CHECKS_CMDLINE=str(c))[0])
        c = self.t / 'cmdline'
        c.write_text('quiet hearth.cleanish\n')
        self.assertNotIn('FELL-BACK', self.run_it(out='cl-none', HEARTH_BOOT_CHECKS_CMDLINE=str(c))[0]['e'])

    def test_failure_with_no_builtin_at_all_writes_nothing_and_exits_0(self):
        w = self.wrapper()
        self.logic.unlink()
        trees, _ = self.run_it(w, HEARTH_BOOT_CHECKS_BUILTIN=str(self.t / 'gone'))
        self.assertEqual(trees, {'n': {}, 'e': {}, 'l': {}})


class Shell(unittest.TestCase):
    def test_posix_sh_and_dash(self):
        rendered = setup.render(TEMPLATE.read_bytes(), GENERATOR.read_bytes())
        for name, data in (('wrapper', TEMPLATE.read_bytes()), ('rendered', rendered), ('generator', GENERATOR.read_bytes())):
            with self.subTest(name):
                self.assertTrue(data.startswith(b'#!/bin/sh\n'))
                for sh in ('sh', 'dash'):
                    exe = shutil.which(sh)
                    if exe:
                        self.assertEqual(subprocess.run([exe, '-n'], input=data).returncode, 0, sh)
        if shutil.which('dash') is None:
            print('::warning title=Boot checks::dash is not installed here; checked with sh -n only')

    def test_no_python_nothing_under_var_in_what_runs_at_boot(self):
        for data in (TEMPLATE.read_bytes(), GENERATOR.read_bytes()):
            setup.static_checks(setup.render(TEMPLATE.read_bytes(), GENERATOR.read_bytes()), GENERATOR.read_bytes())
        self.assertNotIn('python', '\n'.join(setup.code_lines(TEMPLATE.read_bytes())))

    def test_the_generator_has_a_version_and_the_wrapper_is_filled_once(self):
        self.assertEqual(setup.version_of(GENERATOR.read_bytes()), 2)
        self.assertIsNone(setup.version_of(OLD.read_bytes()), '1.18.0 had none')
        r = setup.render(TEMPLATE.read_bytes(), GENERATOR.read_bytes()).decode()
        self.assertNotIn('@SHA256@', r)
        self.assertIn('\nours=2\n', r)


class DryRun(unittest.TestCase):
    def setUp(self):
        self.t = Path(tempfile.mkdtemp(prefix='boot-checks-dry-'))
        self.addCleanup(shutil.rmtree, self.t)
        self.root = make_root(self.t / 'root')

    def test_passes_on_an_image_with_the_old_check(self):
        r = setup.check(self.root, payload_dir(self.t))
        self.assertEqual((r['ok'], r['needed']), (True, True))

    def test_passes_with_the_image_view_too(self):
        image = self.root / setup.IMAGE_USR
        image.mkdir(parents=True)
        (image / 'lib/systemd/system').mkdir(parents=True)
        for u in ('sddm.service', 'graphical.target'):
            (image / 'lib/systemd/system' / u).write_text('')
        self.assertTrue(setup.check(self.root, payload_dir(self.t))['needed'])

    def test_refuses_a_check_that_hides_jellyfins_drop_in(self):
        # the very bug: a program in /var judged missing
        bad = GENERATOR.read_bytes().replace(b'/usr/*|/bin/*|/sbin/*|/lib/*|/lib64/*)', b'/*)')
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t, logic=bad))

    def test_refuses_a_check_that_writes_anything_unexpected(self):
        bad = GENERATOR.read_bytes().replace(b'\nexit 0\n', b'\nmkdir -p "$early" && : > "$early/surprise.service"\nexit 0\n')
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t, logic=bad))

    def test_refuses_a_check_that_fails(self):
        bad = GENERATOR.read_bytes().replace(b'\nexit 0\n', b'\nexit 4\n')
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t, logic=bad))

    def test_refuses_a_wrapper_whose_fallback_doesnt_work(self):
        bad = TEMPLATE.read_bytes().replace(b'[ "$got" = "$want" ] || builtin_check', b'[ "$got" = "$want" ] || true')
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t, template=bad))

    def test_refuses_python_or_var_at_boot(self):
        bad = TEMPLATE.read_bytes().replace(b'stage=\n', b'stage=\n/usr/bin/python3 -c 1\n', 1)
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t, template=bad))

    def test_refuses_without_a_builtin_to_fall_back_to(self):
        (self.root / setup.BUILTIN).unlink()
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t))

    def test_refuses_when_someone_elses_generator_is_in_etc(self):
        w = self.root / setup.WRAPPER
        w.parent.mkdir(parents=True)
        w.write_text('#!/bin/sh\n# mine\n')
        with self.assertRaises(setup.Refused):
            setup.check(self.root, payload_dir(self.t))

    def test_not_needed_on_an_image_with_the_fix(self):
        shutil.copy(GENERATOR, self.root / setup.BUILTIN)
        self.assertFalse(setup.check(self.root, payload_dir(self.t))['needed'])

    def test_validate_refuses_a_drop_in_left_out_for_a_program_thats_there(self):
        etc, usr = self.root / setup.ETC_UNITS, self.root / setup.USR_UNITS
        (self.root / 'usr/bin').mkdir(parents=True, exist_ok=True)
        (self.root / 'usr/bin/here').write_text('')
        (etc / 'x.service.d').mkdir()
        (etc / 'x.service.d/a.conf').write_text('[Service]\nExecStart=/usr/bin/here\n')
        tree = {'normal': {}, 'late': {}, 'early': {'x.service.d/a.conf': (
            'file', f'# hearth-etc-guard: {etc}/x.service.d/a.conf is left out this start: /usr/bin/here is not there\n')}}
        with self.assertRaises(setup.Refused):
            setup.validate(tree, etc, usr, str(self.root))

    def test_validate_refuses_a_link_to_somewhere_else(self):
        etc, usr = self.root / setup.ETC_UNITS, self.root / setup.USR_UNITS
        with self.assertRaises(setup.Refused):
            setup.validate({'normal': {}, 'late': {}, 'early': {'display-manager.service': ('link', '/etc/evil.service')}}, etc, usr, str(self.root))


class InstallUndo(unittest.TestCase):
    def setUp(self):
        self.t = Path(tempfile.mkdtemp(prefix='boot-checks-inst-'))
        self.addCleanup(shutil.rmtree, self.t)
        self.root = make_root(self.t / 'root')
        self.payload = payload_dir(self.t)

    def status(self):
        return json.loads((self.root / setup.STATUS).read_text())

    def test_install_writes_two_files_and_undo_takes_them_away(self):
        setup.install(self.root, self.payload)
        w, lg = self.root / setup.WRAPPER, self.root / setup.LOGIC
        self.assertEqual(w.stat().st_mode & 0o777, 0o755)
        self.assertEqual(lg.read_bytes(), GENERATOR.read_bytes())
        self.assertEqual(w.read_bytes(), setup.render(TEMPLATE.read_bytes(), GENERATOR.read_bytes()))
        self.assertEqual(self.status()['state'], 'on')
        self.assertIn('next restart', self.status()['message'])
        self.assertEqual(subprocess.run(['sh', '-n', str(w)]).returncode, 0)
        setup.undo(self.root)
        self.assertFalse(w.exists() or lg.exists())
        self.assertTrue((self.root / setup.BUILTIN).is_file(), "the image's own check is never touched")
        self.assertEqual(self.status()['state'], 'off')

    def test_install_twice_is_the_same(self):
        setup.install(self.root, self.payload)
        setup.install(self.root, self.payload)
        self.assertEqual(self.status()['state'], 'on')

    def test_a_refused_install_writes_nothing_and_takes_an_older_copy_off(self):
        setup.install(self.root, self.payload)
        bad = payload_dir(self.t / 'bad', logic=GENERATOR.read_bytes().replace(b'\nexit 0\n', b'\nexit 4\n'))
        with self.assertRaises(setup.Refused):
            setup.install(self.root, bad)
        self.assertFalse((self.root / setup.WRAPPER).exists())
        self.assertFalse((self.root / setup.LOGIC).exists())
        self.assertEqual(self.status()['state'], 'refused')
        self.assertIn('built-in boot check is used', self.status()['message'])

    def test_undo_never_removes_someone_elses_generator(self):
        w = self.root / setup.WRAPPER
        w.parent.mkdir(parents=True)
        w.write_text('#!/bin/sh\n# mine\n')
        setup.undo(self.root)
        self.assertTrue(w.exists())

    def test_the_installed_copy_runs_at_boot_and_keeps_jellyfins_drop_in(self):
        setup.install(self.root, self.payload)
        o = self.t / 'boot'
        env = {'PATH': '/usr/sbin:/usr/bin:/sbin:/bin', 'HEARTH_BOOT_CHECKS_LOGIC': str(self.root / setup.LOGIC),
               'HEARTH_BOOT_CHECKS_BUILTIN': str(self.root / setup.BUILTIN), 'HEARTH_BOOT_CHECKS_KMSG': '/dev/null',
               'HEARTH_GUARD_KMSG': '/dev/null', 'HEARTH_ETC_UNITS': str(self.root / setup.ETC_UNITS),
               'HEARTH_USR_UNITS': str(self.root / setup.USR_UNITS), 'HEARTH_GUARD_ROOT': str(self.root),
               'HEARTH_X11_DM': str(self.root / setup.X11_DM)}
        for d in ('n', 'e', 'l'):
            (o / d).mkdir(parents=True)
        subprocess.run(['/bin/sh', str(self.root / setup.WRAPPER), str(o / 'n'), str(o / 'e'), str(o / 'l')], env=env, check=True)
        self.assertEqual(setup.tree(o / 'e'), {}, "Jellyfin's drop-in (program in /var) stays the one used")

    def test_package_scripts_never_fail(self):
        text = DEB.read_text()
        for script in ('postinst', 'prerm'):
            body = text.split(f'cat >"$root/DEBIAN/{script}" <<\'SCRIPT\'\n', 1)[1].split('\nSCRIPT\n', 1)[0]
            self.assertIn('|| true', body, script)
            self.assertTrue(body.rstrip().endswith('exit 0'), script)
            self.assertNotIn('set -e', body, f'{script}: a failure would leave dpkg half done (a start without your packages)')
            with tempfile.NamedTemporaryFile('w', suffix='.sh') as f:
                f.write(body.replace('/usr/bin/python3', 'false'))
                f.flush()
                for arg in ('configure', 'remove', 'upgrade'):
                    self.assertEqual(subprocess.run(['sh', f.name, arg]).returncode, 0, (script, arg))

    def test_in_quick_update_main_and_test(self):
        q = (ROOT / '.github/workflows/quick-update.yml').read_text()
        self.assertIn('hearth-boot-checks', q.split('options: [', 2)[1].split(']')[0])
        self.assertIn('elif [ "$APP" = hearth-boot-checks ]', q)
        self.assertIn('options: [main, test]', q)


class AutoRemoval(unittest.TestCase):
    def setUp(self):
        self.t = Path(tempfile.mkdtemp(prefix='boot-checks-retire-'))
        self.addCleanup(shutil.rmtree, self.t)
        self.root = make_root(self.t / 'root')
        self.payload = payload_dir(self.t)

    def test_takes_itself_off_once_the_image_has_the_fix_and_says_so(self):
        setup.install(self.root, self.payload)
        shutil.copy(GENERATOR, self.root / setup.BUILTIN)    # an update brings the fixed image
        r = setup.install(self.root, self.payload)           # hearth-unlock puts the package back: its postinst runs
        self.assertFalse(r['needed'])
        self.assertFalse((self.root / setup.WRAPPER).exists())
        self.assertFalse((self.root / setup.LOGIC).exists())
        st = json.loads((self.root / setup.STATUS).read_text())
        self.assertEqual(st['state'], 'retired')
        self.assertIn('built in', st['message'])

    def test_nothing_to_take_off_says_nothing(self):
        shutil.copy(GENERATOR, self.root / setup.BUILTIN)
        setup.install(self.root, self.payload)
        self.assertFalse((self.root / setup.STATUS).exists())


class FireboxCountsAsUp(unittest.TestCase):
    """The automatic fallback in 1.18.0 doesn't know Firebox (found Dec 23, 2026): a PC that signs straight in to the
    desktop never had its start counted as good, and could go back to the previous version for nothing."""
    OLD_GUARD = "UP_PROCS = ('gamescope', 'labwc', 'cage')\n"

    def setUp(self):
        self.t = Path(tempfile.mkdtemp(prefix='boot-good-'))
        self.addCleanup(shutil.rmtree, self.t)
        self.root = make_root(self.t / 'root')
        self.payload = payload_dir(self.t)
        self.guard = self.root / setup.GUARD
        self.guard.parent.mkdir(parents=True)
        self.guard.write_text(self.OLD_GUARD)

    def there(self):
        return (self.root / setup.GOOD).is_file(), (self.root / setup.GOOD_WANTS).is_symlink()

    def test_put_there_once_and_taken_away(self):
        for _ in range(2):
            setup.install(self.root, self.payload)
            self.assertEqual(self.there(), (True, True))
            self.assertEqual((self.root / setup.GOOD_WANTS).resolve(), (self.root / setup.GOOD).resolve())
        self.assertEqual(self.guard.read_text(), self.OLD_GUARD, "the image's own fallback is never touched")
        setup.undo(self.root)
        self.assertEqual(self.there(), (False, False))

    def test_only_while_the_image_needs_it(self):
        setup.install(self.root, self.payload)
        self.guard.write_text(self.OLD_GUARD.replace("'labwc'", "'labwc', 'firebox'"))     # an update that knows it
        setup.install(self.root, self.payload)
        self.assertEqual(self.there(), (False, False))
        self.assertTrue((self.root / setup.WRAPPER).is_file(), 'the other fix stays')

    def test_an_image_with_the_boot_check_but_not_this(self):
        shutil.copy(GENERATOR, self.root / setup.BUILTIN)
        r = setup.install(self.root, self.payload)
        self.assertTrue(r['needed'])
        self.assertEqual(self.there(), (True, True))
        self.assertFalse((self.root / setup.WRAPPER).exists())
        self.assertEqual(json.loads((self.root / setup.STATUS).read_text())['state'], 'on')

    def test_no_fallback_in_the_image_nothing_added(self):
        self.guard.unlink()
        setup.install(self.root, self.payload)
        self.assertEqual(self.there(), (False, False))

    def test_someone_elses_service_is_left_alone(self):
        g = self.root / setup.GOOD
        g.write_text('# mine\n')
        setup.install(self.root, self.payload)
        setup.undo(self.root)
        self.assertEqual(g.read_text(), '# mine\n')

    def test_the_guard_in_this_repo_knows_firebox(self):
        import re
        g = (ROOT / 'os/system_files/usr/libexec/nimbus/hearth-boot-guard').read_text()
        self.assertIn("'firebox'", re.search(r'UP_PROCS = \(([^)]*)\)', g).group(1))

    def run_service(self, up, others='', guard=None):
        """The service's own line with stand-ins: is the image's "good" step run?"""
        import re
        unit = setup.good_unit(self.payload).decode()
        cmd = re.search(r"^ExecStart=/bin/sh -c '([^']+)'$", unit, re.M).group(1).replace('$$', '$')
        b = self.t / 'bin'
        b.mkdir(exist_ok=True)
        g = self.t / 'guard'
        g.write_text('#!/bin/sh\n%s\necho "$1" >> %s/said\n' % (guard or ': old', self.t))
        (b / 'pgrep').write_text('#!/bin/sh\ncase "$2" in firebox) %s ;; *) %s ;; esac\n' % (up, others or 'exit 1'))
        (b / 'sleep').write_text('#!/bin/sh\necho . >> %s/slept\n' % self.t)
        for f in (g, b / 'pgrep', b / 'sleep'):
            f.chmod(0o755)
        cmd = cmd.replace('/usr/libexec/nimbus/hearth-boot-guard', str(g))
        for f in ('said', 'slept'):
            (self.t / f).unlink(missing_ok=True)
        r = subprocess.run(['/bin/sh', '-c', cmd], env={'PATH': f'{b}:/usr/bin:/bin'}, timeout=60)
        self.assertEqual(r.returncode, 0)
        slept = (self.t / 'slept').read_text().count('.') if (self.t / 'slept').exists() else 0
        return (self.t / 'said').read_text().split() if (self.t / 'said').exists() else [], slept

    def test_good_after_firebox_was_up_45_seconds(self):
        self.assertEqual(self.run_service('exit 0'), (['good'], 9))     # 9 waits of 5 seconds

    def test_never_good_without_firebox(self):
        self.assertEqual(self.run_service('exit 1'), ([], 240))         # 20 minutes, then it stops

    def test_firebox_that_keeps_ending_is_not_up(self):
        flap = 'echo . >> %s/n; [ $(( $(wc -l < %s/n) %% 6 )) -ne 0 ]' % (self.t, self.t)
        self.assertEqual(self.run_service(flap)[0], [])

    def test_the_images_own_check_does_it_when_it_knows_whats_up(self):
        self.assertEqual(self.run_service('exit 0', others='exit 0')[0], [])
        self.assertEqual(self.run_service('exit 0', guard=': knows firebox'), ([], 0))


if __name__ == '__main__':
    if sys.argv[1:] == ['--make-root']:
        print(make_root(tempfile.mkdtemp(prefix='boot-checks-root-')))
        sys.exit(0)
    unittest.main()
