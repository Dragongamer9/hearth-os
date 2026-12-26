#!/usr/bin/env python3
"""The power going at any moment, on a drive that loses what it hadn't really written yet. run-disk.sh (WRITES=) kept every write
a virtual PC made while it updated itself; here the EFI partition is put together as it would be after the power went at each of
them: everything up to the last flush, and of what came after it all, none, or any part, down to single sectors in any order
(what a drive may do). In every one of those the PC has to be able to start:

  - the start program where the firmware looks, and the main system's kernel and start line, are byte for byte what they were
  - at least one of the two copies of each state is whole, and what it says to start next is there, whole

With RULE=mend in the environment (Hearth Recovery puts a PC right): the start program is whole in one of its two places at every moment, not
both unchanged. With RULE=install (a new drive): as soon as the partitions have their own names, everything on them is whole.
In every case no file that's to be started is empty or cut off: the sizes are looked at, too.

  powercut.py BEFORE.img WRITES [--made N DIR]     --made: also makes N of those disks, whole, to be started (DIR/cut-1.img ...)
  (AFTER=IMG with RULE=mend or install: the drive when it was done, for what the files have to be)"""
import os
import random
import struct
import subprocess
import sys
import zlib

SECTOR = 512
# (the test of this test: as if nothing had ever told the drive to keep anything. It has to find disks that can't start then.)
NO_FLUSH = bool(os.environ.get('NO_FLUSH'))
ESP_AT, ESP_LEN = 1 << 20, 512 << 20        # disk.sh's; main() asks the drive's own table
RULE = os.environ.get('RULE', 'main')
STARTERS = ['EFI/Hearth/hearth-boot.efi', 'EFI/BOOT/BOOTX64.EFI']
MAIN = ['EFI/BOOT/BOOTX64.EFI', 'hearth/a/linux.efi', 'hearth/a/cmdline']


class Disk:
    """The disk before, with some sectors written over."""

    def __init__(self, path):
        self.f = open(path, 'rb')
        self.over, self.known = {}, {}

    def holds(self, sector, want):
        """Whether the disk before had this in that sector (asked again and again, so it's remembered)."""
        k = (sector, want)
        if k not in self.known:
            self.f.seek(sector * SECTOR)
            self.known[k] = self.f.read(len(want)) == want
        return self.known[k]

    def read(self, at, n):
        a, b = at // SECTOR, (at + n + SECTOR - 1) // SECTOR
        self.f.seek(a * SECTOR)
        raw = bytearray(self.f.read((b - a) * SECTOR).ljust((b - a) * SECTOR, b'\0'))
        for s in (range(a, b) if b - a < len(self.over) else [s for s in self.over if a <= s < b]):
            if s in self.over:
                raw[(s - a) * SECTOR:(s - a + 1) * SECTOR] = self.over[s]
        return bytes(raw[at - a * SECTOR:at - a * SECTOR + n])


