#!/usr/bin/env python3
"""The same numbers on any Hearth in the same virtual PC (.github/scripts/scratch-same-numbers.sh: the released Debian edition, and Hearth from
scratch): from power on to the desktop with automatic sign-in (what both do by themselves after installing), three times; then memory at rest after five minutes, and
how long Settings and the browser take to open for the first time.   same_numbers.py DISK FIRMWARE_SETTINGS debian|scratch PASSWORD PACKED_MB"""
import json
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402
import atrest_look  # noqa: E402

DISK, VARS, KIND, PASSWORD, PACKED = sys.argv[1:6]
UP, PAGE = '/run/user/1000/hearth-shell-up', '/run/user/*/hearth-greeter-ready'
OPEN = r'''
import json, subprocess, sys, time
IPC = ['quickshell', 'ipc', '-p', '/usr/share/nimbus/desktop/shell', 'call']
def wins():
    t = subprocess.run(IPC + ['winlist', 'state'], capture_output=True, text=True).stdout
    try: return json.loads(t[t.index('{'):])['windows']
    except Exception: return []
had = {w['id'] for w in wins()}; t = time.time(); new = []
subprocess.Popen(sys.argv[1:], stdout=open('/tmp/app.log', 'w'), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)
while time.time() - t < 80 and not new:
    new = [w for w in wins() if w['id'] not in had]
    time.sleep(0.05)
print(json.dumps({'s': round(time.time() - t, 2) if new else None, 'windows': [w['title'] for w in new]}))
'''
offs = []
got = {'power on to the desktop, s': [], 'of that, Linux and Hearth, s': []}


def as_me(pc, cmd):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus LC_ALL=C.UTF-8 HOME=$(getent passwd 1000 | cut -d: -f6); for v in PATH WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_DATA_DIRS XDG_CURRENT_DESKTOP XDG_SESSION_TYPE; do x=$(tr "\\0" "\\n" < /proc/$(pgrep -u 1000 -x quickshell | head -1)/environ | grep "^$v="); [ -z "$x" ] || export "$x"; done; '
    return "timeout -k 3 100 su -s /bin/sh -c '%s' $(getent passwd 1000 | cut -d: -f1)" % (e + cmd).replace("'", "'\\''")


def since(pc, f):
    """When a file was made: seconds after Linux started, and the clock's time."""
    t = pc.run("python3 -c \"import glob,os,time; m=os.stat(glob.glob('%s')[0]).st_mtime; print(m-time.time()+float(open('/proc/uptime').read().split()[0]), m)\"" % f)[0].split()
    return float(t[0]), float(t[1])


def start(n):
    on = time.time()
    pc = Pc('%s%d' % (KIND, n), ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=8192)
    return pc, on


def off(pc):
    t = time.time()
    pc.run('sync; (sleep 1; systemctl poweroff || poweroff) >/dev/null 2>&1 &')
    try:
        pc.p.wait(240)
        took = time.time() - t - 1
        say('  turned off in %.1f s' % took)
        offs.append(took)
    except Exception:
        say('  it did not turn off in 240 s: ended')
        pc.p.kill()
        pc.p.wait()


def page(pc):
    return check('%s: the sign-in page is there' % pc.tag, pc.listen() and pc.until('ls %s' % PAGE, 240), pc.run('uptime; tail -5 /run/log/login.log; journalctl -b --no-pager -n 15 2>/dev/null')[0])


def finish():
    print('%s: %s' % (KIND, 'measured' if not fails else 'NOT measured: ' + '; '.join(fails)))
    sys.exit(1 if fails else 0)


if KIND == 'scratch':       # (its first start makes the account, as the Debian edition's installer did before its own first start)
    pc, _ = start(0)
    if not page(pc):
        finish()
    time.sleep(4)
    pc.type('Tester')
    pc.key('ret', 'ret')
    for _ in range(2):
        pc.type(PASSWORD)
        pc.key('ret')
    if not check('the account is made', pc.until('[ -e %s ]' % UP, 150)):
        finish()
    time.sleep(20)
    # Signing in by itself, as the installer leaves both.
    check('it signs in by itself from now on', '"auto"' in pc.run('rm -f /etc/nimbus/no-autologin; hearth-people signin-from-mark; tr -d " " < /etc/hearth/signin.json')[0], pc.run('cat /etc/hearth/signin.json')[0])
    off(pc)
