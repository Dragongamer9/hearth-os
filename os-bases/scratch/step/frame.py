#!/usr/bin/env python3
"""The stick's picture without its system, for step/src/frame.rs, and what belongs to that system.   frame.py STICK.img SYSTEM.sqfs FRAME SYSTEM.json"""
import gzip, hashlib, json, os, struct, subprocess, sys
img, system, frame, out = sys.argv[1:]
t = json.loads(subprocess.check_output(['sfdisk', '-J', img]))['partitiontable']
a = next(p for p in t['partitions'] if p['name'] == 'HEARTH-SYSTEM-A'); ss = t.get('sectorsize', 512); at, end = a['start'] * ss, (a['start'] + a['size']) * ss
size, whole, B = os.path.getsize(system), os.path.getsize(img), 64 << 10; h = hashlib.sha256()
with open(img, 'rb') as f, open(system, 'rb') as s:
    f.seek(at)
    while b := s.read(4 << 20):
        h.update(b); assert f.read(len(b)) == b, 'the stick has another system in it'
    none = bytes(B)
    with open(frame, 'wb') as raw, gzip.GzipFile(filename='', mode='wb', fileobj=raw, compresslevel=6, mtime=0) as w:
        w.write(b'BHFRAME1' + struct.pack('<Q', whole)); n = pos = 0
        while pos < whole:
            # (only where something was written: most of the picture is a hole)
            try: pos = os.lseek(f.fileno(), pos, os.SEEK_DATA) // B * B
            except OSError: break
            if at <= pos < end: pos = end; continue
            b = os.pread(f.fileno(), min(B, whole - pos), pos)
            if b != none[:len(b)]: w.write(struct.pack('<QQ', pos, len(b)) + b); n += len(b)
            pos += B
json.dump({'at': at, 'size': size, 'sha256': h.hexdigest()}, open(out, 'w'))
print(f'the frame: {n >> 20} MB of a {whole >> 20} MB stick; the system {size >> 20} MB')
