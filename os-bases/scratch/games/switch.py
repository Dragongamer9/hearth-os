#!/usr/bin/env python3
"""Switch to Game Mode and back, in a virtual PC with somebody signed in (tests.d/41-games-mode.sh): the desktop has to come back
every time Game Mode can't run, and when it does run, Steam's own "Switch to Desktop" has to lead back too.

  switch.py OUT DATA_DISK GAMES_DISK

First Steam's page in the Hearth Store: Valve's launcher is got through it (offline first, then online) and taken off again.
Last, a PC that starts straight into Game Mode, and the starts where it can't.

Steam itself isn't run in here (nobody signs in to it): a small program stands in for it, called `steam` where hearth-steam puts
Steam's own command (~/.local/bin). The virtual PC's card has no Vulkan, so the run that works uses a software one from the games
disk and gamescope without a screen; everything else (nimbus-session, nimbus-mode, gamescope, Xwayland) is the real thing."""
import base64
import hashlib
import os
import re
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'session'))
import pc as the_pc  # noqa: E402
from pc import Pc, fails, say  # noqa: E402

OUT, DISK, GAMES = sys.argv[1:4]
if not shutil.which('tesseract'):
    sys.exit("WRONG: tesseract isn't on this machine: nothing could be read off the pictures")


def check(what, good, more=''):
    """pc.py's, with everything there is to say about one that's wrong."""
    the_pc.check(what, good)
    if not good and str(more).strip():
        print('\n'.join('      ' + x[:300] for x in str(more).strip()[-3000:].split('\n')), flush=True)
    return good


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
# (a Steam that's still downloading itself has no window; gamescope then has nothing to show)
[ -e $HOME/steam-quiet ] || /usr/share/hearth/checks.d/games/xwin steam &
# (the performance overlay is off in Quick Access: what Steam writes for that)
[ -n "$MANGOHUD_CONFIGFILE" ] && echo no_display > "$MANGOHUD_CONFIGFILE"
sleep 6; /usr/share/hearth/checks.d/games/xnames >> $HOME/steam-calls
echo "overlay: $(pgrep -x mangoapp >/dev/null && echo running || echo no), its settings: $MANGOHUD_CONFIGFILE" >> $HOME/steam-calls
{ echo "sound: $(timeout 10 pactl info | grep '^Server Name'), $(timeout 10 pactl list short sinks | wc -l) outputs"
  echo "files: $(ulimit -n)"; echo "displays: $(ls /tmp/.X11-unix | tr '\n' ' ')"
  [ -w /dev/uinput ] && echo "Steam's own controller: yes" || echo "Steam's own controller: no"
  for e in /dev/input/event*; do n="$(cat /sys/class/input/${e##*/}/device/name)"; [ -r $e ] && echo "can read: $n" || echo "can't read: $n"; done; } >> $HOME/steam-calls 2>&1
pgrep -x mangoapp > /dev/null && echo "overlay: still running" >> $HOME/steam-calls
gamescopectl screenshot $HOME/game-only.png >> $HOME/steam-calls 2>&1; sleep 3
[ -s $HOME/game-only.png ] && echo "gamescope's own picture: written" >> $HOME/steam-calls
# A game starts, and the overlay is turned on (MangoHud shows it over games, not over Steam). A few pictures: with no graphics card to
# draw on, gamescope keeps the first picture of each of a window's two or three buffers, so the numbers aren't on every one.
if [ ! -e $HOME/steam-quiet ]; then
  /usr/share/hearth/checks.d/games/xwin game & sleep 4
  [ -n "$MANGOHUD_CONFIGFILE" ] && printf 'fps\ncpu_stats\nram\nposition=top-left\nfont_size=48\n' > "$MANGOHUD_CONFIGFILE"
  sleep 3
  # (turned off and on again before each picture: its window then has new buffers, so an old empty one is never all there is)
  for i in 1 2 3 4 5 6 7 8; do
    [ -n "$MANGOHUD_CONFIGFILE" ] && { echo no_display > "$MANGOHUD_CONFIGFILE"; sleep 1; printf 'fps\ncpu_stats\nram\nposition=top-left\nfont_size=48\n' > "$MANGOHUD_CONFIGFILE"; sleep 1.5; }
    rm -f /tmp/gamescope.png; /usr/share/hearth/checks.d/games/xpicture >> $HOME/steam-calls 2>&1 && mv /tmp/gamescope.png $HOME/game-mode-$i.png
  done
