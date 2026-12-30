#!/usr/bin/env python3
"""Is the picture there again after sleeping, and after the screen was unplugged and put back (a TV switched off and on)?
Each by itself, on Firebox and on stock labwc, on two virtual graphics cards:
  std     keeps its memory while the PC sleeps, as a real card does: here everything has to be there again.
  virtio  is emptied when the PC sleeps, and Linux's driver only fills it again after hibernating (virtgpu_freeze and virtgpu_restore):
          black after sleeping there is said, not counted, as long as std comes back with the same window manager. Unplugging counts on both.
With `windows` as the last word: Mantel's own windows, each up while the screen goes (the menu, notifications, the keyboard, a password
question, the lock screen…), gone for seconds and for minutes, back with another resolution, ten times in a row, and out with keys alone.
    screen_back.py DISK FIRMWARE_SETTINGS CARD (std|virtio) [windows]"""
import os
import json
import random
import re
import string
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, CARD = sys.argv[1:4]
WINDOWS = sys.argv[4:] == ['windows']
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
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/%s; for v in PATH WAYLAND_DISPLAY; do x=$(tr "\\0" "\\n" < /proc/$(pgrep -u %s -x quickshell | head -1)/environ | grep "^$v="); [ -z "$x" ] || export "$x"; done; ' % (ME, ME)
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


def ipc(words):
    return pc.run(as_me('LC_ALL=C.UTF-8 timeout 8 hearth-mantel-ipc call ' + words + ' 2>/dev/null'))[0].strip()


def menu_open():
    return '"launcher":{"shown":true' in ipc('focus state').replace(' ', '')


def esc(name):
    """Esc closes the menu. When it doesn't: was it slow, or does the menu not have the keyboard?"""
    pc.key('esc')
    t = time.time()
    while time.time() - t < 8 and menu_open():
        time.sleep(0.3)
    took, still = time.time() - t, menu_open()
    if still:
        pc.type('q')
        time.sleep(3)
        say('  STILL %s: a letter typed then: %s' % (name, ipc('focus state')))
    check('%s: Esc closes the menu (%.1f s)' % (name, took), not still)
    if still:
        ipc('launcher close')
    time.sleep(1.5)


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
            moved = differ(a, b)
            say('  %s: %.0f %% of the screen changed when the launcher opened' % (name, moved * 100))
            if moved > 0.03:
                esc(name)
            else:
                pc.key('esc')
                time.sleep(1.5)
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


def locked():
    return '"locked":true' in ipc('lock state').replace(' ', '')


