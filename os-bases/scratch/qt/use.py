#!/usr/bin/env python3
"""Uses Mantel in a virtual PC the way a person does (tests.d/32-qt-desktop.sh): a mouse, a keyboard, and pictures of its screen, on
the session part's virtual PC (session/pc.py). It signs up on the first start, then: the app menu and its search, quick settings,
volume, notifications, Settings by its own list and every page of it, the wallpaper and the accent, Files, a terminal, windows moved,
snapped and closed, lock and unlock, and turning off, by mouse. Signing out and in, restarting and crashes are session/drive.py's.

  use.py OUT DATA_DISK [pages]      pictures and mantel.log go in the current folder"""
import json
import os
import random
import re
import socket
import string
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', 'session'))
from pc import Pc, check, fails, say  # noqa: E402

SHELL = os.path.join(HERE, '../../../hosts/linux/desktop/shell')
OUT, DISK = sys.argv[1:3]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(10))
ME = 'chris'
os.makedirs('pages', exist_ok=True)


class Hand(Pc):
    """The virtual PC with a mouse: QEMU's tablet, told where to point (QMP), by place or by what's written there."""

    def connect(self, path):
        s = super().connect(path)
        if path == 'sh.sock':
            self.q = super().connect('qmp.sock')
            self.qf = self.q.makefile('rw')
            self.qf.readline()
            self.qmp('qmp_capabilities')
        return s

    def qmp(self, what, **args):
        self.qf.write(json.dumps({'execute': what, **({'arguments': args} if args else {})}) + '\n')
        self.qf.flush()
        while True:
            a = json.loads(self.qf.readline())
            if 'error' in a:
                say('QMP: %s' % a['error'])
            if 'return' in a or 'error' in a:
                return a

    def take_mouse(self):
        """The clicks go to the tablet too, not to the PC's old PS/2 mouse port (which would eat them)."""
        mice = self.monitor('info mice', 0.3)
        m = re.search(r'Mouse #(\d+): [^\r\n]*[Tt]ablet', mice)
        if m:
            self.monitor('mouse_set ' + m[1], 0.2)
        say('the mouse: ' + ' '.join(self.monitor('info mice', 0.3).split())[-220:])

    def point(self, x, y):
        self.qmp('input-send-event', events=[{'type': 'abs', 'data': {'axis': a, 'value': int(v * 32767 / m)}} for a, v, m in (('x', x, self.w), ('y', y, self.h))])
        time.sleep(0.05)

    def button(self, down, which='left'):
        self.qmp('input-send-event', events=[{'type': 'btn', 'data': {'down': down, 'button': which}}])
        time.sleep(0.08)

    def click(self, x, y, which='left'):
        self.point(x - 3, y - 2)
        self.point(x, y)
        self.button(True, which)
        self.button(False, which)
        time.sleep(0.6)

    def hold(self, key, down):
        self.qmp('input-send-event', events=[{'type': 'key', 'data': {'down': down, 'key': {'type': 'qcode', 'data': key}}}])
        time.sleep(0.15)

    def scroll(self, x, y, steps):
        self.point(x, y)
        for _ in range(abs(steps)):
            self.button(True, 'wheel-down' if steps > 0 else 'wheel-up')
            self.button(False, 'wheel-down' if steps > 0 else 'wheel-up')
        time.sleep(0.8)

    def scroll_to(self, words, x, y, tries=8):
        """Turns the wheel over X Y until these words are on the screen; where they are."""
        for _ in range(tries):
            self.see('pages/list')
            p = self.where(words, left=self.w * 0.3, bottom=self.h * 0.82)
            if p:
                return p
            self.scroll(x, y, 4)
        return None

    def drag(self, x, y, x2, y2):
        self.point(x, y)
        self.button(True)
        for i in range(1, 21):
            self.point(x + (x2 - x) * i / 20, y + (y2 - y) * i / 20)
        time.sleep(0.3)
        self.button(False)
        time.sleep(0.6)

    def see(self, name):
        for _ in range(3):
            before = len(fails)
            n = self.picture(name)
            if os.path.exists(name + '.png'):
                break
            del fails[before:]
            time.sleep(5)
        if not os.path.exists(name + '.png'):
            check('the screen can still be pictured (%s)' % name, False)
            t = pc_state(self)
            print(t[-6000:], flush=True)
            finish()
        with open(name + '.png', 'rb') as f:
            b = f.read(24)
        self.w, self.h = int.from_bytes(b[16:20], 'big'), int.from_bytes(b[20:24], 'big')
        self.last = name
        return n

    def where(self, words, left=0, top=0, right=9999, bottom=9999):
        """The middle of these words on the last picture (its first place in this part of the screen), or None."""
        t = subprocess.run('pngtopnm %s.png | pnmscale 2 | tesseract stdin stdout --psm 11 tsv 2>/dev/null' % self.last, shell=True, capture_output=True, text=True).stdout
        rows = [r.split('\t') for r in t.split('\n')[1:]]
        rows = [(r[11].strip().lower(), *[int(v) / 2 for v in r[6:10]]) for r in rows if len(r) > 11 and r[11].strip()]
        want = words.lower().split()
        for i in range(len(rows)):
            part = rows[i:i + len(want)]
            if len(part) == len(want) and all(w in p[0] for w, p in zip(want, part)):
                x, y = part[0][1], part[0][2]
                x2, y2 = part[-1][1] + part[-1][3], part[-1][2] + part[-1][4]
                if left <= x <= right and top <= y <= bottom and abs(part[-1][2] - y) < 20:
                    return (x + x2) / 2, (y + y2) / 2
        return None

    def press(self, words, **part):
        """Clicks what these words are on, on the last picture."""
        p = self.where(words, **part)
        if p:
            self.click(*p)
        return bool(p)


