#!/usr/bin/env python3
"""The programs part used by a normal person (not root) on the desktop: tests.d/58-programs.sh. Blocks a USB stick and plugs it in again,
shares a folder from Files, turns the screen reader on and moves around with the keyboard, and looks at what runs when none of it is used.

  person.py OUT DATA_DISK STICK"""
import json
import os
import random
import shutil
import string
import sys
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(here, '..', '..', 'session'))
from pc import Pc, check, fails, say  # noqa: E402

OUT, DISK, STICK = sys.argv[1:4]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(9)) + str(random.randint(10, 99))
SHELL = '/usr/share/nimbus/desktop/shell/'
PLUG = 'usb-storage,id=stick,drive=st,removable=on,bus=x.0,serial=HEARTHSTICK'
pc = Pc('programs', ['-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1',
                     '-device', 'qemu-xhci,id=x', '-blockdev', 'driver=raw,node-name=st,file.driver=file,file.filename=' + STICK, '-device', PLUG, '-device', 'usb-kbd,bus=x.0'], [DISK])
n = 0


def me(script, limit=90, wait=True):
    """Runs a script as the person, inside their own logind session (what polkit looks at). (what it said, its code)"""
    global n
    n += 1
    name = 'q-%d' % n
    pc.run("cat > /tmp/%s.sh <<'HEARTH-END'\n%s\nHEARTH-END\nchmod 755 /tmp/%s.sh" % (name, script, name))
    go = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; systemd-run --user --quiet --unit=%s %s /bin/bash /tmp/%s.sh' % (name, '--wait' if wait else '', name)
    code = pc.run("timeout -k 3 %d su -s /bin/sh -c '%s' chris" % (limit, go), limit + 20)[1]
    log = '/home/chris/.local/state/hearth/log/%s.log' % name
    return (pc.run('cat ' + log)[0], code) if wait else log


