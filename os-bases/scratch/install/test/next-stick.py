#!/usr/bin/env python3
"""Has the PC start from the test's USB stick once, the next time: what a person does with the key for the PC's start menu (F12). For a PC
whose own list has another system first.   next-stick.py GUID FIRST SECTORS     (the stick's start-up partition)"""
import struct
import sys
import uuid

G = '8be4df61-93ca-11d2-aa0d-00e098032b8c'
wide = lambda s: (s + '\0').encode('utf-16-le')
file = wide('\\EFI\\BOOT\\BOOTX64.EFI')
path = struct.pack('<BBHIQQ', 4, 1, 42, 1, int(sys.argv[2]), int(sys.argv[3])) + uuid.UUID(sys.argv[1]).bytes_le + b'\2\2'
path += struct.pack('<BBH', 4, 4, len(file) + 4) + file + b'\x7f\xff\4\0'
for name, data in (('Boot00F2', struct.pack('<IH', 1, len(path)) + wide('Test stick') + path), ('BootNext', struct.pack('<H', 0xF2))):
    with open('/sys/firmware/efi/efivars/%s-%s' % (name, G), 'wb', buffering=0) as f:
        f.write(struct.pack('<I', 7) + data)
print('the next start is the stick')
