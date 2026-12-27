"""Plugs in the virtual PC's second screen: QEMU's graphics card turns a head on when a VNC viewer of it asks for a size.
head2.py PORT W H   (stays connected)"""
import socket
import struct
import sys
import time

port, w, h = (int(x) for x in sys.argv[1:4])
for _ in range(120):
    try:
        s = socket.create_connection(('127.0.0.1', port), 5)
        break
    except OSError:
        time.sleep(1)
s.settimeout(None)


def need(n):
    b = b''
    while len(b) < n:
        c = s.recv(n - len(b))
        if not c:
            sys.exit('closed')
        b += c
    return b


need(12)
s.sendall(b'RFB 003.008\n')
need(need(1)[0])
s.sendall(b'\1')
need(4)
s.sendall(b'\1')
need(20)
need(struct.unpack('>I', need(4))[0])
s.sendall(struct.pack('>BBHiii', 2, 0, 3, 0, -223, -308))
for _ in range(400):            # again now and then: the guest's driver has to be there to hear it
    s.sendall(struct.pack('>BBHHBBIHHHHI', 251, 0, w, h, 1, 0, 0, 0, 0, w, h, 0))
    time.sleep(5)
    w ^= 0
