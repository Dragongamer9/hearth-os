#!/usr/bin/env python3
"""Is the picture there again after sleeping, and after the screen was unplugged and put back (a TV switched off and on)?
Each by itself, on Firebox and on stock labwc, on two virtual graphics cards:
  std     keeps its memory while the PC sleeps, as a real card does: here everything has to be there again.
  virtio  is emptied when the PC sleeps, and Linux's driver only fills it again after hibernating (virtgpu_freeze and virtgpu_restore):
          black after sleeping there is said, not counted, as long as std comes back with the same window manager. Unplugging counts on both.
    screen_back.py DISK FIRMWARE_SETTINGS CARD (std|virtio)"""
import os
import random
import string
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, CARD = sys.argv[1:4]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))
ME = 'chris'
CONF = '/home/%s/.config/nimbus/session.conf' % ME
pc = Pc('back-' + CARD, ['-global', 'ICH9-LPC.disable_s3=0', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd',
                         '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=6144, plain=CARD == 'std')


def finish():
    if pc.p.poll() is None:
        if fails:
            print(pc.run('tail -n 60 /home/%s/.local/share/nimbus/session.log; tail -n 40 /home/%s/.local/share/nimbus/firebox.log; dmesg | tail -40' % (ME, ME))[0][-9000:], flush=True)
        pc.p.kill()
    print('screen back on %s: %s' % (CARD, 'everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def as_me(cmd):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/%s; for v in PATH WAYLAND_DISPLAY; do x=$(tr "\\0" "\\n" < /proc/$(pgrep -u %s -x quickshell | head -1)/environ | grep "^$v="); [ -z "$x" ] || export "$x"; done; ' % (ME, ME)
    return "timeout -k 3 40 su -s /bin/sh -c '%s' %s" % ((e + cmd).replace("'", "'\\''"), ME)


def up():
    return pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)


def look(name):
    """What the screen itself shows, as dots. The window manager's own copy (Pc.picture falls back to that) is whole while the screen is
    black: it only counts on virtio, where QEMU has no picture just because the card shows one that was drawn in 3D; when that
    card shows nothing QEMU's picture says so, in one colour."""
    pc.inside = False
    colours = pc.picture(name)
    if pc.inside and CARD != 'virtio':
        say('  (the card gave no picture, only the window manager did: %s is not counted)' % name)
        pc.inside = False
        return 0, b''
    return colours, subprocess.run(['pngtopnm', name + '.png'], capture_output=True).stdout


def differ(a, b):
    """How much of the screen differs between two pictures."""
    return 1.0 if len(a) != len(b) or not a else sum(1 for i in range(0, len(a) - 3, 300) if abs(a[i] - b[i]) > 12) / (len(a) / 300)


def own_copy(name):
    pc.inside = True
    pc.picture(name)
    pc.inside = False
    return subprocess.run(['pngtopnm', name + '.png'], capture_output=True).stdout


def why_still(name):
    """Which of them stands still: the screen, the window manager or Mantel."""
    a, own = look(name + '-screen')[1], own_copy(name + '-own')
    say('  STILL %s: the screen and the window manager\'s own picture differ in %.0f %%' % (name, differ(a, own) * 100))
    said = pc.run(as_me('timeout 8 hearth-mantel-ipc call launcher open; echo code $?'))[0]
    time.sleep(3)
    own2, b = own_copy(name + '-own-open'), look(name + '-screen-open')[1]
    say('  STILL asked itself to open the launcher (%s): its own picture changed %.0f %%, the screen %.0f %%' % (' '.join(said.split()), differ(own, own2) * 100, differ(a, b) * 100))
    pc.run(as_me('timeout 8 hearth-mantel-ipc call launcher close'))
    time.sleep(25)
    a = look(name + '-later')[1]
    pc.key('meta_l')
    time.sleep(3)
    say('  STILL left alone for 25 s, then the key: the screen changed %.0f %%' % (differ(a, look(name + '-later-open')[1]) * 100))
    pc.key('esc')
    say('  STILL Mantel says: ' + ' | '.join(pc.run("cat $(ls -t /home/%s/.local/share/nimbus/*.log | grep -v -e session -e firebox | head -2) | tail -14 | cut -c1-220" % ME)[0].split('\n')))
    time.sleep(1)


def lit(name, limit=20):
    """How many seconds until the desktop is on the screen and alive: the launcher opens there. A card that kept its memory may show
    an old picture that nobody draws any more. None when it stays black or still."""
    t, why = time.time(), 'black'
    while time.time() - t < limit:
        colours, a = look(name)
        if colours > 8:
            took = time.time() - t
            pc.key('meta_l')
            time.sleep(2.5)
            b = look(name + '-launcher')[1]
            pc.key('esc')
            time.sleep(1.5)
            moved = differ(a, b)
            say('  %s: %.0f %% of the screen changed when the launcher opened' % (name, moved * 100))
            if moved > 0.03:
                return took
            why = 'a picture that stands still'
        time.sleep(2)
    say('  %s: %s' % (name, why))
    if why != 'black':
        why_still(name)
    return None


def state():
    t = pc.run(as_me('wlr-randr | grep -E "^[A-Z]|Enabled|current"') + '; for c in /sys/class/drm/card*-*; do echo "$c $(cat $c/status) $(cat $c/enabled) $(cat $c/dpms)"; done; pgrep -xl "firebox|labwc|quickshell"')[0]
    return ' | '.join(' '.join(x.split()) for x in t.split('\n'))[:500]


def screen_is(to):
    """The cable out or in: the driver is told, and so is everyone who listens, as a real card does it."""
    pc.run('for c in /sys/class/drm/card*-*; do echo %s > $c/status; done; for c in /sys/class/drm/card[0-9]; do echo "change 5b0a8c1e-7d2f-4c55-9a51-3f1f0b7c2d10 HOTPLUG=1" > $c/uevent; done; udevadm settle' % to)


def sign_in():
    time.sleep(4)
    pc.type(PASSWORD)
    pc.key('ret')
    ok = up()
    time.sleep(12)
    pc.key('esc')
    return ok


def sign_out():
    pc.run(as_me('nimbus-mode logout'))
    return pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)


def asleep(wm, n):
    """One sleep, and what the screen shows after it; False when it can't go on."""
    pc.run('(sleep 1; loginctl suspend) &')
    end, slept = time.time() + 60, False
    while time.time() < end and not slept:
        slept = 'suspended' in pc.monitor('info status', 0.4)
        time.sleep(0.4)
    check('%s: it sleeps (%d)' % (wm, n), slept)
    time.sleep(2)
    pc.monitor('system_wakeup')
    if not check('%s: it wakes up (%d)' % (wm, n), pc.listen()):
        return False
    if pc.run(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state | grep -q "\\"locked\\":true"'))[1] == 0:
        pc.type(PASSWORD)
        pc.key('ret')
        time.sleep(2)
    t = lit('%s-%s-4-awake-%d' % (CARD, wm, n))
    if CARD == 'std':
        check('%s: the picture is back after sleeping (%d)' % (wm, n), t is not None, state())
    else:
        say('%s: after sleeping on the card that is emptied: %s' % (wm, 'black. ' + state() if t is None else 'the picture is back'))
    if t is None:
        # ways out a person has, the smallest first
        out = pc.run(as_me('wlr-randr | sed -n "s/^\\([A-Za-z0-9-]*\\) .*/\\1/p" | head -1'))[0].strip()
        pc.run(as_me('wlr-randr --output %s --off; sleep 1; wlr-randr --output %s --on' % (out, out)))
        say('  the screen off and on for the window manager: %s' % ('black' if lit('%s-%s-5-offon-%d' % (CARD, wm, n), 8) is None else 'back'))
        screen_is('off')
        time.sleep(3)
        screen_is('on')
        say('  its cable out and in: %s' % ('black' if lit('%s-%s-6-cable-%d' % (CARD, wm, n), 8) is None else 'back'))
        screen_is('detect')
        check('%s: signing out from there' % wm, sign_out())
        time.sleep(4)
        check('%s: signing out from there brings the sign-in page to the screen' % wm, look('%s-%s-7-signout-%d' % (CARD, wm, n))[0] > 8)
        if not check('%s: and in again' % wm, sign_in()):
            return False
        check('%s: signed in again, the desktop is on the screen' % wm, lit('%s-%s-8-signin-%d' % (CARD, wm, n)) is not None, state())
    return True


if not check('it starts from its drive', pc.listen()) or not check('the first page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
    print(open('console-%s.log' % pc.tag, errors='replace').read()[-4000:])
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
time.sleep(40)
pc.key('esc')
pc.run('mkdir -p /run/udev/rules.d; echo \'ACTION=="change", SUBSYSTEM=="drm", ENV{SYNTH_ARG_HOTPLUG}=="1", ENV{HOTPLUG}="1"\' > /run/udev/rules.d/01-test.rules; udevadm control --reload')
# (Firebox asks for a card that draws in 3D: for this test it's let on the one that keeps its memory, drawn in software.)
pc.run("mkdir -p /tmp/fs/class/drm/renderD128; printf '%s\\n' '#!/bin/sh' 'case \"$*\" in *--check-gpu*) echo \"firebox-check: ok\"; exit 0;; esac' 'exec /usr/libexec/hearth/firebox \"$@\"' > /tmp/firebox-soft; chmod 755 /tmp/firebox-soft; chmod -R a+rX /tmp/fs")

for wm in ('firebox', 'labwc'):
    say('---- %s on the %s card' % (wm, CARD))
    lines = ['export HEARTH_FIREBOX=%s' % ('on' if wm == 'firebox' else 'off')]
    if CARD == 'std':
        lines += ['export WLR_RENDERER_ALLOW_SOFTWARE=1'] + (['export FIREBOX_BIN=/tmp/firebox-soft', 'export FIREBOX_SYS=/tmp/fs'] if wm == 'firebox' else [])
    check('%s: signed out' % wm, sign_out())
    pc.run("mkdir -p $(dirname %s); printf '%%s\\n' %s > %s; chown -R %s: /home/%s/.config" % (CONF, ' '.join("'%s'" % x for x in lines), CONF, ME, ME))
    if not check('%s: signed in' % wm, sign_in()):
        break
    if not check('%s is what runs' % wm, pc.run('pgrep -x %s' % wm)[1] == 0, state()):
        pc.run('rm -f %s' % CONF)
        continue
    if not check('%s: there is a picture to begin with' % wm, lit('%s-%s-0-before' % (CARD, wm)) is not None, state()):
        continue

    # ---- sleeping, by itself, before anything else has happened to the screen
    if not asleep(wm, 1):
        break

    # ---- the cable, by itself
    whole = look('%s-%s-0-whole' % (CARD, wm))[1]
    for n in (1, 2):
        screen_is('off')
        time.sleep(3)
        gone = pc.run(as_me('wlr-randr | grep -c "Enabled: yes"'))[0].strip()
        check('%s: it noticed that the screen went (%d)' % (wm, n), gone == '0', state())
        screen_is('on')
        time.sleep(5)
        now = look('%s-%s-%d-same' % (CARD, wm, n))[1]
        same = differ(whole, now)
        check('%s: the whole desktop is there again as it was (%d), %.1f %% of it differs' % (wm, n, same * 100), same < 0.03)
        t = lit('%s-%s-%d-plugged' % (CARD, wm, n))
        check('%s: the picture is back after the screen was unplugged (%d)' % (wm, n), t is not None, state())
        if t is not None:
            say('  back after %.1f s' % t)
    screen_is('detect')
    time.sleep(3)
    check('%s: still there, asked properly' % wm, lit('%s-%s-3-detect' % (CARD, wm)) is not None, state())

    if not asleep(wm, 2):
        break
finish()
