#!/usr/bin/env python3
"""The one log (../LOGS.md) in a virtual PC started from its drive: faults are caused, and each is looked for in the log, also after the power was cut and
after it was turned off properly. What may never be written isn't there; a program that shouts, a keeper that's killed and a full drive break nothing;
and what it costs.   one_log.py DISK FIRMWARE_SETTINGS [measure: only what a quiet PC writes and uses, for a system without this log too]"""
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS = sys.argv[1:3]
MEASURE = sys.argv[3:] == ['measure']
BASE = '/data/system/log/hearth'
NEVER = ('hunter22', 'secretplace', '482913', 'diary')


def start(n):
    pc = Pc('log-%d' % n, ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=6144, plain=True)
    if not check('start %d: it starts from its drive' % n, pc.listen()) or not check('start %d: the first page is on the screen' % n, pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
        done(pc)
    return pc


def done(pc):
    if pc.p.poll() is None:
        if fails and not MEASURE:
            print(pc.run('tail -n 60 /run/log/syslog.log; ls -la %s /run/hearth/log /run/hearth/log/*; hearth-log show -n 80' % BASE)[0][-12000:], flush=True)
        pc.p.kill()
        pc.p.wait()
    print('the one log: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def number(t):
    m = re.search(r'\d+', t)
    return int(m[0]) if m else 0


def quiet(pc):
    """A minute at the sign-in page: what's written to the drive, the processor's work, the memory in use."""
    time.sleep(45)
    look = "awk '{print $7}' /sys/block/vda/stat; awk '/^cpu /{print $2+$3+$4+$7+$8}' /proc/stat; p=$(pgrep -of 'hearth-log keep|hearth-syslog'); awk '{print $14+$15}' /proc/$p/stat; awk '/^write_bytes/{print $2}' /proc/$p/io"
    a = [number(x) for x in pc.run(look)[0].split('\n')]
    time.sleep(60)
    b = [number(x) for x in pc.run(look)[0].split('\n')]
    rss = number(pc.run("grep VmRSS /proc/$(pgrep -of 'hearth-log keep|hearth-syslog')/status")[0])
    free = number(pc.run("grep MemAvailable /proc/meminfo")[0])
    d = [y - x for x, y in zip(a, b)] + [0] * 4
    say('COST in a quiet minute: %d KB written to the drive, %d ms of processor (all programs); the keeper: %d ms, %d KB written, %d KB of memory; %d MB free; since the start %d KB written' % (d[0] / 2, d[1] * 10, d[2] * 10, d[3] / 1024, rss, free / 1024, a[0] / 2))
    return d


def show(pc, *words):
    return pc.run('hearth-log show %s' % ' '.join(words))[0]


def found(pc, what, *all_of, limit=12):
    """A line with all of these in it."""
    line = ''
    for _ in range(limit):
        line = next((x for x in show(pc, '-n', '3000').split('\n') if all(w in x for w in all_of)), '')
        if line:
            break
        time.sleep(1)
    check(what, bool(line), show(pc, '-n', '6').replace('\n', ' // ')[-500:])
    return line


pc = start(1)
cost = quiet(pc)
if MEASURE:
    done(pc)
check('at rest the log costs next to nothing', cost[3] <= 8192 and cost[2] <= 1, cost)
found(pc, 'which start and PC this is', '| start[', 'a new start:', 'kernel ')
found(pc, 'what hearth-init said before the keeper was there', '| init[1] |', 'Hearth (from scratch) is up')
found(pc, 'what the kernel said', '| kernel |')
found(pc, 'a service that started', '| services[1] |', 'started login')

# ---- faults, each caused and then looked for
pc.run("systemd-run --unit=log-breaks /bin/sh -c 'echo psk=hunter22 broke https://secretplace.example/x; echo /home/chris/Documents/my diary.odt; exit 3'")
found(pc, 'a service that broke, with its code', 'ERROR', 'log-breaks', 'exit status: 3')
found(pc, 'and what it said, cleaned', '| log-breaks |', 'psk=[removed] broke [web address]')
pc.run("sh -c 'kill -SEGV $$'; true")
found(pc, 'a program that crashed, with why', 'CRASH', 'SIGSEGV')
was = pc.run('timedatectl show -p Timezone --value 2>/dev/null || readlink /etc/localtime')[0]
pc.run('timedatectl set-timezone America/Denver')
found(pc, 'a setting changed: which, from what to what, by whom', '| brackhorn-sys[', 'the time zone:', 'to America/Denver', 'asked by timedatectl', '| done |')
pc.run('timedatectl set-timezone Nowhere/Land')
found(pc, 'one that was refused, with why', 'warn', 'to Nowhere/Land', 'not done:')
pc.run('timedatectl set-ntp false; timedatectl set-ntp true')
found(pc, 'what was saved, old and new', 'a setting is saved', 'time.json', 'was {"ntp": false}, now {"ntp": true}')
pc.run("logger -t sign-in 'your code is 482913, password: hunter22'")
found(pc, "what another program told the system's log, cleaned", '| sign-in', '[removed]')
at = time.time()
pc.run("systemd-run --unit=log-shouts /bin/sh -c 'seq 1 200000'")
found(pc, 'a program that shouts is held back, with a count', '| log-shouts |', 'left out')
pc.run("logger -t after-it 'somebody else'")
found(pc, 'and nobody else has to wait for it', '| after-it', 'somebody else')
say('after 200000 lines at once the log is %s' % pc.run('du -sk ' + BASE)[0])

# ---- the keeper killed: said while it's away, and still there (what's handed to it in the very moment it's killed goes with it: LOGS.md)
# Wait for its whole process to go: a dying one has no command line any more (pgrep finds nothing) while its socket still takes lines.
pc.run('p=$(pgrep -of "hearth-log keep"); kill -9 $p; for i in $(seq 200000); do [ -d /proc/$p ] || break; done; hearth-log say while-away error "nobody kept the log" "it waited"')
found(pc, 'a line said while the keeper was gone', 'ERROR | while-away', 'nobody kept the log', limit=20)
t = show(pc, '-n', '3000')
check('and nothing is there twice', t.count('nobody kept the log') == 1 and t.count('| sign-in') == 1, (t.count('nobody kept the log'), t.count('| sign-in')))

# ---- a full drive
pc.run('fallocate -l $(( $(df -B1 --output=avail /data | tail -1) - 4000000 )) /data/full 2>/dev/null || dd if=/dev/zero of=/data/full bs=1M 2>/dev/null; pkill -9 -f "hearth-log keep"; sleep 3')
t = time.time()
pc.run('for i in 1 2 3; do hearth-log say drive-is-full info "line $i"; done')
check('a full drive holds nobody up', time.time() - t < 5, time.time() - t)
check('its newest lines are kept in memory', pc.until('cat /run/hearth/log/held/*.log | grep -q "drive-is-full.*line 3"', 15), pc.run('ls -la /run/hearth/log/held; df /data')[0])
pc.run('rm -f /data/full; sleep 61; hearth-log say drive-is-back info "and again"')
found(pc, 'and go on the drive once there is room', '| drive-is-full', 'line 2')
found(pc, 'which is said too', 'the log is on the drive again')

# ---- Send logs
now = pc.run('date +%H:%M')[0].strip()
r = pc.run('hearth-log report --note "it broke at %s"' % now)[0]
check('the minutes around the time somebody gives come first', r.lstrip().startswith('===== The minutes around the time you gave') and 'log-breaks' in r.split('=====')[2], r[:400])
pc.run('cd /root; HOME=/root USER=root hearth-send-logs --save > /tmp/saved 2>&1', 200)
name = pc.run('tail -1 /tmp/saved')[0].strip()
heads = pc.run('grep -a "^===== " %s | head -40' % name)[0]
check('Send logs has what went wrong first', 0 <= heads.find('What went wrong') < heads.find('About this device'), heads[:500])
check('and this fault in it', pc.run('grep -a "log-breaks stopped" %s | grep -c "exit status: 3"' % name)[0].strip() not in ('', '0'))
for w in NEVER:
    t = pc.run('grep -c %s %s; cat %s/*.log | grep -c %s; zcat %s/*.gz 2>/dev/null | grep -c %s' % (w, name, BASE, w, BASE, w))[0].split()
    check('"%s" is nowhere in it' % w, t and set(t) == {'0'}, t)
check("only the PC's administrators can read it", pc.run('su -s /bin/sh nobody -c "cat %s/*.log" > /dev/null 2>&1' % BASE)[1] != 0)

# ---- the power is cut
pc.run('hearth-log say last-breath error "just before the power went"; sleep 1')
pc.p.kill()
pc.p.wait()
pc = start(2)
found(pc, 'after a power cut: the error of its last second', 'ERROR | last-breath', 'just before the power went')
found(pc, 'and that it ended without turning off', 'last start: it stopped without turning off')
t = pc.run('journalctl -b -1 -p err -o json --no-pager')[0]
check('journalctl has the start before, by how serious', 'just before the power went' in t and '"PRIORITY":"3"' in t.replace(' ', '') and '__REALTIME_TIMESTAMP' in t, t[-400:])
t = pc.run('journalctl --list-boots -o json --no-pager')[0]
check('and every start that is kept', t.count('"index"') == 2 and '"index":-1' in t.replace(' ', ''), t)
t = pc.run('journalctl -b -1 -u log-breaks -o short-iso --no-pager')[0]
check('and a service of it, with times', 'exit status: 3' in t and 'psk=[removed]' in t and t.lstrip()[:2] == '20', t[-400:])
t = pc.run('su -s /bin/sh nobody -c "journalctl -b -n 3; journalctl -b -1; hearth-log report" 2>&1')[0]
check("who isn't an administrator is told so, and gets nothing of it", 'not seeing messages from other users' in t and 'only this PC\'s administrators can read earlier starts' in t and "the system's part is missing" in t and 'log-breaks' not in t, t[-500:])
t = pc.run('logger -t smbd_audit "Films|unlinkat|ok|her diary.txt"; sleep 1; journalctl -q -o cat -t smbd_audit --since "5 min ago"; hearth-log show -n 50 | grep -c diary.txt')[0]
check("what changes on the shares is there for the guard, and not in the log", 'unlinkat' in t and t.strip().endswith('0'), t)
r = pc.run('hearth-log report')[0].split('=====')
check('it is told apart from this start', '(1 start ago)' in r[2], r[2][:300])
# ---- turned off properly
pc.run('sync; (sleep 1; poweroff) &')
try:
    pc.p.wait(120)
except Exception as e:
    check('it turns off', False, e)
pc = start(3)
found(pc, 'what was said while turning off', '| init[1] |', '| turning off |')
done(pc)