class Fat:
    """A FAT32 partition's files, read only (long names too)."""

    def __init__(self, disk):
        self.d = disk
        b = disk.read(ESP_AT, 512)
        self.per, reserved, fats, size = b[13], struct.unpack_from('<H', b, 14)[0], b[16], struct.unpack_from('<I', b, 36)[0]
        assert struct.unpack_from('<H', b, 11)[0] == 512 and size, 'not the EFI partition'
        self.fat, self.data = ESP_AT + reserved * 512, ESP_AT + (reserved + fats * size) * 512
        self.root = struct.unpack_from('<I', b, 44)[0]

    def chain(self, c):
        out, seen, table = [], set(), {}
        while 2 <= c < 0x0FFFFFF8:
            if c in seen or len(out) > 1 << 20:
                raise ValueError('a file goes round in a circle')
            seen.add(c)
            out.append(c)
            if c >> 7 not in table:
                table[c >> 7] = struct.unpack('<128I', self.d.read(self.fat + (c >> 7) * 512, 512))
            c = table[c >> 7][c & 127] & 0x0FFFFFFF
        return out

    def body(self, c, n=None):
        chain, cluster, out, i = self.chain(c), self.per * 512, [], 0
        while i < len(chain):       # stretches that are in one piece at once
            j = i
            while j + 1 < len(chain) and chain[j + 1] == chain[j] + 1:
                j += 1
            out.append(self.d.read(self.data + (chain[i] - 2) * cluster, (j - i + 1) * cluster))
            i = j + 1
        b = b''.join(out)
        return b if n is None else b[:n]

    def folder(self, c):
        names, long = {}, ''
        b = self.body(c)
        for i in range(0, len(b), 32):
            e = b[i:i + 32]
            if e[0] == 0:
                break
            if e[0] == 0xE5:
                long = ''
            elif e[11] == 0x0F:
                long = (e[1:11] + e[14:26] + e[28:32]).decode('utf-16-le', 'replace').split('\0')[0].rstrip('\uffff') + long
            else:
                short = e[0:8].decode('latin-1').rstrip() + ('.' + e[8:11].decode('latin-1').rstrip() if e[8:11].strip() else '')
                names[(long or short).lower()] = (e[11] & 0x10, struct.unpack_from('<H', e, 20)[0] << 16 | struct.unpack_from('<H', e, 26)[0], struct.unpack_from('<I', e, 28)[0])
                long = ''
        return names

    def entry(self, path):
        c = self.root
        *folders, name = path.lower().split('/')
        for f in folders:
            e = self.folder(c).get(f)
            if not e or not e[0]:
                return None
            c = e[1]
        e = self.folder(c).get(name)
        return None if not e or e[0] else e

    def file(self, path):
        """A file's bytes, or None when it isn't there (or not all of it)."""
        e = self.entry(path)
        if not e:
            return None
        b = self.body(e[1], e[2]) if e[2] else b''
        return b if len(b) == e[2] else None

    def same(self, path, want):
        """Whether a (big) file is there and is exactly this; None: it isn't there at all."""
        e = self.entry(path)
        if not e:
            return None
        if e[2] != len(want):
            return False
        chain, i, over = self.chain(e[1]), 0, self.d.over
        if len(chain) * self.per * 512 < len(want):
            return False
        n = -(-len(want) // SECTOR)
        for i, c in enumerate(chain):
            at = (self.data + (c - 2) * self.per * 512) // SECTOR
            for k in range(i * self.per, min((i + 1) * self.per, n)):
                s, w = at + k - i * self.per, want[k * SECTOR:(k + 1) * SECTOR]
                if s in over:
                    if over[s][:len(w)] != w:
                        return False
                elif not self.d.holds(s, w):
                    return False
        return True


def state(raw):
    """One copy of a state file (state/src/lib.rs, parse), or None."""
    if raw is None:
        return None
    s, at = {}, 0
    for line in raw.splitlines(keepends=True):
        k, eq, v = line.strip().partition(b'=')
        if eq:
            if k == b'sum' and int(v, 16) != zlib.crc32(raw[:at]):
                return None
            s[k.decode('latin-1')] = v.decode('latin-1')
        at += len(line)
    return s if s.get('good') and ('sum' in s or 'seq' not in s) else None


def pick(fat, name):
    main, bak = (state(fat.file('hearth/' + n)) for n in (name, name + '.bak'))
    if main and bak:
        return bak if int(bak.get('seq', 0)) > int(main.get('seq', 0)) else main
    return main or bak


def table(read):
    """{name: (first byte, bytes)} of a drive's partitions."""
    t, out = read(2 * SECTOR, 128 * 128), {}
    for i in range(128):
        e = t[i * 128:i * 128 + 128]
        if any(e[:16]):
            a, b = struct.unpack_from('<QQ', e, 32)
            out[e[56:128].decode('utf-16-le', 'replace').split('\0')[0]] = (a * SECTOR, (b - a + 1) * SECTOR)
    return out


def sum_wrong(f, e):
    """Whether the size and sum beside an entry's kernel are about another one (hearth-boot wouldn't start it)."""
    s, k = f.file('hearth/%s/linux.sum' % e), f.file('hearth/%s/linux.efi' % e)
    return s is not None and k is not None and s != b'%d %08x\n' % (len(k), zlib.crc32(k))


def look(disk, was):
    """What's wrong with this disk (nothing: it starts), and what it would start."""
    try:
        if RULE == 'install' and 'HEARTH-ESP' not in table(disk.read):
            return None, 'not finished: nothing looks for a Hearth on it'
        f = Fat(disk)
        if RULE != 'main':
            if not any(f.same(n, x) for n in STARTERS for x in was['starters']):
                return 'the start program is whole in neither of its places', ''
            s = pick(f, 'state')
            if not s:
                return ('neither copy of the state can be read', '') if was['state'] else (None, 'as damaged as before')
            for e in {s['good']}:
                line = f.file('hearth/%s/cmdline' % e)
                if not line or b'root=PARTUUID=' not in line or b'init=/init' not in line:
                    return '%s is to be started, but its start line is cut off' % e, ''
                if not any(f.same('hearth/%s/linux.efi' % e, k) for k in was['kernels']):
                    return "%s is to be started, but its kernel isn't whole" % e, ''
                if sum_wrong(f, e):
                    return "%s is to be started, but its kernel's sum is another's" % e, ''
            return None, 'system %s' % s['good']
        for n in MAIN:
            if not f.same(n, was[n]):
                return '%s changed' % n, ''
        s = pick(f, 'state')
        if not s:
            return 'neither copy of the state can be read', ''
        t = s.get('trying') if int(s.get('tries', 0) or 0) > 0 else None
        for e in {s['good'], t} - {None, 'a'}:
            line = f.file('hearth/%s/cmdline' % e)
            if not line or b'root=PARTUUID=' not in line or (len(e) > 1 and b'hearth.slot=' not in line):
                return '%s is to be started, but its start line is not there' % e, ''
            if f.same('hearth/%s/linux.efi' % e, was['hearth/a/linux.efi']) is False:
                return "%s is to be started, but its kernel isn't whole" % e, ''
            if sum_wrong(f, e):
                return "%s is to be started, but its kernel's sum is another's" % e, ''
        l = pick(f, 'loader')
        lt = None
        if l:
            lt = l.get('trying') if int(l.get('tries', 0) or 0) > 0 else None
            for e in {l['good'], lt} - {None, 'a'}:
                p, m = f.file('hearth/boot/%s.efi' % e), f.file('hearth/boot/%s.sum' % e)
                if p is None or m != b'%d %08x\n' % (len(p), zlib.crc32(p)):
                    return "the start program %s is to be started, but it isn't whole" % e, ''
        return None, 'system %s%s, start program %s%s' % (s['good'], ' trying ' + t if t else '', l['good'] if l else 'a', ' trying ' + lt if lt else '')
    except (ValueError, struct.error, AssertionError, IndexError) as e:
        return 'the EFI partition is damaged (%s)' % e, ''


def writes(path):
    """(first sector, bytes or None for a discard, how many sectors, whether the drive then had to keep it all) of each, in order."""
    with open(path, 'rb') as f:
        magic, version, n, ss = struct.unpack('<QQQI', f.read(28))
        assert magic == 0x6a736677736872 and version == 1 and ss == SECTOR, 'not a list of writes'
        f.seek(SECTOR)
        size = os.path.getsize(path)
        for _ in range(n):
            h = f.read(SECTOR)
            if len(h) < SECTOR or f.tell() > size:
                return
            at, count, flags, _len = struct.unpack_from('<QQQQ', h)
            data = None if flags & 4 else f.read(count * SECTOR)
            yield at, data, count, bool(flags & 1) and not NO_FLUSH


def main():
    before, log = sys.argv[1:3]
    made, folder = (int(sys.argv[4]), sys.argv[5]) if len(sys.argv) > 5 else (0, '')
    rnd = random.Random(20261226)
    global ESP_AT, ESP_LEN
    d = Disk(before)
    after = Disk(os.environ['AFTER']) if RULE != 'main' else d
    ESP_AT, ESP_LEN = table(after.read)['HEARTH-ESP']
    if RULE == 'main':
        was = {n: Fat(d).file(n) for n in MAIN}
        assert all(was.values()), 'the disk before is not whole'
    else:
        f = Fat(after)
        was = {'starters': [f.file(STARTERS[1])], 'kernels': [k for k in (f.file('hearth/%s/linux.efi' % s) for s in 'ab') if k], 'state': None}
        assert was['starters'][0] and was['kernels'], 'the disk after is not whole'
        if RULE == 'mend':
            try:
                was['state'] = pick(Fat(d), 'state')
                # (the PC started with what it had before: that's as good as the new one, when all of it is there)
                was['starters'] += [x for x in (Fat(d).file(n) for n in STARTERS) if x and x[:2] == b'MZ' and x not in was['starters']]
                was['kernels'] += [x for x in (Fat(d).file('hearth/%s/linux.efi' % e) for e in 'ab') if x and x not in was['kernels']]
            except (ValueError, struct.error, AssertionError, IndexError):
                pass
    kept, waiting = {}, []          # what's really on the disk, and what the drive may still lose: [(sector, bytes)]
    seen, tried, ends, bad = 0, 0, {}, []
    lo, hi = ESP_AT // SECTOR, (ESP_AT + ESP_LEN) // SECTOR
    ours = lambda k: lo <= k < hi or (RULE == 'install' and k < 34)
    chosen = []                     # disks to start for real: (index of the write, which waiting sectors arrived)
    for i, (at, data, count, flush) in enumerate(writes(log)):
        esp = data is not None and ((at < hi and at + count > lo) or (RULE == 'install' and at < 34))
        if data:
            new = [(at + k, data[k * SECTOR:(k + 1) * SECTOR]) for k in range(count)]
            waiting += [w for w in new if ours(w[0])]
        if esp or (flush and waiting):
            seen += 1
            n = len(waiting)
            some = [range(n), range(max(0, n - count), n), [k for k in range(n) if rnd.random() < 0.5], [k for k in range(n) if rnd.random() < 0.1], [k for k in range(n) if rnd.random() < 0.9]]
            for which in some if n else [[]]:
                d.over = dict(kept)
                d.over.update(waiting[k] for k in which)
                wrong, ends_as = look(d, was)
                tried += 1
                if wrong:
                    bad.append('after write %d (%d of %d sectors on their way arrived): %s' % (i, len(list(which)), n, wrong))
                else:
                    if ends_as not in ends:
                        chosen.append((i, list(which)))
                    ends[ends_as] = ends.get(ends_as, 0) + 1
        if flush:
            kept.update(waiting)
            waiting = []
    print('the power gone at %d moments, %d different disks: %d of them could not start' % (seen, tried, len(bad)))
    for k, v in ends.items():
        print('  %5d  %s' % (v, k))
    for b in bad[:12]:
        print('  WRONG ' + b)
    # Some of them whole, the data partition too, to be started for real: the first of each kind there was.
    for n, (stop, which) in enumerate(chosen[:made], 1):
        to = os.path.join(folder, 'cut-%d.img' % n)
        subprocess.run(['cp', '--sparse=always', before, to], check=True)
        with open(to, 'r+b') as f:
            held = []
            for i, (at, data, count, flush) in enumerate(writes(log)):
                # (the very same sectors in the same order as above: WHICH are their places in that list)
                mine = [k for k in range(count) if ours(at + k)] if data else []
                held += [(at + k, data[k * SECTOR:(k + 1) * SECTOR]) for k in mine]
                if data and len(mine) == count:
                    pass
                elif data is None:
                    f.seek(at * SECTOR)
                    # (a discard: what was there is of no use to anybody; zeros are what most drives give)
                    f.write(bytes(min(count, 1 << 15) * SECTOR))
                elif data and not mine:
                    f.seek(at * SECTOR)
                    f.write(data)
                elif data:
                    for k in sorted(set(range(count)) - set(mine)):
                        f.seek((at + k) * SECTOR)
                        f.write(data[k * SECTOR:(k + 1) * SECTOR])
                if i == stop:
                    break
                if flush:
                    for s, b in held:
                        f.seek(s * SECTOR)
                        f.write(b)
                    held = []
            for k in which:
                f.seek(held[k][0] * SECTOR)
                f.write(held[k][1])
        print('made %s: after write %d' % (to, stop))
    sys.exit(1 if bad or seen < 20 or len(ends) < (3 if RULE == 'main' else 1) else 0)


if __name__ == '__main__':
    main()
