#!/usr/bin/env python3
"""How long a helper takes and what it uses, Python and Rust, through the switch as Hearth starts it, and Rust alone.
  measure.py PROGRAM [ARGS…]           a helper that does one thing: the middle of 21 runs, and the most memory
  measure.py --stays PROGRAM [ARGS…]   one that keeps running: memory (PSS, everything it's made of) and processor at rest
Prints ::notice lines (CI's run page)."""
import os
import statistics
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pair import BIN, start


def family(pid):
    out = [pid]
    for t in os.listdir('/proc/%d/task' % pid):
        with open('/proc/%d/task/%s/children' % (pid, t)) as f:
            for c in f.read().split():
                out += family(int(c))
    return out


def pss(pid):
    with open('/proc/%d/smaps_rollup' % pid) as f:
        return next(int(l.split()[1]) for l in f if l.startswith('Pss:'))


def ticks(pid):
    with open('/proc/%d/stat' % pid) as f:
        a = f.read().rsplit(')', 1)[1].split()
    return (int(a[11]) + int(a[12])) / os.sysconf('SC_CLK_TCK')


def main(argv):
    stays = argv[:1] == ['--stays']
    prog, args = argv[stays], argv[stays + 1:]
    home = tempfile.mkdtemp()
    os.makedirs(os.path.join(home, '.config', 'nimbus'))
    with open(os.path.join(home, '.config', 'nimbus', 'server-mode.json'), 'w') as f:
        f.write('{"on": true}')      # its helper that stays only stays while it's on
    base = dict(os.environ, HOME=home, XDG_RUNTIME_DIR=home, HEARTH_HELPERS_BIN=BIN, PYTHONDONTWRITEBYTECODE='1')
    ways = {'Python': (start(prog), dict(base, HEARTH_HELPERS='python')), 'Rust': (start(prog), base),
            'Rust without the switch': ([BIN, prog], base)}
    said = []
    for way, (cmd, env) in ways.items():
        if stays:
            p = subprocess.Popen(cmd + args, env=env, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            time.sleep(3)
            fam = family(p.pid)
            c = sum(map(ticks, fam))
            time.sleep(15)
            said.append('%s: %.1f MB, %.2f %% of one core at rest' % (way, sum(map(pss, fam)) / 1024, (sum(map(ticks, fam)) - c) / 15 * 100))
            p.terminate()
            p.wait()
        else:
            t, m = [], 0
            for _ in range(21):
                a = time.perf_counter()
                p = subprocess.Popen(cmd + args, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                _, _, u = os.wait4(p.pid, 0)
                p.returncode = 0
                t.append((time.perf_counter() - a) * 1000)
                m = max(m, u.ru_maxrss)
            said.append('%s: %.0f ms, %.1f MB' % (way, statistics.median(t), m / 1024))
    print('::notice title=measured %s %s::%s' % (prog, ' '.join(args), ' · '.join(said)))


main(sys.argv[1:])
