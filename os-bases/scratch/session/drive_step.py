#!/usr/bin/env python3
"""The one start that moves a PC without a USB stick (step/), with nobody touching it: its screen, the move, and Brackhorn after it (tests.d/99-update-itself.sh).
  drive_step.py DRIVE FIRMWARE_SETTINGS MEMORY"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DRIVE, VARS, MEMORY = sys.argv[1:4]
FIRMWARE = ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS, '-no-reboot',
            '-drive', 'file=%s,format=raw,if=none,id=own,discard=unmap' % DRIVE, '-device', 'virtio-blk-pci,drive=own,addr=0x10']


def end(pc):
    if pc.p.poll() is None:
        pc.p.kill()
        pc.p.wait()
    print('drive_step: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def must(pc, what, good, more=''):
    if not check(what, good, more):
        pc.picture('hearth-scratch-step-stuck')
        say(pc.run('tail -n 25 /run/log/installer.log; dmesg | grep -a brackhorn-step | tail -5')[0])
        end(pc)


pc = Pc('step', FIRMWARE + ['-global', 'virtio-gpu-device.xres=1920', '-global', 'virtio-gpu-device.yres=1080'], [], gl=False, memory=int(MEMORY))
must(pc, 'the setup starts from the PC\'s own drive', pc.listen())
t = pc.run('grep -c hearth.step=1 /proc/cmdline; grep " / " /proc/self/mounts | head -1')[0]
must(pc, 'it runs from memory', '/dev/loop' in t, t)
must(pc, 'its own screen is there', pc.until('grep -q installer /run/hearth/started-ok', 120))
must(pc, 'it begins by itself', pc.until('grep -q "^at install" /run/log/installer.log', 60))
time.sleep(8)
pc.picture('hearth-scratch-step-going')
check('it says what it does, as on the board', pc.shows('Setting up Brackhorn') and pc.shows('files'), pc.words[:300])
done = False
try:
    pc.p.wait(1500)
    done = True
except Exception:
    pass
must(pc, 'it ends by restarting, with nobody touching it', done)
pc = Pc('step-new', FIRMWARE + ['-global', 'virtio-gpu-device.xres=1920', '-global', 'virtio-gpu-device.yres=1080'], [], gl=False, memory=6144)
must(pc, 'Brackhorn starts after it', pc.listen())
t = pc.run('hearth-move status; cat /home/sam/Documents/letter')[0]
check('beside Hearth OS, which still goes first, with the same files', '"beside":true' in t and '"first":false' in t and 'Dear Mom' in t, t[:400])
check('it gets to the screen', pc.until('test -s /run/hearth/started-ok', 180))
time.sleep(5)
pc.picture('hearth-scratch-step-after')
pc.run('sync; poweroff &')
try:
    pc.p.wait(60)
except Exception:
    pass
end(pc)
