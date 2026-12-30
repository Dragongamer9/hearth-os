#!/usr/bin/env python3
"""Installs Brackhorn from its USB stick in a virtual PC the way a person does (tests.d/72-install-screens.sh), with one thing in their
hands and nothing else: a keyboard, a controller, a mouse, or a finger on the screen. The stick starts, the installer is on the screen,
every screen is used, it's really installed on the drive; with the keyboard, the PC then starts from it to the sign-in. (With the mouse it stops before the install: that's the same for all.)

  drive_install.py keys|pad|touch|mouse STICK DRIVE FIRMWARE_SETTINGS HANDS

It steers by what the installer says of itself in a test's virtual PC (/run/log/installer.log): "at SCREEN focus NAME", which
controls can be reached ("here ..."), and where each one is ("stop NAME x y width height area")."""
import array
import os
import random
import re
import string
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from by_hand import Installer  # noqa: E402
from pc import Pc, check, fails, say  # noqa: E402

COUNT = r'''
import glob, os, select, struct, sys, time
f = [os.open(e, os.O_RDONLY | os.O_NONBLOCK) for e in glob.glob('/dev/input/event*') if open('/sys/class/input/%s/device/name' % e.split('/')[-1]).read().strip() == 'Mouse']
n, end = 0, time.time() + float(sys.argv[1])
print('listening', len(f), flush=True)
while time.time() < end:
    for x in select.select(f, [], [], 0.2)[0]:
        b = os.read(x, 24 * 64)
        n += sum(abs(v) for _, _, t, c, v in struct.iter_unpack('qqHHi', b) if (t, c) == (2, 8))
print('kernel', n)
'''


def every_notch(app):
    """The wheel, counted all the way: as the mouse turned it, in the kernel, in the installer, and in how far the page went."""
    pc, said = app.pc, []
    pc.run("cat > /run/count.py <<'E'\n%s\nE" % COUNT)
    x, y, w, h, _ = app.boxes['page']
    # From the top of the page: where it was left is somewhere else each time, and near an end four notches have nowhere to go.
    app.hand(*app.unit(x + 45, y + h / 2), 0, 40, ms=1000)
    time.sleep(2)
    for turn, n in enumerate((-4, 4, -4, 4, -4, 4)):
        app.settle()
        was, before = app.stops['rg-Europe'][1], int(pc.run("grep -c '^wheel' /run/log/installer.log")[0] or 0)
        pc.run('python3 /run/count.py 4 > /run/count.out 2>&1 & sleep 1')
        app.hand(*app.unit(x + 45, y + h / 2), 0, n, ms=100)
        time.sleep(4)
        app.settle()
        lines = pc.run("grep '^wheel' /run/log/installer.log | tail -n +%d" % (before + 1))[0].split('\n')
        heard = sum(abs(float(v)) for l in lines for v in re.findall(r'y: (-?[\d.]+)', l))
        said.append('%+d: kernel %s, installer %g in %d (%s), page %+d' % (n, ' '.join(re.findall(r'kernel (\d+)', pc.run('cat /run/count.out')[0])), heard, len(lines), lines[-1][:70], app.stops['rg-Europe'][1] - was))
    say('the wheel, notch by notch: ' + ' | '.join(said))
    check('every notch of the wheel moves the page', all(abs(int(s.rsplit(' ', 1)[1])) == 240 for s in said), ' | '.join(said))


