"""The Hearth Store's side of Hearth from scratch, where there's no apt and no dpkg (os-bases/scratch/apps/STORE.md): what the
helpers say and do there, and that Hearth OS on Debian keeps doing what it did."""
import hashlib
import importlib.machinery
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

sys.dont_write_bytecode = True
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..'))
SHELL = os.path.join(ROOT, 'hosts/linux/desktop/shell')
SCRATCH = os.path.join(ROOT, 'os-bases/scratch')
sys.path.insert(0, SHELL)


def load(path, name):
    s = importlib.util.spec_from_loader(name, importlib.machinery.SourceFileLoader(name, os.path.join(ROOT, path)))
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m


def deb(path, package='thing', body=b'hello'):
    """A small .deb made here: an ar archive of two tars."""
    def tar(files):
        b = io.BytesIO()
        with tarfile.open(fileobj=b, mode='w:xz') as t:
            for n, data in files:
                i = tarfile.TarInfo(n)
                i.size, i.mode = len(data), 0o755
                t.addfile(i, io.BytesIO(data))
        return b.getvalue()
    parts = [('debian-binary', b'2.0\n'), ('control.tar.xz', tar([('./control', ('Package: %s\nVersion: 1\nArchitecture: amd64\nDescription: x\n' % package).encode())])),
             ('data.tar.xz', tar([('./opt/thing/thing', body)]))]
    with open(path, 'wb') as f:
        f.write(b'!<arch>\n')
        for n, d in parts:
            f.write(('%-16s%-12d%-6d%-6d%-8s%-10d`\n' % (n, 0, 0, 0, '100644', len(d))).encode() + d + (b'\n' if len(d) % 2 else b''))


class Debs(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.d)

    def ask(self, name, package, scratch=True):
        m = load('hosts/linux/desktop/shell/hearth-debbox', 'debbox')
        f = os.path.join(self.d, name)
        if name.endswith('.deb'):
            deb(f, package)
        else:
            open(f, 'wb').write(b'\xed\xab\xee\xdb rpm')
        have = {'hearth-update': '/bin/hearth-update'} if scratch else {}
        with mock.patch.object(m.shutil, 'which', lambda n: have.get(n)), mock.patch.object(m, 'UNLOCK', '/nowhere'), mock.patch.object(m, 'STATE_DIR', self.d), \
                mock.patch.object(m, 'RECORDS', os.path.join(self.d, 'r.json')):
            return m.inspect(f)

    def test_a_deb_or_rpm_says_so_before_anything_and_what_to_use(self):
        for name, package, words in (('x.deb', 'google-chrome-stable', 'Flatpak has it'), ('x.deb', 'tailscale', "It's in the Hearth Store"), ('x.deb', 'nvidia-driver', 'Drivers come with'),
                                     ('x.deb', 'nobody-knows', 'maker\'s page'), ('steam-1.0.rpm', '', 'Steam'), ('thing.rpm', '', 'for Fedora')):
            with self.assertRaises(Exception) as e:
                self.ask(name, package)
            self.assertEqual(type(e.exception).__name__, 'Fail')
            self.assertIn(words, str(e.exception), package or name)
            self.assertNotIn('error', str(e.exception).lower())

    def test_debian_still_reads_it(self):
        i = self.ask('x.deb', 'google-chrome-stable', scratch=False)
        self.assertEqual((i['package'], i['native']), ('google-chrome-stable', False))

    @unittest.skipUnless(shutil.which('bsdtar'), 'bsdtar')
    def test_a_makers_deb_is_unpacked_without_dpkg(self):
        import hearth_deb
        f, to = os.path.join(self.d, 'a.deb'), os.path.join(self.d, 'to')
        deb(f)
        only = lambda n: None if n == 'dpkg-deb' else shutil.which(n)
        self.assertTrue(hearth_deb.can(only))
        subprocess.run(hearth_deb.unpack_cmd(f, to, only), check=True)
        self.assertEqual(open(os.path.join(to, 'opt/thing/thing'), 'rb').read(), b'hello')
        self.assertEqual(sorted(os.listdir(self.d)), ['a.deb', 'to'], 'nothing is left beside it')
        open(f, 'wb').write(b'!<arch>\n')
        self.assertNotEqual(subprocess.run(hearth_deb.unpack_cmd(f, to, only), capture_output=True).returncode, 0)

    def test_debian_uses_dpkg_as_before(self):
        import hearth_deb
        self.assertEqual(hearth_deb.unpack_cmd('a', 'b', lambda n: '/usr/bin/' + n), ['dpkg-deb', '-x', 'a', 'b'])


