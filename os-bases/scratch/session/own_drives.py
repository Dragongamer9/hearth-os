#!/usr/bin/env python3
"""A PC that has other systems on its drives, and Hearth (tests.d/73-other-systems-drives.sh). Its two drives hold a Windows that's
asleep, a Linux that's asleep (journals to play back), start-up, swap, LVM, RAID and bcache partitions, and ones that were closed properly.

  own_drives.py stick STICK NVME SATA VARS       tried from the USB stick: signed up, Files, sleep, off. Not a byte may change.
  own_drives.py cut|crash|safe|stopped STICK NVME SATA VARS       the power cut and the kernel crashing; safe graphics; a drive that can't be locked.
  own_drives.py control STICK NVME SATA VARS     the same PC with no Hearth on the stick: what firmware writes by itself.
  own_drives.py menu STICK NVME SATA VARS        only the stick's start menu (any system will do on it): asked, picked from, left alone.
  own_drives.py install STICK NVME SATA VARS TARGET    installed from the stick on another drive: only that one can be written to.
  own_drives.py installed OUT DATA NVME SATA     Hearth on a drive of its own: what may be written to, and what stays read-only."""
import hashlib
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

HOW, A = sys.argv[1], sys.argv[2:]
STICK = 'Hearth is running from the USB stick'
GL = os.path.exists('/dev/dri/renderD128')
PASSWORD = 'quietriver42'


def own(nvme, sata):
    """The PC's own two drives."""
    return (['-drive', 'file=%s,format=raw,if=none,id=n1,cache=writethrough' % nvme, '-device', 'nvme,serial=PCNVME,drive=n1,bootindex=5'] if nvme else []) + [
        '-drive', 'file=%s,format=raw,if=none,id=s1,cache=writethrough' % sata, '-device', 'ide-hd,bus=ide.4,drive=s1,serial=PCSATA,bootindex=6']


OTHERS = ['-drive', 'file=outside.img,format=raw,if=none,id=o1,cache=writethrough', '-drive', 'file=hearth.img,format=raw,if=none,id=h1,cache=writethrough', '-device', 'ide-hd,bus=ide.3,drive=h1,serial=OTHERHEARTH',
          '-device', 'pcie-root-port,id=slot1,chassis=9']


def stick(img, vars_):
    return ['-global', 'ICH9-LPC.disable_s3=0', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + vars_,
            '-device', 'qemu-xhci,id=xhci,p2=8,p3=8'] + OTHERS + ['-device', 'usb-storage,bus=xhci.0,drive=o1,id=outside,serial=OUTSIDE', '-drive', 'file=%s,format=raw,if=none,id=u1' % img, '-device', 'usb-storage,bus=xhci.0,drive=u1,serial=HEARTHSTICK,removable=on,bootindex=0', '-no-reboot']


