#!/usr/bin/env python3
"""The USB stick picked in a virtual PC's own start menu (F12), as a person does: started once, the PC's list and its order as they are. A stick that's plugged in
again gets a line at the list's end, behind the systems on the drive, so by itself it wouldn't start.   pick-stick.py VARS STICK"""
import json
import os
import struct
import subprocess
import sys
import tempfile
import uuid

VARS, STICK = sys.argv[1:3]
GLOBAL, LINE = '8be4df61-93ca-11d2-aa0d-00e098032b8c', 'Boot0F12'
part = next(p for p in json.loads(subprocess.run(['sfdisk', '-J', STICK], check=True, capture_output=True, text=True).stdout)['partitiontable']['partitions'] if p['type'].upper().startswith('C12A7328'))
number = int(part['node'].removeprefix(STICK))
wide = lambda s: (s + '\0').encode('utf-16-le')
file = wide('\\EFI\\BOOT\\BOOTX64.EFI')
path = struct.pack('<BBHIQQ', 4, 1, 42, number, part['start'], part['size']) + uuid.UUID(part['uuid']).bytes_le + b'\x02\x02' + struct.pack('<BBH', 4, 4, len(file) + 4) + file + b'\x7f\xff\x04\x00'
option = struct.pack('<IH', 1, len(path)) + wide('The stick, picked') + path
new = [{'name': LINE, 'guid': GLOBAL, 'attr': 7, 'data': option.hex()}, {'name': 'BootNext', 'guid': GLOBAL, 'attr': 7, 'data': struct.pack('<H', 0x0F12).hex()}]
with tempfile.TemporaryDirectory() as d:
    f = os.path.join(d, 'new.json')
    with open(f, 'w') as h:
        json.dump({'version': 2, 'variables': new}, h)
    subprocess.run(['virt-fw-vars', '--inplace', VARS, '--set-json', f], check=True, capture_output=True)
