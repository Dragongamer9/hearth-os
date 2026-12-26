"""hearth_settings_io both ways, and both at once on the same file."""
import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest

from pair import BIN, SHELL, Pair

IO = os.path.join(SHELL, 'hearth_settings_io.py')
F = 'c/desktop.json'


class Settings(Pair):
    program = 'hearth_settings_io.py'
    fuzzy = ((r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'then'), (r'broken-\d{8}-\d{6}', 'broken'), (r'"at": \d+', '"at": 0'), (r'settings-notified/[0-9a-f]{16}', 'settings-notified/x'), (r'hh-[a-z0-9_]{8}', 'hh'))

    def test_every_command_on_every_kind_of_file(self):
        kinds = {None: None, 'good': '{"z": 1, "a": {"b": [1, 2.0, "é"]}, "n": NaN, "big": 98765432109876543210}', 'cut': '{"z": 1, "a', 'empty': '', 'list': '[1]', 'odd': b'{"a": "\xff"}', 'twice': '{"a": 1, "a": 2}'}
        for kind, text in kinds.items():
            for bak in (None, '{"from": "bak", "z": 5}', '{"bad'):
                files = {k: v for k, v in ((F, text), (F + '.bak', bak)) if v is not None}
                for a in (['get', '~/' + F], ['repair', '~/' + F], ['merge', '~/' + F, '{"z": 2, "new": "日本", "a": null}'], ['merge', '~/' + F, '{}'], ['merge', '~/' + F, '{"z": 2}', '--history']):
                    with self.subTest(kind=kind, bak=bak, a=a[0]):
                        self.same(*a, files=files)

    def test_wrong_use(self):
        for a in (['merge', '~/x', '[]'], ['nope'], [], ['get'], ['conf-set', '~/x', 'A'], ['undo', '7'], ['history'], ['history', '0']):
            self.same(*a, err=False)
        self.same('merge', '~/x', '{bad', err=False, check=lambda r: self.assertEqual((r['exit'], 'x' in r['files']), (1, False)))

    def test_history_and_undo(self):
        h = '.local/state/nimbus/settings-history.json'
        c = lambda to: json.dumps({'next': 4, 'changes': [{'id': 3, 'file': os.path.join('HOME', F), 'key': 'z', 'from': 1, 'to': to, 'who': 'you', 'at': 5}]})

        def there(to):
            def make(home):
                os.makedirs(os.path.join(home, os.path.dirname(h)))
                with open(os.path.join(home, h), 'w') as f:
                    f.write(c(to).replace('HOME', home))
            return make
        for to, want in ((2, 'ok'), (9, 'changed')):
            self.same('undo', '3', files={F: '{"z": 2}'}, setup=there(to), check=lambda r: self.assertEqual(r['out'].strip(), want))
        self.same('history', '5', setup=there(2))

    def test_shell_style_files(self):
        t = '# mine\nexport A=1\n  A="x --mode=game y"\nAB=2\n\nlast'
        for a in (['conf-set', '~/s.conf', 'A', 'new value'], ['conf-set', '~/s.conf', 'NEW', '1'], ['conf-set', '~/s.conf', 'AB', '2'], ['conf-strip', '~/s.conf', 'A', r'( )--mode=\S+']):
            for f in (t, '', None, 'A=1', '\n\n'):
                self.same(*a, files={'s.conf': f} if f is not None else None)
        self.same('write', '~/s.conf', stdin='new\n', files={'s.conf': 'old'})
        self.same('write', '~/s.conf', stdin='', files={'s.conf': 'old'})
        self.same('notice', 'id', 'Something é')

    def test_python_and_rust_writing_at_once_lose_nothing(self):
        with tempfile.TemporaryDirectory(prefix='hh-') as home:
            f = os.path.join(home, 'desktop.json')
            with open(f, 'w') as h:
                h.write('{"keep": "me"}')
            bad = []

            def writer(i):
                env = dict(os.environ, HOME=home, XDG_RUNTIME_DIR=home, HEARTH_HELPERS_BIN=BIN, HEARTH_HELPERS='rust' if i % 2 else 'python')
                for n in range(15):
                    r = subprocess.run([sys.executable, IO, 'merge', f, json.dumps({'w%d' % i: n, 'n%d-%d' % (i, n): 1})], env=env, capture_output=True, text=True)
                    if r.returncode:
                        bad.append(r.stderr)
            ts = [threading.Thread(target=writer, args=(i,)) for i in range(6)]
            [t.start() for t in ts]
            [t.join() for t in ts]
            self.assertEqual(bad, [])
            with open(f) as h:
                v = json.load(h)
            self.assertEqual(v['keep'], 'me')
            self.assertEqual({k: v[k] for k in v if k[0] == 'w'}, {'w%d' % i: 14 for i in range(6)})
            self.assertEqual(sum(1 for k in v if k[0] == 'n'), 90)


