#!/usr/bin/python3
"""An app for tests, spoken straight over the Wayland socket like virtual-pointer.py: it opens a plain window and writes
down what the compositor tells it (gestures, touches, clicks, being the active window), one line each.

  wayland-app.py app LOG TITLE [fullscreen|deaf]   the window, until it's closed. deaf: it ignores being asked to end
  wayland-app.py desktop                           prints the name of the desktop you're on (ext-workspace-v1)
"""
import array
import mmap
import os
import signal
import socket
import struct
import sys

W, H = 640, 420


def text(s):
    b = s.encode() + b'\0'
    return struct.pack('<I', len(b)) + b + b'\0' * (-len(b) % 4)


def text_from(body):
    n = struct.unpack('<I', body[:4])[0]
    return body[4:4 + n - 1].decode('utf-8', 'replace')


class Wayland:
    def __init__(self):
        name = os.environ['WAYLAND_DISPLAY']
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(name if name.startswith('/') else os.path.join(os.environ['XDG_RUNTIME_DIR'], name))
        self.buf, self.last, self.globals, self.kinds = b'', 1, {}, {1: 'display'}

    def new(self, kind):
        self.last += 1
        self.kinds[self.last] = kind
        return self.last

    def send(self, obj, op, body=b'', fd=None):
        data = struct.pack('<II', obj, (8 + len(body)) << 16 | op) + body
        rights = [] if fd is None else [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', [fd]))]
        self.s.sendmsg([data], rights)

    def events(self):
        while True:
            while len(self.buf) >= 8:
                obj, word = struct.unpack('<II', self.buf[:8])
                if len(self.buf) < word >> 16:
                    break
                body, self.buf = self.buf[8:word >> 16], self.buf[word >> 16:]
                if obj == 1 and word & 0xffff == 0:
                    sys.exit('the compositor refused: %r' % body)
                yield self.kinds.get(obj, ''), obj, word & 0xffff, body
            got, _, _, _ = self.s.recvmsg(65536, 1024)
            if not got:
                sys.exit(0)
            self.buf += got

    def sync(self):
        done = self.new('sync')
        self.send(1, 0, struct.pack('<I', done))
        for e in self.events():
            if e[1] == done:
                return
            yield e

    def registry(self):
        self.reg = self.new('registry')
        self.send(1, 1, struct.pack('<I', self.reg))
        for kind, _, op, body in self.sync():
            if kind == 'registry' and op == 0:
                self.globals[text_from(body[4:])] = struct.unpack('<I', body[:4])[0]

    def bind(self, name, version):
        obj = self.new(name)
        self.send(self.reg, 0, struct.pack('<I', self.globals[name]) + text(name) + struct.pack('<II', version, obj))
        return obj


def desktop():
    w = Wayland()
    w.registry()
    manager = w.bind('ext_workspace_manager_v1', 1)
    names, here = {}, ''
    for kind, obj, op, body in w.sync():
        if obj == manager and op == 1:
            w.kinds[struct.unpack('<I', body)[0]] = 'workspace'
        elif kind == 'workspace' and op == 1:
            names[obj] = text_from(body)
        elif kind == 'workspace' and op == 3 and struct.unpack('<I', body)[0] & 1:
            here = obj
    print(names.get(here, '?'))


def app(log, title, how):
    if how == 'deaf':
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
    out = open(log, 'a', buffering=1)

    def say(*words):
        out.write(' '.join(str(x) for x in words) + '\n')
    w = Wayland()
    w.registry()
    comp, shm, base = w.bind('wl_compositor', 4), w.bind('wl_shm', 1), w.bind('xdg_wm_base', 1)
    seat, gestures = w.bind('wl_seat', 5), w.bind('zwp_pointer_gestures_v1', 3)
    pointer, touch = w.new('pointer'), w.new('touch')
    w.send(seat, 0, struct.pack('<I', pointer))
    w.send(seat, 2, struct.pack('<I', touch))
    for kind, op in (('swipe', 0), ('pinch', 1)):
        w.send(gestures, op, struct.pack('<II', w.new(kind), pointer))
    surface, xdg, top = w.new('surface'), w.new('xdg'), w.new('top')
    w.send(comp, 0, struct.pack('<I', surface))
    w.send(base, 2, struct.pack('<II', xdg, surface))
    w.send(xdg, 1, struct.pack('<I', top))
    w.send(top, 2, text(title))
    w.send(top, 3, text('hearth-test-app'))
    if how == 'fullscreen':
        w.send(top, 11, struct.pack('<I', 0))
    w.send(surface, 6)
    size, shown, active = (W, H), None, None
    for kind, obj, op, body in w.events():
        if kind == 'xdg_wm_base':
            w.send(base, 3, body)
        elif kind == 'top' and op == 0:
            cw, ch, n = struct.unpack('<iiI', body[:12])
            size = (cw or W, ch or H)
            now = 4 in struct.unpack('<%dI' % (n // 4), body[12:12 + n])
            if now != active:
                active = now
                say('active' if now else 'inactive')
        elif kind == 'top' and op == 1:
            return
        elif kind == 'xdg':
            w.send(xdg, 4, body)
            if size != shown:
                shown = size
                fd = os.memfd_create('app')
                n = size[0] * size[1] * 4
                os.ftruncate(fd, n)
                mmap.mmap(fd, n).write(b'\xc8\xe0\xf0\xff' * (size[0] * size[1]))
                pool, buf = w.new('pool'), w.new('buffer')
                w.send(shm, 0, struct.pack('<Ii', pool, n), fd)
                w.send(pool, 0, struct.pack('<IiiiiI', buf, 0, size[0], size[1], size[0] * 4, 1))
                w.send(surface, 1, struct.pack('<Iii', buf, 0, 0))
                w.send(surface, 9, struct.pack('<iiii', 0, 0, size[0], size[1]))
                os.close(fd)
            w.send(surface, 6)
        elif kind == 'pointer' and op == 3:
            _, _, button, down = struct.unpack('<IIII', body)
            say('button', button, 'down' if down else 'up')
        elif kind in ('swipe', 'pinch'):
            if op == 0:
                say(kind, 'begin', struct.unpack('<IIII', body)[3])
            elif op == 1:
                v = struct.unpack('<I%di' % (len(body) // 4 - 1), body)
                say(kind, *['%g' % round(x / 256, 1) for x in v[1:]])
            else:
                say(kind, 'cancelled' if struct.unpack('<IIi', body)[2] else 'end')
        elif kind == 'touch' and op in (0, 1, 4):
            say('touch', {0: 'down', 1: 'up', 4: 'cancelled'}[op])


if __name__ == '__main__':
    if sys.argv[1:] == ['desktop']:
        desktop()
    elif len(sys.argv) in (4, 5) and sys.argv[1] == 'app':
        app(sys.argv[2], sys.argv[3], sys.argv[4] if len(sys.argv) == 5 else '')
    else:
        sys.exit(__doc__)