def said(text):
    try:
        return json.loads(text.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return {}


def finish():
    if pc.p.poll() is None:
        for f in ('system', 'polkit', 'smbd', 'hearth-share-name', 'usb-printers', 'hearth-init'):
            print('\n===== %s\n%s' % (f, pc.run('tail -n 25 /run/log/%s.log' % f)[0][-3000:]), flush=True)
        print(pc.run('tail -20 /home/chris/.local/share/nimbus/session.log')[0][-4000:])
        pc.p.kill()
    print('person: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if not check('it starts', pc.listen()):
    pc.p.kill()
    print(open('console-programs.log', errors='replace').read()[-5000:])
    finish()
if not check('the first start\'s page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
    finish()
time.sleep(4)
# As on every day but the first: the tour is an app with a window of its own, which wakes the portals, GVfs and the accessibility bus as any
# app's window may. What a desktop with nothing open does is looked at below.
pc.run('(until [ -d /home/chris ]; do sleep 0.1; done; sleep 0.2; for d in .local .local/share .local/share/nimbus; do install -d -m755 /home/chris/$d; chown 1000:1000 /home/chris/$d; done; touch /home/chris/.local/share/nimbus/welcome-done; chown 1000:1000 /home/chris/.local/share/nimbus/welcome-done) >/dev/null 2>&1 &')
# Who asks for GVfs is what's looked at, one and all: it doesn't start while that's looked at (started once, only the first one shows).
VFS = '/usr/share/dbus-1/services/org.gtk.vfs.Daemon.service'
pc.run('cp %s /run/vfs; sed -i "s#^Exec=.*#Exec=/bin/false#" %s; grep -c "^Exec=/bin/false" %s' % (VFS, VFS, VFS))
pc.type('Chris Test')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
time.sleep(1)
pc.key('ret')
if not check('the account is made and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 180)):
    pc.picture('hearth-scratch-programs-no-desktop')
    finish()
mantels = said(pc.run('tr -d "\\n" < /home/chris/.local/share/nimbus/desktop.json')[0])
check("Mantel's first settings are Debian's: what you copy isn't kept until you say so", mantels.get('clipboardHistory') is False and mantels.get('defaults') == 2, mantels)
time.sleep(25)

# ---------------------------------------------------------------- nothing of it runs when it isn't used
idle = pc.run('ps -eo rss=,comm=,args=')[0]
extra = [x for x in idle.splitlines() if any(w in x for w in ('smbd', 'gvfsd-smb', 'gvfsd-network', 'wsdd', 'fprintd', 'hearth-handy', 'orca', 'espeak', 'share-name', 'gocryptfs', 'samba'))]
check('nothing of the programs part runs on a desktop left alone', not extra, extra)
# Programs others start for themselves: each only once something asks for it (the accessibility bus with the screen reader, GVfs with
# another PC's folder or a phone). Who asked is in the bus's own words.
asked = [x.split('Activating service ')[-1] for x in pc.run('grep -h "Activating service" /home/chris/.local/state/hearth/log/dbus.log')[0].splitlines()]
say('asked of the bus: ' + ' | '.join(asked))
waiting = [x for x in idle.splitlines() if any(w in x for w in ('gvfsd', 'at-spi'))]
vfs = sorted({x.split('comm=')[-1].rstrip(')') for x in asked if 'org.gtk.vfs' in x})
say('WirePlumber has: ' + pc.run('tr "\\0" "\\n" < /proc/$(pgrep -o wireplumber)/environ | grep GIO; grep -c gvfs /proc/$(pgrep -o wireplumber)/maps')[0].replace('\n', ' '))
check('the tour is put away', pc.run('test -e /home/chris/.local/share/nimbus/welcome-done; pgrep -f "hearth-tools --app welcome"')[1] != 0)
check("nobody asks for GVfs (gvfsd, gvfsd-fuse)", pc.run('grep -c "^Exec=/bin/false" ' + VFS)[0].strip() == '1' and not vfs, vfs)
pc.run('cp /run/vfs ' + VFS)
if not check("nor does GVfs or the accessibility bus run (gvfsd, gvfsd-fuse, at-spi-bus-launcher, at-spi2-registryd)", not waiting, [' '.join(x.split()[1:4]) for x in waiting]):
    say('what runs: ' + pc.run('ps -eo pid=,ppid=,args= --sort=pid | tail -70 | cut -c1-110')[0].replace('\n', ' | '))

# What a new desktop asks once (the tour, which browser): put away first, or it would take what's typed below.
time.sleep(45)
for _ in range(4):
    pc.key('esc', wait=1.5)
pc.picture('hearth-scratch-programs-ready')

# ---------------------------------------------------------------- a USB stick that isn't trusted
found = "python3 %shearth-usbdev list" % SHELL
r = said(me(found)[0])
stick = next((d for d in r.get('devices', []) if d['kind'] == 'Storage'), {})
keys = next((d for d in r.get('devices', []) if d['kind'] == 'Keyboard'), {})
check('Settings sees the stick, by name, and that it may be used', (stick.get('guard') or {}).get('target') == 'allow' and stick.get('name'), r)
t = me('lsusb')
check('Device info has a name for each', 'QEMU' in t[0] and 'Linux' in t[0], t)
where = '/sys/bus/usb/devices/%s/authorized' % stick.get('path', 'x')
log = me('python3 %shearth-usbdev block %s; echo "ended $?"' % (SHELL, (stick.get('guard') or {}).get('id', '0')), wait=False)
time.sleep(6)
pc.picture('hearth-scratch-programs-block')
check('blocking asks for a password first', 'ended' not in pc.run('cat ' + log)[0] and pc.run('cat ' + where)[0].strip() == '1', pc.run('cat ' + log)[0])
pc.type(PASSWORD)
pc.key('ret')
check('then the stick is blocked', pc.until('grep -q "ended 0" ' + log, 20) and pc.run('cat ' + where)[0].strip() == '0', pc.run('cat ' + log)[0])
check('and gone from the drives', pc.until('! ls /dev/sd?1', 15))
pc.monitor('device_del stick', 1)
pc.until('[ ! -e %s ]' % where, 15)
pc.monitor('device_add ' + PLUG, 1)
check('plugged in again it is still blocked', pc.until('[ "$(cat /sys/bus/usb/devices/*-*/authorized 2>/dev/null | grep -cx 0)" = 1 ]', 20) and pc.run('ls /dev/sd?1')[1] != 0, pc.run('cat /var/lib/hearth/system/usb-blocked.json; dmesg | tail -5')[0])
time.sleep(6)
pc.picture('hearth-scratch-programs-blocked')
r = said(me(found)[0])
stick = next((d for d in r.get('devices', []) if (d.get('guard') or {}).get('target') == 'block'), {})
os.replace('hearth-scratch-programs-blocked.png', 'x-blocked-%d.png' % int(time.time()))
say('WHO-ASKS blocked: ' + ('ASKED ' if pc.shows('is blocked') else 'NOT ASKED ') + pc.words[:160])
say('WHO-ASKS shell saw: ' + pc.run('cat /run/user/1000/hearth-mantel-shell; grep -c DWATCH /usr/share/nimbus/desktop/shell/DeviceWatch.qml; grep -a "DWATCH\\|DeviceWatch" /run/user/1000/nimbus-shell.log | tail -12; tail -5 /run/user/1000/nimbus-shell.log; ls -t /run/user/1000/quickshell/by-pid | head; ps -eo pid,user,etimes,args | grep "udevadm mon\\|quickshell" | grep -v grep')[0].replace('\n', ' | ')[-2400:])
pc.key('esc')
import hashlib
def shot(n):
    pc.picture(n); return hashlib.sha256(open(n + '.png', 'rb').read()).hexdigest()
n = 0
for n in range(60):
    pc.key('meta_l'); time.sleep(1.5); one = shot('f1')
    if n % 4 == 0:
        me('quickshell ipc -p $(cat /run/user/1000/hearth-mantel-shell) call polkit demo', 20); time.sleep(1.2); two = shot('f2'); me('quickshell ipc -p $(cat /run/user/1000/hearth-mantel-shell) call polkit close', 20)
    pc.key('esc'); time.sleep(1.5); three = shot('f3')
    if one == three:
        pc.key('meta_l'); time.sleep(3); four = shot('x-stood-%d' % int(time.time()))
        if four == three:
            t = int(time.time())
            say('WHO-ASKS STOOD STILL at round %d: %s' % (n, pc.words[:100]))
            pc.inside = True; pc.picture('x-inside-%d' % t); say('WHO-ASKS inside: ' + pc.words[:200]); pc.inside = False
            for c in ('dmesg | tail -15', 'tail -20 /home/chris/.local/share/nimbus/firebox.log', 'tail -12 /home/chris/.local/share/nimbus/session.log', 'tail -10 /run/user/1000/nimbus-shell.log', 'for p in $(pgrep -x firebox; pgrep -x labwc); do cat /proc/$p/wchan; echo; for t in /proc/$p/task/*; do cat $t/comm $t/wchan; echo; done; cat /proc/$p/stack; done', 'mount -t debugfs d /sys/kernel/debug 2>/dev/null; cat /sys/kernel/debug/dri/*/state | head -60; cat /sys/kernel/debug/dri/*/virtio-gpu-irq-fence', 'cat /proc/interrupts | grep -i virtio', 'cat /sys/class/drm/card*-*/dpms /sys/class/drm/card*-*/enabled; cat /proc/loadavg'):
                say('WHO-ASKS stood: %s:: %s' % (c[:30], pc.run(c)[0][-2300:].replace('\n', ' | ')))
            time.sleep(30); say('WHO-ASKS half a minute later: ' + ('still stands' if shot('f4') == four else 'moves again'))
            break
say('WHO-ASKS rounds: %d' % (n + 1))
finish()
check('Settings says so', bool(stick), r)
# The desktop's own question about it is on the screen. Allowed somewhere else, it isn't a question any more: it goes by itself, and nothing
# may be left on the screen that asks for a password later.
check('this machine can read a picture', bool(shutil.which('tesseract')))
check('the desktop asks about the blocked stick', pc.shows('is blocked') and pc.shows('Allow QEMU'), pc.words[:300])
which = (stick.get('guard') or {}).get('id', '0')
pc.run('usbguard allow-device ' + which)
check('allowed somewhere else, it opens', pc.until('ls /dev/sd?1', 20))
time.sleep(5)
pc.picture('hearth-scratch-programs-gone')
check('and the question about it is gone by itself', not pc.shows('is blocked') and not pc.shows('Administrator access'), pc.words[:300])
pc.key('esc')       # (the stick's own "Open it in Files?")
time.sleep(1)
pc.run('usbguard block-device ' + which)
pc.until('! ls /dev/sd?1', 15)
t = pc.run('usbguard block-device ' + (keys.get('guard') or {}).get('id', '0'))
check('a keyboard can\'t be blocked, not even by root', t[1] != 0 and 'locked out' in t[0], t)
log = me('python3 %shearth-usbdev allow %s always; echo "ended $?"' % (SHELL, (stick.get('guard') or {}).get('id', '0')), wait=False)
time.sleep(5)
pc.picture('hearth-scratch-programs-allow')
if 'ended' not in pc.run('cat ' + log)[0]:
    pc.type(PASSWORD)
    pc.key('ret')
check('allowed always, it opens again', pc.until('grep -q "ended 0" ' + log, 20) and pc.until('ls /dev/sd?1', 20), pc.run('cat ' + log)[0])
time.sleep(4)
pc.key('esc')
time.sleep(2)
pc.picture('hearth-scratch-programs-allowed')
check('nothing asks for a password after that', not pc.shows('Administrator access'), pc.words[:300])

r = said(me('python3 %shearth-info graphics' % SHELL)[0])
check('Device info says which OpenGL draws', any(k in json.dumps(r) for k in ('Mesa', 'llvmpipe', 'virgl')) and 'mesa-utils' not in json.dumps(r), str(r) + me('eglinfo -B')[0][-600:])

# Hearth's own app: Settings asks it (Storage), and Import is a page in it.
if pc.run('[ -x /usr/lib/nimbus/nimbus ]')[1] == 0:
    r = said(me('nimbus --settings-call diskspace.status "{}"', 60)[0])
    check("Settings' Storage gets its answer", r.get('ok') is True and r.get('value'), r)
    me('exec nimbus --windowed --page import', wait=False)
    # (Its frame comes first, with "Loading...": what counts is what's on the page. A machine that can't read a picture proves nothing here.)
    check('this machine can read a picture', bool(shutil.which('tesseract')))
    ok = False
    for _ in range(8):
        time.sleep(6)
        pc.picture('hearth-scratch-programs-import')
        ok = bool(pc.words) and pc.shows('look for games', 'bring your games')
        if ok:
            break
    check('Import opens', ok, pc.words[:900] + pc.run('tail -15 /home/chris/.local/state/hearth/log/q-%d.log' % n)[0][-900:])
    pc.run('pkill -f "nimbus --windowed"; pkill -x nimbus')
    time.sleep(2)
else:
    say("NOT TRIED: Hearth's own app (this system was put together before it was built: apps/apps.list)")

t = me('git ls-remote --heads https://github.com/octocat/Hello-World master')
check('git talks https', t[1] == 0 and 'refs/heads/master' in t[0], t)

# ---------------------------------------------------------------- a folder shared from Files
log = me('mkdir -p ~/Documents/Recipes; echo soup > ~/Documents/Recipes/soup.txt; python3 %shearth-files share ~/Documents/Recipes on; echo "ended $?"' % SHELL, wait=False)
if not pc.until('grep -q ended ' + log, 25):
    pc.picture('hearth-scratch-programs-share')
    pc.type(PASSWORD)
    pc.key('ret')
    pc.until('grep -q ended ' + log, 40)
t = pc.run('cat ' + log)[0]
check('Files shares a folder', '"shared": true' in t, t)
check('Samba runs for it', pc.until('pgrep -x smbd', 20))
r = said(me('python3 %shearth-files sharing ~/Documents/Recipes' % SHELL)[0])
check('and Files says it is shared', r.get('shared') is True and r.get('samba') is True, r)
log = me('python3 %shearth-files share ~/Documents/Recipes off; echo "ended $?"' % SHELL, wait=False)
pc.until('grep -q ended ' + log, 40)
check('and not any more: Samba ends', pc.until('! pgrep -x smbd', 25), pc.run('cat ' + log)[0])

# ---------------------------------------------------------------- the screen reader
READ = '/run/user/1000/reader.log'
t = me('HEARTH_READER_LOG=%s python3 %shearth-access screen-reader on; sleep 6; pgrep -x orca' % (READ, SHELL))
check('the screen reader turns on, the way Settings does it', t[1] == 0 and '"screenReader": true' in t[0], t)
check('it says so', pc.until('grep -q "Screen reader on" ' + READ, 15), pc.run('cat %s; ls -la /run/user/1000' % READ)[0])
if os.environ.get('QT_READ', '1') == '1':
    ipc = 'quickshell ipc -p /usr/share/nimbus/desktop/shell call '
    me(ipc + 'devicewatch drive /dev/nothing "HOLIDAY PICTURES"')
    check('a question on the screen is read out', pc.until('grep -q "HOLIDAY PICTURES is plugged in" ' + READ, 10), pc.run('cat ' + READ)[0])
    pc.picture('hearth-scratch-programs-reader')
    say('who it hears: ' + pc.run('grep "^(" %s; grep -i "accessib" /home/chris/.local/share/nimbus/*.log | tail -5; tr "\\0" "\\n" < /proc/$(pgrep -o quickshell)/environ | grep -iE "a11y|access|at_spi|DBUS"; ls -la /run/user/1000/at-spi' % READ)[0].replace('\n', ' | '))
    pc.key('left')
    check('and the button that is picked', pc.until('grep -q "^Open, button" ' + READ, 8), pc.run('cat ' + READ)[0])
    pc.key('esc')
    pc.key('meta_l')
    time.sleep(4)
    pc.picture('hearth-scratch-programs-menu')
    pc.key('esc')
    say('it said: ' + ' | '.join(pc.run('cat ' + READ)[0].splitlines())[:900])
else:
    say('NOT TRIED: what it hears of Mantel (this system\'s Qt was made without that)')
busy = pc.run('p=$(pgrep -x orca | head -1); a=$(awk "{print \\$14+\\$15}" /proc/$p/stat); sleep 10; b=$(awk "{print \\$14+\\$15}" /proc/$p/stat); echo $((b - a)); awk "/VmRSS/{print \\$2}" /proc/$p/status')[0].split()
check('waiting, it uses no processor (%s)' % busy, len(busy) == 2 and busy[0].isdigit() and int(busy[0]) <= 3 and int(busy[1]) < 30000, busy)
t = me('python3 %shearth-access screen-reader off' % SHELL)
check('and off again', t[1] == 0 and pc.until('! pgrep -x orca', 10), t)
finish()
