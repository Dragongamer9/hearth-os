"""hearth-files, both ways: every command that is in Rust, on temporary folders only. Then what only the Rust one promises
(a full drive, a kill halfway, another drive) and the old Python tests, run against it."""
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

from pair import BIN, ROOT, SHELL, Pair, tree

HF = os.path.join(SHELL, 'hearth-files')
NOW = ('free', 'total', 'seconds', 'speed')
ODD = 'caf\udce9 \udcff.txt'                  # not UTF-8
NAMES = ['a.txt', '.hidden', 'b.tar.gz', 'Ünï 日本 😀.PNG', 'new\nline', "quote'\"\\.md", ' lead', 'trail ', '-dash', '%41 %.html', 'x' * 200 + '.log', ODD]


def tidy(line):
    """One JSON line with what can't be the same twice taken out: free space, times of right now, a folder's own order."""
    try:
        v = json.loads(line)
    except ValueError:
        return line

    def go(x, k=''):
        if isinstance(x, dict):
            return {a: go(b, a) for a, b in x.items()}
        if isinstance(x, list):
            x = [go(y) for y in x]
            return sorted(x, key=lambda e: json.dumps(e.get('name'))) if k == 'entries' else x
        if k in NOW and x is not None:
            return 0
        if k in ('mtime', 'atime', 'ctime', 'btime', 'srcMtime', 'targetMtime') and isinstance(x, int) and abs(x - time.time()) < 900:
            return 'now'
        if k == 'deleted' and x:
            return 'now'
        return x
    return json.dumps(go(v))