def finish(pc):
    if pc.p.poll() is None:
        for f in ('hearth-init.log', 'drives.log', 'login.log'):
            print('\n===== ' + f + '\n' + pc.run('tail -n 60 /run/log/' + f)[0][-6000:], flush=True)
        pc.p.kill()
        pc.p.wait()
    elif fails:
        print('===== QEMU ended (%s): %s\n===== the serial line\n%s' % (pc.p.returncode, open('qemu-%s.log' % pc.tag).read()[-1500:], pc.console()[-3000:]))
    print('own_drives %s: %s' % (HOW, 'everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def must(pc, what, good, more=''):
    if not check(what, good, more):
        if pc.p.poll() is None:
            pc.picture('hearth-scratch-own-%s-stuck' % HOW)
        finish(pc)


def off(pc):
    pc.run('sync; (sleep 1; poweroff) &')
    try:
        pc.p.wait(120)
        check('it turns off', True)
    except subprocess.TimeoutExpired:
        check('it turns off', False)


def pick(pc, downs, name):
    """hearth-boot's menu, which the stick always shows."""
    must(pc, 'the stick asks what should start, with nothing held', pc.said('what should start', 90), pc.console()[-1500:])
    pc.said('(only listened to)', 1.5)
    for _ in range(abs(downs)):
        pc.serial('\x1b[B' if downs > 0 else '\x1b[A')
        time.sleep(0.6)
    pc.serial('\r')
    must(pc, '"%s" is picked' % name, pc.said('picked: ' + name, 20), pc.console()[-1500:])


def drives(pc):
    t = pc.run('cat /run/hearth/drives.json')[0]
    try:
        return json.loads(t)
    except ValueError:
        return []


def table(pc):
    for l in ['%-16s %-6s %-9s %s %s' % (d['device'], d['fs'], d['name'], 'read-only' if d['readOnly'] else 'WRITABLE', d['why']) for d in drives(pc)]:
        say('  ' + l)
    return {d['name'] or d['fs'] + ' on ' + d['device'][5:]: d for d in drives(pc)}


def nothing_started(pc):
    t = pc.run('tail -n +2 /proc/swaps')[0]
    check('no swap of the PC\'s was started (only Hearth\'s own, in memory)', all(l.startswith('/dev/zram') for l in t.split('\n') if l.strip()), t)
    t = pc.run('ls -1 /sys/block')[0]
    check('no LVM, RAID or bcache of the PC\'s was started', not re.search(r'^(md|dm-|bcache)', t, re.M) and 'nvme0n1' in t, t)
    t = pc.run('cat /proc/self/mountinfo')[0]
    check('its start-up partition isn\'t open', 'WINESP' not in t and 'nvme0n1p1 ' not in t, t)


def only_whats_needed(pc):
    """What the Store and the other programs could start waits until somebody turns it on: nothing of it may run by itself from the stick."""
    t = pc.run('ps -eo comm=')[0].split('\n')
    extra = sorted({x.strip() for x in t} & {'tailscaled', 'podman', 'conmon', 'syncthing', 'restic', 'rclone', 'ludusavi', 'ollama', 'jellyfin', 'smbd', 'wsdd', 'fprintd', 'fwupd', 'hearth-ai', 'upsd', 'upsmon', 'upsdrvctl', 'usbhid-ups', 'nutdrv_qx', 'blazer_usb', 'dummy-ups', 'mdadm', 'mdmon'})
    check('nothing of the Store\'s, of sharing or of backups runs by itself', not extra, extra)
    t = pc.run('[ ! -x /bin/hearth-extra ] || hearth-extra status')[0].strip()
    check('no program beside the system is there', t in ('', '{}'), t)
    say('running services: ' + pc.run('systemctl list-units --type=service --state=running --no-legend --plain | cut -d" " -f1')[0].replace('\n', ' '))
    say('timers: ' + pc.run('systemctl list-timers --no-legend 2>/dev/null')[0].replace('\n', ' | ')[:900])


def settle():
    """Once to the menu and off: the firmware has written down what it found in this PC, before the variables are compared."""
    img, nvme, sata, vars_ = A
    pc = Pc('first', stick(img, vars_) + own(nvme, sata), [], gl=GL, memory=6144, typed=True)
    pick(pc, -1, 'Turn off')
    pc.p.wait(60)
    finish(pc)


def control():
    """The same change of hardware (an ordinary screen in place of the other) with nothing of Hearth's: the stick holds the firmware
    makers' own shell, which only turns the PC off. What the firmware writes down by itself is what this leaves."""
    img, nvme, sata, vars_ = A
    pc = Pc('control', stick(img, vars_) + own(nvme, sata), [], gl=False, memory=4096, typed=True, plain=True)
    pc.said('(only listened to)', 90)
    check('the firmware\'s shell turned it off', pc.p.poll() is not None and 'hearth-boot' not in pc.console(), pc.console()[-600:])
    finish(pc)


def every_write(pc, ours):
    """Root writes to every drive and every partition there is, by the kernel's own list: what each one is, and the kernel's answer. (A drive
    that was opened for writing has its partitions read anew by udev a moment later, and their names are gone until it's done: waited for
    before each write. Never made by the write itself: nocreat.)"""
    t = pc.run("""udevadm settle -t 10; for n in $(ls /sys/class/block); do case $n in loop*|ram*|zram*|%s*) continue;; esac
      for w in 1 2 3 4 5; do udevadm settle -t 10; [ -b /dev/$n ] && [ -e /sys/class/block/$n/dev ] && break; sleep 0.5; done
      echo "$n $(cat /sys/class/block/$n/dev 2>&1) node $(stat -c %%t:%%T /dev/$n 2>&1) ro $(cat /sys/class/block/$n/ro 2>&1): $(dd if=/dev/zero of=/dev/$n bs=4096 count=1 conv=fsync,nocreat 2>&1 | tr '\\n' ' ')"; done; udevadm settle -t 10""" % ours, 240)[0]
    lines = [l for l in t.split('\n') if l.strip()]
    for l in lines:
        say('  ' + l[:260])
    names = {l.split()[0] for l in lines}
    check('every drive and partition was tried (%d)' % len(lines), len(lines) == 19 and {'nvme0n1', 'nvme0n1p9'} <= names, sorted(names))     # (10 of the NVMe drive's, 5 and 3 of the SATA ones', and the USB one)
    check('the kernel refused to write to each of them ("Operation not permitted")', all('Operation not permitted' in l for l in lines), [l[:200] for l in lines if 'Operation not permitted' not in l])


HUNT = r"""
import errno, os, stat, subprocess, sys, time
# The same write in two ways, again and again while the drive's partitions are read anew. The careful way never makes a file, and looks at
# what it opened before it writes: a name that's gone says "no such file". The old way is dd's own: it makes the file when it isn't there.
disk, part = '/dev/' + sys.argv[1], '/dev/' + sys.argv[1] + '2'
number = tuple(int(x) for x in open('/sys/class/block/%s/dev' % part[5:]).read().split(':'))
c = {'refused': 0, 'missing': 0, 'other error': 0, 'WROTE TO THE PARTITION': 0, 'not the partition': 0}
o = {'refused': 0, 'missing': 0, 'other error': 0, 'WROTE TO THE PARTITION': 0, 'an ordinary file': 0}
shown = []

def calm():
    subprocess.run(['udevadm', 'settle', '-t', '10'])

def write(flags, into, name):
    try:
        fd = os.open(part, flags, 0o644)
    except OSError as e:
        # nothing was opened, so nothing is written: the name isn't there, or it is and the kernel has no such partition at that moment
        if e.errno in (errno.ENOENT, errno.ENXIO):
            into['missing'] += 1
            return
        into['other error'] += 1
        shown.append('%s: opening: %s' % (name, e))
        return
    s = os.fstat(fd)
    block = stat.S_ISBLK(s.st_mode)
    try:
        os.write(fd, bytes(4096))
        os.fsync(fd)
        if block and (os.major(s.st_rdev), os.minor(s.st_rdev)) == number:
            into['WROTE TO THE PARTITION'] += 1
        elif 'an ordinary file' in into and stat.S_ISREG(s.st_mode):
            into['an ordinary file'] += 1
        else:
            into['not the partition' if 'not the partition' in into else 'other error'] += 1
        shown.append('%s worked: %s was %s, %d bytes, in %s' % (name, part, 'the block device %d:%d' % (os.major(s.st_rdev), os.minor(s.st_rdev)) if block else 'an ordinary file', os.fstat(fd).st_size, [l.split()[2] for l in open('/proc/mounts') if l.split()[1] == '/dev'][0]))
    except OSError as e:
        into['refused' if e.errno == errno.EPERM and block else 'other error'] += 1
        if e.errno != errno.EPERM:
            shown.append('%s: writing: %s' % (name, e))
    finally:
        os.close(fd)
    if not block:
        os.unlink(part)

begun, n = time.time(), 0
while n < 1500 and time.time() - begun < 200 and o['an ordinary file'] < 3:
    n += 1
    for flags, into, name in ((os.O_WRONLY, c, 'the careful write'), (os.O_WRONLY | os.O_CREAT, o, 'the old write')):
        # opened for writing and closed again: udev has the kernel read its partitions anew, a moment later
        os.close(os.open(disk, os.O_WRONLY))
        time.sleep((n % 40) / 1000)
        write(flags, into, name)
    if o['an ordinary file'] and shown and 'ordinary' in shown[-1]:
        calm()
        subprocess.run(['blockdev', '--rereadpt', disk], capture_output=True)
        calm()
for l in shown[:8]:
    print(l)
print('HUNT', n, 'rounds on', part, '%d:%d' % number)
print('CAREFUL', c)
print('OLD', o)
"""


def hunt(pc, drive):
    """An earlier run (51939444226) said a write to /dev/sda2 had worked, and yet no drive had changed. HUNT looks for why."""
    for _ in range(5):          # (the line drops a letter now and then: the sum tells)
        pc.run("cat > /run/hunt.py <<'E'\n%s\nE" % HUNT)
        if pc.run('sha256sum < /run/hunt.py')[0].split()[0] == hashlib.sha256((HUNT + '\n').encode()).hexdigest():
            break
    t = pc.run('udevadm settle -t 10; python3 /run/hunt.py %s' % drive, 280)[0]
    for l in t.split('\n'):
        say('EXPLAIN ' + l[:400])
    n = lambda who, what: int((re.search(r"%s .*'%s': (\d+)" % (who, what), t) or [0, -1])[1])
    check('not one write reached the partition, the careful way or the old one', n('CAREFUL', 'WROTE TO THE PARTITION') == 0 and n('OLD', 'WROTE TO THE PARTITION') == 0 and n('CAREFUL', 'not the partition') == 0, t[-600:].replace('\n', ' | '))
    check('the careful way the kernel refused them, or the name was gone', n('CAREFUL', 'refused') > 0 and n('CAREFUL', 'other error') == 0, t[-600:].replace('\n', ' | '))
    say('EXPLAIN the write that "worked" in 51939444226 is ' + ('EXPLAINED: the name was gone for a moment, and dd made an ordinary file in memory' if n('OLD', 'an ordinary file') > 0 else 'NOT EXPLAINED: it did not happen again'))


def clocks(pc):
    """How far the running clock and the PC's own (the one that runs while it's off) are from the real time, in seconds."""
    t = pc.run('date +%s; cat /sys/class/rtc/rtc0/since_epoch')[0].split()
    return [int(x) - time.time() for x in t] if len(t) == 2 and all(x.isdigit() for x in t) else None


def own_clock(pc, when):
    c = clocks(pc)
    check('%s: the PC\'s own clock is as far off as it was' % when, c and abs(c[1] + CLOCK_OFF) < 60, c)


CLOCK_OFF = 5 * 3600 + 1800     # Windows keeps a PC's own clock on local time: hours from what Hearth would write there


def try_stick():
    img, nvme, sata, vars_ = A

    off_by = time.strftime('%Y-%m-%dT%H:%M:%S', time.gmtime(time.time() - CLOCK_OFF))
    pc = Pc('try', stick(img, vars_) + own(nvme, sata) + ['-rtc', 'base=' + off_by], [], gl=GL, memory=6144, typed=True)
    pick(pc, 1, 'Try Hearth OS from this USB stick')
    must(pc, 'it starts', pc.listen(), pc.console()[-3000:])
    must(pc, 'the first start\'s page is on the screen, not the installer', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 200), pc.run('tail -20 /run/log/login.log')[0])
    check('it knows it runs from the stick', pc.run('cat /run/hearth/from-stick')[1] == 0)
    line = pc.run('cat /proc/cmdline')[0]
    check('its whole start line', all(w in line.split() for w in ('hearth.stick=1', 'hearth.slot=a', 'hearth.entry=a', 'pstore.backend=none', 'efi_pstore.pstore_disable=1')) and 'hearth.installer=1' not in line and 'nomodeset' not in line, line)
    t = pc.run('for d in nvme0n1 $(cd /sys/block && ls -d sd*); do echo "$d $(cat /sys/block/$d/ro) $(cat /sys/block/$d/device/vendor /sys/block/$d/device/model 2>/dev/null | tr "\\n" " ") $(readlink -f /sys/block/$d | grep -c /usb)"; done; cat /run/hearth/locked-drives')[0]
    say(t.replace('\n', ' | '))
    ro = {l.split()[0]: (l.split()[1], l.split()[-1]) for l in t.split('\n') if len(l.split()) > 2}
    ours = pc.run('cat /run/hearth/disk')[0]
    check('every drive is locked by the kernel but the stick itself, a USB one too', len(ro) == 5 and ro.get(ours) == ('0', '1') and all(r == '1' for d, (r, _) in ro.items() if d != ours), t)
    check('its own files are the stick\'s, not the other Hearth\'s', pc.run('grep -c " /data ext4" /proc/mounts; grep -E "^/dev/%s[0-9]+ /(data|boot/efi) " /proc/mounts | wc -l; [ ! -e /data/other-hearth ]' % ours) == ('1\n2', 0), pc.run('grep ^/dev /proc/mounts')[0])
    # (by the names the pretend drives were given, so there's no guessing which is which)
    by = lambda link: pc.run('basename $(readlink -f /dev/disk/%s)' % link)[0]
    other, games = by('by-id/ata-*OTHERHEARTH'), by('by-label/GAMES')
    disk = re.sub(r'\d+$', '', games)
    say('the other Hearth is %s, GAMES is %s' % (other, games))
    must(pc, 'both are there', pc.run('[ -b /dev/%s2 ] && [ -b /dev/%s ]' % (other, games))[1] == 0 and other != ours and disk != ours, pc.run('ls -l /dev/disk/by-id /dev/disk/by-label')[0])

    def refused(what, cmd):
        """The kernel says no; a name that isn't a drive's doesn't count."""
        c = pc.run(cmd)
        check('root can\'t write either: ' + what, c[1] != 0 and 'No such file' not in c[0], c)
    every_write(pc, ours)
    pc.run('blockdev --rereadpt /dev/%s; udevadm settle -t 10' % other)
    say('and again, after the other Hearth\'s partitions were read anew:')
    every_write(pc, ours)
    for what, cmd in (('erasing', 'blkdiscard -f /dev/nvme0n1'), ('swap that holds a sleeping Linux', 'swapon /dev/nvme0n1p6'), ('a file system, opened for writing', 'mkdir -p /run/x; mount -t ext4 -o rw /dev/%s /run/x && touch /run/x/y' % games),
                      ('the start-up list', 'printf "\\007\\000\\000\\000x" > /sys/firmware/efi/efivars/HearthTest-8be4df61-93ca-11d2-aa0d-00e098032b8c')):
        refused(what, cmd)
    pc.run('umount /run/x')

    pc.type('Sam Test')
    pc.key('ret', 'ret')
    pc.type(PASSWORD)
    pc.key('ret')
    pc.type(PASSWORD)
    time.sleep(1)
    pc.key('ret')
    must(pc, 'signed up, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 200), pc.run('tail -20 /run/log/login.log')[0])
    time.sleep(12)
    # (the desktop's name: Brackhorn's own asks nothing at the first start; the one from before asks two things)
    new = pc.run('pgrep -x brackhorn')[1] == 0
    if new:
        pc.picture('hearth-scratch-own-desktop')
        check('Brackhorn\'s own desktop is on the screen', pc.shows('Type here to search'), pc.words[:300])
    else:
        pc.first_question()
        pc.other_questions()
    me = pc.run('sed -n "s/^\\([^:]*\\):x:1000:.*/\\1/p" /etc/passwd')[0]
    d = table(pc)
    check('all seven drives with files are there, read-only, and it says why', len(d) == 7 and all(x['readOnly'] and x['why'] == STICK for x in d.values()), d)
    nothing_started(pc)
    only_whats_needed(pc)
    # What a PC keeps besides its drives: its own clock, its power mode, a handheld's buttons.
    end = time.time() + 240
    while time.time() < end and not (clocks(pc) and abs(clocks(pc)[0]) < 5):
        time.sleep(5)
    c = clocks(pc)
    check('the running clock is right, from the internet', c and abs(c[0]) < 5, (c, pc.run('timedatectl; tail -20 /run/log/system.log')[0]))
    own_clock(pc, 'and')
    check('ntp-daemon, which has the kernel copy the time to it, isn\'t running', pc.run('pgrep -x ntp-daemon')[1] == 1)
    check('no power mode was set by itself', pc.run('[ ! -e /run/hearth/power-before ] && [ ! -e /run/hearth/power-picked ]')[1] == 0, pc.run('head /run/hearth/power-*')[0])
    t = pc.run('timeout 20 /usr/lib/hearth/handheld-start --anyway; pgrep -f /bin/hhd')
    check('Handheld Daemon doesn\'t start, on a handheld either', 'running from the USB stick' in t[0] and t[1] == 1, t)
    check('two with the same number have a letter and a folder each', len({x['path'] for x in d.values()}) == 7 and len([x for x in d.values() if x['fs'] == 'ntfs3']) == 2, d)
    # Every file on them read, as the person would, and written to, as nobody can.
    t = pc.run('for d in /run/media/%s/*; do find $d -type f -exec cat {} + > /dev/null 2>&1; ls -laR $d > /dev/null; touch $d/new && echo "WROTE $d"; rm -rf $d/hello.txt; [ -e $d/hello.txt ] || echo "GONE $d"; done; sync' % me, 120)
    check('files on them can be read, not written or deleted', 'WROTE' not in t[0] and 'GONE' not in t[0], t[0])
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/%s; for v in PATH WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_DATA_DIRS LANG; do x=$(tr "\\0" "\\n" < /proc/$(pgrep -x "quickshell|brackhorn" | head -1)/environ | grep "^$v="); [ -z "$x" ] || export "$x"; done; ' % me
    if new:     # (its screen, by its place: what it starts is told, it itself wasn't)
        e += 'export WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -xE "wayland-[0-9]+" | head -1); '
    as_me = lambda c: "timeout -k 3 50 su -s /bin/sh -c '%s' %s" % ((e + c).replace("'", "'\\''"), me)
    # Hearth's own services (parity/services.list): the ones that write, swap, trim or check stay off here, asked for by hand too.
    quiet = [l.split()[1] for l in pc.run('grep "^stick " /usr/share/hearth/checks/services.list')[0].splitlines()]
    if check('the list of services that stay off here is in the system', len(quiet) > 10, quiet):
        t = pc.run('for u in %s; do if [ -e /usr/lib/systemd/system/$u ]; then echo "$u $(systemctl is-active $u)"; systemctl start $u; sleep 0.5; echo "$u $(systemctl is-active $u) $(systemctl is-failed $u)"; fi; done; hearth-diskguard status 2>/dev/null; '
                   'python3 /usr/libexec/nimbus/hearth-memory swapfile 1; ls /var/lib/swap /var/lib/hearth/space-reserve 2>&1' % ' '.join(quiet), 120)[0] + '\n'
        t += pc.run(as_me('for u in %s; do if [ -e /usr/lib/systemd/user/$u ]; then echo "$u $(systemctl --user is-active $u)"; systemctl --user start $u; sleep 0.5; echo "$u $(systemctl --user is-active $u) $(systemctl --user is-failed $u)"; fi; done' % ' '.join(quiet)), 120)[0]
        said = [l.split() for l in t.splitlines() if '.service ' in l]
        check('and none of them runs from the stick, asked for or not', len(said) == 2 * len(quiet) and all(w[1] == 'inactive' and 'failed' not in w for w in said), t.replace('\n', ' | '))
        check('nor is there a swap file, or room set aside', 'USB stick' in t and 'swapfile' not in pc.run('ls /var/lib/swap')[0] and pc.run('test -e /var/lib/hearth/space-reserve')[1] != 0 and '/swap' not in pc.run('cat /proc/swaps')[0], t)
    # Closed and opened by hand (what Files and Settings do): the same rules.
    for name, x in d.items():
        a = pc.run('udisksctl unmount -b %s' % x['device'])
        b = pc.run('udisksctl mount -b %s; grep %s /proc/self/mountinfo' % (x['device'], x['device']))
        check('%s closed and opened again by hand: read-only' % name, a[1] == 0 and re.search(r' ro,', b[0]) and not re.search(r' - \S+ \S+ rw', b[0]), (a, b))
    pc.key('esc')
    pc.run(as_me('setsid /usr/bin/hearth-files-app "%s" >/tmp/files.log 2>&1 &' % d.get('GAMES', {}).get('path', '')))
    time.sleep(12)
    pc.picture('hearth-scratch-own-files', close=True)
    check('nothing says the stick is full: it isn\'t', 'full' not in pc.words.lower().split() and 'nearly' not in pc.words.lower(), pc.words[:1500])
    check('Files has the drive open and says it\'s read-only, and why', pc.shows('hello') and pc.shows('read-only') and pc.shows('running from the USB'), pc.words[:1500])

    for n in (1, 2):
        pc.run('(sleep 1; loginctl suspend) &')
        end, slept = time.time() + 60, False
        while time.time() < end and not slept:
            slept = 'suspended' in pc.monitor('info status', 0.4)
            time.sleep(0.5)
        check('sleep %d: it sleeps' % n, slept)
        time.sleep(3)
        pc.monitor('system_wakeup')
        time.sleep(6)
        must(pc, 'and wakes up', pc.until('true', 60) or pc.listen())
        check('the drives are still locked', pc.run('cat /sys/block/nvme0n1/ro /sys/block/%s/ro | tr -d "\\n"' % disk)[0] == '11')
    t = pc.run('dmesg | grep -iE "write to read-only|recovery|replay"')[0]
    check('the kernel never tried to write to one', 'write to read-only' not in t, t)
    # The outside drive falls off and comes back (a cable, a sleep): it's a new one to the kernel, and is locked again.
    pc.monitor('device_del outside', 1)
    check('the outside drive is gone from Files\' list', pc.until('! grep -q OUTSIDE /run/hearth/drives.json', 20))
    pc.monitor('drive_add 0 file=outside.img,format=raw,if=none,id=o2,cache=writethrough', 1)
    pc.monitor('device_add usb-storage,bus=xhci.0,drive=o2,id=outside2,serial=OUTSIDE', 1)
    pc.until('grep -q OUTSIDE /run/hearth/drives.json', 20)
    x = table(pc).get('OUTSIDE', {})
    check('plugged in again it\'s still read-only', x and x['readOnly'] and x['why'] == STICK, x)
    # An inside one that's found late.
    pc.monitor('drive_add 0 file=hot.img,format=raw,if=none,id=n2,cache=writethrough', 1)
    pc.monitor('device_add nvme,bus=slot1,drive=n2,serial=LATENVME,id=late', 1)
    pc.until('grep -q HOT /run/hearth/drives.json', 30)
    x = table(pc).get('HOT', {})
    check('an NVMe drive that shows up late is locked', x and x['readOnly'] and pc.run('dd if=/dev/zero of=%s bs=4096 count=1 conv=fsync' % x['device'])[1] != 0, x or pc.run('dmesg | tail -15')[0])
    # And a stick that wasn't there before.
    open('later.img', 'wb').truncate(64 << 20)
    subprocess.run(['mkfs.vfat', '-n', 'LATER', 'later.img'], check=True, stdout=subprocess.DEVNULL)
    pc.monitor('drive_add 0 file=later.img,format=raw,if=none,id=u2', 1)
    pc.monitor('device_add usb-storage,bus=xhci.0,drive=u2,id=later,removable=on', 1)
    pc.until('grep -q LATER /run/hearth/drives.json', 20)
    x = table(pc).get('LATER', {})
    check('a stick plugged in for the first time is read-only too', x and x['readOnly'] and pc.run('echo hi > %s/hi.txt' % x['path'])[1] != 0, x)
    # A mirror over two drives (Home server's, or another Linux's): not put together from the stick, not even to look.
    halves = ['mirror1.img', 'mirror2.img']
    for f in halves:
        open(f, 'wb').truncate(300 << 20)
    subprocess.run(['mkfs.btrfs', '-q', '-L', 'MIRROR', '-d', 'raid1', '-m', 'raid1'] + halves, check=True, stdout=subprocess.DEVNULL)
    was = [hashlib.sha256(open(f, 'rb').read()).hexdigest() for f in halves]
    for i, f in enumerate(halves):
        pc.monitor('drive_add 0 file=%s,format=raw,if=none,id=m%d,cache=writethrough' % (f, i), 1)
        pc.monitor('device_add usb-storage,bus=xhci.0,drive=m%d,id=mirror%d' % (i, i), 1)
    check('both halves of a mirror are there', pc.until('[ $(blkid -t LABEL=MIRROR -o device | wc -l) = 2 ]', 30), pc.run('blkid; tail -5 /run/log/drives.log')[0])
    time.sleep(12)
    t = pc.run('grep -c btrfs /proc/mounts; cat /run/hearth/drives.json; tail -12 /run/log/drives.log')[0]
    check('it isn\'t put together, and the log says why', 'MIRROR' not in json.dumps(drives(pc)) and 'belong together' in t and pc.run('for d in $(blkid -t LABEL=MIRROR -o device); do grep "^$d " /proc/mounts; done')[0] == '', t[-900:])
    for i in range(2):
        pc.monitor('device_del mirror%d' % i, 1)
    time.sleep(2)
    check('and not a byte of it changed', was == [hashlib.sha256(open(f, 'rb').read()).hexdigest() for f in halves])
    hunt(pc, other)
    own_clock(pc, 'after two sleeps, before it turns off')
    pc.run('for d in /run/media/%s/*; do fuser -k $d; done 2>/dev/null; pkill -f hearth-files-app' % me)
    off(pc)
    finish(pc)


def out(how):
    """The ways out that aren't turning it off: the power cut while its drives are read (what's done with a black screen), and the kernel
    crashing. The PC keeps nothing of it, in its own settings neither."""
    img, nvme, sata, vars_ = A
    pc = Pc(how, stick(img, vars_) + own(nvme, sata), [], gl=False, memory=4096, typed=True)
    pick(pc, 1, 'Try Hearth OS from this USB stick')
    must(pc, 'it starts', pc.listen(), pc.console()[-3000:])
    must(pc, 'the first page is there', pc.until('[ -e /run/hearth/started-ok ]', 200))
    must(pc, 'its drives are open', pc.until('[ $(grep -c device /run/hearth/drives.json) = 7 ]', 60), pc.run('cat /run/hearth/drives.json')[0])
    if how == 'cut':
        pc.sh.sendall(b'(while :; do cat /run/media/*/*/hello.txt /run/media/*/*/Photos/*; done) >/dev/null 2>&1 &\n')
        time.sleep(3)
        pc.p.kill()
        pc.p.wait()
        finish(pc)
    pc.sh.sendall(b'sync; echo c > /proc/sysrq-trigger\n')
    try:
        pc.p.wait(90)
    except subprocess.TimeoutExpired:
        pass
    check('its kernel crashed, and the PC started again', 'Kernel panic' in pc.console() and pc.p.poll() is not None, pc.console()[-1500:])
    finish(pc)


def safe():
    """The way out of a black screen: safe graphics, with only the screen the firmware set up."""
    img, nvme, sata, vars_ = A
    pc = Pc('safe', stick(img, vars_) + own(nvme, sata), [], gl=False, memory=4096, typed=True, plain=True)
    pick(pc, 3, 'Try it with safe graphics')
    must(pc, 'it starts', pc.listen(), pc.console()[-3000:])
    line = pc.run('cat /proc/cmdline')[0]
    check('its whole start line', all(w in line.split() for w in ('hearth.stick=1', 'hearth.safe=1', 'nomodeset', 'pstore.backend=none', 'efi_pstore.pstore_disable=1')) and 'hearth.installer=1' not in line, line)
    must(pc, 'the first page comes with safe graphics', pc.until('[ -e /run/hearth/started-ok ]', 200), pc.run('tail -30 /run/log/login.log; tail -20 /run/log/greeter.log')[0])
    check('without any driver of the graphics card\'s', pc.run('ls -d /sys/class/drm/card[0-9]/device/driver | xargs -n1 readlink')[0].endswith('simple-framebuffer') and 'processor' in pc.run('cat /run/hearth/graphics.env')[0], pc.run('ls -l /sys/class/drm; cat /run/hearth/graphics.env')[0])
    check('and can be seen', pc.picture('hearth-scratch-own-safe') > 8)
    time.sleep(4)
    pc.type('Sam Test')
    pc.key('ret', 'ret')
    pc.type(PASSWORD)
    pc.key('ret')
    pc.type(PASSWORD)
    time.sleep(1)
    pc.key('ret')
    if not check('the desktop too', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 240), pc.run('tail -20 /run/log/login.log; tail -20 /run/log/greeter.log')[0]):
        # (once the first page said the name was missing though it was there: is pressing it again the way out? The part stays wrong all the same.)
        pc.picture('hearth-scratch-own-safe-first-press')
        pc.key('ret')
        check('and pressing it again gets there', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 240), pc.run('tail -20 /run/log/greeter.log')[0])
    time.sleep(10)
    check('and can be seen', pc.picture('hearth-scratch-own-safe-desktop') > 8)
    off(pc)
    finish(pc)


