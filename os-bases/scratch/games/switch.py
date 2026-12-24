#!/usr/bin/env python3
"""Switch to Game Mode and back, in a virtual PC with somebody signed in (tests.d/41-games-mode.sh): the desktop has to come back
every time Game Mode can't run, and when it does run, Steam's own "Switch to Desktop" has to lead back too.

  switch.py OUT DATA_DISK GAMES_DISK

Steam itself isn't in here (nobody signs in to it): a small program stands in for it, called `steam` where hearth-steam puts
Steam's own command (~/.local/bin). The virtual PC's card has no Vulkan, so the run that works uses a software one from the games
disk and gamescope without a screen; everything else (nimbus-session, nimbus-mode, gamescope, Xwayland) is the real thing."""
import os
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'session'))
from pc import Pc, check, fails, say  # noqa: E402

OUT, DISK, GAMES = sys.argv[1:4]
PASSWORD = 'gamestest42'
ME = 'player'
UP = '/run/user/1000/hearth-shell-up'
WHY = '/run/user/1000/hearth-steam-mode-failed'
LOG = '/home/%s/.local/share/nimbus/session.log' % ME
STAND_IN = r'''#!/bin/sh
# stands in for Steam (a test): a window, what a game would find (sound, a controller), then what Steam's "Switch to Desktop"
# runs. It doesn't end by itself, as Steam doesn't when it hangs: Hearth has to get everybody back to the desktop.
echo "stand-in $*" >> $HOME/steam-calls
case "$*" in *-gamepadui*) ;; *) exit 0 ;; esac
/usr/share/hearth/checks.d/games/xwin &
sleep 6; /usr/share/hearth/checks.d/games/xnames >> $HOME/steam-calls
{ echo "sound: $(timeout 10 pactl info | grep '^Server Name'), $(timeout 10 pactl list short sinks | wc -l) outputs"
  echo "files: $(ulimit -n)"; echo "displays: $(ls /tmp/.X11-unix | tr '\n' ' ')"
  [ -w /dev/uinput ] && echo "Steam's own controller: yes" || echo "Steam's own controller: no"
  for e in /dev/input/event*; do n="$(cat /sys/class/input/${e##*/}/device/name)"; [ -r $e ] && echo "can read: $n" || echo "can't read: $n"; done; } >> $HOME/steam-calls 2>&1
sleep 20; steamos-session-select desktop; sleep 1000
'''

pc = Pc('games', ['-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 ip=dhcp loglevel=4 hearth.test.shell=ttyS1'], [DISK, GAMES])


def as_me(cmd):
    script = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus LANG=en_US.UTF-8 NIMBUS_SHARE=/usr/share/nimbus; ' + cmd
    return "su -s /bin/sh -c '%s' %s" % (script.replace("'", "'\\''"), ME)