def edid(wide, tall, clock, blank_w, blank_h):
    """What a screen says about itself, with one resolution: another TV on the same plug."""
    e = bytearray(128)
    e[0:8] = b'\x00\xff\xff\xff\xff\xff\xff\x00'
    e[8:10], e[10], e[17], e[18], e[19], e[20] = b'\x21\x57', 7, 34, 1, 4, 0xa5
    e[21], e[22], e[23], e[24] = 32, 20, 120, 0x06
    e[38:54] = b'\x01' * 16
    e[54:56] = (clock // 10).to_bytes(2, 'little')
    e[56:62] = bytes([wide & 255, blank_w & 255, (wide >> 8) << 4 | blank_w >> 8, tall & 255, blank_h & 255, (tall >> 8) << 4 | blank_h >> 8])
    e[62:72] = bytes([24, 80, 0x36, 0, 64, 200, 0x10, 0, 0, 0x18])
    e[72:90] = b'\x00\x00\x00\xfc\x00Other TV\n    '
    for at in (90, 108):
        e[at:at + 5] = b'\x00\x00\x00\x10\x00'
    e[127] = -sum(e[:127]) % 256
    return bytes(e)


def settle(name, tries=6):
    """The screen once it has stopped moving."""
    a = look(name)[1]
    for _ in range(tries):
        time.sleep(1.5)
        b = look(name)[1]
        if differ(a, b) < 0.002:
            return b
        a = b
    return a


def gone(seconds):
    screen_is('off')
    time.sleep(seconds)
    screen_is('on')
    time.sleep(4)


def mantel():
    return pc.run('pgrep -u %s -x quickshell' % ME)[0].strip()


KINDS = (  # what, how it's opened, how it's closed
    ('the menu', lambda: pc.key('meta_l'), lambda: esc('the menu')),
    ('quick settings', lambda: ipc('quick toggle'), lambda: ipc('quick toggle')),
    ('the power menu', lambda: pc.key('ctrl-alt-delete'), lambda: pc.key('esc')),
    ('a notification', lambda: pc.run(as_me('notify-send -u critical -t 0 -a Test "Still here" "A message that stays until it is read"')), lambda: ipc('notify unpopAll')),
    ('the keyboard', lambda: ipc('keyboard open'), lambda: ipc('keyboard close')),
    ('the calendar', lambda: ipc('calendar open'), lambda: ipc('calendar close')),
)


def windows(wm):
    me = mantel()
    for i, (what, open_it, close_it) in enumerate(KINDS):
        name = '%s-w%d' % (wm, i)
        bare = settle(name + '-bare')
        open_it()
        time.sleep(3)
        size = differ(bare, settle(name + '-open'))
        if not check('%s: %s opens (%.1f %% of the screen)' % (wm, what, size * 100), size > 0.004):
            continue
        gone(5)
        now = differ(bare, settle(name + '-back'))
        check('%s: %s was up when the screen went, and is there again (%.1f %%)' % (wm, what, now * 100), now > size * 0.6)
        close_it()
        time.sleep(2.5)
        left = differ(bare, settle(name + '-closed'))
        check('%s: %s closes (%.1f %% left)' % (wm, what, left * 100), left < max(size * 0.3, 0.003))
        # closed a moment ago, the screen gone and back, opened at once: what never worked for the menu
        gone(3)
        open_it()
        time.sleep(3)
        now = differ(bare, settle(name + '-again'))
        check('%s: %s opens right after the screen came back (%.1f %%)' % (wm, what, now * 100), now > size * 0.6)
        close_it()
        time.sleep(2.5)

    # ---- a password question: up again, takes the typing, and whoever asked gets the answer
    pc.run('rm -f /tmp/asked; touch /tmp/asked; chmod 666 /tmp/asked')
    bare = settle(wm + '-ask-bare')
    pc.run(as_me('(timeout 120 /usr/libexec/nimbus/hearth-askpass "Passphrase for the test" > /tmp/asked 2>/dev/null; echo "code $?" >> /tmp/asked) > /dev/null 2>&1 &'))
    time.sleep(4)
    size = differ(bare, settle(wm + '-ask'))
    if check('%s: a password question shows (%.1f %%)' % (wm, size * 100), size > 0.02):
        gone(5)
        now = differ(bare, settle(wm + '-ask-back'))
        check('%s: the password question is there again (%.1f %%)' % (wm, now * 100), now > size * 0.6)
        pc.type('abcdef')
        pc.key('ret')
        got = pc.until('grep -q code /tmp/asked', 15) and pc.run('cat /tmp/asked')[0].split()
        check('%s: what was typed reached whoever asked' % wm, got == ['abcdef', 'code', '0'], got)

    # ---- the lock screen: never open by itself, never gone
    ipc('lock lock')
    time.sleep(4)
    if check('%s: it locks' % wm, locked()):
        shut = settle(wm + '-lock')
        gone(5)
        now = settle(wm + '-lock-back')
        check('%s: still locked after the screen came back' % wm, locked())
        check('%s: and the lock screen is what shows (%.1f %% differs)' % (wm, differ(shut, now) * 100), differ(shut, now) < 0.1 and differ(bare, now) > 0.2)
        pc.type(PASSWORD)
        pc.key('ret')
        time.sleep(4)
        check('%s: the password opens it' % wm, not locked())
        check('%s: the desktop is on the screen again' % wm, differ(bare, settle(wm + '-unlocked')) < 0.05)

    # ---- two minutes, as a TV that's off for the ads
    gone(120)
    check('%s: gone for two minutes: the desktop is alive' % wm, lit(wm + '-long') is not None, state())

    # ---- another TV on the same plug
    pc.run('mount -t debugfs none /sys/kernel/debug 2>/dev/null; python3 -c "import sys; open(\'/tmp/other.edid\', \'wb\').write(bytes.fromhex(\'%s\'))"' % edid(1024, 768, 65000, 320, 38).hex())
    screen_is('off')
    pc.run('for f in /sys/kernel/debug/dri/*/Virtual-1/edid_override; do cat /tmp/other.edid > $f; done')
    time.sleep(5)
    screen_is('on')
    time.sleep(5)
    check('%s: another screen, another resolution' % wm, '1024x768' in state(), state())
    check('%s: the desktop is alive on it' % wm, lit(wm + '-other') is not None, state())
    screen_is('off')
    pc.run('for f in /sys/kernel/debug/dri/*/Virtual-1/edid_override; do echo -n reset > $f; done')
    time.sleep(3)
    screen_is('on')
    time.sleep(5)
    check('%s: the first screen back, with its own resolution' % wm, '1280x800' in state(), state())

    # ---- ten times in a row, the menu opened and closed just before each (hiding it too soon once crashed Mantel)
    for _ in range(10):
        pc.key('meta_l')
        time.sleep(random.choice((0.4, 1, 2)))
        pc.key('esc')
        time.sleep(random.choice((0.2, 0.6, 1.5)))
        screen_is('off')
        time.sleep(random.choice((0.3, 1, 3)))
        screen_is('on')
        time.sleep(random.choice((0.5, 2)))
    time.sleep(3)
    check('%s: ten times in a row: the desktop is alive' % wm, lit(wm + '-ten') is not None, state())
    check('%s: Mantel never stopped and started again' % wm, mantel() == me, '%s, now %s: %s' % (me, mantel(), pc.run('grep -a "the shell ended" /run/user/1000/nimbus-shell.log | tail -3')[0]))

    # ---- out with keys alone, right after the screen came back
    gone(3)
    pc.key('ctrl-alt-delete')
    time.sleep(3)
    def picked():
        """The row that's picked. No answer isn't a row: asked again, and no key is pressed before it's known (once a Log out went by unread)."""
        t = ''
        for _ in range(5):
            t = ipc('leave state')
            try:
                on = json.loads(t).get('power', '')
                if on:
                    return on
            except ValueError:
                pass
            time.sleep(1)
        return 'no answer: ' + t[-120:]
    rows = [picked()]
    while rows[-1] != 'Log out' and len(rows) < 12:
        pc.key('down')
        # (no second key before the first one's row is known: on a slow machine two went by between looks, and Log out unseen, run 52774517319)
        for _ in range(12):
            time.sleep(0.4)
            now = picked()
            if now != rows[-1]:
                break
        rows.append(now)
    if check('%s: keys alone reach Log out' % wm, rows[-1] == 'Log out', ' > '.join(rows)):
        pc.key('ret')
        time.sleep(1.5)
        pc.key('ret')
        check('%s: and sign out' % wm, pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60))
        check('%s: and in again' % wm, sign_in())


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
there = up()
why = ''
if not there:       # (what the person would be looking at, whether the account was made, and what the sign-in said last)
    pc.picture('hearth-scratch-no-desktop-' + CARD)
    why = pc.words[:220] + ' | ' + pc.run('grep -c "^%s:" /etc/passwd; ls /run/user/*/ | tr "\\n" " "; tail -n 5 /run/log/login.log | cut -c1-140' % ME)[0].replace('\n', ' | ')[-370:]
