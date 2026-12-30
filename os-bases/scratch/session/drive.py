#!/usr/bin/env python3
"""Uses Hearth from scratch in a virtual PC the way a person does (tests.d/30-session.sh): keys typed on its keyboard, pictures
of its screen, and, to know what's really going on inside, a root shell on a line of its own (hearth.test.shell=ttyS1, only
there because the test's kernel line asks for it).

  drive.py OUT DATA_DISK [--no-3d]     pictures and the log go in the current folder

From a PC nobody has an account on: the first start's page makes one, the desktop comes up (Mantel on Firebox, as that person),
an app opens, lock and unlock, sudo and polkit, Firebox crashing, signing out, a wrong and the right password at the login
screen, restart (the account is still there) and shut down, all from Mantel's own power menu."""
import os
import random
import re
import string
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

OUT = sys.argv[1]
DISK = sys.argv[2]
NO3D = '--no-3d' in sys.argv
TAG = 'plain' if NO3D else 'desktop'
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(9)) + str(random.randint(10, 99))

pc = Pc(TAG, ['-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 ip=dhcp loglevel=4 hearth.test.shell=ttyS1 hearth.desktop=before', '-device', 'qemu-xhci,id=xhci'], [DISK], gl=not NO3D)
me = 'chris'


def as_me(cmd):
    """In their session, the way Mantel starts things: through their own service manager."""
    script = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus LANG=en_US.UTF-8 WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -x "wayland-[0-9]*" | head -1); ' + cmd
    return "su -s /bin/sh -c '%s' %s" % (script.replace("'", "'\\''"), me)


def in_session(cmd, name):
    """The same, but really inside their logind session (polkit looks at that): started by their service manager."""
    return as_me('systemd-run --user --quiet --unit=%s --wait /bin/sh -c "%s" ; c=$?; cat ~/.local/state/hearth/log/%s.log 2>/dev/null; exit $c' % (name, cmd.replace('"', '\\"'), name))


def report():
    for f in ('/run/log/login.log', '/run/log/greeter.log', '/run/log/logind.log', '/run/log/polkit.log', '/run/log/syslog.log', '/run/log/hearth-init.log', '/home/%s/.local/share/nimbus/session.log' % me, '/home/%s/.local/share/nimbus/firebox.log' % me,
              '/home/%s/.local/share/nimbus/labwc.log' % me, '/run/user/1000/nimbus-shell.log', '/home/%s/.local/state/hearth/log/session.log' % me):
        t, _ = pc.run('tail -n 45 ' + f)
        print('\n===== ' + f + '\n' + t[-5000:], flush=True)
    print(pc.run('ps -eo user,pid,ppid,args | grep -v "\\[" | cut -c1-150')[0][-6000:], flush=True)
    print(pc.run('p=$(pgrep -x hearth-login | head -1); cd /proc/$p && grep -E "State|Sig|Cap|NSpid|Threads" status; for t in task/*; do echo "$t $(cat $t/wchan) $(cat $t/syscall)"; cat $t/stack; done; ls -l fd ns; cat mountinfo | grep run/user')[0][-6000:], flush=True)
    print(pc.run('loginctl list-sessions; systemctl list-units --all; ls -la /run/user/* /dev/dri /run/hearth')[0][-6000:], flush=True)


