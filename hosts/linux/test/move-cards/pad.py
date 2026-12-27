#!/usr/bin/env python3
"""A controller's presses on a build machine (uinput, as root): pad.py WAIT BUTTON...   up, down, left, right or a, one every half second."""
import fcntl
import os
import struct
import sys
import time

KEYS = {'up': 544, 'down': 545, 'left': 546, 'right': 547, 'a': 304}
f = os.open('/dev/uinput', os.O_WRONLY | os.O_NONBLOCK)
fcntl.ioctl(f, 0x40045564, 1)                       # UI_SET_EVBIT: keys
for k in (*KEYS.values(), 305, 307, 308, 310, 311, 314, 315):
    fcntl.ioctl(f, 0x40045565, k)                   # UI_SET_KEYBIT
fcntl.ioctl(f, 0x40045564, 3)
for x in (0, 1):
    fcntl.ioctl(f, 0x40045567, x)                   # UI_SET_ABSBIT: a stick
lo, hi = [0] * 64, [0] * 64
lo[0] = lo[1] = -32768
hi[0] = hi[1] = 32767
os.write(f, struct.pack('80sHHHHi', b'Microsoft X-Box 360 pad', 3, 0x045e, 0x028e, 0x110, 0) + struct.pack('256i', *hi, *lo, *[0] * 128))
fcntl.ioctl(f, 0x5501)
time.sleep(1)
os.system('chmod a+rw /dev/input/event*')
time.sleep(float(sys.argv[1]))
for b in sys.argv[2:]:
    for v in (1, 0):
        os.write(f, struct.pack('llHHi', 0, 0, 1, KEYS[b], v) + struct.pack('llHHi', 0, 0, 0, 0, 0))
        time.sleep(0.1)
    time.sleep(0.4)
