#!/usr/bin/env python3
"""Starts a Hearth drive three times and says what took how long (tests.d/77-how-big-how-fast.sh).   how_fast.py HERE MOST_MS"""
import re
import subprocess
import sys
import time

sys.path.insert(0, sys.argv[1] + '/session')
from pc import Pc, check, fails, say  # noqa: E402

all_ = []
for n in (1, 2, 3):
    pc = Pc('fast%d' % n, ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=vars', '-drive', 'file=pc.img,format=raw,if=none,id=d1',
                           '-device', 'nvme,serial=HEARTHDISK,drive=d1'], [], gl=False, memory=4096)
    if not check('start %d: the first page comes' % n, pc.listen() and pc.until('[ -e /run/hearth/started-ok ]', 150)):
        pc.p.kill()
        break
    marks = [(w, int(ms)) for ms, w in re.findall(r'^(\d+) (.+)$', pc.run('cat /run/log/start-times')[0], re.M)]
    say('start %d: %s' % (n, ' · '.join('%s %.1f s' % (w, ms / 1000) for w, ms in marks)))
    last = [ms for w, ms in marks if w.endswith('is on the screen')]
    if check('it wrote down when it was on the screen', last, marks):
        all_.append((last[0], marks))
    pc.run('sync; (sleep 1; poweroff) &')
    try:
        pc.p.wait(60)
    except subprocess.TimeoutExpired:
        check('start %d turns off' % n, False)
        pc.p.kill()
if all_ and not fails:
    # Restarted from inside while nobody reads one of its serial lines: the firmware stands still on it, and hearth-boot stopped there for
    # good (the first-day test's find, Dec 26, 2026: "Failed to write to stdout", over and over).
    pc = Pc('restart', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=vars', '-drive', 'file=pc.img,format=raw,if=none,id=d1',
                        '-device', 'nvme,serial=HEARTHDISK,drive=d1'], [], gl=False, memory=4096)
    if check('it starts once more', pc.listen() and pc.until('[ -e /run/hearth/started-ok ]', 150)):
        was = pc.run('cat /proc/sys/kernel/random/boot_id')[0]
        pc.sh.sendall(b'sync; reboot\n')
        time.sleep(75)      # (not a letter read meanwhile)
        now = pc.run('cat /proc/sys/kernel/random/boot_id')[0] if pc.listen() else ''
        check('restarted with a serial line nobody reads: Hearth comes back', now and now != was and '[PANIC]' not in pc.console(), pc.console()[-600:])
    pc.p.kill()
if all_:
    # the middle one: the first start makes things once, and a build machine has slow moments
    ms, marks = sorted(all_)[len(all_) // 2]
    check('on the screen within %d s' % (int(sys.argv[2]) / 1000), ms < int(sys.argv[2]), ms)
    with open('said', 'w') as f:
        f.write('on the screen after %.1f s (%s)' % (ms / 1000, ', '.join('%s %.1f' % (w, m / 1000) for w, m in marks)))
sys.exit(1 if fails or not all_ else 0)
