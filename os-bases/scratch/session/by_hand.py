#!/usr/bin/env python3
"""The installer on a virtual PC's screen, used with one thing in the hands: a keyboard, a controller, a mouse or a finger (drive_install.py, drive_move.py).
It steers by what the installer says of itself in a test's virtual PC (/run/log/installer.log)."""
import hashlib
import re
import time

from pc import check, say

KEYS = ['1234567890', 'qwertyuiop', 'asdfghjkl-', ' zxcvbnm.']     # the installer's own keyboard (osk-ROW-KEY)
DIRS = ('down', 'right', 'up', 'left')


# What's new in the log since line N, and its sum. Over 2 MB a log is put aside (LOG.1) and goes on empty (init/src/services.rs, rotate): the
# end of the old one is read too. The installer says where something is only when it moves, so one line lost there and the finger went where
# the time zones had been (run 52112062461).
SINCE = '''f=%s; n=%d; o=/tmp/said-since; : > $o
[ $(wc -l < $f) -ge $((n - 1)) ] || { tail -n +$n $f.1 >> $o 2>/dev/null; echo @@emptied >> $o; n=1; }
tail -n +$n $f >> $o; cat $o; echo "@@sum $(md5sum < $o | cut -c1-32)"'''


class Installer:
    """The installer on the virtual PC's screen, and one way of using it."""
    LOG = '/run/log/installer.log'

    def __init__(self, pc, how):
        self.pc, self.how = pc, how
        self.line, self.at, self.focus = 1, '', ''
        self.here, self.stops, self.boxes, self.size = [], {}, {}, (1280, 800)
        self.lifted, self.slowest, self.emptied = 0, 0.0, 0
        self.points = how in ('touch', 'mouse')     # goes straight to a spot, not from control to control

    def read(self):
        """What it said since; whether there was anything."""
        said = self.pc.run(SINCE % (self.LOG, self.line))[0]
        for _ in range(5):          # (the line drops a letter now and then, and a place with a figure missing is another place: the sum tells)
            text, _, sum_ = said.rpartition('@@sum ')
            if hashlib.md5(text.encode()).hexdigest() == sum_.strip():
                break
            said = self.pc.run('cat /tmp/said-since; echo "@@sum $(md5sum < /tmp/said-since | cut -c1-32)"')[0]
        lines = text.split('\n')[:-1]
        if '@@emptied' in lines:
            i = lines.index('@@emptied')
            self.line, self.emptied = 1 + len(lines) - i - 1, self.emptied + 1
            del lines[i]
        else:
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
        # (from Phoenix, far down America's time zones, Europe was one press further than the 60 this once had: run 52829650595)
        begun = self.focus
        for n in range(400):
            if self.focus == name:
                if n > 40:
                    say('%d presses from %s to %s' % (n, begun, name))
                return True
            d = self.way(name)
            for _ in range(5):          # (a screen that just changed says what's on it when it's drawn)
                if d:
                    break
                time.sleep(0.5)
                self.settle()
                d = self.way(name)
            if not d and self.how == 'keys' and name in self.here:
                d = 'tab'           # (the arrows stay in a field's text: from there it's Tab, as everywhere)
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
            self.tries.append('%s/%s' % (self.stops.get(name, ['?', '?'])[1], self.stops.get('rg-Europe', ['?', '?'])[1]))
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
            check('%s can be reached with the %s on "%s"' % (name, self.how, self.at), False, 'focus %s, here %s' % (self.focus, ' '.join(self.here)[:60]) + (' · each try, where it and the regions were: %s · it is at %s, the screen %s, fingers: %s' % (' '.join(self.tries[-20:]), self.stops.get(name), self.size, self.pc.run("grep -E '^(finger|wheel|mouse)' /run/log/installer.log | tail -6")[0]) if self.points else ''))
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
