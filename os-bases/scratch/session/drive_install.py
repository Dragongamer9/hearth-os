#!/usr/bin/env python3
"""Installs Hearth from its USB stick in a virtual PC the way a person does (tests.d/72-install-screens.sh), with one thing in their
hands and nothing else: a keyboard, a controller, a mouse, or a finger on the screen. The stick starts, the installer is on the screen,
every screen is used, Hearth is really installed on the drive; with the keyboard, the PC then starts from it to the sign-in. (With the mouse it stops before the install: that's the same for all.)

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
from pc import Pc, check, fails, say  # noqa: E402

KEYS = ['1234567890', 'qwertyuiop', 'asdfghjkl-', ' zxcvbnm.']     # the installer's own keyboard (osk-ROW-KEY)
DIRS = ('down', 'right', 'up', 'left')


class Installer:
    """The installer on the virtual PC's screen, and one way of using it."""

    def __init__(self, pc, how):
        self.pc, self.how = pc, how
        self.line, self.at, self.focus = 1, '', ''
        self.here, self.stops, self.boxes, self.size = [], {}, {}, (1280, 800)
        self.lifted, self.slowest = 0, 0.0
        self.points = how in ('touch', 'mouse')     # goes straight to a spot, not from control to control

    def read(self):
        """What it said since; whether there was anything."""
        # (a log is emptied when it's 2 MB: then it's read from its start)
        said = self.pc.run('f=/run/log/installer.log; n=%d; [ $(wc -l < $f) -ge $((n - 1)) ] || { echo @@emptied; n=1; }; tail -n +$n $f' % self.line)[0]
        if said.startswith('@@emptied'):
            self.line, said = 1, said[len('@@emptied'):].lstrip('\n')
        lines = said.split('\n') if said else []
        self.line += len(lines)
        for l in lines:
            w = l.split()
            if m := re.match(r'at (\S+) focus (\S+)$', l):
                self.at, self.focus = m[1], m[2]
            elif l.startswith('finger FingerLifted') or l == 'mouse released':
                self.lifted += 1
            elif w[:1] == ['here']:
                self.here = w[1:]
            elif re.match(r'size \d+ \d+$', l):
                self.size = (int(w[1]), int(w[2]))
            elif re.match(r'stop \S+( -?\d+){4} \S+$', l):
                r = tuple(int(x) for x in w[2:6]) + (w[6],)
                if w[1].startswith('='):
                    self.boxes[w[1][1:]] = r
                else:
                    self.stops[w[1]] = r
        return bool(lines)

    def settle(self, limit=6.0):
        """Reads until it has nothing more to say."""
        end, quiet = time.time() + limit, 0
        while time.time() < end and quiet < 3:
            quiet = 0 if self.read() else quiet + 1
            time.sleep(0.15)

    def wait(self, screen, limit=15):
        end = time.time() + limit
        while time.time() < end:
            self.read()
            if self.at == screen:
                self.settle()
                return True
            time.sleep(0.2)
        return False

    def hand(self, *w, ms=60):
        """To the pretend controller or finger."""
        self.pc.run('echo "%s %d" >&9' % (' '.join(str(x) for x in w[:2]), ms) if len(w) < 4 else 'echo "%d %d %d %d %d" >&9' % (w[0], w[1], ms, w[2], w[3]))
        time.sleep(ms / 1000 + (0.15 if len(w) == 4 else 0.02))
        if self.points and not (self.how == 'mouse' and len(w) == 4):     # until the installer has had it (without a graphics card a big screen takes it a while)
            begun, had = time.time(), self.lifted
            while self.lifted == had and time.time() - begun < 12:
                self.read()
            self.slowest = max(self.slowest, time.time() - begun)
            if self.lifted == had:
                say('a %s never reached the installer: %s' % (self.how, w))
        else:
            time.sleep(0.06)

    def press(self, what, ms=60):
        """A button or key: ok, back, up, down, left, right."""
        if self.how == 'pad':
            self.hand({'ok': 'a', 'back': 'b'}.get(what, what), ms=ms)
        else:
            k = {'ok': 'ret', 'back': 'esc'}.get(what, what)
            self.pc.monitor('sendkey %s %d' % (k, max(ms, 60)))
            time.sleep(ms / 1000 + 0.08)

    def next(self, name, way):
        """Where that way leads from there (stops.rs, next)."""
        if self.how == 'keys' and name.startswith('in-') and way in ('left', 'right'):
            return None         # they move in the text
        mid = lambda r: (r[0] + r[2] / 2, r[1] + r[3] / 2)
        if name not in self.stops:
            return None
        x, y = mid(self.stops[name])
        best = None
        for n in self.here:
            if n == name or n not in self.stops:
                continue
            q = mid(self.stops[n])
            dx, dy = q[0] - x, q[1] - y
            along, aside = {'up': (-dy, abs(dx)), 'down': (dy, abs(dx)), 'left': (-dx, abs(dy)), 'right': (dx, abs(dy))}[way]
            if along > 4 and (best is None or along + aside * 2.2 < best[0]):
                best = (along + aside * 2.2, n)
        return best and best[1]

    def way(self, name):
        """The first press on the shortest way from the focus to `name`, with arrows only."""
        seen, edge = {self.focus: None}, [self.focus]
        while edge:
            f = edge.pop(0)
            for d in DIRS:
                n = self.next(f, d)
                if n and n not in seen:
                    seen[n] = seen[f] or d
                    if n == name:
                        return seen[n]
                    edge.append(n)
        return None

    def go(self, name):
        """The focus onto `name`, with arrows (keyboard) or the cross (controller) alone."""
        for _ in range(60):
            if self.focus == name:
                return True
            d = self.way(name)
            for _ in range(5):          # (a screen that just changed says what's on it when it's drawn)
                if d:
                    break
                time.sleep(0.5)
                self.settle()
                d = self.way(name)
            if not d:
                return self.focus == name
            was = self.focus
            self.press(d)
            for _ in range(8):
                self.read()
                if self.focus != was:
                    break
                time.sleep(0.1)
            self.settle(1.5)
        return False

    def spot(self, name):
        """The middle of a control, slid into sight first when it's scrolled away; in the touch screen's own numbers."""
        self.tries = []
        # for as long as it still comes closer: the time zone that was found can be thousands of dots down the list
        while len(self.tries) < 80 and not (len(self.tries) > 13 and len(set(self.tries[-8:])) == 1):
            self.settle(1.5)
            self.tries.append('%s/%s' % (self.stops.get(name, ['?', '?'])[1], self.stops.get('tzmore', ['?', '?'])[1]))
            if name not in self.stops or name not in self.here:
                time.sleep(0.4)
                continue
            x, y, w, h, area = self.stops[name]
            top, tall = (self.boxes[area][1], self.boxes[area][3]) if area in self.boxes else (0, self.size[1])
            if top + 4 <= y + h / 2 <= top + tall - 4:
                return self.unit(x + w / 2, y + h / 2)
            by = min(tall * (3 if self.how == 'mouse' else 0.6), abs(y + h / 2 - top - tall / 2))
            x0, mid = self.boxes[area][0] + 5, top + tall / 2
            if self.how == 'mouse':     # its wheel: a notch is 60 dots
                n = max(1, round(by / 60))
                self.hand(*self.unit(x0 + 40, mid), 0, -n if y > top else n, ms=n * 25)
                continue
            a, b = (mid + by / 2, mid - by / 2) if y > top else (mid - by / 2, mid + by / 2)
            self.hand(*self.unit(x0, a), *self.unit(x0, b), ms=300)
        return None

    def unit(self, x, y):
        return int(x * 32767 / self.size[0]), int(y * 32767 / self.size[1])

    def do(self, name, ms=60):
        """Uses the control `name`."""
        if self.points:
            p = self.spot(name)
            good = p is not None and name in self.here
            if good:
                self.hand(*p, ms=ms)
        else:
            good = self.go(name)
            if good:
                self.press('ok', ms)
        if not good:
            check('%s can be reached with the %s on "%s"' % (name, self.how, self.at), False, 'focus %s, here %s' % (self.focus, ' '.join(self.here)[:60]) + (' · each try, where it and tzmore were: %s · it is at %s, the screen %s, fingers: %s' % (' '.join(self.tries[-20:]), self.stops.get(name), self.size, self.pc.run("grep -E '^(finger|wheel|mouse)' /run/log/installer.log | tail -6")[0]) if self.points else ''))
        self.settle(2)
        return good

    def everything(self, what, skip=()):
        """Every control of this screen can be reached with arrows alone, and the focus is seen going there."""
        if self.points:
            return
        self.settle()
        start = self.focus
        out = [n for n in self.here if n not in skip and not self.go(n)]
        check('%s: all %d controls can be reached with the %s' % (what, len(self.here), self.how), self.here and not out, ' '.join(out))
        self.go(start)

    def write(self, field, text):
        """Types into a field: on the keyboard, or on the installer's own keyboard on the screen."""
        if self.how == 'keys':
            check('%s can be reached' % field, self.go(field))
            self.pc.type(text)
            return
        self.do(field)
        if self.how == 'mouse':     # there may be no keyboard at all: "F2 Keyboard" at the bottom is pressed with the mouse
            x, y, w, h, _ = self.stops.get('board', (0, 0, 0, 0, ''))
            self.hand(*self.unit(x + w / 2, y + h / 2))
        self.wait(self.at.split('+')[0] + '+keyboard', 8)
        if not check('its own keyboard comes up for %s' % field, self.at.endswith('+keyboard'), self.at):
            return
        for c in text.lower():
            row = next(i for i, r in enumerate(KEYS) if c in r)
            if not self.do('osk-%d-%d' % (row, KEYS[row].index(c))):
                return
        if self.how == 'pad':
            self.hand('menu')
        else:
            self.do('osk-4-3')      # Done
        self.wait(self.at.split('+')[0], 8)
        check('and goes away again', not self.at.endswith('+keyboard'), self.at)

    def back(self):
        self.do('back') if self.points else self.press('back')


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
    for turn, n in enumerate((-4, 4, -4, 4, -4, 4)):
        app.settle()
        was, before = app.stops['tzmore'][1], int(pc.run("grep -c '^wheel' /run/log/installer.log")[0] or 0)
        pc.run('python3 /run/count.py 4 > /run/count.out 2>&1 & sleep 1')
        app.hand(*app.unit(x + 45, y + h / 2), 0, n, ms=100)
        time.sleep(4)
        app.settle()
        lines = pc.run("grep '^wheel' /run/log/installer.log | tail -n +%d" % (before + 1))[0].split('\n')
        heard = sum(abs(float(v)) for l in lines for v in re.findall(r'y: (-?[\d.]+)', l))
        said.append('%+d: kernel %s, installer %g in %d (%s), page %+d' % (n, ' '.join(re.findall(r'kernel (\d+)', pc.run('cat /run/count.out')[0])), heard, len(lines), lines[-1][:70], app.stops['tzmore'][1] - was))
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
ZONE = {'keys': 'America/Chicago', 'pad': 'Europe/Andorra', 'touch': 'Europe/Vienna', 'mouse': 'Europe/Vienna'}[HOW]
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
if HOW == 'pad':
    check('the controller that was plugged in is there by itself', pc.shows('X-Box 360', 'connected'))