class Files(Pair):
    program = 'hearth-files'
    fuzzy = ((r'DeletionDate=\S+', 'DeletionDate=now'), (r'hh-[a-z0-9_]{8}', 'hh'), (r'\.broken-\d{8}-\d{6}', '.broken'), (r'settings-notified/[0-9a-f]{16}', 'settings-notified/x'), (r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'then'))

    def clean(self, text, home):
        text = super().clean(text, home)
        lines = [l for l in text.split('\n') if not l.startswith('progress: ')]
        return '\n'.join(tidy(l) for l in lines) if any(l.startswith('{') for l in lines) else '\n'.join(lines)

    @staticmethod
    def many(home):
        d = os.path.join(home, 'd')
        os.makedirs(os.path.join(d, 'sub', 'deep'))
        for i, n in enumerate(NAMES):
            with open(os.path.join(d, n), 'wb') as f:
                f.write(b'x' * i)
            os.utime(os.path.join(d, n), (1_600_000_000 + i, 1_600_000_000.25 + i))
        os.chmod(os.path.join(d, 'a.txt'), 0o750)
        os.symlink('a.txt', os.path.join(d, 'link'))
        os.symlink('sub', os.path.join(d, 'dirlink'))
        os.symlink('/nowhere/at all', os.path.join(d, 'broken'))
        with open(os.path.join(d, 'sub', 'deep', 'f'), 'w') as f:
            f.write('deep')
        os.makedirs(os.path.join(home, 'e'))

    def test_list_and_details(self):
        self.same('list', '~/d', setup=self.many, check=lambda r: self.assertEqual(len(self.json(r)['entries']), len(NAMES) + 3))
        self.same('list', '~/d', '--hidden', setup=self.many)
        self.same('list', '~/d/a.txt', setup=self.many, check=lambda r: self.assertEqual(self.json(r)['select'], 'a.txt'))
        self.same('list', '~/not/there')
        self.same('list')
        for n in NAMES + ['link', 'dirlink', 'broken', 'sub', 'gone']:
            self.same('info', '~/d/' + n, setup=self.many)
            self.same('props', '~/d/' + n, setup=self.many)
            self.same('open-plan', '~/d/' + n, setup=self.many)
        self.same('props', '~/d/a.txt', '~/d/sub', '~/d/link', setup=self.many)
        self.same('props', '~/gone', '~/gone2')
        self.same('count', '~/d', '~/d/a.txt', '~/none', setup=self.many)

    def test_pictures_sizes(self):
        png = b'\x89PNG\r\n\x1a\n\0\0\0\rIHDR' + (640).to_bytes(4, 'big') + (480).to_bytes(4, 'big')
        jpg = b'\xff\xd8\xff\xe0\x00\x04ab\xff\xc0\x00\x11\x08\x01\x02\x03\x04'
        webp = b'RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f' + bytes((0x8f, 0xc1, 0x3f, 0x02)) + b'\0' * 9
        for n, b in (('a.png', png), ('a.gif', b'GIF89a\x10\x01\x20\x00'), ('a.jpg', jpg), ('b.jpg', jpg[:9]), ('a.webp', webp), ('b.png', png[:18]), ('a.bmp', b'BM' + b'\0' * 16 + b'\x05\0\0\0\xfb\xff\xff\xff')):
            self.same('props', '~/' + n, files={n: b})

    def test_new_and_rename(self):
        for c in ('mkdir', 'new-file'):
            for p in ('~/d/new', '~/d/a.txt', '~/no/where', '/usr/x', '/var/lib/x', '/etc/x', '~', '~/d/..', '~/d/' + 'y' * 256, 'hearth:c', 'hearth:c/Program Files', '~/dirlink-to/new'):
                self.same(c, p, setup=self.many)
        for a, b in (('a.txt', 'b.txt'), ('a.txt', 'sub'), ('a.txt', 'A.txt'), ('a.txt', 'a.txt'), ('a.txt', ' b '), ('a.txt', ''), ('a.txt', 'x/y'), ('a.txt', '..'), ('gone', 'x'), ('link', 'link2'), ('broken', 'x'), (ODD, 'ok'), ('sub', 'link'), ('a.txt', 'broken')):
            self.same('rename', '~/d/' + a, b, setup=self.many)
        self.same('rename', '/etc/hostname', 'x')

    def test_trash_and_back(self):
        # Without gio here: its own Trash, the way both do it then.
        for n in NAMES + ['link', 'broken', 'sub']:
            self.same('trash', '~/d/' + n, setup=self.many)
        self.same('trash', '~/d/a.txt', '~/d/gone', '~/d/sub', setup=self.many)
        self.same('trash', '~')
        self.same('trash', '/etc/hostname')

        def trashed(home):
            self.many(home)
            t = os.path.join(home, '.local/share/Trash')
            os.makedirs(t + '/files')
            os.makedirs(t + '/info')
            for n, p, when in (('one', '/d/one', '2026-01-01T00:00:00'), ('one.2', '/d/one', '2026-02-01T00:00:00'), ('a.txt', '/d/a.txt', '2026-01-01T00:00:00'), ('far', '/gone folder/x%20y', '2026-01-01T00:00:00')):
                with open('%s/files/%s' % (t, n), 'w') as f:
                    f.write(n)
                with open('%s/info/%s.trashinfo' % (t, n), 'w') as f:
                    f.write('[Trash Info]\nPath=%s%s\nDeletionDate=%s\n' % (home, p, when))
            open(t + '/files/lost', 'w').close()
        T = '~/.local/share/Trash/files'
        for a in (['list', T], ['restore', T + '/one'], ['restore', T + '/a.txt', T + '/far'], ['restore', T + '/lost'], ['restore', '~/d/a.txt'], ['untrash', '~/d/one'], ['untrash', '~/d/a.txt'],
                  ['untrash', '~/nope'], ['empty-trash'], ['delete', T + '/one'], ['trash', T + '/one'], ['info', T + '/one'], ['props', T + '/one']):
            self.same(*a, setup=trashed)

    def test_delete(self):
        for a in (['~/d/link'], ['~/d/dirlink'], ['~/d/broken'], ['~/d/sub', '~/d/gone', '~/d/a.txt'], ['~'], ['/usr/bin/env'], ['~/d']):
            self.same('delete', *a, setup=self.many)

        def read_only(home):
            self.many(home)
            os.chmod(home + '/d/sub/deep', 0o500)
            os.chmod(home + '/d/sub', 0o500)
        self.same('delete', '~/d', setup=read_only, check=lambda r: self.assertNotIn('d', r['files']))

    def test_copy_and_move(self):
        def clash(home):
            self.many(home)
            for p, t in (('e/a.txt', 'old'), ('e/sub/deep/f', 'old deep'), ('e/sub/mine', 'mine'), ('e/link/inside', 'a folder')):
                os.makedirs(os.path.dirname(os.path.join(home, p)), exist_ok=True)
                with open(os.path.join(home, p), 'w') as f:
                    f.write(t)
        everything = ['~/d/' + n for n in NAMES + ['link', 'dirlink', 'broken', 'sub']]
        for how in ('copy', 'move'):
            self.same(how, *everything, '~/e', setup=self.many)
            self.same(how, *everything, '~/e', setup=clash)
            for default in ('rename', 'replace', 'skip'):
                self.same(how, '~/d/a.txt', '~/d/sub', '~/d/link', '~/e', '--default', default, setup=clash)
            self.same(how, '~/d/a.txt', '~/d/sub', '~/e', '--decide', '{"a.txt": "replace", "sub": "skip"}', setup=clash)
            self.same(how, '~/e/link', '~/d', '--default', 'replace', setup=clash)
            for a in (['~/d', '~/d/sub'], ['~/d', '~/d'], ['~/d/a.txt', '~/d'], ['~/gone', '~/e'], ['~/d/a.txt', '~/d/b.tar.gz'], ['~/d/a.txt', '/usr'], ['~/d/a.txt', '~/none'], ['~/d/a.txt', '~/d/dirlink'],
                      ['~/d/a.txt', '~/e', '--decide', '{']):
                self.same(how, *a, setup=self.many)
            self.same('conflicts', *everything, '~/e', setup=clash)
        self.same('move', '/etc/hostname', '~/e', setup=self.many)
        self.same('copy', '/etc/hostname', '~/e', setup=self.many)

    def test_links_modes_templates(self):
        self.same('link', '~/d/a.txt', '~/d/sub', '~/d', setup=self.many)
        self.same('link', '~/d/gone', '~/d', setup=self.many)
        for p, m in (('a.txt', '600'), ('a.txt', '0o4755'), ('a.txt', '99'), ('a.txt', '-1'), ('a.txt', '77777'), ('link', '600'), ('gone', '600'), ('sub', '700')):
            self.same('chmod', '~/d/' + p, m, setup=self.many)
        for p in ('a.txt', 'b.tar.gz', 'sub', 'gone'):
            self.same('make-runnable', '~/d/' + p, setup=self.many)
        t = {'Templates/Doc.txt': 'hi', 'Templates/In/Sheet.csv': '1', 'Templates/.no': '', 'Templates/a.b.odt': 'x'}
        self.same('templates', files=t)
        self.same('templates')
        for a in (['Doc.txt', '~'], ['Doc.txt', '~', 'Doc.txt'], ['none', '~'], ['Doc.txt', '~', 'a/b'], ['Doc.txt', '~/Templates']):
            self.same('from-template', '~/Templates/' + a[0], *a[1:], files=t)
        for pat in ('Holiday #', 'x', '### y', 'a/#', '#'):
            self.same('batch-rename', pat, '~/d/a.txt', '~/d/b.tar.gz', '~/d/sub', setup=self.many)

    def test_settings_and_bookmarks(self):
        f = '.config/nimbus/files.json'
        good = json.dumps({'view': 'list', 'folders': {str(i): i for i in range(405)}, 'n': 1.0})
        for old in (None, good, '{"view": ', '[]', '{"folders": 3, "big": 123456789012345678901234567890, "x": NaN}'):
            for new in ('{"view": "grid"}', '{"folders": {"7": 1, "new": {"a": [1, 2.50]}}}', '{}', '[]', 'x', '{"é": "日本\\ud83d\\ude00"}'):
                self.same('prefs-set', new, files={f: old} if old else None, err=False)
            self.same('prefs', files={f: old} if old else None, err=False)
        self.same('prefs', files={f: '{"cut', f + '.bak': good}, err=False, check=lambda r: self.assertEqual(self.json(r)['view'], 'list'))
        b = {'.config/gtk-3.0/bookmarks': 'file:///tmp My tmp\nfile:///gone%20x\n', 'dir é/x': ''}
        for a in (['bookmarks'], ['bookmark-add', '~/dir é'], ['bookmark-add', '~/dir é', 'Two words'], ['bookmark-add', '/tmp', 'Again'], ['bookmark-add', '~/no'], ['bookmark-remove', '/tmp'], ['bookmark-remove', '/x']):
            self.same(*a, files=b)
            self.same(*a, files={'dir é/x': ''})

    def test_look_inside(self):
        for n, t in (('a', 'héllo'), ('b', b'\xff\xfebad'), ('c', b'a\0b'), ('d', 'x' * 70000), ('e', '')):
            self.same('peek', '~/' + n, files={n: t})
            for algo in ('md5', 'SHA-1', 'sha256', 'sha512', 'crc'):
                self.same('checksum', algo, '~/' + n, files={n: t})
        self.same('checksum', 'md5', '~')
        for n, t in (('s.sh', 'echo'), ('s', '#!/usr/bin/env python3\n'), ('t', '#! /bin/sh -e\n'), ('u', '#!\n'), ('p', b'\x7fELF\2\1\1\0\0'), ('i', b'\x7fELF\2\1\1\0AI\2xx'), ('noext', 'text'), ('raw', b'\0\1'), ('z.zip', b'PK'), ('.conf', 'a=1'),
                     ('q.desktop', '[Desktop Entry]\nName=Q\nExec=q %f\nTerminal=TRUE\n[Other]\nName=No\n'), ('l.desktop', '[Desktop Entry]\nType=Link\nURL=http://x\n')):
            self.same('open-plan', '~/' + n, files={n: t})
            self.same('appimage-info', '~/' + n, files={n: t})

    def test_opening(self):
        # The apps started write down what they were given.
        note = '#!/bin/sh\nfor a in "$0" "$PWD" "$@"; do printf "%s\\n" "$a"; done > "$HOME/ran.tmp"; mv "$HOME/ran.tmp" "$HOME/ran"\n'
        apps = '.local/share/applications/'
        files = {apps + 'one.desktop': '[Desktop Entry]\nName=One\nExec=one --file=%f %c\nMimeType=text/plain;\nIcon=i\n', apps + 'sub/two.desktop': '[Desktop Entry]\nName=two\nExec=one %U\nMimeType=text/*;image/png;\n',
                 apps + 'gone.desktop': '[Desktop Entry]\nName=Gone\nExec=x\nTryExec=no-such\nMimeType=text/plain;\n', apps + 'hid.desktop': '[Desktop Entry]\nName=Hid\nExec=one %f\nNoDisplay=true\nMimeType=text/plain;\n',
                 '.config/mimeapps.list': '[Default Applications]\ntext/plain=gone.desktop;sub-two.desktop;\n\n[Removed Associations]\n', 'a b%u.txt': 'x', 'run.sh': 'echo'}
        tools = {'one': note, 'foot': note, 'hearth-text': note}
        for a in (['apps', '~/a b%u.txt'], ['apps', '~/a b%u.txt', '--all'], ['apps', '~/run.sh'], ['set-default', '~/a b%u.txt', 'one.desktop'], ['set-default', '~/run.sh', 'one.desktop'], ['set-default', '~/run.sh', 'none.desktop'],
                  ['open', '~/a b%u.txt', 'none.desktop'], ['open', '~/none'], ['run', '~/run.sh'], ['run', '~/none'], ['open-choice', '~/a b%u.txt', 'nope'], ['appimage-run', '~/run.sh'], ['appimage-menu-remove', '~/run.sh'], ['props', '~/a b%u.txt']):
            self.same(*a, files=files, tools=tools)

        runnable = lambda home: os.chmod(home + '/run.sh', 0o755)
        for a in (['open', '~/a b%u.txt', 'one.desktop'], ['open', '~/a b%u.txt', 'sub-two.desktop'], ['open-text', '~/a b%u.txt', '--readonly'], ['run', '~/run.sh', '--terminal'], ['terminal', '~'], ['desktop-launch', '~/' + apps + 'one.desktop']):
            got = []
            for rust in (False, True):
                home = tempfile.mkdtemp(prefix='hh-')
                try:
                    os.makedirs(home + '/bin')
                    for n, t in {**files}.items():
                        os.makedirs(os.path.dirname(os.path.join(home, n)), exist_ok=True)
                        with open(os.path.join(home, n), 'w') as f:
                            f.write(t)
                    for n, t in tools.items():
                        with open(home + '/bin/' + n, 'w') as f:
                            f.write(t)
                        os.chmod(home + '/bin/' + n, 0o755)
                    runnable(home)
                    r = go(rust, home, *a)
                    for _ in range(100):
                        if os.path.exists(home + '/ran'):
                            break
                        time.sleep(0.05)
                    with open(home + '/ran') as f:
                        got.append((r.returncode, r.stdout.replace(home, '~'), f.read().replace(home, '~')))
                finally:
                    shutil.rmtree(home, ignore_errors=True)
            self.assertEqual(got[0], got[1], a)
        choice = {'run.sh': 'echo'}
        self.same('open-choice', '~/run.sh', 'run', files=choice, setup=lambda h: os.utime(h + '/run.sh', (5, 5)))

    def test_still_pythons(self):
        """What isn't moved yet is answered by the Python one, through the Rust one, without a word about it."""
        for a in ([], ['nonsense'], ['copy', '~/x'], ['home-nothing'], ['clip-get'], ['bookmarks-x'], ['compare', '~/a', '~/b'], ['tags', '~/a']):
            self.same(*a, files={'a': '1', 'b': '2'}, err=False)


