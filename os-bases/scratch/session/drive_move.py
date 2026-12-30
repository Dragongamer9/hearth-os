#!/usr/bin/env python3
"""The look at Hearth OS on Debian and the move, from the USB stick, the way a person does it (docs/mockups/move-from-debian/2-the-look.png): with a
controller alone it's put beside, both start as the page says, and with a finger alone it's taken out again (tests.d/90-look-by-hand.sh).

  drive_move.py pad|touch STICK DRIVE FIRMWARE_SETTINGS HANDS PASSWORD"""
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from by_hand import Installer  # noqa: E402
from pc import Pc, check, fails, say  # noqa: E402

HOW, STICK, DRIVE, VARS, HANDS, PASSWORD = sys.argv[1:7]
SIZE = {'pad': (1280, 800), 'touch': (1920, 1080)}[HOW]
FIRMWARE = ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS, '-no-reboot',
            # (the PC's own drive stays at its place on the board, with the stick in or out: the firmware's list goes by it)
            '-drive', 'file=%s,format=raw,if=none,id=own,discard=unmap' % DRIVE, '-device', 'virtio-blk-pci,drive=own,addr=0x10']


def end(pc):
    if pc.p.poll() is None:
        pc.p.kill()
        pc.p.wait()
    print('drive_move %s: %s' % (HOW, 'everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def firmware(when):
    """The PC's own start-up list, as it is on the board now."""
    t = subprocess.run(['virt-fw-vars', '--input', VARS, '--print', '--verbose'], capture_output=True, text=True)
    say('the firmware\'s list %s: %s' % (when, ' | '.join(re.sub(r'\s+', ' ', l) for l in (t.stdout + t.stderr).split('\n') if re.search(r'Boot(Order|Next|\d{4})', l))[:1500]))


def must(pc, what, good, more=''):
    if not check(what, good, more):
        pc.picture('hearth-scratch-look-%s-stuck' % HOW)
        say(pc.run('grep -v "^stop " /run/log/installer.log | tail -n 25; hearth-move look | head -c 1500')[0])
        end(pc)


def off(pc, what):
    try:
        pc.p.wait(120)
        check(what, True)
    except Exception:
        check(what, False)
        end(pc)


if HOW == 'touch':     # (the stick again, on a PC with a list of its own: picked in its start menu)
    subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), '../install/test/pick-stick.py'), VARS, STICK], check=True)
pc = Pc('look-' + HOW, FIRMWARE + ['-global', 'virtio-gpu-device.xres=%d' % SIZE[0], '-global', 'virtio-gpu-device.yres=%d' % SIZE[1]], [STICK, HANDS], gl=False, memory=4096)
if not check('the stick starts', pc.listen()):
    end(pc)
must(pc, 'the installer is on the screen', pc.until('grep -q installer /run/hearth/started-ok', 120))
t = pc.run('cp /dev/vdb /run/hands && chmod 755 /run/hands && mkfifo /run/hands.in && { /run/hands %s < /run/hands.in > /run/hands.out 2>&1 & exec 9> /run/hands.in; sleep 2; cat /run/hands.out; }' % HOW)[0]
must(pc, 'the pretend %s is plugged in' % HOW, 'ready' in t, t)
app = Installer(pc, HOW)
must(pc, 'the installer starts on Welcome', app.wait('welcome', 30), app.at)
app.settle(4)
app.do('next')
must(pc, 'the look at this PC comes next, not the installing', app.wait('look', 15), app.at)
for _ in range(60):
    app.settle(2)
    if 'beside' in app.here:
        break
    time.sleep(1)
must(pc, 'it says what a move would be', 'beside' in app.here, ' '.join(app.here))
check('it knows how big the screen is', app.size == SIZE, app.size)
time.sleep(1.5)
pc.picture('hearth-scratch-look-' + HOW)
if HOW == 'pad':
    check('this PC is ready, with sam and the PC\'s own drive on the page', pc.shows('ready for the new Hearth') and pc.shows('Sam', 'sam'), pc.words[:400])
    check('Put the new Hearth beside it is marked', app.focus == 'beside', app.focus)
    app.everything('the look')
    app.do('notnow')
    check('Not now goes on to the ordinary install', app.wait('wifi'), app.at)
    app.back()
    check('and back', app.wait('welcome'), app.at)
    app.do('next')
    must(pc, 'the look is there again', app.wait('look', 15) and 'beside' in app.here, app.at)
    app.do('beside')
    must(pc, 'putting it beside asks first', app.wait('look+box', 8), app.at)
    check('with Cancel marked: pressing on changes nothing', app.focus == 'm-cancel', app.focus)
    pc.picture('hearth-scratch-look-pad-sure')
    app.do('m-cancel')
    check('Cancel stays', app.wait('look', 5) and pc.run('grep -c "^stage" /run/log/installer.log')[0].strip() in ('', '0'), app.at)
    app.do('beside')
    app.wait('look+box', 8)
    app.do('m-ok')
else:
    check('the new Hearth is there already, says the page', 'takeout' in app.here and pc.shows('already'), ' '.join(app.here))
    app.do('takeout')
    must(pc, 'taking it out asks first', app.wait('look+box', 8), app.at)
    app.do('m-cancel')
    check('Cancel stays', app.wait('look', 5) and pc.run('grep -c "^stage" /run/log/installer.log')[0].strip() in ('', '0'), app.at)
    app.do('takeout')
    app.wait('look+box', 8)
    app.do('m-ok')
must(pc, 'it goes on by itself', app.wait('install', 10) or app.at == 'done', app.at)
time.sleep(5)
pc.picture('hearth-scratch-look-%s-going' % HOW)
must(pc, 'and it ends well', app.wait('done', 1200), app.at)
pc.picture('hearth-scratch-look-%s-done' % HOW)
app.everything('Done')
app.do('restart')
off(pc, 'Restart now restarts')
firmware('after it')
if HOW == 'pad':
    # the stick is out: the new Hearth once, as the page said, then Debian again
    pc = Pc('look-new', FIRMWARE, [], gl=False, memory=6144)     # (a card QEMU itself has a picture of: nothing in there answers a test)
    time.sleep(60)
    for _ in range(12):
        time.sleep(8)
        if pc.picture('hearth-scratch-look-new') > 8 and pc.shows('Password'):
            break
    check('the new Hearth starts once, up to its sign-in, with Sam on it', pc.shows('Sam Smith', 'Sam'), pc.words[:300])
    pc.p.kill()
    pc.p.wait()
    firmware('after the new Hearth')
pc = Pc('look-debian', FIRMWARE, [], gl=False, memory=2048)
check('Hearth OS on Debian starts by itself after that, every file as it was' if HOW == 'pad' else 'Hearth OS on Debian is what starts, every file as it was', pc.said('DEBIAN-STARTED', 200), ' / '.join(l.strip() for l in pc.console().split('\n') if 'Bds' in l or 'debian' in l)[:900])
end(pc)