app.everything('Welcome')
app.do('lang')
shot('1-language')
check('the language button says what there is', pc.shows('language'))
app.do('look')
if check('the looks open', app.wait('welcome+looks', 5), app.at):
    app.everything('the looks')
    shot('1-looks')
    app.do('lk-gaming')
    check('picking one puts it on', app.wait('welcome', 5), app.at)
    shot('1-gaming')
    app.do('look')
    app.do('lk-hearth')
app.do('mode')
shot('1-light')
app.do('mode')
app.do('off')
if check('Turn off asks first', app.wait('welcome+box', 8), app.at):
    app.everything('Turn off')
    app.do('m-cancel')
check('and Cancel stays', app.wait('welcome', 5), app.at)
if HOW == 'keys':
    turned = []
    for i in range(4):
        app.do('rot')
        time.sleep(2)
        app.settle()
        turned.append(app.size)
        if i == 0:
            shot('1-turned')
    w, h = SIZE
    check('the turn button turns the picture, all the way round', turned == [(h, w), (w, h), (h, w), (w, h)], turned)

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
app.do('use')
check('Use this drive asks', app.wait('confirm'), app.at)
app.everything('Erase')
app.back()
check('Choose another goes back', app.wait('drive'), app.at)
app.do('disk-0')
must(pc, 'so does picking the drive itself', app.wait('confirm'), app.at)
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
app.everything('You')
app.do('sw-nopass')
app.do('sw-nopass')
app.do('sw-ask')
if app.points:
    app.do('sw-ask')