class Letters(Pair):
    program = 'hearth_drive_letters.py'
    fuzzy = Settings.fuzzy
    L = '.config/hearth/drive-letters.json'
    letters = json.dumps({'version': 1, 'drives': {'uuid:1': {'letter': 'd', 'name': 'One', 'path': '/mnt/one'}, 'uuid:2': {'letter': 'F', 'path': '/mnt/two'}, 'bad': {'letter': 'Z'}, 'bad2': 3}})

    def test_show_and_names(self):
        for t in (None, self.letters, '{"cut', '[]'):
            self.same('show', files={self.L: t} if t else None)
        self.same('show', files={self.L: '{"cut', self.L + '.bak': self.letters}, check=lambda r: self.assertIn('uuid:1', self.json(r)['letters']))
        for t in ('C:\\', 'c:/Users', 'C:\\Users\\tester\\AppData\\Local\\Temp\\x', 'C:\\Program Files', 'C:\\Program Files\\X', 'C:\\ProgramData\\a\\..\\b', 'C:\\Windows\\bin', 'D:\\x', 'C:x', '', 'C:\\etc\\.\\x', 'C:\\Users\\other\\y'):
            self.same('c-path', t)
            self.same('c-path', t.replace('tester', 'me'), env={'HOME': '~/me'})
        self.same('nope', err=False)

    def test_prefixes(self):
        def prefix(home):
            for where in ('p', '.local/share/Steam/steamapps/compatdata/42/pfx'):
                p = os.path.join(home, where)
                os.makedirs(p + '/dosdevices')
                for n in ('steamuser/Documents', 'steamuser/Desktop', 'me', 'Public'):
                    os.makedirs(p + '/drive_c/users/' + n)
                with open(p + '/drive_c/users/steamuser/Desktop/save', 'w') as f:
                    f.write('mine')
                os.symlink('/elsewhere', p + '/drive_c/users/me/Music')
                os.symlink('../drive_c', p + '/dosdevices/c:')
                os.symlink('/wine', p + '/dosdevices/f:')
                os.symlink('/old', p + '/dosdevices/g:')
                with open(p + '/.hearth-drives.json', 'w') as f:
                    json.dump({'links': {'g:': '/old'}, 'folders': {}}, f)
            for n in ('Documents', 'Desktop', 'Music'):
                os.makedirs(os.path.join(home, n))
        for a in (['map-prefix', '~/p'], ['map-prefix', '~/none'], ['map-steam', '--dry-run'], ['map-steam']):
            self.same(*a, files={self.L: self.letters}, setup=prefix)
        r = self.same('map-prefix', '~/p', files={self.L: self.letters}, setup=prefix)
        self.assertEqual(r['files']['p/drive_c/users/steamuser/Desktop/save'][2], 'mine')
        self.assertEqual(r['files']['p/dosdevices/f:'], ('link', '/wine'))


if __name__ == '__main__':
    unittest.main()
