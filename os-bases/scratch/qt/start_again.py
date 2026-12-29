#!/usr/bin/env python3
"""(only on hearth/stick-try) The built system started over and over, each time only until it answers, then off again: how many never do, and what is known of
those.   start_again.py kernel OUT DISK SECOND MINUTES        as store_day's store-home starts (qt/day.py's start(): the same words for QEMU)
        start_again.py stick IMAGE EMPTY_DRIVE VARS MINUTES   the stick by its own firmware and start menu ("Try Hearth OS"), to the sign-in page"""
import os
import re
import shutil
import statistics
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '../session'))
from hand import Hand  # noqa: E402
from pc import Pc, say  # noqa: E402

HOW, MINUTES = sys.argv[1], float(sys.argv[-1])
SIGN_IN = '[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready'


def kernel(tag):
    out, disk, second = sys.argv[2:5]
    for f in (disk, second):       # (as new each time, like the test's own)
        subprocess.run(['cp', '--sparse=always', f + '.new', f], check=True)
    return Hand(tag, ['-no-reboot', '-qmp', 'unix:qmp.sock,server=on,wait=off', '-global', 'ICH9-LPC.disable_s3=0', '-device', 'qemu-xhci,id=x',
                      '-kernel', out + '/bzImage', '-initrd', out + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1'], [disk, second])


def stick(tag):
    image, empty, vars_ = sys.argv[2:5]
    shutil.copyfile('/usr/share/OVMF/OVMF_VARS_4M.fd', vars_)
    # (snapshot: nothing is kept, so every start is the stick's first)
    return Pc(tag, ['-global', 'ICH9-LPC.disable_s3=0', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + vars_,
                    '-device', 'qemu-xhci,id=xhci,p2=8,p3=8', '-drive', 'file=%s,format=raw,if=none,id=n1,snapshot=on' % empty, '-device', 'nvme,serial=PCNVME,drive=n1,bootindex=5',
                    '-drive', 'file=%s,format=raw,if=none,id=u1,snapshot=on' % image, '-device', 'usb-storage,bus=xhci.0,drive=u1,serial=HEARTHSTICK,removable=on,bootindex=0', '-no-reboot'],
              [], memory=6144, typed=True)


def comes(pc):
    """'' when it came all the way, else how far it had to go."""
    if HOW == 'kernel':
        return '' if pc.listen() else 'the shell'
    if not pc.said('what should start', 90):
        pc.silent()
        return 'the start menu'
    pc.said('(only listened to)', 1.5)
    pc.serial('\x1b[B')
    time.sleep(0.6)
    pc.serial('\r')
    if not pc.said('picked: Try Hearth OS from this USB stick', 20):
        pc.silent()
        return 'the pick in the start menu'
    if not pc.listen():
        return 'the shell'
    if not pc.until(SIGN_IN, 200):
        pc.silent()
        say('WRONG start, the sign-in: ' + pc.run('tail -6 /run/log/login.log; tail -6 /run/log/hearth-init.log; ls /run/hearth')[0].replace('\n', ' | ')[-1200:])
        return 'the sign-in page'
    return ''


def more(pc, tag, missing):
    """Slow, or stuck for good? And what the kernel itself says it's doing (SysRq, if this kernel listens to it)."""
    if pc.p.poll() is not None:
        return
    if missing == 'the shell':
        t = time.time()
        say('WRONG start, given another four minutes: %s after %d s' % ('it ANSWERED' if pc.answers() else 'still nothing', time.time() - t))
    r = pc.monitor('info registers -a', 1)
    say('WRONG start, every processor: ' + ' | '.join('%s HLT %s' % x for x in re.findall(r'RIP=([0-9a-f]+).*?HLT=(\d)', r, re.S)))
    was = len(pc.console())
    for k in ('9', 'l', 'w', 'm'):
        pc.monitor('sendkey alt-sysrq-' + k, 1.5)
    say('WRONG start, the kernel asked with SysRq: ' + (' | '.join(x.strip() for x in pc.console()[was:].split('\n') if x.strip())[:3000] or 'nothing'))
    say('WRONG start, the end of its console: ' + ' | '.join(x.strip() for x in pc.console()[:was].split('\n') if x.strip())[-1500:])


end, n, took, lost = time.time() + MINUTES * 60, 0, [], []
while time.time() < end:
    n += 1
    tag = 'again-%s-%s-%d' % (HOW, os.environ.get('MACHINE', '0'), n)
    t = time.time()
    pc = None
    try:
        pc = (kernel if HOW == 'kernel' else stick)(tag)
        missing = comes(pc)
        if missing:
            lost.append('%d (%s)' % (n, missing))
            say('WRONG start, number %d never came to %s' % (n, missing))
            more(pc, tag, missing)
        else:
            took.append(time.time() - t)
    except (Exception, SystemExit) as e:       # (a break in the test is counted by itself, and isn't called a start that failed)
        lost.append('%d (the test itself: %r)' % (n, e))
    finally:
        if pc:
            pc.p.kill()
            pc.p.wait()
        else:
            subprocess.run(['pkill', '-9', 'qemu-system'])
            time.sleep(2)
    if not lost or not lost[-1].startswith('%d (' % n):
        for f in ('console-%s.log' % tag, 'qemu-%s.log' % tag):
            if os.path.exists(f):
                os.remove(f)
    print('SO-FAR %d started, %d not' % (n, len(lost)), flush=True)
s = sorted(took) or [0]
print('STARTS %s: %d started, %d never answered%s; seconds until it did: %.0f at best, %.0f in the middle, %.0f at worst; the slowest five %s' % (
    HOW, n, len(lost), ': ' + ', '.join(lost) if lost else '', s[0], statistics.median(s), s[-1], [round(x) for x in s[-5:]]))
sys.exit(1 if lost or not took else 0)