shot('5-you')
app.do('next')
must(pc, 'what was typed is taken', app.wait('time'), app.at)

# ---------------------------------------------------------------- time zone and keyboard
app.everything('Time zone')
app.do('tzmore')
for _ in range(12):
    if len(app.here) > 40:
        break
    time.sleep(0.5)
    app.settle()
check('all the time zones come', sum(n.startswith('tz-') for n in app.here) > 40, len(app.here))
if HOW == 'mouse':
    every_notch(app)
if app.points:       # the list opens at the zone that's picked: from far down it, all the way up to the regions again
    app.do('rg-America')
    app.do('tz-America/Winnipeg')
    app.do('tzmore')
    app.do('tzmore')
    app.settle()
    check('the list opens far down, at the zone that was picked', app.stops['rg-Europe'][1] < -3500, app.stops['rg-Europe'])
app.do('rg-Europe')
app.do('tz-Europe/Andorra')
shot('6-time-all')
if app.points:       # far down the list: slid there, and that very row is picked
    app.do('tz-Europe/Vienna')
    shot('6-time-slid')
app.do('tzmore')
if HOW == 'keys':
    app.do('q-' + ZONE)
app.do('kb-' + LAYOUT)
time.sleep(1)
shot('6-time')
app.do('next')
must(pc, 'the last look comes', app.wait('review'), app.at)
shot('7-review')
app.everything('The last look')
check('nothing was written to the drive so far', subprocess.run(['cmp', '-n', '67108864', DRIVE, '/dev/zero']).returncode == 0)
if HOW == 'mouse':
    finish(pc)
