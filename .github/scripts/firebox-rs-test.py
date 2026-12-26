#!/usr/bin/python3
"""Today's Firebox (C, from labwc) and Firebox in Rust (hosts/firebox-rs) side by side: the same script on both, with the
same files Mantel gives today's (hosts/linux/desktop/labwc/rc.xml and the rest), then every window's place, state and
order, what each offers, and the pictures compared. Run inside Hearth OS's image by firebox-rs.yml.

  firebox-rs-test.py OUT [--only PART,PART]

OUT gets results.txt ("ok NAME: what" and "FAIL NAME: what"; the last line is the count), states.json (all that was
measured on both), and the pictures: NAME-today.png, NAME-rust.png.
Today's Firebox is the answer sheet, and a check passes only when the Rust one does the same. What isn't a comparison
is never counted as one: "both sides showed nothing" is a "left out" line, starting and ending are "run" lines. A
picture that's missing, empty or (nearly) one color is a FAIL of its own on the side it happened: there's a wallpaper
of many colors behind everything, so no true picture is ever blank.
"""
import json
import os
import re
import shutil
import signal
import socket
import struct
import subprocess
import sys
import time
import traceback
import zlib
import xml.etree.ElementTree as ET

OUT = sys.argv[1]
ONLY = sys.argv[sys.argv.index('--only') + 1].split(',') if '--only' in sys.argv else None
HERE = os.path.dirname(os.path.abspath(__file__))
MANTEL = '/mantel'
W, H = 1280, 720
BASE = '/tmp/sbs'
CONF = BASE + '/conf'
SAID = BASE + '/said'       # what the shortcuts' commands were asked to do
BLUE, GREEN, RED = 2, 1, 0
# in every test window, a few lines down: 20 blocks of other colors, so a window as big as the screen isn't one flat color
MARKS = "printf '\\n\\n\\n'; for l in 1 2 3; do printf '   '; i=20; while [ $i -lt 40 ]; do printf '\\033[48;5;%dm  \\033[0m' $((i * 5)); i=$((i+1)); done; printf '\\n'; done; "
COLORS = {'blue': ('2060ff', BLUE), 'green': ('20c040', GREEN), 'red': ('e03020', RED)}
base_env = dict(os.environ, LIBGL_ALWAYS_SOFTWARE='1', GBM_ALWAYS_SOFTWARE='1', WLR_RENDERER_ALLOW_SOFTWARE='1',
                WLR_LIBINPUT_NO_DEVICES='1', LIBSEAT_BACKEND='noop', LC_ALL='C.UTF-8', QSG_RHI_BACKEND='opengl',
                NIMBUS_SHARE=MANTEL, SBS_SAID=SAID, PATH=BASE + '/bin:' + os.environ.get('PATH', ''))
for k in ('WAYLAND_DISPLAY', 'DISPLAY', 'WLR_DRM_DEVICES', 'WLR_RENDER_DRM_DEVICE'):
    base_env.pop(k, None)


# ------------------------------------------------------------------------------------------------- the Wayland wire

def pack_text(s):
    b = s.encode() + b'\0'
    return struct.pack('<I', len(b)) + b + b'\0' * (-len(b) % 4)


def read_text(body, at=0):
    n = struct.unpack_from('<I', body, at)[0]
    return body[at + 4:at + 3 + n].decode(errors='replace') if n else '', at + 4 + n + (-n % 4)


class Wire:
    """One connection to a compositor, by hand (nothing to install)."""
    def __init__(self, env):
        name = env['WAYLAND_DISPLAY']
        self.s = socket.socket(socket.AF_UNIX)
        self.s.settimeout(10)
        self.s.connect(os.path.join(env['XDG_RUNTIME_DIR'], name))
        self.buf, self.next, self.on, self.globals, self.error = b'', 2, {}, {}, None
        self.registry = self.id(self._registry)
        self.send(1, 1, struct.pack('<I', self.registry))
        self.sync()

    def id(self, handler=None):
        i = self.next
        self.next += 1
        self.on[i] = handler
        return i

    def send(self, obj, op, body=b''):
        self.s.sendall(struct.pack('<II', obj, (8 + len(body)) << 16 | op) + body)

    def _registry(self, op, body):
        if op == 0:
            number = struct.unpack_from('<I', body)[0]
            name, at = read_text(body, 4)
            self.globals.setdefault(name, []).append((number, struct.unpack_from('<I', body, at)[0]))

    def bind(self, name, version, handler=None):
        number, has = self.globals[name][0]
        i = self.id(handler)
        self.send(self.registry, 0, struct.pack('<I', number) + pack_text(name) + struct.pack('<II', min(version, has), i))
        return i

    def pump(self, until):
        while not until() and not self.error:
            while len(self.buf) >= 8:
                obj, word = struct.unpack_from('<II', self.buf)
                size = word >> 16
                if len(self.buf) < size:
                    break
                body, self.buf = self.buf[8:size], self.buf[size:]
                if obj == 1 and word & 0xffff == 0:
                    self.error = read_text(body, 8)[0]
                h = self.on.get(obj)
                if h:
                    h(word & 0xffff, body)
            if until() or self.error:
                return
            got = self.s.recv(65536)
            if not got:
                self.error = 'gone'
                return
            self.buf += got

    def sync(self):
        done = []
        self.send(1, 0, struct.pack('<I', self.id(lambda op, body: done.append(1))))
        self.pump(lambda: done)

    def close(self):
        self.s.close()


