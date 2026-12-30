#!/usr/bin/env python3
"""The one log (../LOGS.md) and a person at the PC: an account made on the first page, signed in, notices, settings, the lock, screens, sound, the
network, a controller, a service and Mantel itself breaking, signed out, a wrong password at the sign-in page. Each is done and then looked for in
the log; what they typed and what another app's notification said may not be there.
  one_log_person.py DISK FIRMWARE_SETTINGS [measure: only what a quiet signed-in PC writes and uses, for a system without this too]"""
import os
import random
import re
import string
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS = sys.argv[1:3]
MEASURE = sys.argv[3:] == ['measure']
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))
WRONG = 'xyzzyplugh'
SHELL = '/usr/share/nimbus/desktop/shell'
pc = Pc('log-person', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=8192)


def finish():
    if pc.p.poll() is None:
        if fails:
            print(pc.run('hearth-log show -n 150; echo ----; tail -n 25 /run/user/1000/nimbus-shell.log; echo ----; tail -n 15 /run/log/greeter.log; ls -la /home/*/.local/share/nimbus /home/*/.local/state/hearth/log')[0][-16000:], flush=True)
        pc.p.kill()
    print('the log and a person: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def me(cmd):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/chris WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -x "wayland-[0-9]*" | head -1) PATH=/usr/local/bin:/usr/bin:/bin; '
    return pc.run("timeout -k 3 50 su -s /bin/sh -c '%s' chris" % (e + cmd).replace("'", "'\\''"))


def mantel(*words):
    return me('quickshell ipc -p %s call %s' % (SHELL, ' '.join(words)))


def lines():
    return pc.run('hearth-log show -n 6000', 60)[0].split('\n')


def found(what, *all_of, limit=15, times=1):
    """`times` lines with all of these in them (a tuple: one of them)."""
    n = []
    for _ in range(limit):
        n = [x for x in lines() if all((any(y in x for y in w) if isinstance(w, tuple) else w in x) for w in all_of)]
        if len(n) >= times:
            break
        time.sleep(1)
    check(what, len(n) >= times, ' // '.join(lines()[-7:])[-560:])
    return n[-1] if n else ''


def number(t):
    m = re.search(r'\d+', t)
    return int(m[0]) if m else 0


def quiet(seconds=60):
    look = "awk '{print $7}' /sys/block/vda/stat; awk '/^cpu /{print $2+$3+$4+$7+$8}' /proc/stat; awk '{print $14+$15}' /proc/$(pgrep -o -u chris -x hearth-session)/stat; awk '{print $14+$15}' /proc/$(pgrep -of 'hearth-log keep|hearth-syslog')/stat"
    a = [number(x) for x in pc.run(look)[0].split('\n')]
    time.sleep(seconds)
    b = [number(x) for x in pc.run(look)[0].split('\n')]
    rss = number(pc.run('grep VmRSS /proc/$(pgrep -o -u chris -x hearth-session)/status')[0])
    d = [y - x for x, y in zip(a, b)] + [0] * 4
    say('COST signed in, a quiet minute: %d KB written to the drive, %d ms of processor (all programs); their session: %d ms, %d KB of memory; the keeper: %d ms' % (d[0] / 2, d[1] * 10, d[2] * 10, rss, d[3] * 10))
    return d


if not check('it starts from its drive', pc.listen()) or not check("the first start's page is on the screen", pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 150)):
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
pc.first_question()
pc.other_questions()
if MEASURE:
    time.sleep(max(1, up + 300 - time.time()))      # (what Mantel does once, minutes after it's up, isn't rest)
    quiet()
    finish()

# ---- what the PC is made of
found('the graphics card, with its driver', '| hardware[', 'graphics: 1af4:', 'driver ')
found('the drive and the processor', '| hardware[', 'drive vda')

# ---- the first page, signing in, their services, Mantel
found("the first page's words, word for word", '| greeter', 'the page says: Making your account…')
found('signed in', '| session[', '/1000]', 'signed in: ')
found('their services, by whom', '| services[', '/1000]', 'started ')
found('Mantel is up', '| mantel[', '/1000]', 'Mantel is up')
found('the screen, with its size', '| mantel[', ' screen ', ('1280x', '1920x', '1024x'))
found('where sound goes', '| mantel[', 'sound goes to ')
found('the network', '| mantel[', 'the network: a cable')
found("what the window manager says", ('| firebox[', '| labwc['))

# ---- what a person sees and does
me('notify-send -a Hearth -u critical "A drive is failing" "Copy what you need from it."')
found("a notice of Hearth's, word for word", '| mantel[', 'warn', 'a notification from Hearth: A drive is failing · Copy what you need from it.')
me('notify-send -a Discord "Mom" "meet me at secretplace"')
found("another app's: only whose", '| mantel[', 'a notification from Discord |')
mantel('settings', 'set', 'reduceMotion', 'true')
found('a setting changed: from what to what', '| mantel[', 'a setting is saved: reduceMotion was false, now true')
mantel('settings', 'page', 'about')
found('a page of Settings', '| mantel[', 'Settings opened: about')
pc.run('pkill -u chris -f hearth-settings-app')
mantel('leave', 'powermenu')
time.sleep(1.5)
pc.key('ret')
found('what was picked in the power menu', '| mantel[', 'picked in the power menu: Lock')
found('the lock', '| mantel[', 'the screen is locked')
time.sleep(2)
pc.key('shift')
time.sleep(1)
pc.type(WRONG)
pc.key('ret')
found("a wrong password at the lock, and what the page said", '| mantel[', 'warn', "unlocking | That password isn't right", limit=25)
for _ in WRONG:
    pc.key('backspace', wait=0.05)
pc.type(PASSWORD)
pc.key('ret')
found('and the right one', '| mantel[', 'the screen is unlocked', limit=25)

