#!/usr/bin/env python3
"""Everything Hearth from scratch fetches has its license named and its source known (os-bases/scratch/sources/sources.py). A part added without
either fails here, before a build does."""
import os
import subprocess
import sys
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

    def test_it_runs_by_itself(self):
        r = subprocess.run([sys.executable, '-B', os.path.join(ROOT, 'os-bases/scratch/sources/sources.py'), 'parts'], capture_output=True, text=True)
        self.assertGreater(len(r.stdout.splitlines()), 300, r.stderr)


if __name__ == '__main__':
    unittest.main()