STATES = {0: 'maximized', 1: 'minimized', 2: 'activated', 3: 'fullscreen'}


class Taskbar(Wire):
    """What Mantel's taskbar is told (zwlr_foreign_toplevel_management)."""
    def __init__(self, env):
        super().__init__(env)
        self.windows = {}
        self.manager = self.bind('zwlr_foreign_toplevel_manager_v1', 3, self._manager)
        self.sync()
        self.sync()

    def _manager(self, op, body):
        if op == 0:
            i = struct.unpack('<I', body[:4])[0]
            w = self.windows[i] = {'title': '', 'app': '', 'state': [], 'closed': False}

            def handle(op, body, w=w):
                if op == 0:
                    w['title'] = read_text(body)[0]
                elif op == 1:
                    w['app'] = read_text(body)[0]
                elif op == 4:
                    n = struct.unpack_from('<I', body)[0] // 4
                    w['state'] = sorted(STATES.get(v, str(v)) for v in struct.unpack_from('<%dI' % n, body, 4))
                elif op == 6:
                    w['closed'] = True
            self.on[i] = handle

    def list(self):
        return sorted(({k: w[k] for k in ('title', 'app', 'state')} for w in self.windows.values() if not w['closed']),
                      key=lambda w: (w['title'], w['app']))

    def ask(self, title, op, body=b''):
        for i, w in self.windows.items():
            if w['title'] == title and not w['closed']:
                if op == 'activate':
                    seat = self.bind('wl_seat', 1)
                    self.send(i, 4, struct.pack('<I', seat))
                else:
                    self.send(i, {'set_maximized': 0, 'unset_maximized': 1, 'set_minimized': 2, 'unset_minimized': 3, 'close': 5}[op], body)
        self.sync()


class Desktops(Wire):
    """What Mantel's desktop buttons are told (ext-workspace-v1)"""
    def __init__(self, env):
        super().__init__(env)
        self.desktops = {}
        self.manager = self.bind('ext_workspace_manager_v1', 1, self._manager)
        self.sync()
        self.sync()

    def _manager(self, op, body):
        if op != 1:
            return
        i = struct.unpack('<I', body[:4])[0]
        d = self.desktops[i] = {'name': '', 'active': False, 'gone': False}

        def handle(op, body, d=d):
            if op == 1:
                d['name'] = read_text(body)[0]
            elif op == 3:
                d['active'] = bool(struct.unpack('<I', body[:4])[0] & 1)
            elif op == 5:
                d['gone'] = True
        self.on[i] = handle

    def list(self):
        return [(d['name'], d['active']) for d in self.desktops.values() if not d['gone']]

    def go(self, name):
        for i, d in self.desktops.items():
            if d['name'] == name:
                self.send(i, 1)
        self.send(self.manager, 0)
        self.sync()


# --------------------------------------------------------------------------------------------------- pictures