def go(rust, home, *args, **kw):
    env = {'PATH': home + '/bin:/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': kw.pop('run', None) or home + '/run', 'LANG': 'C.UTF-8', 'HEARTH_HELPERS': 'rust' if rust else 'python', 'HEARTH_HELPERS_BIN': BIN, **kw.pop('env', {})}
    os.makedirs(env['XDG_RUNTIME_DIR'], 0o700, exist_ok=True)
    c = [HF] + list(args)
    if kw.pop('popen', False):
        return subprocess.Popen(c, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    return subprocess.run(c, env=env, capture_output=True, text=True, timeout=60)


class OtherDrive(unittest.TestCase):
    """Between two real drives: /tmp and /dev/shm (small, so it can really be filled). Hearth Files may change things on
    /dev/shm because the network folders' place is put there."""

    def setUp(self):
        self.home = tempfile.mkdtemp(prefix='hh-')
        self.run = tempfile.mkdtemp(prefix='hh-', dir='/dev/shm')
        self.there = self.run + '/gvfs/dest'
        os.makedirs(self.there)
        self.assertNotEqual(os.stat(self.home).st_dev, os.stat(self.there).st_dev)

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)
        shutil.rmtree(self.run, ignore_errors=True)

    def big(self, name, mb=24):
        p = os.path.join(self.home, name)
        with open(p, 'wb') as f:
            for i in range(mb):
                f.write(bytes([i]) * (1 << 20))
        return p

    def text(self, p):
        with open(p) as f:
            return f.read()

    def test_a_move_carries_everything(self):
        left = []
        for rust in (False, True):
            d = '%s/src%d' % (self.home, rust)
            Files.many(d)
            os.chmod(d + '/d/sub', 0o500)
            before = {k: v for k, v in tree(d + '/d').items()}
            t = os.path.join(self.there, str(rust))
            os.makedirs(t)
            os.chmod(d + '/d/sub', 0o700)
            r = go(rust, self.home, 'move', d + '/d', t, run=self.run)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertFalse(os.path.lexists(d + '/d'))
            self.assertEqual(tree(t + '/d'), before)
            left.append(tree(t + '/d'))
            st = os.stat(t + '/d/a.txt')
            self.assertEqual((st.st_mode & 0o777, st.st_mtime_ns), (0o750, 1_600_000_000_250_000_000))
        self.assertEqual(*left)

    def test_a_drive_that_fills_up_halfway(self):
        src = self.big('film')
        old = self.there + '/film'
        with open(old, 'w') as f:
            f.write('the old one')
        for how in ('copy', 'move'):
            p = go(True, self.home, how, src, self.there, '--default', 'replace', run=self.run, env={'HEARTH_FILES_SLOW': '0.4'}, popen=True)
            time.sleep(1.0)
            fill = self.run + '/fill'
            try:
                with open(fill, 'wb', buffering=0) as f:
                    while f.write(b'\1' * (1 << 20)):
                        pass
            except OSError:
                pass
            out, _ = p.communicate(timeout=60)
            os.unlink(fill)
            self.assertEqual((p.returncode, out.strip().splitlines()[-1]), (1, 'error: The drive is full'))
            self.assertEqual(self.text(old), 'the old one')
            self.assertEqual(os.listdir(self.there), ['film'])
            self.assertEqual(os.path.getsize(src), 24 << 20)

    def test_stopped_and_killed_halfway(self):
        src = self.big('film')
        for sig, how in ((signal.SIGTERM, 'move'), (signal.SIGKILL, 'move'), (signal.SIGTERM, 'copy')):
            old = self.there + '/film'
            with open(old, 'w') as f:
                f.write('the old one')
            p = go(True, self.home, how, src, self.there, '--default', 'replace', run=self.run, env={'HEARTH_FILES_SLOW': '0.4'}, popen=True)
            time.sleep(1.0)
            p.send_signal(sig)
            out, _ = p.communicate(timeout=60)
            if sig == signal.SIGTERM:
                self.assertEqual(json.loads(out.strip().splitlines()[-1]), {'cancelled': True, 'items': []})
                self.assertEqual(os.listdir(self.there), ['film'])
            self.assertEqual(self.text(old), 'the old one')
            with open(src, 'rb') as f:
                self.assertEqual([f.read(1 << 20)[:1] for _ in range(24)], [bytes([i]) for i in range(24)])
            for n in os.listdir(self.there):
                os.unlink(os.path.join(self.there, n))

    def test_what_was_done_before_a_stop_is_done(self):
        a, b = self.big('a', 4), self.big('b', 24)
        p = go(True, self.home, 'move', a, b, self.there, run=self.run, env={'HEARTH_FILES_SLOW': '0.4'}, popen=True)
        for line in p.stdout:
            if '"item": 2' in line and '"done": 4194304' not in line:
                break
        p.send_signal(signal.SIGTERM)
        out, _ = p.communicate(timeout=60)
        self.assertEqual(json.loads(out.strip().splitlines()[-1]), {'cancelled': True, 'items': [self.there + '/a']})
        self.assertEqual((os.listdir(self.there), os.path.exists(a), os.path.getsize(b)), (['a'], False, 24 << 20))

    def test_a_file_still_being_written_isnt_lost(self):
        src = self.big('download', 8)
        p = go(True, self.home, 'move', src, self.there, run=self.run, env={'HEARTH_FILES_SLOW': '0.5'}, popen=True)
        with open(src, 'r+b') as f:         # shorter than what was read: something is working on it
            time.sleep(0.8)
            f.truncate(5 << 20)
        out, _ = p.communicate(timeout=60)
        self.assertIn('kept', json.loads(out.strip().splitlines()[-1]))
        self.assertTrue(os.path.exists(src))


