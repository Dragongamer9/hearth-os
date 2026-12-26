#!/usr/bin/env python3
"""The power going at any moment of a move (moving.rs), on a drive that loses what it hadn't really written yet: makes whole drives as
they'd be then. run-disk.sh's blklogwrites kept every write; here all up to the last flush is on the drive, and of what came after it all,
none, or any part.

  movecut.py BEFORE.img WRITES COUNT DIR LOOK...    makes COUNT of them one after the other as DIR/cut.img, and runs LOOK for each with its
                                                 number and what was happening added; ends with 1 when one of those did"""
import os
import random
import struct
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from powercut import SECTOR, writes  # noqa: E402

rnd = random.Random(20261227)


def debians(img):
    """Where Debian's partition is: (first sector, last), by its name."""
    with open(img, 'rb') as f:
        f.seek(2 * SECTOR)
        t = f.read(128 * 128)
    for i in range(128):
        e = t[i * 128:i * 128 + 128]
        if e[56:128].decode('utf-16-le').split('\0')[0] == 'hearth':
            return struct.unpack_from('<QQ', e, 32)
    raise SystemExit('no partition of Debian\'s in %s' % img)


def kind(at, n, total, first, last, room):
    # (written in blocks of 8 sectors, so the one at the drive's end begins before the table)
    if at < 34 or at + n > total - 34:
        return 'the table'
    if first <= at < room:
        return "Debian's file system"
    return 'the new partitions' if room <= at <= last else 'something else'


def pick(img, log, count):
    """Which writes the power goes after: some of each kind, most where Debian's own is being moved; every one to the table."""
    total, (first, last) = os.path.getsize(img) // SECTOR, debians(img)
    # Where the new partitions start: the first write after the table's, there
    room, table, sorts = last + 1, False, {}
    all_ = [(i, at, data is not None and count_ > 0, count_) for i, (at, data, count_, _) in enumerate(writes(log))]
    for i, at, real, _ in all_:
        if real and at < 34:
            table = True
        elif table and real and first < at <= last:
            room = at
            break
    for i, at, real, n in all_:
        if real:
            sorts.setdefault(kind(at, n, total, first, last, room), []).append(i)
    table = sorts.pop('the table', [])
    half = sorts.pop("Debian's file system", [])
    other = sorted(i for v in sorts.values() for i in v)
    for name, v in (('table', table), ('Debian', half), ('new', other)):
        print('writes to %s: %d' % (name, len(v)))
    assert len(table) >= 4 and len(half) > 50 and other, 'the list of writes has not got all of a move in it'
    n = max(count - len(table), count // 2)
    chosen = {i: 'the table' for i in (table if len(table) < count // 2 else rnd.sample(table, count // 2))}
    chosen.update((i, "Debian's file system") for i in rnd.sample(half, n * 3 // 4))
    chosen.update((i, 'the new partitions') for i in rnd.sample(other, min(len(other), n - n * 3 // 4)))
    return dict(sorted(chosen.items()))


def main():
    before, log, count, folder = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
    chosen = pick(before, log, count)
    kept, cut = os.path.join(folder, 'kept.img'), os.path.join(folder, 'cut.img')
    subprocess.run(['cp', '--sparse=always', before, kept], check=True)
    waiting, wrong, bad, n = [], [], 0, 0
    f = open(kept, 'r+b')

    def put(to, w):
        at, data, count_ = w
        to.seek(at * SECTOR)
        if data is None:        # a discard: zeros are what most drives give
            left = count_ * SECTOR
            while left:
                k = min(left, 1 << 22)
                to.write(bytes(k)) if count_ < 1 << 14 else to.seek(k, 1)
                left -= k
        else:
            to.write(data)

    for i, (at, data, count_, flush) in enumerate(writes(log)):
        if count_:
            waiting.append((at, data, count_))
        if i in chosen:
            n += 1
            f.flush()
            subprocess.run(['cp', '--sparse=always', kept, cut], check=True)
            some = rnd.choice([lambda k: True, lambda k: False, lambda k: rnd.random() < 0.5, lambda k: k == len(waiting) - 1])
            arrived = [w for k, w in enumerate(waiting) if some(k)]
            with open(cut, 'r+b') as c:
                for w in arrived:
                    put(c, w)
            what = 'write %d, to %s, %d of %d on their way arrived' % (i, chosen[i], len(arrived), len(waiting))
            print('== %d: %s' % (n, what), flush=True)
            r = subprocess.run(sys.argv[5:] + [cut, str(n), what], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            said = r.stdout.decode('utf-8', 'replace').replace('\r', '\n')
            print(said, flush=True)
            if r.returncode:
                bad += 1
                # (said again at the end, where it's read: what failed, and the lines before its end)
                lines = [x[:260] for x in said.split('\n') if x.strip() and '"stage"' not in x]
                k = next((i for i, x in enumerate(lines) if x.startswith('FAILED')), len(lines))
                wrong.append('WRONG %d, after %s\n%s' % (n, what, '\n'.join(lines[max(0, k - 8):k + 1] + ['...'] + lines[k + 1:][-10:])))
                print(wrong[-1], flush=True)
            os.remove(cut)
        if flush:
            for w in waiting:
                put(f, w)
            waiting = []
    print('\n'.join(wrong[:3]))
    print('the power gone at %d moments of the move: %d of them wrong' % (n, bad))
    sys.exit(1 if bad or n < count // 2 else 0)


if __name__ == '__main__':
    main()