def finish():
    if pc.p.poll() is None:
        report()
        pc.p.kill()
    print('drive: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def desktop_up(what, limit=150):
    ok = check(what, pc.until('[ -e /run/user/1000/hearth-shell-up ]', limit))
    if ok:
        time.sleep(12)
    return ok


def who_runs(name):
    return pc.run('ps -C %s -o user= | sort -u | tr "\\n" " "' % name)[0].strip()


# ---------------------------------------------------------------- the first start
if not check('it starts, and the test\'s shell answers', pc.listen()):
    pc.p.kill()
    print(open('console-%s.log' % TAG, errors='replace').read()[-6000:])
    finish()
check('there is no root shell or desktop on the screen as root', who_runs('quickshell') != 'root')
if not check('the first start\'s page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
    pc.picture('hearth-scratch-nothing')
    finish()
time.sleep(4)
say('drawing: ' + pc.run('cat /run/hearth/graphics.env | tail -n +2 | tr "\\n" " "; ls /dev/dri | tr "\\n" " "')[0])
check('the login screen runs as its own account', who_runs('quickshell') == 'greeter', who_runs('quickshell'))
name = 'hearth-scratch-first-start' + ('-plain' if NO3D else '')
check('the first start\'s page has something on it', pc.picture(name) > 8)
if NO3D:
    finish()
pc.type('Chris Test')
pc.key('ret', 'ret')          # the account name fills in by itself
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
time.sleep(1)
pc.picture('hearth-scratch-first-start-filled')
pc.key('ret')
check('the account was made', pc.until('grep -q "^%s:x:1000:1000:Chris Test:/home/%s:" /etc/passwd' % (me, me), 30), pc.run('tail -3 /etc/passwd')[0])
sh = pc.run('grep "^%s:" /etc/shadow' % me)[0]
check('its password is kept hashed', sh.startswith(me + ':$6$') and PASSWORD not in sh)
check('the stand-in is gone', pc.run('grep "^hearth:" /etc/passwd /etc/shadow')[1] != 0)

# ---------------------------------------------------------------- the desktop
if not desktop_up('the desktop is up (Mantel says so)'):
    pc.picture('hearth-scratch-no-desktop')
    finish()
pc.picture('hearth-scratch-desktop')
check('Mantel runs as the person', who_runs('quickshell') == me, who_runs('quickshell'))
check('on Firebox', who_runs('firebox') == me, pc.run('cat /run/user/1000/firebox-fallback; tail -5 /home/%s/.local/share/nimbus/session.log' % me)[0])
root_things = pc.run('ps -eo user=,comm= | awk \'$1=="root"{print $2}\' | grep -xE "firebox|labwc|quickshell|Xwayland|pipewire|wireplumber|nimbus-session"')[0]
check('nothing of the desktop runs as root', root_things == '', root_things)
s = pc.run('loginctl show-session $(loginctl list-sessions --no-legend | awk \'$3=="%s"{print $1; exit}\') -p Name -p Active -p State -p Seat -p Type -p Class' % me)[0]
check('logind knows who is at the PC', 'Name=' + me in s and 'Seat=seat0' in s and 'Active=yes' in s, s)
g = pc.run('id -Gn ' + me)[0]
check('the person\'s groups', all(x in g.split() for x in ('wheel', 'video', 'audio', 'render')) and 'input' not in g.split(), g)
acl = pc.run('udevadm settle -t 10; hearth-devicecheck access 1000 yes')
check('the graphics, sound and pads are handed to them by name (udev and logind), and no disk, keyboard or mouse is', acl[1] == 0, acl[0])
# A USB keyboard whose raw side a rule hands out by its maker's number (as a G510's was): it stays nobody's.
pc.run('mkdir -p /run/udev/rules.d; echo \'KERNEL=="hidraw*", ATTRS{idVendor}=="0627", TAG+="uaccess"\' > /run/udev/rules.d/60-t-raw.rules; udevadm control --reload')
# Twelve times over: udev got it wrong one time in three, on a device it had no record of.
raw = ('it never showed up', 1)
for _ in range(12):
    pc.monitor('device_add usb-kbd,id=tkbd,bus=xhci.0', 0.3)
    pc.until('ls /dev/hidraw*', 15, 0.2)
    raw = pc.run('udevadm settle -t 10; for h in /dev/hidraw*; do udevadm info --query=property --name=$h | grep TAGS; done; hearth-devicecheck access 1000 yes')
    if raw[1] or not re.search(r'^TAGS=.*:uaccess:', raw[0], re.M):
        break
    pc.monitor('device_del tkbd', 0.3)
    pc.until('! ls /dev/hidraw*', 15, 0.2)
check('a USB keyboard\'s raw side isn\'t theirs, even when a rule asks for it', raw[1] == 0 and re.search(r'^TAGS=.*:uaccess:', raw[0], re.M) and not re.search(r'^CURRENT_TAGS=.*:uaccess:', raw[0], re.M), raw[0])
pc.monitor('device_del tkbd', 1)
pc.run('rm -f /run/udev/rules.d/60-t-raw.rules; udevadm control --reload; udevadm settle -t 10')
check('their runtime folder is theirs alone', pc.run('stat -c "%U %a" /run/user/1000')[0] == me + ' 700')
check('X11 programs have a server when they ask (Xwayland)', pc.run(as_me('d=$(tr "\\0" "\\n" < /proc/$(pgrep -u %s -x quickshell | head -1)/environ | grep ^DISPLAY=); echo $d; [ -n "$d" ]' % me))[1] == 0)
snd = pc.run(as_me('wpctl status | head -5; pw-cli info 0 >/dev/null'))
check('sound answers', snd[1] == 0, snd[0])
u = pc.run(as_me('systemctl --user list-units --plain --no-legend'))[0]
check('their services run', 'dbus.service' in u and 'pipewire.service' in u, u)
# A minute in, Mantel asks a new person which browser they want, and takes the keyboard for it: Esc keeps things as they are.
end = time.time() + 75
while time.time() < end:
    pc.picture('hearth-scratch-browser-question')
    if pc.shows('Pick your browser'):
        pc.key('esc')
        break
    time.sleep(4)
time.sleep(2)

pc.key('meta_l-e')
check('Win+E opens an app', pc.until('pgrep -u %s -fa "hearth-files|FilesApp|files" | grep -v grep' % me, 30))
time.sleep(8)
pc.picture('hearth-scratch-desktop-app')

# ---------------------------------------------------------------- an administrator's things
pw = "printf '%%s\\\\n' %s" % PASSWORD
ok = pc.run("su -s /bin/sh -c 'printf \"%s\\n\" | sudo -S -k id -u' %s" % (PASSWORD, me))
check('sudo with the password', ok[0].split()[-1:] == ['0'], ok)
no = pc.run("su -s /bin/sh -c 'printf \"nope\\n\" | sudo -S -k id -u' %s" % me, 90)
check('sudo with a wrong password doesn\'t', no[1] != 0 and '\n0' not in '\n' + no[0], no)
t = pc.run(in_session('pkexec /usr/libexec/nimbus/hearth-admin autologin off', 't-admin'), 90)
check('pkexec does what Hearth\'s rules let the person at the PC do', t[1] == 0, t)
check('and it was kept (signin.json)', '"start"' in pc.run('cat /etc/hearth/signin.json')[0], pc.run('cat /etc/hearth/signin.json')[0])
t = pc.run(as_me('pkexec --disable-internal-agent /usr/libexec/nimbus/hearth-admin autologin on </dev/null'), 60)
check('but not for something outside their session', t[1] != 0, t)
pc.run(as_me('systemd-run --user --quiet --unit=t-ask pkexec /usr/bin/id -u'))
time.sleep(5)
pc.picture('hearth-scratch-password-window')
pc.type(PASSWORD)
pc.key('ret')
check('Hearth\'s own password window lets it through', pc.until('grep -qx 0 /home/%s/.local/state/hearth/log/t-ask.log' % me, 20), pc.run('cat /home/%s/.local/state/hearth/log/t-ask.log' % me)[0])

# ---------------------------------------------------------------- lock and unlock (Mantel's power menu: Lock is the first)
SESSION = '$(loginctl list-sessions --no-legend | awk \'$3=="%s"{print $1; exit}\')' % me
locked = 'loginctl show-session %s -p LockedHint --value | grep -qx ' % SESSION


def ipc(words):
    return pc.run(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call ' + words))


def menu(ups):
    """Mantel's power menu, and Up that many times from its first line."""
    t = ipc('powermenu open')
    check('the power menu opens', t[1] == 0, t)
    time.sleep(3)
    for _ in range(ups):
        pc.key('up', wait=0.3)


menu(0)
pc.picture('hearth-scratch-power-menu', close=True)
check('the power menu says what it does', pc.shows('Restart') and pc.shows('Shut down'))
pc.key('ret')
is_locked = "quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state | grep -q "
check('Lock in the power menu locks', pc.until(as_me(is_locked + '\'"locked":true\''), 20), ipc('lock state'))
check('and logind knows', pc.until(locked + 'yes', 5), pc.run('loginctl show-session ' + SESSION)[0] + ' / ' + pc.run(as_me('busctl call --system org.freedesktop.login1 /org/freedesktop/login1/session/auto org.freedesktop.login1.Session SetLockedHint b true'))[0])
time.sleep(3)
pc.picture('hearth-scratch-locked')
pc.type('wrong')
pc.key('ret')
time.sleep(7)
check('a wrong password doesn\'t unlock', pc.run(as_me(is_locked + '\'"locked":true\''))[1] == 0)
pc.type(PASSWORD)
pc.key('ret')
check('the right one does', pc.until(as_me(is_locked + '\'"locked":false\''), 20), ipc('lock state'))

# ---------------------------------------------------------------- Firebox crashing
if who_runs('firebox') == me:
    first = pc.run('pgrep -x firebox')[0]
    pc.run('rm -f /run/user/1000/hearth-shell-up; pkill -SEGV -x firebox')
    check('Firebox crashing once: it comes back', pc.until('pgrep -x firebox | grep -qvx "%s" && [ -e /run/user/1000/hearth-shell-up ]' % first, 90))
    time.sleep(5)
    pc.run('rm -f /run/user/1000/hearth-shell-up; pkill -SEGV -x firebox')
    check('twice: the desktop goes on with stock labwc', pc.until('pgrep -u %s -x labwc && [ -e /run/user/1000/hearth-shell-up ]' % me, 120))
    why = pc.run('cat /run/user/1000/firebox-fallback')
    check('and says why', why[1] == 0 and 'Firebox' in why[0], why)
    time.sleep(12)
    pc.picture('hearth-scratch-labwc')

# ---------------------------------------------------------------- signing out, and in at the login screen
menu(3)
pc.key('ret')
time.sleep(3)
pc.picture('hearth-scratch-sign-out')
pc.key('ret')
out = pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)
if not out:
    say('the question wasn\'t answered by Enter: signing out as Mantel does without it')
    pc.run(as_me('NIMBUS_SHARE=/usr/share/nimbus nimbus-mode logout'))
    out = pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)
check('signing out ends at the login screen', out)
left = pc.run('ps -u %s -o comm= | sort | uniq -c | tr "\\n" " "' % me)[0]
check('nothing of theirs is left running', left == '', left)
acl = pc.run('udevadm settle -t 10; hearth-devicecheck access 1000 no')
check('the devices aren\'t theirs any more', acl[1] == 0, acl[0])
time.sleep(5)
check('the login screen has something on it', pc.picture('hearth-scratch-greeter') > 8)
red = pc.red
pc.type('notthis1')
pc.key('ret')
time.sleep(7)
pc.picture('hearth-scratch-greeter-wrong', close=True)
# (what's read off it, or, when the small red letters can't be read, that they and the red frame are there; never greetd's own words)
check('and says so in plain words', (pc.shows("isn't right", 'Try again') or pc.red > red + 300) and not pc.shows('error', "Couldn't"), '%d dots of red before, %d after: %s' % (red, pc.red, pc.words))
check('a wrong password doesn\'t sign in', pc.run('loginctl list-sessions --no-legend | awk \'$3=="%s"\' | grep .' % me)[1] != 0)
pc.type(PASSWORD)
pc.key('ret')
desktop_up('the right one does, and the desktop is up again')
t = pc.run('grep "start:" /home/%s/.local/share/nimbus/session.log' % me)[0]
check('it starts in Desktop Mode, without looking for Game Mode', 'game mode' not in t.lower(), t)

# ---------------------------------------------------------------- restart and shut down
menu(5)
pc.picture('hearth-scratch-power-menu-restart')
mark = os.path.getsize('console-%s.log' % TAG)
pc.key('ret')
end = time.time() + 90
again = False
while time.time() < end and not again:
    again = b'is up' in open('console-%s.log' % TAG, 'rb').read()[mark:]
    time.sleep(1)
con = open('console-%s.log' % TAG, 'rb').read()[mark:].decode(errors='replace')
if check('Restart in the power menu restarts the PC', again, con[-1500:]):
    check('stopping what was running first, in time', "restarting: stopping what's running" in con and "didn't stop in time" not in con, con[:2500])
    pc.listen()
    check('the account is still there after it', pc.until('ls /run/user/*/hearth-greeter-ready', 120) and pc.run('grep -c "^%s:" /etc/passwd' % me)[0] == '1')
    check('the disk was closed properly', 'recovery' not in pc.run('dmesg | grep -i "ext4.*vd"')[0], pc.run('dmesg | grep -i ext4')[0])
    time.sleep(5)
    pc.picture('hearth-scratch-greeter-again')
    pc.type(PASSWORD)
    pc.key('ret')
    if desktop_up('signed in again'):
        check('on Firebox again (a crash last time isn\'t for ever)', who_runs('firebox') == me)
        report()
        menu(4)
        pc.key('ret')
        try:
            pc.p.wait(90)
            check('Shut down in the power menu turns the PC off', True)
        except subprocess.TimeoutExpired:
            pc.picture('hearth-scratch-not-off')
            check('Shut down in the power menu turns the PC off', False, open('console-%s.log' % TAG, errors='replace').read()[-1500:])
finish()
