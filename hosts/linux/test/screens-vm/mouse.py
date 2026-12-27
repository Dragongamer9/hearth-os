"""A mouse for the virtual PC (uinput), kept plugged in: each line on stdin "DX DY [STEPS]" moves it."""
import fcntl
import struct
import sys
import time

f = open('/dev/uinput', 'wb', buffering=0)
UI = 0x5500
for req, v in ((0x40045564, 1), (0x40045564, 2), (0x40045565, 0x110), (0x40045566, 0), (0x40045566, 1)):   # EV_KEY, EV_REL, BTN_LEFT, REL_X, REL_Y
    fcntl.ioctl(f, req, v)
f.write(b'CI mouse'.ljust(80, b'\0') + struct.pack('<HHHHI', 3, 1, 1, 1, 0) + bytes(4 * 64 * 4))
fcntl.ioctl(f, UI | 1)


def ev(t, c, v):
    f.write(struct.pack('<qqHHi', 0, 0, t, c, v))


for line in sys.stdin:
    a = [int(x) for x in line.split()]
    if len(a) < 2:
        continue
    for _ in range(a[2] if len(a) > 2 else 1):
        ev(2, 0, a[0])
        ev(2, 1, a[1])
        ev(0, 0, 0)
        time.sleep(0.01)