class Drivers(unittest.TestCase):
    def test_none_to_get_and_why(self):
        m = load('hosts/linux/desktop/shell/hearth_store_extras.py', 'extras')
        with mock.patch.object(m.shutil, 'which', lambda n: '/bin/x' if n == 'hearth-update' else None):
            d = m.drivers()
        self.assertEqual((d['drivers'], d['canInstall'], d['missing']), ([], False, 0))
        self.assertIn('in it already', d['cantWhy'])
        with mock.patch.object(m.shutil, 'which', lambda n: '/bin/x' if n in ('hearth-update', 'dpkg-query') else None):
            self.assertFalse(m.from_scratch(), 'anything with dpkg is Debian')


class NearlyFull(unittest.TestCase):
    def test_the_drive_that_fills_up_is_the_one_with_your_files(self):
        """There /var is in the read-only system, which is always full: the desktop warned at every sign-in, over whatever you did."""
        m = load('os/system_files/usr/libexec/nimbus/hearth-diskguard', 'guard')
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(d + '/usr/bin')
            self.assertEqual(m.where(d), '/var', 'Debian, as always')
            open(d + '/usr/bin/hearth-update', 'w').close()
            self.assertEqual(m.where(d), '/var/lib')
            open(d + '/usr/bin/bootc', 'w').close()
            self.assertEqual(m.where(d), '/var')


class SystemParts(unittest.TestCase):
    """hearth-admin: the Store's request goes to hearth-extra for what's in its list, and to hearth-system-part for everything else."""

    def ask(self, *argv, scratch=True):
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        for n in ('extra', 'part'):
            with open(os.path.join(d, n), 'w') as f:
                f.write('#!/bin/sh\necho "%s $@"\n[ "$2" = broken ] && { echo "error: no room"; exit 1; }\nexit 0\n' % n)
            os.chmod(os.path.join(d, n), 0o755)
        json.dump({'extras': [{'part': {'id': 'tailscale'}}, {'part': {'id': 'broken'}}]}, open(os.path.join(d, 'l.json'), 'w'))
        code = ('import importlib.machinery, importlib.util, sys; sys.dont_write_bytecode = True; l = importlib.machinery.SourceFileLoader("a", %r); '
                's = importlib.util.spec_from_loader("a", l); m = importlib.util.module_from_spec(s); l.exec_module(m); m.EXTRA, m.EXTRAS, m.SYSTEM_PART = %r, %r, %r; '
                'm.from_scratch = lambda: %r; m.system_part(*%r)') % (os.path.join(ROOT, 'os/system_files/usr/libexec/nimbus/hearth-admin'), d + '/extra', d + '/l.json', d + '/part', scratch, argv)
        return subprocess.run([sys.executable, '-c', code], capture_output=True, text=True, stdin=subprocess.DEVNULL)

    def test_who_is_asked(self):
        for argv, scratch, said in ((('install', 'tailscale'), True, 'extra install tailscale'), (('erase', 'tailscale'), True, 'extra remove tailscale --data'), (('back', 'tailscale'), True, 'extra back tailscale'),
                                    (('install', 'hearth-storage-helper'), True, 'part install hearth-storage-helper'), (('install', 'tailscale'), False, 'part install tailscale')):
            r = self.ask(*argv, scratch=scratch)
            self.assertEqual((r.returncode, r.stdout.strip()), (0, said), r.stderr)

    def test_what_went_wrong_is_said(self):
        r = self.ask('install', 'broken')
        self.assertNotEqual(r.returncode, 0)
        self.assertIn('error: no room', r.stdout)