if not check('signed in, and the desktop is up', there, why):
    finish()
time.sleep(12)
pc.first_question()
time.sleep(30)
# "Pick your browser" opens by itself a minute after signing in, over everything, and takes the next Esc: answered beforehand.
check('the browser question is answered', '"asked": true' in pc.run(as_me('python3 /usr/share/nimbus/desktop/shell/hearth-browser asked; python3 /usr/share/nimbus/desktop/shell/hearth-browser choice'))[0])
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
    # The moving wallpaper (it only moves on a card that draws in 3D) starts from its first place on a screen that comes back: with
    # Reduce motion it holds still, and the desktop has to come back the same, dot for dot.
    pc.run('''su -s /bin/sh -c "python3 - /home/%s/.local/share/nimbus/desktop.json" %s <<'E'
import json, os, sys
p = sys.argv[1]
d = json.load(open(p)) if os.path.exists(p) else {}
d['reduceMotion'] = True
os.makedirs(os.path.dirname(p), exist_ok=True)
json.dump(d, open(p, 'w'))
E''' % (ME, ME))
    if not check('%s: signed in' % wm, sign_in()):
        break
    if not check('%s is what runs' % wm, pc.run('pgrep -x %s' % wm)[1] == 0, state()):
        pc.run('rm -f %s' % CONF)
        continue
    if not check('%s: there is a picture to begin with' % wm, lit('%s-%s-0-before' % (CARD, wm)) is not None, state()):
        continue

    if WINDOWS:
        windows(wm)
        continue

    # ---- sleeping, by itself, before anything else has happened to the screen
    if not asleep(wm, 1):
        break

    # ---- the cable, by itself
    whole, words = settle('%s-%s-0-whole' % (CARD, wm)), pc.words
    t0 = time.time()
    for n in (1, 2):
        screen_is('off')
        time.sleep(3)
        gone = pc.run(as_me('wlr-randr | grep -c "Enabled: yes"'))[0].strip()
        check('%s: it noticed that the screen went (%d)' % (wm, n), gone == '0', state())
        screen_is('on')
        time.sleep(5)
        now = settle('%s-%s-%d-same' % (CARD, wm, n))
        same = differ(whole, now)
        far = [abs(a - b) for a, b in zip(whole[::300], now[::300])]
        say('  drift: %.0f s after the first picture, with the screen gone in between, %.1f %% differs (on average %.1f of 255)' % (time.time() - t0, same * 100, sum(far) / max(len(far), 1)))
        check('%s: the whole desktop is there again as it was (%d), %.1f %% of it differs' % (wm, n, same * 100), same < 0.03, 'it said: %s · now: %s' % (words[:300], pc.words[:300]))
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