def stopped():
    """A drive that can't be locked (pretended, by the stick's start line): Hearth says so and turns the PC off, nothing opened."""
    img, nvme, sata, vars_ = A
    pc = Pc('stopped', stick(img, vars_) + own(nvme, sata), [], gl=False, memory=4096, typed=True, plain=True)
    pick(pc, 1, 'Try Hearth OS from this USB stick')
    must(pc, 'it stops', pc.said('STOPPED:', 90), pc.console()[-3000:])
    time.sleep(5)
    pc.picture('hearth-scratch-own-stopped')
    check('it says why on the screen', pc.shows('keep this PC', 'Nothing on this PC'), pc.words[:500])
    check('nothing went on', 'your files are on' not in pc.console())
    try:
        pc.p.wait(150)
    except subprocess.TimeoutExpired:
        pass
    check('it turns itself off', pc.p.poll() is not None)
    finish(pc)


def menu():
    img, nvme, sata, vars_ = A
    pc = Pc('menu1', stick(img, vars_) + own(nvme, sata), [], gl=False, memory=1024, typed=True, plain=True)
    must(pc, 'the stick asks what should start, with nothing held', pc.said('Starting by itself in', 90))
    t = pc.console()
    say(repr(t[-1500:]))
    check('it says what there is', all(x in t for x in ('Install Hearth OS', 'Try Hearth OS from this USB stick (nothing is installed)', 'Repair the Hearth OS on this PC (your files stay)', 'Try it with safe graphics', 'Windows', 'Turn off')))
    lines = ('Install Hearth OS', 'Try Hearth OS from this', 'Repair the Hearth OS on this PC', 'Try it with safe graphics (if the screen stays black)', 'Install with safe graphics (if the screen stays black)', 'Windows', "This computer's firmware (BIOS) settings", 'Turn off')
    at = [t.find(x) for x in lines]
    check('in this order: ' + ', '.join(x.split(' (')[0] for x in lines), -1 not in at and at == sorted(at), at)
    check('with a word on how to use it', 'Hearth OS: what should start?' in t and 'Up and Down to choose, Enter to start.' in t)
    time.sleep(1.5)
    pc.serial('\x1b[B')
    pc.said('picked:', 20)
    check('once a key was pressed it waits', 'picked:' not in pc.console())
    pc.serial('\x1b[B')
    time.sleep(1)
    pc.picture('hearth-scratch-start-menu')
    pc.serial('\x1b[A')
    time.sleep(0.6)
    pc.serial('\x1b[A')
    time.sleep(0.6)
    pc.serial('\x1b[A')
    time.sleep(0.6)
    pc.serial('\r')
    must(pc, 'Turn off is the last one', pc.said('picked: Turn off', 20))
    pc.p.wait(60)
    for downs, name, line in ((0, 'Install Hearth OS', 'hearth.installer=1'), (1, 'Try Hearth OS from this USB stick', ''), (2, 'Repair the Hearth OS on this PC (your files stay)', 'hearth.recovery=1'), (3, 'Try it with safe graphics', 'nomodeset hearth.safe=1')):
        pc = Pc('menu2', stick(img, vars_) + own(nvme, sata), [], gl=False, memory=1024, typed=True, plain=True)
        must(pc, 'it asks again', pc.said('Starting by itself in', 90))
        time.sleep(1)
        for _ in range(downs):
            pc.serial('\x1b[B')
            time.sleep(0.6)
        if downs:
            pc.serial('\r')
        must(pc, '%s: %s' % ('picked' if downs else 'left alone', name), pc.said('picked: ' + name, 40))
        pc.said('hearth.stick=1', 30)
        t = ''.join(l for l in pc.console().split('\n') if 'starting slot a' in l)
        check('with the right start line', 'hearth.slot=a' in t and 'hearth.stick=1' in t and (line in t if line else 'installer' not in t and 'safe' not in t and 'recovery' not in t), t)
        pc.p.kill()
        pc.p.wait()
    finish(deaf())