app.back()
check('and it can still be changed', app.wait('time'), app.at)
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
if HOW == 'touch':
    say('the installer answered every finger within %.1f s (1920x1080, drawn by the processor)' % app.slowest)
t = pc.run('mkdir -p /run/look; for p in /dev/vdb?*; do mount -o ro $p /run/look 2>/dev/null || continue; grep -rhoa "^sam:.6.[^:]*" /run/look --include=shadow; find /run/look -name timezone -path "*etc*" -exec cat {} +; grep -rl %s /run/look --include="*.json" --include="*.log" --include="*.txt"; umount /run/look; done' % password, 200)[0]
m = re.search(r'sam:(\$6\$([^$\s]+)\$\S+)', t)
hashed = m and subprocess.run(['openssl', 'passwd', '-6', '-salt', m[2], password], capture_output=True, text=True).stdout.strip()
check('the password that was typed is the person\'s, hashed', m and hashed == m[1], re.sub(r'\$6\$\S+', '(a hash)', t))
check('the time zone that was picked is there', re.search('^%s$' % ZONE, t, re.M), re.sub(r'\$6\$\S+', '(a hash)', t))
ASKED = pc.run('grep "^sound " /run/log/installer.log | sort | uniq -c | tr "\\n" " "')[0]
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
open('installed-cmdline', 'w').write(line + ' console=ttyS0 hearth.test.shell=ttyS1\n')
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