def heard():
    """What came out of the virtual PC's sound card: how many of the installer's two sounds, by how high they are."""
    try:
        raw = open('installer-sound.wav', 'rb').read()[44:]
    except OSError:
        return {}
    left = array.array('h', raw[:len(raw) // 4 * 4])[::2]
    out, i, n = {'moving': 0, 'choosing': 0, 'other': 0}, 0, len(left)
    while i < n:
        if abs(left[i]) < 2:
            i += 1
            continue
        end = quiet = i
        while end < n and end - quiet < 400:        # 9 ms of nothing ends it
            quiet = end if abs(left[end]) >= 2 else quiet
            end += 1
        part = left[i:quiet + 1]
        if len(part) > 300:
            ups = [k for k in range(1, len(part)) if part[k - 1] < 0 <= part[k]]
            high = 44100 * (len(ups) - 1) / (ups[-1] - ups[0]) if len(ups) > 4 else 0
            out['moving' if abs(high - 1400) < 110 else 'choosing' if abs(high - 880) < 70 else 'other'] += 1
        i = end
    return out


def finish(pc):
    if pc.p.poll() is None:
        for f in ('/run/log/login.log', '/run/log/greeter.log', '/run/log/installer.log'):
            print('\n===== ' + f + '\n' + pc.run('grep -v "^stop " %s | tail -n 60' % f)[0][-6000:], flush=True)
        print(pc.run('ps -eo user,pid,args | grep -v "\\[" | cut -c1-140; ls -la /run/hearth /run/user/*')[0][-6000:], flush=True)
        pc.p.kill()
    print('drive_install %s: %s' % (HOW, 'everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def must(pc, what, good, more=''):
    if not check(what, good, more):
        pc.picture('hearth-scratch-install-%s-stuck' % HOW)
        finish(pc)


HOW, STICK, DRIVE, VARS, HANDS = sys.argv[1:6]
password = ''.join(random.choice(string.ascii_lowercase) for _ in range(9 if HOW == 'keys' else 6)) + str(random.randint(10, 99))
# (Every way picks one: the zone found from the internet is wherever this machine is. Run 52799901510's was in Arizona.)
ZONE = {'keys': 'Europe/Andorra', 'pad': 'Europe/Andorra', 'touch': 'Europe/Vienna', 'mouse': 'Europe/Vienna'}[HOW]
LAYOUT = {'keys': 'us', 'pad': 'de', 'touch': 'gb', 'mouse': 'fr'}[HOW]
SIZE = {'keys': (1280, 800), 'pad': (1280, 720), 'touch': (1920, 1080), 'mouse': (1366, 768)}[HOW]
FIRMWARE = ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS]
GL = os.path.exists('/dev/dri/renderD128')

# ---------------------------------------------------------------- the stick (a card that can't draw in 3D: the harder one)
screen = ['-no-reboot', '-global', 'virtio-gpu-device.xres=%d' % SIZE[0], '-global', 'virtio-gpu-device.yres=%d' % SIZE[1]]
pc = Pc('stick', FIRMWARE + screen, [STICK, DRIVE, HANDS], gl=False, memory=4096, sound='wav,id=snd,path=installer-sound.wav')
if not check('the stick starts', pc.listen()):
    print(open('console-stick.log', errors='replace').read()[-6000:])
    finish(pc)
if HOW == 'keys':
    early = pc.run('[ -e /run/hearth/started-ok ] && ! pgrep -f hearth-install-app')
    check('it isn\'t called a good start before the installer is there', early[1] != 0)
must(pc, 'the installer is on the screen', pc.until('grep -q installer /run/hearth/started-ok', 120), pc.run('tail -20 /run/log/login.log')[0])
shot = lambda n: time.sleep(1.2) or pc.picture('hearth-scratch-install-%s-%s' % (HOW, n))
if HOW == 'keys':
    who = pc.run('ps -eo user=,args= | grep -E "hearth-install-app|labwc" | grep -v grep')[0]
    check('the installer is root\'s and the window manager isn\'t', re.search(r'^root .*hearth-install-app', who, re.M) and re.search(r'^greeter .*labwc', who, re.M) and not re.search(r'^root +(/\S*/)?labwc', who, re.M), who)
    check('nobody is asked to sign in', pc.run('pgrep -x quickshell')[1] != 0)
else:
    t, code = pc.run('cp /dev/vdc /run/hands && chmod 755 /run/hands && mkfifo /run/hands.in && { /run/hands %s < /run/hands.in > /run/hands.out 2>&1 & exec 9> /run/hands.in; sleep 2; cat /run/hands.out; }' % HOW)
    must(pc, 'the pretend %s is plugged in' % HOW, 'ready' in t, t)

# ---------------------------------------------------------------- Welcome
app = Installer(pc, HOW)
must(pc, 'the installer starts on Welcome', app.wait('welcome', 30), app.at)
app.settle(4)
check('it fills the screen', app.size == SIZE or (HOW == 'mouse' and app.size == (1360, 768)), app.size)     # (a width in eights, on some)
check('it has something on it', shot('1-welcome') > 8)
app.everything('Welcome')
check('it says what it can do', pc.shows('Install') and pc.shows('Try it first') and pc.shows('Repair'), pc.words[:300])
app.do('keys')
if check('the keyboards open', app.wait('welcome+box', 8), app.at):
    app.everything('the keyboards')
    app.do('kb-' + LAYOUT)
    time.sleep(1)
    shot('1-keyboard')
    app.do('m-cancel')
    app.wait('welcome', 5)
    check('the window manager types with it too', 'XKB_DEFAULT_LAYOUT=%s' % LAYOUT in pc.run('cat /run/user/*/stage/environment')[0], pc.run('cat /run/user/*/stage/environment')[0])
for name in ('access', 'c-vol', 'off'):
    app.do(name)
    if check('%s opens' % name, app.wait('welcome+box', 8), app.at):
        app.everything(name)
        shot('1-' + name)
        if name == 'c-vol':
            app.do('vol-up')
        app.do('m-cancel')
        check('and closes', app.wait('welcome', 5), app.at)
if HOW == 'keys':
    turned = []
    app.do('access')
    app.wait('welcome+box', 8)
    for i in range(4):
        app.do('rot')
        time.sleep(2)
        app.settle()
        turned.append(app.size)
        if i == 0:
            shot('1-turned')
    app.do('m-cancel')
    app.wait('welcome', 5)
    w, h = SIZE
    check('the picture turns, all the way round', turned == [(h, w), (w, h), (h, w), (w, h)], turned)

# ---------------------------------------------------------------- Internet (this PC has no Wi-Fi), and back
app.do('next')
must(pc, 'Internet comes', app.wait('wifi'), app.at)
time.sleep(4)
app.settle()
shot('2-internet')
app.everything('Internet')
app.back()
check('back goes to Welcome', app.wait('welcome'), app.at)
app.do('next')
app.wait('wifi')
app.do('next')

# ---------------------------------------------------------------- the drive: held, not just pressed
must(pc, 'the drives come', app.wait('drive'), app.at)
for _ in range(30):
    if 'disk-0' in app.here:
        break
    time.sleep(1)
    app.settle()
must(pc, 'the drive is offered, the stick isn\'t', 'disk-0' in app.here and 'disk-1' not in app.here, ' '.join(app.here))
shot('3-drive')
app.everything('Drive')
app.do('disk-0')
check('picking a drive doesn\'t go on by itself', app.at == 'drive', app.at)
app.do('next')
must(pc, 'the whole of it asks', app.wait('confirm'), app.at)
app.everything('Erase')
app.back()
check('and back', app.wait('drive'), app.at)
app.do('next')
must(pc, 'it asks again', app.wait('confirm'), app.at)
app.do('erase', ms=300)
time.sleep(1.5)
app.settle()
check('a short press doesn\'t erase', app.at == 'confirm', app.at)
shot('4-erase')
app.do('erase', ms=2200)
must(pc, 'holding it goes on', app.wait('you', 5), app.at)

# ---------------------------------------------------------------- you
app.do('next')
check('Next with nothing typed stays, and says what\'s missing', app.at == 'you', app.at)
app.write('in-full', 'Sam Smith' if HOW == 'keys' else 'sam')
app.write('in-pw', password)
app.write('in-pw2', password)
app.settle()
app.do('more')
app.everything('You')
app.do('sw-nopass')
app.do('sw-nopass')
app.do('eye')
app.do('eye')
app.do('more')
shot('5-you')
app.do('next')
must(pc, 'what was typed is taken', app.wait('make'), app.at)

# ---------------------------------------------------------------- how it looks, what it opens with, the time zone
app.everything('Make it yours')
app.do('md-light')
shot('6-light')
app.do('md-dark')
app.do('st-game')
app.do('st-desktop')
app.do('tzmore')
must(pc, 'the time zones come', app.wait('time'), app.at)
for _ in range(12):
    if len(app.here) > 40:
        break
    time.sleep(0.5)
    app.settle()
check('all of them', sum(n.startswith('tz-') for n in app.here) > 40, len(app.here))
if HOW == 'mouse':
    every_notch(app)
if app.points:       # the list opens at the zone that's picked: from far down it, all the way up to the regions again
    app.do('rg-America')
    app.do('tz-America/Winnipeg')
    app.do('next')
    app.wait('make')
    app.do('tzmore')
    app.wait('time')
    app.settle()
    check('the list opens far down, at the zone that was picked', app.stops['rg-Europe'][1] < -3000, app.stops['rg-Europe'])
app.do('rg-Europe')
app.do('tz-Europe/Andorra')
shot('6-time')
if app.points:       # far down the list: slid there, and that very row is picked
    app.do('tz-Europe/Vienna')
    shot('6-time-slid')
app.do('next')
must(pc, 'and back to the page before', app.wait('make'), app.at)
shot('6-make')
app.do('next')
must(pc, 'the last look comes', app.wait('review'), app.at)
shot('7-review')
app.everything('The last look')
check('nothing was written to the drive so far', subprocess.run(['cmp', '-n', '67108864', DRIVE, '/dev/zero']).returncode == 0)
if HOW == 'mouse':
    finish(pc)
app.do('ch-make')
check('and it can still be changed', app.wait('make'), app.at)
app.do('next')
app.wait('review')

# ---------------------------------------------------------------- the install
app.do('install')
must(pc, 'the install starts', app.wait('install', 10) or app.at == 'done', app.at)
time.sleep(8)
shot('8-installing')
must(pc, 'the install ends', app.wait('done', 1200), app.at)
shot('9-done')
app.everything('Done')
say('its log was put aside and begun again %d times while it was read' % app.emptied)
if HOW == 'touch':
    say('the installer answered every finger within %.1f s (1920x1080, drawn by the processor)' % app.slowest)
opens = pc.run('mkdir -p /run/look; for p in /dev/vdb?*; do mount -o ro $p /run/look 2>/dev/null || continue; cat /run/look/home/sam/.config/nimbus/session.conf 2>/dev/null; umount /run/look; done')[0]
check('it opens the desktop, as was picked', 'NIMBUS_START_MODE=desktop' in opens, opens)
t = pc.run('mkdir -p /run/look; for p in /dev/vdb?*; do mount -o ro $p /run/look 2>/dev/null || continue; grep -rhoa "^sam:.6.[^:]*" /run/look --include=shadow; find /run/look -name timezone -path "*etc*" -exec cat {} +; grep -rl %s /run/look --include="*.json" --include="*.log" --include="*.txt"; umount /run/look; done' % password, 200)[0]
m = re.search(r'sam:(\$6\$([^$\s]+)\$\S+)', t)
hashed = m and subprocess.run(['openssl', 'passwd', '-6', '-salt', m[2], password], capture_output=True, text=True).stdout.strip()
check('the password that was typed is the person\'s, hashed', m and hashed == m[1], re.sub(r'\$6\$\S+', '(a hash)', t))
check('the time zone that was picked is there', re.search('^%s$' % ZONE, t, re.M), re.sub(r'\$6\$\S+', '(a hash)', t))
ASKED = pc.run('cat /run/log/installer.log.2 /run/log/installer.log.1 /run/log/installer.log 2>/dev/null | grep "^sound " | sort | uniq -c | tr "\\n" " "')[0]
if HOW == 'pad':
    app.do('restart')
else:
    app.do('off')
    if app.wait('done+box', 8):
        app.do('m-ok')
try:
    pc.p.wait(90)
    check('%s on the last page does that' % ('Restart now' if HOW == 'pad' else 'Turn off'), True)
except subprocess.TimeoutExpired:
    must(pc, '%s on the last page does that' % ('Restart now' if HOW == 'pad' else 'Turn off'), False)
SOUNDS = heard()
say('sounds that came out of it: %s; asked for: %s' % (SOUNDS, ASKED))
check('choosing something is heard', SOUNDS.get('choosing', 0) >= 5, SOUNDS)
check('moving is heard' if not app.points else 'a %s that goes straight to things makes no sound for moving' % HOW, (SOUNDS.get('moving', 0) >= 10) == (not app.points), SOUNDS)
if HOW != 'keys':
    finish(pc)

# ---------------------------------------------------------------- its own drive, without the stick
table = subprocess.run(['sfdisk', '-d', DRIVE], capture_output=True, text=True).stdout
esp = re.search(r'start= *(\d+).*C12A7328', table, re.I)
if not check('the drive has Hearth\'s partitions', esp and 'HEARTH-DATA' in table, table):
    finish(pc)
at = '%s@@%d' % (DRIVE, int(esp[1]) * 512)
subprocess.run(['mcopy', '-n', '-i', at, '::/hearth/a/cmdline', 'installed-cmdline'], check=True)
line = open('installed-cmdline').read().strip('\0\n ')
check('its start line doesn\'t ask for the installer or a test\'s shell', 'hearth.installer' not in line and 'hearth.test' not in line, line)
open('installed-cmdline', 'w').write(line + ' console=ttyS0 hearth.test.shell=ttyS1 hearth.desktop=before\n')
subprocess.run(['mcopy', '-o', '-i', at, 'installed-cmdline', '::/hearth/a/cmdline'], check=True)

pc = Pc('installed', FIRMWARE, [DRIVE], gl=GL, memory=6144)
if not check('the PC starts from its own drive', pc.listen()):
    print(open('console-installed.log', errors='replace').read()[-6000:])
    finish(pc)
must(pc, 'to the sign-in', pc.until('grep -q "login screen" /run/hearth/started-ok && ls /run/user/*/hearth-greeter-ready', 150), pc.run('tail -20 /run/log/login.log')[0])
time.sleep(4)
check('which has something on it', pc.picture('hearth-scratch-installed-sign-in') > 8)
check('the person is there, with a hashed password', pc.run('grep "^sam:x:1000:" /etc/passwd && grep "^sam:.6." /etc/shadow')[1] == 0)
check('their password is nowhere in what was written about it', pc.run('grep -rl %s /etc /run/log /var/log /run/hearth 2>/dev/null' % password)[0] == '')
clock = pc.run('date +%z; readlink /etc/localtime; python3 -c "import time; print(time.strftime(\'%z\'))"')[0].split()
zone = subprocess.run(['date', '+%z'], capture_output=True, text=True, env=dict(os.environ, TZ=ZONE)).stdout.strip()
check('its clock is in the time zone that was picked', len(clock) == 3 and clock[0] == clock[2] == zone and clock[1].endswith('/zoneinfo/' + ZONE), '%s, not %s' % (clock, zone))
pc.type('notright')
pc.key('ret')
time.sleep(7)
signed_in = 'loginctl list-sessions --no-legend | awk \'$3=="sam"\' | grep -q .'
check('a wrong password doesn\'t sign in', pc.run(signed_in)[1] != 0)
pc.type(password)
pc.key('ret')
check('the one typed in the installer does', pc.until(signed_in, 30))
if GL:
    if check('and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
        time.sleep(12)
        pc.picture('hearth-scratch-installed-desktop')
        if os.environ.get('EVERYTHING'):
            from everything import use  # noqa: E402
            use(pc, 'sam', os.environ['EVERYTHING'])
else:
    say('no render node here: the desktop itself wasn\'t tried on the installed PC')
finish(pc)