def deaf():
    """A serial line that nobody reads: it goes on all the same (it used to stop there and turn the PC off)."""
    img, nvme, sata, vars_ = A
    for nobody in (False, True):
        pc = Pc('deaf%d' % nobody, stick(img, vars_) + own(nvme, sata), [], gl=False, memory=1024, typed=True, deaf=nobody)
        begun = time.time()
        if nobody:
            while time.time() - begun < 60 and pc.p.poll() is None:
                time.sleep(0.5)
        else:
            pc.said('(only listened to)', 40)
        say('the serial line %s: after %d s QEMU is %s; hearth-boot %s' % ('nobody reads' if nobody else 'read', time.time() - begun, 'still going' if pc.p.poll() is None else 'gone', 'spoke' if "Hearth's boot loader" in pc.console() else 'said nothing that was kept'))
        say(repr(open('console-%s.log' % pc.tag, errors='replace').read()[-1200:]))
        check('it goes on with a serial line %s' % ('that stands still' if nobody else 'that works'), pc.p.poll() is None)
        pc.p.kill()
        pc.p.wait()
    return pc


def install():
    img, nvme, sata, vars_, target = A
    pc = Pc('put', stick(img, vars_) + own(nvme, sata) + ['-drive', 'file=%s,format=raw,if=none,id=t,discard=unmap' % target, '-device', 'virtio-blk-pci,drive=t,serial=TARGET'], [], gl=False, memory=4096, typed=True)
    must(pc, 'the stick asks what should start', pc.said('what should start', 90))
    must(pc, 'left alone, the installer starts by itself', pc.listen() and pc.until('grep -q installer /run/hearth/started-ok', 150), pc.console()[-3000:])
    line = pc.run('cat /proc/cmdline')[0]
    check('its whole start line', all(w in line.split() for w in ('hearth.stick=1', 'hearth.installer=1', 'pstore.backend=none', 'efi_pstore.pstore_disable=1')), line)
    check('nothing was picked for them but installing', 'picked: Install Hearth OS' in pc.console())
    check('no drive is open while it asks', pc.run('grep /run/media/ /proc/self/mountinfo')[1] != 0)
    got = json.loads(pc.run('hearth-install disks')[0])
    own_ = {x['dev'] for x in got['disks'] if not x['live']}
    say('drives it offers: ' + ', '.join(sorted(own_)))
    check('every drive can be picked', len(own_) == 3 and '/dev/vda' in own_ and '/dev/nvme0n1' in own_, own_)
    check('all of them are locked until one is', pc.run('for d in %s; do cat /sys/block/$d/ro; done | sort -u | tr -d "\\n"' % ' '.join(x[5:] for x in own_))[0] == '1')
    plan = {'mode': 'whole', 'disk': '/dev/vda', 'id': [x['id'] for x in got['disks'] if x['dev'] == '/dev/vda'][0], 'user': {'name': 'sam', 'full': 'Sam', 'password': PASSWORD}, 'hostname': 'sams-pc', 'timezone': 'America/Chicago', 'keyboard': {'layout': 'us'}, 'signin': 'start'}
    others = ' '.join(x[5:] for x in own_ if x != '/dev/vda')
    pc.run("cat > /run/plan.json <<'E'\n%s\nE\nsed 's/|TARGET|/|ANOTHER|/' /run/plan.json > /run/wrong.json" % json.dumps(plan))
    t = pc.run('hearth-install run < /run/wrong.json; cat /sys/block/vda/ro')
    check('a plan for another drive unlocks nothing', "isn't the one you picked" in t[0] and t[0].endswith('1'), t)
    t = pc.run('(while :; do for d in %s; do cat /sys/block/$d/ro; done; cat /sys/block/vda/ro | sed s/^/T/; sleep 0.5; done > /run/seen) & w=$!; hearth-install run < /run/plan.json | tail -3; kill $w; sort /run/seen | uniq -c' % others, 900)
    check('it installs', '"disk":"/dev/vda"' in t[0], t[0][-1500:])
    check('its start-up entry is in the PC\'s list', '"entry":true' in t[0], t[0][-800:])
    check('the picked drive was unlocked, and the others never were', re.search(r'\d T0', t[0]) and not re.search(r'\d 0$', t[0], re.M), t[0][-400:])
    check('and it\'s locked again after', pc.run('cat /sys/block/vda/ro')[0] == '1')
    off(pc)
    finish(pc)


