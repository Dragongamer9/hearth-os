#!/usr/bin/env python3
"""The one log (../LOGS.md) and Hearth's apps and helpers: Settings and a web app opened, used with the mouse and the keys, broken and closed; a helper
that breaks, one that's asked something wrong; a setting changed. Each is done and then looked for in the log, and what was typed may not be there.
  one_log_apps.py DISK FIRMWARE_SETTINGS"""
import os
import random
import re
import string
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS = sys.argv[1:3]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))
TYPED = 'xyzzyplugh'
SHELL = '/usr/share/nimbus/desktop/shell'
pc = Pc('log-apps', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=8192)


def finish():
    if pc.p.poll() is None:
        t = pc.run("hearth-log show -n 100000 | grep -E ' [|] (settings|text|calculator|hearth-x|system|timezone|store)' | tail -60; cat /tmp/app-*.log | tail -40")[0]
        if fails:
            print(t[-9000:], flush=True)
        pc.p.kill()
    print('the log and the apps: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def me(cmd):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/chris NIMBUS_SHARE=/usr/share/nimbus WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -x "wayland-[0-9]*" | head -1) PATH=/usr/local/bin:/usr/bin:/bin; cd; '
    return pc.run("timeout -k 3 50 su -s /bin/sh -c '%s' chris" % (e + cmd).replace("'", "'\\''"))


def found(what, *all_of, limit=12, times=1):
    n = []
    for _ in range(limit):
        t = pc.run('hearth-log show -n 6000', 60)[0].split('\n')
        n = [x for x in t if all((any(y in x for y in w) if isinstance(w, tuple) else w in x) for w in all_of)]
        if len(n) >= times:
            break
        time.sleep(1)
    check(what, len(n) >= times, ' // '.join(t[-7:])[-560:])
    if n:
        say('   ' + n[-1][31:240])
    return n[-1] if n else ''


def click(x, y):
    """Where X, Y are parts of the screen (0 to 1)."""
    pc.run('python3 /tmp/click.py %d %d' % (x * 32767, y * 32767), 20)


def pressed_somewhere(part, points):
    for x, y in points:
        click(x, y)
        time.sleep(1.2)
        if re.search(r'\| %s\[\S* \| pressed: ' % part, pc.run('hearth-log show -n 200')[0]):
            return
    pc.picture('nothing-pressed-' + part)


if not check('it starts from its drive', pc.listen()) or not check("the first start's page is on the screen", pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 150)):
    finish()