class Picture:
    def __init__(self, path):
        b = open(path, 'rb').read()
        m = re.match(rb'P6\s+(\d+)\s+(\d+)\s+(\d+)\s', b)
        self.w, self.h, self.px = int(m.group(1)), int(m.group(2)), b[m.end():]

    def at(self, x, y):
        i = (y * self.w + x) * 3
        return tuple(self.px[i:i + 3])

    def find(self, color):
        """The box around every pixel of exactly this color: [x, y, w, h]"""
        want = bytes.fromhex(color)
        x1, y1, x2, y2 = self.w, self.h, -1, -1
        for y in range(self.h):
            row = self.px[y * self.w * 3:(y + 1) * self.w * 3]
            a = row.find(want)
            while a >= 0 and a % 3:
                a = row.find(want, a + 1)
            if a < 0:
                continue
            z = row.rfind(want)
            while z % 3:
                z = row.rfind(want, 0, z + 2)
            x1, y1, x2, y2 = min(x1, a // 3), min(y1, y), max(x2, z // 3), y
        return [x1, y1, x2 - x1 + 1, y2 - y1 + 1] if x2 >= 0 else None

    def blank(self):
        """Fewer than 12 colors on a grid over the whole picture: nothing was drawn. The wallpaper has hundreds, and a
        window that covers all of it has its own row of 20 (MARKS)."""
        return len({self.at(x, y) for y in range(2, self.h, 6) for x in range(2, self.w, 6)}) < 12

    def save_png(self, path):
        line = self.w * 3
        rows = b''.join(b'\0' + self.px[y * line:(y + 1) * line] for y in range(self.h))
        part = lambda kind, body: struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body))
        with open(path, 'wb') as f:
            f.write(b'\x89PNG\r\n\x1a\n' + part(b'IHDR', struct.pack('>IIBBBBB', self.w, self.h, 8, 2, 0, 0, 0))
                    + part(b'IDAT', zlib.compress(rows, 6)) + part(b'IEND', b''))

    def apart(self, other):
        """How much two pictures differ: the share of pixels off by more than 24 of 255 in some color"""
        if (self.w, self.h) != (other.w, other.h):
            return 1.0
        n = 0
        a, b = memoryview(self.px), memoryview(other.px)
        line = self.w * 3
        for y in range(self.h):
            p, q = a[y * line:(y + 1) * line], b[y * line:(y + 1) * line]
            if p == q:
                continue
            for i in range(0, line, 3):
                if abs(p[i] - q[i]) > 24 or abs(p[i + 1] - q[i + 1]) > 24 or abs(p[i + 2] - q[i + 2]) > 24:
                    n += 1
        return n / (self.w * self.h)


# ------------------------------------------------------------------------------------------------ one of the two