def installed():
    out, data, nvme, sata = A
    line = 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1 hearth.desktop=before'
    # (the system is all in this PC's memory: pc.py measures it and gives it enough)
    start = lambda tag, n, s: Pc(tag, ['-kernel', out + '/bzImage', '-initrd', out + '/initramfs.cpio.gz', '-append', line, '-no-reboot'] + own(n, s), [data], gl=False, memory=6144, typed=True)
    pc = start('own1', nvme, sata)
    must(pc, 'it starts', pc.listen(), pc.console()[-3000:])
    pc.until('[ $(grep -c device /run/hearth/drives.json) = 6 ]', 60)
    d = table(pc)
    nothing_started(pc)
    ntfs = [x for x in drives(pc) if x['fs'] == 'ntfs3']
    check('Windows is asleep: both of its drives are read-only', len(ntfs) == 2 and all(x['readOnly'] and 'Windows is asleep' in x['why'] for x in ntfs), ntfs)
    for n in ('LINUX', 'BTRFS'):
        check('%s, which wasn\'t closed: read-only, its journal left alone' % n, n in d and d[n]['readOnly'] and "another system didn't close it" in d[n]['why'], d.get(n))
    free = [x for x in drives(pc) if x['name'] == 'GAMES' or x['fs'] == 'exfat']
    check('GAMES and the shared drive, closed properly: can be written to', len(free) == 2 and not any(x['readOnly'] for x in free), d)
    # The power goes while GAMES is being written to: it's Hearth's own to put right.
    if 'GAMES' in d:
        pc.run('echo one > %s/kept.txt; sync; (while :; do date >> %s/busy.txt; sync; done) & sleep 3' % (d['GAMES']['path'], d['GAMES']['path']))
    pc.p.kill()
    pc.p.wait()
    pc = start('own2', None, sata)
    must(pc, 'it starts after the power went', pc.listen(), pc.console()[-3000:])
    pc.until('[ $(grep -c device /run/hearth/drives.json) = 3 ]', 60)
    d = table(pc)
    x = d.get('GAMES')
    check('GAMES, which Hearth itself had open, can be written to again', x and not x['readOnly'] and pc.run('cat %s/kept.txt' % x['path'])[0] == 'one', x)
    ntfs = [x for x in drives(pc) if x['fs'] == 'ntfs3']
    check('without a sleeping Windows, its other drive can be written to', len(ntfs) == 1 and not ntfs[0]['readOnly'] and pc.run('echo hi > %s/hi.txt && sync' % ntfs[0]['path'])[1] == 0, ntfs)
    off(pc)
    finish(pc)


{'control': control, 'settle': settle, 'cut': lambda: out('cut'), 'crash': lambda: out('crash'), 'safe': safe, 'stopped': stopped, 'menu': menu, 'deaf': lambda: finish(deaf()), 'stick': try_stick, 'install': install, 'installed': installed}[HOW]()