class OwnPromises(unittest.TestCase):
    """Where the Python one loses something and the Rust one doesn't (docs/RUST-MOVE.md)."""

    def setUp(self):
        self.home = tempfile.mkdtemp(prefix='hh-')

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def test_other_programs_bookmarks_stay(self):
        f = self.home + '/.config/gtk-3.0/bookmarks'
        os.makedirs(os.path.dirname(f))
        with open(f, 'w') as h:
            h.write('sftp://nas/films Films\nfile:///tmp\n')
        self.assertEqual(go(True, self.home, 'bookmark-remove', '/tmp').returncode, 0)
        with open(f) as h:
            self.assertEqual(h.read(), 'sftp://nas/films Films\n')

    def test_lists_that_cant_be_read_arent_replaced(self):
        if os.geteuid() == 0:
            self.fail('run this as an ordinary person: root can read everything')
        os.makedirs(self.home + '/.config/gtk-3.0')
        os.makedirs(self.home + '/.local/share/applications')
        with open(self.home + '/.local/share/applications/x.desktop', 'w') as h:
            h.write('[Desktop Entry]\nName=x\nExec=x\n')
        for n in ('gtk-3.0/bookmarks', 'mimeapps.list'):
            with open(self.home + '/.config/' + n, 'w') as h:
                h.write('mine')
            os.chmod(self.home + '/.config/' + n, 0)
        self.assertEqual(go(True, self.home, 'bookmark-add', '/tmp').returncode, 1)
        self.assertEqual(go(True, self.home, 'set-default', '/tmp', 'x.desktop').returncode, 1)
        for n in ('gtk-3.0/bookmarks', 'mimeapps.list'):
            os.chmod(self.home + '/.config/' + n, 0o600)
            with open(self.home + '/.config/' + n) as h:
                self.assertEqual(h.read(), 'mine')

    def test_two_copies_at_once_never_share_a_name(self):
        os.makedirs(self.home + '/to')
        for i in range(8):
            os.makedirs('%s/from%d' % (self.home, i))
            with open('%s/from%d/same.txt' % (self.home, i), 'w') as h:
                h.write(str(i))
        ps = [go(True, self.home, 'move' if i % 2 else 'copy', '%s/from%d/same.txt' % (self.home, i), self.home + '/to', popen=True) for i in range(8)]
        for p in ps:
            out, err = p.communicate(timeout=60)
            self.assertEqual(p.returncode, 0, out + err)
        got = []
        for n in os.listdir(self.home + '/to'):
            with open(self.home + '/to/' + n) as h:
                got.append(h.read())
        self.assertEqual(sorted(got), [str(i) for i in range(8)])