class Lists(unittest.TestCase):
    """The files the Store reads there."""

    def setUp(self):
        self.x = json.load(open(os.path.join(SCRATCH, 'apps/extras.json'), encoding='utf-8'))['extras']
        self.also = json.load(open(os.path.join(SCRATCH, 'apps/also-for.json'), encoding='utf-8'))

    def test_every_program_says_all_of_it(self):
        for e in self.x:
            p, put = e['part'], e['put']
            self.assertTrue(p['url'].startswith('https://') and len(p['sha256']) == 64 and p['size'] > 0 and p['system'] is True and p['os'] == 'scratch', e['id'])
            self.assertTrue(e['name'] and e['about'] and e['card'] and put['commands'], e['id'])
            self.assertTrue(e.get('settings') or e.get('open'), e['id'] + ": its button would do nothing")
            self.assertNotIn('postinst', json.dumps(put))
        self.assertEqual(len({e['id'] for e in self.x}), len(self.x))

    def test_their_settings_pages_exist(self):
        pages = open(os.path.join(ROOT, 'hosts/hearth-ui/apps/settings/src/pages_list.rs'), encoding='utf-8').read()
        for e in self.x:
            if e.get('settings'):
                self.assertIn('id: "%s"' % e['settings'], pages, e['id'])

    def test_what_cant_work_says_why_in_a_sentence(self):
        for i, why in list(self.also['notHere'].items()) + [(k, v[1]) for k, v in self.also['notYet'].items()]:
            self.assertTrue(len(why) > 30 and why.endswith('.'), i)
        self.assertFalse(set(self.also['notHere']) & {e['id'] for e in self.x})

    def test_copies_must_keep_what_makes_them_work_here(self):
        """The marks looked for in a copy (mustHave) are really in this source."""
        where = {'hearth-home-server-helper': 'os/system_files/usr/libexec/nimbus', 'mantel': 'hosts/linux/desktop/shell', 'hearth-store-app': 'hosts/hearth-ui/apps/store/src', 'hearth-settings-app': 'hosts/hearth-ui/apps/settings/src', 'hearth-files-app': 'hosts/hearth-ui/apps/files/src'}
        for i, (f, text) in self.also['mustHave'].items():
            d = os.path.join(ROOT, where[i])
            files = [os.path.join(d, os.path.basename(f))] if i in ('mantel', 'hearth-home-server-helper') else [os.path.join(b, n) for b, _, ns in os.walk(d) for n in ns if n.endswith('.rs')]
            self.assertTrue(any(text in open(x, encoding='utf-8').read() for x in files), i)

    def test_the_system_part_helper_takes_debians_there_and_only_there(self):
        m = load('os/system_files/usr/libexec/hearth/hearth-system-part', 'part')
        self.assertFalse(m.fits('1.18', 'scratch'))
        with mock.patch.dict(os.environ, {'HEARTH_ALSO_FOR': os.path.join(SCRATCH, 'apps/also-for.json')}):
            self.assertTrue(m.fits('1.18', 'scratch') and m.fits('scratch', 'scratch') and not m.fits('2.0', 'scratch'))


    def test_a_helper_marked_for_it_fits_there_and_debian_doesnt_care(self):
        m = load('os/system_files/usr/libexec/hearth/hearth-system-part', 'part')
        self.assertEqual(m.runs_here({'os': '1.19', 'runsOn': {'scratch': 1}}), '')
        with mock.patch.dict(os.environ, {'HEARTH_ALSO_FOR': os.path.join(SCRATCH, 'apps/also-for.json')}):
            self.assertEqual(m.runs_here({'os': '1.19', 'runsOn': {'scratch': 1}}), 'scratch')
            for no in ({}, {'runsOn': {'scratch': 99}}, {'runsOn': {'scratch': 'x'}}, {'runsOn': {'other': 1}}, {'runsOn': 1}):
                self.assertEqual(m.runs_here(no), '', no)


    def test_a_helper_never_takes_this_system_a_step_back(self):
        """Dec 26, 2026: the Store would have put Debian's Home server helper over the one that knows this system."""
        m = load('os/system_files/usr/libexec/hearth/hearth-system-part', 'part')
        with tempfile.TemporaryDirectory() as t:
            f = os.path.join(t, 'hearth-home-server-helper')
            open(f, 'w').write('old')
            self.assertEqual(m.lacks('hearth-home-server-helper', '9.9.9', t), '')      # Debian
            with mock.patch.dict(os.environ, {'HEARTH_ALSO_FOR': os.path.join(SCRATCH, 'apps/also-for.json')}):
                self.assertIn("doesn't know", m.lacks('hearth-home-server-helper', '9.9.9', t))
                self.assertIn('newer', m.lacks('hearth-home-server-helper', '1.18.1', t))
                open(f, 'w').write('serve-always')
                self.assertEqual(m.lacks('hearth-home-server-helper', '9.9.9', t), '')
                self.assertEqual(m.lacks('hearth-storage-helper', '9.9.9', t), '')


