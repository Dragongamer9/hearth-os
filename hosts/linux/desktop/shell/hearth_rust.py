"""hearth_rust: hands a helper over to its Rust twin (hosts/hearth-helpers, docs/RUST-MOVE.md) when that is there and
healthy; otherwise the Python one simply goes on. In a helper, before anything else:

    if __name__ == '__main__':
        try:
            import hearth_rust
            hearth_rust.switch('hearth-posture')
        except ImportError:
            pass

switch() doesn't come back when the Rust one took over (same process, arguments, input and output). It comes back when:
  * there is no `hearth-helpers` beside this file (an older Hearth OS), or it doesn't know this helper;
  * this copy of it doesn't run here, or crashed, hung or was killed as this helper since you signed in (it notes that
    itself and starts the Python one again at once: hosts/hearth-helpers/src/switch.rs);
  * HEARTH_HELPERS=python is set (to compare the two, or to go without). HEARTH_HELPERS_BIN: another copy, for tests.
Never raises. Only what every Python has; nothing heavy is imported (this runs before every helper).
"""
import os
import sys


def notes_dir():
    """Where what's known about a copy is kept: root's own, or this person's until they sign out. None: nowhere."""
    if os.geteuid() == 0:
        return '/run/hearth-helpers-rust'
    d = os.environ.get('XDG_RUNTIME_DIR')
    return os.path.join(d, 'hearth', 'helpers-rust') if d else None


def read(d, name):
    try:
        with open(os.path.join(d, name), encoding='utf-8') as f:
            return f.read()
    except (OSError, ValueError, TypeError):
        return ''


def programs(binary, stamp, d):
    """The helpers this copy can be, asked once for each copy; none when it doesn't run here."""
    known = read(d, 'checked').split('\n')
    if len(known) == 2 and known[0] == stamp:
        return known[1].split()
    import subprocess
    try:
        r = subprocess.run([binary, '--check'], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=3)
        said = r.stdout.decode('utf-8', 'replace').split()
    except (OSError, subprocess.SubprocessError):
        return []          # not noted: it may have been a busy moment
    names = said[2:] if r.returncode == 0 and said[:2] == ['hearth-helpers', 'ok'] else []
    if d:
        try:
            os.makedirs(d, exist_ok=True)
            tmp = os.path.join(d, 'checked.%d' % os.getpid())
            with open(tmp, 'w', encoding='utf-8') as f:
                f.write(stamp + '\n' + ' '.join(names))
            os.replace(tmp, os.path.join(d, 'checked'))
        except OSError:
            pass
    return names


def switch(name):
    try:
        if os.environ.pop('HEARTH_HELPERS_SKIP', None) == name or os.environ.get('HEARTH_HELPERS') == 'python':
            return
        binary = os.environ.get('HEARTH_HELPERS_BIN') or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'hearth-helpers')
        try:
            st = os.stat(binary)
        except OSError:
            return
        if not os.access(binary, os.X_OK):
            return
        stamp = '%d %d' % (st.st_size, st.st_mtime_ns)
        d = notes_dir()
        if (d and read(d, name + '.failed') == stamp) or name not in programs(binary, stamp, d):
            return
        args = sys.argv[1:]
        # Exactly how this Python was started, for the way back.
        orig = getattr(sys, 'orig_argv', None) or [sys.executable, os.path.abspath(sys.argv[0])] + args
        start = [sys.executable or orig[0]] + orig[1:len(orig) - len(args)]
        env = dict(os.environ, HEARTH_PY_FALLBACK='\x1f'.join(start))
        os.execve(binary, [os.path.join(os.path.dirname(os.path.realpath(sys.argv[0])), name)] + args, env)
    except Exception as e:          # whatever it is, the Python one is still here
        try:
            sys.stderr.write('hearth_rust: %s stays in Python: %s\n' % (name, e))
        except Exception:
            pass