def pc_state(p):
    """What there is to say when the desktop has gone: memory, programs, the kernel's last words."""
    return p.run('free -m; ps -eo rss=,user=,args= --sort=-rss | cut -c1-140 | head -25; dmesg | tail -15; tail -20 /home/chris/.local/share/nimbus/session.log; cat /run/user/1000/firebox-fallback', 60)[0]


pc = Hand('use', ['-qmp', 'unix:qmp.sock,server=on,wait=off', '-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 ip=dhcp loglevel=4 hearth.test.shell=ttyS1'], [DISK])


def as_me(cmd):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; e=/proc/$(pgrep -u %s -x quickshell | head -1)/environ; for v in WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_CURRENT_DESKTOP LANG; do x=$(tr "\\0" "\\n" < $e | grep "^$v="); [ -z "$x" ] || export "$x"; done; ' % ME
    return "su -s /bin/sh -c '%s' %s" % ((e + cmd).replace("'", "'\\''"), ME)


def ipc(words):
    return pc.run(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call ' + words), 30)[0]


def state(what):
    t = ipc(what + ' state')
    try:
        return json.loads(t[t.index('{'):])
    except ValueError:
        return {'said': t}


def warnings():
    """How many lines Mantel's log has."""
    t = pc.run('wc -l < /run/user/1000/nimbus-shell.log')[0]
    return int(t) if t.strip().isdigit() else 0


def settings_page():
    """The page Hearth's Settings (the app; Mantel's own where it isn't there) is on, off its window."""
    return pc.run('pgrep -u %s -af hearth-settings-app' % ME)[0]


def settle():
    """Mantel's own questions, answered with the mouse, as a person would."""
    for _ in range(6):
        pc.see('pages/list')
        if pc.shows('Pick your browser'):
            say('"Pick your browser" is asked: Hearth Browser')
            pc.click(pc.w * 0.34, pc.h * 0.55)      # (its card, on the left)
        elif pc.shows('nearly full'):
            pc.press('Cancel') or pc.click(pc.w * 0.524, pc.h * 0.614)
        else:
            return
        time.sleep(3)
    pc.see('pages/list')
    if not check('a click answers it', not pc.shows('Pick your browser', 'nearly full'), pc.words[:120]):
        pc.key('esc')
        time.sleep(2)


def finish():
    if pc.p.poll() is None:
        log = pc.run('cat /run/user/1000/nimbus-shell.log', 60)[0]
        open('mantel.log', 'w').write(log)
        clean = [re.sub(r'\x1b\[[0-9;]*m', '', x).strip() for x in log.split('\n')]
        seen = {}
        for x in clean:
            if re.match(r'(WARN|ERROR)', x):
                x = re.sub(r'\d{2,}', 'N', x)
                seen[x] = seen.get(x, 0) + 1
        say('Mantel said %d different warnings:' % len(seen))
        for x, n in sorted(seen.items(), key=lambda v: -v[1])[:150]:
            print('  MANTEL %dx %s' % (n, x[:420]), flush=True)
        pc.p.kill()
    print('use: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


# ---- signing up, as on the first start
if not check('it starts', pc.listen()) or not check('the first start\'s page', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
    print(open('console-use.log', errors='replace').read()[-5000:])
    finish()
if os.environ.get('USE_CPU'):      # (a system built before Python's modules were everybody's to read)
    pc.run('chmod -R a+rX /usr/lib/python3.13')
time.sleep(4)
pc.type('Chris Test')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
pc.key('ret')
if not check('the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
    pc.picture('hearth-scratch-use-nothing')
    finish()
time.sleep(12)
pc.see('hearth-scratch-use-01-desktop')
say('screen %dx%d; warnings so far %d' % (pc.w, pc.h, warnings()))
say('its settings: ' + pc.run(as_me('tr "\\0" "\\n" < /proc/$(pgrep -u %s -x quickshell | head -1)/environ | grep -E "^(LANG|LC_|XDG_|QT_|HEARTH|NIMBUS|PATH|XCURSOR|GTK)" | sort | tr "\\n" " "' % ME))[0])
say('what Mantel said while starting:')
seen = set()
for x in pc.run('head -400 /run/user/1000/nimbus-shell.log', 60)[0].split('\n'):
    x = re.sub(r'\x1b\[[0-9;]*m', '', x).strip()
    if not x.startswith(('INFO', 'DEBUG')) and x not in seen and len(seen) < 70:
        seen.add(x)
        print('  START ' + x[:300], flush=True)
pc.take_mouse()
pc.point(pc.w / 2, pc.h / 2)

# ---- a first look: whatever covers the desktop is closed the way a person would (Esc)
if os.environ.get('USE_CPU'):      # (a system built before hearth-ui knew a virtual machine's card)
    pc.run(as_me('mkdir -p ~/.config/hearth; echo cpu > ~/.config/hearth/apps-renderer'))
time.sleep(45)
settle()

# ---- saved passwords: made and opened by signing in, encrypted, never in a log
RINGS = '/home/%s/.local/share/keyrings' % ME
SECRET = 'a-word-only-the-test-knows'


def saved(limit=15):
    """What an app gets back for what the test saved."""
    return pc.run(as_me('timeout %d secret-tool lookup test hearth' % limit), limit + 15)[0].strip().split('\n')[-1]


check('signing in made an encrypted place for passwords', pc.until('head -c 12 %s/login.keyring | grep -q GnomeKeyring' % RINGS, 10), pc.run('ls -la %s; grep -h gkr-pam /run/log/*.log | tail -5; ps -u %s -o args= | grep keyring' % (RINGS, ME))[0])
t = pc.run(as_me('printf %s | timeout 20 secret-tool store --label="From the test" test hearth' % SECRET), 40)
check('an app can save a password', t[1] == 0, t)
check('and gets it back', saved() == SECRET, saved())
check('the file doesn\'t show it, and is only theirs', pc.run('grep -c %s %s/login.keyring; stat -c %%a %s/login.keyring' % (SECRET, RINGS, RINGS))[0].split() == ['0', '600'], pc.run('ls -la ' + RINGS)[0])
check('its second copy is made', pc.until('cmp -s %s/login.keyring %s/login.keyring.bak' % (RINGS, RINGS), 10), pc.run('ls -la ' + RINGS)[0])
t = pc.run(as_me('python3 /usr/share/nimbus/desktop/shell/hearth-secrets status; python3 /usr/share/nimbus/desktop/shell/hearth-secrets list'), 40)[0]
check('Settings\' Passwords page can list it', '"running": true' in t and 'From the test' in t and '"protected": true' in t, t)
t = pc.run(as_me('busctl --user get-property org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Secret version'), 40)[0]
check('Flatpak apps can ask for theirs', re.search(r'u \d', t), t)

# ---- the app menu and its search
pc.key('meta_l')
check('the Windows key opens the app menu', pc.until(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call focus state | grep -q "launcher..{.shown.:true"'), 10), state('focus'))
time.sleep(2)
pc.see('hearth-scratch-use-02-menu')
say('apps in the menu: ' + ipc('launcher listed').replace('\n', ' ')[:900])
pc.type('night')
time.sleep(3)
pc.see('hearth-scratch-use-03-search')
check('typing in it searches (night light is in Display)', pc.shows('Display'), pc.words[:300])
pc.key('esc', 'esc')
time.sleep(1)
ipc('launcher close')
pc.key('meta_l')
time.sleep(2)
pc.type('settings')
time.sleep(3)
pc.key('ret')
check('and Enter opens what was found (Settings)', pc.until('pgrep -u %s -f hearth-settings-app' % ME, 10) or state('settings').get('shown'), state('settings'))
time.sleep(4)
pc.see('hearth-scratch-use-08-settings')
pc.key('alt-f4')
check('Alt+F4 closes it', pc.until('! pgrep -u %s -f hearth-settings-app' % ME, 8))

# ---- quick settings, volume, notifications
pc.key('meta_l-a')
time.sleep(3)
pc.see('hearth-scratch-use-04-quick')
check('Win+A opens quick settings', state('focus').get('quick', {}).get('shown') is True, state('focus'))
pc.key('esc')
time.sleep(1)
vol = 'wpctl get-volume @DEFAULT_AUDIO_SINK@'
before = pc.run(as_me(vol))[0]
pc.key('volumedown', 'volumedown')
time.sleep(1)
pc.see('hearth-scratch-use-05-volume')
after = pc.run(as_me(vol))[0]
check('the volume keys change the volume', 'Volume' in after and before != after, before + ' -> ' + after)
pc.run(as_me('gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify Test 0 "" "Hello from a program" "A notification, as apps send them" "[]" "{}" 8000'))
time.sleep(1.5)
pc.see('hearth-scratch-use-06-notification')
check('a program\'s notification shows', pc.shows('Hello from a program'), pc.words[:300])
pc.key('meta_l-n')
time.sleep(3)
pc.see('hearth-scratch-use-07-notifications')
check('Win+N shows what came', pc.shows('Hello from'), pc.words[:300])
pc.key('esc')
time.sleep(1)

# ---- Settings, by its own list with the mouse
pc.key('meta_l-i')
time.sleep(4)
pc.see('hearth-scratch-use-08-settings')
for word, on in (('Personalization', 'Look'), ('Network', 'Wi-Fi'), ('Accounts', 'Your account'), ('Accessibility', 'Text size'), ('System', 'Display')):
    pc.see('pages/list')
    if check('"%s" is in Settings\' list' % word, pc.press(word, right=pc.w * 0.3), pc.words[:300]):
        time.sleep(1.5)
        pc.see('pages/click-' + word.lower())
        check('a click on it opens it', pc.shows(on), pc.words[:300])

# ---- every page
js = 'const fs=require("fs");eval(fs.readFileSync(%s,"utf8").replace(".pragma library","")+";console.log(JSON.stringify(PAGES.filter(p=>!p.link&&!p.live).map(p=>[p.id,p.label])))")' % json.dumps(os.path.join(SHELL, 'settings-pages.js'))
PAGES = json.loads(subprocess.run(['node', '-e', js], capture_output=True, text=True, check=True).stdout)
if not os.environ.get('USE_EVERY_PAGE'):      # (all 146 take 17 minutes: scratch-qt-use.yml does that; every seventh one here)
    PAGES = PAGES[::7]
for n, (page, label) in enumerate(PAGES):
    at = warnings()
    pc.point(pc.w / 2 + n % 7, pc.h - 4)      # (somebody's here: the screen turns off after 10 minutes without a hand on anything)
    ipc('settings page ' + page)
    time.sleep(2.5)
    pc.see('pages/%03d-%s' % (n, page))
    said = pc.run('tail -n +%d /run/user/1000/nimbus-shell.log' % (at + 1))[0]
    said = [re.sub(r'\x1b\[[0-9;]*m', '', x).strip() for x in said.split('\n')]
    said = [x[:300] for x in said if re.match(r'\s*(WARN|ERROR)', x)]
    word = max(re.findall(r'[A-Za-z]{3,}', label) or [label], key=len)
    if len(pc.words) < 60:
        check('Settings › ' + label, False, pc.words[:260])
    elif not pc.shows(word):
        say('(%s opens as part of another page: %s)' % (label, pc.words[60:200]))
    raw = re.search(r'.{0,60}(Errno|Traceback|No such file|Error:|undefined|\bnull\b|\bNaN\b).{0,80}', pc.words)
    if raw:
        check('Settings › %s says it in plain words' % label, False, raw[0])
    many = pc.run('pgrep -u %s -xc hearth-settings' % ME)[0]
    if many.isdigit() and int(many) > 2 and 'Settings windows' not in ' '.join(fails):
        check('not more than two Settings windows (Home server has its own), here %s' % many, False)
    for x in said[:4]:
        print('    %s: %s' % (page, x), flush=True)
say('%d pages of Settings opened' % len(PAGES))
# ---- the look, the wallpaper and the accent, with the mouse
kept = 'cat /home/%s/.local/share/nimbus/desktop.json' % ME
ipc('settings page appearance')
time.sleep(3)
pc.see('hearth-scratch-use-09-personalization')
p = pc.where('Cabin', left=pc.w * 0.3)
if check('the looks are there to pick', p is not None, pc.words[:300]):
    pc.click(p[0], p[1] - 40)
    time.sleep(3)
    check('a click on Cabin picks that look', '"look": "cabin"' in pc.run(kept)[0].replace('":"', '": "'), pc.run(kept)[0][:300])
    pc.see('hearth-scratch-use-09b-look')
p = pc.scroll_to('Accent colour', pc.w * 0.6, pc.h * 0.6)
pc.see('hearth-scratch-use-09a-accent')
if check('the accent and the wallpapers are there to pick', p is not None, pc.words[:400]):
    def picks(what, spots):
        before = after = pc.run(kept)[0]
        for x, y in spots:
            pc.click(x, y)
            time.sleep(2)
            after = pc.run(kept)[0]
            if after != before and '"%s"' % what in after:
                break
        check('a click picks another %s, and it\'s kept' % what, after != before and '"%s"' % what in after, after[:300])
        pc.see('hearth-scratch-use-09a-' + what)
    picks('accent', [(pc.w * x, p[1] + 10) for x in (0.78, 0.81, 0.84, 0.75, 0.87)])
    # The Wallpaper row (just above the accent) opens its pictures below it.
    pc.click(pc.w * 0.6, p[1] - 68)
    time.sleep(3)
    pc.see('pages/walls')
    w = pc.where('show up here too', left=pc.w * 0.3)
    check('the wallpapers open under their row', w is not None, pc.words[:400])
    if w:
        picks('wallpaper', [(pc.w * x, w[1] + dy) for dy in (90, 200) for x in (0.58, 0.72, 0.44)])
pc.key('alt-f4')
time.sleep(2)
pc.see('hearth-scratch-use-09c-new-look')

# (Home server's own window, which one of the pages opened, is closed too)
if pc.shows('Home server'):
    pc.key('alt-f4')
    time.sleep(1.5)
    pc.see('pages/list')
    check('Alt+F4 closes Home server\'s window', not pc.shows('Server mode'), pc.words[:200])
# ---- a file picked in an app's own "which file?" window
pc.run(as_me('mkdir -p ~/Pictures; cp "$(find /usr/share/nimbus /usr/share/hearth -name "*.png" -size +20k | head -1)" ~/Pictures/pickme.png'))
ipc('settings page appearance')
time.sleep(3)
p = pc.scroll_to('Accent colour', pc.w * 0.6, pc.h * 0.6)
if p:
    pc.click(pc.w * 0.6, p[1] - 68)
    time.sleep(2)
p = pc.scroll_to('Choose a picture', pc.w * 0.6, pc.h * 0.6)
if check('"Choose a picture" is under the wallpapers', p is not None, pc.words[:400]):
    pc.click(*p)
    time.sleep(5)
    pc.see('hearth-scratch-use-16-picker')
    if check('it opens the picker, on Pictures', pc.shows('pickme'), pc.words[:400]):
        p = pc.where('pickme')
        if p:
            pc.click(p[0], p[1] - 30)
            time.sleep(1)
            pc.see('hearth-scratch-use-16b-picked')
            pc.key('ret')
        check('the picture picked is the wallpaper', pc.until(kept + ' | grep -q pickme.png', 10), pc.run(kept)[0][:400])
time.sleep(2)

# ---- windows with the mouse: moved by the title bar, made smaller at the edge; Alt+Tab
pc.see('pages/list')
a = pc.where('Hearth Settings', bottom=pc.h * 0.3)
if check('Settings has a title bar', a is not None, pc.words[:200]):
    pc.drag(a[0] + 200, a[1], a[0] + 260, a[1] + 60)
    time.sleep(1)
    pc.see('hearth-scratch-use-17-moved')
    b = pc.where('Hearth Settings')
    check('dragging the title bar moves the window', b is not None and 40 <= b[0] - a[0] <= 80 and 40 <= b[1] - a[1] <= 80, (a, b))
    b = b or a
    n = pc.where('Find a setting') or (0, 0)
    # (its left edge is 92 dots left of the middle of its title)
    for inside in (1, 2, 3, 5, 0):
        edge = b[0] - 92 + inside
        pc.drag(edge, pc.h * 0.5, edge + 120, pc.h * 0.5)
        pc.see('hearth-scratch-use-18-resized')
        m = pc.where('Find a setting') or (0, 0)
        if m[0] - n[0] > 60:
            break
    check('dragging its edge makes it smaller', 60 < m[0] - n[0] < 180, (n, m))
pc.key('meta_l-e')
time.sleep(6)
pc.see('pages/list')
check('Files is in front', pc.shows('Downloads') and not pc.shows('Personalization'), pc.words[:300])
pc.hold('alt', True)
pc.hold('tab', True)
pc.hold('tab', False)
time.sleep(1)
pc.see('hearth-scratch-use-19-alt-tab')
pc.hold('alt', False)
time.sleep(1.5)
pc.see('hearth-scratch-use-19b-switched')
check('Alt+Tab brings the window before to the front', pc.shows('Personalization'), pc.words[:300])
pc.key('alt-f4')
time.sleep(1.5)
pc.see('pages/list')
pc.key('alt-f4')
time.sleep(1.5)

# ---- Files and a terminal
pc.key('meta_l-e')
time.sleep(6)
pc.see('hearth-scratch-use-10-files')
check('Win+E opens Files', pc.shows('Documents', 'Downloads'), pc.words[:300])
pc.key('ctrl-shift-n')
time.sleep(1.5)
pc.type('From the test')
pc.key('ret')
check('a new folder made in Files is there', pc.until('ls -d /home/%s/"From the test"' % ME, 8), pc.run('ls /home/%s' % ME)[0])
pc.see('hearth-scratch-use-10b-files')
pc.key('meta_l-right')
time.sleep(1.5)
pc.key('meta_l-ret')
time.sleep(5)
pc.see('hearth-scratch-use-11-terminal')
pc.type('echo typed in a terminal')
pc.key('shift-dot')
pc.type('from-terminal.txt')
pc.key('ret')
check('Win+Enter opens a terminal that does what\'s typed', pc.until('grep -q "typed in a terminal" /home/%s/from-terminal.txt' % ME, 8), pc.run('ps -u %s -o comm= | sort | uniq | tr "\\n" " "' % ME)[0])
pc.key('meta_l-left')
time.sleep(1.5)
pc.see('hearth-scratch-use-12-snapped')

# ---- a new sign-in password: the saved passwords open with it too
NEW = 'other horse 8'
t = pc.run("""printf '{"old": "%s", "new": "%s"}\\n' | PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-admin password""" % (PASSWORD, NEW), 60)[0]
check('the saved passwords get the new password too', '"keyring": true' in t, t)
if not check('the new password is the account\'s', '"ok": true' in t, t):
    NEW = PASSWORD      # (it wasn't changed: what follows is tried with the one that is)
check('and they\'re still open', saved() == SECRET, saved())

# ---- lock and unlock
pc.key('meta_l-l')
check('Win+L locks', pc.until(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state | grep -q "locked.:true"'), 15))
time.sleep(3)
pc.see('hearth-scratch-use-13-locked')
pc.type(NEW)
pc.key('ret')
check('the password unlocks', pc.until(as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state | grep -q "locked.:false"'), 20))
time.sleep(1)


def power(word):
    """The power menu, and a click on one of its words."""
    pc.key('ctrl-alt-delete')
    time.sleep(3)
    pc.see('hearth-scratch-use-14-power')
    p = pc.where(word)
    if check('the power menu has ' + word, p is not None, pc.words[:300]):
        pc.click(*p)
        time.sleep(3)
    return bool(p)


def sign_in(password):
    time.sleep(5)
    pc.type(password)
    pc.key('ret')
    if not check('signed in again', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120), pc.run('tail -5 /run/log/greeter.log')[0]):
        pc.see('hearth-scratch-use-nothing')
        finish()
    time.sleep(12)


def mantel_said():
    log = pc.run('cat /run/user/1000/nimbus-shell.log', 60)[0]
    open('mantel.log', 'w').write(log)
    warn = {}
    for x in log.split('\n'):
        x = re.sub(r'\d{2,}', 'N', re.sub(r'\x1b\[[0-9;]*m', '', x).strip())
        if re.match(r'(WARN|ERROR)', x):
            warn[x] = warn.get(x, 0) + 1
    say('Mantel said %d different warnings:' % len(warn))
    for x, n in sorted(warn.items(), key=lambda v: -v[1])[:150]:
        print('  MANTEL %dx %s' % (n, x[:420]), flush=True)


mantel_said()
# ---- signed out: the saved passwords are shut; a file a bad drive broke comes back at the next sign-in
if power('Log out'):
    pc.see('pages/log-out')
    pc.key('ret')
    if check('Log out ends at the login screen', pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)):
        check('the saved passwords are shut', pc.until('! pgrep -u %s -f gnome-keyring-daemon' % ME, 15), pc.run('ps -u %s -o args=' % ME)[0])
        check('they\'re in no log', pc.run('grep -rlE "%s|%s|%s" /run/log /var/log /home/%s/.local/share/nimbus 2>/dev/null' % (SECRET, PASSWORD, NEW, ME))[0] == '', pc.run('grep -rlE "%s|%s|%s" /run/log /var/log /home/%s/.local/share/nimbus' % (SECRET, PASSWORD, NEW, ME))[0])
        pc.run('truncate -s 90 %s/login.keyring' % RINGS)
        sign_in(NEW)
        check('the new password opens them, from the second copy of a broken file', saved() == SECRET, (saved(), pc.run('ls -la ' + RINGS)[0]))
        check('the broken one is set aside', pc.run('ls %s/login.keyring.broken' % RINGS)[1] == 0)

# ---- signing in by itself: no password was typed, so the saved passwords wait, and nothing asks; unlocking the screen opens them
UNLOCKED = as_me('quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state | grep -q "locked.:false"')


def restart():
    mark = os.path.getsize('console-use.log')
    if not power('Restart'):
        return False
    end = time.time() + 90
    again = False
    while time.time() < end and not again:
        again = b'is up' in open('console-use.log', 'rb').read()[mark:]
        time.sleep(1)
    return check('Restart restarts the PC', again, open('console-use.log', errors='replace').read()[-1500:]) and pc.listen()


def to_login_screen():
    if not power('Log out'):
        return False
    pc.key('ret')
    return check('Log out ends at the login screen', pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60))


def unlock(password):
    pc.key('meta_l-l')
    if not pc.until(UNLOCKED.replace(':false', ':true'), 15):
        return False
    time.sleep(3)
    pc.type(password)
    pc.key('ret')
    return pc.until(UNLOCKED, 40)


t = pc.run('PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-admin autologin on; hearth-people signin')[0]
say('signing in by itself: ' + t)
if restart():
    check('signed in by itself, the desktop comes without a question', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150), pc.run('tail -5 /run/log/greeter.log; hearth-people signin')[0])
    time.sleep(20)
    pc.take_mouse()
    pc.point(pc.w / 2, pc.h / 2)
    pc.see('hearth-scratch-use-21-by-itself')
    check('and no window asks for a password', pc.run('pgrep -f gcr-prompter')[1] != 0 and not pc.shows('keyring', 'Unlock'), pc.words[:300])
    check('the lock screen opens after it', unlock(NEW))
    # (asked without opening its window; the screen opens first, then they do: working out the key takes a moment)
    OPEN = as_me('busctl --user get-property org.freedesktop.secrets /org/freedesktop/secrets/collection/login org.freedesktop.Secret.Collection Locked | grep -q false')
    check('and the saved passwords with it', pc.until(OPEN, 15), pc.run('grep -h gkr-pam /run/log/*.log | tail -5; ps -u %s -o args= | grep keyring' % ME)[0])
    check('an app gets what it saved', saved() == SECRET, saved())
    # ---- a keyring that's stuck doesn't keep them out: at the lock screen, then at the login screen
    pc.run('pkill -STOP -u %s -f gnome-keyring-daemon' % ME)
    check('a stuck keyring: the lock screen still opens', unlock(NEW))
    pc.run('pkill -KILL -u %s -f gnome-keyring-daemon' % ME)
    pc.run('PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-admin autologin off')
    if to_login_screen():
        pc.run("mv /bin/gnome-keyring-daemon /bin/gkd-real; printf '#!/bin/sh\\nexec sleep 300\\n' > /bin/gnome-keyring-daemon; chmod 755 /bin/gnome-keyring-daemon")
        sign_in(NEW)
        say('ok   a keyring that never starts: signed in without it')
        pc.run('mv /bin/gkd-real /bin/gnome-keyring-daemon; pkill -u %s -x sleep' % ME)

# ---- an administrator gives them another password: nothing is lost, they're asked for the one before
LAST = 'third horse 9'
if to_login_screen():
    pc.run('echo "%s:%s" | chpasswd' % (ME, LAST))
    sign_in(LAST)
    pc.run(as_me('(secret-tool lookup test hearth > /tmp/asked 2>&1 &)'))
    time.sleep(6)
    pc.see('hearth-scratch-use-20-keyring-asks')
    check('a window asks for the password before', pc.shows('keyring', 'Unlock', 'Authentication'), pc.words[:400])
    pc.type(NEW)
    pc.key('ret')
    check('and with it everything is still there', pc.until('grep -q %s /tmp/asked' % SECRET, 15), pc.run('cat /tmp/asked')[0])
    time.sleep(1)
if power('Shut down'):
    try:
        pc.p.wait(90)
        check('a click on it turns the PC off', True)
    except subprocess.TimeoutExpired:
        pc.see('hearth-scratch-use-15-not-off')
        check('a click on it turns the PC off', False, pc.words[:300])
finish()