class RunsOn(unittest.TestCase):
    """tools/store-runs-on.py: which updates are marked for Hearth from scratch."""

    def setUp(self):
        self.m = load('tools/store-runs-on.py', 'runs_on')
        self.system, self.also = self.m.rules()
        self.t = tempfile.TemporaryDirectory()
        self.addCleanup(self.t.cleanup)

    def copy(self, code='int main(void){return 0;}', name='app', *flags):
        """A program made here and packed as a part."""
        d = os.path.join(self.t.name, 'copy')
        shutil.rmtree(d, ignore_errors=True)
        os.mkdir(d)
        subprocess.run(['gcc', '-x', 'c', '-', '-o', os.path.join(d, name), *flags], input=code.encode(), check=True)
        f = os.path.join(self.t.name, 'f.tar.gz')
        with tarfile.open(f, 'w:gz') as t:
            t.add(d, '.')
        return d, f

    def test_its_numbers_agree(self):
        self.assertEqual(self.also['runs'], {'scratch': self.system['base']})
        self.assertIn('libc.so.6', self.system['libs'])

    def test_what_stands_in_the_way(self):
        d, _ = self.copy()
        self.assertEqual(self.m.look(d, 'x', {**self.system, 'libs': ['libc.so.6']}, self.also), [])
        self.assertIn('asks for libc.so.6', self.m.look(d, 'x', {**self.system, 'libs': []}, self.also)[0])
        self.assertIn('GLIBC', self.m.look(d, 'x', {**self.system, 'glibc': '2.1'}, self.also)[0])
        self.assertIn("isn't for", self.m.look(d, 'hearth-session', self.system, self.also)[0])
        self.assertIn("doesn't know", self.m.look(d, 'mantel', self.system, self.also)[0])

    def test_only_whats_new_and_right_is_marked(self):
        _, f = self.copy()
        sha = hashlib.sha256(open(f, 'rb').read()).hexdigest()
        part = lambda i, **k: {'id': i, 'name': i, 'part': {'id': i, 'version': '1', 'os': '1.18', 'path': 'app', 'url': 'https://x/f', 'sha256': sha, **k}}
        before = {'apps': [part('old')]}
        lst = {'serial': 1, 'apps': [part('old'), part('new'), part('hearth-session', runsOn={'scratch': 1}), part('other', sha256='0' * 64), {'id': 'theater', 'name': 'x', 'part': part('hearth-theater')['part']}]}
        said = self.m.mark(lst, before, {**self.system, 'libs': ['libc.so.6']}, self.also, lambda _u, to: shutil.copy(f, to))
        self.assertEqual([a['part'].get('runsOn') for a in lst['apps']], [None, {'scratch': self.system['base']}, None, None, None])
        self.assertEqual(len(said), 4)
        check = load('tools/store-check.py', 'store_check')
        self.assertEqual(check.problems(lst), [])
        lst['apps'][1]['part']['runsOn'] = {'scratch': '1'}
        self.assertEqual(len(check.problems(lst)), 1)

    def test_a_system_may_bring_the_start_for_hearth_os(self):
        """1.0.4 has it, and the list's check refused it (Jan 2, 2027)."""
        check = load('tools/store-check.py', 'store_check')
        f = {'size': 5, 'sha256': 'a' * 64, 'pieces': [{'url': 'https://x/f', 'size': 5, 'sha256': 'a' * 64}]}
        one = lambda *names: {'systems': [{'version': '1.0.4', 'os': 'scratch', 'files': {n: f for n in names}}]}
        self.assertEqual(check.system_updates(one('system.sqfs', 'linux.efi', 'start.efi')), [])
        self.assertEqual(len(check.system_updates(one('system.sqfs', 'start.efi'))), 1)
        self.assertEqual(len(check.system_updates(one('system.sqfs', 'linux.efi', 'else.efi'))), 1)

    def test_every_send_marks_before_the_list_is_checked(self):
        w = open(os.path.join(ROOT, '.github/workflows/quick-update.yml'), encoding='utf-8').read()
        self.assertEqual(w.count('tools/store-runs-on.py" mark catalog.json'), w.count('tools/store-check.py" catalog.json'))


