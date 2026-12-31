#!/usr/bin/env python3
"""A signed-in PC for hours, in one: asleep and awake, the charger in and out, sticks, keyboards and sound cards plugged in and out, the screen
unplugged, Bluetooth going and coming, signing out and in, Game Mode asked for and back; then too little memory and a full disk
(tests.d/67-soak.sh). After every round the desktop has to answer at once, nothing may have crashed, and memory and open files may not
keep growing.   soak.py DISK FIRMWARE_SETTINGS ROUNDS"""
import os
import random
import re
import string
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, ROUNDS = sys.argv[1], sys.argv[2], int(sys.argv[3])
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))
ME = 'chris'
SLOW = 1.5      # seconds the desktop may take to answer while something is plugged in or out
GROWS = 4.0     # MB a round everything together may grow, once it has settled
WATCHED = ('quickshell', 'firebox', 'init', 'hearth-sys', 'hearth-devices', 'hearth-drives', 'udevd', 'NetworkManager', 'bluetoothd', 'pipewire', 'wireplumber', 'upowerd', 'elogind')

pc = Pc('soak', ['-global', 'ICH9-LPC.disable_s3=0', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS,
                 '-device', 'qemu-xhci,id=xhci', '-audiodev', 'none,id=usbsnd'], [DISK], memory=6144)