class Watch(unittest.TestCase):
    def test_both_say_the_same_about_a_folder(self):
        for rust in (False, True):
            home = tempfile.mkdtemp(prefix='hh-')
            try:
                d = home + '/w'
                os.makedirs(d)
                p = go(rust, home, 'watch', d, popen=True)
                time.sleep(1.0)
                said = []
                for do in (lambda: open(d + '/a', 'w').close(), lambda: os.rename(d + '/a', d + '/b'), lambda: shutil.rmtree(d)):
                    do()
                    said.append(p.stdout.readline().strip())
                    time.sleep(1.2)
                self.assertEqual(said, ['changed', 'changed', 'gone'], 'rust' if rust else 'python')
                self.assertEqual(p.wait(10), 0)
                r = go(rust, home, 'watch', '--once', home + '/none')
                self.assertEqual((r.returncode, r.stdout), (0, 'gone\n'))
            finally:
                p.kill()
                p.communicate()
                shutil.rmtree(home, ignore_errors=True)


class OldTests(unittest.TestCase):
    """The Python one's own tests. Where they start hearth-files as a program, it's the Rust one that answers."""

    def test_they_pass(self):
        with tempfile.TemporaryDirectory(prefix='hh-') as run:
            env = dict(os.environ, HEARTH_HELPERS_BIN=BIN, HEARTH_HELPERS='rust', XDG_RUNTIME_DIR=run)
            for t in ('test_hearth_files', 'test_hearth_files_open', 'test_files_live', 'test_hearth_this_pc', 'test_settings_persistence', 'test_settings_history'):
                r = subprocess.run([sys.executable, '-m', 'unittest', t], cwd=os.path.join(ROOT, 'hosts', 'linux', 'test'), env=env, capture_output=True, text=True, timeout=600)
                bad = re.findall(r'(?ms)^(?:ERROR|FAIL): .*?(?=^=====|\Z)', r.stderr)
                with self.subTest(t):
                    self.assertEqual(r.returncode, 0, '\n'.join(b[:700] for b in bad)[-3000:] or r.stderr[-1500:])


if __name__ == '__main__':
    unittest.main()
