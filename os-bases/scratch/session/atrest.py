#!/usr/bin/env python3
"""What a signed-in PC uses when nobody does anything (tests.d/33-session-at-rest.sh): started from its drive, as a real one, an
account made, five minutes on the desktop, then what each program holds in memory and how busy it is.

  atrest.py DISK FIRMWARE_SETTINGS"""
import os
import random
import re
import string
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402
from atrest_look import LOOK  # noqa: E402
from atrest_writes import WRITES  # noqa: E402

DISK, VARS = sys.argv[1:3]
MOST_MB = 1000      # everything together, with the graphics' own
MOST_KB = 100       # a minute, written to the drive while nothing changes
MOST_CPU = 3.0      # % of one processor, everything together
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))

pc = Pc('atrest', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=8192)


seen = ''


def finish():
    if pc.p.poll() is None:
        print(pc.run('tail -n 25 /run/log/login.log; tail -n 30 /home/chris/.local/share/nimbus/session.log; df -m | head -30; ls -laS /run /tmp /dev/shm | head -40')[0][-7000:], flush=True)
        pc.p.kill()
    print('atrest: %s' % ('everything worked: %s' % seen if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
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
up = time.time()
time.sleep(10)
pc.first_question()     # (a person at rest has answered it)
pc.other_questions()
# At rest is after what's done once: Mantel looks at some things three minutes in, and five minutes in, once a day, at new firmware (FirmwareWatch.qml,
# which starts fwupd) and at restore points. That minute used to be the one that was measured, or not, by how long the questions above took.
time.sleep(max(220, up + 400 - time.time()))
pc.run("cat > /tmp/look.py <<'HEARTH-END'\n%s\nHEARTH-END" % LOOK)
t = pc.run('python3 /tmp/look.py', 120)[0]
say('at rest:\n' + t)
# Who woke what: the message bus says which program asked for each service it started (red flag 19: a helper runs when something needs it).
woken = pc.run("grep -h 'Activating service' /home/chris/.local/state/hearth/log/dbus.log /run/log/dbus.log | sed 's/.*Activating service //' | cut -c1-220")[0]
say('started because something asked:\n' + woken)
helpers = pc.run("ps -u chris -o rss=,comm= | grep -E 'gvfsd|at-spi' || echo none")[0]
say('of files on other PCs and the screen reader, now running: ' + helpers.replace('\n', '; '))
seen = ' '.join(l for l in t.split('\n') if re.match('(USED|BUSY) ', l))
num = {w[0]: float(w[1]) for w in (x.split() for x in t.splitlines()) if len(w) == 2 and w[0] in ('USED', 'BUSY')}
check('everything together stays under %d MB' % MOST_MB, 0 < num.get('USED', 0) < MOST_MB, num)
# (The first-run tour is an app of Hearth's: an app asks the portal for the colors, and the portal wakes the file and screen-reader helpers. They
# have to stay asleep only on a desktop where no app was opened.)
tour = re.search(r"portal\.Desktop' requested by [^\n]*hearth-tools", woken) is not None
say('the helpers of files and of the screen reader were woken by the first-run tour: %s' % tour)
not_used = r'steam|gamescope|gamemoded|mangoapp|decky|smbd|nmbd|orca|tailscale|podman|containerd|cupsd|fprintd|openrgb|input-remapper|ratbagd|wayvnc|sunshine|hearth-(lights|mouse|remap|g15|vnc|sunshine|home-server|briefcase|taildrop)'
if not tour:
    not_used += '|gvfsd|at-spi'
runs = [l for l in t.split('\n') if re.match(r'\s*\d+\s+\d+\s+\d+\s+[\d.]+\s+\d+\s', l) and re.search(not_used, l.split(None, 5)[5], re.I)]
check('nothing runs of what this person has never used (Steam, sharing, remote play, lights...)', not runs, runs)
busiest = ' '.join(l for l in t.split('\n') if l.startswith('BUSIEST') or l.startswith('BUSY-BY'))
check('and under %.0f %% of one processor' % MOST_CPU, num.get('BUSY', 100) < MOST_CPU, '%s %s' % (num, busiest))
check('printing sleeps: nothing asked for a printer', pc.run('pgrep -x cupsd')[1] != 0, pc.run('tail -5 /run/log/printing.log; tail -5 /var/log/cups/access_log')[0])
pc.run("cat > /tmp/writes.py <<'HEARTH-END'\n%s\nHEARTH-END" % WRITES)
t = pc.run('python3 /tmp/writes.py', 200)[0]
say('what was written while nobody did anything:\n' + t)
m = re.search(r'DRIVE (\d+) KB', t)
check('at most %d KB a minute reach the drive while nothing changes' % MOST_KB, m and int(m[1]) <= MOST_KB, t[:900])
finish()
