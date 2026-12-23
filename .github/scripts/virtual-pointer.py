#!/usr/bin/python3
"""A mouse for tests: moves and presses through the compositor's virtual pointer (zwlr_virtual_pointer_v1), spoken
straight over the Wayland socket so nothing has to be installed. Firebox handles it like a mouse that's plugged in.

  virtual-pointer.py STEP...     to X Y        put the pointer at X, Y (from the top left corner)
                                 move DX DY
                                 press N, release N, click N   a Linux button number (272 left, 273 right, 274 middle...)
                                 sleep MS
"""
import os
import socket
import struct
import sys
import time

DISPLAY, REGISTRY, SYNC1, MANAGER, POINTER, SYNC2 = 1, 2, 3, 4, 5, 6


def text(s):
    b = s.encode() + b'\0'
    return struct.pack('<I', len(b)) + b + b'\0' * (-len(b) % 4)


class Wayland:
    def __init__(self):
        name = os.environ['WAYLAND_DISPLAY']
        self.s = socket.socket(socket.AF_UNIX)
        self.s.settimeout(10)
        self.s.connect(name if name.startswith('/') else os.path.join(os.environ['XDG_RUNTIME_DIR'], name))
        self.buf = b''

    def send(self, obj, op, body=b''):
        self.s.sendall(struct.pack('<II', obj, (8 + len(body)) << 16 | op) + body)

    def until(self, callback):
        """Every event up to CALLBACK's (a wl_display.sync): [(object, opcode, body)]."""
        out = []
        while True:
            while len(self.buf) >= 8:
                obj, word = struct.unpack('<II', self.buf[:8])
                size = word >> 16
                if len(self.buf) < size:
                    break
                body, self.buf = self.buf[8:size], self.buf[size:]
                if obj == DISPLAY and word & 0xffff == 0:
                    sys.exit('the compositor refused: %r' % body)
                if obj == callback:
                    return out
                out.append((obj, word & 0xffff, body))
            got = self.s.recv(65536)
            if not got:
                sys.exit('the compositor went away')
            self.buf += got


def main(steps):
    w = Wayland()
    w.send(DISPLAY, 1, struct.pack('<I', REGISTRY))
    w.send(DISPLAY, 0, struct.pack('<I', SYNC1))
    for obj, op, body in w.until(SYNC1):
        if obj == REGISTRY and op == 0:
            number, size = struct.unpack('<II', body[:8])
            if body[8:8 + size - 1] == b'zwlr_virtual_pointer_manager_v1':
                w.send(REGISTRY, 0, struct.pack('<I', number) + text('zwlr_virtual_pointer_manager_v1') + struct.pack('<II', 1, MANAGER))
                break
    else:
        sys.exit('no virtual pointer here')
    w.send(MANAGER, 0, struct.pack('<II', 0, POINTER))

    def now():
        return int(time.monotonic() * 1000) & 0xffffffff

    def move(dx, dy):
        w.send(POINTER, 0, struct.pack('<Iii', now(), int(dx * 256), int(dy * 256)))
        w.send(POINTER, 4)

    def button(n, down):
        w.send(POINTER, 2, struct.pack('<III', now(), n, down))
        w.send(POINTER, 4)

    steps = list(steps)
    while steps:
        what = steps.pop(0)
        if what == 'to':
            move(-20000, -20000)
            move(int(steps.pop(0)), int(steps.pop(0)))
        elif what == 'move':
            move(int(steps.pop(0)), int(steps.pop(0)))
        elif what == 'sleep':
            time.sleep(int(steps.pop(0)) / 1000)
        elif what in ('press', 'release', 'click'):
            n = int(steps.pop(0))
            if what != 'release':
                button(n, 1)
            if what == 'click':
                time.sleep(0.05)
            if what != 'press':
                button(n, 0)
        else:
            sys.exit(__doc__)
    w.send(DISPLAY, 0, struct.pack('<I', SYNC2))
    w.until(SYNC2)


if __name__ == '__main__':
    main(sys.argv[1:])
