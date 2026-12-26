#!/usr/bin/env python3
"""What a signed-in PC uses when nobody does anything (tests.d/33-session-at-rest.sh): started from its drive, as a real one, an
account made, five minutes on the desktop, then what each program holds in memory and how busy it is.

  atrest.py DISK FIRMWARE_SETTINGS"""
import os
import random
import string
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS = sys.argv[1:3]
MOST_MB = 1000      # everything together, with the graphics' own
MOST_CPU = 3.0      # % of one processor, everything together
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))
LOOK = r'''
import os, time
def procs():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            s = open(f'/proc/{p}/stat').read(); f = s[s.rindex(')') + 2:].split()
            cmd = open(f'/proc/{p}/cmdline').read().replace('\0', ' ').strip()
            if cmd: r[int(p)] = (cmd, (int(f[11]) + int(f[12])) / os.sysconf('SC_CLK_TCK'), s)
        except OSError: pass
    return r
a = procs(); t = time.time(); ca = open('/proc/stat').readline().split()[1:9]
time.sleep(60)
b = procs(); d = time.time() - t; cb = open('/proc/stat').readline().split()[1:9]
rows = []
for p, (cmd, cpu, s) in b.items():
    try: m = {l.split(':')[0]: int(l.split()[1]) for l in open(f'/proc/{p}/smaps_rollup') if ':' in l and 'kB' in l}
    except OSError: continue
    own = m.get('Private_Clean', 0) + m.get('Private_Dirty', 0)
    rows.append((m.get('Pss', 0) // 1024, own // 1024, m.get('Pss_Anon', 0) // 1024, 100 * (cpu - a[p][1]) / d if p in a else 0.0, p, cmd))
rows.sort(reverse=True)
print('  MB   own  anon   CPU%   pid  program')
for r in rows[:45]: print('%4d  %4d  %4d  %5.1f  %4d  %s' % (r[0], r[1], r[2], r[3], r[4], r[5][:130]))
print('all programs: %d MB in %d of them' % (sum(r[0] for r in rows), len(rows)))
new = [c[0][:80] for p, c in b.items() if p not in a]
print('started in that minute and still there: %s' % new)
m = {l.split(':')[0]: int(l.split()[1]) // 1024 for l in open('/proc/meminfo')}
print('meminfo ' + ' '.join('%s=%d' % (k, m[k]) for k in ('MemTotal', 'MemFree', 'MemAvailable', 'Cached', 'Shmem', 'AnonPages', 'Slab', 'SUnreclaim', 'PageTables', 'KernelStack')))
print('USED %d' % (m['MemTotal'] - m['MemAvailable']))
busy = [int(y) - int(x) for x, y in zip(ca, cb)]
print('BUSY %.1f' % (100 * (sum(busy) - busy[3] - busy[4]) / os.sysconf('SC_CLK_TCK') / d))
'''

pc = Pc('atrest', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=8192)


def finish():
    if pc.p.poll() is None:
        print(pc.run('tail -n 25 /run/log/login.log; tail -n 30 /home/chris/.local/share/nimbus/session.log; df -m | head -30; ls -laS /run /tmp /dev/shm | head -40')[0][-7000:], flush=True)
        pc.p.kill()
    print('atrest: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if not check('it starts from its drive', pc.listen()):
    pc.p.kill()
    print(open('console-atrest.log', errors='replace').read()[-5000:])
    finish()
if not check('the first start\'s page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
    finish()
time.sleep(4)
pc.type('Chris Test')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
pc.key('ret')
if not check('signed in, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
    finish()
time.sleep(80)
pc.key('esc')           # Mantel's question about the browser
time.sleep(220)         # what Mantel looks at three minutes in has been looked at
pc.run("cat > /tmp/look.py <<'HEARTH-END'\n%s\nHEARTH-END" % LOOK)
t = pc.run('python3 /tmp/look.py', 120)[0]
say('at rest:\n' + t)
# Who woke what: the message bus says which program asked for each service it started (red flag 19: a helper runs when something needs it).
woken = pc.run("grep -h 'Activating service' /home/chris/.local/state/hearth/log/dbus.log /run/log/dbus.log | sed 's/.*Activating service //' | cut -c1-220")[0]
say('started because something asked:\n' + woken)
helpers = pc.run("ps -u chris -o rss=,comm= | grep -E 'gvfsd|at-spi' || echo none")[0]
say('of files on other PCs and the screen reader, now running: ' + helpers.replace('\n', '; '))
num = {w[0]: float(w[1]) for w in (x.split() for x in t.splitlines()) if len(w) == 2 and w[0] in ('USED', 'BUSY')}
check('everything together stays under %d MB' % MOST_MB, 0 < num.get('USED', 0) < MOST_MB, num)
check('and under %.0f %% of one processor' % MOST_CPU, num.get('BUSY', 100) < MOST_CPU, num)
check('printing sleeps: nothing asked for a printer', pc.run('pgrep -x cupsd')[1] != 0, pc.run('tail -5 /run/log/printing.log; tail -5 /var/log/cups/access_log')[0])
finish()
