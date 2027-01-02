#!/usr/bin/env python3
"""Windows programs in a virtual PC started from its drive (tests.d/37-windows-programs.sh): what a person does with two that print text is
windows_inside.py, run there as that person; then somebody signs in to the desktop and uses one with windows, and one that our own layer isn't enough for.
   windows_programs.py DISK FIRMWARE_SETTINGS SECOND_DISK"""
import base64
import json
import os
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'qt'))
from hand import Hand, check, fails, say  # noqa: E402

DISK, VARS, TWO = sys.argv[1:4]
os.environ['PC_SIZE'] = '1920x1080'
pc = Hand('windows', ['-qmp', 'unix:qmp.sock,server=on,wait=off', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK, TWO], gl=False, memory=6144)
ASK = b"""import glob, json, os, socket
s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(glob.glob(os.environ['XDG_RUNTIME_DIR'] + '/brackhorn-*.settings')[0]); s.sendall(b'{\\"windows\\": true}\\n')
for w in json.loads(s.makefile().readline())['windows']: print(json.dumps(w))
"""
ROOMS = '/home/chris/.local/share/brackhorn/windows'


def end():
    if pc.p.poll() is None:
        pc.p.kill()
        pc.p.wait()
    print('Windows programs: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


pc.lost = end


def me(cmd, t=40):
    return pc.run("su -s /bin/sh -c 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -xE \"wayland-[0-9]+\" | head -1) DISPLAY=:0 XDG_CURRENT_DESKTOP=Brackhorn PATH=/usr/lib/brackhorn:$PATH; cd; %s' chris" % cmd, t)[0].strip()


def open_it(exe):
    me('setsid brackhorn-programs Tools/%s >>/tmp/apps.log 2>&1 &' % exe)


def asked(name):
    """What the desktop says of the windows of this program: their names, and where they are."""
    pc.run('echo %s | base64 -d > /run/windows.py; chmod 644 /run/windows.py' % base64.b64encode(ASK).decode())
    said = me('python3 /run/windows.py')
    say('windows: ' + said[:900])
    say('the desktop wrote: ' + pc.run('grep -a "window mapped\\|[Xx]wayland" /home/chris/.local/state/brackhorn/brackhorn.log | tail -6 | cut -c1-400')[0])
    return [w for w in said.split('\n') if name in w.lower().replace(' ', '-')]


def record(i):
    try:
        return json.loads(pc.run('cat %s/%s.json' % (ROOMS, i))[0])
    except ValueError:
        return {}


def log(i):
    return pc.run('tail -c 1500 %s/%s.log' % (ROOMS, i))[0]


def says(i, word, limit=10):
    return check('it hears: ' + word, pc.until('grep -qF "%s" %s/%s.log' % (word, ROOMS, i), limit), log(i))


def shot(name):
    time.sleep(1)
    return pc.see('hearth-scratch-windows-' + name)


if not check('it starts from its drive', pc.listen()) or not check('the first page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 150)):
    end()
# (the system puts the second drive in by itself, as it does a person's)
check('the second drive is there', pc.until('ls /run/media/*/*/inside.py', 60), pc.run('mount | grep vdb; ls -l /run/media /run/media/*')[0])
at = os.path.dirname(pc.run('ls /run/media/*/*/inside.py')[0].split('\n')[0]) or '/nowhere'
pc.run('mkdir -p /run/tools; cp "%s"/* /run/tools/; chmod -R a+rX /run/tools' % at)
say(at, '·', pc.run('mkdir -p /home/hearth && chown hearth: /home/hearth; id hearth; command -v hearth-winapps; ls /usr/share/hearth/proton')[0])
said, code = pc.run("timeout -k 3 280 su -s /bin/sh -c 'HOME=/home/hearth USER=hearth PATH=/usr/bin:/bin python3 /run/tools/inside.py' hearth", 300)
for line in said.split('\n'):
    say('  ' + line[:700])
check('a person used both', code == 0 and 'ALL RIGHT' in said, 'ended with %s' % code)

# Somebody signs in to the desktop.
time.sleep(5)
pc.type('Chris Test')
pc.key('ret', 'ret')
time.sleep(1)
pc.type('correcthorse')
pc.key('ret')
pc.type('correcthorse')
pc.key('ret')
if not check('Brackhorn Desktop runs after signing in', pc.until('pgrep -x brackhorn', 120)):
    shot('0-nothing')
    end()
time.sleep(15)
pc.take_mouse()
me('mkdir -p Tools Documents; cp /run/tools/sketcher.exe /run/tools/goes-on.exe Tools/')

# One with windows: our own layer on this desktop. Nobody says which way.
say('sketcher.exe: ' + me('brackhorn-exe --can Tools/sketcher.exe').replace('\n', ', ')[:400])
open_it('sketcher.exe')
if check('the Sketcher opens', pc.until('grep -qx open %s/sketcher.log' % ROOMS, 40), log('sketcher') + me('tail -5 /tmp/apps.log; ls ' + ROOMS)):
    time.sleep(3)
    n = shot('1-sketcher')
    check('its window is on the screen, with its name and its menu', n > 8 and pc.shows('River house') and pc.shows('Drawing', 'Snap to grid'), pc.words)
    there = asked('sketcher')
    check('the desktop knows it as the program it is', any('"app": "brackhorn-windows-sketcher"' in w for w in there) and record('sketcher').get('way') == 'ours', there)
    pc.key('ctrl-g')
    says('sketcher', 'command 120 1')
    p = pc.find('Snap to grid')
    if check('its parts can be found with the mouse', p):
        pc.click(*p)
        says('sketcher', 'command 302 0')
    pc.key('alt-d')
    time.sleep(1)
    shot('2-menu')
    pc.key('s')
    says('sketcher', 'dialog 42')
    time.sleep(1)
    shot('3-dialog')
    for _ in range(3):
        if pc.shows('River blue', 'Brick red', 'A red door'):
            break
        say('not on that picture yet: ' + str(asked('drawing')))
        say('the desktop draws it: ' + me('timeout 20 grim -t ppm -g "740,360 420x340" /tmp/d.ppm; tail -c +16 /tmp/d.ppm | od -An -v -tu1 -w3 | sort | uniq -c | sort -rn | head -4').replace('\n', ' ¦ '))
        shot('3-dialog')
    check('its second window is there', pc.shows('River blue', 'Brick red', 'Layer', 'A red door'), pc.words)
    pc.key('esc')
    says('sketcher', 'ended 2')
    pc.key('alt-f4')
    says('sketcher', 'the end')
    check('it is closed', pc.until('! pgrep -f sketcher.exe', 15), pc.run('pgrep -af sketcher')[0])
    r = record('sketcher')
    check('it was our own layer, once, and it never closed by itself', (r.get('way'), r.get('used'), r.get('closed'), r.get('picked')) == ('ours', 1, 0, False), r)

# One that our own layer isn't enough for: with Proton right away, the one in the system, in the same box.
say('goes-on.exe: ' + me('brackhorn-exe --can Tools/goes-on.exe').replace('\n', ', ')[:400])
t = time.time()
open_it('goes-on.exe')
there = pc.until('grep -q "went on" /home/chris/Tools/goes-on.txt', 300)
if not check('one that stops on something missing goes on with Proton by itself', there, log('goes-on')):
    say(pc.run('cat /home/chris/Tools/goes-on.txt; tail -c 3000 "%s"/goes-on/Proton/*/logs/last.log; tail -5 /tmp/apps.log; ps -eo user,args | grep -i "wine\\|proton\\|goes" | head' % ROOMS)[0][-3500:])
    shot('4-proton-not')
else:
    say('that took %d s' % (time.time() - t))
    time.sleep(3)
    shot('4-proton')
    there = asked('goes-on')
    # (it's small: the desktop itself says that it's there, and in front)
    check('its window is on the screen, in front', any('"front": true' in w and '"title": "Goes on"' in w for w in there), '%s; %s' % (there, log('goes-on')))
    check('the desktop knows it as the program it is', any('"app": "brackhorn-windows-goes-on"' in w for w in there), there)
    if fails:
        say('its name, in what runs: ' + me('for p in $(pgrep -f "goes-on|wineserver|bwrap"); do echo "$p of $(cut -d\\  -f4 /proc/$p/stat): $(head -c 60 /proc/$p/cmdline | tr \\\\0 \\  ): $(tr \\\\0 \\\\n < /proc/$p/environ 2>&1 | grep -a "BRACKHORN_APP_ID\\|denied")"; done')[:2500].replace('\n', ' ¦ '))
    others = pc.run('grep -a "window mapped" /home/chris/.local/state/brackhorn/brackhorn.log | grep -c ProtonFixes')[0].strip()
    check('no window of its helpers was seen', others == '0', others)
    pc.key('ret')
    check('and it closes', pc.until('! pgrep -f goes-on.exe', 30), pc.run('pgrep -af goes-on')[0])
    said = pc.run('cat /home/chris/Tools/goes-on.txt')[0]
    check('it found there what it had kept: its file and its setting', said.split('\n')[:2] == ['found nothing 0, with ours', 'found this 1, with Proton'], said + log('goes-on'))
    pc.until('grep -q \'"used": 1\' %s/goes-on.json' % ROOMS, 20)
    r = record('goes-on')
    check('that is remembered, and nobody was asked', (r.get('way'), r.get('used'), r.get('closed'), r.get('picked')) == ('proton', 1, 0, False) and 'PaintDesktop' in str(r.get('tried')), r)
    got = pc.run('ls -A /home/chris; ls /home/chris/Games 2>/dev/null')[0].split()
    check('nothing of Proton is in the home folder', not any(x in got for x in ('Games', '.wine', '.steam')), got)
    t = time.time()
    open_it('goes-on.exe')
    check('the next time it is Proton from the beginning', pc.until('[ "$(grep -c "went on" /home/chris/Tools/goes-on.txt)" = 2 ]', 120), log('goes-on'))
    say('that took %d s' % (time.time() - t))
    said = pc.run('cat /home/chris/Tools/goes-on.txt')[0]
    check('with what it kept the last time', said.count('with ours') == 1 and 'found this 2, with Proton' in said, said)
    time.sleep(2)
    pc.key('ret')
    pc.until('! pgrep -f goes-on.exe', 30)
check('the PC goes on as before', pc.run('[ -e /run/hearth/started-ok ] && pgrep -x brackhorn >/dev/null && echo fine')[0] == 'fine')
end()