# ---- devices, screens, sound, network, sleep
pc.run("""cat > /tmp/pad.py <<'HEARTH-END'
import fcntl, os, struct, time
f = os.open('/dev/uinput', os.O_WRONLY)
for q, v in ((0x40045564, 1), (0x40045565, 0x130), (0x40045565, 0x131), (0x40045564, 3), (0x40045567, 0), (0x40045567, 1)):
    fcntl.ioctl(f, q, v)
os.write(f, struct.pack('<80sHHHHi', b"Chris's phone pad", 3, 0x45e, 0x28e, 1, 0) + struct.pack('<64i', *([32767] * 64)) + struct.pack('<64i', *([-32768] * 64)) + b'\\0' * 512)
fcntl.ioctl(f, 0x5501)
time.sleep(4)
fcntl.ioctl(f, 0x5502)
HEARTH-END
modprobe uinput; python3 /tmp/pad.py""", 30)
found('a controller that came, not whose', '| kernel |', "input: [name]'s phone pad as ")
found('and went', '| devices |', "input: [name]'s phone pad is gone")
screen = me('wlr-randr')[0].split(' ')[0]
me('wlr-randr --output %s --scale 1.25' % screen)
found('a screen that changed', '| mantel[', 'screen %s is now' % screen)
me('wlr-randr --output %s --scale 1' % screen)
pc.run('nmcli networking off')
found('the network going', '| mantel[', 'warn', 'the network: no network', limit=20)
pc.run('nmcli networking on')
found('and coming back', '| mantel[', 'the network: a cable', times=2, limit=40)
pc.run('hearth-sleep pre; hearth-sleep post')
found('going to sleep', '| sleep[', 'going to sleep')
found('and waking', '| sleep[', 'woke up')

# ---- things that break
pc.run('pkill -9 -u chris -x pipewire')
found('a service of theirs that was killed, with how', 'ERROR', '| services[', '/1000]', 'pipewire', 'signal: 9')
# (without Hearth's Settings in Rust, Mantel has its own pages: their switches and jobs)
pc.run('mount --bind /dev/null $(command -v hearth-settings-app); pkill -SEGV -u chris -x quickshell')
found('Mantel crashed, and why', 'CRASH', 'quickshell', 'SIGSEGV', limit=30)
found('and is up again', '| mantel[', 'Mantel is up', times=2, limit=60)
time.sleep(12)
mantel('settings', 'page', 'datetime')
found('one of its helpers was asked, and how that ended', '| mantel[', '| hearth-', ('| done |', 'ERROR'), limit=25)
time.sleep(3)
for k in ('tab', 'ret', 'down', 'ret', 'tab', 'ret'):       # (until something was: the next one could be the way into Game Mode)
    pc.key(k, wait=0.8)
    if k == 'ret' and re.search(r'[|] (changed: |pressed)', pc.run('hearth-log show mantel -n 40')[0]):
        break
say(found('what was pressed or changed on it', '| mantel[', ('| changed: ', '| pressed'), limit=20))

# ---- signing out, and a wrong password at the sign-in page
# (From a plain shell, which doesn't know the desktop, and just after a switch: nothing was on the screen yet that could be ended, so signing out was
# forgotten and the desktop came up again, Dec 30.)
# (what was pressed can have been the way into Game Mode, which this PC can't show: the desktop comes back by itself)
time.sleep(5)
check('the desktop is there', pc.until('pgrep -u chris -x "firebox|labwc" && [ -e /run/user/1000/hearth-shell-up ]', 90))
time.sleep(5)
was = (pc.run('pgrep -u chris -x "firebox|labwc"')[0].split() + ['0'])[0]
me('nimbus-mode desktop')
check('switching ends the desktop that was there', pc.until('[ ! -e /proc/%s ]' % was, 20))
me('nimbus-mode logout')
found('signing out, and how long it was', '| session[', 'signing out: the desktop has ended', ' ms', limit=60)
found('signed out', '| session[', '| signed out', limit=40)
check('the sign-in page is back', pc.until('[ $(find /run/user -name hearth-greeter-ready -mmin -1 | wc -l) != 0 ]', 60))
time.sleep(6)
pc.type(WRONG)
pc.key('ret')
found('a wrong password there: what the page said', '| greeter', 'warn', "the page says: That password isn't right. Try again.", limit=30)
for _ in WRONG:
    pc.key('backspace', wait=0.05)
pc.type(PASSWORD)
pc.key('ret')
found('and signed in again', '| session[', 'signed in: ', times=2, limit=60)

# ---- what may not be there
time.sleep(5)
for w, what in ((PASSWORD, 'their password'), (WRONG, 'what they typed instead'), ('secretplace', "the other app's words"), ('Chris', 'their name')):
    n = pc.run("cat /data/system/log/hearth/*.log | grep -c '%s'; zcat /data/system/log/hearth/*.gz 2>/dev/null | grep -c '%s'" % (w, w))[0].split()
    check('%s is nowhere in the log' % what, n and set(n) == {'0'}, '%s %s' % (n, pc.run("cat /data/system/log/hearth/*.log | grep '%s' | head -3" % w)[0] if w == 'Chris' else ''))
t = pc.run("hearth-log show -n 100000 | awk -F' [|] ' '{split($4, a, \"[\"); n[a[1]]++} END {for (p in n) print n[p], p}' | sort -rn | head -12; du -sk /data/system/log/hearth")[0]
t2 = [x for x in lines() if '| session[' in x or 'CRASH' in x or '| changed: ' in x or '| pressed' in x]
say('the session, in the log:\n' + '\n'.join(x[31:220] for x in t2[-45:]))
say('lines by part: ' + ' · '.join(t.split('\n')))
finish()
