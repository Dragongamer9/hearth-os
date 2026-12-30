"""Run in the virtual PC, as root: who writes on the data partition while nobody does anything, for two minutes: each program's bytes (/proc/N/io, with
those of the short-lived ones it started), each file with who wrote it and how often (fanotify), and what reached the drive (atrest.py)."""
WRITES = r'''
import collections, ctypes, os, select, struct, time
SECONDS = 120
libc = ctypes.CDLL(None, use_errno=True)
def name(p):
    try:
        c = open('/proc/%s/cmdline' % p).read().replace('\0', ' ').strip()
        return (c or open('/proc/%s/comm' % p).read().strip())[:110]
    except OSError: return ''
def io():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            m = dict(l.split(': ') for l in open('/proc/%s/io' % p).read().splitlines())
            r[p] = (int(m['write_bytes']) - int(m['cancelled_write_bytes']), name(p))
        except (OSError, KeyError, ValueError): pass
    return r
def drive():
    f = open('/sys/block/vda/stat').read().split()
    return int(f[4]), int(f[6]) // 2, int(f[15]) if len(f) > 15 else 0
fan = libc.fanotify_init(0x3, os.O_RDONLY | os.O_LARGEFILE)       # (close on exec, doesn't wait)
ok = fan >= 0 and libc.fanotify_mark(fan, 0x1 | 0x100, ctypes.c_uint64(0x2 | 0x8), -100, b'/data') == 0
seen, writers = collections.Counter(), {}
a, da, end = io(), drive(), time.time() + SECONDS
while time.time() < end:
    if not ok: time.sleep(1); continue
    if not select.select([fan], [], [], 1)[0]: continue
    try: b = os.read(fan, 65536)
    except OSError: continue
    while len(b) >= 24:
        n, _, _, _, mask, fd, pid = struct.unpack('IBBHQii', b[:24])
        b = b[n:]
        if fd < 0: continue
        try: path = os.readlink('/proc/self/fd/%d' % fd)
        except OSError: path = '?'
        os.close(fd)
        if pid != os.getpid():
            w = name(pid) or writers.get(pid, 'one that has ended')
            writers[pid] = w
            seen[(w[:80], path)] += 1
b, db = io(), drive()
m = SECONDS / 60
print('DRIVE %.0f KB a minute in %.0f writes, %.0f flushes a minute' % ((db[1] - da[1]) / m, (db[0] - da[0]) / m, (db[2] - da[2]) / m))
for d, p in sorted(((v[0] - a.get(p, (0, ''))[0], p) for p, v in b.items()), reverse=True)[:25]:
    if d > 0: print('PROGRAM %.0f KB a minute  %s %s' % (d / 1024 / m, p, b[p][1]))
print('fanotify: %s' % ('on' if ok else 'not in this kernel (%d)' % ctypes.get_errno()))
for (w, path), n in seen.most_common(60):
    try: size = os.path.getsize(path)
    except OSError: size = -1
    print('FILE %3d times %8d bytes  %s  <- %s' % (n, size, path.replace('/data', '', 1), w))
'''