def finish():
    if pc.p.poll() is None:
        print(pc.run('tail -n 25 /run/log/login.log; tail -n 40 /home/%s/.local/share/nimbus/session.log; dmesg | tail -60' % ME)[0][-9000:], flush=True)
        pc.p.kill()
    print('soak: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def as_me(cmd):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/%s; for v in PATH WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_DATA_DIRS LANG; do x=$(tr "\\0" "\\n" < /proc/$(pgrep -u %s -x quickshell | head -1)/environ | grep "^$v="); [ -z "$x" ] || export "$x"; done; ' % (ME, ME)
    return "timeout -k 3 40 su -s /bin/sh -c '%s' %s" % ((e + cmd).replace("'", "'\\''"), ME)


PING = r'''
import os, subprocess, sys, time
# How long Mantel takes to answer, again and again: the longest and how many didn't come.
end, worst, none, n = time.time() + float(sys.argv[1]), 0, 0, 0
while time.time() < end:
    t = time.time()
    try: ok = subprocess.run(['quickshell', 'ipc', '-p', '/usr/share/nimbus/desktop/shell', 'call', 'lock', 'state'], capture_output=True, timeout=15).returncode == 0
    except subprocess.TimeoutExpired: ok = False
    worst, none, n = max(worst, time.time() - t), none + (not ok), n + 1
    time.sleep(0.15)
print('ANSWERS %d worst %.2f missed %d' % (n, worst, none))
'''


def answers(what, seconds, during=None):
    """Mantel is asked all the while `during` happens."""
    # (the answer from the time before is gone first: read as this one's, it was empty by the time it was looked at)
    pc.run('rm -f /tmp/ping.out')
    pc.run(as_me('python3 /tmp/ping.py %g' % seconds) + ' > /tmp/ping.out 2>&1 &')
    if during:
        during()
    pc.until('grep -q ANSWERS /tmp/ping.out', seconds + 40, 0.5)
    t = pc.run('cat /tmp/ping.out')[0]
    m = re.search(r'ANSWERS (\d+) worst ([\d.]+) missed (\d+)', t)
    check('%s: the desktop answers all the while' % what, m and int(m[1]) > 2 and float(m[2]) < SLOW and m[3] == '0', t[-300:])
    return float(m[2]) if m else 99


def up(limit=150):
    return pc.until('[ -e /run/user/1000/hearth-shell-up ]', limit)


def sizes():
    t = pc.run('for n in %s; do for p in $(pgrep -x $n); do echo "$n $p $(sed -n "s/^Pss: *\\([0-9]*\\).*/\\1/p" /proc/$p/smaps_rollup) $(ls /proc/$p/fd | wc -l)"; done; done; sync; echo 3 > /proc/sys/vm/drop_caches; sleep 1; grep -E "^(MemTotal|MemAvailable|SUnreclaim)" /proc/meminfo' % ' '.join(WATCHED), 60)[0]
    v = {}
    for l in t.split('\n'):
        w = l.split()
        if len(w) == 4 and w[2].isdigit():
            a = v.setdefault(w[0], [0, 0])
            a[0] += int(w[2]) / 1024
            a[1] += int(w[3])
    m = {k: int(x) / 1024 for k, x in re.findall(r'(\w+): +(\d+) kB', t)}
    v['all'] = [m.get('MemTotal', 0) - m.get('MemAvailable', 0), 0]
    v['kernel'] = [m.get('SUnreclaim', 0), 0]
    return v


def seen(what):
    """Something is really on the screen; when not, what the window manager and the kernel say about it."""
    if check('%s: the desktop can be seen' % what, pc.picture('soak-look') > 8):
        return True
    out = pc.run(as_me('wlr-randr') + "; for f in /sys/class/drm/card*-*; do echo \"$f $(cat $f/status) $(cat $f/enabled) $(cat $f/dpms)\"; done; mount -t debugfs none /sys/kernel/debug 2>/dev/null; grep -hE 'crtc|enable|active|fb=|connector' /sys/kernel/debug/dri/*/state | head -30; tail -15 /home/%s/.local/share/nimbus/firebox.log" % ME)[0]
    say('SCREEN ' + ' | '.join(out.split('\n'))[:1800])
    pc.run(as_me('grim -t ppm /tmp/g.ppm'))
    say('SCREEN what the window manager itself has: %s' % pc.run('ls -l /tmp/g.ppm; rm -f /tmp/g.ppm')[0])
    return False


def slope(y):
    """How much a round, by the line that fits best."""
    n = len(y)
    mx, my = (n - 1) / 2, sum(y) / n
    return sum((i - mx) * (b - my) for i, b in enumerate(y)) / max(sum((i - mx) ** 2 for i in range(n)), 1)


if not check('it starts from its drive', pc.listen()):
    print(open('console-soak.log', errors='replace').read()[-5000:])
    finish()
if not check('the first page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
    finish()
time.sleep(4)
pc.type('Chris Test')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
pc.key('ret')
if not check('signed in, and the desktop is up', up()):
    finish()
time.sleep(12)
pc.first_question()
time.sleep(60)
pc.key('esc')
pc.run('mkdir -p /run/udev/rules.d; echo \'ACTION=="change", SUBSYSTEM=="drm", ENV{SYNTH_ARG_HOTPLUG}=="1", ENV{HOTPLUG}="1"\' > /run/udev/rules.d/01-test.rules; udevadm control --reload')
seen('before the first round')
pc.run("cat > /tmp/ping.py <<'E'\n%s\nE\nchmod 644 /tmp/ping.py; /sbin/modprobe hci_vhci; /sbin/modprobe test_power" % PING)
power = pc.run('ls /sys/module/test_power/parameters')[1] == 0
check('there is a charger and a battery to try with', power, pc.run('ls /sys/class/power_supply; dmesg | tail -3')[0])
screen = pc.run('ls -d /sys/class/drm/card*-* | head -1')[0]
subprocess.run('truncate -s 64M soak-stick.img && mkfs.vfat -n SOAK soak-stick.img >/dev/null', shell=True, check=True)
boot = pc.run('cat /proc/sys/kernel/random/boot_id')[0]
kept, worst = [], 0

for n in range(1, ROUNDS + 1):
    say('---- round %d of %d' % (n, ROUNDS))
    # ---- asleep and awake
    pc.run('(sleep 1; loginctl suspend) &')
    end, slept = time.time() + 60, False
    while time.time() < end and not slept:
        slept = 'suspended' in pc.monitor('info status', 0.4)
        time.sleep(0.4)
    check('round %d: it sleeps' % n, slept)
    time.sleep(2)
    pc.monitor('system_wakeup' if n % 2 else 'sendkey ret')
    t0 = time.time()
    # (what's typed on the shell's line while it wakes is lost: it's asked anew every few seconds)
    if not check('round %d: it wakes up' % n, pc.listen()):
        break
    say('  awake again after %.1f s' % (time.time() - t0))
    if pc.run(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state | grep -q "\\"locked\\":true"'))[1] == 0:
        pc.type(PASSWORD)
        pc.key('ret')
        time.sleep(2)

    # ---- the charger, six times, and the battery nearly empty in between
    def plug():
        for on in ('off', 'on') * 3:
            pc.run('echo %s > /sys/module/test_power/parameters/ac_online; echo %s > /sys/module/test_power/parameters/usb_online; echo %d > /sys/module/test_power/parameters/battery_capacity; echo %s > /sys/module/test_power/parameters/battery_status' % (on, on, 80 if on == 'on' else random.choice((79, 15, 4)), 'charging' if on == 'on' else 'discharging'))
            time.sleep(0.7)
    if power:
        worst = max(worst, answers('round %d, the charger in and out' % n, 6, plug))

    # ---- things on USB
    def sticks():
        for k in range(3):
            pc.monitor('drive_add 0 file=soak-stick.img,format=raw,if=none,id=sd%d_%d' % (n, k), 0.2)
            pc.monitor('device_add usb-storage,bus=xhci.0,drive=sd%d_%d,id=st%d_%d,removable=on' % (n, k, n, k), 0.2)
            pc.monitor('device_add usb-kbd,bus=xhci.0,id=kb%d_%d' % (n, k), 0.2)
            pc.monitor('device_add usb-audio,bus=xhci.0,audiodev=usbsnd,id=au%d_%d' % (n, k), 0.2)
            time.sleep(2.5)
            for w in ('st', 'kb', 'au'):
                pc.monitor('device_del %s%d_%d' % (w, n, k), 0.2)
            time.sleep(1)
    worst = max(worst, answers('round %d, USB' % n, 14, sticks))
    check('round %d: nothing is left of the sticks' % n, pc.until('! grep -q SOAK /run/hearth/drives.json && ! grep -q /run/media/ /proc/self/mountinfo', 15), pc.run('cat /run/hearth/drives.json; grep media /proc/self/mountinfo')[0])

    # ---- Bluetooth, off and on, and the whole adapter gone and back
    def bluetooth():
        pc.run('/usr/lib/hearth-test/btvirt -l1 >/tmp/bt.log 2>&1 & echo $! > /tmp/bt.pid; sleep 2')
        for w in ('off', 'on', 'off', 'on'):
            pc.run('timeout 8 bluetoothctl power %s' % w)
        pc.run('kill $(cat /tmp/bt.pid)')
    worst = max(worst, answers('round %d, Bluetooth' % n, 8, bluetooth))
    check('round %d: Bluetooth still answers' % n, pc.run('pgrep -x bluetoothd')[1] == 0)

    # ---- the screen unplugged for a moment
    # (and everyone who listens is told, as a real card does it: writing its state alone tells nobody)
    told = 'echo "change 5b0a8c1e-7d2f-4c55-9a51-3f1f0b7c2d10 HOTPLUG=1" > %s/uevent' % screen.rsplit('/', 1)[0].replace('/drm', '/drm/' + os.path.basename(screen).split('-')[0])
    pc.run('echo off > %s/status; %s; sleep 2; echo on > %s/status; %s; sleep 1; echo detect > %s/status; %s' % (screen, told, screen, told, screen, told))
    time.sleep(4)
    worst = max(worst, answers('round %d, after the screen went and came' % n, 2))

    # ---- signing out and in; Game Mode asked for (there's no Steam: the desktop has to come back)
    if n % 4 == 2:
        pc.run(as_me('nimbus-mode logout'))
        check('round %d: signed out' % n, pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60))
        left = pc.run('ps -u %s -o comm= | sort | uniq -c | tr "\\n" " "' % ME)[0]
        check('round %d: nothing of theirs is left' % n, left == '', left)
        time.sleep(4)
        pc.type(PASSWORD)
        pc.key('ret')
        if not check('round %d: signed in again' % n, up()):
            break
        time.sleep(15)
        # Looked at here and not right after sleeping: this virtual card is emptied by sleeping and shows nothing until the desktop
        # starts anew, whatever the window manager; the picture after sleeping is 68-screen-back's, on a card that keeps it.
        seen('round %d, signed in again' % n)
    if n % 4 == 0:
        before = pc.run('stat -c %Y.%i /run/user/1000/hearth-shell-up')[0]
        pc.run(as_me('nimbus-mode steam'))
        check('round %d: Game Mode and back' % n, pc.until('n=$(stat -c %%Y.%%i /run/user/1000/hearth-shell-up 2>/dev/null); [ -n "$n" ] && [ "$n" != "%s" ]' % before, 150))
        time.sleep(15)
    time.sleep(6)
    kept.append(sizes())
    say('  in MB (and open files): ' + ' · '.join('%s %.0f%s' % (k, v[0], ' (%d)' % v[1] if v[1] else '') for k, v in sorted(kept[-1].items(), key=lambda x: -x[1][0])))

say('the longest the desktop took to answer: %.2f s' % worst)
t = pc.run('cat /proc/sys/kernel/random/boot_id; dmesg | grep -iE "BUG:|Oops|Call Trace|hung task|blocked for more|soft lockup|segfault|Out of memory" | head -20')[0]
check('it never started again, and the kernel had nothing to say', t.strip() == boot, t[-1500:])
t = pc.run('cat /home/%s/.local/state/hearth/crashes/* /var/lib/hearth/crashes/* 2>/dev/null | head; grep -hE "didn.t stop in time|started again|failed" /run/log/hearth-init.log | tail -8' % ME)[0]
say('services said: ' + (t or 'nothing'))

# ---- does it keep growing? (after the first rounds, when everything has been used once)
late = kept[max(2, len(kept) // 4):]
if check('enough rounds to tell whether it grows', len(late) >= 4, len(kept)):
    g = slope([k['all'][0] for k in late])
    say('everything together: %+.1f MB a round' % g)
    check('memory doesn\'t keep growing', g < GROWS, [round(k['all'][0]) for k in late])
    # (signing out ends most of these and starts them anew: only what goes on for all the rounds is held against its own past)
    check('hearth-init itself is among what was looked at', all('init' in k for k in late))
    for name in ('init', 'hearth-sys', 'hearth-devices', 'hearth-drives', 'udevd', 'NetworkManager', 'bluetoothd', 'upowerd', 'elogind'):
        rows = [k[name] for k in late if name in k]
        if len(rows) >= 4:
            m, f = slope([r[0] for r in rows]), slope([r[1] for r in rows])
            check('%s: neither memory nor open files keep growing' % name, m < 0.5 and f < 0.4, '%+.2f MB and %+.1f files a round: %s' % (m, f, rows))

# ---- nothing to do: nothing done
time.sleep(60)
t = pc.run('head -1 /proc/stat; sleep 30; head -1 /proc/stat', 60)[0]
a, b = [[int(x) for x in l.split()[1:9]] for l in t.split('\n') if l.startswith('cpu ')][:2]
d = [y - x for x, y in zip(a, b)]
busy = 400 * (1 - (d[3] + d[4]) / max(sum(d), 1))
check('at rest after all that: under 4 %% of one processor (%.1f)' % busy, busy < 4, pc.run('top -b -n 1 | head -15')[0])

# ---- too little memory: a program that takes all of it is ended, and the desktop isn't
shell = pc.run('pgrep -u %s -x quickshell; pgrep -x firebox' % ME)[0]
pc.run('cat > /tmp/hog.py <<E\nx = []\nwhile True:\n    x.append(__import__("os").urandom(1 << 22))\nE')
pc.run('su -s /bin/sh -c "python3 /tmp/hog.py; echo ended > /tmp/hog.out" %s >/dev/null 2>&1 &' % ME)
check('a program that takes all the memory is ended', pc.until('[ -e /tmp/hog.out ]', 300), pc.run('free -m')[0])
check('and the desktop goes on', pc.run('pgrep -u %s -x quickshell; pgrep -x firebox' % ME)[0] == shell, pc.run('dmesg | grep -i "killed process" | tail')[0])
answers('after that', 3)

# ---- a full disk: said, nothing lost, signing out and in still works
pc.run('fallocate -l $(($(df --output=avail -B1 /data | tail -1) - 3000000)) /data/fill 2>/dev/null; dd if=/dev/zero of=/data/fill2 bs=64k 2>/dev/null; sync; df /data | tail -1')
FILES = "import glob, json, sys\nfor f in sorted(glob.glob('/home/%s/.local/share/nimbus/*.json') + glob.glob('/home/%s/.config/nimbus/*.json') + glob.glob('/home/%s/.config/hearth/*.json')):\n  try: json.load(open(f)); print('whole', f)\n  except ValueError as e: print('BROKEN', f, e)" % (ME, ME, ME)
old = pc.run("python3 - <<'E'\n%s\nE" % FILES)[0]
pc.run(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call launcher pinned'))
answers('with the disk full', 3)
pc.run(as_me('nimbus-mode logout'))
pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)
time.sleep(4)
pc.type(PASSWORD)
pc.key('ret')
check('with the disk full, signing out and in works', up())
t = pc.run("rm -f /data/fill /data/fill2; sync; python3 - <<'E'\n%s\nE" % FILES)[0]
check('every settings file that was there is there, and whole (%d)' % len(old.split('\n')), 'whole' in old and 'BROKEN' not in t and set(old.split('\n')) <= set(t.split('\n')), (old, t))
time.sleep(5)
pc.run('(sleep 1; poweroff) &')
try:
    pc.p.wait(90)
    check('it turns off', True)
except subprocess.TimeoutExpired:
    check('it turns off', False)
finish()
