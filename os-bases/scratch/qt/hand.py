"""The virtual PC with a mouse as well as a keyboard, for use.py and day.py: QEMU's tablet, told where to point by place or by what's
written there (read back off a picture)."""
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'session'))
from pc import Pc, check, fails, say  # noqa: E402


class Hand(Pc):
    def lost(self):
        """The screen can't be pictured any more: nothing more to try (use.py and day.py say what there is to say first)."""
        self.p.kill()
        sys.exit(1)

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
            self.lost()
        with open(name + '.png', 'rb') as f:
            b = f.read(24)
        self.w, self.h = int.from_bytes(b[16:20], 'big'), int.from_bytes(b[20:24], 'big')
        self.last = name
        return n

    def where(self, words, left=0, top=0, right=9999, bottom=9999, exact=False):
        """The middle of these words on the last picture (its first place in this part of the screen), or None. exact: whole words
        in the same letters, not part of a longer one."""
        for how in ('cat', 'ppmtopgm | pnminvert | pnmnorm -bpercent 2 -wpercent 40 2>/dev/null', 'ppmtopgm | pnmnorm -bpercent 40 -wpercent 2 2>/dev/null', 'ppmtopgm | pamthreshold -simple -threshold=0.35 | pamtopnm'):
            p = self.read(words, how, left, top, right, bottom, exact)
            if p:
                return p
        return None

    def find(self, words, tries=3, **part):
        """The same on pictures taken now, a few times (something that's still moving, or a letter read wrong)."""
        for _ in range(tries):
            self.see('pages/list')
            p = self.where(words, **part)
            if p:
                return p
            time.sleep(1.5)
        return None

    def read(self, words, how, left, top, right, bottom, exact):
        t = subprocess.run('pngtopnm %s.png | %s | pnmscale 2 | tesseract stdin stdout --psm 11 tsv 2>/dev/null' % (self.last, how), shell=True, capture_output=True, text=True).stdout
        rows = [r.split('\t') for r in t.split('\n')[1:]]
        rows = [(r[11].strip() if exact else r[11].strip().lower(), *[int(v) / 2 for v in r[6:10]]) for r in rows if len(r) > 11 and r[11].strip()]
        want = words.split() if exact else words.lower().split()
        for i in range(len(rows)):
            part = rows[i:i + len(want)]
            if len(part) == len(want) and all(w == p[0] if exact else w in p[0] for w, p in zip(want, part)):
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
