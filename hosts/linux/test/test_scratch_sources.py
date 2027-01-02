#!/usr/bin/env python3
"""Everything Hearth from scratch fetches has its license named and its source known (os-bases/scratch/sources/sources.py). A part added without
either fails here, before a build does."""
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(ROOT, 'os-bases/scratch/sources'))
import sources  # noqa: E402


class Sources(unittest.TestCase):
    def test_every_part_is_known(self):
        self.assertEqual(sources.wrong(), [])

    def test_a_part_nobody_listed_is_noticed(self):
        was, sources.licenses = sources.licenses, lambda: sources.Licenses({'zlib': ('Zlib', '')})
        try:
            bad = sources.wrong()
        finally:
            sources.licenses = was
        self.assertTrue(any(b.startswith('openssl:') for b in bad))
        self.assertFalse(any(b.startswith(('zlib-32:', 'zlib:', 'font-Inter:')) for b in bad))

    def test_the_same_source_packed_another_way_is_taken_and_nothing_else(self):
        import bz2
        import gzip
        import hashlib
        import tempfile
        tar, sha = b'the source' * 500, 'f' * 64
        was = sources.rows
        sources.rows = lambda *p: [[sha, hashlib.sha256(tar).hexdigest(), 'x-1']] if p == ('sources/inside.list',) else was(*p)
        try:
            with tempfile.TemporaryDirectory() as d:
                def same(data, want=sha):
                    f = os.path.join(d, 'x-1.tar.gz')
                    open(f, 'wb').write(data)
                    return sources.same_source(f, want)
                self.assertTrue(same(gzip.compress(tar, 1)) and same(bz2.compress(tar)))
                self.assertFalse(same(gzip.compress(tar + b'!')), 'something else in it')
                self.assertFalse(same(bz2.compress(tar)[:-9]), 'cut off')
                self.assertFalse(same(b'<html>busy</html>') or same(tar) or same(b''))
                self.assertFalse(same(gzip.compress(tar), 'e' * 64), 'a part that is not on the list')
        finally:
            sources.rows = was
        for w in sources.rows('sources/inside.list'):
            self.assertTrue(len(w) == 3 and len(w[0]) == len(w[1]) == 64, w)

    def test_an_archive_packed_wrong_is_made_from_the_tag_and_only_when_its_the_recorded_one(self):
        """GitLab sent libvdpau and grim with something else in them than what was recorded (Jan 1, 2027)."""
        with tempfile.TemporaryDirectory() as d:
            git = ['git', '-C', d + '/r', '-c', 'user.name=Sam', '-c', 'user.email=sam@example.invalid']
            os.mkdir(d + '/r')
            open(d + '/r/a.c', 'w').write('int a;')
            for c in (['init', '-q'], ['add', '-A'], ['commit', '-qm', 'one'], ['tag', '-am', 'one', '1.5'], ['archive', '--format=tar', '--prefix=x-1.5/', '-o', d + '/was.tar', '1.5']):
                subprocess.run(git + c, check=True)
            f, url, was, ins = d + '/x-1.5.tar.bz2', 'https://gitlab.example.invalid/g/x/-/archive/1.5/x-1.5.tar.bz2', sources.rows, sources.sha256(d + '/was.tar')
            open(f, 'wb').write(b'another packing')
            self.addCleanup(setattr, sources, 'rows', was)
            self.addCleanup(sources.FROM.clear)
            sources.FROM['https://gitlab.example.invalid/g/x'] = d + '/r'
            sources.rows = lambda *p: [['a' * 64, ins, 'x-1.5']] if p == ('sources/inside.list',) else was(*p)
            self.assertFalse(sources.from_tag(url, f, 'b' * 64), 'nothing was recorded for that one')
            self.assertTrue(sources.from_tag(url, f, 'a' * 64))
            self.assertEqual(sources.tar_inside(f), ins)
            sources.rows = lambda *p: [['a' * 64, 'c' * 64, 'x-1.5']] if p == ('sources/inside.list',) else was(*p)
            open(f, 'wb').write(b'another packing')
            self.assertFalse(sources.from_tag(url, f, 'a' * 64), 'a tag that was moved to other source')
            self.assertEqual(open(f, 'rb').read(), b'another packing')

    def test_the_words_of_a_license_are_found_in_an_archive(self):
        import io
        import tarfile
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            f = os.path.join(d, 'a.tar.gz')
            with tarfile.open(f, 'w:gz') as t:
                for n, b in (('a-1/COPYING', b'top'), ('a-1/src/license.c', b'code'), ('a-1/vendor/x/LICENSE', b'inner'), ('a-1/LICENSES/MIT.txt', b'mit'), ('a-1/main.c', b'said here')):
                    i = tarfile.TarInfo(n)
                    i.size = len(b)
                    t.addfile(i, io.BytesIO(b))
            self.assertEqual(sorted(n for n, _ in sources.texts(f)), ['COPYING', 'MIT.txt'])
            self.assertEqual(len(sources.texts(f, ['**'])), 3)
            self.assertIn(('main.c.txt', b'said here'), sources.texts(f, ['main.c']))
            self.assertRaises(OSError, sources.texts, f, ['gone.txt'])

    def test_the_mark_changes_with_a_part(self):
        now = sources.stamp()
        was, sources.parts = sources.parts, lambda: [sources.Part('x', '1', 'https://example.com/x.tar.gz', 'first')]
        try:
            self.assertNotEqual(sources.stamp(), now)
        finally:
            sources.parts = was

    def test_a_bundle_that_lacks_something_is_noticed(self):
        import io
        import tarfile
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(d + '/crates')

            def put(f, b):
                with open(os.path.join(d, f), 'wb') as s:
                    s.write(b)
            put('0a-x-1.tar.gz', b'x')
            put('crates/c-1.crate', b'c')
            with tarfile.open(d + '/hearth-os-0123abcde.tar.gz', 'w:gz') as t:
                i = tarfile.TarInfo('hearth-os-0123abcde/build.sh')
                t.addfile(i, io.BytesIO(b''))
            put('SOURCES.txt', ('x\t1\thttps://x\t%s\t1\tMIT\tMIT\ncrate:c\t1\thttps://c\t\t\tMIT\t\n' % sources.sha256(d + '/0a-x-1.tar.gz')).encode())

            def sums():
                with open(d + '/SHA256SUMS', 'w') as s:
                    s.writelines('%s  %s\n' % (sources.sha256(os.path.join(d, f)), f) for f in sources.inside(d))
            sums()
            self.assertEqual(sources.check(d, ['build.sh']), [])
            self.assertEqual(sources.check(d, ['build.sh', 'recipes/patches/a.sh']), ["Hearth's own source lacks recipes/patches/a.sh"])
            put('0a-x-1.tar.gz', b'y')
            self.assertEqual(sources.check(d, []), ["0a-x-1.tar.gz isn't what the list says"])
            sums()
            os.remove(d + '/crates/c-1.crate')
            self.assertEqual(len(sources.check(d, [])), 2)   # the crate, and x, whose file is another now

    def test_it_runs_by_itself(self):
        r = subprocess.run([sys.executable, '-B', os.path.join(ROOT, 'os-bases/scratch/sources/sources.py'), 'parts'], capture_output=True, text=True)
        self.assertGreater(len(r.stdout.splitlines()), 300, r.stderr)

    def test_our_own_desktops_parts_have_their_licenses(self):
        """Brackhorn Desktop came in without its crates being listed (Dec 30, 2026)."""
        text = (pathlib.Path(__file__).resolve().parents[3] / 'os-bases/scratch/sources/crates.list').read_text()
        for line in ('brackhorn-desktop-crates source brackhorn-desktop', 'hearth-quiet      here hosts/hearth-quiet'):
            self.assertIn(line, text.splitlines())

    def test_how_the_groundwork_is_built_is_written_down_too(self):
        """A change to how a source is fetched built all of the groundwork anew, and an update was hours late (Jan 1, 2027)."""
        import re
        at = pathlib.Path(__file__).resolve().parents[3] / 'os-bases/scratch'

        def builds(f):
            t = re.sub(r'(?ms)^fetch\(\) \{.*?^\}\n', '', (at / f).read_text())
            return [x for x in t.splitlines() if x.strip() and not x.lstrip().startswith('#') and not x.lstrip().startswith('stamp=')]
        self.assertEqual(builds('cbase.sh'), builds('recipes/built-by.sh'), 'built differently: copy cbase.sh to recipes/built-by.sh (everything is built anew then)')


if __name__ == '__main__':
    unittest.main()