class BuiltIn(unittest.TestCase):
    def test_only_what_this_tree_has_all_of(self):
        m = load('tools/store-built-in.py', 'built_in')
        lst = {'apps': [{'part': {'id': i, 'version': v}} for i, v in (('a', '1.18.10'), ('b', '1.18.3'), ('c', '1.18.2'), ('d', '1.18.9'), ('e', '1.0'))] + [{'id': 'none'}]}
        source = {'a': 'here', 'b': 'elsewhere', 'c': 'here', 'd': ''}
        built = {'a': '1.18.9', 'b': '1.18.2', 'c': '1.18.2', 'd': '1.18.1'}
        self.assertEqual(m.newest(lst, built, lambda c: c == 'here', lambda i, v: source[i]), {'a': '1.18.10'})


class HomeServer(unittest.TestCase):
    """Home server's root helper on Hearth from scratch, where / is a file on the drive and not the drive."""
    def drives(self, scratch):
        real = os.path.isdir
        with mock.patch.object(os.path, 'isdir', lambda p: scratch if p == '/data/system' else real(p)):
            m = load('os/system_files/usr/libexec/nimbus/hearth-home-server-helper', 'hhs')
        at = {'/data': '/dev/nvme0n1p4', '/home': '/dev/nvme0n1p4', '/': 'overlay', '/var/home': '/dev/sda3' if not scratch else ''}
        with mock.patch.object(m, 'mount_source', lambda t: at.get(t, '')), mock.patch.object(m, 'disks_of', lambda dev: {'nvme0n1'} if 'nvme' in dev else {'sda'} if 'sda' in dev else set()):
            return m.system_disks()

    def test_the_pcs_own_drive_is_never_formatted(self):
        self.assertEqual(self.drives(True), {'nvme0n1'})

    def test_servers_without_anybody_signed_in(self):
        m = load('os/system_files/usr/libexec/nimbus/hearth-home-server-helper', 'hhs')
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        ran, linger = [], [0]

        def run(cmd, stdin=None, timeout=60):
            ran.append(' '.join(cmd))
            return (linger[0], 'no') if cmd[0] == 'loginctl' else (0, '')
        with mock.patch.object(m, 'caller', lambda: ('chris', '/home/chris')), mock.patch.object(m, 'run', run), mock.patch.object(m, 'SERVE_LIST', d + '/list'), mock.patch.object(m, 'SERVE_UNIT', d + '/unit'):
            self.assertEqual((m.serve_always(), ran), ({'ok': True, 'can': False, 'on': False}, []))
            with self.assertRaisesRegex(m.Fail, 'a minute after you sign in'):       # Debian: nothing is changed
                m.serve_always(True)
            self.assertEqual(ran, [])
            open(d + '/unit', 'w').close()
            linger[0] = 1
            with self.assertRaises(m.Fail):
                m.serve_always(True)
            self.assertFalse(os.path.exists(d + '/list'))
            linger[0] = 0
            open(d + '/list', 'w').write('mum\n')
            m.serve_always(True)
            self.assertEqual(open(d + '/list').read(), 'mum\nchris\n')
            self.assertEqual(ran[-2:], ['loginctl enable-linger chris', 'systemctl start home-servers'])
            self.assertTrue(m.serve_always()['on'])
            m.serve_always(False)
            self.assertEqual(open(d + '/list').read(), 'mum\n')
            open(d + '/list', 'w').write('chris\n')
            m.serve_always(False)
            self.assertFalse(os.path.exists(d + '/list'))
            self.assertEqual(ran[-1], 'systemctl stop home-servers')

    def test_debian_looks_where_it_did(self):
        self.assertEqual(self.drives(False), {'sda'})


if __name__ == '__main__':
    unittest.main()