def finish():
    if pc.p.poll() is None:
        for f, n in ((LOG, 90), ('/home/%s/.local/share/nimbus/gamescope.log' % ME, 40), ('/home/%s/steam-calls' % ME, 30)):
            print('===== %s\n%s' % (f, pc.run('tail -n %d %s' % (n, f))[0][-7000:]), flush=True)
        pc.p.kill()
    print('switch: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def started():
    """Which start of the desktop this is (the time its "I'm up" was made), or nothing."""
    return pc.run('stat -c %%Y.%%i %s 2>/dev/null' % UP)[0].strip()


def switch(what, limit):
    """Asks for Game Mode the way Mantel's button does, and waits for the desktop to be there again; what was said about it."""
    before = started()
    pc.run('rm -f %s; echo "== %s" >> %s' % (WHY, what, LOG))
    pc.run(as_me('nimbus-mode steam'))
    end = time.time() + limit
    while time.time() < end:
        now = started()
        if now and now != before:
            break
        time.sleep(1)
    else:
        now = ''
    check(what + ': the desktop is back', bool(now), pc.run('tail -5 ' + LOG)[0])
    time.sleep(6)
    check(what + ': and it stays', started() == now and pc.run('pgrep -u %s -x quickshell' % ME)[1] == 0)
    return pc.run('cat %s 2>/dev/null' % WHY)[0].strip(), pc.run("sed -n '/^== %s$/,$p' %s" % (what, LOG))[0]


if not check('it starts', pc.listen()) or not check('the first start\'s page', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
    finish()
time.sleep(4)
pc.type('Player')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
time.sleep(1)
pc.key('ret')
if not check('somebody is signed in, on the desktop', pc.until('[ -e %s ]' % UP, 150), pc.run('tail -2 /etc/passwd; tail -5 ' + LOG)[0]):
    pc.picture('hearth-scratch-games-no-desktop')
    finish()
time.sleep(10)

why, log = switch('without Steam', 90)
say('why: ' + why)
check('without Steam: Mantel is told why', "isn't installed" in why, why)
check('without Steam: gamescope was never started', 'gamescope' not in pc.run('ps -eo comm=')[0])

pc.run("mkdir -p /home/%s/.local/bin && cat > /home/%s/.local/bin/steam <<'S'\n%sS\nchmod 755 /home/%s/.local/bin/steam; chown -R %s:%s /home/%s/.local/bin" % (ME, ME, STAND_IN, ME, ME, ME, ME))
# Steam is here, nobody has signed in to it: Desktop Mode says so, opens Steam, and asking again and again never pauses Game Mode.
for again in ('nobody signed in', 'nobody signed in, again', 'nobody signed in, a third time'):
    why, log = switch(again, 90)
    check(again + ': Mantel is told, in plain words', 'Nobody is signed in to Steam' in why and 'sign in once' in why, why)
check('nobody signed in: gamescope was never started', 'gamescope -e' not in pc.run('cat /home/%s/.local/share/nimbus/gamescope.log 2>/dev/null' % ME)[0])
check('nobody signed in: Game Mode isn\'t paused for it', pc.run('ls /home/%s/.local/state/nimbus/steam-default-off' % ME)[1] != 0)
pc.picture('hearth-scratch-games-sign-in', close=True)
check('nobody signed in: the card says to sign in', pc.shows('Sign in to Steam first', 'Open Steam'), pc.words)
pc.run('rm -f /home/%s/steam-calls' % ME)
pc.key('ret')
check('nobody signed in: Enter on the card opens Steam', pc.until('grep -q stand-in /home/%s/steam-calls' % ME, 20))
# Somebody signs in: Steam's list has an account from then on (a made-up number; nobody signs in here).
pc.run("""mkdir -p /home/%s/.local/share/Steam/config && printf '"users"\\n{\\n\\t"70000000000000001"\\n\\t{\\n\\t}\\n}\\n' > /home/%s/.local/share/Steam/config/loginusers.vdf; chown -R %s:%s /home/%s/.local/share/Steam; rm -f /home/%s/steam-calls""" % (ME, ME, ME, ME, ME, ME))

why, log = switch('gamescope cannot draw', 150)
say('why: ' + why)
check('gamescope cannot draw: Steam in ~/.local/bin was found', "isn't installed" not in why, why)
check('gamescope cannot draw: Mantel is told why', bool(why), log[-900:])

pc.run('mkdir -p /run/games && mount -t ext4 $(blkid -L GAMESTEST) /run/games && chmod 666 /dev/udmabuf')
conf = '/home/%s/.config/nimbus/session.conf' % ME
pc.run("mkdir -p $(dirname %s); cp -a %s /tmp/conf 2>/dev/null; printf 'export VK_DRIVER_FILES=/run/games/t/lvp64/lvp.json LD_LIBRARY_PATH=/run/games/t/lvp64\\nNIMBUS_GAMESCOPE_ARGS=\"--backend headless -W 1280 -H 720\"\\n' >> %s; chown -R %s:%s /home/%s/.config/nimbus" % (conf, conf, conf, ME, ME, ME))
# A controller plugged in (made through the kernel's own uinput, named as an Xbox one).
pc.run("""cat > /tmp/pad.py <<'S'
import time
from evdev import AbsInfo, UInput, ecodes as e
stick = AbsInfo(0, -32768, 32767, 16, 128, 0)
UInput({e.EV_KEY: [e.BTN_SOUTH, e.BTN_EAST, e.BTN_NORTH, e.BTN_WEST, e.BTN_TL, e.BTN_TR, e.BTN_SELECT, e.BTN_START, e.BTN_MODE, e.BTN_THUMBL, e.BTN_THUMBR],
        e.EV_ABS: [(e.ABS_X, stick), (e.ABS_Y, stick), (e.ABS_RX, stick), (e.ABS_RY, stick)]}, name='Hearth test pad', vendor=0x045e, product=0x028e, version=0x110)
time.sleep(100000)
S
python3 /tmp/pad.py > /tmp/pad.log 2>&1 &""")
check('a controller is plugged in', pc.until("grep -qx 'Hearth test pad' /sys/class/input/event*/device/name", 20), pc.run('cat /tmp/pad.log')[0])
# Twice: into Game Mode, out with Steam's "Switch to Desktop", and the same again.
for what in ('Game Mode and back', 'Game Mode and back, once more'):
    pc.run('rm -f /home/%s/steam-calls' % ME)
    why, log = switch(what, 180)
    calls = pc.run('cat /home/%s/steam-calls' % ME)[0]
    say(calls)
    check(what + ': Steam ran in gamescope, asked for its big screen', '-gamepadui' in calls and 'shown Hearth in gamescope' in calls, calls)
    check(what + ': there is sound', 'PipeWire' in calls and ', 0 outputs' not in calls, calls)
    check(what + ': the controller can be read, and no keyboard can', 'can read: Hearth test pad' in calls and "can't read: QEMU Virtio Keyboard" in calls, calls)
    check(what + ': Steam can make its own controller', "Steam's own controller: yes" in calls, calls)
    check(what + ': a second display for games, and enough open files', 'X1' in calls and 'files: 524288' in calls, calls)
    check(what + ': "Switch to Desktop" is what ended it', 'desktop asked for' in log, log[-900:])
    check(what + ': nothing counts as failed', why == '', why)
check('nothing of Game Mode is left running', pc.run('pgrep -x gamescope; pgrep -x gamescope-wl')[1] != 0)
pc.picture('hearth-scratch-games-back')
finish()