class Side:
    def __init__(self, name):
        self.name = name        # today, rust
        self.home, self.run_dir = '%s/%s-home' % (BASE, name), '%s/%s-run' % (BASE, name)
        self.states, self.windows, self.proc, self.how = {}, [], None, None
        self.env = dict(base_env, HOME=self.home, XDG_RUNTIME_DIR=self.run_dir, XDG_CONFIG_HOME=self.home + '/.config',
                        XDG_DATA_HOME=self.home + '/.local/share')
        os.makedirs(self.home + '/.config/hearth', exist_ok=True)

    def conf(self, text):
        with open(self.home + '/.config/hearth/firebox.conf', 'w') as f:
            f.write(text)

    def start(self, conf=None, size=(W, H)):
        conf = conf or CONF
        # Both on the pretend graphics card's own screen (vkms). Today's can't run headless on GitHub's machines (its card
        # hands out no memory: "CREATE_DUMB failed: Permission denied"); the Rust one can, and then the results say so.
        cards = ['/dev/dri/' + n for n in sorted(os.listdir('/dev/dri')) if n.startswith('card')] if os.path.isdir('/dev/dri') else []
        ways = [self.how] if self.how is not None else ['drm:' + c for c in cards] + ['headless:']
        for how in ways:
            if self._start(how, conf, size):
                self.how = how
                return True
            self.stop()
        return False

    def _start(self, how, conf, size):
        shutil.rmtree(self.run_dir, ignore_errors=True)
        os.makedirs(self.run_dir, mode=0o700)
        self.env.pop('WAYLAND_DISPLAY', None)
        e = dict(self.env)
        if self.name == 'today':
            cmd = ['/fb/firebox', '-V', '-C', conf]
            kind, card = how.split(':', 1)
            if kind == 'drm':
                e.update(WLR_BACKENDS='drm', WLR_DRM_DEVICES=card)
            else:
                e.update(WLR_BACKENDS='headless', WLR_HEADLESS_OUTPUTS='1', **({'WLR_RENDER_DRM_DEVICE': card} if card else {}))
        else:
            kind, card = how.split(':', 1)
            cmd = ['/fb/firebox-rs', *(['--tty-udev'] if kind == 'drm' else ['--headless', '--size', '%dx%d' % size]), '-C', conf]
            if kind == 'drm':
                e['FIREBOX_RS_DRM_DEVICE'] = card
        self.log = open('%s/%s.log' % (OUT, self.name), 'a')
        self.log.write('---- %s\n' % ' '.join(cmd))
        self.log.flush()
        self.proc = subprocess.Popen(cmd, env=e, stdout=self.log, stderr=self.log)
        for _ in range(100):
            names = [n for n in os.listdir(self.run_dir) if re.fullmatch(r'wayland-\d+', n)]
            if names or self.proc.poll() is not None:
                break
            time.sleep(0.1)
        if not names or self.proc.poll() is not None:
            return False
        self.env['WAYLAND_DISPLAY'] = names[0]
        for _ in range(15):
            time.sleep(0.5)
            out = self.run('wlr-randr')
            if 'Enabled: yes' in out:
                break
        else:
            return False
        self.screen = out.split()[0]
        if how.startswith('drm'):
            for flag in ('--mode', '--custom-mode'):
                self.run('wlr-randr', '--output', self.screen, flag, '%dx%d' % size)
                time.sleep(0.5)
                if re.search(r'%dx%d px.*current' % size, self.run('wlr-randr')):
                    break
            else:
                return False
        time.sleep(0.5)
        return self.alive() and self.backdrop(size)

    def backdrop(self, size):
        """The wallpaper, and a real picture of it, before anything is tried"""
        self.wallpaper = subprocess.Popen(['quickshell', '-p', HERE + '/firebox-rs-backdrop'], env=dict(self.env, QT_QUICK_BACKEND='software'),
                                          stdout=self.log, stderr=self.log)
        for _ in range(20):
            time.sleep(0.5)
            path = self.picture('start')
            if path:
                p = Picture(path)
                if (p.w, p.h) == size and not p.blank():
                    return True
        self.log.write('---- no real picture of the wallpaper on %s\n' % self.how)
        return False

    def alive(self):
        return self.proc is not None and self.proc.poll() is None

    def stop(self):
        if getattr(self, 'wallpaper', None):
            self.wallpaper.kill()
            self.wallpaper.wait()
            self.wallpaper = None
        if self.alive():
            self.proc.terminate()
        try:
            return self.proc.wait(20) if self.proc else None
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return 'did not stop'

    def run(self, *cmd, timeout=30):
        try:
            return subprocess.run(cmd, env=self.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout).stdout.decode(errors='replace')
        except (OSError, subprocess.TimeoutExpired) as e:
            return str(e)

    def key(self, spec):
        """A key as rc.xml writes it: W-C-Left"""
        *mods, k = spec.split('-')
        names = {'W': 'logo', 'C': 'ctrl', 'A': 'alt', 'S': 'shift'}
        cmd = ['wtype']
        for m in mods:
            cmd += ['-M', names[m]]
        cmd += ['-k', k]
        for m in reversed(mods):
            cmd += ['-m', names[m]]
        out = self.run(*cmd)
        time.sleep(0.5)
        return out

    def mouse(self, *steps):
        out = self.run('python3', HERE + '/virtual-pointer.py', *[str(s) for s in steps])
        time.sleep(0.4)
        return out

    def mouse_going(self, *steps):
        return subprocess.Popen(['python3', HERE + '/virtual-pointer.py', *[str(s) for s in steps]], env=self.env, stdout=self.log, stderr=self.log)

    def window(self, color, size='500x300', title=None, app='', script='sleep 600', *more):
        self.windows.append(subprocess.Popen(
            ['foot', '-c', '/dev/null', '-o', 'colors.background=' + COLORS[color][0], '-o', 'colors.foreground=' + COLORS[color][0],
             '-o', 'cursor.color=%s %s' % (COLORS[color][0], COLORS[color][0]), '-o', 'pad=0x0', '-T', title or color, '-a', app or 'test-' + color,
             '-w', size, *more, 'sh', '-c', MARKS + script], env=self.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        time.sleep(1.2)

    def close_all(self):
        for p in self.windows:
            if p.poll() is None:
                p.kill()
            p.wait()
        self.windows.clear()
        time.sleep(0.4)

    def picture(self, name):
        path = '%s/%s-%s.ppm' % (OUT, name, self.name)
        self.run('grim', '-t', 'ppm', path)
        return path if os.path.exists(path) and os.path.getsize(path) > 100 else None

    def see(self, name):
        """Everything there is to compare after a step"""
        s = self.states[name] = {}
        try:
            t = Taskbar(self.env)
            s['taskbar'] = t.list()
            t.close()
        except (OSError, KeyError) as e:
            s['taskbar'] = 'no: %r' % e
        try:
            d = Desktops(self.env)
            s['desktops'] = d.list()
            d.close()
        except (OSError, KeyError) as e:
            s['desktops'] = 'no: %r' % e
        path = self.picture(name)
        if path:
            p = Picture(path)
            s['boxes'] = {c: p.find(COLORS[c][0]) for c in COLORS}
        else:
            s['boxes'] = 'no picture'

    def said(self):
        try:
            return open(SAID).read().split('\n')[:-1]
        except OSError:
            return []

    def said_env(self):
        try:
            return open(SAID + '.env').read().split('\n')
        except OSError:
            return []


# --------------------------------------------------------------------------------------------------- the parts

def fresh_said():
    open(SAID, 'w').close()


def part_offers(me):
    """Every protocol, with its version"""
    w = Wire(me.env)
    me.states['offers'] = {n: max(v for _, v in l) for n, l in w.globals.items()}
    w.close()


def part_windows(me):
    """One window through every key that moves, snaps, maximizes, minimizes, and the snap layouts"""
    me.window('blue')
    me.see('open')
    for step, keys in [
            ('left', 'W-Left'), ('left-up', 'W-Up'), ('left-up-down', 'W-Down'), ('left-down', 'W-Down'), ('left-down-down', 'W-Down')]:
        me.key(keys)
        me.see('key-' + step)
    t = Taskbar(me.env)
    t.ask('blue', 'activate')
    t.close()
    time.sleep(0.6)
    me.see('taskbar-activate')
    for step, keys in [
            ('right', 'W-Right'), ('right-up', 'W-Up'), ('right-down', 'W-Down'), ('max', 'W-Up'), ('again-max', 'W-Up'),
            ('unmax', 'W-Down'), ('full', 'W-f'), ('unfull', 'W-f')]:
        me.key(keys)
        me.see('key-' + step)
    for n in range(1, 12):
        me.key('W-C-S-F%d' % n)
        me.see('snap-layout-%d' % n)
    for op in ('set_maximized', 'unset_maximized', 'set_minimized', 'unset_minimized'):
        t = Taskbar(me.env)
        t.ask('blue', op)
        t.close()
        time.sleep(0.6)
        me.see('taskbar-' + op)
    me.key('W-q')
    time.sleep(0.5)
    me.see('key-close')
    me.close_all()


def part_several(me):
    """Several windows: where new ones open, which is on top, Alt+Tab, always on top"""
    for c in ('blue', 'green', 'red'):
        me.window(c)
    me.see('three-open')
    me.key('A-Tab')
    me.see('alt-tab')
    me.key('A-Tab')
    me.see('alt-tab-back')
    me.key('W-A-t')
    t = Taskbar(me.env)
    t.ask('blue', 'activate')
    t.close()
    time.sleep(0.5)
    me.see('always-on-top')
    t = Taskbar(me.env)
    t.ask('green', 'close')
    t.close()
    time.sleep(0.5)
    me.see('one-closed')
    me.close_all()


def part_desktops(me):
    """Virtual desktops: go, send, take along"""
    me.window('blue')
    me.key('W-C-Right')
    me.see('desktop-2')
    me.window('green')
    me.see('desktop-2-window')
    me.key('W-C-Left')
    me.see('desktop-1-back')
    me.key('W-C-Left')
    me.see('desktop-no-wrap')
    me.key('W-S-2')
    me.see('desktop-send-2')
    me.key('W-C-2')
    me.see('desktop-go-2')
    me.key('W-C-S-Right')
    me.see('desktop-take-along')
    me.key('W-C-4')
    me.see('desktop-4-empty')
    t = Taskbar(me.env)
    t.ask('green', 'activate')
    t.close()
    time.sleep(0.6)
    me.see('desktop-by-taskbar')
    d = Desktops(me.env)
    d.go('Desktop 2')
    d.close()
    time.sleep(0.5)
    me.see('desktop-by-button')
    me.key('W-C-1')
    me.close_all()


def part_mouse(me):
    """Dragging, the edges and corners, resizing, the title bar's buttons, double click, menus"""
    left, right = 272, 273
    me.window('blue')
    me.see('mouse-before')
    b = me.states['mouse-before']['boxes']['blue'] or [300, 200, 500, 300]
    x, y = b[0] + b[2] // 3, b[1] - 12          # on the title bar
    me.mouse('to', x, y, 'press', left, 'sleep', 60, 'move', 40, 30, 'sleep', 60, 'move', 110, 50, 'sleep', 60, 'release', left)
    me.see('mouse-move')
    x, y = x + 150, y + 80
    for name, tx, ty in [('left', 1, 350), ('right', W - 2, 350), ('top', 640, 1), ('corner', 1, 1), ('corner-low', W - 2, H - 2)]:
        b = me.states[me.last]['boxes']['blue'] if getattr(me, 'last', None) else None
        if b:
            x, y = b[0] + b[2] // 3, b[1] - 12
        held = me.mouse_going('to', x, y, 'press', left, 'sleep', 60, 'move', 30, 30, 'sleep', 60, 'move', tx - x - 30, ty - y - 30,
                              'sleep', 3000, 'release', left)
        time.sleep(1.2)
        me.picture('drag-held-' + name)
        me.states['drag-held-' + name] = {}
        held.wait(30)
        time.sleep(0.4)
        me.see('drag-' + name)
        me.last = 'drag-' + name
    me.last = None
    b = me.states['drag-corner-low']['boxes']['blue'] or b
    x, y = b[0] + b[2] // 3, b[1] - 12
    me.mouse('to', x, y, 'press', left, 'sleep', 60, 'move', -200, -200, 'sleep', 60, 'release', left)
    me.see('drag-away')
    b = me.states['drag-away']['boxes']['blue'] or b
    # the bottom right corner, just outside the window
    me.mouse('to', b[0] + b[2] + 2, b[1] + b[3] + 2, 'press', left, 'sleep', 60, 'move', 60, 40, 'sleep', 60, 'release', left)
    me.see('resize-corner')
    b = me.states['resize-corner']['boxes']['blue'] or b
    me.mouse('to', b[0] + b[2] // 3, b[1] - 12, 'click', left, 'sleep', 60, 'click', left)
    me.see('double-click-title')
    me.mouse('to', 640, 8, 'click', left, 'sleep', 60, 'click', left)
    me.see('double-click-again')
    b = me.states['double-click-again']['boxes']['blue'] or b
    me.mouse('to', b[0] + b[2] // 3, b[1] - 12, 'click', right)
    me.see('title-menu')
    me.key('Escape')
    me.close_all()


def binds():
    """rc.xml's shortcuts that only run a command: [(key, on release)]"""
    out, seen = [], set()
    for k in ET.parse(CONF + '/rc.xml').getroot().iter('keybind'):
        acts = list(k.iter('action'))
        if len(acts) == 1 and acts[0].get('name') == 'Execute' and k.get('key') not in seen:
            seen.add(k.get('key'))
            out.append(k.get('key'))
    return out


def part_shortcuts(me):
    """Every shortcut in Mantel's rc.xml that asks for something: the same thing is asked"""
    got = {}
    for k in binds():
        fresh_said()
        me.key(k)
        for _ in range(10):
            if me.said():
                break
            time.sleep(0.1)
        got[k] = me.said()
    me.states['shortcuts'] = got


def part_rules(me):
    """Mantel's window rules"""
    me.window('green', '400x100', 'pill', 'hearth-capture-pill')
    me.see('rule-pill')
    me.window('red', '500x500', 'over')
    me.see('rule-pill-under')
    me.close_all()
    me.window('green', '400x100', 'pill', 'hearth-capture-pill-low')
    me.see('rule-pill-low')
    me.close_all()
    me.window('green', '400x300', 'Task Manager (always on top)')
    me.window('red', '500x500', 'over')
    me.see('rule-task-manager')
    me.close_all()


def part_scale(me):
    """The screen at 150 % and turned"""
    me.window('blue')
    me.run('wlr-randr', '--output', me.screen, '--scale', '1.5')
    time.sleep(1)
    me.see('scale-150')
    me.key('W-Left')
    me.see('scale-150-left')
    me.run('wlr-randr', '--output', me.screen, '--scale', '1', '--transform', '90')
    time.sleep(1)
    me.see('turned-90')
    me.run('wlr-randr', '--output', me.screen, '--transform', 'normal')
    time.sleep(1)
    me.close_all()


def part_x11(me):
    """An X11 app's window"""
    env = dict(me.env)
    # today's starts XWayland when it's first needed and says where in its own children's environment
    fresh_said()
    me.key('Print')        # any command: the stand-in writes its DISPLAY too
    time.sleep(0.5)
    d = [x for x in me.said_env() if x.startswith('DISPLAY=')]
    if not d:
        me.states['x11-open'] = {'taskbar': 'no DISPLAY for apps', 'boxes': None}
        return
    env['DISPLAY'] = d[-1].split('=', 1)[1]
    p = subprocess.Popen(['xmessage', '-title', 'x11', '-bg', '#2060ff', '-fg', '#2060ff', '-geometry', '400x200', ' '], env=env,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) if shutil.which('xmessage') else None
    if p is None:
        me.states['x11-open'] = {'taskbar': 'no X11 app here to try', 'boxes': None}
        return
    me.windows.append(p)
    time.sleep(3)
    me.see('x11-open')
    me.key('W-Left')
    me.see('x11-left')
    me.close_all()


PARTS = [part_offers, part_windows, part_several, part_desktops, part_mouse, part_shortcuts, part_rules, part_scale, part_x11]


# --------------------------------------------------------------------------------------------------- comparing

results, left_out = [], []


def note(kind, line):
    print(kind, line, flush=True)
    with open(OUT + '/results.txt', 'a') as f:
        f.write('%s %s\n' % (kind, line))


def skip(name, why):
    left_out.append(name)
    note('left out', '%s: %s' % (name, why))


def run_ok(ok, what):
    """Starting, ending: they have to work, but they compare nothing"""
    if ok:
        note('run', what)
    else:
        say(False, 'run', what)


def say(ok, name, what=''):
    results.append((ok, name, what))
    line = '%s %s: %s' % ('ok' if ok else 'FAIL', name, what)
    print(line, flush=True)
    with open(OUT + '/results.txt', 'a') as f:
        f.write(line + '\n')


def close(a, b, slack=2):
    if a is None or b is None or isinstance(a, str) or isinstance(b, str):
        return a == b and not isinstance(a, str)
    return all(abs(p - q) <= slack for p, q in zip(a, b))


# the steps that change desktops: what the desktop buttons are told is counted there (elsewhere only when it's wrong)
DESKTOP_STEPS = ('desktop-2', 'desktop-1-back', 'desktop-no-wrap', 'desktop-go-2', 'desktop-take-along', 'desktop-4-empty', 'desktop-by-button')


def compare_state(name, t, r):
    if t['taskbar'] == r['taskbar'] == []:
        skip(name + ' (state)', 'no windows on either')
    else:
        ok = isinstance(t['taskbar'], list) and t['taskbar'] == r['taskbar']
        say(ok, name + ' (state)', json.dumps(t['taskbar']) if ok else 'today %s, Rust %s' % (json.dumps(t['taskbar']), json.dumps(r['taskbar'])))
    if t['desktops'] != r['desktops'] or name in DESKTOP_STEPS:
        say(isinstance(t['desktops'], list) and t['desktops'] == r['desktops'], name + ' (desktops)',
            'today %s, Rust %s' % (json.dumps(t['desktops']), json.dumps(r['desktops'])))
    tb, rb = t['boxes'], r['boxes']
    if isinstance(tb, dict) and isinstance(rb, dict) and not any(tb.values()) and not any(rb.values()):
        skip(name + ' (place)', 'no window to be seen on either')
        return
    ok = isinstance(tb, dict) and isinstance(rb, dict) and all(close(tb[c], rb[c]) for c in tb)
    say(ok, name + ' (place)', str({c: b for c, b in tb.items() if b} if isinstance(tb, dict) else tb) if ok else 'today %s, Rust %s' % (tb, rb))


# offered only on a real or pretend graphics card (or with real input devices), so headless can't have them
NEEDS_A_CARD = ('wl_drm', 'zwp_linux_dmabuf_v1', 'wp_drm_lease_device_v1', 'zwp_relative_pointer_manager_v1', 'zwp_pointer_gestures_v1',
                'zwlr_export_dmabuf_manager_v1')


def compare(today, rust):
    for name, t in today.states.items():
        r = rust.states.get(name)
        if r is None:
            say(False, name, 'the Rust one never got there')
            continue
        if name == 'offers':
            for g, v in sorted(t.items()):
                say(r.get(g, 0) >= v, 'offers ' + g, 'version %d, Rust %s' % (v, r.get(g, 'none')))
            continue
        if name == 'shortcuts':
            for k, v in t.items():
                say(bool(v) and r.get(k) == v, 'shortcut ' + k, 'today %s, Rust %s' % (v, r.get(k)))
            continue
        if t:
            compare_state(name, t, r)
        pt, pr = '%s/%s-today.ppm' % (OUT, name), '%s/%s-rust.ppm' % (OUT, name)
        if name == 'start':
            continue
        two = {side: Picture(p) if os.path.exists(p) and os.path.getsize(p) > 100 else None for side, p in (('today', pt), ('rust', pr))}
        bad = [side + ("'s is missing" if p is None else "'s is blank") for side, p in two.items() if p is None or p.blank()]
        if bad:
            say(False, name + ' (picture)', ', '.join(bad))
        else:
            off = two['today'].apart(two['rust'])
            say(off <= 0.01, name + ' (picture)', '%.2f %% of the pixels differ' % (off * 100))


STANDIN = '''#!/bin/sh
printf '%s\\n' "$(basename "$0") $*" >> "$SBS_SAID"
env > "$SBS_SAID.env"
exit 0
'''


def set_up():
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(CONF)
    os.makedirs(BASE + '/bin')
    os.makedirs(OUT, exist_ok=True)
    for f in ('rc.xml', 'menu.xml', 'themerc-override', 'environment'):
        shutil.copy(MANTEL + '/desktop/labwc/' + f, CONF + '/' + f)
    open(CONF + '/autostart', 'w').close()
    # the programs the shortcuts start, as stand-ins that write down what they were asked
    text = open(CONF + '/rc.xml').read()
    for path in set(re.findall(r'/usr/[a-z/]+/hearth-part', text)):
        os.makedirs(os.path.dirname(path), exist_ok=True)
    names = ['hearth-mantel-ipc', 'nimbus-mode', 'wpctl', 'brightnessctl', 'pkill', 'hearth-emoji']
    text = text.replace('/usr/libexec/hearth/hearth-part', 'hearth-part').replace('sh $NIMBUS_SHARE/desktop/open.sh', 'open-sh').replace('python3 $NIMBUS_SHARE', 'python3-standin $NIMBUS_SHARE')
    open(CONF + '/rc.xml', 'w').write(text)
    for n in names + ['hearth-part', 'open-sh', 'python3-standin']:
        with open(BASE + '/bin/' + n, 'w') as f:
            f.write(STANDIN)
        os.chmod(BASE + '/bin/' + n, 0o755)
    fresh_said()


def main():
    set_up()
    sides = []
    for name in ('today', 'rust'):
        me = Side(name)
        sides.append(me)
        me.conf('blur=0\nanimations=off\n')
        if not me.start():
            run_ok(False, name + " didn't come up with a real picture on its screen")
            continue
        run_ok(True, '%s is up on %s' % (name, me.how))
        for part in PARTS:
            label = part.__name__[5:]
            if ONLY and label not in ONLY:
                continue
            try:
                part(me)
            except Exception as e:      # one part's trouble doesn't hide the others'
                traceback.print_exc()
                say(False, '%s, %s' % (label, name), repr(e))
            if not me.alive():
                say(False, '%s, %s' % (label, name), 'it ended by itself, code %s' % me.proc.poll())
                me.start()
            me.close_all()
        code = me.stop()
        run_ok(code == 0, '%s ended, code %s' % (name, code))
    if (sides[0].how or '')[:3] != (sides[1].how or '')[:3]:
        note('run', "NOT the same kind of screen: today's on %s, the Rust one on %s; what needs a graphics card is left out" % (sides[0].how, sides[1].how))
        for g in NEEDS_A_CARD:
            if sides[0].states.get('offers', {}).pop(g, None) is not None:
                skip('offers ' + g, 'only there with a graphics card')
    compare(*sides)
    with open(OUT + '/states.json', 'w') as f:
        json.dump({s.name: s.states for s in sides}, f, indent=1)
    for f in sorted(os.listdir(OUT)):
        if f.endswith('.ppm'):
            Picture(OUT + '/' + f).save_png(OUT + '/' + f[:-4] + '.png')
            os.unlink(OUT + '/' + f)
    good = sum(1 for r in results if r[0])
    with open(OUT + '/results.txt', 'a') as f:
        # a step counts when everything about it is the same: a state alone can match because nothing happened at all
        steps = {}
        for ok, name, _ in results:
            m = re.fullmatch(r'(.*) \((state|place|picture|desktops)\)', name)
            if m:
                steps[m.group(1)] = steps.get(m.group(1), True) and ok
        f.write('%d of %d steps are wholly the same: %s\n' % (sum(steps.values()), len(steps), ', '.join(n for n, ok in steps.items() if ok) or 'none'))
        f.write("%d of %d comparisons are the same (%d left out: nothing to compare)\n" % (good, len(results), len(left_out)))
    print('%d of %d' % (good, len(results)))
    return 0 if good == len(results) else 1


if __name__ == '__main__':
    sys.exit(main())