for n in (1, 2, 3, 4):      # (the first makes things once: said, not counted)
    pc, on = start(n)
    if not check('start %d: the desktop is up by itself' % n, pc.listen() and pc.until('[ -e %s ]' % UP, 300), pc.run('uptime; cat /home/*/.local/share/nimbus/session.log | tail -8; loginctl; systemctl --failed --no-legend 2>/dev/null')[0]):
        pc.picture('%s-not-in-%d' % (KIND, n))
        finish()
    linux, at = since(pc, UP)
    say('start %d: %.1f s from power on to the desktop, %.1f of them Linux and Hearth; %s' % (n, at - on, linux, pc.run('pgrep -xl "firebox|labwc|kwin_wayland"')[0].replace('\n', ' ')))
    if n > 1:
        for k, v in zip(got, (at - on, linux)):
            got[k].append(v)
    if n < 4:
        time.sleep(15)
        off(pc)

# ---- at rest: whatever is asked first is answered, then five minutes of nothing
for _ in range(12):
    pc.picture(KIND + '-question')
    if pc.shows('want your desktop'):
        pc.key('ret')
        break
    time.sleep(4)
time.sleep(70)
pc.key('esc')               # (the browser question)
time.sleep(230)
pc.picture(KIND + '-at-rest')
pc.run("cat > /tmp/look.py <<'HEARTH-END'\n%s\nHEARTH-END" % atrest_look.LOOK)
rest = pc.run('python3 /tmp/look.py', 120)[0]
say('at rest:\n' + rest)
num = {w[0]: float(w[1]) for w in (x.split() for x in rest.splitlines()) if len(w) == 2 and w[0] in ('USED', 'NOT-AVAILABLE', 'BUSY')}
say('processes: %s' % pc.run('ls -d /proc/[0-9]* | wc -l')[0])
size = pc.run('sync; for m in /sysroot /data /; do mountpoint -q $m && { df -B1 --output=used $m | tail -1; break; }; done')[0]

# ---- opened for the first time, with nothing of them in memory
pc.run("cat > /tmp/open.py <<'HEARTH-END'\n%s\nHEARTH-END\nchmod 644 /tmp/open.py" % OPEN)
opened = {}
for what, cmd in (('Settings', 'quickshell ipc -p /usr/share/nimbus/desktop/shell call settings open'), ('the browser', 'hearth-browser')):
    for how in ('first', 'again'):
        if how == 'first':
            pc.run('sync; echo 3 > /proc/sys/vm/drop_caches; sleep 3')
        t = pc.run(as_me(pc, 'python3 -I /tmp/open.py ' + cmd), 110)[0].strip().split('\n')[-1]
        try:
            opened[what + ', ' + how] = json.loads(t)['s']
        except ValueError:
            opened[what + ', ' + how] = None
        say('%s, %s: %s' % (what, how, t))
        check('%s opens (%s)' % (what, how), opened[what + ', ' + how] is not None, t + pc.run('tail -5 /tmp/app.log')[0])
        time.sleep(8)
        pc.picture('%s-%s-%s' % (KIND, what.split()[-1], how))
        pc.key('alt-f4')
        time.sleep(6)
off(pc)
mid = lambda v: sorted(v)[len(v) // 2] if v else None
row = {k: mid(v) for k, v in got.items()}
row['turning off, s'] = mid(offs)
row.update({'memory in use at rest, MB': num.get('USED'), 'as "not available", MB': num.get('NOT-AVAILABLE'), 'busy at rest, % of one processor': num.get('BUSY'),
            'the system on the drive, GB': round((int(size) + (int(PACKED) << 20 if KIND == 'scratch' else 0)) / 1e9, 2) if re.fullmatch(r'\s*\d+\s*', size) else size, 'to download, MB': int(PACKED), **{k + ', s': v for k, v in opened.items()}})
print('NUMBERS %s %s' % (KIND, json.dumps(row)))
finish()
