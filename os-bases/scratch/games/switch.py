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
# stands in for Steam (a test): a window, then what Steam's "Switch to Desktop" runs
echo "stand-in $*" >> $HOME/steam-calls
case "$*" in *-gamepadui*) ;; *) exit 0 ;; esac
/usr/share/hearth/checks.d/games/xwin & w=$!
sleep 6; /usr/share/hearth/checks.d/games/xnames >> $HOME/steam-calls
sleep 24; steamos-session-select desktop; kill $w; sleep 2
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
why, log = switch('Game Mode and back', 180)
calls = pc.run('cat /home/%s/steam-calls' % ME)[0]
check('Game Mode and back: Steam ran in gamescope, asked for its big screen', '-gamepadui' in calls and 'shown Hearth in gamescope' in calls, calls)
check('Game Mode and back: "Switch to Desktop" is what ended it', 'desktop asked for' in log, log[-900:])
check('Game Mode and back: nothing counts as failed', why == '', why)
check('nothing of Game Mode is left running', pc.run('pgrep -x gamescope; pgrep -x gamescope-wl')[1] != 0)
pc.picture('hearth-scratch-games-back')
finish()
