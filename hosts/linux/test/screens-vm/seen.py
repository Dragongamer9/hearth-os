"""The screens an ordinary Wayland program is told about (wl_output), by talking to the desktop itself."""
import os
import socket
import struct

s = socket.socket(socket.AF_UNIX)
s.connect(os.path.join(os.environ['XDG_RUNTIME_DIR'], os.environ['WAYLAND_DISPLAY']))
s.settimeout(3)
s.sendall(struct.pack('<III', 1, 1 | 12 << 16, 2) + struct.pack('<III', 1, 0 | 12 << 16, 3))
b, n, done = b'', 0, False
while not done:
    b += s.recv(65536)
    while len(b) >= 8:
        o, x = struct.unpack('<II', b[:8])
        if len(b) < x >> 16:
            break
        m, b = b[8:x >> 16], b[x >> 16:]
        if o == 2 and x & 65535 == 0:
            ln = struct.unpack('<I', m[4:8])[0]
            n += m[8:8 + ln - 1] == b'wl_output'
        done = done or o == 3
print('%d screen%s' % (n, '' if n == 1 else 's'))
