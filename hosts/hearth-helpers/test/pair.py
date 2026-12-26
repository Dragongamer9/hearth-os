"""Runs a helper both ways, the Python one and the Rust one, each in a home of its own with the same files, and
compares everything anyone could notice: what it printed, its exit code, every file it left. See README.md."""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
SHELL = os.path.join(ROOT, 'hosts', 'linux', 'desktop', 'shell')
BIN = os.environ.get('HEARTH_HELPERS_BIN') or os.path.join(ROOT, 'hosts', 'hearth-helpers', 'target', 'release', 'hearth-helpers')
# The same program, built to break where it starts when HEARTH_HELPERS_CRASH says how (CI only).
CRASH_BIN = os.environ.get('HEARTH_HELPERS_CRASH_BIN') or os.path.join(ROOT, 'hosts', 'hearth-helpers', 'target', 'debug', 'hearth-helpers')


def command(program):
    """How it's started: by itself, or with python3 where the file isn't marked as a program (its callers do that)."""
    p = os.path.join(SHELL, program)
    return [p] if os.access(p, os.X_OK) else ['python3', p]


def tree(d):
    """Every file under D: {path: (kind, mode, contents)}."""
    out = {}
    for base, dirs, names in os.walk(d):
        for n in sorted(dirs + names):
            p = os.path.join(base, n)
            k = os.path.relpath(p, d)
            if os.path.islink(p):
                out[k] = ('link', os.readlink(p))
            elif os.path.isfile(p):
                with open(p, 'rb') as f:
                    out[k] = ('file', '' if n.endswith('.lock') else oct(os.stat(p).st_mode & 0o777), f.read().decode('utf-8', 'backslashreplace'))
            elif os.path.isdir(p):
                out[k] = ('dir',)
    return out


class Pair(unittest.TestCase):
    maxDiff = None
    program = ''
    # What can't be the same twice: (pattern, instead), on printed text, file names and contents. ALWAYS: times, the names of
    # what the person was told (made from the test's own folder), and the settings log's own wording.
    fuzzy = ()
    ALWAYS = ((r'\d{8}-\d{6}', 'TIME'), (r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'TIME'), (r'settings-notified/[0-9a-f]{16}', 'settings-notified/ID'),
              (r'restored (\S+) from \S*\.bak', r'restored \1 from .bak'))

    @classmethod
    def setUpClass(cls):
        if not os.access(BIN, os.X_OK):
            raise AssertionError('no Rust build to compare with: ' + BIN)

    def clean(self, text, home):
        text = text.replace(home, '~')
        for a, b in self.fuzzy + self.ALWAYS:
            text = re.sub(a, b, text)
        return text

    def one(self, rust, args, files, env, stdin, tools, setup, timeout):
        home = tempfile.mkdtemp(prefix='hh-')
        done = None
        try:
            run = os.path.join(home, 'run')
            os.makedirs(run, 0o700)
            for path, content in (files or {}).items():
                p = os.path.join(home, path)
                os.makedirs(os.path.dirname(p), exist_ok=True)
                with open(p, 'wb') as f:
                    f.write(content if isinstance(content, bytes) else content.encode())
            bindir = os.path.join(home, 'bin')
            os.makedirs(bindir)
            for name, script in (tools or {}).items():     # stand-ins for the programs it runs
                p = os.path.join(bindir, name)
                with open(p, 'w') as f:
                    f.write(script)
                os.chmod(p, 0o755)
            done = setup(home) if setup else None
            e = {'PATH': bindir + ':/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': run, 'LANG': 'C.UTF-8', 'PYTHONDONTWRITEBYTECODE': '1',
                 'HEARTH_HELPERS': 'rust' if rust else 'python', 'HEARTH_HELPERS_BIN': BIN}
            e.update({k: v.replace('~', home) for k, v in (env or {}).items()})
            r = subprocess.run(command(self.program) + [a.replace('~', home) for a in args], env=e, cwd=home,
                               input=stdin, capture_output=True, text=True, timeout=timeout)
            if done:
                done()
                done = None
            left = tree(home)
            took = os.path.exists(os.path.join(run, 'hearth', 'helpers-rust', 'checked')) or os.geteuid() == 0
            for k in list(left):
                if left[k][0] not in ('file', 'dir', 'link') or k.startswith('run/hearth/helpers-rust') or (k == 'run/hearth' and rust and not (files or {}).get('run/hearth')):
                    del left[k]
            left = {self.clean(k, home): tuple(self.clean(x, home) for x in v) for k, v in left.items()}
            return {'exit': r.returncode, 'out': self.clean(r.stdout, home), 'err': self.clean(r.stderr, home), 'files': left}, took
        finally:
            if done:
                done()
            shutil.rmtree(home, ignore_errors=True)

    def same(self, *args, files=None, env=None, stdin=None, tools=None, setup=None, timeout=60, err=True, check=None):
        """Both ways must give the same. SETUP(home): anything else it needs; what it returns is called at the end. ERR False: what it says on stderr may differ (a Python traceback). CHECK: also
        looks at the answer, so two that are wrong the same way (both 'not found') don't pass."""
        py, _ = self.one(False, args, files, env, stdin, tools, setup, timeout)
        rs, took = self.one(True, args, files, env, stdin, tools, setup, timeout)
        self.assertTrue(took, 'the Rust one never ran')
        self.assertNotIn('takes over', rs['err'], 'the Rust one crashed')
        self.assertNotIn('stays in Python', rs['err'])
        if not err:
            py.pop('err'), rs.pop('err')
        if py['files'].pop('run/hearth', None) or True:
            rs['files'].pop('run/hearth', None)
        self.assertEqual(py, rs, '%s %s' % (self.program, ' '.join(args)))
        if check:
            check(rs)
        return rs

    @staticmethod
    def json(r):
        return json.loads(r['out'].strip().splitlines()[-1])