fi
echo "decky: $(systemctl is-active hearth-decky@$USER.service)" >> $HOME/steam-calls
sleep $(cat $HOME/steam-stays 2>/dev/null || echo 20)
echo "decky, later: $(systemctl is-active hearth-decky@$USER.service), loaded: $(cd $HOME/homebrew/data && ls -d */hearth-loaded.json 2>/dev/null | tr '\n' ' ')" >> $HOME/steam-calls
steamos-session-select desktop; sleep 1000
'''

pc = Pc('games', ['-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 ip=dhcp loglevel=4 hearth.test.shell=ttyS1 hearth.desktop=before'], [DISK, GAMES])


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


def overlay(ppm):
    """What the performance overlay in the picture's top left corner says. The stand-in's window is orange, which has no blue in it, and
    every one of the overlay's letters has: they come out black on white. Read a few ways: small letters are misread now and then."""
    magic, w, h, _, dots = ppm.split(maxsplit=4) if ppm[:2] == b'P6' else (b'', 0, 0, 0, b'')
    w, h = int(w), int(h)
    if magic != b'P6' or len(dots) < w * h * 3 or w < 690 or h < 260:
        return ''
    corner = b''.join(bytes(0 if b > 130 else 255 for b in dots[y * w * 3 + 2:(y * w + 690) * 3:3]) for y in range(260))
    # its panel is a darker orange, with letters on it: without both there's no overlay, whatever is read
    here = range(0, 260 * w * 3, w * 3)
    panel = sum(1 for y in here for x in range(y, y + 690 * 3, 3) if 170 < dots[x] < 205 and 60 < dots[x + 1] < 90 and dots[x + 2] < 20)
    if panel < 30000 or corner.count(0) < 800:
        return ''
    said = 'panel %d, letters %d: ' % (panel, corner.count(0))
    for size in (3, 4):
        big = b''.join(b''.join(bytes([c]) * size for c in corner[y * 690:(y + 1) * 690]) * size for y in range(260))
        for way in ('6', '11'):
            said += subprocess.run(['tesseract', 'stdin', 'stdout', '--psm', way], input=b'P5 %d %d 255\n' % (690 * size, 260 * size) + big, capture_output=True).stdout.decode(errors='replace') + ' | '
    return ' '.join(said.split())


def fetch(path, name):
    """A picture made inside, brought out as NAME.png (the line drops a letter now and then: its sum tells), and what's written on it."""
    raw = b''
    for _ in range(4):
        t = pc.run('echo "sum:$(sha256sum < %s | cut -c1-64)"; base64 -w 100 %s' % (path, path), 150)[0].split('\n')
        try:
            raw = base64.b64decode(''.join(x for x in t if re.fullmatch(r'[A-Za-z0-9+/=]+', x)))
        except ValueError:
            raw = b''
        if ['sum:' + hashlib.sha256(raw).hexdigest()] == [x for x in t if x.startswith('sum:')] and raw[:4] == b'\x89PNG':
            break
        raw = b''
    if not check('a picture came out of the PC (%s)' % name, bool(raw)):
        return ''
    open(name + '.png', 'wb').write(raw)
    words = subprocess.run('pngtopnm %s.png | pnmscale 2 | tesseract stdin stdout --psm 11 2>/dev/null' % name, shell=True, capture_output=True, text=True).stdout
    say('picture %s.png; on it: %s' % (name, ' '.join(words.split())[:400]))
    return ' '.join(words.split())


def restart():
    """The PC, started again; its shell answers."""
    was = pc.run('cat /proc/sys/kernel/random/boot_id')[0]
    pc.run('sync; (sleep 1; loginctl reboot) >/dev/null 2>&1 &')
    end = time.time() + 150
    while time.time() < end:
        time.sleep(5)
        if pc.listen() and pc.run('cat /proc/sys/kernel/random/boot_id', 10)[0] not in ('', was):
            return True
    return check('the PC started again', False)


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
# Mantel asks once which browser you want, a minute after the desktop. Never over what you're doing: here the Hearth Store is open on
# Steam's page, without internet, and Enter is for its Get. With nothing open it comes, and a controller answers it.
BROWSER = 'python3 /usr/share/nimbus/desktop/shell/hearth-browser choice'
WAYLAND = 'WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -x "wayland-[0-9]" | head -1) '
STORE = as_me(WAYLAND + 'setsid hearth-store-app --app steam > /tmp/store.log 2>&1 &')


def question(limit, name='hearth-scratch-browser-question'):
    """Whether it's on the screen, looked at until it is or the time's over."""
    end = time.time() + limit
    while True:
        pc.picture(name)
        if pc.shows('Pick your browser'):
            return True
        if time.time() > end:
            return False
        time.sleep(4)


def press(what):
    pc.run('echo %s > /tmp/pad2.do' % what)
    pc.until('[ ! -e /tmp/pad2.do ]', 5, 0.2)
    time.sleep(3)


# (an Xbox controller, made through the kernel's uinput, that presses what it's told in a file)
pc.run("""cat > /tmp/pad2.py <<'S'
import os, time
from evdev import AbsInfo, UInput, ecodes as e
stick, hat = AbsInfo(0, -32768, 32767, 16, 128, 0), AbsInfo(0, -1, 1, 0, 0, 0)
u = UInput({e.EV_KEY: [e.BTN_SOUTH, e.BTN_EAST, e.BTN_NORTH, e.BTN_WEST, e.BTN_TL, e.BTN_TR, e.BTN_SELECT, e.BTN_START, e.BTN_MODE, e.BTN_THUMBL, e.BTN_THUMBR],
            e.EV_ABS: [(e.ABS_X, stick), (e.ABS_Y, stick), (e.ABS_RX, stick), (e.ABS_RY, stick), (e.ABS_HAT0X, hat), (e.ABS_HAT0Y, hat)]}, name='Microsoft X-Box 360 pad', vendor=0x045e, product=0x028e, version=0x110)
f = '/tmp/pad2.do'
while True:
    time.sleep(0.05)
    if not os.path.exists(f) or not os.path.getsize(f): continue
    k = open(f).read().strip()
    t, c, v = {'A': (e.EV_KEY, e.BTN_SOUTH, 1), 'B': (e.EV_KEY, e.BTN_EAST, 1), 'left': (e.EV_ABS, e.ABS_HAT0X, -1), 'right': (e.EV_ABS, e.ABS_HAT0X, 1)}[k]
    u.write(t, c, v); u.syn(); time.sleep(0.12); u.write(t, c, 0); u.syn(); os.remove(f)
S
python3 /tmp/pad2.py > /tmp/pad2.log 2>&1 &""")
TOUR = 'pgrep -f "hearth-tools --app welcome --first-run"'
pc.run('nmcli networking off')
# The first start's page ("How do you want your desktop?") is up by itself, as for anybody new: everything else waits behind it.
check('the browser question doesn\'t come over the first start\'s page', not question(80) and pc.shows('How do you want your desktop'), pc.words)
check('nor the tour', pc.run(TOUR)[1] != 0)
check('which Mantel says is still to be answered', 'yes' in pc.run(as_me(WAYLAND + 'hearth-mantel-ipc call screen firstStartDue'))[0])
pc.run(STORE)           # (opened under it, so there's a window the moment the page is answered)
time.sleep(12)
pc.first_question()
check('answered, Mantel says so', 'no' in pc.run(as_me(WAYLAND + 'hearth-mantel-ipc call screen firstStartDue'))[0])
check('the browser question doesn\'t come over a window you\'re in', not question(80), pc.words)
check('nor does the tour', pc.run(TOUR)[1] != 0)
pc.key('ret')
time.sleep(20)
pc.picture('hearth-scratch-browser-question-enter')
check('and Enter is that window\'s', pc.shows('be downloaded', 'Try again') and '"asked": false' in pc.run(as_me(BROWSER))[0], pc.words)
pc.run('pkill -f hearth-store-app')
check('the tour comes by itself, with nothing open', pc.until(TOUR, 40), pc.run('ps -u %s -o args= | tail -20' % ME)[0])
time.sleep(6)
check('the browser question doesn\'t come while the tour is open', not question(12) and pc.shows('Welcome'), pc.words)
pc.key('alt-f4')
check('Alt+F4 closes the tour', pc.until('! pgrep -f "hearth-tools --app welcome"', 10))
pc.run('pkill -f "hearth-tools --app welcome"')
if check('with nothing open, it comes', question(30), pc.words):
    pc.run(STORE)
    time.sleep(12)
    pc.picture('hearth-scratch-browser-question-aside')
    check('a window that opens has the screen and the keys again', not pc.shows('Pick your browser') and pc.shows('Valve') and '"asked": false' in pc.run(as_me(BROWSER))[0], pc.words)
    pc.run('pkill -f hearth-store-app')
    check('and it comes back after', question(30), pc.words)
    press('B')
    pc.picture('hearth-scratch-browser-question-b')
    said = pc.run(as_me(BROWSER))[0]
    check('a controller\'s B closes it, and it isn\'t asked again', not pc.shows('Pick your browser') and '"asked": true' in said and '"picked": false' in said, said + pc.run('cat /tmp/pad2.log; tail -20 /run/user/1000/hearth/pad.log /home/%s/.local/share/nimbus/pad.log 2>/dev/null' % ME)[0])
    pc.run(as_me(WAYLAND + 'hearth-mantel-ipc call browserpick open'))
    time.sleep(3)
    for k in ('right', 'left', 'A'):
        press(k)
    pc.picture('hearth-scratch-browser-question-a')
    said = pc.run(as_me(BROWSER))[0]
    check('opened again, the D-pad and A pick Hearth Browser', not pc.shows('Pick your browser') and '"picked": true' in said and '"browser": "firefox"' in said, said)
pc.run(as_me('python3 /usr/share/nimbus/desktop/shell/hearth-browser asked') + '; pkill -f hearth-store-app; pkill -f /tmp/pad2.py; nmcli networking on')

why, log = switch('without Steam', 90)
say('why: ' + why)
check('without Steam: Mantel is told why, and where to get it', "isn't on this PC yet" in why and 'Hearth Store' in why, why)
check('without Steam: gamescope was never started', 'gamescope' not in pc.run('ps -eo comm=')[0])

# Game cores hold the PC's services to some cores, never what somebody signed in runs (their games are among it).
on = "sed -n 's/^Cpus_allowed_list:[[:space:]]*//p' /proc/$(pgrep -o -x %s)/status"
pc.run('systemctl set-property --runtime system.slice AllowedCPUs=0-1')
held, free = pc.run(on % 'NetworkManager')[0].strip(), pc.run(on % 'quickshell')[0].strip()
check('the PC\'s services can be held to some cores, and the desktop isn\'t', held == '0-1' and free == '0-3', '%s, %s, %s' % (held, free, pc.run('cat /proc/$(pgrep -o -x quickshell)/cgroup')[0]))
pc.run('systemctl set-property --runtime system.slice AllowedCPUs=')
check('and let go again', pc.run(on % 'NetworkManager')[0].strip() == '0-3')

# Steam's page in the Hearth Store, by keyboard: the card opens it, Get without the internet, Get with it, and off again.
STEAM = '/home/%s/.local/share/Steam' % ME
pc.picture('hearth-scratch-games-get-steam', close=True)
check('without Steam: the card says to get it', pc.shows('Get Steam first', 'Get Steam'), pc.words)
pc.run('nmcli networking off')
pc.key('ret')
check('the card opens the Hearth Store', pc.until('pgrep -u %s -f "hearth-store-app.*--app steam"' % ME, 30), pc.run('ps -u %s -o args= | tail -20' % ME)[0])
time.sleep(12)
pc.picture('hearth-scratch-store-steam')
# (its Get is too short a word to be read off its button: Enter presses it next)
check('Steam\'s page: from Valve, not here yet', pc.shows('Valve') and pc.shows('Newest') and not pc.shows('Not opened yet') and pc.run('[ -e %s/steam.sh ]' % STEAM)[1] != 0, pc.words)
check('no made-up pictures, and it\'s called Hearth OS', not pc.shows('Screenshots') and pc.shows('Hearth OS') and not pc.shows('scratch'), pc.words)
pc.key('ret')
time.sleep(25)
pc.picture('hearth-scratch-store-steam-offline')
check('Get without the internet says so', pc.shows('online'), pc.words)
check('and the button tries again', pc.shows('Try again'), pc.words)
check('nothing is left half done', pc.run('[ -e %s/steam.sh ] || [ -e /home/%s/.local/bin/steam ]' % (STEAM, ME))[1] != 0)
pc.run('nmcli networking on')
NET = 'curl -sSI --max-time 5 -o /dev/null https://repo.steampowered.com/'
check('the internet is back, for the person too', pc.until(as_me(NET), 90), pc.run(as_me(NET + '; ls -lL /etc/resolv.conf; cat /etc/resolv.conf; nmcli device'))[0])
pc.picture('hearth-scratch-store-steam-back')
check('the Store is in front', not pc.shows('Pick your browser') and pc.shows('Try again'), pc.words)
trying = 'pgrep -f "[h]earth-steam get" || [ -e /home/%s/.cache/hearth/steam/steam-launcher.part ] || [ -e /home/%s/.cache/hearth/steam/steam-launcher.tar.gz ]' % (ME, ME)
pc.key('ret')
if not check('Enter tries again', pc.until(trying, 6, 0.2), pc.run('ps -u %s -o pid,args | tail -40' % ME)[0]):
    pc.picture('hearth-scratch-store-steam-enter')
    # (once more, so the rest can still be looked at: did the key get lost, or does it never do anything?)
    pc.key('ret')
    say('Enter once more: ' + ('tries again' if pc.until(trying, 6, 0.2) else 'nothing'))
if not check('Try again gets Steam from Valve', pc.until('[ -x %s/steam.sh ] && [ -L /home/%s/.local/bin/steam ]' % (STEAM, ME), 180, 0.5)):
    say('asked for without the Store: ' + pc.run('ls -la /home/%s/.cache/hearth/steam; ' % ME + as_me('timeout 90 hearth-steam get | tail -3'), 120)[0])
time.sleep(5)
pc.picture('hearth-scratch-store-steam-got')
check('its page says it\'s here', pc.shows('Steam is here') and pc.shows('Not opened yet') and not pc.shows('Try again'), pc.words)
check('with Steam\'s own picture, the big one of its launcher', pc.run('[ $(stat -c %%s /home/%s/.local/share/icons/hicolor/256x256/apps/steam.png) -gt 8000 ]' % ME)[1] == 0, pc.run('ls -l /home/%s/.local/share/icons/hicolor/256x256/apps' % ME)[0])
check('Steam is in the app menu', pc.run('grep -c "^Exec=steam %%U" /home/%s/.local/share/applications/steam.desktop' % ME)[0] == '1')
said = pc.run(as_me('hearth-steam status'))[0]
check('hearth-steam says so too', '"installed": true' in said and '"running": false' in said and '"missing": []' in said, said)
pc.run('pkill -f hearth-store-app; mkdir -p %s/steamapps/common/game; echo mine > %s/steamapps/common/game/save; chown -R %s:%s %s' % (STEAM, STEAM, ME, ME, STEAM))
pc.run(as_me('WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -x "wayland-[0-9]" | head -1) setsid hearth-store-app --show uninstall:steam > /tmp/store.log 2>&1 &'))
time.sleep(12)
pc.picture('hearth-scratch-store-steam-uninstall')
check('uninstalling says the games stay', pc.shows('Uninstall Steam') and pc.shows('stay', 'Always kept'), pc.words)
pc.key('right', 'ret')
check('uninstalled through the Store', pc.until('[ ! -e %s/steam.sh ] && [ ! -e /home/%s/.local/bin/steam ]' % (STEAM, ME), 60), pc.run('cat /tmp/store.log; ls -la ' + STEAM)[0])
check('the games and saves stayed', pc.run('cat %s/steamapps/common/game/save' % STEAM)[0] == 'mine')
pc.run('pkill -f hearth-store-app')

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
check('gamescope cannot draw: Mantel is told why', bool(why), log)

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
# Twice: into Game Mode, out with Steam's "Switch to Desktop", and the same again with a Decky Loader that doesn't start.
for what in ('Game Mode and back', 'Game Mode and back, once more'):
    first = what == 'Game Mode and back'
    pc.run('rm -f /home/%s/steam-calls /home/%s/game-*.png; echo %d > /home/%s/steam-stays' % (ME, ME, 60 if first else 20, ME))
    if not first:
        pc.run("mv /usr/lib/hearth-decky/PluginLoader /tmp/PluginLoader; printf '#!/bin/sh\\nexit 1\\n' > /usr/lib/hearth-decky/PluginLoader; chmod 755 /usr/lib/hearth-decky/PluginLoader")
    why, log = switch(what, 240)
    calls = pc.run('cat /home/%s/steam-calls' % ME)[0]
    say(calls)
    check(what + ': Steam ran in gamescope, asked for its big screen', '-gamepadui' in calls and 'shown Hearth in gamescope' in calls, calls)
    check(what + ': there is sound', 'PipeWire' in calls and ', 0 outputs' not in calls, calls)
    check(what + ': the controller can be read, and no keyboard can', 'can read: Hearth test pad' in calls and "can't read: QEMU Virtio Keyboard" in calls, calls)
    check(what + ': Steam can make its own controller', "Steam's own controller: yes" in calls, calls)
    check(what + ': a second display for games, and enough open files', 'X1' in calls and 'files: 524288' in calls, calls)
    check(what + ': "Switch to Desktop" is what ended it', 'desktop asked for' in log, log)
    check(what + ': nothing counts as failed', why == '', why)
    check(what + ': the performance overlay runs beside Steam', 'overlay: running, its settings: /run/user/1000/hearth-steam-mangohud.conf' in calls and 'overlay: still running' in calls, calls)
    check(what + ': gamescope writes its picture when asked (hearth-login goes by it)', "gamescope's own picture: written" in calls, calls[-600:] + pc.run('grep -a xwm: /home/%s/.local/share/nimbus/gamescope.log | tail' % ME)[0])
    words = ''
    for i in range(1, 9):
        words = fetch('/home/%s/game-mode-%d.png' % (ME, i), 'hearth-scratch-game-mode' + ('' if first else '-2'))
        said = overlay(subprocess.run(['pngtopnm', 'hearth-scratch-game-mode%s.png' % ('' if first else '-2')], capture_output=True).stdout)
        # (which letters is misread now and then; that the panel is there with letters on it isn't)
        if any(x in said for x in ('CPU', 'RAM', 'FPS')) and re.search(r'\d', said.split(': ', 1)[-1]):
            break
    else:
        said = 'not read: ' + said
    say('the overlay says: ' + said)
    check(what + ': and its numbers are on the screen, over a game', not said.startswith('not read'), said)
    if first:
        check(what + ': Decky Loader runs', 'decky: active' in calls and 'decky, later: active' in calls, pc.run('tail -40 /run/log/hearth-decky@%s.log' % ME)[0])
        check(what + ': Hearth Sync, Hearth Link and Hearth Music are loaded in it', all('decky-hearth-%s/hearth-loaded.json' % n in calls for n in ('sync', 'link', 'music')), calls[-300:] + pc.run('ls /home/%s/homebrew/*; tail -60 /run/log/hearth-decky@%s.log' % (ME, ME))[0])
        check(what + ': Steam\'s own flag for Decky is set, in the person\'s name', pc.run('stat -c %%U /home/%s/.steam/steam/.cef-enable-remote-debugging' % ME)[0] == ME)
    else:
        check(what + ': a Decky Loader that doesn\'t start changes nothing for Steam', 'decky, later: active' not in calls, calls)
        pc.run('mv /tmp/PluginLoader /usr/lib/hearth-decky/PluginLoader')
    check(what + ': Decky Loader isn\'t left running on the desktop', pc.until('! systemctl is-active -q hearth-decky@%s.service && ! pgrep -x PluginLoader' % ME, 30), pc.run('ps -eo pid,args | grep -i plugin')[0])
check('nobody else\'s Decky, and nothing else of the PC\'s, may be started by a person', 'administrator' in pc.run(as_me('systemctl start hearth-decky@root.service'))[0] and 'administrator' in pc.run(as_me('systemctl stop login'))[0])
games = pc.run(as_me('hearth-library --list-games'))
check('Hearth\'s list of games for Hearth Sync answers', games[1] == 0 and games[0].splitlines()[-1].startswith('['), games[0][-400:])
check('nothing of Game Mode is left running', pc.run('pgrep -x gamescope; pgrep -x gamescope-wl')[1] != 0)
pc.picture('hearth-scratch-games-back')

# ---- a PC that starts straight into Game Mode: Settings' own choice ("Start in"), signed in by itself.
io = '/usr/share/nimbus/desktop/shell/hearth_settings_io.py'
pc.run(as_me('python3 %s conf-set %s NIMBUS_START_MODE game' % (io, conf)))
check('Start in Game Mode is kept', 'NIMBUS_START_MODE=game' in pc.run('cat ' + conf)[0].replace('"', '').replace("'", ''), pc.run('cat ' + conf)[0])
say(pc.run('PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-admin autologin on; hearth-people signin')[0])
# (the test's software card, where the session finds it before anything else is opened)
pc.run('cp -a /run/games/t/lvp64 /home/%s/lvp64 && sed -i "s#/run/games/t#/home/%s#g" /home/%s/lvp64/lvp.json %s && chown -R %s:%s /home/%s/lvp64' % (ME, ME, ME, conf, ME, ME, ME), 200)
pc.run('rm -f /home/%s/steam-calls; echo 260 > /home/%s/steam-stays' % (ME, ME))
if restart():
    check('started into Game Mode: Steam runs in gamescope', pc.until('grep -q gamepadui /home/%s/steam-calls' % ME, 150), pc.run('tail -30 %s; tail -20 /run/log/login.log' % LOG)[0])
    check('started into Game Mode: and no desktop', pc.run('[ -e %s ] || pgrep -x quickshell' % UP)[1] != 0)
    check('started into Game Mode: it counts as a good start, seen on the screen', pc.until('grep -qx "Game Mode" /run/hearth/started-ok', 90), pc.run('cat /run/hearth/started-ok; tail -20 /run/log/login.log')[0])
    # The sign-in program gives up on a start with nothing on the screen after 150 seconds: Game Mode isn't nothing.
    pid = pc.run('pgrep -o -x gamescope || pgrep -o -x gamescope-wl')[0]
    time.sleep(170)
    check('started into Game Mode: it\'s left alone', pid != '' and pc.run('[ -d /proc/%s ]' % (pid or '0'))[1] == 0 and 'another way' not in pc.run('cat /run/log/login.log')[0], pc.run('tail -20 /run/log/login.log')[0])
    check('started into Game Mode: "Switch to Desktop" opens the desktop', pc.until('[ -e %s ]' % UP, 150), pc.run('tail -30 ' + LOG)[0])
    check('the choice is still there', 'NIMBUS_START_MODE=game' in pc.run('cat ' + conf)[0].replace('"', '').replace("'", ''))
# A start that hangs, then one that's only slow: gamescope stopped dead (Steam's program is there, the display answers nobody) never
# counts; going on, with a Steam that has no window yet, it does after a minute.
OK, HELD = '/run/hearth/started-ok', 'pgrep -x gamescope || pgrep -x gamescope-wl'
pc.run('touch /home/%s/steam-quiet; rm -f /home/%s/steam-calls; echo 600 > /home/%s/steam-stays' % (ME, ME, ME))
if restart():
    check('a slow Steam: Game Mode starts', pc.until('grep -q gamepadui /home/%s/steam-calls' % ME, 150, 0.2), pc.run('tail -30 ' + LOG)[0])
    pc.run('kill -STOP $(%s)' % HELD)
    early = pc.run('cat ' + OK)[0]
    time.sleep(110)
    check('gamescope hangs: that never counts as a good start', pc.run('[ -e %s ]' % OK)[1] != 0 and pc.run('pgrep -x steam')[1] == 0, early + pc.run('cat %s; tail -20 /run/log/login.log; ps -eo pid,stat,comm | grep -E "steam|gamescope"' % OK)[0])
    pc.run('kill -CONT $(%s)' % HELD)
    begun = time.time()
    check('a slow Steam: it counts as a good start without a picture', pc.until('grep -q "Game Mode, running" ' + OK, 150), pc.run('cat %s; tail -20 /run/log/login.log; ps -eo pid,stat,comm | grep -E "steam|gamescope"' % OK)[0])
    check('a slow Steam: after a minute, not at once', time.time() - begun > 45, '%d s' % (time.time() - begun))
# gamescope runs, and Steam isn't in it: not a good start either.
pc.run("cp -a /home/%s/.local/bin/steam /home/player/steam-kept; printf '#!/bin/sh\\necho gone -gamepadui >> $HOME/steam-calls\\nexec python3 -c \"import time; time.sleep(600)\"\\n' > /home/%s/.local/bin/steam; rm -f /home/%s/steam-calls; sync" % (ME, ME, ME))
if restart():
    check('no Steam in it: Game Mode starts', pc.until('grep -q gamepadui /home/%s/steam-calls' % ME, 150), pc.run('tail -30 ' + LOG)[0])
    time.sleep(110)
    check('no Steam in it: that never counts as a good start', pc.run('[ -e %s ]' % OK)[1] != 0 and pc.run(HELD)[1] == 0, pc.run('cat %s; tail -20 /run/log/login.log; ps -eo pid,stat,comm | grep -E "steam|gamescope"' % OK)[0])
pc.run('cp -a /home/player/steam-kept /home/%s/.local/bin/steam 2>/dev/null; rm -f /home/%s/steam-quiet' % (ME, ME))
# gamescope can't draw on this start: the desktop.
pc.run("cp -a %s /tmp/conf2; sed -i '/VK_DRIVER_FILES/d; /GAMESCOPE_ARGS/d' %s; rm -f /home/%s/.local/state/nimbus/steam-default-*" % (conf, conf, ME))
if restart():
    check('started into Game Mode, and gamescope can\'t: the desktop comes', pc.until('[ -e %s ]' % UP, 200), pc.run('tail -40 ' + LOG)[0])
    check('and what counts then is the desktop', pc.until('grep -qx "the desktop" ' + OK, 60), pc.run('cat %s; tail -20 /run/log/login.log' % OK)[0])
    check('and says why', bool(pc.run('cat ' + WHY)[0].strip()), pc.run('tail -30 ' + LOG)[0])
# Nobody is signed in to Steam any more: the desktop, at once.
pc.run('rm -f %s/config/loginusers.vdf /home/%s/.local/state/nimbus/steam-default-*' % (STEAM, ME))
if restart():
    check('started into Game Mode with nobody signed in to Steam: the desktop comes', pc.until('[ -e %s ]' % UP, 150), pc.run('tail -40 ' + LOG)[0])
    why = pc.run('cat ' + WHY)[0]
    check('and says to sign in', 'Nobody is signed in to Steam' in why, why)
    check('gamescope was never started', 'gamescope' not in pc.run('ps -eo comm=')[0])
    check('the choice is still there after it all', 'NIMBUS_START_MODE=game' in pc.run('cat ' + conf)[0].replace('"', '').replace("'", ''))
finish()