time.sleep(4)
pc.type('Chris Test')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
pc.key('ret')
if not check('signed in, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
    finish()
time.sleep(10)
pc.first_question()
pc.other_questions()
pc.run("""cat > /tmp/click.py <<'HEARTH-END'
import fcntl, os, struct, sys, time
f = os.open('/dev/uinput', os.O_WRONLY)
for q, v in ((0x40045564, 1), (0x40045565, 0x110), (0x40045564, 3), (0x40045567, 0), (0x40045567, 1)):
    fcntl.ioctl(f, q, v)
os.write(f, struct.pack('<80sHHHHi', b'A test mouse', 3, 1, 2, 1, 0) + struct.pack('<64i', *([32767] * 64)) + b'\\0' * 768)
fcntl.ioctl(f, 0x5501)
time.sleep(1)
def say(*e):
    for t, c, v in e + ((0, 0, 0),):
        os.write(f, struct.pack('<qqHHi', 0, 0, t, c, v))
    time.sleep(0.15)
x, y = int(sys.argv[1]), int(sys.argv[2])
say((3, 0, x - 40), (3, 1, y - 40)); say((3, 0, x), (3, 1, y)); say((1, 0x110, 1)); say((1, 0x110, 0)); time.sleep(0.3)
HEARTH-END
modprobe uinput""")

# ---- Settings
me('setsid hearth-settings-app --page datetime > /tmp/app-settings.log 2>&1 &')
found('Settings started', '| settings[', '| starts |', limit=25)
time.sleep(8)
pc.picture('settings-open')
pressed_somewhere('settings', [(0.2, y / 20) for y in range(5, 17)])
found('what was pressed in it, by its name', '| settings[', '| pressed: ')
pc.key('esc', 'esc', 'right', 'right', 'down', 'ret', 'down', 'ret', wait=0.7)
found('and with the keys', '| settings[', '| pressed', times=2)
pc.type(TYPED)
time.sleep(1)
pc.key('esc', wait=0.5)
pc.run('pkill -ABRT -u chris -f hearth-settings-app')
found('that it crashed, and how', 'CRASH', 'hearth-settings', 'SIGABRT', limit=25)

# ---- a setting changed by its helper, one asked something wrong, one that breaks
me("python3 %s/hearth_settings_io.py merge ~/.local/share/nimbus/desktop.json '{\"reduceMotion\": true}'" % SHELL)
found('a setting it saved, old and new', 'a setting is saved in desktop.json: reduceMotion was ', 'now true')
me('python3 %s/hearth-netinfo nonsense %s' % (SHELL, TYPED))
found('a helper that was asked something it can\'t do', 'ERROR', '| netinfo[', 'hearth-netinfo nonsense', 'it ended with ')
pc.run("""mkdir -p /run/user/1000/hearth/parts/x; cat > /run/user/1000/hearth/parts/x/hearth-x <<'HEARTH-END'
def f(n):
    raise ValueError("The printer %%s is out of paper" %% n)
f("%s" + "%s")
HEARTH-END
chmod -R a+rX /run/user/1000/hearth""" % (TYPED[:5], TYPED[5:]))
me('python3 /run/user/1000/hearth/parts/x/hearth-x show')
found('a helper that breaks: what and where, without the name', 'CRASH', '| hearth-x[', 'ValueError: The printer […] is out of paper at hearth-x:2')

# ---- a web app
me('setsid hearth-text > /tmp/app-text.log 2>&1 &')
found('a web app started', '| text[', '| starts |', limit=25)
time.sleep(8)
pc.picture('text-open')
pressed_somewhere('text', [(x / 16, y) for y in (0.08, 0.12, 0.05, 0.16, 0.2) for x in range(3, 14)])
found('what was pressed in it', '| text[', '| pressed: ')
pc.type(TYPED)
time.sleep(1)
pc.run('pkill -KILL -u chris -f hearth-text')
time.sleep(2)
me('setsid hearth-text > /tmp/app-text.log 2>&1 &')
found('it starts again', '| text[', '| starts |', limit=25, times=2)
time.sleep(6)
pc.key('alt-f4')
time.sleep(3)
pc.picture('text-closed')
found('and that it ended', '| text[', '| ends |', limit=15)

# (which of the helpers behind Settings' pages take long, when the log says one did)
slow = ' · '.join(me('cd %s; for c in "hearth-link-settings status" "hearth-device-status devices" "hearth-settings-values bt" "hearth-settings-values gamemode" "hearth-settings-values home"; do a=$(date +%%s%%N); timeout 20 python3 $c >/dev/null 2>/tmp/slow.err; echo "$c: $(( ($(date +%%s%%N) - a) / 1000000 )) ms"; done' % SHELL)[0].split('\n'))
say('how long they take: ' + slow)
check('none of them takes over 4 seconds', slow.count(' ms') == 5 and not [x for x in re.findall(r'(\d+) ms', slow) if int(x) > 4000], slow)
for w, what in ((PASSWORD, 'their password'), (TYPED, 'what they typed'), ('Chris', 'their name')):
    n = pc.run("cat /data/system/log/hearth/*.log | grep -c '%s'; zcat /data/system/log/hearth/*.gz 2>/dev/null | grep -c '%s'" % (w, w))[0].split()
    check('%s is nowhere in the log' % what, n and set(n) == {'0'}, '%s %s' % (n, pc.run("cat /data/system/log/hearth/*.log | grep '%s' | head -3" % w)[0] if w != PASSWORD else ''))
say('what the apps said:\n' + pc.run("hearth-log show -n 100000 | grep -E ' [|] (settings|text|settings-values|x)\\[' | cut -c32-230 | tail -40")[0])
finish()
